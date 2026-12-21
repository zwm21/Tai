//! Splitting a usage session into hour and day buckets.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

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

#[cfg(test)]
mod tests {
    use super::*;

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
