//! Splitting a usage session into hour and day buckets, and the start of the day.

use std::sync::atomic::{AtomicU32, Ordering};

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike};

use crate::i18n::trf;

pub fn hour_floor(t: NaiveDateTime) -> NaiveDateTime {
    t.date().and_hms_opt(t.hour(), 0, 0).expect("valid hour")
}

pub fn day_floor(t: NaiveDateTime) -> NaiveDateTime {
    t.date().and_hms_opt(0, 0, 0).expect("midnight")
}

/// Split `[start, start + seconds)` into `(bucket_start, seconds)` per clock hour.
pub fn split_hours(start: NaiveDateTime, seconds: i64) -> Vec<(NaiveDateTime, i64)> {
    split(start, seconds, hour_floor, |t| t + Duration::hours(1))
}

/// Split `[start, start + seconds)` into `(day_start, seconds)` per calendar day.
pub fn split_days(start: NaiveDateTime, seconds: i64) -> Vec<(NaiveDateTime, i64)> {
    split(start, seconds, day_floor, |t| t + Duration::days(1))
}

fn split(
    start: NaiveDateTime,
    seconds: i64,
    floor: impl Fn(NaiveDateTime) -> NaiveDateTime,
    next: impl Fn(NaiveDateTime) -> NaiveDateTime,
) -> Vec<(NaiveDateTime, i64)> {
    let mut out = Vec::new();
    if seconds <= 0 {
        return out;
    }
    let end = start + Duration::seconds(seconds);
    let mut cur = start;
    while cur < end {
        let bucket = floor(cur);
        let bucket_end = next(bucket);
        let seg_end = bucket_end.min(end);
        out.push((bucket, (seg_end - cur).num_seconds()));
        cur = seg_end;
    }
    out
}

/// The hour the day starts at, see `usage_days.rs`. Of the whole process: most queries only know their connection.
static DAY_START: AtomicU32 = AtomicU32::new(0);

/// The hours a day can start at.
pub const DAY_STARTS: std::ops::RangeInclusive<u32> = 0..=6;

pub fn day_start() -> u32 {
    #[cfg(test)]
    if let Some(n) = TEST_DAY_START.get() {
        return n;
    }
    DAY_START.load(Ordering::Relaxed)
}

/// Only for [`crate::Db::set_day_start`]: the days have to be worked out for it.
pub(crate) fn put_day_start(n: u32) {
    #[cfg(test)]
    if TEST_DAY_START.get().is_some() {
        return TEST_DAY_START.set(Some(n));
    }
    DAY_START.store(n, Ordering::Relaxed);
}

#[cfg(test)]
thread_local! {
    static TEST_DAY_START: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with a day that starts at `n`, on this thread only: tests run side by side.
#[cfg(test)]
pub fn with_day_start<T>(n: u32, f: impl FnOnce() -> T) -> T {
    struct Back(Option<u32>);
    impl Drop for Back {
        fn drop(&mut self) {
            TEST_DAY_START.set(self.0);
        }
    }
    let _back = Back(TEST_DAY_START.replace(Some(n)));
    f()
}

/// A clock time in usage time: its date is the day it counts for.
pub fn usage_time(t: NaiveDateTime) -> NaiveDateTime {
    t - Duration::hours(day_start().into())
}

/// The clock time of a usage time.
pub fn clock_time(t: NaiveDateTime) -> NaiveDateTime {
    t + Duration::hours(day_start().into())
}

pub fn usage_now() -> NaiveDateTime {
    usage_time(Local::now().naive_local())
}

/// The day that is "today" in the records.
pub fn usage_today() -> NaiveDate {
    usage_now().date()
}

/// First and last second of the days `a..=b` on the clock. A typed range can end in 9999: the last day there is left out,
/// so that the second after the range still has a year of four digits like every stored date.
pub fn clock_bounds(a: NaiveDate, b: NaiveDate) -> (NaiveDateTime, NaiveDateTime) {
    let last = NaiveDate::from_ymd_opt(9999, 12, 30).expect("a date");
    (clock_time(a.and_hms_opt(0, 0, 0).expect("midnight")), clock_time(b.min(last).and_hms_opt(23, 59, 59).expect("end of day")))
}

/// Monday..Sunday week containing `d`.
pub fn week_range(d: NaiveDate) -> (NaiveDate, NaiveDate) {
    let monday = d - Duration::days(d.weekday().num_days_from_monday() as i64);
    (monday, monday + Duration::days(6))
}

pub fn month_range(year: i32, month: u32) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month");
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid month");
    (first, next - Duration::days(1))
}

