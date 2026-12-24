//! From when to when each app was used: `SessionLogModels` (issue #243). 1.x never reads it.
//!
//! A row is one stretch of one app within one clock hour. `Start` is the local clock time as seconds since 1970 (local
//! like in all other tables), `Seconds` goes from its first to its last second, `Used` are the seconds really used in it,
//! at most `Seconds`: a click on the taskbar in between does not end a stretch.
//!
//! Rows are cut at every full hour, so a range of days cuts none and merging goes by hour like the ledger; those that
//! touch are one stretch when they are shown ([`joined`]). Totals never come from here: a use under [`MIN_ROW_SECS`] has
//! no row, and after the clock was set back an hour can have more here than in the hour table. Nothing may compare the
//! two exactly.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::Ordering;

use anyhow::Result;
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, Timelike};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::cleared::Cleared;
use crate::db::Db;
use crate::ledger::{day_slot, Items, SlotItem, Slots};
use crate::models::DateRange;
use crate::timeutil::clock_bounds;

/// A piece that starts this soon after the last row of the same app continues it (a click on the taskbar).
const JOIN_SECS: i64 = 10;
/// A shorter use gets no row of its own, and continues one only when it touches it: of two windows taking turns every
/// 2 s, none is the one that was used all the time.
const MIN_ROW_SECS: i64 = 3;
const HOUR: i64 = 3600;

/// One use of an app from its first to its last second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stretch {
    #[serde(rename = "id")]
    pub app: i64,
    /// Clock time as seconds since 1970; `end` is the second after the last one.
    pub start: i64,
    pub end: i64,
    pub used: i64,
}

fn stamp(t: NaiveDateTime) -> i64 {
    t.and_utc().timestamp()
}

/// The clock time of a stamp.
pub(crate) fn clock(stamp: i64) -> NaiveDateTime {
    DateTime::from_timestamp(stamp, 0).unwrap_or_default().naive_utc()
}

/// The first second of the clock hour a stamp is in.
fn hour_start(stamp: i64) -> i64 {
    stamp.div_euclid(HOUR) * HOUR
}

/// Condition on `Start` for a range of days, or nothing for all time.
fn range_cond(r: DateRange) -> String {
    r.map(|(a, b)| clock_bounds(a, b)).map(|(lo, hi)| format!(" AND Start>={} AND Start<={}", stamp(lo), stamp(hi))).unwrap_or_default()
}

