//! What Tai has sorted by itself, and how it is taken back (`Sort…Models`, `CategoryClassModels`; 1.x never reads them).
//!
//! Every category Tai sets is one row of `SortItemModels`: the item, the category before and the one Tai chose. An app
//! has one category; a website has two that do not depend on each other, its website category and the app category its
//! time counts in. So there are three kinds of rows ([`ItemKind`]). An item with a category and no row was sorted by
//! hand, and so was everything from before these tables.
//!
//! Undo ([`Db::undo_sort`]) sets the category back where it is still the one Tai has set, and touches nothing else of an
//! app or website. The rows of one item are a chain, oldest first: taking an older batch back shortens the chain.
//!
//! A choice by hand deletes the rows of the item ([`by_hand`]). SQLite gives the ids of deleted rows out again, so
//! whoever deletes a category, an app or a website tells this module; [`tidy`] finds the rest at the start.

use anyhow::{bail, Result};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::config::{Config, ReminderKind};
use crate::db::{fmt_dt, Db};
use crate::resort_undo::{self, FRESH};
use crate::rules::RuleKind;

/// `SortBatchModels`: one run. `Items` = how many it sorted.
/// `SortItemModels`: see above. `ByHand` = the user picked the category in the list of the run.
/// `SortNoneModels`: items Tai had sorted and the user has put back to no category.
/// `SortCategoryModels`: the categories a run has made, as they were made.
/// `CategoryClassModels`: the category a class of the library goes to. 0 = the user has deleted it.
/// `SortUndoModels`: what 重新整理全部 has changed besides, see `resort_undo.rs`. A category it has removed is a row there;
/// `SortItemModels` names it by the negative id of that row, because SQLite gives its own id out again.
pub(crate) const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS "SortBatchModels" ([ID] INTEGER PRIMARY KEY,[Kind] nvarchar NOT NULL,[At] datetime NOT NULL,[Items] INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "SortItemModels" ([ID] INTEGER PRIMARY KEY,[BatchID] INTEGER NOT NULL,[Kind] nvarchar NOT NULL,[ItemID] INTEGER NOT NULL,[Name] nvarchar NOT NULL,[OldCategoryID] INTEGER NOT NULL DEFAULT 0,[NewCategoryID] INTEGER NOT NULL,[Class] nvarchar NOT NULL DEFAULT '',[Reason] nvarchar NOT NULL DEFAULT '',[ByHand] INTEGER NOT NULL DEFAULT 0,UNIQUE (Kind,ItemID,BatchID));
CREATE TABLE IF NOT EXISTS "SortNoneModels" ([Kind] nvarchar NOT NULL,[ItemID] INTEGER NOT NULL,[Name] nvarchar NOT NULL,PRIMARY KEY (Kind,ItemID)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS "SortCategoryModels" ([ID] INTEGER PRIMARY KEY,[BatchID] INTEGER NOT NULL,[Kind] nvarchar NOT NULL,[CategoryID] INTEGER NOT NULL,[Name] nvarchar NOT NULL,[IconFile] nvarchar NOT NULL,[Color] nvarchar NOT NULL);
CREATE TABLE IF NOT EXISTS "CategoryClassModels" ([Kind] nvarchar NOT NULL,[Class] nvarchar NOT NULL,[CategoryID] INTEGER NOT NULL,[BatchID] INTEGER NOT NULL DEFAULT 0,PRIMARY KEY (Kind,Class)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS "SortUndoModels" ([ID] INTEGER PRIMARY KEY,[BatchID] INTEGER NOT NULL,[What] nvarchar NOT NULL,[Kind] nvarchar NOT NULL DEFAULT '',[ItemID] INTEGER NOT NULL DEFAULT 0,[OldCategoryID] INTEGER NOT NULL DEFAULT 0,[NewCategoryID] INTEGER NOT NULL DEFAULT 0,[Data] nvarchar NOT NULL DEFAULT '');
"#;

/// Condition for a category (`c`, of the kind `?`) that Tai has made and nobody has changed.
fn untouched(kind: RuleKind) -> String {
    format!(
        "EXISTS(SELECT 1 FROM SortCategoryModels m WHERE m.Kind='{}' AND m.CategoryID=c.ID AND m.Name=COALESCE(c.Name,'')
         AND m.IconFile=COALESCE(c.IconFile,'') AND m.Color=COALESCE(c.Color,''))",
        kind.name()
    )
}

/// Whether there is a category that the user has made or changed.
pub(crate) fn has_own_categories(c: &Connection) -> Result<bool> {
    for kind in [RuleKind::App, RuleKind::Site] {
        let sql = format!("SELECT EXISTS(SELECT 1 FROM {} c WHERE NOT {})", kind.categories(), untouched(kind));
        if c.query_row(&sql, [], |r| r.get(0))? {
            return Ok(true);
        }
    }
    Ok(false)
}

// ------------------------------------------------------------------ one assignment

/// What a category is set of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    App,
    Site,
    /// A website whose time counts in an app category.
    Share,
}

pub(crate) const KINDS: [ItemKind; 3] = [ItemKind::App, ItemKind::Site, ItemKind::Share];

impl ItemKind {
    /// `SortItemModels.Kind`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ItemKind::App => "app",
            ItemKind::Site => "site",
            ItemKind::Share => "share",
        }
    }

    /// Whose categories it is put into.
    pub(crate) fn categories(self) -> RuleKind {
        match self {
            ItemKind::App | ItemKind::Share => RuleKind::App,
            ItemKind::Site => RuleKind::Site,
        }
    }

    /// The category of the row `i` of a `Sort…` table as it is now, 0 = none. NULL when the item is gone.
    fn now(self) -> &'static str {
        match self {
            ItemKind::App => "(SELECT COALESCE(a.CategoryID,0) FROM AppModels a WHERE a.ID=i.ItemID AND a.Name=i.Name COLLATE NOCASE)",
            ItemKind::Site => "(SELECT COALESCE(s.CategoryID,0) FROM WebSiteModels s WHERE s.ID=i.ItemID AND s.Domain=i.Name COLLATE NOCASE)",
            ItemKind::Share => {
                "(SELECT COALESCE((SELECT m.CategoryID FROM SiteAppCategoryModels m WHERE m.SiteID=s.ID),0)
                  FROM WebSiteModels s WHERE s.ID=i.ItemID AND s.Domain=i.Name COLLATE NOCASE)"
            }
        }
    }
}

