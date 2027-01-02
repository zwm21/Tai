//! Sorting by the category library (`library.rs`): a list of proposals for what has no category (整理未分类), and new
//! apps and websites while the switch for them is on. Off, nothing here runs.
//!
//! Only what has no category is sorted, and a website only when it counts in no app category either. The order: the
//! rules of the user, then what the user has chosen for the main domain of a website, then the library. What the
//! library is not sure of is only listed.
//!
//! Every category that is set goes through `sort_log.rs`, which takes it back.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::cat_add::COLORS;
use crate::cat_io::{emoji_file, EMOJI_COUNT};
use crate::db::Db;
use crate::detail::main_domain;
use crate::filter::{is_installer, Filter};
use crate::library::{target_of, Facts, Found, Library, Target};
use crate::models::App;
use crate::rules::{new_category, RuleKind, RuleSet};
use crate::sort_log::{self, BatchKind, ItemKind, Put};
use crate::sort_news::{self, Fresh};
use crate::store::{app_cols, row_app, HOUR_CAP};

/// What the user has chosen about the categories of the library.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    /// One of [`Library::sets`]; "" = the first.
    pub set: String,
    /// Ids of [`Library::singles`] that get a category of their own.
    pub own: Vec<String>,
    /// The time of a sorted website counts in its app category and no longer in the browser.
    pub count_sites: bool,
}

/// Sorts new apps and websites ([`Db::set_sorter`]).
pub(crate) struct Sorter {
    choice: Choice,
    library: OnceLock<Library>,
}

impl Sorter {
    fn library(&self) -> &Library {
        self.library.get_or_init(Library::load)
    }
}

// ------------------------------------------------------------------ categories

/// How a category looks; `id` 0 = it is made when the first item goes into it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub icon_file: String,
}

struct Home {
    look: Look,
    /// `CategoryClassModels` says so already.
    linked: bool,
    /// The user has deleted the one there was.
    deleted: bool,
}

/// Where the categories of a choice are here.
struct Homes {
    /// The last one is [`REST`].
    targets: Vec<Target>,
    at: HashMap<(RuleKind, String), Home>,
    /// Categories made so far.
    made: usize,
}

pub(crate) const BOTH: [RuleKind; 2] = [RuleKind::App, RuleKind::Site];

/// The key of the category for what fits nowhere: installers, and what 让 AI 判断 finds nothing for. No class of the
/// library is called like this. No model can choose it, and new apps and websites do not go there by themselves.
pub const REST: &str = "rest";
/// What the user can have called theirs.
const REST_NAMES: [&str; 4] = ["其他", "其它", "Other", "Others"];

