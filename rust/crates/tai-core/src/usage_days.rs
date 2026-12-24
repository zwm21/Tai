//! The start of the day (设置 › 行为 › 一天从几点开始): with N = 5, use at 2 at night counts for the day before.
//!
//! Everything is *stored* by the clock, as always. Everything the statistics *read* is in usage time, the clock less N
//! hours ([`crate::timeutil::usage_time`]): its date is the day the use counts for. So weeks, months, streaks and
//! calendars need no rule of their own; only an hour that is written on the screen gets N added again.
//!
//! Hours are shifted while they are read ([`usage_sql`], [`usage_in`]). Days cannot be: `DailyLogModels` has whole
//! calendar days. The statistics therefore read `UsageDays`, a temporary object of the connection that is never in the
//! file: for N = 0 a view of `DailyLogModels`, otherwise a table made from the hours.

use std::sync::atomic::Ordering;

use anyhow::{Context, Result};
use chrono::{Duration, NaiveDate};
use rusqlite::{Connection, OptionalExtension};

use crate::db::Db;
use crate::store::{DAY_CAP, HOUR_CAP};
use crate::timeutil::{day_start, put_day_start};

/// A stored time as usage time.
pub(crate) fn usage_sql(col: &str) -> String {
    match day_start() {
        0 => col.into(),
        n => format!("COALESCE(datetime({col},'-{n} hours'),{col})"),
    }
}

/// The stored time of the parameter `p`, which is usage time. `COALESCE`: a bound for all time plus some hours is no date.
fn stored(p: &str) -> String {
    match day_start() {
        0 => p.into(),
        n => format!("COALESCE(datetime({p},'+{n} hours'),{p})"),
    }
}

/// The stored time `col` is not before / not after the usage time in the parameter `p`.
pub(crate) fn usage_from(col: &str, p: &str) -> String {
    format!("{col} >= {}", stored(p))
}

pub(crate) fn usage_to(col: &str, p: &str) -> String {
    format!("{col} <= {}", stored(p))
}

/// The stored time `col` lies between `?1` and `?2`, which are usage time.
pub(crate) fn usage_in(col: &str) -> String {
    format!("{} AND {}", usage_from(col, "?1"), usage_to(col, "?2"))
}

/// For which day start and which state of the file `UsageDays` was made. None = has to be made again.
pub(crate) type Built = Option<(u32, i64)>;

/// `UsageDays` for a day that starts at midnight.
pub(crate) fn create_view(c: &Connection) -> Result<()> {
    c.execute_batch("CREATE TEMP VIEW UsageDays AS SELECT Date, AppModelID, Time FROM main.DailyLogModels").context("create UsageDays")
}

/// Which part of `UsageDays` [`fill`] makes.
struct Part<'a> {
    /// ` AND AppModelID ...`, or nothing for all apps.
    apps: &'a str,
    days: Option<(NaiveDate, NaiveDate)>,
}

/// Usage days from the hours. What a day row has beyond the hours of its calendar day (1.x, imports) has no hour, so it
/// stays on that day.
fn fill(c: &Connection, n: u32, p: Part) -> Result<()> {
    let (mut of_hours, mut of_days, mut in_days) = (String::new(), String::new(), String::new());
    if let Some((lo, hi)) = p.days {
        let next = hi + Duration::days(1);
        of_hours = format!(" AND DataTime>='{lo} {n:02}:00:00' AND DataTime<='{next} {:02}:59:59'", n - 1);
        of_days = format!(" AND Date>='{lo} 00:00:00' AND Date<='{hi} 23:59:59'");
        in_days = format!(" AND DataTime>='{lo} 00:00:00' AND DataTime<='{hi} 23:59:59'");
    }
    let app = p.apps;
    c.execute_batch(&format!(
        "INSERT INTO temp.UsageDays (Date, AppModelID, Time)
         SELECT d, a, MIN(SUM(s), {DAY_CAP}) FROM (
           SELECT date(DataTime,'-{n} hours')||' 00:00:00' d, a, s FROM
             (SELECT DataTime, AppModelID a, MIN(SUM(COALESCE(Time,0)), {HOUR_CAP}) s FROM main.HoursLogModels WHERE 1{app}{of_hours} GROUP BY DataTime, AppModelID)
           UNION ALL
           SELECT n.d, n.a, n.t-COALESCE(h.t,0) FROM
             (SELECT substr(Date,1,10)||' 00:00:00' d, AppModelID a, MIN(SUM(COALESCE(Time,0)), {DAY_CAP}) t
              FROM main.DailyLogModels WHERE 1{app}{of_days} GROUP BY 1, 2) n
             LEFT JOIN (SELECT substr(DataTime,1,10)||' 00:00:00' d, a, SUM(s) t FROM
               (SELECT DataTime, AppModelID a, MIN(SUM(COALESCE(Time,0)), {HOUR_CAP}) s FROM main.HoursLogModels WHERE 1{app}{in_days} GROUP BY DataTime, AppModelID)
               GROUP BY 1, 2) h ON h.d=n.d AND h.a=n.a
             WHERE n.t>COALESCE(h.t,0)
         ) WHERE s>0 AND d IS NOT NULL GROUP BY d, a"
    ))
    .context("fill UsageDays")
}

