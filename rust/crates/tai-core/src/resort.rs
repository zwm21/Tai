//! 重新整理全部: every app and website goes into one set of categories, also what has a category already. The only
//! function that changes what the user has, so it is done in three steps:
//!
//! 1. [`Db::resort_plan`] reads and proposes. Nothing is written.
//! 2. [`resolve`] adds what the user has changed in the list ([`Changes`]) and says what would come out. The page shows
//!    just that.
//! 3. `resort_apply.rs` writes what [`resolve`] says, after a copy of the database; `resort_undo.rs` takes it back.
//!
//! An old category that is mostly of one kind becomes the new category as a whole: it keeps its row, so its rules,
//! folders and reminders stay valid. Otherwise its items go one by one, and what the library does not know stays.
//!
//! 换成系统分类 is the same with `fresh`, and without a list: the categories of the user go ([`Group::goes`]), with their
//! rules, folders and reminders. What the library is sure of goes to the new set, everything else has no category
//! afterwards.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::cat_add::folders_of;
use crate::config::{Reminder, ReminderKind};
use crate::db::Db;
use crate::filter::{is_installer, is_local_site};
use crate::library::{target_of, Found, Library, Target};
use crate::models::App;
pub use crate::resort_apply::{resort_with_backup, ResortError, Resorted};
use crate::rules::{clean_folder, RuleKind, RuleSet};
use crate::sort_log::{self, ItemKind, KINDS};
use crate::sorter::{find_app, looks, new_looks, same, site_time, Choice, Goal, Look, PlanTarget, BOTH};
use crate::store::{app_cols, row_app};

/// So many items must be known to say what an old category is for, and they must be half of it.
const KNOWN_MIN: usize = 3;

// ------------------------------------------------------------------ the plan

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResortPlan {
    /// What the user changes and confirms belongs to this plan and to no other one.
    pub id: u64,
    pub choice: Choice,
    /// The categories of the user go, see [`Group::goes`].
    pub fresh: bool,
    /// The categories as they are, and one without a category for apps and for websites (`look.id` 0).
    pub groups: Vec<Group>,
    /// Most time first.
    pub lines: Vec<Line>,
    pub owned: Vec<Owned>,
    /// The new set. `id` 0: an old category becomes it, or it is made.
    pub targets: Vec<PlanTarget>,
    /// Without a category, and the library does not know them.
    pub unknown: usize,
}

/// A category as it is now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub kind: RuleKind,
    pub look: Look,
    /// The new category it becomes as a whole. "" = its items go one by one.
    pub whole: String,
    /// Its items go one by one, and some of them the library does not know: they stay until the user says where to.
    pub choose: bool,
    /// It is not one of the new set and is deleted, with all that belongs to it.
    pub goes: bool,
}

/// An app, a website in its website category, or a website that counts in an app category.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub kind: ItemKind,
    pub id: i64,
    pub name: String,
    /// Process name or domain.
    pub about: String,
    pub icon_file: String,
    /// All its time.
    pub seconds: i64,
    /// In [`ResortPlan::groups`].
    pub group: usize,
    /// Its category now, 0 = none.
    pub from: i64,
    /// The user has put it there.
    pub by_hand: bool,
    pub class: String,
    /// Like in `PlanItem`; also `with:name` for what goes along with its old category, "" = nothing is known.
    pub reason: String,
    pub goal: Goal,
    /// False: `goal` is only a suggestion, it stays where it is.
    pub sure: bool,
    /// The rule or folder of the user that has sorted it, in [`ResortPlan::owned`]: it goes where that goes.
    pub follows: Option<usize>,
    /// A website whose time can be counted in its new category.
    pub can_share: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Rule,
    Folder,
    /// A rule for windows.
    Title,
    Reminder,
}

/// What belongs to an old category besides its items.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Owned {
    pub what: What,
    pub group: usize,
    /// Of the rule or reminder; the position of a folder.
    pub id: i64,
    /// The rule or folder. For the page only: the text of a rule for windows can be a title.
    pub text: String,
    /// Of a rule for windows.
    pub process: String,
    /// Of a reminder.
    pub minutes: u32,
    pub active: bool,
    pub goal: Goal,
}