/// Without a picture: none of Tai's own fits, the page draws one.
fn rest() -> Target {
    Target { id: REST, key: REST.into(), zh: "其他", en: "Other", color: "#a98467", icon: 0 }
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub(crate) fn looks(c: &Connection, kind: RuleKind) -> Result<Vec<Look>> {
    let mut s = c.prepare(&format!(
        "SELECT ID, COALESCE(Name,''), COALESCE(Color,''), COALESCE(IconFile,'') FROM {} ORDER BY ID",
        kind.categories()
    ))?;
    let v = s
        .query_map([], |r| Ok(Look { id: r.get(0)?, name: r.get(1)?, color: r.get(2)?, icon_file: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// `color`, or one that is not in use: the website pages tell the categories apart by it.
pub(crate) fn free_color(used: &HashSet<String>, color: &str) -> String {
    let free = |c: &String| !used.contains(&c.to_lowercase());
    let first = std::iter::once(color).chain(COLORS).map(str::to_string).find(free);
    // Darker and darker ones of the same twelve.
    let shade = |c: &str, percent: u32| {
        let part = |i: usize| u32::from_str_radix(&c[i..i + 2], 16).unwrap_or(0) * percent / 100;
        format!("#{:02x}{:02x}{:02x}", part(1), part(3), part(5))
    };
    first
        .or_else(|| (30..=90).rev().step_by(12).flat_map(|p| COLORS.map(|c| shade(c, p))).find(free))
        .unwrap_or_else(|| color.to_string())
}

pub(crate) fn free_icon(used: &HashSet<String>, icon: String) -> String {
    if icon.is_empty() || !used.contains(&icon) {
        return icon;
    }
    (1..=EMOJI_COUNT).map(emoji_file).find(|i| !used.contains(i)).unwrap_or(icon)
}

impl Homes {
    /// In this order: the category that is linked already, one with the same name (also that of another set), one in
    /// which the user has put things of this kind by hand, a new one. Nothing is written.
    ///
    /// A target can join several classes (work = development, office and design). A category of the user that is for one
    /// of them gets only that one, as a target of its own before the other.
    fn load(c: &Connection, lib: &Library, choice: &Choice) -> Result<Self> {
        let set = lib.targets(&choice.set, &choice.own);
        let parts = lib.parts_of(&set);
        let is_part = |t: &Target| parts.iter().any(|p| p.key == t.key);
        let mut targets: Vec<Target> = parts.iter().chain(&set).cloned().chain([rest()]).collect();
        let links = sort_log::links(c)?;
        let cats: HashMap<RuleKind, Vec<Look>> = [(RuleKind::App, looks(c, RuleKind::App)?), (RuleKind::Site, looks(c, RuleKind::Site)?)].into();
        let mut at: HashMap<(RuleKind, String), Home> = HashMap::new();
        for kind in BOTH {
            let cats = &cats[&kind];
            // Those Tai has made for another set are no reason to go on with that set.
            let by_tai = if parts.is_empty() { HashMap::new() } else { sort_log::made_classes(c, kind)? };
            for t in &targets {
                let usable = |x: &&Look| !(is_part(t) && by_tai.contains_key(&x.id));
                let link = links.get(&(kind, t.key.clone())).and_then(|id| cats.iter().find(|x| x.id == *id)).filter(usable);
                let named = || cats.iter().filter(usable).find(|x| same(&x.name, t.zh) || same(&x.name, t.en));
                let named_so_elsewhere = || {
                    let names = if t.key == REST { REST_NAMES.to_vec() } else { lib.names_of(&t.key) };
                    cats.iter().filter(usable).find(|x| names.iter().any(|n| same(&x.name, n)))
                };
                if let Some(look) = link.or_else(named).or_else(named_so_elsewhere) {
                    at.insert((kind, t.key.clone()), Home { look: look.clone(), linked: link.is_some(), deleted: false });
                }
            }
            if targets.iter().all(|t| t.key == REST || at.contains_key(&(kind, t.key.clone()))) {
                continue;
            }
            let mut taken: HashSet<i64> = links.iter().filter(|l| l.0 .0 == kind).map(|l| *l.1).collect();
            taken.extend(at.iter().filter(|h| h.0 .0 == kind).map(|h| h.1.look.id));
            for (key, id) in learned(c, lib, &targets, kind, &taken)? {
                if let Some(look) = cats.iter().find(|x| x.id == id) {
                    at.entry((kind, key)).or_insert_with(|| Home { look: look.clone(), linked: false, deleted: false });
                }
            }
        }
        targets.retain(|t| !is_part(t) || BOTH.into_iter().any(|k| at.contains_key(&(k, t.key.clone()))));
        // The other half of a category of the user is the one linked to the same class, or one with the same name.
        for (kind, other) in [(RuleKind::App, RuleKind::Site), (RuleKind::Site, RuleKind::App)] {
            for t in &targets {
                if at.contains_key(&(kind, t.key.clone())) {
                    continue;
                }
                let Some(pair) = at.get(&(other, t.key.clone())).map(|h| h.look.name.clone()) else { continue };
                let used = |id: i64| at.iter().any(|h| h.0 .0 == kind && h.1.look.id == id);
                let link = links.get(&(kind, t.key.clone())).and_then(|id| cats[&kind].iter().find(|x| x.id == *id && !used(x.id)));
                if let Some(look) = link.or_else(|| cats[&kind].iter().find(|x| same(&x.name, &pair) && !used(x.id))) {
                    let home = Home { look: look.clone(), linked: link.is_some(), deleted: false };
                    at.insert((kind, t.key.clone()), home);
                }
            }
        }
        let mut homes = Homes { targets, at, made: 0 };
        homes.plan_new(&cats, &links);
        Ok(homes)
    }

    fn plan_new(&mut self, cats: &HashMap<RuleKind, Vec<Look>>, links: &HashMap<(RuleKind, String), i64>) {
        let there = self.at.iter().map(|(at, h)| (at.clone(), h.look.clone())).collect();
        for (at, look) in new_looks(&self.targets, &there, cats) {
            let deleted = links.get(&at) == Some(&0);
            self.at.insert(at, Home { look, linked: false, deleted });
        }
    }

    fn look(&self, kind: RuleKind, key: &str) -> Look {
        self.at.get(&(kind, key.to_string())).map(|h| h.look.clone()).unwrap_or_default()
    }

    /// Categories a model has thought of. They get no link to a class: the library does not know them. That of [`REST`]
    /// is there already, and gets its picture.
    fn add(&mut self, c: &Connection, ideas: &[Idea]) -> Result<()> {
        for kind in BOTH {
            if let (Some(h), Some(i)) = (self.at.get_mut(&(kind, REST.into())), ideas.iter().find(|i| i.key == REST)) {
                if h.look.id == 0 && h.look.icon_file.is_empty() {
                    h.look.icon_file = i.icon_file.clone();
                }
            }
            let cats = looks(c, kind)?;
            for i in ideas.iter().filter(|i| i.key.starts_with(IDEA) && !i.name.trim().is_empty()) {
                let new = || Look { id: 0, name: i.name.trim().into(), color: i.color.clone(), icon_file: i.icon_file.clone() };
                let look = cats.iter().find(|x| same(&x.name, &i.name)).cloned().unwrap_or_else(new);
                self.at.insert((kind, i.key.clone()), Home { look, linked: true, deleted: false });
            }
        }
        Ok(())
    }

    /// The category of a key, made when it is not there. None = the user has deleted it, and `again` is false.
    fn category(&mut self, c: &Connection, batch: i64, kind: RuleKind, key: &str, again: bool) -> Result<Option<i64>> {
        let Some(h) = self.at.get_mut(&(kind, key.to_string())) else { return Ok(None) };
        if h.look.id == 0 {
            if h.deleted && !again {
                return Ok(None);
            }
            h.look.id = new_category(c, kind, &h.look.name, &h.look.icon_file, &h.look.color)?;
            sort_log::made(c, batch, kind, h.look.id)?;
            self.made += 1;
        }
        if !h.linked {
            sort_log::link(c, batch, kind, key, h.look.id)?;
            h.linked = true;
        }
        Ok(Some(h.look.id))
    }
}

/// How the categories of `targets` would look that are not `there`, next to `cats`. The two halves of one get the same
/// look.
pub(crate) fn new_looks(
    targets: &[Target],
    there: &HashMap<(RuleKind, String), Look>,
    cats: &HashMap<RuleKind, Vec<Look>>,
) -> HashMap<(RuleKind, String), Look> {
    let used = |kind: RuleKind, what: fn(&Look) -> String| cats[&kind].iter().map(what).collect::<HashSet<String>>();
    let mut colors: HashMap<RuleKind, HashSet<String>> = BOTH.map(|k| (k, used(k, |l| l.color.to_lowercase()))).into();
    let mut icons: HashMap<RuleKind, HashSet<String>> = BOTH.map(|k| (k, used(k, |l| l.icon_file.clone()))).into();
    let mut out = HashMap::new();
    for t in targets {
        let new: Vec<RuleKind> = BOTH.into_iter().filter(|k| !there.contains_key(&(*k, t.key.clone()))).collect();
        let half = BOTH.into_iter().find_map(|k| there.get(&(k, t.key.clone()))).cloned();
        let icon_file = if t.icon == 0 { String::new() } else { emoji_file(t.icon) };
        let own = Look { id: 0, name: name_of(t).into(), color: t.color.into(), icon_file };
        // The half that is there can have a name that another category has in the other half.
        let taken = |name: &str| new.iter().any(|k| cats[k].iter().any(|x| same(&x.name, name)));
        let base = half.map_or(own.clone(), |l| Look {
            id: 0,
            name: if l.name.trim().is_empty() || taken(&l.name) { own.name } else { l.name },
            color: if l.color.is_empty() { own.color } else { l.color },
            icon_file: if l.icon_file.is_empty() { own.icon_file } else { l.icon_file },
        });
        let all = |of: &HashMap<RuleKind, HashSet<String>>| new.iter().flat_map(|k| of[k].iter().cloned()).collect::<HashSet<String>>();
        let look = Look {
            id: 0,
            name: base.name,
            color: free_color(&all(&colors), &base.color),
            icon_file: free_icon(&all(&icons), base.icon_file),
        };
        for kind in new {
            colors.entry(kind).or_default().insert(look.color.to_lowercase());
            icons.entry(kind).or_default().insert(look.icon_file.clone());
            out.insert((kind, t.key.clone()), look.clone());
        }
    }
    out
}

/// The name of a new category, in the language of the pages. The user can change it: it is linked by its id.
pub(crate) fn name_of(t: &Target) -> &'static str {
    in_lang(t.zh, t.en)
}

pub(crate) fn in_lang(zh: &'static str, en: &'static str) -> &'static str {
    if crate::i18n::lang().code() == "zh-CN" { zh } else { en }
}

/// A set to choose.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetOption {
    pub id: &'static str,
    pub name: &'static str,
    /// How many categories it has, with those of `own`.
    pub count: usize,
    /// For [`Choice::own`], see [`own_of`].
    pub own: Vec<&'static str>,
}

/// All of [`Library::singles`] for a set with every category of its own, none for one that joins them.
fn own_of(lib: &Library, set: &str) -> Vec<&'static str> {
    let joins = lib.targets(set, &[]).iter().any(|t| t.key.contains('+'));
    if joins { Vec::new() } else { lib.singles().iter().map(|t| t.id).collect() }
}

/// What the lists begin with.
pub fn last_choice(s: &crate::config::Sorting) -> Choice {
    let own = own_of(&Library::load(), &s.set).into_iter().map(str::to_string).collect();
    Choice { set: s.set.clone(), own, count_sites: s.count_sites }
}

pub fn options() -> Vec<SetOption> {
    let lib = Library::load();
    let one = |(id, zh, en)| {
        let own = own_of(&lib, id);
        SetOption { id, name: in_lang(zh, en), count: lib.targets(id, &[]).len() + own.len(), own }
    };
    lib.sets().map(one).collect()
}

/// How many items of the user show what a category is for.
const LEARN_FROM: usize = 3;

/// The categories in which the user has put at least [`LEARN_FROM`] items by hand that the library knows, most of them of
/// one target: `(key, category)`. Not those in `taken`. Of a target that joins several others, which come first in
/// `targets`, it is one of these when four of five items are of it.
fn learned(c: &Connection, lib: &Library, targets: &[Target], kind: RuleKind, taken: &HashSet<i64>) -> Result<Vec<(String, i64)>> {
    let mut known: HashMap<i64, HashMap<&str, usize>> = HashMap::new();
    let mut count = |category: i64, found: Option<Found>| {
        if let Some(t) = found.filter(|f| f.sure && !taken.contains(&category)).and_then(|f| target_of(targets, f.class)) {
            *known.entry(category).or_default().entry(t.key.as_str()).or_default() += 1;
        }
    };
    if kind == RuleKind::App {
        let free = sort_log::free_items(c, ItemKind::App)?;
        let mut s = c.prepare(
            "SELECT a.ID, a.CategoryID, COALESCE(a.Name,''), COALESCE(a.File,''), COALESCE(a.Description,'') FROM AppModels a JOIN CategoryModels c ON c.ID=a.CategoryID",
        )?;
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            if !free.contains(&r.get::<_, i64>(0)?) {
                let (name, path, description): (String, String, String) = (r.get(2)?, r.get(3)?, r.get(4)?);
                count(r.get(1)?, lib.app(&name, &Facts { path: &path, description: &description, ..Default::default() }));
            }
        }
    }
    let (item, sql) = match kind {
        RuleKind::App => {
            (ItemKind::Share, "SELECT s.ID, m.CategoryID, COALESCE(s.Domain,'') FROM SiteAppCategoryModels m JOIN WebSiteModels s ON s.ID=m.SiteID JOIN CategoryModels c ON c.ID=m.CategoryID")
        }
        RuleKind::Site => {
            (ItemKind::Site, "SELECT s.ID, s.CategoryID, COALESCE(s.Domain,'') FROM WebSiteModels s JOIN WebSiteCategoryModels c ON c.ID=s.CategoryID")
        }
    };
    let free = sort_log::free_items(c, item)?;
    let mut s = c.prepare(sql)?;
    let mut rows = s.query([])?;
    while let Some(r) = rows.next()? {
        if !free.contains(&r.get::<_, i64>(0)?) {
            count(r.get(1)?, lib.site(&r.get::<_, String>(2)?));
        }
    }
    // Of several categories for one target the one with the most items.
    let mut best: HashMap<&str, (usize, i64)> = HashMap::new();
    for (category, keys) in known {
        let all: usize = keys.values().sum();
        let mut whole: HashMap<&str, usize> = HashMap::new();
        for (key, n) in &keys {
            let joined = targets.iter().rfind(|t| t.key == *key || t.holds(key)).map_or(*key, |t| t.key.as_str());
            *whole.entry(joined).or_default() += n;
        }
        let Some((joined, n)) = whole.into_iter().find(|k| all >= LEARN_FROM && k.1 * 2 > all) else { continue };
        let key = keys.iter().find(|k| *k.1 * 5 >= n * 4).map_or(joined, |k| *k.0);
        let now = best.entry(key).or_insert((n, category));
        if n > now.0 || (n == now.0 && category < now.1) {
            *now = (n, category);
        }
    }
    Ok(best.into_iter().map(|(key, (_, id))| (key.to_string(), id)).collect())
}

