//! What 重新整理全部 changes besides the category of an item, and how it goes back. Each change is one row of
//! `SortUndoModels`; like everywhere in `sort_log.rs` only what is still as Tai has set it goes back.
//!
//! | `What`     | `ItemID` | the change                                                                                 |
//! |------------|----------|--------------------------------------------------------------------------------------------|
//! | `look`     |          | an old category has become a new one: name, icon, colour ([`Repainted`])                    |
//! | `turned`   |          | nothing: a `look` of an older run. The category is one of Tai since then, see [`turned`]    |
//! | `gone`     |          | an old category was removed ([`Gone`]). The other rows name it by the negative id of this one |
//! | `rule`     | the rule | it has another category, or is out of use ([`PARKED`]). Never its text: that of a rule for   |
//! |            |          | windows can be a title                                                                     |
//! | `folder`   |          | a folder went to another category ([`Moved`]), or away when `NewCategoryID` is 0           |
//! | `switch`   |          | whether the folders of a category sort apps ([`Switched`])                                 |
//! | `link`     | see left | a class goes to another category ([`Linked`]); `NewCategoryID` 0 = to none. `ItemID` = the  |
//! |            |          | last row of `SortItemModels` at that time                                                  |
//! | `reminder` | its id   | it is for another category, or gone when `NewCategoryID` is 0 ([`Reminded`])                |
//! | `none`     | the item | the user had taken it out of its category; `Data` = its name                                |
//! | `choice`   |          | the set chosen last ([`Chosen`])                                                           |
//! | `fresh`    |          | nothing; it says that the run was 换成系统分类                                               |

use std::collections::HashSet;

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::cat_add::folders_of;
use crate::config::{Config, Reminder};
use crate::filter::process_key;
use crate::resort_apply::reminder_kind;
use crate::rules::{rule_key, RuleKind};
use crate::sort_log::{self, ItemKind, KINDS};
use crate::sorter::{exists, free_color, same, Choice, BOTH};

/// `CategoryRuleModels.CategoryID` of the rules that went with their category: nothing uses them, an undo brings them back.
pub(crate) const PARKED: i64 = -1;

/// `What` of the row that marks a run of 换成系统分类.
pub(crate) const FRESH: &str = "fresh";

// ------------------------------------------------------------------ the rows