/// What the user has changed, by the position in the plan. The goal `{ "", id }` with its own category = it stays.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Changes {
    /// A whole old category, with its rules, folders and reminders.
    pub groups: HashMap<usize, Goal>,
    pub lines: HashMap<usize, Goal>,
    pub owned: HashMap<usize, Goal>,
    /// See [`Choice::count_sites`].
    pub count_sites: bool,
    /// Old categories stay when nothing is in them any more. Not those that go anyway.
    pub keep_empty: bool,
}

/// Everything the plan reads, so that the look-up does not hold the database.
struct Everything {
    cats: HashMap<RuleKind, Vec<Look>>,
    settled: HashMap<RuleKind, HashMap<i64, Vec<String>>>,
    /// Tai has made them.
    made: HashMap<RuleKind, HashSet<i64>>,
    /// Those of the user that Tai has turned into one of the set.
    turned: HashMap<RuleKind, HashSet<i64>>,
    free: HashMap<ItemKind, HashSet<i64>>,
    none: HashMap<ItemKind, HashSet<i64>>,
    rules: HashMap<RuleKind, RuleSet>,
    owned: Vec<(RuleKind, i64, Owned)>,
    apps: Vec<App>,
    sites: Vec<Site>,
    hidden: HashSet<i64>,
}

struct Site {
    id: i64,
    domain: String,
    name: String,
    icon_file: String,
    seconds: i64,
    category: i64,
    share: i64,
}

fn both<T>(f: impl Fn(RuleKind) -> Result<T>) -> Result<HashMap<RuleKind, T>> {
    BOTH.into_iter().map(|k| Ok((k, f(k)?))).collect()
}

/// The new categories that are there: linked to a class since Tai has made them or since the last run, or with the same
/// name, also that of another set.
pub(crate) fn homes(
    lib: &Library,
    targets: &[Target],
    cats: &HashMap<RuleKind, Vec<Look>>,
    settled: &HashMap<RuleKind, HashMap<i64, Vec<String>>>,
) -> HashMap<(RuleKind, String), Look> {
    let mut out: HashMap<(RuleKind, String), Look> = HashMap::new();
    for kind in BOTH {
        let mut taken: HashSet<i64> = HashSet::new();
        let linked = |t: &Target| cats[&kind].iter().find(|x| settled[&kind].get(&x.id).is_some_and(|keys| keys.contains(&t.key)));
        for t in targets {
            if let Some(x) = linked(t) {
                taken.insert(x.id);
                out.insert((kind, t.key.clone()), x.clone());
            }
        }
        for t in targets {
            if out.contains_key(&(kind, t.key.clone())) {
                continue;
            }
            let mut names = lib.names_of(&t.key);
            names.extend([t.zh, t.en]);
            let named = cats[&kind].iter().find(|x| !taken.contains(&x.id) && names.iter().any(|n| same(&x.name, n)));
            if let Some(x) = named {
                taken.insert(x.id);
                out.insert((kind, t.key.clone()), x.clone());
            }
        }
    }
    out
}

/// The one target all these classes go to, "" = there are several.
fn one_target(targets: &[Target], classes: &[String]) -> String {
    let keys: Option<BTreeSet<&str>> = classes.iter().flat_map(|k| k.split('+')).map(|c| target_of(targets, c).map(|t| t.key.as_str())).collect();
    keys.filter(|k| k.len() == 1).and_then(|k| k.first().map(|k| k.to_string())).unwrap_or_default()
}

/// The key of at least 80 % of them.
fn most<'a>(keys: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    let mut all = 0;
    for k in keys {
        *count.entry(k).or_default() += 1;
        all += 1;
    }
    count.into_iter().max_by_key(|x| x.1).filter(|x| x.1 * 5 >= all * 4).map(|x| x.0)
}

