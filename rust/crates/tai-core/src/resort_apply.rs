//! Writes what [`resolve`] says for 重新整理全部: one transaction, after a copy of the database. Everything it changes is
//! remembered for `resort_undo.rs`. An app or website that has got another category since the plan was made is left out.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::app_merge::with_backup;
use crate::config::{Config, ReminderKind};
use crate::db::Db;
use crate::resort::{resolve, Changes, Line, Owned, Placed, Resolved, ResortPlan, What};
use crate::resort_undo::{
    folders, let_go, note, paint, set_folders, take_away, Chosen, Linked, Moved, Reminded, Repainted, Shape, Switched, FRESH, PARKED,
};
use crate::rules::{clean_folder, new_category, path_key, RuleKind};
use crate::sort_log::{self, BatchKind, ItemKind, Put, KINDS};
use crate::sorter::{free_color, looks, same, Choice, Goal, Look, BOTH};

pub(crate) const BEFORE_RESORT: &str = "data-before-resort-";

/// What a run did.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resorted {
    /// For [`Db::undo_sort`]; 0 = there was nothing to change.
    pub batch: i64,
    /// Apps and websites.
    pub items: usize,
    /// Those of them that were only taken out of a category.
    pub unsorted: usize,
    /// Those that got another category meanwhile, or are gone.
    pub skipped: usize,
    /// Categories.
    pub made: usize,
    pub renamed: usize,
    pub removed: usize,
}

/// Why nothing was changed.
#[derive(Debug, thiserror::Error)]
pub enum ResortError {
    /// The user has not seen the categories as they are now.
    #[error("the categories have changed since the plan was made")]
    Changed,
    #[error("not enough disk space, {need} bytes needed")]
    NoSpace { need: u64 },
    #[error("{0:#}")]
    Failed(#[from] anyhow::Error),
}

impl From<rusqlite::Error> for ResortError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Failed(e.into())
    }
}

/// [`Db::resort`] with a copy of the database in `root`'s `Data/backup` first.
pub fn resort_with_backup(db: &Db, root: &Path, plan: &ResortPlan, ch: &Changes, cfg: &mut Config) -> Result<Resorted, ResortError> {
    if !resolve(plan, ch).changes() {
        return db.resort(plan, ch, cfg);
    }
    with_backup(db, root, BEFORE_RESORT, |need| ResortError::NoSpace { need }, || db.resort(plan, ch, cfg))
}

impl Resolved {
    pub fn changes(&self) -> bool {
        !self.renamed.is_empty() || !self.removed.is_empty() || self.lines.iter().any(|l| l.moves || l.share) || self.owned.iter().any(|o| o.moves)
    }
}

fn shape(l: &Look) -> Shape {
    Shape { name: l.name.clone(), icon: l.icon_file.clone(), color: l.color.clone() }
}

/// Whether the categories are still those the user has seen. For 换成系统分类 also what is in those that go: nothing is
/// known of what has come into one since.
fn as_planned(c: &Connection, plan: &ResortPlan, r: &Resolved, cfg: &Config) -> Result<bool> {
    for kind in BOTH {
        let seen = plan.groups.iter().filter(|g| g.kind == kind && g.look.id != 0).map(|g| &g.look);
        if !looks(c, kind)?.iter().eq(seen) {
            return Ok(false);
        }
    }
    let lines: HashSet<(ItemKind, i64, i64)> = plan.lines.iter().map(|l| (l.kind, l.id, l.from)).collect();
    for at in r.removed.iter().filter(|_| plan.fresh) {
        let (kind, id) = (plan.groups[*at].kind, plan.groups[*at].look.id);
        for item in KINDS.into_iter().filter(|k| k.categories() == kind) {
            if sort_log::members(c, item, id)?.into_iter().any(|i| !lines.contains(&(item, i, id))) {
                return Ok(false);
            }
        }
        let owned: Vec<&Owned> = plan.owned.iter().filter(|o| o.group == *at).collect();
        let rule = |r: i64| owned.iter().any(|o| matches!(o.what, What::Rule | What::Title) && o.id == r);
        let folder = |d: &String| owned.iter().any(|o| o.what == What::Folder && o.text == *d);
        let reminder = |id: i64| owned.iter().any(|o| o.what == What::Reminder && o.id == id);
        let new_rule = sort_log::rules_in(c, kind, id)?.into_iter().any(|r| !rule(r));
        let new_folder = kind == RuleKind::App && !folders(c, id)?.iter().all(folder);
        if new_rule || new_folder || cfg.reminders.iter().any(|x| x.kind == reminder_kind(kind) && x.target_id == id && !reminder(x.id)) {
            return Ok(false);
        }
    }
    Ok(true)
}

