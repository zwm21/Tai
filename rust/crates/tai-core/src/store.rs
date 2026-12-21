//! Data access for apps, categories and app usage statistics.
//!
//! Ported from the C# `Data`, `AppData` and `Categorys` services with the same
//! semantics, minus their bugs (hour buckets are keyed by their own time and the
//! per-bucket caps are applied consistently).

use std::collections::HashMap;

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::db::{fmt_dt, parse_dt, Db};
use crate::models::*;
use crate::timeutil::{day_floor, split_days, split_hours};

/// `(bucket time, app, seconds)` rows for export.
pub type ExportRow = (String, App, i64);

pub const HOUR_CAP: i64 = 3600;
pub const DAY_CAP: i64 = 86_400;

fn date_start(d: NaiveDate) -> String {
    fmt_dt(d.and_hms_opt(0, 0, 0).expect("midnight"))
}

fn date_end(d: NaiveDate) -> String {
    fmt_dt(d.and_hms_opt(23, 59, 59).expect("end of day"))
}

pub(crate) fn row_app(r: &Row) -> rusqlite::Result<App> {
    Ok(App {
        id: r.get(0)?,
        name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
        alias: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        description: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
        file: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
        category_id: r.get::<_, Option<i64>>(5)?.unwrap_or_default(),
        icon_file: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
        total_time: r.get::<_, Option<i64>>(7)?.unwrap_or_default(),
    })
}

/// The 8 columns [`row_app`] reads, for `AppModels` aliased as `alias`.
///
/// `TotalTime` is derived from the daily rows instead of the stored column: the C# app
/// overwrote that column from a cache loaded at startup whenever it refreshed an app's
/// icon/description, so on long-lived databases it lags far behind (on a 2.5-year real
/// database Chrome showed 1747 h instead of 3272 h). The daily rows are the source of truth.
pub(crate) fn app_cols(alias: &str) -> String {
    format!(
        "{a}.ID, {a}.Name, {a}.Alias, {a}.Description, {a}.File, {a}.CategoryID, {a}.IconFile, \
         (SELECT COALESCE(SUM(dl.Time),0) FROM DailyLogModels dl WHERE dl.AppModelID = {a}.ID)",
        a = alias
    )
}

/// Hour rows merged per `(DataTime, AppModelID)`, binding `?1`/`?2` = range bounds.
///
/// The C# writer could insert several rows for one app-hour (its find-or-insert raced on the
/// thread pool); they are summed and capped at one hour, which is exactly what
/// `upsert_capped` turns them into the next time the bucket is written. `extra` is an
/// additional `AND` condition (e.g. an app filter) applied before grouping.
pub(crate) fn merged_hours(extra: &str) -> String {
    format!(
        "SELECT DataTime, AppModelID, MIN(SUM(COALESCE(Time,0)), {HOUR_CAP}) AS Time FROM HoursLogModels \
         WHERE DataTime >= ?1 AND DataTime <= ?2 {extra} GROUP BY DataTime, AppModelID"
    )
}

fn row_category(r: &Row) -> rusqlite::Result<Category> {
    let dirs: String = r.get::<_, Option<String>>(5)?.unwrap_or_default();
    Ok(Category {
        id: r.get(0)?,
        name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
        icon_file: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        color: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
        is_directory_match: r.get::<_, Option<i64>>(4)?.unwrap_or_default() != 0,
        directories: serde_json::from_str(&dirs).unwrap_or_default(),
    })
}

impl Db {
    // ---------------------------------------------------------------- apps