/// What the library is sure of in an old category decides what becomes of it as a whole. "" = its items go one by one.
fn as_a_whole(lines: &[Line], known: &[Option<Known>], members: &[usize]) -> String {
    let sure: Vec<(usize, &str)> = members.iter().filter_map(|i| Some((*i, known[*i].as_ref().filter(|k| k.sure)?.key.as_str()))).collect();
    let time = |v: &mut dyn Iterator<Item = usize>| v.map(|i| lines[i].seconds).sum::<i64>();
    let all = time(&mut members.iter().copied());
    let half = sure.len() * 2 >= members.len() || (all > 0 && time(&mut sure.iter().map(|s| s.0)) * 2 >= all);
    if sure.len() < KNOWN_MIN || !half {
        return String::new();
    }
    most(sure.iter().map(|s| s.1)).unwrap_or_default().to_string()
}

struct Known {
    key: String,
    sure: bool,
}

fn holds(classes: &[String], class: &str) -> bool {
    let top = class.split('.').next().unwrap_or_default();
    classes.iter().flat_map(|k| k.split('+')).any(|k| k == class || k == top)
}

fn to(key: &str) -> Goal {
    Goal { key: key.to_string(), category: 0 }
}

fn stay(category: i64) -> Goal {
    Goal { key: String::new(), category }
}

/// No category.
fn none() -> Goal {
    Goal::default()
}

/// What a rule is for when nothing it has sorted says so: `rider*` is for Rider.
fn class_of_rule(lib: &Library, kind: RuleKind, text: &str) -> Option<&'static str> {
    let plain = text.trim_matches('*');
    if plain.contains(['*', '?', '\\', '/']) {
        return None;
    }
    let found = match kind {
        RuleKind::App => lib.app(plain, &Default::default()),
        RuleKind::Site => lib.site(plain.trim_start_matches('.')),
    };
    found.filter(|f| f.sure).map(|f| f.class)
}