/// Name and category of an item; 0 = none, also when its category is gone. None = there is no such item.
pub(crate) fn current(c: &Connection, kind: ItemKind, item: i64) -> Result<Option<(String, i64)>> {
    let sql = match kind {
        ItemKind::App => "SELECT COALESCE(i.Name,''), COALESCE((SELECT ID FROM CategoryModels WHERE ID=i.CategoryID),0) FROM AppModels i WHERE i.ID=?1",
        ItemKind::Site => {
            "SELECT COALESCE(i.Domain,''), COALESCE((SELECT ID FROM WebSiteCategoryModels WHERE ID=i.CategoryID),0) FROM WebSiteModels i WHERE i.ID=?1"
        }
        ItemKind::Share => {
            "SELECT COALESCE(i.Domain,''), COALESCE((SELECT c.ID FROM SiteAppCategoryModels m JOIN CategoryModels c ON c.ID=m.CategoryID WHERE m.SiteID=i.ID),0)
             FROM WebSiteModels i WHERE i.ID=?1"
        }
    };
    Ok(c.prepare_cached(sql)?.query_row([item], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

/// Set the category of an item and nothing else.
pub(crate) fn set(c: &Connection, kind: ItemKind, item: i64, category: i64) -> Result<()> {
    match kind {
        ItemKind::App => c.prepare_cached("UPDATE AppModels SET CategoryID=?2 WHERE ID=?1")?.execute([item, category])?,
        ItemKind::Site => c.prepare_cached("UPDATE WebSiteModels SET CategoryID=?2 WHERE ID=?1")?.execute([item, category])?,
        ItemKind::Share if category == 0 => c.prepare_cached("DELETE FROM SiteAppCategoryModels WHERE SiteID=?1")?.execute([item])?,
        ItemKind::Share => c
            .prepare_cached("INSERT OR REPLACE INTO SiteAppCategoryModels (SiteID, CategoryID) SELECT ID, ?2 FROM WebSiteModels WHERE ID=?1")?
            .execute([item, category])?,
    };
    Ok(())
}

/// Where the category of an item comes from when Tai has set it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Origin {
    pub batch: i64,
    pub class: String,
    pub reason: String,
    /// The user picked it in the list of the run.
    pub by_hand: bool,
}

/// None = the item has no category, or the user has set it.
pub(crate) fn origin(c: &Connection, kind: ItemKind, item: i64) -> Result<Option<Origin>> {
    Ok(last_put(c, kind, item)?.filter(|p| p.1 != 0).map(|p| p.0))
}

/// The last thing Tai has done with an item, as far as it still holds: also that it has no category (0) since then.
fn last_put(c: &Connection, kind: ItemKind, item: i64) -> Result<Option<(Origin, i64)>> {
    let sql = format!(
        "SELECT i.BatchID, i.Class, i.Reason, i.ByHand, i.NewCategoryID=COALESCE({},-1), i.NewCategoryID FROM SortItemModels i
         WHERE i.Kind=?1 AND i.ItemID=?2 ORDER BY i.ID DESC LIMIT 1",
        kind.now()
    );
    let row = c
        .prepare_cached(&sql)?
        .query_row(params![kind.name(), item], |r| {
            let origin = Origin { batch: r.get(0)?, class: r.get(1)?, reason: r.get(2)?, by_hand: r.get(3)? };
            Ok((origin, r.get(5)?, r.get::<_, bool>(4)?))
        })
        .optional()?;
    Ok(row.filter(|r| r.2).map(|r| (r.0, r.1)))
}

/// The items of [`is_free`].
pub(crate) fn free_items(c: &Connection, kind: ItemKind) -> Result<std::collections::HashSet<i64>> {
    let mut s = c.prepare(&format!(
        "SELECT i.ItemID FROM SortItemModels i WHERE i.Kind=?1 AND i.ByHand=0 AND {}=i.NewCategoryID
         AND NOT EXISTS(SELECT 1 FROM SortItemModels n WHERE n.Kind=i.Kind AND n.ItemID=i.ItemID AND n.ID>i.ID)",
        kind.now()
    ))?;
    let v = s.query_map([kind.name()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// The items of [`is_none_on_purpose`].
pub(crate) fn none_on_purpose(c: &Connection, kind: ItemKind) -> Result<std::collections::HashSet<i64>> {
    let mut s = c.prepare(&format!("SELECT i.ItemID FROM SortNoneModels i WHERE i.Kind=?1 AND {} IS NOT NULL", kind.now()))?;
    let v = s.query_map([kind.name()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Everything the library has sorted: name -> class and reason.
pub(crate) fn sorted_by_tai(c: &Connection, kind: ItemKind) -> Result<std::collections::BTreeMap<String, (String, String)>> {
    let mut s = c.prepare(&format!(
        "SELECT i.Name, i.Class, i.Reason FROM SortItemModels i WHERE i.Kind=?1 AND i.ByHand=0 AND i.NewCategoryID>0 AND {}=i.NewCategoryID
         AND NOT EXISTS(SELECT 1 FROM SortItemModels n WHERE n.Kind=i.Kind AND n.ItemID=i.ItemID AND n.ID>i.ID) ORDER BY i.Name",
        kind.now()
    ))?;
    let v = s.query_map([kind.name()], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// The library has chosen the category and the user has not confirmed it one by one: a choice by hand from elsewhere
/// goes before it, and nothing else follows it.
pub(crate) fn is_free(c: &Connection, kind: ItemKind, item: i64) -> Result<bool> {
    Ok(origin(c, kind, item)?.is_some_and(|o| !o.by_hand))
}

/// The user has taken the category away that Tai had set.
pub(crate) fn is_none_on_purpose(c: &Connection, kind: ItemKind, item: i64) -> Result<bool> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM SortNoneModels i WHERE i.Kind=?1 AND i.ItemID=?2 AND {} IS NOT NULL)", kind.now());
    Ok(c.prepare_cached(&sql)?.query_row(params![kind.name(), item], |r| r.get(0))?)
}

fn forget_item(c: &Connection, kind: ItemKind, item: i64) -> Result<()> {
    c.prepare_cached("DELETE FROM SortItemModels WHERE Kind=?1 AND ItemID=?2")?.execute(params![kind.name(), item])?;
    c.prepare_cached("DELETE FROM SortNoneModels WHERE Kind=?1 AND ItemID=?2")?.execute(params![kind.name(), item])?;
    Ok(())
}

/// The user sets the category of an item: it is out of Tai's hands. Without a category (0) it stays that way when Tai
/// had set the one before.
pub(crate) fn by_hand(c: &Connection, kind: ItemKind, item: i64, category: i64) -> Result<()> {
    let had = origin(c, kind, item)?.is_some() || is_none_on_purpose(c, kind, item)?;
    forget_item(c, kind, item)?;
    set(c, kind, item, category)?;
    if had && category == 0 {
        if let Some((name, _)) = current(c, kind, item)? {
            c.execute("INSERT OR REPLACE INTO SortNoneModels (Kind, ItemID, Name) VALUES (?1,?2,?3)", params![kind.name(), item, name])?;
        }
    }
    Ok(())
}

/// [`by_hand`] for one of the two categories of a website.
pub(crate) fn site_by_hand(c: &Connection, kind: ItemKind, site: i64, category: i64) -> Result<()> {
    by_hand(c, kind, site, category)?;
    follow(c, kind, site, category)
}

/// One of the two categories of a website was chosen by hand. When Tai has set the other one, it follows to the
/// category of the same class or name. Without one, a website stops counting in the app category it was just taken out of; its
/// website category stays.
pub(crate) fn follow(c: &Connection, kind: ItemKind, site: i64, category: i64) -> Result<()> {
    let other = if kind == ItemKind::Site { ItemKind::Share } else { ItemKind::Site };
    if origin(c, other, site)?.is_none() {
        return Ok(());
    }
    match partner(c, kind.categories(), category)? {
        Some(to) => by_hand(c, other, site, to),
        None if other == ItemKind::Share => take_out(c, other, site),
        None => Ok(()),
    }
}

/// Take a category away that Tai has set, as if it had never been.
pub(crate) fn take_out(c: &Connection, kind: ItemKind, item: i64) -> Result<()> {
    if origin(c, kind, item)?.is_some() {
        forget_item(c, kind, item)?;
        set(c, kind, item, 0)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ classes and categories

/// The website category of the same class as an app category, else of the same name, and the other way round.
pub(crate) fn partner(c: &Connection, kind: RuleKind, category: i64) -> Result<Option<i64>> {
    let linked = c
        .prepare_cached(
            "SELECT o.CategoryID FROM CategoryClassModels m JOIN CategoryClassModels o ON o.Class=m.Class AND o.Kind<>m.Kind
             WHERE m.Kind=?1 AND m.CategoryID=?2 AND m.CategoryID>0 AND o.CategoryID>0 ORDER BY m.Class LIMIT 1",
        )?
        .query_row(params![kind.name(), category], |r| r.get(0))
        .optional()?;
    if linked.is_some() {
        return Ok(linked);
    }
    let other = if kind == RuleKind::Site { RuleKind::App } else { RuleKind::Site };
    let named = c
        .prepare_cached(&format!(
            "SELECT o.ID FROM {} o JOIN {} m ON TRIM(o.Name)=TRIM(m.Name) COLLATE NOCASE WHERE m.ID=?1 AND TRIM(m.Name)<>'' ORDER BY o.ID LIMIT 1",
            other.categories(),
            kind.categories()
        ))?
        .query_row([category], |r| r.get(0))
        .optional()?;
    Ok(named)
}

/// `(kind, class) -> category`; 0 = the user has deleted it.
pub(crate) fn links(c: &Connection) -> Result<std::collections::HashMap<(RuleKind, String), i64>> {
    let mut out = std::collections::HashMap::new();
    for kind in [RuleKind::App, RuleKind::Site] {
        let mut s = c.prepare_cached("SELECT Class, CategoryID FROM CategoryClassModels WHERE Kind=?1")?;
        let mut rows = s.query([kind.name()])?;
        while let Some(r) = rows.next()? {
            out.insert((kind, r.get(0)?), r.get(1)?);
        }
    }
    Ok(out)
}

/// The categories Tai has made, also those the user has changed since: `category -> (class, unchanged)`.
pub(crate) fn made_classes(c: &Connection, kind: RuleKind) -> Result<std::collections::HashMap<i64, (String, bool)>> {
    let mut s = c.prepare(&format!(
        "SELECT c.ID, (SELECT MIN(l.Class) FROM CategoryClassModels l WHERE l.Kind=?1 AND l.CategoryID=c.ID) class, {}
         FROM {} c WHERE class IS NOT NULL AND EXISTS(SELECT 1 FROM SortCategoryModels m WHERE m.Kind=?1 AND m.CategoryID=c.ID)",
        untouched(kind),
        kind.categories()
    ))?;
    let v = s.query_map([kind.name()], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// The categories the user has seen as part of the new set, with their classes: Tai has made them, or 重新整理全部 has put
/// them there. What is in one of them by hand was put there on purpose.
pub(crate) fn settled(c: &Connection, kind: RuleKind) -> Result<std::collections::HashMap<i64, Vec<String>>> {
    let mut s = c.prepare(
        "SELECT l.CategoryID, l.Class FROM CategoryClassModels l WHERE l.Kind=?1 AND l.CategoryID>0
         AND (EXISTS(SELECT 1 FROM SortBatchModels b WHERE b.ID=l.BatchID AND b.Kind IN ('all','past'))
              OR EXISTS(SELECT 1 FROM SortCategoryModels m WHERE m.Kind=l.Kind AND m.CategoryID=l.CategoryID)) ORDER BY l.Class",
    )?;
    let mut rows = s.query([kind.name()])?;
    let mut out: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
    while let Some(r) = rows.next()? {
        out.entry(r.get(0)?).or_default().push(r.get(1)?);
    }
    Ok(out)
}

/// The category here for a class such as `dev.code`: that of a link for just this class, else that of its first half.
/// A link can stand for several (`dev+office`).
pub(crate) fn linked(links: &std::collections::HashMap<(RuleKind, String), i64>, kind: RuleKind, class: &str) -> Option<i64> {
    let find = |want: &str| links.iter().filter(|((k, key), id)| *k == kind && **id > 0 && key.split('+').any(|x| x == want)).map(|l| *l.1).min();
    find(class).or_else(|| find(class.split('.').next().unwrap_or_default()))
}

/// The class goes to this category from now on.
pub(crate) fn link(c: &Connection, batch: i64, kind: RuleKind, class: &str, category: i64) -> Result<()> {
    c.execute(
        "INSERT INTO CategoryClassModels (Kind, Class, CategoryID, BatchID) VALUES (?1,?2,?3,?4)
         ON CONFLICT (Kind, Class) DO UPDATE SET CategoryID=excluded.CategoryID, BatchID=excluded.BatchID WHERE CategoryID<>excluded.CategoryID",
        params![kind.name(), class, category, batch],
    )?;
    Ok(())
}

/// Remember that the run has made this category.
pub(crate) fn made(c: &Connection, batch: i64, kind: RuleKind, category: i64) -> Result<()> {
    c.execute(
        &format!(
            "INSERT INTO SortCategoryModels (BatchID, Kind, CategoryID, Name, IconFile, Color)
             SELECT ?1, ?2, ID, COALESCE(Name,''), COALESCE(IconFile,''), COALESCE(Color,'') FROM {} WHERE ID=?3",
            kind.categories()
        ),
        params![batch, kind.name(), category],
    )?;
    Ok(())
}

/// Categories Tai has made and nobody has changed.
pub(crate) fn made_categories(c: &Connection, kind: RuleKind) -> Result<std::collections::HashSet<i64>> {
    let mut s = c.prepare(&format!("SELECT c.ID FROM {} c WHERE {}", kind.categories(), untouched(kind)))?;
    let v = s.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Condition for the rows of `SortItemModels` with categories of this kind.
pub(crate) fn rows_of(kind: RuleKind) -> &'static str {
    match kind {
        RuleKind::App => "Kind IN ('app','share')",
        RuleKind::Site => "Kind='site'",
    }
}

/// What is in a category.
pub(crate) fn members(c: &Connection, kind: ItemKind, category: i64) -> Result<Vec<i64>> {
    let sql = match kind {
        ItemKind::App => "SELECT ID FROM AppModels WHERE CategoryID=?1",
        ItemKind::Site => "SELECT ID FROM WebSiteModels WHERE CategoryID=?1",
        ItemKind::Share => "SELECT m.SiteID FROM SiteAppCategoryModels m JOIN WebSiteModels s ON s.ID=m.SiteID WHERE m.CategoryID=?1",
    };
    let v = c.prepare_cached(sql)?.query_map([category], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// The rules of a category, also those for windows.
pub(crate) fn rules_in(c: &Connection, kind: RuleKind, category: i64) -> Result<Vec<i64>> {
    let kinds = if kind == RuleKind::App { "'app','title'" } else { "'site'" };
    let mut s = c.prepare(&format!("SELECT ID FROM CategoryRuleModels WHERE Kind IN ({kinds}) AND CategoryID=?1"))?;
    let v = s.query_map([category], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// The category `id` is gone, or it is new and has the id of one that is gone. What Tai had put into it is without a
/// category now, and Tai does not make it again by itself.
pub(crate) fn forget_category(c: &Connection, kind: RuleKind, id: i64) -> Result<()> {
    let of = rows_of(kind);
    c.execute(&format!("DELETE FROM SortItemModels WHERE {of} AND NewCategoryID=?1"), [id])?;
    c.execute(&format!("UPDATE SortItemModels SET OldCategoryID=0 WHERE {of} AND OldCategoryID=?1"), [id])?;
    c.execute("DELETE FROM SortCategoryModels WHERE Kind=?1 AND CategoryID=?2", params![kind.name(), id])?;
    c.execute("UPDATE CategoryClassModels SET CategoryID=0, BatchID=0 WHERE Kind=?1 AND CategoryID=?2", params![kind.name(), id])?;
    c.execute("DELETE FROM SortUndoModels WHERE Kind=?1 AND What<>'gone' AND (OldCategoryID=?2 OR NewCategoryID=?2)", params![kind.name(), id])?;
    Ok(())
}

/// A rule was added: it can have the id of one that is gone.
pub(crate) fn new_rule(c: &Connection, id: i64) -> Result<()> {
    c.prepare_cached("DELETE FROM SortUndoModels WHERE What='rule' AND ItemID=?1")?.execute([id])?;
    Ok(())
}

/// The app has another name now, which differs only by case.
pub(crate) fn app_renamed(c: &Connection, app: i64, name: &str) -> Result<()> {
    c.execute("UPDATE SortItemModels SET Name=?2 WHERE Kind='app' AND ItemID=?1", params![app, name])?;
    c.execute("UPDATE SortNoneModels SET Name=?2 WHERE Kind='app' AND ItemID=?1", params![app, name])?;
    Ok(())
}

/// The app `s` was merged into `t`. `from_source`: `t` has the category of `s` now.
pub(crate) fn app_merged(c: &Connection, s: i64, t: i64, from_source: bool) -> Result<()> {
    // Neither has a category, and `s` had one until a run of Tai: `t` gets it when that is taken back.
    let waits = || -> Result<bool> {
        let known: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM SortItemModels WHERE Kind='app' AND ItemID=?1)", [t], |r| r.get(0))?;
        let open = current(c, ItemKind::App, t)?.is_some_and(|x| x.1 == 0) && !is_none_on_purpose(c, ItemKind::App, t)?;
        Ok(!known && open && last_put(c, ItemKind::App, s)?.is_some_and(|x| x.1 == 0))
    };
    if from_source || waits()? {
        forget_item(c, ItemKind::App, t)?;
        c.execute(
            "UPDATE SortItemModels SET ItemID=?2, Name=(SELECT COALESCE(Name,'') FROM AppModels WHERE ID=?2) WHERE Kind='app' AND ItemID=?1",
            [s, t],
        )?;
    }
    forget_item(c, ItemKind::App, s)?;
    Ok(())
}

// ------------------------------------------------------------------ runs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BatchKind {
    /// 整理未分类
    Unsorted,
    /// New apps and websites, since the switch is on. There is at most one.
    Auto,
    /// Came in with an import: Tai had sorted it there.
    Import,
    /// 重新整理全部. Only the last one can be taken back; those before are `past`.
    All,
}

impl BatchKind {
    fn name(self) -> &'static str {
        match self {
            BatchKind::Unsorted => "unsorted",
            BatchKind::Auto => "auto",
            BatchKind::Import => "import",
            BatchKind::All => "all",
        }
    }

    fn of(name: &str) -> Option<Self> {
        [BatchKind::Unsorted, BatchKind::Auto, BatchKind::Import, BatchKind::All].into_iter().find(|k| k.name() == name)
    }
}

/// The id of a new run; of the one there is for [`BatchKind::Auto`].
pub(crate) fn open_batch(c: &Connection, kind: BatchKind) -> Result<i64> {
    if kind == BatchKind::Auto {
        let id = c.query_row("SELECT MIN(ID) FROM SortBatchModels WHERE Kind=?1", [kind.name()], |r| r.get::<_, Option<i64>>(0))?;
        if let Some(id) = id {
            return Ok(id);
        }
    }
    c.execute("INSERT INTO SortBatchModels (Kind, At) VALUES (?1,?2)", params![kind.name(), fmt_dt(Local::now().naive_local())])?;
    Ok(c.last_insert_rowid())
}

/// A category to set, and why.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Put<'a> {
    pub kind: ItemKind,
    pub item: i64,
    pub category: i64,
    pub class: &'a str,
    pub reason: &'a str,
    pub by_hand: bool,
}

/// Set a category as part of a run, 0 = none. False = it has it already, or there is no such item.
pub(crate) fn put(c: &Connection, batch: i64, p: &Put) -> Result<bool> {
    put_or_note(c, batch, p, false)
}

/// [`put`]. `note`: also when it has the category already, because the category itself has become another one.
pub(crate) fn put_or_note(c: &Connection, batch: i64, p: &Put, note: bool) -> Result<bool> {
    let Some((name, old)) = current(c, p.kind, p.item)? else { return Ok(false) };
    if old == p.category && !note {
        return Ok(false);
    }
    // 1.x has changed it, or its category is gone: the rows from before are no part of this.
    if last_put(c, p.kind, p.item)?.is_none() {
        forget_item(c, p.kind, p.item)?;
    }
    set(c, p.kind, p.item, p.category)?;
    c.prepare_cached("DELETE FROM SortNoneModels WHERE Kind=?1 AND ItemID=?2")?.execute(params![p.kind.name(), p.item])?;
    c.prepare_cached(
        "INSERT INTO SortItemModels (BatchID, Kind, ItemID, Name, OldCategoryID, NewCategoryID, Class, Reason, ByHand) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT (Kind, ItemID, BatchID) DO UPDATE SET NewCategoryID=excluded.NewCategoryID, Class=excluded.Class, Reason=excluded.Reason, ByHand=excluded.ByHand",
    )?
    .execute(params![batch, p.kind.name(), p.item, name, old, p.category, p.class, p.reason, p.by_hand])?;
    Ok(true)
}

/// The run has sorted `items` apps and websites. One that did nothing goes.
pub(crate) fn close_batch(c: &Connection, batch: i64, items: usize) -> Result<()> {
    c.execute("UPDATE SortBatchModels SET Items=Items+?2 WHERE ID=?1", params![batch, items as i64])?;
    drop_empty_batches(c)
}

/// Apps and websites; one with both of its categories set is one.
const COUNT: &str = "COUNT(DISTINCT (CASE i.Kind WHEN 'app' THEN 'a' ELSE 's' END)||i.ItemID)";

/// One of 重新整理全部 also stays for its links: [`settled`] looks at them.
fn drop_empty_batches(c: &Connection) -> Result<()> {
    c.execute(
        "DELETE FROM SortBatchModels WHERE ID NOT IN (SELECT BatchID FROM SortItemModels) AND ID NOT IN (SELECT BatchID FROM SortCategoryModels)
         AND ID NOT IN (SELECT BatchID FROM SortUndoModels) AND NOT (Kind IN ('all','past') AND ID IN (SELECT BatchID FROM CategoryClassModels))",
        [],
    )?;
    Ok(())
}

/// Remove what points at nothing, or at something that has changed since: 1.x does not know these tables. Runs when the
/// database is opened and after its content was replaced.
pub(crate) fn tidy(c: &Connection) -> Result<()> {
    resort_undo::drop_parked(c)?;
    let used = "SELECT EXISTS(SELECT 1 FROM SortBatchModels) OR EXISTS(SELECT 1 FROM SortItemModels) OR EXISTS(SELECT 1 FROM SortNoneModels)
                OR EXISTS(SELECT 1 FROM SortCategoryModels) OR EXISTS(SELECT 1 FROM CategoryClassModels)";
    if !c.query_row(used, [], |r| r.get::<_, bool>(0))? {
        return Ok(());
    }
    resort_undo::tidy(c)?;
    resort_undo::drop_parked(c)?;
    for kind in KINDS {
        let (k, now, cats) = (kind.name(), kind.now(), kind.categories().categories());
        c.execute_batch(&format!(
            "DELETE FROM SortItemModels AS i WHERE i.Kind='{k}' AND ({now} IS NULL
               OR i.BatchID NOT IN (SELECT ID FROM SortBatchModels) OR (i.NewCategoryID>0 AND i.NewCategoryID NOT IN (SELECT ID FROM {cats})));
             UPDATE SortItemModels SET OldCategoryID=0 WHERE Kind='{k}' AND OldCategoryID>0 AND OldCategoryID NOT IN (SELECT ID FROM {cats});
             DELETE FROM SortItemModels AS i WHERE i.Kind='{k}' AND {now}<>
               (SELECT t.NewCategoryID FROM SortItemModels t WHERE t.Kind=i.Kind AND t.ItemID=i.ItemID ORDER BY t.ID DESC LIMIT 1);
             DELETE FROM SortNoneModels AS i WHERE i.Kind='{k}' AND ({now} IS NULL OR {now} IN (SELECT ID FROM {cats}));"
        ))?;
    }
    for kind in [RuleKind::App, RuleKind::Site] {
        let (k, cats) = (kind.name(), kind.categories());
        c.execute_batch(&format!(
            "DELETE FROM SortCategoryModels WHERE Kind='{k}' AND CategoryID NOT IN (SELECT ID FROM {cats});
             UPDATE CategoryClassModels SET CategoryID=0, BatchID=0 WHERE Kind='{k}' AND CategoryID<>0 AND CategoryID NOT IN (SELECT ID FROM {cats});"
        ))?;
    }
    drop_empty_batches(c)
}

// ------------------------------------------------------------------ undo

/// A run that can be taken back.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortBatch {
    pub id: i64,
    pub kind: BatchKind,
    /// `yyyy-MM-dd HH:mm:ss`; for [`BatchKind::Auto`] when it began.
    pub at: String,
    /// Apps and websites that are still where Tai has put them.
    pub items: i64,
    /// Of [`BatchKind::All`]: it was 换成系统分类.
    pub fresh: bool,
}

/// What an undo did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    pub kind: BatchKind,
    /// Apps and websites that went back.
    pub items: i64,
    /// Those the user has changed since: they stay.
    pub kept: i64,
    /// Those that were sorted again since, by another run: they stay too.
    pub later: i64,
    /// Categories that were made for it and are gone.
    pub categories: i64,
}

/// The categories of a kind with a reminder: they stay.
fn reminded(cfg: &Config, kind: RuleKind) -> Vec<i64> {
    let of = if kind == RuleKind::App { ReminderKind::Category } else { ReminderKind::SiteCategory };
    cfg.reminders.iter().filter(|r| r.kind == of).map(|r| r.target_id).collect()
}

struct Row {
    id: i64,
    kind: ItemKind,
    item: i64,
    old: i64,
    new: i64,
}

/// Take one row back.
fn undo_row(c: &Connection, r: &Row) -> Result<()> {
    let next: Option<i64> = c
        .prepare_cached("SELECT ID FROM SortItemModels WHERE Kind=?1 AND ItemID=?2 AND ID>?3 ORDER BY ID LIMIT 1")?
        .query_row(params![r.kind.name(), r.item, r.id], |x| x.get(0))
        .optional()?;
    if let Some(next) = next {
        c.execute("UPDATE SortItemModels SET OldCategoryID=?2 WHERE ID=?1 AND OldCategoryID=?3", [next, r.old, r.new])?;
    } else {
        let still: bool = c
            .prepare_cached(&format!("SELECT COALESCE({}=i.NewCategoryID,0) FROM SortItemModels i WHERE i.ID=?1", r.kind.now()))?
            .query_row([r.id], |x| x.get(0))?;
        if still {
            let cats = r.kind.categories().categories();
            let old: i64 =
                c.prepare_cached(&format!("SELECT COALESCE((SELECT ID FROM {cats} WHERE ID=?1),0)"))?.query_row([r.old], |x| x.get(0))?;
            set(c, r.kind, r.item, old)?;
        }
    }
    c.prepare_cached("DELETE FROM SortItemModels WHERE ID=?1")?.execute([r.id])?;
    Ok(())
}

/// Another run that has something to do with a category.
fn other_run(c: &Connection, kind: RuleKind, category: i64) -> Result<Option<i64>> {
    let of = rows_of(kind);
    let sql = format!("SELECT MIN(BatchID) FROM SortItemModels WHERE {of} AND (NewCategoryID=?1 OR OldCategoryID=?1)");
    Ok(c.query_row(&sql, [category], |r| r.get(0))?)
}

/// Whether nothing is in a category and nothing belongs to it.
pub(crate) fn is_empty(c: &Connection, kind: RuleKind, category: i64) -> Result<bool> {
    let sql = match kind {
        RuleKind::App => {
            "SELECT NOT (EXISTS(SELECT 1 FROM AppModels WHERE CategoryID=?1) OR EXISTS(SELECT 1 FROM SiteAppCategoryModels WHERE CategoryID=?1)
               OR EXISTS(SELECT 1 FROM CategoryRuleModels WHERE Kind IN ('app','title') AND CategoryID=?1)
               OR EXISTS(SELECT 1 FROM CategoryModels WHERE ID=?1 AND COALESCE(Directories,'') NOT IN ('','[]','null')))"
        }
        RuleKind::Site => {
            "SELECT NOT (EXISTS(SELECT 1 FROM WebSiteModels WHERE CategoryID=?1) OR EXISTS(SELECT 1 FROM CategoryRuleModels WHERE Kind='site' AND CategoryID=?1))"
        }
    };
    Ok(c.query_row(sql, [category], |r| r.get(0))?)
}

/// Remove the categories the run has made, as far as they are empty and as they were made. Returns their number.
fn undo_categories(c: &Connection, batch: i64, cfg: &Config) -> Result<i64> {
    let mut gone = 0;
    for kind in [RuleKind::App, RuleKind::Site] {
        let ids: Vec<i64> = c
            .prepare("SELECT CategoryID FROM SortCategoryModels WHERE BatchID=?1 AND Kind=?2 ORDER BY ID DESC")?
            .query_map(params![batch, kind.name()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let unchanged = made_categories(c, kind)?;
        let reminded = reminded(cfg, kind);
        for id in ids {
            if let Some(other) = other_run(c, kind, id)? {
                c.execute("UPDATE SortCategoryModels SET BatchID=?3 WHERE Kind=?1 AND CategoryID=?2", params![kind.name(), id, other])?;
            } else if unchanged.contains(&id) && !reminded.contains(&id) && is_empty(c, kind, id)? {
                c.execute("DELETE FROM CategoryClassModels WHERE Kind=?1 AND CategoryID=?2", params![kind.name(), id])?;
                // Nothing is in it: this only makes sure that nothing goes on pointing at it.
                match kind {
                    RuleKind::App => crate::store::forget_category(c, id)?,
                    RuleKind::Site => crate::web::forget_web_category(c, id)?,
                };
                c.execute(&format!("DELETE FROM {} WHERE ID=?1", kind.categories()), [id])?;
                gone += 1;
            }
        }
        // The links of the run, unless another one has sorted by them.
        let links: Vec<(String, i64)> = c
            .prepare("SELECT Class, CategoryID FROM CategoryClassModels WHERE BatchID=?1 AND Kind=?2")?
            .query_map(params![batch, kind.name()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (class, category) in links {
            match other_run(c, kind, category)? {
                Some(other) => c.execute("UPDATE CategoryClassModels SET BatchID=?3 WHERE Kind=?1 AND Class=?2", params![kind.name(), class, other])?,
                None => c.execute("DELETE FROM CategoryClassModels WHERE Kind=?1 AND Class=?2", params![kind.name(), class])?,
            };
        }
    }
    c.execute("DELETE FROM SortCategoryModels WHERE BatchID=?1", [batch])?;
    Ok(gone)
}

/// Condition for a row `i` that an undo would take back now.
fn undoable() -> String {
    let of = KINDS.map(|k| format!("(i.Kind='{}' AND {}=i.NewCategoryID)", k.name(), k.now()));
    format!(
        "({}) AND NOT EXISTS(SELECT 1 FROM SortItemModels n WHERE n.Kind=i.Kind AND n.ItemID=i.ItemID AND n.ID>i.ID)",
        of.join(" OR ")
    )
}

impl Db {
    /// The runs with something to take back, newest first.
    pub fn sort_batches(&self) -> Result<Vec<SortBatch>> {
        let c = self.conn();
        let mut s = c.prepare(&format!(
            "SELECT b.ID, b.Kind, b.At, {COUNT} n, EXISTS(SELECT 1 FROM SortUndoModels u WHERE u.BatchID=b.ID AND u.What='{FRESH}')
             FROM SortBatchModels b LEFT JOIN SortItemModels i ON i.BatchID=b.ID AND {}
             GROUP BY b.ID HAVING n>0 OR (b.Kind='all' AND EXISTS(SELECT 1 FROM SortUndoModels u WHERE u.BatchID=b.ID AND u.What NOT IN ('choice','{FRESH}')))
             ORDER BY b.At DESC, b.ID DESC",
            undoable()
        ))?;
        let v: Vec<(i64, String, String, i64, bool)> =
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        // A kind of a later version is left out.
        Ok(v.into_iter().filter_map(|(id, kind, at, items, fresh)| Some(SortBatch { id, kind: BatchKind::of(&kind)?, at, items, fresh })).collect())
    }

    /// Take a run back: every item that is still where it was put goes to where it was before. `cfg` = the settings: a
    /// category with a reminder stays, and those 重新整理全部 has changed go back. The caller saves them.
    pub fn undo_sort(&self, batch: i64, cfg: &mut Config) -> Result<Undone> {
        let mut new = cfg.clone();
        let mut c = self.conn();
        let tx = c.transaction()?;
        let Some((kind, sorted)) = tx
            .query_row("SELECT Kind, Items FROM SortBatchModels WHERE ID=?1", [batch], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .optional()?
            .and_then(|(k, n)| Some((BatchKind::of(&k)?, n)))
        else {
            bail!("there is no run {batch} to take back");
        };
        let count = |which: &str| tx.query_row(&format!("SELECT {COUNT} FROM SortItemModels i WHERE i.BatchID=?1 AND {which}"), [batch], |r| r.get::<_, i64>(0));
        let items = count(&undoable())?;
        let again = "EXISTS(SELECT 1 FROM SortItemModels n WHERE n.Kind=i.Kind AND n.ItemID=i.ItemID AND n.ID>i.ID)";
        let later = count(&format!("({} OR {again})", undoable()))? - items;
        // First: the items go back into them.
        if kind == BatchKind::All {
            resort_undo::bring_back(&tx, batch, cfg)?;
        }
        let mut rows: Vec<Row> = Vec::new();
        for k in KINDS {
            let mut s = tx.prepare("SELECT ID, ItemID, OldCategoryID, NewCategoryID FROM SortItemModels WHERE BatchID=?1 AND Kind=?2")?;
            let v = s.query_map(params![batch, k.name()], |r| Ok(Row { id: r.get(0)?, kind: k, item: r.get(1)?, old: r.get(2)?, new: r.get(3)? }))?;
            rows.extend(v.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        for r in &rows {
            undo_row(&tx, r)?;
        }
        if kind == BatchKind::All {
            resort_undo::undo(&tx, batch, &mut new)?;
        }
        let categories = undo_categories(&tx, batch, &new)?;
        tx.execute("DELETE FROM SortBatchModels WHERE ID=?1", [batch])?;
        tx.commit()?;
        drop(c);
        *cfg = new;
        self.web_changed();
        self.titles_changed();
        let out = Undone { kind, items, kept: (sorted - items - later).max(0), later, categories };
        log::info!("sorting taken back: {out:?}");
        Ok(out)
    }
}

#[cfg(test)]
#[path = "sort_log_tests.rs"]
mod tests;