/// What the library says of a program. `about` reads the product name and the company from its file, when the rest is
/// not enough.
pub(crate) fn find_app(lib: &Library, name: &str, file: &str, description: &str, about: impl Fn(&str) -> (String, String)) -> Option<Found> {
    let facts = Facts { path: file, description, ..Default::default() };
    let found = lib.app(name, &facts);
    if found.as_ref().is_some_and(|f| f.sure) || file.is_empty() || is_installer(name, description, file) {
        return found;
    }
    let (product, company) = about(file);
    lib.app(name, &Facts { product: &product, company: &company, ..facts })
}

/// All time of a website (`s`), at most an hour in a clock hour.
pub(crate) fn site_time() -> String {
    format!("(SELECT COALESCE(SUM(h),0) FROM (SELECT MIN(SUM(COALESCE(l.Duration,0)),{HOUR_CAP}) h FROM WebBrowseLogModels l WHERE l.SiteId=s.ID GROUP BY l.LogTime))")
}

// ------------------------------------------------------------------ one item

/// Where an item goes: the category of a target (`key`), or one that is there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Goal {
    pub key: String,
    pub category: i64,
}

/// An item to sort, as the user has confirmed it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    /// [`ItemKind::App`] or [`ItemKind::Site`].
    pub kind: ItemKind,
    pub id: i64,
    /// Process name or domain: SQLite gives an id to another item once it is free.
    pub name: String,
    pub goal: Goal,
    /// From the plan.
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub reason: String,
    /// The user has chosen another category than the one of the plan.
    #[serde(default)]
    pub by_hand: bool,
}