/// How a category looks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Shape {
    pub name: String,
    pub icon: String,
    pub color: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Repainted {
    pub old: Shape,
    pub new: Shape,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Gone {
    shape: Shape,
    /// `Directories` and `IsDirectoryMath`.
    folders: String,
    on: bool,
    /// Tai had made it: the run, and how it was made.
    made: Option<(i64, Shape)>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Moved {
    pub dir: String,
    /// Its place in the list before.
    pub at: usize,
    /// The new category had it already.
    pub had: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Switched {
    pub old: bool,
    pub new: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Linked {
    pub class: String,
    /// The run the link was from, None = there was no link.
    pub batch: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Reminded {
    pub at: usize,
    pub was: Reminder,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Chosen {
    pub old: Choice,
    pub new: Choice,
}

/// Remember a change. `old` and `new`: categories.
pub(crate) fn note(c: &Connection, batch: i64, (what, kind): (&str, &str), item: i64, (old, new): (i64, i64), data: &impl Serialize) -> Result<i64> {
    c.prepare_cached("INSERT INTO SortUndoModels (BatchID, What, Kind, ItemID, OldCategoryID, NewCategoryID, Data) VALUES (?1,?2,?3,?4,?5,?6,?7)")?
        .execute(params![batch, what, kind, item, old, new, serde_json::to_string(data)?])?;
    Ok(c.last_insert_rowid())
}

struct Row {
    id: i64,
    what: String,
    kind: String,
    item: i64,
    old: i64,
    new: i64,
    data: String,
}

impl Row {
    fn of(&self) -> RuleKind {
        BOTH.into_iter().find(|k| k.name() == self.kind).unwrap_or(RuleKind::App)
    }

    /// One that cannot be read changes nothing.
    fn data<T: for<'a> Deserialize<'a>>(&self) -> Option<T> {
        serde_json::from_str(&self.data).map_err(|e| log::warn!("undo row {} ({}): {e}", self.id, self.what)).ok()
    }
}

/// The rows of a run, the last one first.
fn rows(c: &Connection, batch: i64) -> Result<Vec<Row>> {
    let mut s = c.prepare("SELECT ID, What, Kind, ItemID, OldCategoryID, NewCategoryID, Data FROM SortUndoModels WHERE BatchID=?1 ORDER BY ID DESC")?;
    let v = s.query_map([batch], |r| {
        Ok(Row { id: r.get(0)?, what: r.get(1)?, kind: r.get(2)?, item: r.get(3)?, old: r.get(4)?, new: r.get(5)?, data: r.get(6)? })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

// ------------------------------------------------------------------ categories

fn shape(c: &Connection, kind: RuleKind, id: i64) -> Result<Option<Shape>> {
    let sql = format!("SELECT COALESCE(Name,''), COALESCE(IconFile,''), COALESCE(Color,'') FROM {} WHERE ID=?1", kind.categories());
    Ok(c.query_row(&sql, [id], |r| Ok(Shape { name: r.get(0)?, icon: r.get(1)?, color: r.get(2)? })).optional()?)
}

/// Give a category another look. One that Tai has made as `from` counts as made as `to`.
pub(crate) fn paint(c: &Connection, kind: RuleKind, id: i64, from: &Shape, to: &Shape) -> Result<()> {
    c.execute(&format!("UPDATE {} SET Name=?2, IconFile=?3, Color=?4 WHERE ID=?1", kind.categories()), params![id, to.name, to.icon, to.color])?;
    c.execute(
        "UPDATE SortCategoryModels SET Name=?3, IconFile=?4, Color=?5 WHERE Kind=?1 AND CategoryID=?2 AND Name=?6 AND IconFile=?7 AND Color=?8",
        params![kind.name(), id, to.name, to.icon, to.color, from.name, from.icon, from.color],
    )?;
    Ok(())
}

/// The categories of the user that have become one of the set, name and all.
pub(crate) fn turned(c: &Connection, kind: RuleKind) -> Result<HashSet<i64>> {
    let mut s = c.prepare("SELECT NewCategoryID FROM SortUndoModels WHERE What IN ('look','turned') AND Kind=?1 AND NewCategoryID>0")?;
    let v = s.query_map([kind.name()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Remove an old category that is empty. What `sort_log.rs` knows about it stays, for [`bring_back`].
pub(crate) fn take_away(c: &Connection, batch: i64, kind: RuleKind, id: i64) -> Result<()> {
    let Some(shape) = shape(c, kind, id)? else { return Ok(()) };
    let (folders, on) = match kind {
        RuleKind::App => c.query_row("SELECT COALESCE(Directories,''), COALESCE(IsDirectoryMath,0)<>0 FROM CategoryModels WHERE ID=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?,
        RuleKind::Site => Default::default(),
    };
    let made = c
        .query_row("SELECT BatchID, Name, IconFile, Color FROM SortCategoryModels WHERE Kind=?1 AND CategoryID=?2", params![kind.name(), id], |r| {
            Ok((r.get(0)?, Shape { name: r.get(1)?, icon: r.get(2)?, color: r.get(3)? }))
        })
        .optional()?;
    let row = note(c, batch, ("gone", kind.name()), 0, (id, 0), &Gone { shape, folders, on, made })?;
    let of = sort_log::rows_of(kind);
    c.execute(&format!("UPDATE SortItemModels SET NewCategoryID=?2 WHERE {of} AND NewCategoryID=?1"), [id, -row])?;
    c.execute(&format!("UPDATE SortItemModels SET OldCategoryID=?2 WHERE {of} AND OldCategoryID=?1"), [id, -row])?;
    c.execute(
        "UPDATE SortUndoModels SET OldCategoryID=?4 WHERE BatchID=?1 AND What<>'gone' AND Kind=?2 AND OldCategoryID=?3",
        params![batch, kind.name(), id, -row],
    )?;
    c.execute("UPDATE SortUndoModels SET NewCategoryID=?3 WHERE What='turned' AND Kind=?1 AND NewCategoryID=?2", params![kind.name(), id, -row])?;
    forget(c, kind, id)?;
    c.execute(&format!("DELETE FROM {} WHERE ID=?1", kind.categories()), [id])?;
    Ok(())
}

/// Nothing may point at a category that goes, or at the id of one that comes.
fn forget(c: &Connection, kind: RuleKind, id: i64) -> Result<()> {
    match kind {
        RuleKind::App => crate::store::forget_category(c, id)?,
        RuleKind::Site => crate::web::forget_web_category(c, id)?,
    };
    Ok(())
}

/// The categories the run has made that the undo will leave: something in them is not of this run. As
/// `sort_log::undo_categories` sees it once the items are back.
fn staying(c: &Connection, batch: i64, cfg: &Config) -> Result<HashSet<(RuleKind, i64)>> {
    let rows = rows(c, batch)?;
    let mut out = HashSet::new();
    for kind in BOTH {
        let made: Vec<i64> = c
            .prepare("SELECT CategoryID FROM SortCategoryModels WHERE BatchID=?1 AND Kind=?2")?
            .query_map(params![batch, kind.name()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let unchanged = sort_log::made_categories(c, kind)?;
        let sorted = format!("SELECT EXISTS(SELECT 1 FROM SortItemModels WHERE {} AND NewCategoryID=?1 AND BatchID<>?2)", sort_log::rows_of(kind));
        for id in made {
            let of_run = |what: &str, item: i64| rows.iter().any(|r| r.what == what && r.of() == kind && r.new == id && r.item == item);
            let mut stays = !unchanged.contains(&id) || c.query_row(&sorted, [id, batch], |r| r.get::<_, bool>(0))?;
            for item in KINDS.into_iter().filter(|k| k.categories() == kind) {
                let mine: HashSet<i64> = c
                    .prepare_cached("SELECT ItemID FROM SortItemModels WHERE BatchID=?1 AND Kind=?2 AND NewCategoryID=?3")?
                    .query_map(params![batch, item.name(), id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                stays |= sort_log::members(c, item, id)?.iter().any(|i| !mine.contains(i));
            }
            stays |= sort_log::rules_in(c, kind, id)?.into_iter().any(|r| !of_run("rule", r));
            stays |= cfg.reminders.iter().any(|x| x.kind == reminder_kind(kind) && x.target_id == id && !of_run("reminder", x.id));
            if kind == RuleKind::App {
                let came: Vec<String> = rows.iter().filter(|r| r.what == "folder" && r.new == id).filter_map(|r| Some(r.data::<Moved>()?.dir)).collect();
                stays |= folders(c, id)?.iter().any(|d| !came.contains(d));
            }
            if stays {
                out.insert((kind, id));
            }
        }
    }
    Ok(out)
}

/// Names and colours of the categories, without `own` and without those that do not stay: the run has made them and they
/// are not in `staying`, or they get their old look back too.
fn taken(c: &Connection, batch: i64, kind: RuleKind, own: i64, staying: &HashSet<(RuleKind, i64)>) -> Result<Vec<(String, String)>> {
    let mut s = c.prepare(&format!(
        "SELECT c.ID, EXISTS(SELECT 1 FROM SortCategoryModels m WHERE m.BatchID=?2 AND m.Kind=?3 AND m.CategoryID=c.ID), COALESCE(c.Name,''), COALESCE(c.Color,'')
         FROM {} c WHERE c.ID<>?1
         AND NOT EXISTS(SELECT 1 FROM SortUndoModels u WHERE u.BatchID=?2 AND u.What='look' AND u.Kind=?3 AND u.NewCategoryID=c.ID)",
        kind.categories()
    ))?;
    let v: Vec<(i64, bool, String, String)> =
        s.query_map(params![own, batch, kind.name()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(v.into_iter().filter(|x| !x.1 || staying.contains(&(kind, x.0))).map(|x| (x.2, x.3)).collect())
}

/// `want`, as far as its name (or the colour of a website category) does not belong to another one meanwhile.
fn free(c: &Connection, batch: i64, kind: RuleKind, own: i64, want: Shape, staying: &HashSet<(RuleKind, i64)>) -> Result<Shape> {
    let taken = taken(c, batch, kind, own, staying)?;
    let is_free = |n: &String| !taken.iter().any(|t| same(&t.0, n));
    let name = std::iter::once(want.name.clone()).chain((2..100).map(|i| format!("{} {i}", want.name))).find(is_free).unwrap_or_else(|| want.name.clone());
    let color = if kind == RuleKind::Site && !want.color.is_empty() {
        free_color(&taken.into_iter().map(|t| t.1.to_lowercase()).collect::<HashSet<_>>(), &want.color)
    } else {
        want.color
    };
    Ok(Shape { name, color, ..want })
}

/// The categories as they were before the run: the look of those that stayed, then those that were removed. One comes
/// back with its old id, or with a new one when another category has that by now.
pub(crate) fn bring_back(c: &Connection, batch: i64, cfg: &Config) -> Result<()> {
    let rows = rows(c, batch)?;
    let staying = staying(c, batch, cfg)?;
    for r in rows.iter().filter(|r| r.what == "look") {
        let Some((x, now)) = r.data::<Repainted>().zip(shape(c, r.of(), r.new)?) else { continue };
        let old = free(c, batch, r.of(), r.new, x.old, &staying)?;
        let back = |now: String, new: &String, old: &String| if now == *new { old.clone() } else { now };
        let to = Shape {
            name: back(now.name, &x.new.name, &old.name),
            icon: back(now.icon, &x.new.icon, &old.icon),
            color: back(now.color, &x.new.color, &old.color),
        };
        paint(c, r.of(), r.new, &x.new, &to)?;
        c.execute("DELETE FROM SortUndoModels WHERE ID=?1", [r.id])?;
    }
    for r in rows.iter().filter(|r| r.what == "gone") {
        let kind = r.of();
        let x: Gone = r.data().unwrap_or_default();
        let id = exists(c, kind, r.old)?.is_none().then_some(r.old);
        c.execute(&format!("INSERT INTO {} (ID) VALUES (?1)", kind.categories()), [id])?;
        let id = c.last_insert_rowid();
        forget(c, kind, id)?;
        let want = free(c, batch, kind, id, x.shape, &staying)?;
        paint(c, kind, id, &want, &want)?;
        if kind == RuleKind::App {
            c.execute("UPDATE CategoryModels SET Directories=?2, IsDirectoryMath=?3 WHERE ID=?1", params![id, x.folders, x.on])?;
        }
        c.execute("UPDATE SortItemModels SET NewCategoryID=?2 WHERE NewCategoryID=?1", [-r.id, id])?;
        c.execute("UPDATE SortItemModels SET OldCategoryID=?2 WHERE OldCategoryID=?1", [-r.id, id])?;
        c.execute("UPDATE SortUndoModels SET OldCategoryID=?2 WHERE OldCategoryID=?1", [-r.id, id])?;
        c.execute("UPDATE SortUndoModels SET NewCategoryID=?2 WHERE What='turned' AND NewCategoryID=?1", [-r.id, id])?;
        if let Some((by, look)) = x.made {
            c.execute(
                "INSERT INTO SortCategoryModels (BatchID, Kind, CategoryID, Name, IconFile, Color) VALUES (?1,?2,?3,?4,?5,?6)",
                params![run_or(c, by, batch)?, kind.name(), id, look.name, look.icon, look.color],
            )?;
        }
    }
    Ok(())
}

/// The run `id`, or `batch` when that was taken back meanwhile: then what it has made goes with this one.
fn run_or(c: &Connection, id: i64, batch: i64) -> Result<i64> {
    let there: bool = c.query_row("SELECT ?1=0 OR EXISTS(SELECT 1 FROM SortBatchModels WHERE ID=?1)", [id], |r| r.get(0))?;
    Ok(if there { id } else { batch })
}

// ------------------------------------------------------------------ what belongs to them

pub(crate) fn folders(c: &Connection, category: i64) -> Result<Vec<String>> {
    Ok(folders_of(c.query_row("SELECT Directories FROM CategoryModels WHERE ID=?1", [category], |r| r.get(0)).optional()?.flatten()))
}

pub(crate) fn set_folders(c: &Connection, category: i64, list: &[String]) -> Result<()> {
    c.execute("UPDATE CategoryModels SET Directories=?2 WHERE ID=?1", params![category, serde_json::to_string(list)?])?;
    Ok(())
}

/// Everything but the categories and the items goes back, in `cfg` too.
pub(crate) fn undo(c: &Connection, batch: i64, cfg: &mut Config) -> Result<()> {
    for r in rows(c, batch)? {
        match r.what.as_str() {
            "rule" if r.new == PARKED && is_there_again(c, batch, r.item)? => {
                c.execute("DELETE FROM CategoryRuleModels WHERE ID=?1 AND CategoryID=?2", [r.item, PARKED])?;
            }
            "rule" => {
                c.execute("UPDATE CategoryRuleModels SET CategoryID=?2 WHERE ID=?1 AND CategoryID=?3", [r.item, r.old, r.new])?;
            }
            "folder" => {
                if let Some(x) = r.data() {
                    undo_folder(c, &r, x)?;
                }
            }
            "switch" => {
                if let Some(x) = r.data::<Switched>() {
                    c.execute(
                        "UPDATE CategoryModels SET IsDirectoryMath=?2 WHERE ID=?1 AND (COALESCE(IsDirectoryMath,0)<>0)=?3",
                        params![r.new, x.old, x.new],
                    )?;
                }
            }
            "link" => {
                if let Some(x) = r.data() {
                    undo_link(c, batch, &r, x)?;
                }
            }
            "reminder" => {
                if let Some(x) = r.data() {
                    undo_reminder(cfg, &r, x);
                }
            }
            "none" => {
                let kind = KINDS.into_iter().find(|k| k.name() == r.kind);
                if let Some((kind, name)) = kind.zip(r.data::<String>()) {
                    undo_none(c, kind, r.item, &name)?;
                }
            }
            "choice" => {
                let s = &mut cfg.sorting;
                let now = Choice { set: s.set.clone(), own: s.own.clone(), count_sites: s.count_sites };
                if let Some(x) = r.data::<Chosen>().filter(|x| x.new == now) {
                    (s.set, s.own, s.count_sites) = (x.old.set, x.old.own, x.old.count_sites);
                }
            }
            _ => {}
        }
    }
    c.execute("DELETE FROM SortUndoModels WHERE BatchID=?1", [batch])?;
    Ok(())
}

/// Whether the user has made a rule that does the same since this one is out of use: theirs counts.
fn is_there_again(c: &Connection, batch: i64, rule: i64) -> Result<bool> {
    let read = |r: &rusqlite::Row| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?));
    let mine = c.query_row("SELECT Kind, COALESCE(Pattern,''), COALESCE(Process,'') FROM CategoryRuleModels WHERE ID=?1", [rule], read).optional()?;
    let Some(mine) = mine else { return Ok(false) };
    let key = |(kind, text, process): &(String, String, String)| match kind.as_str() {
        "title" => (None, format!("{}\n{}", process_key(process), text.to_lowercase())),
        _ => {
            let (target, text) = rule_key(if kind == "site" { RuleKind::Site } else { RuleKind::App }, text);
            (Some(target), text)
        }
    };
    let mut s = c.prepare(
        "SELECT Kind, COALESCE(Pattern,''), COALESCE(Process,'') FROM CategoryRuleModels WHERE Kind=?1 AND CategoryID>=0
         AND ID NOT IN (SELECT ItemID FROM SortUndoModels WHERE What='rule' AND BatchID=?2)",
    )?;
    let others = s.query_map(params![mine.0, batch], read)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(others.iter().any(|o| key(o) == key(&mine)))
}

fn undo_folder(c: &Connection, r: &Row, x: Moved) -> Result<()> {
    if !x.had {
        let mut list = folders(c, r.new)?;
        let Some(at) = list.iter().rposition(|d| *d == x.dir) else { return Ok(()) };
        list.remove(at);
        set_folders(c, r.new, &list)?;
    }
    let mut list = folders(c, r.old)?;
    if !list.contains(&x.dir) {
        list.insert(x.at.min(list.len()), x.dir);
        set_folders(c, r.old, &list)?;
    }
    Ok(())
}

fn undo_link(c: &Connection, batch: i64, r: &Row, x: Linked) -> Result<()> {
    let now: Option<i64> = c
        .query_row("SELECT CategoryID FROM CategoryClassModels WHERE Kind=?1 AND Class=?2", params![r.kind, x.class], |r| r.get(0))
        .optional()?;
    if now != Some(r.new).filter(|id| *id != 0) {
        return Ok(());
    }
    let Some(by) = x.batch else {
        // It was new. When another run has sorted into the category since, it stays with that one (`undo_categories`).
        let sql = format!("SELECT EXISTS(SELECT 1 FROM SortItemModels WHERE {} AND NewCategoryID=?1 AND BatchID<>?2 AND ID>?3)", sort_log::rows_of(r.of()));
        if !c.query_row(&sql, [r.new, batch, r.item], |r| r.get::<_, bool>(0))? {
            c.execute("DELETE FROM CategoryClassModels WHERE Kind=?1 AND Class=?2", params![r.kind, x.class])?;
        }
        return Ok(());
    };
    c.execute(
        "INSERT OR REPLACE INTO CategoryClassModels (Kind, Class, CategoryID, BatchID) VALUES (?1,?2,?3,?4)",
        params![r.kind, x.class, r.old, run_or(c, by, batch)?],
    )?;
    Ok(())
}

/// The limit and the switch stay as they are now.
fn undo_reminder(cfg: &mut Config, r: &Row, x: Reminded) {
    let all = &mut cfg.reminders;
    match all.iter_mut().find(|a| a.id == r.item) {
        Some(now) if r.new != 0 && now.kind == x.was.kind && now.target_id == r.new => (now.target_id, now.name) = (r.old, x.was.name),
        None if r.new == 0 => all.insert(x.at.min(all.len()), Reminder { target_id: r.old, ..x.was }),
        _ => {}
    }
}

fn undo_none(c: &Connection, kind: ItemKind, item: i64, name: &str) -> Result<()> {
    if matches!(sort_log::current(c, kind, item)?, Some((n, 0)) if n == name) {
        c.execute("INSERT OR REPLACE INTO SortNoneModels (Kind, ItemID, Name) VALUES (?1,?2,?3)", params![kind.name(), item, name])?;
    }
    Ok(())
}

// ------------------------------------------------------------------ clean-up

/// A new run starts: those before it cannot be taken back any more.
pub(crate) fn let_go(c: &Connection) -> Result<()> {
    c.execute_batch(
        "UPDATE SortBatchModels SET Kind='past' WHERE Kind='all';
         UPDATE SortUndoModels SET What='turned', OldCategoryID=0, Data='' WHERE What='look' AND BatchID IN (SELECT ID FROM SortBatchModels WHERE Kind='past');
         DELETE FROM SortUndoModels WHERE What NOT IN ('gone','turned') AND BatchID IN (SELECT ID FROM SortBatchModels WHERE Kind='past');",
    )?;
    drop_parked(c)?;
    drop_unused(c)
}

/// The rules out of use that no undo brings back.
pub(crate) fn drop_parked(c: &Connection) -> Result<()> {
    c.execute(
        "DELETE FROM CategoryRuleModels WHERE CategoryID=?1 AND ID NOT IN (SELECT ItemID FROM SortUndoModels WHERE What='rule' AND NewCategoryID=?1)",
        [PARKED],
    )?;
    Ok(())
}

/// The removed categories of older runs that no row names.
fn drop_unused(c: &Connection) -> Result<()> {
    c.execute(
        "DELETE FROM SortUndoModels WHERE What='gone' AND BatchID IN (SELECT ID FROM SortBatchModels WHERE Kind='past')
         AND -ID NOT IN (SELECT OldCategoryID FROM SortItemModels) AND -ID NOT IN (SELECT NewCategoryID FROM SortItemModels)",
        [],
    )?;
    c.execute("DELETE FROM SortUndoModels WHERE What='turned' AND NewCategoryID<0 AND -NewCategoryID NOT IN (SELECT ID FROM SortUndoModels WHERE What='gone')", [])?;
    Ok(())
}

/// Part of [`sort_log::tidy`]: rows that name a run, a category or a rule that is not there.
pub(crate) fn tidy(c: &Connection) -> Result<()> {
    let gone = "(SELECT -ID FROM SortUndoModels WHERE What='gone')";
    c.execute_batch(&format!(
        "DELETE FROM SortUndoModels WHERE BatchID NOT IN (SELECT ID FROM SortBatchModels);
         DELETE FROM SortItemModels WHERE NewCategoryID<0 AND NewCategoryID NOT IN {gone};
         UPDATE SortItemModels SET OldCategoryID=0 WHERE OldCategoryID<0 AND OldCategoryID NOT IN {gone};
         DELETE FROM SortUndoModels WHERE OldCategoryID<0 AND OldCategoryID NOT IN {gone};
         DELETE FROM SortUndoModels WHERE What='rule' AND ItemID NOT IN (SELECT ID FROM CategoryRuleModels);"
    ))?;
    for kind in BOTH {
        let cats = format!("(SELECT ID FROM {})", kind.categories());
        c.execute(
            &format!(
                "DELETE FROM SortUndoModels WHERE Kind=?1 AND What<>'gone'
                 AND ((OldCategoryID>0 AND OldCategoryID NOT IN {cats}) OR (NewCategoryID>0 AND NewCategoryID NOT IN {cats}))"
            ),
            [kind.name()],
        )?;
    }
    drop_unused(c)
}