    pub fn all_apps(&self) -> Result<Vec<App>> {
        let c = self.conn();
        let mut s = c.prepare(&format!("SELECT {} FROM AppModels a ORDER BY a.ID", app_cols("a")))?;
        let v = s.query_map([], row_app)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn app_by_name(&self, name: &str) -> Result<Option<App>> {
        let c = self.conn();
        Ok(app_by_name(&c, name)?)
    }

    pub fn app_by_id(&self, id: i64) -> Result<Option<App>> {
        let c = self.conn();
        let v = c
            .query_row(&format!("SELECT {} FROM AppModels a WHERE a.ID=?1", app_cols("a")), [id], row_app)
            .optional()?;
        Ok(v)
    }

    pub fn apps_by_category(&self, category_id: i64) -> Result<Vec<App>> {
        let c = self.conn();
        let mut s =
            c.prepare(&format!("SELECT {} FROM AppModels a WHERE a.CategoryID=?1 ORDER BY a.ID", app_cols("a")))?;
        let v = s.query_map([category_id], row_app)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Insert if no app with this process name exists; returns the stored app.
    pub fn ensure_app(&self, name: &str, description: &str, file: &str, icon_file: &str) -> Result<App> {
        let c = self.conn();
        if let Some(a) = app_by_name(&c, name)? {
            return Ok(a);
        }
        c.execute(
            "INSERT INTO AppModels (Name, Alias, Description, File, CategoryID, IconFile, TotalTime) VALUES (?1,'',?2,?3,0,?4,0)",
            params![name, description, file, icon_file],
        )?;
        Ok(app_by_name(&c, name)?.expect("just inserted"))
    }

    /// Update the editable fields of an app (name/description/file/icon/category/alias).
    pub fn update_app(&self, app: &App) -> Result<()> {
        self.conn().execute(
            "UPDATE AppModels SET Name=?2, Alias=?3, Description=?4, File=?5, CategoryID=?6, IconFile=?7 WHERE ID=?1",
            params![app.id, app.name, app.alias, app.description, app.file, app.category_id, app.icon_file],
        )?;
        Ok(())
    }

    pub fn set_app_category(&self, app_ids: &[i64], category_id: i64) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        for id in app_ids {
            tx.execute("UPDATE AppModels SET CategoryID=?2 WHERE ID=?1", params![id, category_id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_app_alias(&self, app_id: i64, alias: &str) -> Result<()> {
        self.conn().execute("UPDATE AppModels SET Alias=?2 WHERE ID=?1", params![app_id, alias])?;
        Ok(())
    }

    // ---------------------------------------------------------- categories

    pub fn categories(&self) -> Result<Vec<Category>> {
        let c = self.conn();
        let mut s = c.prepare(
            "SELECT ID, Name, IconFile, Color, IsDirectoryMath, Directories FROM CategoryModels ORDER BY ID",
        )?;
        let v = s.query_map([], row_category)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn create_category(&self, cat: &Category) -> Result<i64> {
        let c = self.conn();
        c.execute(
            "INSERT INTO CategoryModels (Name, IconFile, Color, IsDirectoryMath, Directories) VALUES (?1,?2,?3,?4,?5)",
            params![
                cat.name,
                cat.icon_file,
                cat.color,
                cat.is_directory_match as i64,
                serde_json::to_string(&cat.directories)?
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_category(&self, cat: &Category) -> Result<()> {
        self.conn().execute(
            "UPDATE CategoryModels SET Name=?2, IconFile=?3, Color=?4, IsDirectoryMath=?5, Directories=?6 WHERE ID=?1",
            params![
                cat.id,
                cat.name,
                cat.icon_file,
                cat.color,
                cat.is_directory_match as i64,
                serde_json::to_string(&cat.directories)?
            ],
        )?;
        Ok(())
    }

    /// Delete a category and move its apps back to "uncategorized".
    pub fn delete_category(&self, id: i64) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute("UPDATE AppModels SET CategoryID=0 WHERE CategoryID=?1", [id])?;
        tx.execute("DELETE FROM CategoryModels WHERE ID=?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    // ---------------------------------------------------------- recording

    /// Record `seconds` of use of `process` starting at `start`.
    ///
    /// Splits across hour and day boundaries; caps each hour at 3600 s and each
    /// day at 86400 s. Returns false if the app is unknown.
    pub fn record_app_duration(&self, process: &str, seconds: i64, start: NaiveDateTime) -> Result<bool> {
        if process.is_empty() || seconds <= 0 {
            return Ok(false);
        }
        let mut c = self.conn();
        let Some(app) = app_by_name(&c, process)? else {
            return Ok(false);
        };
        let tx = c.transaction()?;
        tx.execute("UPDATE AppModels SET TotalTime = COALESCE(TotalTime,0) + ?2 WHERE ID=?1", params![app.id, seconds])?;
        for (day, secs) in split_days(start, seconds) {
            upsert_capped(&tx, "DailyLogModels", "Date", app.id, day, secs, DAY_CAP)?;
        }
        for (hour, secs) in split_hours(start, seconds) {
            upsert_capped(&tx, "HoursLogModels", "DataTime", app.id, hour, secs, HOUR_CAP)?;
        }
        tx.commit()?;
        Ok(true)
    }

    // ---------------------------------------------------------- statistics

    /// Apps with their total seconds between two dates (inclusive), most used first.
    pub fn app_usage(&self, start: NaiveDate, end: NaiveDate, take: Option<usize>, skip: usize) -> Result<Vec<AppUsage>> {
        let c = self.conn();
        let limit = take.map(|t| t as i64).unwrap_or(-1);
        let mut s = c.prepare(&format!(
            "SELECT {cols}, t.secs FROM (
                SELECT AppModelID, SUM(Time) AS secs FROM DailyLogModels
                WHERE Date >= ?1 AND Date <= ?2 AND AppModelID <> 0
                GROUP BY AppModelID HAVING secs > 0) t
             JOIN AppModels a ON a.ID = t.AppModelID
             ORDER BY t.secs DESC, a.ID LIMIT ?3 OFFSET ?4",
            cols = app_cols("a")
        ))?;
        let v = s
            .query_map(params![date_start(start), date_end(end), limit, skip as i64], |r| {
                Ok(AppUsage::new(row_app(r)?, r.get(8)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Apps used during one clock hour.
    pub fn app_usage_in_hour(&self, hour: NaiveDateTime) -> Result<Vec<AppUsage>> {
        let c = self.conn();
        let mut s = c.prepare(&format!(
            "SELECT {cols}, h.Time FROM ({hours}) h JOIN AppModels a ON a.ID = h.AppModelID
             WHERE h.Time > 0 ORDER BY h.Time DESC, a.ID",
            cols = app_cols("a"),
            hours = merged_hours("AND AppModelID <> 0")
        ))?;
        let key = fmt_dt(crate::timeutil::hour_floor(hour));
        let v = s
            .query_map([&key, &key], |r| {
                Ok(AppUsage::new(row_app(r)?, r.get(8)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn app_count(&self, start: NaiveDate, end: NaiveDate) -> Result<i64> {
        let v = self.conn().query_row(
            "SELECT COUNT(DISTINCT AppModelID) FROM DailyLogModels WHERE Date >= ?1 AND Date <= ?2 AND AppModelID <> 0 AND Time > 0",
            params![date_start(start), date_end(end)],
            |r| r.get(0),
        )?;
        Ok(v)
    }

    pub fn total_seconds(&self, start: NaiveDate, end: NaiveDate) -> Result<i64> {
        let v: Option<i64> = self.conn().query_row(
            "SELECT SUM(Time) FROM DailyLogModels WHERE Date >= ?1 AND Date <= ?2 AND AppModelID <> 0",
            params![date_start(start), date_end(end)],
            |r| r.get(0),
        )?;
        Ok(v.unwrap_or(0))
    }

    /// 24 hourly buckets for `date`, optionally for a single app.
    pub fn hourly(&self, date: NaiveDate, app_id: Option<i64>) -> Result<Vec<Bucket>> {
        let c = self.conn();
        let mut map = HashMap::new();
        let (sql, has_app) = match app_id {
            Some(_) => (format!("SELECT DataTime, SUM(Time) FROM ({}) GROUP BY DataTime", merged_hours("AND AppModelID = ?3")), true),
            None => (format!("SELECT DataTime, SUM(Time) FROM ({}) GROUP BY DataTime", merged_hours("AND AppModelID <> 0")), false),
        };
        let mut s = c.prepare(&sql)?;
        let mut rows = if has_app {
            s.query(params![date_start(date), date_end(date), app_id.unwrap()])?
        } else {
            s.query(params![date_start(date), date_end(date)])?
        };
        while let Some(r) = rows.next()? {
            let t: String = r.get(0)?;
            if let Some(dt) = parse_dt(&t) {
                map.insert(fmt_dt(crate::timeutil::hour_floor(dt)), r.get::<_, i64>(1)?);
            }
        }
        Ok((0..24)
            .map(|h| {
                let key = fmt_dt(date.and_hms_opt(h, 0, 0).expect("hour"));
                Bucket { seconds: *map.get(&key).unwrap_or(&0), time: key }
            })
            .collect())
    }

    /// One bucket per day between `start` and `end`, optionally for a single app.
    pub fn daily(&self, start: NaiveDate, end: NaiveDate, app_id: Option<i64>) -> Result<Vec<Bucket>> {
        let map = self.daily_map(start, end, app_id)?;
        let mut out = Vec::new();
        let mut d = start;
        while d <= end {
            let key = date_start(d);
            out.push(Bucket { seconds: *map.get(&key).unwrap_or(&0), time: key });
            d += Duration::days(1);
        }
        Ok(out)
    }

    /// 12 monthly buckets for `year`, optionally for a single app.
    pub fn monthly(&self, year: i32, app_id: Option<i64>) -> Result<Vec<Bucket>> {
        let (s, e) = crate::timeutil::year_range(year);
        let map = self.daily_map(s, e, app_id)?;
        let mut months = [0i64; 12];
        for (k, v) in map {
            if let Some(dt) = parse_dt(&k) {
                months[dt.month0() as usize] += v;
            }
        }
        Ok((1..=12)
            .map(|m| Bucket {
                time: date_start(NaiveDate::from_ymd_opt(year, m, 1).expect("month")),
                seconds: months[(m - 1) as usize],
            })
            .collect())
    }

    fn daily_map(&self, start: NaiveDate, end: NaiveDate, app_id: Option<i64>) -> Result<HashMap<String, i64>> {
        let c = self.conn();
        let mut map = HashMap::new();
        let mut push = |t: String, v: i64| {
            if let Some(dt) = parse_dt(&t) {
                *map.entry(fmt_dt(day_floor(dt))).or_insert(0) += v;
            }
        };
        match app_id {
            Some(id) => {
                let mut s = c.prepare("SELECT Date, SUM(Time) FROM DailyLogModels WHERE Date >= ?1 AND Date <= ?2 AND AppModelID = ?3 GROUP BY Date")?;
                let mut rows = s.query(params![date_start(start), date_end(end), id])?;
                while let Some(r) = rows.next()? {
                    push(r.get(0)?, r.get(1)?);
                }
            }
            None => {
                let mut s = c.prepare("SELECT Date, SUM(Time) FROM DailyLogModels WHERE Date >= ?1 AND Date <= ?2 AND AppModelID <> 0 GROUP BY Date")?;
                let mut rows = s.query(params![date_start(start), date_end(end)])?;
                while let Some(r) = rows.next()? {
                    push(r.get(0)?, r.get(1)?);
                }
            }
        }
        Ok(map)
    }

    /// Per-category seconds for each hour of `date` (stacked day chart).
    pub fn category_hourly(&self, date: NaiveDate) -> Result<Vec<CategoryBucket>> {
        let c = self.conn();
        let mut s = c.prepare(&format!(
            "SELECT h.DataTime, COALESCE(a.CategoryID,0), SUM(h.Time) FROM ({}) h
             JOIN AppModels a ON a.ID = h.AppModelID
             GROUP BY h.DataTime, a.CategoryID",
            merged_hours("AND AppModelID <> 0")
        ))?;
        let mut map: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
        let mut rows = s.query(params![date_start(date), date_end(date)])?;
        while let Some(r) = rows.next()? {
            let t: String = r.get(0)?;
            if let Some(dt) = parse_dt(&t) {
                map.entry(fmt_dt(crate::timeutil::hour_floor(dt))).or_default().push((r.get(1)?, r.get(2)?));
            }
        }
        Ok((0..24)
            .map(|h| {
                let key = fmt_dt(date.and_hms_opt(h, 0, 0).expect("hour"));
                CategoryBucket { values: map.remove(&key).unwrap_or_default(), time: key }
            })
            .collect())
    }

    /// Per-category seconds for each day in a range (stacked week/month chart).
    pub fn category_daily(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<CategoryBucket>> {
        let c = self.conn();
        let mut s = c.prepare(
            "SELECT d.Date, COALESCE(a.CategoryID,0), SUM(d.Time) FROM DailyLogModels d
             JOIN AppModels a ON a.ID = d.AppModelID
             WHERE d.Date >= ?1 AND d.Date <= ?2 GROUP BY d.Date, a.CategoryID",
        )?;
        let mut map: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
        let mut rows = s.query(params![date_start(start), date_end(end)])?;
        while let Some(r) = rows.next()? {
            let t: String = r.get(0)?;
            if let Some(dt) = parse_dt(&t) {
                map.entry(fmt_dt(day_floor(dt))).or_default().push((r.get(1)?, r.get(2)?));
            }
        }
        let mut out = Vec::new();
        let mut d = start;
        while d <= end {
            let key = date_start(d);
            out.push(CategoryBucket { values: map.remove(&key).unwrap_or_default(), time: key });
            d += Duration::days(1);
        }
        Ok(out)
    }

    /// Per-category seconds for each month of `year` (stacked year chart).
    pub fn category_monthly(&self, year: i32) -> Result<Vec<CategoryBucket>> {
        let (s, e) = crate::timeutil::year_range(year);
        let days = self.category_daily(s, e)?;
        let mut months: Vec<HashMap<i64, i64>> = vec![HashMap::new(); 12];
        for b in days {
            if let Some(dt) = parse_dt(&b.time) {
                for (cat, secs) in b.values {
                    *months[dt.month0() as usize].entry(cat).or_insert(0) += secs;
                }
            }
        }
        Ok(months
            .into_iter()
            .enumerate()
            .map(|(i, m)| CategoryBucket {
                time: date_start(NaiveDate::from_ymd_opt(year, i as u32 + 1, 1).expect("month")),
                values: m.into_iter().collect(),
            })
            .collect())
    }

    /// Total seconds per category in a range (radar / pie).
    pub fn category_totals(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<CategoryTotal>> {
        let c = self.conn();
        let mut s = c.prepare(
            "SELECT COALESCE(a.CategoryID,0), SUM(d.Time) FROM DailyLogModels d
             JOIN AppModels a ON a.ID = d.AppModelID
             WHERE d.Date >= ?1 AND d.Date <= ?2 GROUP BY a.CategoryID ORDER BY 2 DESC, 1",
        )?;
        let v = s
            .query_map(params![date_start(start), date_end(end)], |r| {
                Ok(CategoryTotal { category_id: r.get(0)?, seconds: r.get(1)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    // ---------------------------------------------------------- clearing

    /// Delete all statistics of one app (optionally only one month) and fix its total.
    pub fn clear_app(&self, app_id: i64, month: Option<(i32, u32)>) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        match month {
            Some((y, m)) => {
                let (s, e) = crate::timeutil::month_range(y, m);
                tx.execute("DELETE FROM DailyLogModels WHERE AppModelID=?1 AND Date>=?2 AND Date<=?3", params![app_id, date_start(s), date_end(e)])?;
                tx.execute("DELETE FROM HoursLogModels WHERE AppModelID=?1 AND DataTime>=?2 AND DataTime<=?3", params![app_id, date_start(s), date_end(e)])?;
            }
            None => {
                tx.execute("DELETE FROM DailyLogModels WHERE AppModelID=?1", [app_id])?;
                tx.execute("DELETE FROM HoursLogModels WHERE AppModelID=?1", [app_id])?;
            }
        }
        tx.execute(
            "UPDATE AppModels SET TotalTime=(SELECT COALESCE(SUM(Time),0) FROM DailyLogModels WHERE AppModelID=?1) WHERE ID=?1",
            [app_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Delete all app and web statistics between two dates (inclusive).
    pub fn clear_range(&self, start: NaiveDate, end: NaiveDate) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let (s, e) = (date_start(start), date_end(end));
        tx.execute("DELETE FROM DailyLogModels WHERE Date>=?1 AND Date<=?2", params![s, e])?;
        tx.execute("DELETE FROM HoursLogModels WHERE DataTime>=?1 AND DataTime<=?2", params![s, e])?;
        tx.execute("DELETE FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2", params![s, e])?;
        tx.execute_batch(
            "UPDATE AppModels SET TotalTime=(SELECT COALESCE(SUM(Time),0) FROM DailyLogModels WHERE AppModelID=AppModels.ID);
             UPDATE WebSiteModels SET Duration=(SELECT COALESCE(SUM(Duration),0) FROM WebBrowseLogModels WHERE SiteId=WebSiteModels.ID);",
        )?;
        tx.commit()?;
        drop(c);
        self.web_changed();
        Ok(())
    }

    /// Raw daily and hourly rows for export.
    pub fn export_rows(&self, start: NaiveDate, end: NaiveDate) -> Result<(Vec<ExportRow>, Vec<ExportRow>)> {
        let c = self.conn();
        let cols = app_cols("a");
        let q = |table: &str, col: &str| -> Result<Vec<ExportRow>> {
            let mut s = c.prepare(&format!(
                "SELECT {cols}, l.{col}, l.Time FROM {table} l JOIN AppModels a ON a.ID=l.AppModelID
                 WHERE l.{col}>=?1 AND l.{col}<=?2 AND l.Time>0 ORDER BY l.{col}, l.Time DESC"
            ))?;
            let v = s
                .query_map(params![date_start(start), date_end(end)], |r| Ok((r.get(8)?, row_app(r)?, r.get(9)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(v)
        };
        Ok((q("DailyLogModels", "Date")?, q("HoursLogModels", "DataTime")?))
    }
}

fn app_by_name(c: &Connection, name: &str) -> rusqlite::Result<Option<App>> {
    c.query_row(&format!("SELECT {} FROM AppModels a WHERE a.Name=?1 ORDER BY a.ID LIMIT 1", app_cols("a")), [name], row_app)
        .optional()
}

/// Add `secs` to the row for `(app, bucket)`, creating it if needed, capped at `cap`.
/// If duplicate rows already exist for the bucket (left by the old C# bug), they are
/// merged into one so totals stay correct.
fn upsert_capped(
    tx: &rusqlite::Transaction,
    table: &str,
    col: &str,
    app_id: i64,
    bucket: NaiveDateTime,
    secs: i64,
    cap: i64,
) -> Result<()> {
    let key = fmt_dt(bucket);
    let mut s = tx.prepare(&format!("SELECT ID, Time FROM {table} WHERE AppModelID=?1 AND {col}=?2 ORDER BY ID"))?;
    let rows: Vec<(i64, i64)> = s
        .query_map(params![app_id, key], |r| Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0))))?
        .collect::<rusqlite::Result<_>>()?;
    match rows.split_first() {
        None => {
            tx.execute(
                &format!("INSERT INTO {table} ({col}, Time, AppModelID) VALUES (?1, ?2, ?3)"),
                params![key, secs.min(cap), app_id],
            )?;
        }
        Some(((keep, _), rest)) => {
            let existing: i64 = rows.iter().map(|(_, t)| t).sum();
            tx.execute(&format!("UPDATE {table} SET Time=?2 WHERE ID=?1"), params![keep, (existing + secs).min(cap)])?;
            for (id, _) in rest {
                tx.execute(&format!("DELETE FROM {table} WHERE ID=?1"), [id])?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }
    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn db_with_app() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.ensure_app("testproc", "Test", r"C:\t.exe", "").unwrap();
        db
    }

    #[test]
    fn records_across_hours_correctly() {
        let db = db_with_app();
        db.record_app_duration("testproc", 5400, dt("2026-01-05 10:30:00")).unwrap();
        db.record_app_duration("testproc", 600, dt("2026-01-05 11:10:00")).unwrap();
        db.record_app_duration("testproc", 300, dt("2026-01-05 10:50:00")).unwrap();
        let h = db.hourly(d(2026, 1, 5), None).unwrap();
        assert_eq!(h[10].seconds, 2100);
        assert_eq!(h[11].seconds, 3600);
        assert!(h.iter().all(|b| b.seconds <= 3600));
        assert_eq!(db.total_seconds(d(2026, 1, 5), d(2026, 1, 5)).unwrap(), 6300);
    }

    /// The scenario that broke the C# version: an hour row exists, then a session spanning it.
    #[test]
    fn spanning_session_keeps_hours_separate() {
        let db = db_with_app();
        db.record_app_duration("testproc", 1800, dt("2026-01-06 11:20:00")).unwrap();
        db.record_app_duration("testproc", 5400, dt("2026-01-06 10:30:00")).unwrap();
        let h = db.hourly(d(2026, 1, 6), None).unwrap();
        assert_eq!(h[10].seconds, 1800);
        assert_eq!(h[11].seconds, 3600);
    }

    #[test]
    fn merges_duplicate_rows_left_by_old_bug() {
        let db = db_with_app();
        {
            let c = db.conn();
            c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2026-01-07 09:00:00', 1000, 1)", []).unwrap();
            c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2026-01-07 09:00:00', 500, 1)", []).unwrap();
        }
        db.record_app_duration("testproc", 100, dt("2026-01-07 09:30:00")).unwrap();
        let n: i64 = db.conn().query_row("SELECT COUNT(*) FROM HoursLogModels WHERE DataTime='2026-01-07 09:00:00'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        assert_eq!(db.hourly(d(2026, 1, 7), None).unwrap()[9].seconds, 1600);
    }

    /// Legacy C# databases hold several rows for one (DataTime, app) (247 such groups in a
    /// real 2.5-year database, e.g. chrome 3600+3600 at 2024-08-23 18:00). Reads must merge
    /// them into one capped app-hour, without needing a write to that bucket first.
    fn insert_dup_hour_rows(db: &Db) {
        let c = db.conn();
        for t in [3600, 3600] {
            c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2024-08-23 18:00:00', ?1, 1)", [t]).unwrap();
        }
        c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2024-08-23 19:00:00', 2189, 1)", []).unwrap();
        c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2024-08-23 19:00:00', 1000, 1)", []).unwrap();
        c.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2024-08-23 19:00:00', 300, 2)", []).unwrap();
    }

    #[test]
    fn duplicate_legacy_hour_rows_read_as_one_capped_app_hour() {
        let db = db_with_app();
        db.ensure_app("other", "", "", "").unwrap();
        insert_dup_hour_rows(&db);
        let in_hour = db.app_usage_in_hour(dt("2024-08-23 18:30:00")).unwrap();
        assert_eq!(in_hour.len(), 1, "one app must be listed once per hour");
        assert_eq!(in_hour[0].seconds, 3600);
        let in_hour = db.app_usage_in_hour(dt("2024-08-23 19:00:00")).unwrap();
        assert_eq!(in_hour.iter().map(|u| (u.app.id, u.seconds)).collect::<Vec<_>>(), [(1, 3189), (2, 300)]);
        let h = db.hourly(d(2024, 8, 23), None).unwrap();
        assert_eq!(h[18].seconds, 3600, "7200 of duplicates is not 2 hours of use in one hour");
        assert_eq!(h[19].seconds, 3489);
        assert_eq!(db.hourly(d(2024, 8, 23), Some(1)).unwrap()[18].seconds, 3600);
        let cat = db.category_hourly(d(2024, 8, 23)).unwrap();
        assert_eq!(cat[18].values, vec![(0, 3600)]);
    }

    /// The C# app overwrote `TotalTime` from a stale startup cache, so the stored column lags
    /// (Chrome: 1747 h stored vs 3272 h of daily rows on the real database). The all-time
    /// total shown as "累计" is derived from the daily rows.
    #[test]
    fn total_time_is_derived_from_daily_rows_not_stale_column() {
        let db = db_with_app();
        db.record_app_duration("testproc", 500, dt("2026-01-05 08:00:00")).unwrap();
        db.record_app_duration("testproc", 700, dt("2026-02-05 08:00:00")).unwrap();
        db.conn().execute("UPDATE AppModels SET TotalTime = 42 WHERE ID = 1", []).unwrap();
        assert_eq!(db.app_by_id(1).unwrap().unwrap().total_time, 1200);
        assert_eq!(db.all_apps().unwrap()[0].total_time, 1200);
        assert_eq!(db.app_by_name("testproc").unwrap().unwrap().total_time, 1200);
        let u = db.app_usage(d(2026, 1, 1), d(2026, 1, 31), None, 0).unwrap();
        assert_eq!((u[0].seconds, u[0].app.total_time), (500, 1200));
        assert_eq!(db.app_usage_in_hour(dt("2026-02-05 08:00:00")).unwrap()[0].app.total_time, 1200);
    }

    /// Ties in seconds must not reorder between calls (take/skip pages and top-N lists).
    #[test]
    fn usage_ranking_ties_break_by_id() {
        let db = db_with_app();
        db.ensure_app("b", "", "", "").unwrap();
        db.ensure_app("c", "", "", "").unwrap();
        let t = dt("2026-01-05 08:00:00");
        for n in ["c", "testproc", "b"] {
            db.record_app_duration(n, 100, t).unwrap();
        }
        let ids: Vec<i64> = db.app_usage(d(2026, 1, 5), d(2026, 1, 5), None, 0).unwrap().iter().map(|u| u.app.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(db.app_usage(d(2026, 1, 5), d(2026, 1, 5), Some(1), 1).unwrap()[0].app.id, 2);
    }

    #[test]
    fn unknown_app_is_ignored() {
        let db = Db::open_in_memory().unwrap();
        assert!(!db.record_app_duration("nope", 10, dt("2026-01-05 10:00:00")).unwrap());
    }

    #[test]
    fn usage_ranking_take_skip() {
        let db = db_with_app();
        db.ensure_app("b", "", "", "").unwrap();
        db.ensure_app("c", "", "", "").unwrap();
        let t = dt("2026-01-05 08:00:00");
        db.record_app_duration("testproc", 300, t).unwrap();
        db.record_app_duration("b", 200, t).unwrap();
        db.record_app_duration("c", 100, t).unwrap();
        let all = db.app_usage(d(2026, 1, 5), d(2026, 1, 5), None, 0).unwrap();
        assert_eq!(all.iter().map(|u| u.app.name.as_str()).collect::<Vec<_>>(), ["testproc", "b", "c"]);
        let more = db.app_usage(d(2026, 1, 5), d(2026, 1, 5), Some(1), 1).unwrap();
        assert_eq!(more[0].app.name, "b");
        assert_eq!(db.app_count(d(2026, 1, 5), d(2026, 1, 5)).unwrap(), 3);
    }

    #[test]
    fn category_totals_and_delete() {
        let db = db_with_app();
        let cat = db.create_category(&Category { name: "Work".into(), ..Default::default() }).unwrap();
        db.set_app_category(&[1], cat).unwrap();
        db.record_app_duration("testproc", 120, dt("2026-01-05 08:00:00")).unwrap();
        let t = db.category_totals(d(2026, 1, 5), d(2026, 1, 5)).unwrap();
        assert_eq!(t[0].category_id, cat);
        db.delete_category(cat).unwrap();
        assert_eq!(db.app_by_id(1).unwrap().unwrap().category_id, 0);
    }

    #[test]
    fn clear_app_fixes_total() {
        let db = db_with_app();
        db.record_app_duration("testproc", 100, dt("2026-01-05 08:00:00")).unwrap();
        db.record_app_duration("testproc", 50, dt("2026-02-05 08:00:00")).unwrap();
        db.clear_app(1, Some((2026, 1))).unwrap();
        assert_eq!(db.app_by_id(1).unwrap().unwrap().total_time, 50);
    }

    #[test]
    fn monthly_and_daily_series() {
        let db = db_with_app();
        db.record_app_duration("testproc", 100, dt("2026-03-05 08:00:00")).unwrap();
        let m = db.monthly(2026, Some(1)).unwrap();
        assert_eq!(m.len(), 12);
        assert_eq!(m[2].seconds, 100);
        let days = db.daily(d(2026, 3, 1), d(2026, 3, 31), None).unwrap();
        assert_eq!(days.len(), 31);
        assert_eq!(days[4].seconds, 100);
    }
}