pub fn year_range(year: i32) -> (NaiveDate, NaiveDate) {
    (
        NaiveDate::from_ymd_opt(year, 1, 1).expect("jan 1"),
        NaiveDate::from_ymd_opt(year, 12, 31).expect("dec 31"),
    )
}

/// A duration in the UI's words, same rules and texts as `dur()` in app/src/lib/time.ts: `1小时 23分`, `45分钟`,
/// `5分 10秒`, `8秒` / `1h 23m`, `45 min`, `5m 10s`, `8s`.
pub fn dur_text(seconds: i64) -> String {
    let sec = seconds.max(0);
    let (h, m, s) = (sec / 3600, sec % 3600 / 60, sec % 60);
    match (h, m) {
        (0, 0) => trf("dur.s", &[("s", &s)]),
        (0, 1..=9) if s > 0 => trf("dur.ms", &[("m", &m), ("s", &s)]),
        (0, _) => trf("dur.m", &[("m", &m)]),
        (_, 0) => trf("dur.h", &[("h", &h)]),
        _ => trf("dur.hm", &[("h", &h), ("m", &m)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_like_the_ui() {
        let cases = [(-5, "0秒"), (8, "8秒"), (60, "1分钟"), (310, "5分 10秒"), (2710, "45分钟"), (7200, "2小时"), (7259, "2小时"), (11520, "3小时 12分")];
        for (sec, text) in cases {
            assert_eq!(dur_text(sec), text);
        }
        let en = [(-5, "0s"), (8, "8s"), (60, "1 min"), (310, "5m 10s"), (2710, "45 min"), (7200, "2h"), (7259, "2h"), (11520, "3h 12m")];
        for (sec, text) in en {
            assert_eq!(crate::i18n::with_lang("en", || dur_text(sec)), text);
        }
    }

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn splits_across_hours() {
        let v = split_hours(dt("2026-01-05 10:30:00"), 5400);
        assert_eq!(v, vec![(dt("2026-01-05 10:00:00"), 1800), (dt("2026-01-05 11:00:00"), 3600)]);
    }

    #[test]
    fn splits_across_midnight() {
        let v = split_days(dt("2026-01-05 23:30:00"), 3600);
        assert_eq!(v, vec![(dt("2026-01-05 00:00:00"), 1800), (dt("2026-01-06 00:00:00"), 1800)]);
        let h = split_hours(dt("2026-01-05 23:59:59"), 2);
        assert_eq!(h, vec![(dt("2026-01-05 23:00:00"), 1), (dt("2026-01-06 00:00:00"), 1)]);
    }

    #[test]
    fn bounds_of_days() {
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(clock_bounds(d(2026, 1, 5), d(2026, 1, 6)), (dt("2026-01-05 00:00:00"), dt("2026-01-06 23:59:59")));
        let (_, hi) = clock_bounds(d(2026, 1, 5), d(9999, 12, 31));
        assert_eq!(hi, dt("9999-12-30 23:59:59"));
        assert!(clock_bounds(NaiveDate::MIN, NaiveDate::MAX).0 < hi);
        with_day_start(5, || {
            assert_eq!(clock_bounds(d(2026, 1, 5), d(2026, 1, 6)), (dt("2026-01-05 05:00:00"), dt("2026-01-07 04:59:59")));
            assert_eq!(clock_bounds(d(2026, 1, 5), d(9999, 12, 31)).1, dt("9999-12-31 04:59:59"));
        });
        assert_eq!(day_start(), 0);
    }

    #[test]
    fn a_night_counts_for_the_day_before() {
        let t = dt("2026-01-01 04:59:59");
        assert_eq!(usage_time(t), t);
        with_day_start(5, || {
            assert_eq!(usage_time(t).date(), NaiveDate::from_ymd_opt(2025, 12, 31).unwrap());
            assert_eq!(usage_time(t + Duration::seconds(1)), dt("2026-01-01 00:00:00"));
            assert_eq!(clock_time(usage_time(t)), t);
        });
    }

    #[test]
    fn week_is_monday_based() {
        let (m, s) = week_range(NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()); // Sunday
        assert_eq!(m, NaiveDate::from_ymd_opt(2026, 12, 7).unwrap());
        assert_eq!(s, NaiveDate::from_ymd_opt(2026, 12, 13).unwrap());
    }

    #[test]
    fn month_ranges() {
        assert_eq!(month_range(2026, 2).1, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(month_range(2026, 12).1, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    }
}