/// Add one piece of use. Part of the transaction that writes its time.
pub(crate) fn add_piece(tx: &Connection, app: i64, start: NaiveDateTime, seconds: i64) -> Result<()> {
    let mut last = tx.prepare_cached("SELECT Start, AppModelID, Seconds, Used FROM SessionLogModels WHERE Start<=?1 ORDER BY Start DESC, AppModelID DESC LIMIT 1")?;
    let (mut at, mut left) = (stamp(start), seconds);
    while left > 0 {
        let n = left.min(hour_start(at) + HOUR - at);
        let row: Option<(i64, i64, i64, i64)> = last.query_row([at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?;
        let same = row.filter(|r| r.1 == app && hour_start(r.0) == hour_start(at));
        let goes_on = same.filter(|r| at <= r.0 + r.2 || (n >= MIN_ROW_SECS && at <= r.0 + r.2 + JOIN_SECS));
        if let Some((from, _, len, used)) = goes_on {
            let len = len.max(at + n - from);
            tx.prepare_cached("UPDATE SessionLogModels SET Seconds=?3, Used=?4 WHERE Start=?1 AND AppModelID=?2")?
                .execute(params![from, app, len, len.min(used + n)])?;
        } else if n >= MIN_ROW_SECS {
            tx.prepare_cached(
                "INSERT INTO SessionLogModels (Start, AppModelID, Seconds, Used) VALUES (?1,?2,?3,?3)
                 ON CONFLICT (Start, AppModelID) DO UPDATE SET Seconds=MAX(Seconds,excluded.Seconds), Used=MAX(Used,excluded.Used)",
            )?
            .execute(params![at, app, n])?;
        }
        at += n;
        left -= n;
    }
    Ok(())
}

/// Delete the rows of `items` in `r`, part of every clear. Returns how many, None when this is not about apps.
pub(crate) fn clear_rows(tx: &Connection, items: Items, r: DateRange) -> Result<Option<usize>> {
    let Some(cond) = items.sql(SlotItem::App, "AppModelID") else { return Ok(None) };
    Ok(Some(tx.execute(&format!("DELETE FROM SessionLogModels WHERE {cond}{}", range_cond(r)), [])?))
}

/// Delete the rows of hours the app has no time in: 1.x and versions without this table leave them behind when they
/// clear. Returns how many.
pub(crate) fn repair(c: &Connection) -> Result<usize> {
    let hours: Vec<(i64, i64)> = c
        .prepare(
            "SELECT a, h FROM (SELECT DISTINCT AppModelID a, Start/3600*3600 h FROM SessionLogModels) WHERE NOT EXISTS
               (SELECT 1 FROM HoursLogModels l WHERE l.AppModelID=a AND l.DataTime=strftime('%Y-%m-%d %H:00:00',h,'unixepoch') AND l.Time>0)",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut delete = c.prepare("DELETE FROM SessionLogModels WHERE Start>=?2 AND Start<?2+3600 AND AppModelID=?1")?;
    let mut n = 0;
    for (app, hour) in hours {
        n += delete.execute([app, hour])?;
    }
    Ok(n)
}

/// The rows of one app in the clock hour that starts at `hour`.
fn hour_rows(c: &Connection, app: i64, hour: i64) -> Result<Vec<Stretch>> {
    let mut s = c.prepare_cached("SELECT Start, Seconds, Used FROM SessionLogModels WHERE Start>=?2 AND Start<?2+3600 AND AppModelID=?1 ORDER BY Start")?;
    let rows = s.query_map([app, hour], |r| {
        let start: i64 = r.get(0)?;
        Ok(Stretch { app, start, end: start + r.get::<_, i64>(1)?, used: r.get(2)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn insert(c: &Connection, s: &Stretch) -> Result<()> {
    c.prepare_cached("INSERT INTO SessionLogModels (Start, AppModelID, Seconds, Used) VALUES (?1,?2,?3,?4)")?
        .execute(params![s.start, s.app, s.end - s.start, s.used])?;
    Ok(())
}

/// Which rows an hour gets that a merge made `gain` seconds longer: at most as many used seconds, the latest first, and
/// nothing where the app has rows here. The end of the hour is what was not there when it was merged the last time; what
/// was cleared since stays away. `theirs` can be of several apps that are one here.
fn take(here: &[Stretch], mut theirs: Vec<Stretch>, mut gain: i64) -> Vec<Stretch> {
    let mut have: Vec<(i64, i64)> = here.iter().map(|r| (r.start, r.end)).collect();
    let mut out = Vec::new();
    theirs.sort_by_key(|r| (-r.start, -r.end));
    for r in theirs {
        let mut free = vec![(r.start, r.end)];
        for (a, b) in &have {
            free = free.into_iter().flat_map(|(x, y)| [(x, y.min(*a)), (x.max(*b), y)]).filter(|(x, y)| x < y).collect();
        }
        free.sort_unstable();
        let mut left = r.used;
        for (x, y) in free.into_iter().rev() {
            let used = left.min(y - x);
            let n = gain.min(used);
            if n <= 0 {
                break;
            }
            let start = if n == used { x } else { y - n };
            out.push(Stretch { app: r.app, start, end: y, used: n });
            have.push((start, y));
            left -= n;
            gain -= n;
        }
    }
    out
}

/// Part of a merge: the hours that got longer by `gains` (keys with the app ids here) get rows from `src`, whose app ids
/// `apps` translates.
pub(crate) fn merge_rows(tx: &Connection, src: &Connection, apps: &HashMap<i64, i64>, gains: &Slots) -> Result<()> {
    if gains.is_empty() {
        return Ok(());
    }
    let mut theirs: BTreeMap<(i64, i64), Vec<Stretch>> = BTreeMap::new();
    let mut s = src.prepare(
        "SELECT AppModelID, Start, Seconds, Used FROM SessionLogModels
         WHERE Start>=0 AND Seconds>0 AND Used BETWEEN 1 AND Seconds AND Start/3600=(Start+Seconds-1)/3600",
    )?;
    let mut rows = s.query([])?;
    while let Some(r) = rows.next()? {
        let Some(app) = apps.get(&r.get(0)?) else { continue };
        let start: i64 = r.get(1)?;
        theirs.entry((*app, hour_start(start))).or_default().push(Stretch { app: *app, start, end: start + r.get::<_, i64>(2)?, used: r.get(3)? });
    }
    for ((app, hour), rows) in theirs {
        let at = clock(hour);
        let gain = gains.get(&(app, day_slot(at.date()) + at.hour())).copied().unwrap_or(0);
        if gain > 0 {
            for r in take(&hour_rows(tx, app, hour)?, rows, gain) {
                insert(tx, &r)?;
            }
        }
    }
    Ok(())
}

/// Part of merging two apps: the rows of `s` go to `t`. Where both were used at once, their rows become one.
pub(crate) fn move_rows(c: &Connection, s: i64, t: i64) -> Result<()> {
    let hours: Vec<i64> = c
        .prepare("SELECT DISTINCT Start/3600*3600 FROM SessionLogModels WHERE AppModelID=?1")?
        .query_map([s], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut delete = c.prepare("DELETE FROM SessionLogModels WHERE Start>=?3 AND Start<?3+3600 AND AppModelID IN (?1,?2)")?;
    for hour in hours {
        let mut rows = hour_rows(c, s, hour)?;
        rows.extend(hour_rows(c, t, hour)?);
        rows.sort_by_key(|r| (r.start, r.end));
        delete.execute([s, t, hour])?;
        let mut out: Vec<Stretch> = Vec::new();
        for r in rows {
            match out.last_mut() {
                Some(o) if r.start < o.end => {
                    o.end = o.end.max(r.end);
                    o.used = (o.used + r.used).min(o.end - o.start);
                }
                _ => out.push(Stretch { app: t, ..r }),
            }
        }
        for r in &out {
            insert(c, r)?;
        }
    }
    Ok(())
}

/// Rows (by start) as they are shown: those of one app that touch, or nearly do with nothing else in between, are one.
pub(crate) fn joined(rows: &[Stretch]) -> Vec<Stretch> {
    let mut out: Vec<Stretch> = Vec::new();
    let mut last: HashMap<i64, usize> = HashMap::new();
    for (k, r) in rows.iter().enumerate() {
        let before = last.get(&r.app).copied().filter(|i| {
            let end = out[*i].end;
            // a gap of a few seconds: did another app have it?
            r.start <= end || (r.start <= end + JOIN_SECS && !rows[..k].iter().rev().take_while(|o| o.start >= end).any(|o| o.app != r.app))
        });
        match before {
            Some(i) => {
                let o = &mut out[i];
                o.end = o.end.max(r.end);
                o.used = (o.used + r.used).min(o.end - o.start);
            }
            None => {
                last.insert(r.app, out.len());
                out.push(*r);
            }
        }
    }
    out
}

impl Db {
    /// Whether the times are kept from now on (`Behavior::records_timeline`). Off until it is called.
    pub fn set_timeline(&self, on: bool) {
        self.timeline.store(on, Ordering::Relaxed);
    }

    /// The rows of a range of days, by start.
    pub(crate) fn timeline_rows(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<Stretch>> {
        let c = self.conn();
        let sql = format!("SELECT AppModelID, Start, Seconds, Used FROM SessionLogModels WHERE 1{} ORDER BY Start, AppModelID", range_cond(Some((start, end))));
        let mut s = c.prepare(&sql)?;
        let rows = s.query_map([], |r| {
            let start: i64 = r.get(1)?;
            Ok(Stretch { app: r.get(0)?, start, end: start + r.get::<_, i64>(2)?, used: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// From when to when the apps were used on a day, by start.
    pub fn app_times(&self, day: NaiveDate) -> Result<Vec<Stretch>> {
        Ok(joined(&self.timeline_rows(day, day)?))
    }

    /// There is something [`Db::clear_timeline`] would delete.
    pub fn has_timeline(&self) -> Result<bool> {
        Ok(self.conn().query_row("SELECT EXISTS(SELECT 1 FROM SessionLogModels)", [], |r| r.get(0))?)
    }

    /// Delete the timeline; the time of the apps stays. Returns the deleted rows.
    pub fn clear_timeline(&self) -> Result<usize> {
        self.clear_timeline_at(Local::now().naive_local())
    }

    pub(crate) fn clear_timeline_at(&self, now: NaiveDateTime) -> Result<usize> {
        let c = self.conn();
        let n = c.execute("DELETE FROM SessionLogModels", [])?;
        // what the tracker has not written yet belongs to it too
        self.cleared.lock().add(Cleared::Timeline, None, now);
        drop(c);
        log::info!("clear the timeline: {n} row(s)");
        Ok(n)
    }
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