/// Make `UsageDays` for a day that starts at `n`, all or nothing.
fn build(c: &Connection, n: u32) -> Result<()> {
    let tx = c.unchecked_transaction()?;
    let old: Option<String> = tx.query_row("SELECT type FROM temp.sqlite_master WHERE name='UsageDays'", [], |r| r.get(0)).optional()?;
    if let Some(kind) = old {
        tx.execute_batch(&format!("DROP {kind} temp.UsageDays"))?;
    }
    if n == 0 {
        create_view(&tx)?;
    } else {
        tx.execute_batch("CREATE TEMP TABLE UsageDays (Date datetime, AppModelID int, Time int)")?;
        fill(&tx, n, Part { apps: "", days: None })?;
        tx.execute_batch(
            "CREATE INDEX temp.idx_usage_date ON UsageDays(Date, AppModelID, Time);
             CREATE INDEX temp.idx_usage_app ON UsageDays(AppModelID, Date, Time);",
        )?;
    }
    Ok(tx.commit()?)
}

/// The time of the apps `cond` (` AND AppModelID ...`, or nothing for all) changed on the calendar days `days` (None =
/// any): make their usage days again. Part of the transaction that changed it.
pub(crate) fn refresh(tx: &Connection, cond: &str, days: Option<(NaiveDate, NaiveDate)>) -> Result<()> {
    let n = day_start();
    if n == 0 {
        return Ok(());
    }
    // the first hours of a day count for the day before
    let days = days.map(|(a, b)| (a - Duration::days(1), b));
    let range = days.map(|(a, b)| format!(" AND Date>='{a} 00:00:00' AND Date<='{b} 00:00:00'")).unwrap_or_default();
    tx.execute(&format!("DELETE FROM temp.UsageDays WHERE 1{cond}{range}"), [])?;
    fill(tx, n, Part { apps: cond, days })
}

fn data_version(c: &Connection) -> rusqlite::Result<i64> {
    c.prepare_cached("PRAGMA data_version")?.query_row([], |r| r.get(0))
}

impl Db {
    /// The hour the day starts at, 0 to 6. Nothing stored changes; all days are worked out again, which takes a few
    /// tenths of a second with years of records. After an error everything is as it was.
    pub fn set_day_start(&self, hour: u32) -> Result<()> {
        let c = self.conn();
        if day_start() == hour {
            return Ok(());
        }
        let t0 = std::time::Instant::now();
        build(&c, hour)?;
        put_day_start(hour);
        self.usage_built(&c, hour);
        self.usage_changed();
        drop(c);
        log::info!("the day starts at {hour}: days worked out in {} ms", t0.elapsed().as_millis());
        Ok(())
    }

    /// Called with every lock of the connection: another program can have written to the file.
    pub(crate) fn usage_ready(&self, c: &Connection) {
        let n = day_start();
        let built = *self.usage_days.lock();
        if n == 0 && matches!(built, Some((0, _))) {
            return;
        }
        let shift = built.map(|b| b.0);
        match data_version(c) {
            Ok(v) if built == Some((n, v)) => return,
            Ok(_) => {}
            Err(e) => {
                // locked by somebody: the query that follows says so
                log::debug!("data_version: {e}");
                return;
            }
        }
        if let Err(e) = build(c, n) {
            log::warn!("working out the days failed: {e:#}");
            return;
        }
        self.usage_built(c, n);
        if shift != Some(n) {
            self.usage_changed();
        }
    }

    /// The content of the file is another one. Part of [`Db::replace_from`].
    pub(crate) fn usage_replaced(&self, c: &Connection) -> Result<()> {
        let n = day_start();
        if n > 0 {
            // if it fails, the next lock tries again
            *self.usage_days.lock() = None;
            build(c, n)?;
            self.usage_built(c, n);
        }
        Ok(())
    }

    fn usage_built(&self, c: &Connection, n: u32) {
        *self.usage_days.lock() = data_version(c).ok().map(|v| (n, v));
    }

    /// Results kept in usage time are out of date. The memo of window titles is by the clock and stays.
    fn usage_changed(&self) {
        *self.site_days.lock() = None;
        *self.share_web.lock() = None;
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "day_start_tests.rs"]
mod tests;