impl Db {
    fn read_everything(&self) -> Result<Everything> {
        let c = self.conn();
        let items = |f: fn(&Connection, ItemKind) -> Result<HashSet<i64>>| -> Result<HashMap<ItemKind, HashSet<i64>>> {
            KINDS.into_iter().map(|k| Ok((k, f(&c, k)?))).collect()
        };
        let mut s = c.prepare(&format!("SELECT {} FROM AppModels a ORDER BY a.ID", app_cols("a")))?;
        let apps: Vec<App> = s.query_map([], row_app)?.collect::<rusqlite::Result<_>>()?;
        let mut s = c.prepare(&format!(
            "SELECT s.ID, COALESCE(s.Domain,''), COALESCE(NULLIF(s.Alias,''),NULLIF(s.Title,''),s.Domain,''), COALESCE(s.IconFile,''), {},
               COALESCE((SELECT ID FROM WebSiteCategoryModels WHERE ID=s.CategoryID),0),
               COALESCE((SELECT k.ID FROM SiteAppCategoryModels m JOIN CategoryModels k ON k.ID=m.CategoryID WHERE m.SiteID=s.ID),0)
             FROM WebSiteModels s ORDER BY s.ID",
            site_time()
        ))?;
        let sites = s
            .query_map([], |r| {
                Ok(Site {
                    id: r.get(0)?,
                    domain: r.get(1)?,
                    name: r.get(2)?,
                    icon_file: r.get(3)?,
                    seconds: r.get(4)?,
                    category: r.get(5)?,
                    share: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut owned = Vec::new();
        let new = |what: What, id: i64, text: String, process: String, active: bool| Owned {
            what,
            group: 0,
            id,
            text,
            process,
            minutes: 0,
            active,
            goal: Goal::default(),
        };
        let mut s = c.prepare("SELECT ID, Kind, CategoryID, Pattern, Process FROM CategoryRuleModels WHERE Kind IN ('app','site','title') AND CategoryID>0 ORDER BY ID")?;
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            let (kind, what) = match r.get::<_, String>(1)?.as_str() {
                "site" => (RuleKind::Site, What::Rule),
                "title" => (RuleKind::App, What::Title),
                _ => (RuleKind::App, What::Rule),
            };
            owned.push((kind, r.get(2)?, new(what, r.get(0)?, r.get(3)?, r.get(4)?, true)));
        }
        let mut s = c.prepare("SELECT ID, Directories, COALESCE(IsDirectoryMath,0)<>0 FROM CategoryModels ORDER BY ID")?;
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            let active: bool = r.get(2)?;
            for (i, dir) in folders_of(r.get(1)?).into_iter().enumerate() {
                owned.push((RuleKind::App, r.get(0)?, new(What::Folder, i as i64, dir, String::new(), active)));
            }
        }
        Ok(Everything {
            cats: both(|k| looks(&c, k))?,
            settled: both(|k| sort_log::settled(&c, k))?,
            made: both(|k| Ok(sort_log::made_classes(&c, k)?.into_keys().collect()))?,
            turned: both(|k| crate::resort_undo::turned(&c, k))?,
            free: items(sort_log::free_items)?,
            none: items(sort_log::none_on_purpose)?,
            rules: both(|k| RuleSet::load(&c, k, None))?,
            owned,
            apps,
            sites,
            hidden: (*self.stats_hidden(&c)?).clone(),
        })
    }

    /// A category of the set for everything there is. Nothing is written. `fresh`: without the categories of the user.
    /// `about`: as for [`Db::sort_plan`].
    pub fn resort_plan(&self, choice: &Choice, fresh: bool, reminders: &[Reminder], about: impl Fn(&str) -> (String, String)) -> Result<ResortPlan> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let lib = Library::load();
        let mut e = self.read_everything()?;
        let targets = lib.targets(&choice.set, &choice.own);
        let mut there = homes(&lib, &targets, &e.cats, &e.settled);
        if fresh {
            // One of the user goes also with the name of a system category. Those Tai has made stay, and those it has
            // turned into one before, unless they have another name since.
            there.retain(|(kind, key), look| {
                let named = || targets.iter().any(|t| t.key == *key && (same(&look.name, t.zh) || same(&look.name, t.en)));
                e.made[kind].contains(&look.id) || (e.turned[kind].contains(&look.id) && named())
            });
        }
        let there = there;

        let mut groups: Vec<Group> = Vec::new();
        let mut at: HashMap<(RuleKind, i64), usize> = HashMap::new();
        for kind in BOTH {
            for look in std::iter::once(Look::default()).chain(e.cats[&kind].iter().cloned()) {
                at.insert((kind, look.id), groups.len());
                let goes = fresh && look.id != 0 && !there.iter().any(|h| h.0 .0 == kind && h.1.id == look.id);
                groups.push(Group { kind, look, whole: String::new(), choose: false, goes });
            }
        }
        // The rules of a category that goes are over: one of a category that stays counts instead.
        for (kind, rules) in &mut e.rules {
            rules.retain(|id| at.get(&(*kind, id)).is_some_and(|g| !groups[*g].goes));
        }
        let mut owned: Vec<Owned> = Vec::new();
        for (kind, category, o) in e.owned {
            if let Some(group) = at.get(&(kind, category)) {
                owned.push(Owned { group: *group, ..o });
            }
        }
        for r in reminders {
            let kind = match r.kind {
                ReminderKind::Category => RuleKind::App,
                ReminderKind::SiteCategory => RuleKind::Site,
                _ => continue,
            };
            if let Some(group) = at.get(&(kind, r.target_id)).filter(|_| r.target_id > 0) {
                let (text, process, goal) = Default::default();
                owned.push(Owned { what: What::Reminder, group: *group, id: r.id, text, process, minutes: r.minutes, active: r.enabled, goal });
            }
        }
        let by_rule: HashMap<i64, usize> = owned.iter().enumerate().filter(|o| o.1.what == What::Rule).map(|(i, o)| (o.id, i)).collect();
        let by_folder: HashMap<(usize, String), usize> =
            owned.iter().enumerate().filter(|o| o.1.what == What::Folder).filter_map(|(i, o)| Some(((o.group, clean_folder(&o.text)?), i))).collect();
        // The rule that has sorted an item, or would sort it now.
        let rule_of = |kind: RuleKind, name: &str, file: &str, from: i64| -> Option<usize> {
            let r = match kind {
                RuleKind::App => e.rules[&kind].best_app(name, file),
                RuleKind::Site => e.rules[&kind].best_site(name),
            }?;
            let group = *at.get(&(kind, r.category_id))?;
            if from != 0 && from != r.category_id && !groups[at[&(kind, from)]].goes {
                return None;
            }
            match r.as_folder() {
                Some(dir) => by_folder.get(&(group, dir.to_string())).copied(),
                None => by_rule.get(&r.rule_id).copied(),
            }
        };

        // ---------------------------------------------------------- what there is, and what the library says of it
        let mut lines: Vec<Line> = Vec::new();
        let mut known: Vec<Option<Known>> = Vec::new();
        let mut unknown = 0;
        let mut add = |line: Line, found: Option<Found>, counts: bool| {
            let k = found.as_ref().and_then(|f| Some(Known { key: target_of(&targets, f.class)?.key.clone(), sure: f.sure }));
            if line.from == 0 && k.is_none() && line.follows.is_none() {
                unknown += counts as usize;
                return;
            }
            let (class, reason) = found.filter(|_| k.is_some()).map(|f| (f.class.to_string(), f.reason)).unwrap_or_default();
            lines.push(Line { class, reason, ..line });
            known.push(k);
        };
        let line = |kind: ItemKind, id: i64, from: i64| Line {
            kind,
            id,
            name: String::new(),
            about: String::new(),
            icon_file: String::new(),
            seconds: 0,
            group: at[&(kind.categories(), from)],
            from,
            by_hand: from != 0 && !e.free[&kind].contains(&id),
            class: String::new(),
            reason: String::new(),
            goal: stay(from),
            sure: false,
            follows: None,
            can_share: false,
        };
        for a in &e.apps {
            let from = if at.contains_key(&(RuleKind::App, a.category_id)) { a.category_id } else { 0 };
            if from == 0 && e.hidden.contains(&a.id) {
                continue;
            }
            let found = find_app(&lib, &a.name, &a.file, &a.description, &about);
            let l = Line {
                name: a.display_name().to_string(),
                about: a.name.clone(),
                icon_file: a.icon_file.clone(),
                seconds: a.total_time,
                follows: rule_of(RuleKind::App, &a.name, &a.file, from),
                ..line(ItemKind::App, a.id, from)
            };
            add(l, found, !is_installer(&a.name, &a.description, &a.file));
        }
        for s in &e.sites {
            let l = |kind: ItemKind, from: i64| Line {
                name: s.name.clone(),
                about: s.domain.clone(),
                icon_file: s.icon_file.clone(),
                seconds: s.seconds,
                ..line(kind, s.id, from)
            };
            let can_share = s.share == 0 && !e.none[&ItemKind::Share].contains(&s.id);
            let site = Line { follows: rule_of(RuleKind::Site, &s.domain, "", s.category), can_share, ..l(ItemKind::Site, s.category) };
            add(site, lib.site(&s.domain), s.share == 0 && !is_local_site(&s.domain));
            if s.share != 0 {
                add(l(ItemKind::Share, s.share), lib.site(&s.domain), false);
            }
        }

        // ---------------------------------------------------------- the old categories
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
        for (i, l) in lines.iter().enumerate() {
            members[l.group].push(i);
        }
        for (g, group) in groups.iter_mut().enumerate().filter(|g| g.1.look.id != 0 && !g.1.goes) {
            let is_home = |t: &&Target| there.get(&(group.kind, t.key.clone())).is_some_and(|l| l.id == group.look.id);
            if let Some(t) = targets.iter().find(is_home) {
                group.whole = t.key.clone();
            } else if let Some(classes) = e.settled[&group.kind].get(&group.look.id) {
                group.whole = one_target(&targets, classes);
            } else {
                group.whole = as_a_whole(&lines, &known, &members[g]);
            }
        }

        // ---------------------------------------------------------- where everything goes
        for (o, x) in owned.iter_mut().enumerate() {
            let group = &groups[x.group];
            x.goal = if group.goes {
                none()
            } else if !group.whole.is_empty() {
                to(&group.whole)
            } else {
                let by_it = members[x.group].iter().filter(|i| lines[**i].follows == Some(o));
                let sorted: Vec<&str> = by_it.filter_map(|i| known[*i].as_ref().filter(|k| k.sure)).map(|k| k.key.as_str()).collect();
                let key = if !sorted.is_empty() {
                    most(sorted.into_iter()).map(str::to_string)
                } else if x.what == What::Rule {
                    class_of_rule(&lib, group.kind, &x.text).and_then(|c| target_of(&targets, c)).map(|t| t.key.clone())
                } else {
                    None
                };
                key.map_or(stay(group.look.id), |k| to(&k))
            };
        }
        for (l, k) in lines.iter_mut().zip(&known) {
            let group = &groups[l.group];
            // Put there by hand since that category is one of the set: the library changes nothing about it.
            let on_purpose = l.by_hand && !group.goes && e.settled[&group.kind].get(&group.look.id).is_some_and(|c| !holds(c, &l.class));
            let k = k.as_ref().filter(|_| !on_purpose);
            // The user has taken it out of a category of Tai: it is only listed.
            let taken_out = l.from == 0 && e.none[&l.kind].contains(&l.id);
            if let Some(o) = l.follows {
                (l.goal, l.sure) = (owned[o].goal.clone(), !taken_out);
                (l.class, l.reason) = (String::new(), "rule".into());
            } else if let Some(k) = k.filter(|k| k.sure) {
                (l.goal, l.sure) = (to(&k.key), !taken_out);
            } else if !group.whole.is_empty() {
                (l.goal, l.sure) = (to(&group.whole), true);
                (l.class, l.reason) = (String::new(), format!("with:{}", group.look.name));
            } else if let Some(k) = k {
                l.goal = to(&k.key);
            } else {
                (l.class, l.reason) = Default::default();
                l.goal = if group.goes { none() } else { stay(l.from) };
            }
        }
        // Everything of a category goes to one place: so does what belongs to it.
        for (g, _) in groups.iter().enumerate().filter(|g| g.1.look.id != 0 && g.1.whole.is_empty() && !g.1.goes) {
            let keys: HashSet<&str> = members[g].iter().map(|i| if lines[*i].sure { lines[*i].goal.key.as_str() } else { "" }).collect();
            let one = keys.iter().next().filter(|k| keys.len() == 1 && !k.is_empty()).map(|k| k.to_string());
            if let Some(key) = one {
                owned.iter_mut().filter(|o| o.group == g && o.goal.key.is_empty()).for_each(|o| o.goal = to(&key));
            }
        }
        for l in &mut lines {
            if let Some(o) = l.follows {
                l.goal = owned[o].goal.clone();
            }
        }
        for (g, group) in groups.iter_mut().enumerate().filter(|g| g.1.look.id != 0) {
            group.choose = group.whole.is_empty() && !group.goes && members[g].iter().any(|i| !lines[*i].sure);
        }

        // ---------------------------------------------------------- how the new ones look
        let goes = |kind: RuleKind, id: i64| {
            let old = |g: &Group| g.kind == kind && g.look.id == id && (g.goes || !g.whole.is_empty());
            groups.iter().any(old) && !there.iter().any(|h| h.0 .0 == kind && h.1.id == id)
        };
        let stays: HashMap<RuleKind, Vec<Look>> = BOTH.into_iter().map(|k| (k, e.cats[&k].iter().filter(|x| !goes(k, x.id)).cloned().collect())).collect();
        let new = new_looks(&targets, &there, &stays);
        let look = |kind: RuleKind, key: &str| {
            let at = (kind, key.to_string());
            there.get(&at).or_else(|| new.get(&at)).cloned().unwrap_or_default()
        };
        let targets = targets.iter().map(|t| PlanTarget { key: t.key.clone(), app: look(RuleKind::App, &t.key), site: look(RuleKind::Site, &t.key) }).collect();
        lines.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.about.cmp(&b.about)).then(a.id.cmp(&b.id)));
        Ok(ResortPlan { id: NEXT.fetch_add(1, Ordering::Relaxed), choice: choice.clone(), fresh, groups, lines, owned, targets, unknown })
    }
}