/// Whether Tai may sort it: it has no category, and the user has not taken it out of one of Tai.
fn is_open(c: &Connection, kind: ItemKind, item: i64, name: &str) -> Result<bool> {
    let none = |k: ItemKind| -> Result<bool> { Ok(matches!(sort_log::current(c, k, item)?, Some((n, 0)) if same(&n, name))) };
    Ok(none(kind)? && !sort_log::is_none_on_purpose(c, kind, item)? && (kind != ItemKind::Site || none(ItemKind::Share)?))
}

pub(crate) fn exists(c: &Connection, kind: RuleKind, category: i64) -> Result<Option<i64>> {
    Ok(c.prepare_cached(&format!("SELECT ID FROM {} WHERE ID=?1", kind.categories()))?.query_row([category], |r| r.get(0)).optional()?)
}

impl Homes {
    /// Sort one item. `again`: also into a category the user has deleted once. False = it stays without one.
    fn sort(&mut self, c: &Connection, batch: i64, p: &Pick, count_sites: bool, again: bool) -> Result<bool> {
        if p.kind == ItemKind::Share || !is_open(c, p.kind, p.id, &p.name)? {
            return Ok(false);
        }
        let mut half = |kind: ItemKind| -> Result<bool> {
            let of = kind.categories();
            let category = match (p.goal.key.as_str(), kind) {
                ("", ItemKind::Share) => sort_log::partner(c, RuleKind::Site, p.goal.category)?,
                ("", _) => exists(c, of, p.goal.category)?,
                (key, _) => self.category(c, batch, of, key, again)?,
            };
            let Some(category) = category else { return Ok(false) };
            let put = Put { kind, item: p.id, category, class: &p.class, reason: &p.reason, by_hand: p.by_hand };
            sort_log::put(c, batch, &put)
        };
        let done = half(p.kind)?;
        if done && p.kind == ItemKind::Site && count_sites && !sort_log::is_none_on_purpose(c, ItemKind::Share, p.id)? {
            half(ItemKind::Share)?;
        }
        Ok(done)
    }
}

/// Websites the user has put into a website category by hand: domain -> category.
fn sites_by_hand(c: &Connection) -> Result<HashMap<String, i64>> {
    let free = sort_log::free_items(c, ItemKind::Site)?;
    let mut s = c.prepare(
        "SELECT s.ID, COALESCE(s.Domain,''), s.CategoryID FROM WebSiteModels s JOIN WebSiteCategoryModels c ON c.ID=s.CategoryID ORDER BY s.ID DESC",
    )?;
    let mut rows = s.query([])?;
    let mut out = HashMap::new();
    while let Some(r) = rows.next()? {
        if !free.contains(&r.get::<_, i64>(0)?) {
            out.insert(r.get(1)?, r.get(2)?);
        }
    }
    Ok(out)
}

/// 当前所有已拥有有效网站分类的站点（包含手动归类、分类库归类与 AI 归类）：小写域名 -> 分类 ID。
fn categorized_sites(c: &Connection) -> Result<HashMap<String, i64>> {
    let mut s = c.prepare(
        "SELECT LOWER(COALESCE(s.Domain,'')), s.CategoryID FROM WebSiteModels s JOIN WebSiteCategoryModels c ON c.ID=s.CategoryID ORDER BY s.ID",
    )?;
    let mut rows = s.query([])?;
    let mut out = HashMap::new();
    while let Some(r) = rows.next()? {
        let d: String = r.get(0)?;
        if !d.is_empty() {
            out.insert(d, r.get(1)?);
        }
    }
    Ok(out)
}

/// 判断 `domain` 是否属于可注册主域名（[`main_domain`]）之下的子域名（根域名以及 `foo.github.io`、`bar.pages.dev` 等多租户公共托管后缀返回 false）。
fn has_ancestor_candidate(domain: &str) -> bool {
    let host = domain.trim().split(':').next().unwrap_or("").to_ascii_lowercase();
    let main = main_domain(&host);
    !main.is_empty() && host != main && host.ends_with(&format!(".{main}"))
}

/// 对于内置分类库不认识的子域名（例如 `ops.core.caporia.ai`），逐级向上继承最近一个已归类父域名（`core.caporia.ai` -> `caporia.ai` / `www.caporia.ai`）的分类，且在多租户托管后缀边界处停止，避免跨租户误继承。
fn propose_ancestor(known: &HashMap<String, i64>, domain: &str) -> Option<(Found, Goal)> {
    let host = domain.trim().split(':').next().unwrap_or("").to_ascii_lowercase();
    let main = main_domain(&host);
    if main.is_empty() || host == main || !host.ends_with(&format!(".{main}")) {
        return None;
    }
    let mut cur = host.as_str();
    while let Some((_, parent)) = cur.split_once('.') {
        for cand in [parent.to_string(), format!("www.{parent}")] {
            if cand != host {
                if let Some(&category) = known.get(&cand) {
                    return Some((
                        Found { class: "", sure: true, reason: format!("follow:{cand}") },
                        Goal { key: String::new(), category },
                    ));
                }
            }
        }
        if parent == main {
            break;
        }
        cur = parent;
    }
    None
}

/// The proposal of the library for a website. When the user has put the main domain into a category, and the library
/// takes both for the same, that category goes before its own.
fn propose_site(lib: &Library, targets: &[Target], by_hand: &HashMap<String, i64>, domain: &str) -> Option<(Found, Goal)> {
    let found = lib.site(domain)?;
    let key = |class: &str| target_of(targets, class).map(|t| t.key.clone());
    let own = key(found.class)?;
    let main = main_domain(domain);
    for above in [main.clone(), format!("www.{main}")] {
        let Some(category) = by_hand.get(&above).filter(|_| above != domain) else { continue };
        if lib.site(&above).and_then(|f| key(f.class)).as_ref() == Some(&own) {
            let reason = format!("follow:{above}");
            return Some((Found { reason, ..found }, Goal { category: *category, ..Default::default() }));
        }
    }
    Some((found, Goal { key: own, category: 0 }))
}