struct Run<'a> {
    c: &'a Connection,
    plan: &'a ResortPlan,
    batch: i64,
    /// The categories of the set that are there.
    ids: HashMap<(RuleKind, String), i64>,
    /// Names and colours in use afterwards, in lower case.
    names: HashMap<RuleKind, HashSet<String>>,
    colors: HashMap<RuleKind, HashSet<String>>,
    /// Whether a category had folders before.
    had_folders: HashMap<i64, bool>,
    out: Resorted,
}

impl Run<'_> {
    /// How a category of the set looks. The user can have kept one with its name or its colour.
    fn look(&mut self, kind: RuleKind, key: &str) -> Shape {
        let target = self.plan.targets.iter().find(|t| t.key == key);
        let mut s = target.map(|t| shape(if kind == RuleKind::App { &t.app } else { &t.site })).unwrap_or_default();
        let used = self.names.entry(kind).or_default();
        let key = |n: &str| n.trim().to_lowercase();
        if used.contains(&key(&s.name)) {
            s.name = (2..100).map(|i| format!("{} {i}", s.name)).find(|n| !used.contains(&key(n))).unwrap_or(s.name);
        }
        used.insert(key(&s.name));
        let used = self.colors.entry(kind).or_default();
        s.color = free_color(used, &s.color);
        used.insert(s.color.to_lowercase());
        s
    }

    /// The categories of the set that are there, and the old ones that become one.
    fn categories(&mut self, r: &Resolved) -> Result<()> {
        let plan = self.plan;
        let goes: HashSet<usize> = r.renamed.iter().map(|x| x.group).chain(r.removed.iter().copied()).collect();
        for (_, g) in plan.groups.iter().enumerate().filter(|(i, g)| g.look.id != 0 && !goes.contains(i)) {
            self.colors.entry(g.kind).or_default().insert(g.look.color.to_lowercase());
            self.names.entry(g.kind).or_default().insert(g.look.name.trim().to_lowercase());
        }
        for t in &plan.targets {
            for (kind, id) in [(RuleKind::App, t.app.id), (RuleKind::Site, t.site.id)] {
                if id != 0 {
                    self.link(kind, &t.key, id)?;
                }
            }
        }
        for x in &r.renamed {
            let g = &plan.groups[x.group];
            let (kind, id) = (g.kind, g.look.id);
            let (old, new) = (shape(&g.look), self.look(kind, &x.key));
            paint(self.c, kind, id, &old, &new)?;
            note(self.c, self.batch, ("look", kind.name()), 0, (id, id), &Repainted { old, new })?;
            self.link(kind, &x.key, id)?;
            self.out.renamed += 1;
        }
        Ok(())
    }

    /// The class goes to this category, and no other class does.
    fn link(&mut self, kind: RuleKind, key: &str, id: i64) -> Result<()> {
        self.unlink(kind, id, key)?;
        let now: Option<(i64, i64, bool)> = self
            .c
            .query_row(
                "SELECT CategoryID, BatchID, EXISTS(SELECT 1 FROM SortBatchModels b WHERE b.ID=BatchID AND b.Kind IN ('all','past'))
                 FROM CategoryClassModels WHERE Kind=?1 AND Class=?2",
                params![kind.name(), key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        self.ids.insert((kind, key.to_string()), id);
        if now.is_some_and(|(category, _, seen)| category == id && seen) {
            return Ok(());
        }
        self.c.execute(
            "INSERT OR REPLACE INTO CategoryClassModels (Kind, Class, CategoryID, BatchID) VALUES (?1,?2,?3,?4)",
            params![kind.name(), key, id, self.batch],
        )?;
        let was = Linked { class: key.to_string(), batch: now.map(|n| n.1) };
        let last: i64 = self.c.query_row("SELECT COALESCE(MAX(ID),0) FROM SortItemModels", [], |r| r.get(0))?;
        note(self.c, self.batch, ("link", kind.name()), last, (now.map_or(0, |n| n.0), id), &was)?;
        Ok(())
    }

    /// No class goes to this category any more, except `but`.
    fn unlink(&mut self, kind: RuleKind, id: i64, but: &str) -> Result<()> {
        let links: Vec<(String, i64)> = self
            .c
            .prepare_cached("SELECT Class, BatchID FROM CategoryClassModels WHERE Kind=?1 AND CategoryID=?2 AND Class<>?3")?
            .query_map(params![kind.name(), id, but], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (class, by) in links {
            self.c.execute("DELETE FROM CategoryClassModels WHERE Kind=?1 AND Class=?2", params![kind.name(), class])?;
            note(self.c, self.batch, ("link", kind.name()), 0, (id, 0), &Linked { class, batch: Some(by) })?;
        }
        Ok(())
    }

    /// The category of a goal, made when it is not there. 0 = none.
    fn category(&mut self, kind: RuleKind, goal: &Goal) -> Result<i64> {
        if goal.key.is_empty() {
            return Ok(goal.category);
        }
        if let Some(id) = self.ids.get(&(kind, goal.key.clone())) {
            return Ok(*id);
        }
        let s = self.look(kind, &goal.key);
        let id = new_category(self.c, kind, &s.name, &s.icon, &s.color)?;
        sort_log::made(self.c, self.batch, kind, id)?;
        self.link(kind, &goal.key, id)?;
        self.out.made += 1;
        Ok(id)
    }

    fn items(&mut self, r: &Resolved) -> Result<()> {
        let (mut done, mut sorted, mut skipped) = (HashSet::new(), HashSet::new(), HashSet::new());
        for (l, p) in self.plan.lines.iter().zip(&r.lines).filter(|(_, p)| p.moves || p.share) {
            let item = (l.kind == ItemKind::App, l.id);
            let now = sort_log::current(self.c, l.kind, l.id)?;
            if !now.is_some_and(|(name, from)| from == l.from && same(&name, &l.about)) {
                skipped.insert(item);
                continue;
            }
            if p.moves && self.put(l, l.kind, p)? {
                done.insert(item);
                if p.goal != Goal::default() {
                    sorted.insert(item);
                }
            }
            let open = |n: Option<(String, i64)>| n.is_some_and(|n| n.1 == 0);
            if p.share && open(sort_log::current(self.c, ItemKind::Share, l.id)?) && self.put(l, ItemKind::Share, p)? {
                done.insert(item);
                sorted.insert(item);
            }
        }
        (self.out.items, self.out.unsorted, self.out.skipped) = (done.len(), done.difference(&sorted).count(), skipped.difference(&done).count());
        Ok(())
    }

    fn put(&mut self, l: &Line, kind: ItemKind, p: &Placed) -> Result<bool> {
        let category = self.category(kind.categories(), &p.goal)?;
        let none = sort_log::is_none_on_purpose(self.c, kind, l.id)?;
        let put = if category == 0 {
            Put { kind, item: l.id, category, class: "", reason: "", by_hand: false }
        } else {
            Put { kind, item: l.id, category, class: &l.class, reason: &l.reason, by_hand: p.by_hand }
        };
        let done = sort_log::put_or_note(self.c, self.batch, &put, true)?;
        if done && none {
            note(self.c, self.batch, ("none", kind.name()), l.id, (0, 0), &l.about)?;
        }
        Ok(done)
    }

    /// Rules, folders and reminders.
    fn owned(&mut self, r: &Resolved, cfg: &mut Config) -> Result<()> {
        let plan = self.plan;
        for (o, p) in plan.owned.iter().zip(&r.owned).filter(|(_, p)| p.moves) {
            let g = &plan.groups[o.group];
            let old = g.look.id;
            let new = if p.dropped { 0 } else { self.category(g.kind, &p.goal)? };
            match o.what {
                What::Reminder => self.reminder(o, g.kind, (old, new), cfg)?,
                _ if old == new => {}
                What::Folder => self.folder(o, old, new)?,
                What::Rule | What::Title => {
                    // 0 has a meaning for a rule for windows.
                    let new = if new == 0 { PARKED } else { new };
                    let sql = "UPDATE CategoryRuleModels SET CategoryID=?3 WHERE ID=?1 AND CategoryID=?2";
                    if self.c.prepare_cached(sql)?.execute([o.id, old, new])? > 0 {
                        note(self.c, self.batch, ("rule", g.kind.name()), o.id, (old, new), &())?;
                    }
                }
            }
        }
        Ok(())
    }

    /// As in `Adder::folder`: a category that had folders before keeps its switch. `new` 0: the folder goes.
    fn folder(&mut self, o: &Owned, old: i64, new: i64) -> Result<()> {
        let mut from = folders(self.c, old)?;
        let Some(at) = from.iter().position(|d| *d == o.text) else { return Ok(()) };
        let dir = from.remove(at);
        set_folders(self.c, old, &from)?;
        if new == 0 {
            note(self.c, self.batch, ("folder", RuleKind::App.name()), 0, (old, 0), &Moved { dir, at, had: true })?;
            return Ok(());
        }
        let mut to = folders(self.c, new)?;
        let first = !self.had_folders.contains_key(&new);
        let had_some = *self.had_folders.entry(new).or_insert(!to.is_empty());
        let key = |d: &str| clean_folder(d).map(|p| path_key(&p));
        let had = to.iter().any(|d| *d == dir || (key(d).is_some() && key(d) == key(&dir)));
        if !had {
            to.push(dir.clone());
            set_folders(self.c, new, &to)?;
        }
        note(self.c, self.batch, ("folder", RuleKind::App.name()), 0, (old, new), &Moved { dir, at, had })?;
        if had_some {
            return Ok(());
        }
        let is_on: bool = self.c.query_row("SELECT COALESCE(IsDirectoryMath,0)<>0 FROM CategoryModels WHERE ID=?1", [new], |r| r.get(0))?;
        let on = o.active || (is_on && !first);
        if on != is_on {
            self.c.execute("UPDATE CategoryModels SET IsDirectoryMath=?2 WHERE ID=?1", params![new, on])?;
            note(self.c, self.batch, ("switch", RuleKind::App.name()), 0, (new, new), &Switched { old: is_on, new: on })?;
        }
        Ok(())
    }

    /// `new` 0: it goes, another one of the same category stays.
    fn reminder(&mut self, o: &Owned, kind: RuleKind, (old, new): (i64, i64), cfg: &mut Config) -> Result<()> {
        let of = reminder_kind(kind);
        let Some(at) = cfg.reminders.iter().position(|x| x.id == o.id && x.kind == of && x.target_id == old) else { return Ok(()) };
        let was = cfg.reminders[at].clone();
        if new == 0 {
            cfg.reminders.remove(at);
        } else {
            let sql = format!("SELECT COALESCE(Name,'') FROM {} WHERE ID=?1", kind.categories());
            let now = &mut cfg.reminders[at];
            (now.target_id, now.name) = (new, self.c.query_row(&sql, [new], |r| r.get(0))?);
            if *now == was {
                return Ok(());
            }
        }
        note(self.c, self.batch, ("reminder", kind.name()), o.id, (old, new), &Reminded { at, was })?;
        Ok(())
    }

    /// The old categories nothing is in any more. Something can have come into one since the plan was made: it stays.
    fn remove(&mut self, r: &Resolved, cfg: &Config) -> Result<()> {
        for g in r.removed.iter().map(|g| &self.plan.groups[*g]) {
            let (kind, id) = (g.kind, g.look.id);
            let reminded = cfg.reminders.iter().any(|x| x.kind == reminder_kind(kind) && x.target_id == id);
            if reminded || !sort_log::is_empty(self.c, kind, id)? {
                continue;
            }
            self.unlink(kind, id, "")?;
            take_away(self.c, self.batch, kind, id)?;
            self.out.removed += 1;
        }
        Ok(())
    }
}

pub(crate) fn reminder_kind(kind: RuleKind) -> ReminderKind {
    match kind {
        RuleKind::App => ReminderKind::Category,
        RuleKind::Site => ReminderKind::SiteCategory,
    }
}

impl Db {
    /// Do what [`resolve`] says, all or nothing. `cfg` = the settings, with the reminders and the set that was chosen; the
    /// caller saves them. The runs of this kind before cannot be taken back any more.
    pub(crate) fn resort(&self, plan: &ResortPlan, ch: &Changes, cfg: &mut Config) -> Result<Resorted, ResortError> {
        let r = resolve(plan, ch);
        let mut new = cfg.clone();
        let s = &mut new.sorting;
        let old = Choice { set: s.set.clone(), own: s.own.clone(), count_sites: s.count_sites };
        let choice = Chosen { old, new: Choice { count_sites: ch.count_sites, ..plan.choice.clone() } };
        (s.set, s.own, s.count_sites) = (choice.new.set.clone(), choice.new.own.clone(), ch.count_sites);
        if !r.changes() {
            *cfg = new;
            return Ok(Resorted::default());
        }
        let mut c = self.conn();
        let tx = c.transaction()?;
        if !as_planned(&tx, plan, &r, cfg)? {
            return Err(ResortError::Changed);
        }
        let_go(&tx)?;
        let batch = sort_log::open_batch(&tx, BatchKind::All)?;
        if choice.old != choice.new {
            note(&tx, batch, ("choice", ""), 0, (0, 0), &choice)?;
        }
        if plan.fresh {
            note(&tx, batch, (FRESH, ""), 0, (0, 0), &())?;
        }
        let out = {
            let (ids, names, colors, had_folders) = Default::default();
            let mut run = Run { c: &tx, plan, batch, ids, names, colors, had_folders, out: Resorted { batch, ..Default::default() } };
            run.categories(&r)?;
            run.items(&r)?;
            run.owned(&r, &mut new)?;
            run.remove(&r, &new)?;
            run.out
        };
        sort_log::close_batch(&tx, batch, out.items)?;
        tx.commit()?;
        drop(c);
        *cfg = new;
        self.web_changed();
        self.titles_changed();
        log::info!("everything sorted again{}: {out:?}", if plan.fresh { ", without the old categories" } else { "" });
        Ok(out)
    }
}