// ------------------------------------------------------------------ with what the user has changed

/// Where a line goes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub goal: Goal,
    /// It gets another category, or its category becomes another one.
    pub moves: bool,
    /// The user has chosen it here.
    pub by_hand: bool,
    /// Its time counts in the app category of the goal from now on.
    pub share: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedOwned {
    pub goal: Goal,
    pub moves: bool,
    /// A reminder of a category that would get two different ones.
    pub dropped: bool,
}

/// An old category that becomes a new one: it keeps its row.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    pub group: usize,
    pub key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    /// As in [`ResortPlan::lines`].
    pub lines: Vec<Placed>,
    /// As in [`ResortPlan::owned`].
    pub owned: Vec<PlacedOwned>,
    pub renamed: Vec<Renamed>,
    /// Old categories that are empty afterwards and go.
    pub removed: Vec<usize>,
    /// Keys of new categories that are made, for apps, for websites or for both.
    pub made: Vec<String>,
    /// Apps and websites that change.
    pub items: usize,
    pub seconds: i64,
}

fn home_id(plan: &ResortPlan, kind: RuleKind, key: &str) -> i64 {
    let of = |t: &PlanTarget| if kind == RuleKind::App { t.app.id } else { t.site.id };
    plan.targets.iter().find(|t| t.key == key).map_or(0, of)
}