/// The class of what is opened by an address or a name of the local network: a server of one's own.
const LOCAL: &str = "dev.ops";

/// For what has no name anybody could know: an address, a name of the local network, a page of the browser itself. Only
/// for the list, which the user confirms.
fn propose_local(targets: &[Target], domain: &str) -> Option<(Found, Goal)> {
    let d = domain.trim().to_lowercase();
    // `edge-extension:`, `about:blank`; a computer can be called edgerouter.
    let scheme = d.split(':').next().unwrap_or_default();
    let own = !d.contains('.') && (["about", "chrome", "edge", "file"].contains(&scheme) || ["chrome-", "edge-", "moz-"].iter().any(|x| scheme.starts_with(x)));
    let (class, reason) = match () {
        _ if d.is_empty() => return None,
        _ if own => ("web.browser", "browser"),
        _ if crate::webserver::public_host(&format!("https://{d}/")).is_none() => (LOCAL, "local"),
        _ => return None,
    };
    let goal = Goal { key: target_of(targets, class)?.key.clone(), category: 0 };
    Some((Found { class, sure: true, reason: reason.into() }, goal))
}

// ------------------------------------------------------------------ 整理未分类

/// What 整理未分类 proposes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortPlan {
    /// Most time first.
    pub items: Vec<PlanItem>,
    pub targets: Vec<PlanTarget>,
    /// What stays without a category because the library does not know it.
    pub unknown_apps: usize,
    pub unknown_sites: usize,
    /// These, most time first. They have no goal.
    pub unknown: Vec<PlanItem>,
}

fn by_time(a: &PlanItem, b: &PlanItem) -> std::cmp::Ordering {
    b.seconds.cmp(&a.seconds).then_with(|| a.about.cmp(&b.about)).then(a.id.cmp(&b.id))
}

/// See [`Db::sort_questions`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Questions {
    /// Most time first.
    pub items: Vec<Asked>,
    /// The categories for apps, and those for websites.
    pub apps: Vec<Place>,
    pub sites: Vec<Place>,
    /// Where names of the local network go: nobody is asked about them.
    pub local: Option<Goal>,
    /// Where goes what gets none of these at last.
    pub rest: Goal,
    /// Nothing more can be found out: the most likely category is wanted, also when it is not very likely.
    pub last: bool,
}

impl Questions {
    /// These categories can be chosen too, for what does not have one of that name yet.
    pub fn add(&mut self, ideas: &[Idea]) {
        for places in [&mut self.apps, &mut self.sites] {
            for i in ideas {
                if !places.iter().any(|p| same(&p.name, &i.name)) {
                    places.push(Place { goal: Goal { key: i.key.clone(), category: 0 }, name: i.name.clone(), about: i.about.clone() });
                }
            }
        }
    }
}

/// A category that is not there yet and that a model has thought of (`extend.rs`). It is made when the user confirms
/// something for it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Idea {
    /// [`IDEA`] and the name.
    pub key: String,
    pub name: String,
    pub color: String,
    /// "" until the page has drawn `emoji`.
    pub icon_file: String,
    pub emoji: String,
    /// What belongs to it, for the model that decides.
    pub about: String,
    /// Why, for the user.
    pub why: String,
}

/// Before the name in [`Goal::key`]: no class of the library begins like this.
pub(crate) const IDEA: &str = "ai:";

/// The share of a category in the time of all apps, or of all websites.
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    pub kind: RuleKind,
    pub name: String,
    pub percent: i64,
}

/// An app or website without a category.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    pub kind: ItemKind,
    pub id: i64,
    /// Process name or domain.
    pub name: String,
    pub description: String,
    /// These two are read from the file when it is asked for.
    pub product: String,
    pub company: String,
    /// Stays here: only its facts are of use.
    pub file: String,
    /// Of a website: the titles of the pages that were viewed most, as they are.
    pub pages: Vec<String>,
    /// What it is, from its start page or from a model, "" = nobody knows. None = nobody was asked.
    pub what: Option<String>,
    /// As what a service gets to know a website. None = nobody has looked yet whether it may.
    pub told: Option<String>,
    /// Where the library would put it, which is not sure.
    pub guess: Option<Goal>,
    /// A model has said that it is clear what it is, and no category fits.
    pub clear: bool,
}

/// A category to choose.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub goal: Goal,
    pub name: String,
    /// What it is for, "" for one of the user.
    pub about: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub kind: ItemKind,
    pub id: i64,
    pub name: String,
    /// Process name or domain.
    pub about: String,
    pub icon_file: String,
    /// All its time.
    pub seconds: i64,
    /// False: only a suggestion.
    pub sure: bool,
    /// "" for a rule of the user.
    pub class: String,
    /// See [`Found::reason`]; also `rule`, `follow:domain`, `installer`, and after 让 AI 判断 `ai:percent`, `local`,
    /// `withheld`, `unknown` and `nofit` (`decide.rs`).
    pub reason: String,
    pub goal: Goal,
    /// The user ignores it: nobody else is asked about it.
    pub ignored: bool,
}

/// A category of the choice, as it is here or would be made.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanTarget {
    pub key: String,
    pub app: Look,
    pub site: Look,
}

/// An item without a category that the library knows, for the category page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortHint {
    pub kind: ItemKind,
    pub id: i64,
    /// The name of the category it would go to.
    pub category: String,
}

/// What a run did.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sorted {
    /// For [`Db::undo_sort`]; 0 = nothing was sorted.
    pub batch: i64,
    /// Apps and websites.
    pub items: usize,
    /// Those that got a category meanwhile, or are gone.
    pub skipped: usize,
    /// Categories made for them.
    pub categories: usize,
}

/// Why an item has its category, for its page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortedBy {
    pub reason: String,
    pub by_hand: bool,
}

/// A website without a category: id, domain, name, icon, seconds.
type OpenSite = (i64, String, String, String, i64);

/// What [`Db::sort_plan`] reads, so that the look-up does not hold the database.
struct Open {
    homes: Homes,
    app_rules: RuleSet,
    site_rules: RuleSet,
    by_hand: HashMap<String, i64>,
    known_sites: HashMap<String, i64>,
    apps: Vec<App>,
    sites: Vec<OpenSite>,
}

