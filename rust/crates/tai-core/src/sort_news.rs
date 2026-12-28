//! A notification for the new apps and websites the switch 自动分类新应用和网站 has sorted (`sorter.rs`), and what the lists
//! of 整理未分类 show about an item under the pointer.

use anyhow::Result;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::config::Sorting;
use crate::db::Db;
use crate::i18n::{tr, trf, trn};
use crate::library::{target_of, Library};
use crate::reminders::Notice;
use crate::sort_log::{self, ItemKind};
use crate::sorter::{in_lang, looks, name_of};
use crate::tracker::Shared;
use crate::usage_days::usage_sql;

/// Sorted just now; the write it belongs to can still fail.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fresh {
    pub kind: ItemKind,
    pub id: i64,
    /// Process name or domain.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SortNews {
    pub kind: ItemKind,
    pub id: i64,
    pub name: String,
    pub category: String,
}

/// Names of adult websites do not pop up on the screen.
pub(crate) fn is_private(class: &str) -> bool {
    class.split('.').next() == Some("adult")
}

/// One notification for all of them, and the page a click on it opens.
pub fn notice(news: &[SortNews]) -> Option<(Notice, String)> {
    let one = |n: &SortNews| trf("rs.sorted.one", &[("name", &n.name), ("cat", &n.category)]);
    let first = news.first()?;
    if news.len() == 1 {
        let (kind, about) = if first.kind == ItemKind::App { ("app", "rs.sorted.app") } else { ("site", "rs.sorted.site") };
        return Some((Notice { title: one(first), body: tr(about).into() }, format!("/{kind}/{}", first.id)));
    }
    let more = news.len().saturating_sub(3) as i64;
    let mut lines: Vec<String> = news.iter().take(3).map(one).collect();
    if more > 0 {
        lines.push(trn("rs.sorted.more", more, &[]));
    }
    Some((Notice { title: trn("rs.sorted.many", news.len() as i64, &[]), body: lines.join("\n") }, "/categories".into()))
}

impl Shared {
    /// Hand what was sorted since the last call to the shell. After every write that can have brought something new.
    pub(crate) fn tell_sorted(&self) {
        let fresh = std::mem::take(&mut *self.db.fresh.lock());
        let quiet = || {
            let c = self.config.read();
            c.sorting.is_silent || c.general.is_simple()
        };
        if fresh.is_empty() || quiet() {
            return;
        }
        match self.db.news_of(&fresh) {
            Ok(news) if !news.is_empty() => {
                if let Some(f) = self.on_sorted.lock().as_ref() {
                    f(news);
                }
            }
            Ok(_) => {}
            Err(e) => log::warn!("notification for new items: {e:#}"),
        }
    }
}

/// What helps to remember an app or website by.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemHint {
    /// The program, "" for a website.
    pub file: String,
    pub description: String,
    /// The last day it was used, `yyyy-MM-dd`.
    pub last: String,
    /// The pages or windows with the most time.
    pub titles: Vec<String>,
}

impl Db {
    /// With the category they are in now. Without those that are gone, or have none.
    fn news_of(&self, fresh: &[Fresh]) -> Result<Vec<SortNews>> {
        let c = self.conn();
        let mut out: Vec<SortNews> = Vec::new();
        for f in fresh {
            let Some((name, category)) = sort_log::current(&c, f.kind, f.id)?.filter(|x| x.0 == f.name) else { continue };
            let Some(look) = looks(&c, f.kind.categories())?.into_iter().find(|l| l.id == category) else { continue };
            let name = if f.kind == ItemKind::App {
                let sql = format!("SELECT {} FROM AppModels a WHERE a.ID=?1", crate::store::app_cols("a"));
                c.query_row(&sql, [f.id], crate::store::row_app)?.display_name().to_string()
            } else {
                name
            };
            if !out.iter().any(|n| (n.kind, n.id) == (f.kind, f.id)) {
                out.push(SortNews { kind: f.kind, id: f.id, name, category: look.name });
            }
        }
        Ok(out)
    }

    /// What the notification for a new website looks like, with one everybody knows. A click opens the website when it was
    /// visited and has a category, else the categories.
    pub fn sample_notice(&self, sorting: &Sorting) -> Result<Option<(Notice, String)>> {
        let name = in_lang("www.bilibili.com", "www.youtube.com").to_string();
        if let Some(id) = self.site_id_by_domain(&name)? {
            let own = self.news_of(&[Fresh { kind: ItemKind::Site, id, name: name.clone() }])?;
            if !own.is_empty() {
                return Ok(notice(&own));
            }
        }
        let lib = Library::load();
        let targets = lib.targets(&sorting.set, &sorting.own);
        let Some(target) = lib.site(&name).and_then(|f| target_of(&targets, f.class)) else { return Ok(None) };
        let sample = notice(&[SortNews { kind: ItemKind::Site, id: 0, name, category: name_of(target).into() }]);
        Ok(sample.map(|(n, _)| (n, "/categories".into())))
    }

    pub fn item_hint(&self, kind: ItemKind, id: i64) -> Result<ItemHint> {
        let c = self.conn();
        let (last, titles) = match kind {
            ItemKind::App => (
                format!("SELECT substr({},1,10) FROM HoursLogModels WHERE AppModelID=?1 AND Time>0", usage_sql("MAX(DataTime)")),
                "SELECT t.Title FROM TitleHourLogModels l JOIN WindowTitleModels t ON t.ID=l.TitleID
                 WHERE l.AppModelID=?1 AND t.Title<>'' GROUP BY t.ID ORDER BY SUM(l.Time) DESC, t.ID LIMIT ?2",
            ),
            _ => (
                format!("SELECT substr({},1,10) FROM WebBrowseLogModels WHERE SiteId=?1 AND Duration>0", usage_sql("MAX(LogTime)")),
                "SELECT u.Title FROM WebBrowseLogModels l JOIN WebUrlModels u ON u.ID=l.UrlId
                 WHERE l.SiteId=?1 AND COALESCE(u.Title,'')<>'' GROUP BY u.Title ORDER BY SUM(l.Duration) DESC, u.Title LIMIT ?2",
            ),
        };
        let last = c.query_row(&last, [id], |r| r.get::<_, Option<String>>(0))?.unwrap_or_default();
        let titles = c.prepare(titles)?.query_map(params![id, 3], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let titles = titles.into_iter().map(|t| t.trim().chars().take(160).collect()).collect();
        let sql = "SELECT COALESCE(File,''), COALESCE(Description,'') FROM AppModels WHERE ID=?1";
        let of_app = if kind == ItemKind::App { c.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()? } else { None };
        let (file, description) = of_app.unwrap_or_default();
        Ok(ItemHint { file, description, last, titles })
    }
}

#[cfg(test)]
#[path = "sort_news_tests.rs"]
mod tests;