/// What comes out of the plan with the changes of the user. The choice for a line goes before that for a rule it follows,
/// this before the one for the whole old category, and that before the plan.
pub fn resolve(plan: &ResortPlan, ch: &Changes) -> Resolved {
    // A category that is one of the new set is named by its key.
    let as_goal = |kind: RuleKind, g: &Goal, from: i64| -> Goal {
        if plan.fresh && *g == none() {
            return none();
        }
        if plan.targets.iter().any(|t| !g.key.is_empty() && t.key == g.key) {
            return to(&g.key);
        }
        let there = g.key.is_empty() && g.category != 0 && plan.groups.iter().any(|x| x.kind == kind && x.look.id == g.category);
        let id = if there { g.category } else { from };
        let target = plan.targets.iter().find(|t| id != 0 && home_id(plan, kind, &t.key) == id);
        target.map_or(stay(id), |t| to(&t.key))
    };
    let mut out = Resolved::default();
    for (i, o) in plan.owned.iter().enumerate() {
        let group = &plan.groups[o.group];
        let goal = ch.owned.get(&i).or_else(|| ch.groups.get(&o.group)).unwrap_or(&o.goal);
        out.owned.push(PlacedOwned { goal: as_goal(group.kind, goal, group.look.id), ..Default::default() });
    }
    for (i, l) in plan.lines.iter().enumerate() {
        let kind = l.kind.categories();
        let own = if plan.groups[l.group].goes { none() } else { stay(l.from) };
        let planned = if l.sure { &l.goal } else { &own };
        let chosen = ch.lines.get(&i).or_else(|| l.follows.filter(|_| l.sure).map(|o| &out.owned[o].goal)).or_else(|| ch.groups.get(&l.group));
        let goal = as_goal(kind, chosen.unwrap_or(planned), l.from);
        let by_hand = chosen.is_some() && goal != as_goal(kind, &l.goal, l.from);
        out.lines.push(Placed { goal, by_hand, ..Default::default() });
    }

    // ---------------------------------------------------------- the categories
    let mut stays: HashSet<(RuleKind, i64)> = HashSet::new();
    let mut used: BTreeSet<(RuleKind, String)> = BTreeSet::new();
    let mut size: Vec<(usize, i64)> = vec![(0, 0); plan.groups.len()];
    let mut place = |kind: RuleKind, g: &Goal| {
        if g.key.is_empty() {
            stays.insert((kind, g.category));
        } else if home_id(plan, kind, &g.key) == 0 {
            used.insert((kind, g.key.clone()));
        }
    };
    for (i, (l, p)) in plan.lines.iter().zip(&mut out.lines).enumerate() {
        let kind = l.kind.categories();
        let left_alone = ch.lines.get(&i).or_else(|| ch.groups.get(&l.group)) == Some(&stay(l.from));
        place(kind, &p.goal);
        size[l.group].0 += 1;
        size[l.group].1 += l.seconds;
        p.moves = if p.goal.key.is_empty() { p.goal.category != l.from } else { home_id(plan, kind, &p.goal.key) != l.from || l.from == 0 };
        p.share = ch.count_sites && l.can_share && !left_alone && l.kind == ItemKind::Site && !p.goal.key.is_empty();
        if p.share {
            place(RuleKind::App, &p.goal);
        }
    }
    for (o, p) in plan.owned.iter().zip(&mut out.owned) {
        let group = &plan.groups[o.group];
        place(group.kind, &p.goal);
        p.moves = if p.goal.key.is_empty() { p.goal.category != group.look.id } else { home_id(plan, group.kind, &p.goal.key) != group.look.id };
    }
    let whole = |g: usize| match ch.groups.get(&g) {
        Some(goal) => as_goal(plan.groups[g].kind, goal, plan.groups[g].look.id).key,
        None => plan.groups[g].whole.clone(),
    };
    let is_home = |x: &Group| plan.targets.iter().any(|t| home_id(plan, x.kind, &t.key) == x.look.id);
    for (kind, key) in &used {
        let fits = |g: &usize| {
            let x = &plan.groups[*g];
            let free = x.look.id != 0 && !stays.contains(&(*kind, x.look.id)) && !is_home(x);
            x.kind == *kind && free && size[*g].0 > 0 && whole(*g) == *key
        };
        // The one with the most time, then the oldest.
        match (0..plan.groups.len()).filter(fits).max_by_key(|g| (size[*g].1, std::cmp::Reverse(plan.groups[*g].look.id))) {
            Some(group) => out.renamed.push(Renamed { group, key: key.clone() }),
            None if !out.made.contains(key) => out.made.push(key.clone()),
            None => {}
        }
    }
    let goes = |(g, x): &(usize, &Group)| {
        let empty = x.goes || (!ch.keep_empty && size[*g].0 > 0);
        x.look.id != 0 && empty && !stays.contains(&(x.kind, x.look.id)) && !is_home(x) && !out.renamed.iter().any(|r| r.group == *g)
    };
    out.removed = plan.groups.iter().enumerate().filter(goes).map(|x| x.0).collect();
    join_reminders(plan, &mut out);

    let mut items: HashMap<(bool, i64), i64> = HashMap::new();
    for (l, _) in plan.lines.iter().zip(&out.lines).filter(|(_, p)| p.moves || p.share) {
        items.insert((l.kind == ItemKind::App, l.id), l.seconds);
    }
    (out.items, out.seconds) = (items.len(), items.values().sum());
    out
}