impl Db {
    fn open_items(&self, lib: &Library, choice: &Choice, with_time: bool) -> Result<Open> {
        let c = self.conn();
        let hidden = self.stats_hidden(&c)?;
        let mut s = c.prepare(&format!("SELECT {} FROM AppModels a WHERE {}", app_cols("a"), RuleKind::App.unsorted()))?;
        let mut apps: Vec<App> = s.query_map([], row_app)?.collect::<rusqlite::Result<_>>()?;
        let time = if with_time { site_time() } else { "0".into() };
        let mut s = c.prepare(&format!(
            "SELECT s.ID, COALESCE(s.Domain,''), COALESCE(NULLIF(s.Alias,''),NULLIF(s.Title,''),s.Domain,''), COALESCE(s.IconFile,''), {time}
             FROM WebSiteModels s WHERE {} AND s.ID NOT IN (SELECT m.SiteID FROM SiteAppCategoryModels m JOIN CategoryModels c ON c.ID=m.CategoryID)",
            RuleKind::Site.unsorted()
        ))?;
        let mut sites: Vec<OpenSite> =
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        let none = [ItemKind::App, ItemKind::Site].map(|k| sort_log::none_on_purpose(&c, k));
        let [no_apps, no_sites] = none;
        let (no_apps, no_sites) = (no_apps?, no_sites?);
        apps.retain(|a| !hidden.contains(&a.id) && !no_apps.contains(&a.id));
        sites.retain(|x| !no_sites.contains(&x.0));
        Ok(Open {
            homes: Homes::load(&c, lib, choice)?,
            app_rules: RuleSet::load(&c, RuleKind::App, None)?,
            site_rules: RuleSet::load(&c, RuleKind::Site, None)?,
            by_hand: sites_by_hand(&c)?,
            known_sites: categorized_sites(&c)?,
            apps,
            sites,
        })
    }

    /// A category for everything that has none, as far as one is known. Nothing is written. `about` reads the product
    /// name and the company of a program from its file.
    pub fn sort_plan(&self, choice: &Choice, filter: &Filter, about: impl Fn(&str) -> (String, String)) -> Result<SortPlan> {
        Ok(self.plan(&Library::load(), choice, Some(filter), about, true)?.0)
    }

    /// What a decision model can be asked (`decide.rs`): everything without a category the library does not know or is not
    /// sure of, and the categories there are to choose from. Without what the user ignores, and without `answered`: every
    /// question costs the user money.
    pub fn sort_questions(
        &self,
        choice: &Choice,
        answered: &[(ItemKind, i64)],
        filter: &Filter,
        about: impl Fn(&str) -> (String, String),
    ) -> Result<Questions> {
        let lib = Library::load();
        let (plan, targets) = self.plan(&lib, choice, Some(filter), &about, true)?;
        let answered: HashSet<(ItemKind, i64)> = answered.iter().copied().collect();
        let open = plan.items.into_iter().filter(|i| !i.sure).chain(plan.unknown);
        let mut items: Vec<PlanItem> = open.filter(|i| !i.ignored && !answered.contains(&(i.kind, i.id))).collect();
        items.sort_by(by_time);
        let c = self.conn();
        let local = target_of(&targets, LOCAL).map(|t| Goal { key: t.key.clone(), category: 0 });
        let mut out = Questions { local, rest: Goal { key: REST.into(), category: 0 }, ..Default::default() };
        for (kind, places) in [(RuleKind::App, &mut out.apps), (RuleKind::Site, &mut out.sites)] {
            let look = |t: &PlanTarget| if kind == RuleKind::App { t.app.clone() } else { t.site.clone() };
            for t in plan.targets.iter().filter(|t| t.key != REST) {
                places.push(Place { goal: Goal { key: t.key.clone(), category: 0 }, name: look(t).name, about: lib.meaning(&targets, &t.key) });
            }
            // Another one for the rest is no choice either.
            let is_choice = |x: &Look| !plan.targets.iter().any(|t| look(t).id == x.id) && !REST_NAMES.iter().any(|n| same(n, &x.name));
            for own in looks(&c, kind)?.into_iter().filter(is_choice) {
                places.push(Place { goal: Goal { key: String::new(), category: own.id }, name: own.name, about: String::new() });
            }
            places.retain(|p| !p.name.trim().is_empty());
        }
        for i in items {
            let guess = (i.goal != Goal::default()).then_some(i.goal);
            let mut asked = Asked { kind: i.kind, id: i.id, name: i.about, guess, ..Default::default() };
            if i.kind == ItemKind::App {
                let sql = "SELECT COALESCE(Description,''), COALESCE(File,'') FROM AppModels WHERE ID=?1";
                (asked.description, asked.file) = c.prepare_cached(sql)?.query_row([i.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            } else {
                let sql = "SELECT u.Title FROM WebBrowseLogModels l JOIN WebUrlModels u ON u.ID=l.UrlId
                           WHERE l.SiteId=?1 AND COALESCE(u.Title,'')<>'' GROUP BY u.Title ORDER BY SUM(l.Duration) DESC, u.Title LIMIT 10";
                asked.pages = c.prepare_cached(sql)?.query_map([i.id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            }
            out.items.push(asked);
        }
        Ok(out)
    }

    /// What the PC is used for, by category: the largest shares first, those under 1 % left out.
    pub fn category_shares(&self) -> Result<Vec<Share>> {
        let c = self.conn();
        let mut out = Vec::new();
        for (kind, items, time) in [(RuleKind::App, "AppModels", "TotalTime"), (RuleKind::Site, "WebSiteModels", "Duration")] {
            let all: i64 = c.query_row(&format!("SELECT COALESCE(SUM({time}),0) FROM {items}"), [], |r| r.get(0))?;
            let mut s = c.prepare(&format!(
                "SELECT COALESCE(c.Name,''), COALESCE(SUM(i.{time}),0) t FROM {items} i JOIN {} c ON c.ID=i.CategoryID GROUP BY c.ID ORDER BY t DESC, c.ID",
                kind.categories()
            ))?;
            let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            out.extend(rows.into_iter().map(|(name, t)| Share { kind, name, percent: t * 100 / all.max(1) }).filter(|s| s.percent > 0 && !s.name.trim().is_empty()));
        }
        Ok(out)
    }

    /// Give the ideas a key and a colour nothing else has. Without those there is a category for already, or one of the
    /// ideas in `before`. When only apps or only websites have a category of that name, the other one looks like it.
    pub fn dress_ideas(&self, choice: &Choice, before: &[Idea], ideas: Vec<Idea>) -> Result<Vec<Idea>> {
        let lib = Library::load();
        let c = self.conn();
        let targets: Vec<(RuleKind, Look)> = Homes::load(&c, &lib, choice)?.at.into_iter().map(|((kind, _), h)| (kind, h.look)).collect();
        let mut there = targets.clone();
        for kind in BOTH {
            there.extend(looks(&c, kind)?.into_iter().map(|l| (kind, l)));
        }
        // The colours in use, of apps and of websites.
        let mut colors = BOTH.map(|kind| {
            let own = there.iter().filter(|l| l.0 == kind).map(|l| &l.1.color);
            own.chain(before.iter().map(|i| &i.color)).map(|c| c.to_lowercase()).collect::<HashSet<String>>()
        });
        let mut out: Vec<Idea> = Vec::new();
        for (n, i) in ideas.into_iter().enumerate() {
            let name: String = i.name.trim().chars().take(30).collect();
            let [app, site] = BOTH.map(|kind| there.iter().find(|l| l.0 == kind && same(&l.1.name, &name)).map(|l| &l.1));
            let is_there = (app.is_some() && site.is_some()) || targets.iter().any(|l| same(&l.1.name, &name)) || REST_NAMES.iter().any(|n| same(n, &name));
            if name.is_empty() || is_there || before.iter().chain(&out).any(|x| same(&x.name, &name)) {
                continue;
            }
            let new = [app.is_none(), site.is_none()];
            let half = app.or(site).cloned().unwrap_or_default();
            let used: HashSet<String> = colors.iter().zip(new).filter(|x| x.1).flat_map(|x| x.0.iter().cloned()).collect();
            let color = free_color(&used, if half.color.is_empty() { COLORS[n % COLORS.len()] } else { &half.color });
            colors.iter_mut().for_each(|c| _ = c.insert(color.to_lowercase()));
            let name = if half.name.is_empty() { name } else { half.name.trim().to_string() };
            let emoji = if half.icon_file.is_empty() { i.emoji } else { String::new() };
            out.push(Idea { key: format!("{IDEA}{name}"), name, color, icon_file: half.icon_file, emoji, ..i });
        }
        Ok(out)
    }

    /// What the category page shows of the plan. No file is read, and the time is not added up.
    pub fn sort_hints(&self, choice: &Choice) -> Result<Vec<SortHint>> {
        let (plan, _) = self.plan(&Library::load(), choice, None, |_| Default::default(), false)?;
        let c = self.conn();
        let cats: HashMap<RuleKind, Vec<Look>> = [(RuleKind::App, looks(&c, RuleKind::App)?), (RuleKind::Site, looks(&c, RuleKind::Site)?)].into();
        let name = |i: &PlanItem| {
            let own = || cats[&i.kind.categories()].iter().find(|x| x.id == i.goal.category);
            let target = || plan.targets.iter().find(|t| t.key == i.goal.key).map(|t| if i.kind == ItemKind::App { &t.app } else { &t.site });
            Some(if i.goal.key.is_empty() { own() } else { target() }?.name.clone())
        };
        // Of an installer the library knows nothing.
        Ok(plan.items.iter().filter(|i| i.goal.key != REST).filter_map(|i| Some(SortHint { kind: i.kind, id: i.id, category: name(i)? })).collect())
    }

    fn plan(
        &self,
        lib: &Library,
        choice: &Choice,
        filter: Option<&Filter>,
        about: impl Fn(&str) -> (String, String),
        with_time: bool,
    ) -> Result<(SortPlan, Vec<Target>)> {
        let o = self.open_items(lib, choice, with_time)?;
        let targets = &o.homes.targets;
        let mut out = SortPlan::default();
        let of_rule = |category: i64| (true, String::new(), "rule".to_string(), Goal { key: String::new(), category });
        for a in &o.apps {
            let proposal = match o.app_rules.best_app(&a.name, &a.file) {
                Some(r) => Some(of_rule(r.category_id)),
                None => find_app(lib, &a.name, &a.file, &a.description, &about)
                    .and_then(|f| Some((f.sure, f.class.to_string(), f.reason, Goal { key: target_of(targets, f.class)?.key.clone(), category: 0 }))),
            };
            let item = PlanItem {
                kind: ItemKind::App,
                id: a.id,
                name: a.display_name().to_string(),
                about: a.name.clone(),
                icon_file: a.icon_file.clone(),
                seconds: a.total_time,
                ignored: filter.is_some_and(|f| f.is_app_ignored(&a.name, &a.file)),
                ..Default::default()
            };
            match proposal {
                Some((sure, class, reason, goal)) => out.items.push(PlanItem { sure, class, reason, goal, ..item }),
                None if is_installer(&a.name, &a.description, &a.file) => {
                    out.items.push(PlanItem { sure: true, reason: "installer".into(), goal: Goal { key: REST.into(), category: 0 }, ..item })
                }
                None => out.unknown.push(item),
            }
        }
        out.unknown_apps = out.unknown.len();
        for (id, domain, name, icon_file, seconds) in &o.sites {
            let proposal = match o.site_rules.best_site(domain) {
                Some(r) => Some(of_rule(r.category_id)),
                None => propose_site(lib, targets, &o.by_hand, domain)
                    .or_else(|| propose_ancestor(&o.known_sites, domain))
                    .or_else(|| propose_local(targets, domain))
                    .map(|(f, goal)| (f.sure, f.class.to_string(), f.reason, goal)),
            };
            let (id, name, about, icon_file, seconds) = (*id, name.clone(), domain.clone(), icon_file.clone(), *seconds);
            // An entry of the list can be the name or a pattern for addresses.
            let ignored = filter.is_some_and(|f| f.is_url_ignored(domain) || ["https", "http"].iter().any(|s| f.is_url_ignored(&format!("{s}://{domain}/"))));
            let item = PlanItem { kind: ItemKind::Site, id, name, about, icon_file, seconds, ignored, ..Default::default() };
            match proposal {
                Some((sure, class, reason, goal)) => out.items.push(PlanItem { sure, class, reason, goal, ..item }),
                None if domain.trim().is_empty() => {}
                None => out.unknown.push(item),
            }
        }
        out.unknown_sites = out.unknown.len() - out.unknown_apps;
        out.items.sort_by(by_time);
        out.unknown.sort_by(by_time);
        out.targets = targets
            .iter()
            .map(|t| PlanTarget { key: t.key.clone(), app: o.homes.look(RuleKind::App, &t.key), site: o.homes.look(RuleKind::Site, &t.key) })
            .collect();
        Ok((out, o.homes.targets))
    }

    /// Sort what the user has confirmed, all or nothing. What has a category by now is left as it is.
    pub fn sort_apply(&self, choice: &Choice, picks: &[Pick], ideas: &[Idea]) -> Result<Sorted> {
        let lib = Library::load();
        let mut out = Sorted::default();
        let mut c = self.conn();
        let tx = c.transaction()?;
        let mut homes = Homes::load(&tx, &lib, choice)?;
        homes.add(&tx, ideas)?;
        let batch = sort_log::open_batch(&tx, BatchKind::Unsorted)?;
        // The time of a website can go into a category that is made for an app here.
        let is_app = |p: &&Pick| p.kind == ItemKind::App;
        for p in picks.iter().filter(is_app).chain(picks.iter().filter(|p| !is_app(p))) {
            // The rest of a class nobody knows would have no meaning later.
            let known = p.class.is_empty() || lib.has_class(&p.class);
            let done = known && homes.sort(&tx, batch, p, choice.count_sites, true)?;
            out.items += done as usize;
            out.skipped += !done as usize;
        }
        sort_log::close_batch(&tx, batch, out.items)?;
        tx.commit()?;
        drop(c);
        self.web_changed();
        out.categories = homes.made;
        out.batch = if out.items > 0 { batch } else { 0 };
        log::info!("sorted what had no category: {out:?}");
        Ok(out)
    }

    /// Why Tai has put an app or website where it is. None = the user has, or it has no category.
    pub fn sorted_by(&self, kind: ItemKind, item: i64) -> Result<Option<SortedBy>> {
        Ok(sort_log::origin(&self.conn(), kind, item)?.map(|o| SortedBy { reason: o.reason, by_hand: o.by_hand }))
    }

    // -------------------------------------------------------------- new apps and websites

    /// Sort new apps and websites from now on; None = leave them alone.
    pub fn set_sorter(&self, choice: Option<Choice>) {
        *self.sorter.write() = choice.map(|choice| Arc::new(Sorter { choice, library: OnceLock::new() }));
    }

    /// Whether something was sorted by itself since the last call: the pages have to read the categories again.
    pub fn take_sorted(&self) -> bool {
        self.sorted.swap(false, std::sync::atomic::Ordering::Relaxed)
    }

    /// Sort an app that is new. A failure costs nothing but the category.
    pub(crate) fn sort_new_app(&self, id: i64, product: &str, company: &str) {
        let Some(sorter) = self.sorter.read().clone() else { return };
        let run = || -> Result<()> {
            let mut c = self.conn();
            let tx = c.transaction()?;
            let app = tx.query_row(&format!("SELECT {} FROM AppModels a WHERE a.ID=?1", app_cols("a")), [id], row_app).optional()?;
            let Some(app) = app else { return Ok(()) };
            let facts = Facts { path: &app.file, description: &app.description, product, company };
            let Some(found) = sorter.library().app(&app.name, &facts) else { return Ok(()) };
            if !found.sure {
                return Ok(());
            }
            let propose = |targets: &[Target]| {
                let goal = Goal { key: target_of(targets, found.class)?.key.clone(), category: 0 };
                Some((found, goal))
            };
            self.sort_new(&tx, &sorter, (ItemKind::App, id, &app.name), propose)?;
            Ok(tx.commit()?)
        };
        if let Err(e) = run() {
            log::warn!("sort the new app {id}: {e:#}");
        }
    }

    /// The same for a new website, inside the transaction that records it.
    pub(crate) fn sort_new_site(&self, tx: &Connection, id: i64, domain: &str) {
        if self.sorter.read().is_none() {
            return;
        }
        let run = || -> Result<()> {
            tx.execute_batch("SAVEPOINT sort_site")?;
            let done = self.try_sort_new_site(tx, id, domain);
            tx.execute_batch(if done.is_ok() { "RELEASE sort_site" } else { "ROLLBACK TO sort_site; RELEASE sort_site" })?;
            done
        };
        if let Err(e) = run() {
            log::warn!("sort the new website {id}: {e:#}");
        }
    }

    fn try_sort_new_site(&self, tx: &Connection, id: i64, domain: &str) -> Result<()> {
        let Some(sorter) = self.sorter.read().clone() else { return Ok(()) };
        let lib = sorter.library();
        // First what costs nothing.
        let found = lib.site(domain);
        let is_local = found.is_none() && crate::filter::is_local_site(domain);
        if let Some(f) = &found {
            if !f.sure {
                return Ok(());
            }
        } else if !is_local && !has_ancestor_candidate(domain) {
            return Ok(());
        }
        let by_hand = if found.is_some() { sites_by_hand(tx)? } else { HashMap::new() };
        let known = if found.is_none() && !is_local { categorized_sites(tx)? } else { HashMap::new() };
        self.sort_new(tx, &sorter, (ItemKind::Site, id, domain), |targets| {
            propose_site(lib, targets, &by_hand, domain)
                .or_else(|| propose_ancestor(&known, domain))
                .or_else(|| is_local.then(|| propose_local(targets, domain)).flatten())
        })
    }

    fn sort_new(
        &self,
        c: &Connection,
        sorter: &Sorter,
        (kind, id, name): (ItemKind, i64, &str),
        propose: impl FnOnce(&[Target]) -> Option<(Found, Goal)>,
    ) -> Result<()> {
        // Before anything else: a rule of the user has sorted it.
        if !is_open(c, kind, id, name)? {
            return Ok(());
        }
        let mut homes = Homes::load(c, sorter.library(), &sorter.choice)?;
        let Some((found, goal)) = propose(&homes.targets).filter(|p| p.0.sure) else { return Ok(()) };
        let batch = sort_log::open_batch(c, BatchKind::Auto)?;
        let pick = Pick { kind, id, name: name.into(), goal, class: found.class.into(), reason: found.reason, by_hand: false };
        let done = homes.sort(c, batch, &pick, sorter.choice.count_sites, false)?;
        sort_log::close_batch(c, batch, done as usize)?;
        if done {
            log::info!("new {} {id} sorted: {} ({})", kind.name(), pick.class, pick.reason.split(':').next().unwrap_or_default());
            self.sorted.store(true, std::sync::atomic::Ordering::Relaxed);
            if !sort_news::is_private(found.class) && !matches!(pick.reason.as_str(), "local" | "browser") {
                self.fresh.lock().push(Fresh { kind, id, name: name.into() });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "sorter_tests.rs"]
mod tests;