/// Reminders of several old categories that become one: those of one of them stay, of which the limit is the longest. Two
/// that the user has set for one category stay as they are.
fn join_reminders(plan: &ResortPlan, out: &mut Resolved) {
    let mut at: BTreeMap<(RuleKind, String, i64), BTreeMap<usize, Vec<usize>>> = BTreeMap::new();
    for (i, o) in plan.owned.iter().enumerate().filter(|o| o.1.what == What::Reminder) {
        let g = &out.owned[i].goal;
        if *g == none() {
            continue;
        }
        at.entry((plan.groups[o.group].kind, g.key.clone(), g.category)).or_default().entry(o.group).or_default().push(i);
    }
    for sources in at.into_values().filter(|s| s.len() > 1) {
        let rank = |v: &[usize]| (v.iter().any(|i| plan.owned[*i].active), v.iter().map(|i| plan.owned[*i].minutes).max());
        let best = sources.iter().rev().max_by_key(|s| rank(s.1)).map(|s| *s.0);
        for i in sources.iter().filter(|s| Some(*s.0) != best).flat_map(|s| s.1) {
            (out.owned[*i].dropped, out.owned[*i].moves) = (true, true);
        }
    }
}

#[cfg(test)]
#[path = "resort_tests.rs"]
mod tests;
