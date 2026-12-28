//! Tests of `timeline.rs`. All dates are in January 2026. What a merge of two databases does is in `merge_tests.rs`, of
//! two apps in `app_merge_tests.rs`.

use super::*;
use crate::config::Config;
use crate::db::parse_dt;
use crate::filter::Filter;
use crate::live::RunTracker;
use crate::session::{Engine, Observation, Observed};
use crate::tracker::{commit, Shared, Ticked};

fn at(s: &str) -> NaiveDateTime {
    parse_dt(&format!("2026-01-{s}")).unwrap()
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, d).unwrap()
}

/// Apps 1 to 6 ("a" to "f"), with the timeline on.
fn with_apps() -> Db {
    let db = Db::open_in_memory().unwrap();
    for a in ["a", "b", "c", "d", "e", "f"] {
        db.ensure_app(a, "", "", "").unwrap();
    }
    db.set_timeline(true);
    db
}

/// A use as the tracker writes it: in pieces of a minute.
fn used(db: &Db, app: &str, start: NaiveDateTime, seconds: i64) {
    let mut t = 0;
    while t < seconds {
        let n = (seconds - t).min(60);
        assert!(db.record_app_duration(app, n, start + chrono::Duration::seconds(t)).unwrap());
        t += n;
    }
}

fn text(rows: &[Stretch]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            let app = (b'a' + r.app as u8 - 1) as char;
            format!("{app} {}-{} {}", clock(r.start).format("%d %H:%M:%S"), clock(r.end).format("%H:%M:%S"), r.used)
        })
        .collect()
}

fn all(db: &Db) -> Vec<Stretch> {
    db.timeline_rows(day(1), day(31)).unwrap()
}

/// `app dd start-end used`
fn rows(db: &Db) -> Vec<String> {
    text(&all(db))
}

fn q(db: &Db, sql: &str) -> i64 {
    db.conn().query_row(sql, [], |r| r.get::<_, Option<i64>>(0)).unwrap().unwrap_or(0)
}

#[test]
fn one_use_is_one_row() {
    let db = with_apps();
    used(&db, "a", at("05 09:00:00"), 600);
    assert_eq!(rows(&db), ["a 05 09:00:00-09:10:00 600"]);
    // 2 s on the taskbar, then the same app; then 2 s of another one, which gets no row
    used(&db, "a", at("05 09:10:02"), 300);
    assert_eq!(rows(&db), ["a 05 09:00:00-09:15:02 900"]);
    used(&db, "b", at("05 09:15:02"), 2);
    used(&db, "a", at("05 09:15:04"), 60);
    assert_eq!(rows(&db), ["a 05 09:00:00-09:16:04 960"]);
    // 20 s of another one end it
    used(&db, "b", at("05 09:16:04"), 20);
    used(&db, "a", at("05 09:16:24"), 60);
    assert_eq!(rows(&db), ["a 05 09:00:00-09:16:04 960", "b 05 09:16:04-09:16:24 20", "a 05 09:16:24-09:17:24 60"]);
    // a break of more than 10 s too
    used(&db, "a", at("05 09:17:35"), 3);
    assert_eq!(rows(&db).last().unwrap(), "a 05 09:17:35-09:17:38 3");
}

/// Two apps in turns every 2 s after a long use of one: that one was not in front all the time.
#[test]
fn quick_turns_do_not_stretch_a_row() {
    let db = with_apps();
    used(&db, "a", at("05 09:00:00"), 600);
    for i in 0..600 {
        used(&db, if i % 2 == 0 { "b" } else { "a" }, at("05 09:10:00") + chrono::Duration::seconds(2 * i), 2);
    }
    assert_eq!(rows(&db), ["a 05 09:00:00-09:10:00 600"]);
    assert_eq!((db.app_day_seconds(1, day(5)).unwrap(), db.app_day_seconds(2, day(5)).unwrap()), (1200, 600));
    // two short ones that touch are one longer one, but only next to a row
    used(&db, "c", at("05 10:00:00"), 2);
    used(&db, "c", at("05 10:00:02"), 2);
    assert_eq!(rows(&db).len(), 1);
    used(&db, "c", at("05 10:00:04"), 3);
    used(&db, "c", at("05 10:00:07"), 1);
    assert_eq!(rows(&db).last().unwrap(), "c 05 10:00:04-10:00:08 4");
}

/// 9 s of an app and 9 s of one that is not recorded, for an hour.
#[test]
fn used_seconds_are_kept_apart_from_the_length() {
    let db = with_apps();
    for i in 0..200 {
        used(&db, "a", at("05 09:00:00") + chrono::Duration::seconds(18 * i), 9);
    }
    assert_eq!(rows(&db), ["a 05 09:00:00-09:59:51 1800"]);
    assert_eq!(db.app_day_seconds(1, day(5)).unwrap(), 1800);
}

#[test]
fn rows_are_cut_at_every_full_hour() {
    let db = with_apps();
    used(&db, "a", at("05 23:30:00"), 3 * 3600);
    assert_eq!(
        rows(&db),
        ["a 05 23:30:00-00:00:00 1800", "a 06 00:00:00-01:00:00 3600", "a 06 01:00:00-02:00:00 3600", "a 06 02:00:00-02:30:00 1800"]
    );
    assert_eq!(text(&joined(&all(&db))), ["a 05 23:30:00-02:30:00 10800"]);
    // in one piece it is the same
    let one = with_apps();
    one.record_app_duration("a", 3 * 3600, at("05 23:30:00")).unwrap();
    assert_eq!(rows(&one), rows(&db));
    // a day is its own range
    assert_eq!(db.timeline_rows(day(5), day(5)).unwrap().len(), 1);
    assert_eq!(db.timeline_rows(day(6), day(6)).unwrap().len(), 3);
    // less than 3 s on one side of the hour
    let db = with_apps();
    used(&db, "a", at("05 09:59:58"), 30);
    used(&db, "b", at("05 10:59:30"), 32);
    assert_eq!(rows(&db), ["a 05 10:00:00-10:00:28 28", "b 05 10:59:30-11:00:00 30"]);
}

#[test]
fn nothing_is_kept_while_it_is_off() {
    let (on, off) = (with_apps(), with_apps());
    off.set_timeline(false);
    for db in [&on, &off] {
        used(db, "a", at("05 23:30:00"), 5000);
        used(db, "b", at("06 08:00:00"), 7);
    }
    assert!(!rows(&on).is_empty() && rows(&off).is_empty());
    let time = |db: &Db| {
        ["DailyLogModels", "HoursLogModels", "AppModels"].map(|t| {
            let c = db.conn();
            let mut s = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
            let n = s.column_count();
            let rows = s.query_map([], |r| (0..n).map(|i| r.get::<_, rusqlite::types::Value>(i)).collect::<rusqlite::Result<Vec<_>>>()).unwrap();
            rows.map(Result::unwrap).collect::<Vec<_>>()
        })
    };
    assert_eq!(time(&on), time(&off), "the time itself does not depend on it");
}

#[test]
fn clears_take_the_rows_along() {
    let db = with_apps();
    for d in ["04", "05", "06"] {
        used(&db, "a", at(&format!("{d} 23:50:00")), 1200);
        used(&db, "b", at(&format!("{d} 10:00:00")), 60);
    }
    let on = |d: u32| db.timeline_rows(day(d), day(d)).unwrap().iter().map(|r| r.app).collect::<Vec<_>>();
    db.clear_app_at(1, Some((day(5), day(5))), at("08 09:00:00")).unwrap();
    assert_eq!((on(4), on(5), on(6), on(7)), (vec![2, 1], vec![2], vec![1, 2, 1], vec![1]), "only the part of that day");
    db.clear_range_at(day(6), day(6), at("08 09:00:00")).unwrap();
    assert_eq!((on(5), on(6), on(7)), (vec![2], vec![], vec![1]));
    // what comes late stays away
    used(&db, "b", at("06 10:00:00"), 60);
    assert!(on(6).is_empty());
    let mut c = Config::default();
    c.behavior.ignore_process_list = vec!["b".into()];
    db.clear_ignored_at(&Filter::new(&c.behavior), at("08 09:00:00")).unwrap();
    assert_eq!((on(4), on(5), on(7)), (vec![1], vec![], vec![1]));
    // a website clear leaves it alone, everything takes it
    db.record_web_duration("https://a.com/x", "", 60, at("07 08:00:00")).unwrap();
    db.clear_site_at(&[1], None, at("08 09:00:00")).unwrap();
    assert_eq!(rows(&db).len(), 2);
    db.clear_range_at(NaiveDate::MIN, NaiveDate::MAX, at("08 09:00:00")).unwrap();
    assert!(!db.has_timeline().unwrap());
}

/// The app is in front while its day, or the timeline, is cleared.
#[test]
fn a_running_use_starts_again_at_the_clear() {
    let db = with_apps();
    used(&db, "a", at("05 10:00:00"), 240);
    db.clear_app_at(1, Some((day(5), day(5))), at("05 10:04:40")).unwrap();
    db.record_app_duration("a", 60, at("05 10:04:00")).unwrap();
    assert_eq!(rows(&db), ["a 05 10:04:40-10:05:00 20"]);

    let db = with_apps();
    used(&db, "a", at("05 10:00:00"), 240);
    assert_eq!(db.clear_timeline_at(at("05 10:04:40")).unwrap(), 1);
    db.record_app_duration("a", 60, at("05 10:04:00")).unwrap();
    assert_eq!(rows(&db), ["a 05 10:04:40-10:05:00 20"]);
    assert_eq!(db.app_day_seconds(1, day(5)).unwrap(), 300, "the time stays");
}

/// 1.x and older versions clear without knowing the table.
#[test]
fn rows_without_time_are_removed() {
    let db = with_apps();
    used(&db, "a", at("05 09:30:00"), 7200);
    used(&db, "b", at("05 11:40:00"), 60);
    // a whole hour is gone, in another one a part: how much says nothing
    db.conn()
        .execute_batch("DELETE FROM HoursLogModels WHERE AppModelID=1 AND DataTime='2026-01-05 10:00:00'; UPDATE HoursLogModels SET Time=5 WHERE AppModelID=2; UPDATE HoursLogModels SET Time=0 WHERE AppModelID=1 AND DataTime='2026-01-05 11:00:00'")
        .unwrap();
    assert_eq!(db.repair_details().unwrap(), (0, 2));
    assert_eq!(rows(&db), ["a 05 09:30:00-10:00:00 1800", "b 05 11:40:00-11:41:00 60"]);
    assert_eq!(db.repair_details().unwrap(), (0, 0));
}

/// The clock is set back while an app is used, and later: rows never overlap within one app, and nothing gets too long.
#[test]
fn a_clock_that_is_set_back() {
    let db = with_apps();
    used(&db, "a", at("05 10:00:00"), 1800);
    used(&db, "a", at("05 10:10:00"), 1800);
    assert_eq!(rows(&db), ["a 05 10:00:00-10:40:00 2400"]);
    used(&db, "b", at("05 10:20:00"), 60);
    assert_eq!(rows(&db).last().unwrap(), "b 05 10:20:00-10:21:00 60");
    // from a time in the future, which later uses do not look at
    used(&db, "c", at("20 10:00:00"), 60);
    used(&db, "a", at("05 12:00:00"), 60);
    used(&db, "a", at("05 12:01:00"), 60);
    assert_eq!(rows(&db)[2..], ["a 05 12:00:00-12:02:00 120", "c 20 10:00:00-10:01:00 60"]);
}

/// xorshift, for made-up nights.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n) as i64
    }
}

/// Any day from 0 to 0, 2 to 2, 5 to 5 or 6 to 6 cuts no row, and an hour never has more used seconds than time.
#[test]
fn random_nights() {
    for seed in 1..=40u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let db = with_apps();
        db.conn().execute_batch("PRAGMA synchronous=OFF").unwrap();
        let (mut t, end) = (at("05 20:00:00"), at("06 08:00:00"));
        while t < end {
            let k = 1 + [r.below(4), r.below(60), r.below(900)][r.below(3) as usize];
            if r.below(100) < 85 {
                db.record_app_duration(["a", "b", "c", "d", "e", "f"][r.below(6) as usize], k, t).unwrap();
            }
            t += chrono::Duration::seconds(k);
        }
        let list = all(&db);
        assert!(!list.is_empty());
        let mut sums: HashMap<(i64, i64), i64> = HashMap::new();
        for s in &list {
            assert_eq!(hour_start(s.start), hour_start(s.end - 1));
            assert!(0 < s.used && s.used <= s.end - s.start && s.end - s.start >= MIN_ROW_SECS, "{s:?}");
            *sums.entry((s.app, hour_start(s.start))).or_default() += s.used;
        }
        for ((app, hour), secs) in sums {
            let have: i64 = db
                .conn()
                .query_row("SELECT Time FROM HoursLogModels WHERE AppModelID=?1 AND DataTime=?2", params![app, crate::db::fmt_dt(clock(hour))], |r| r.get(0))
                .unwrap();
            assert!(secs <= have, "seed {seed}: {secs} of {have}");
        }
        for (x, y) in list.iter().zip(&list[1..]) {
            assert!(x.end <= y.start, "one PC has one app in front: {x:?} {y:?}");
        }
        assert_eq!(db.repair_details().unwrap(), (0, 0));
        assert_eq!(joined(&list).iter().map(|s| s.used).sum::<i64>(), list.iter().map(|s| s.used).sum::<i64>());
    }
}

/// `(start, end, used)` in seconds of an hour.
fn st(app: i64, v: &[(i64, i64, i64)]) -> Vec<Stretch> {
    v.iter().map(|&(start, end, used)| Stretch { app, start, end, used }).collect()
}

#[test]
fn a_merge_takes_the_latest_seconds() {
    let take = |here: &[(i64, i64, i64)], theirs: &[(i64, i64, i64)], gain: i64| {
        let mut v: Vec<_> = take(&st(1, here), st(1, theirs), gain).iter().map(|r| (r.start, r.end, r.used)).collect();
        v.sort();
        v
    };
    let hour = [(0, 3600, 3600)];
    assert_eq!(take(&[], &hour, 1800), [(1800, 3600, 1800)], "merged at :30, cleared, merged again");
    assert_eq!(take(&hour, &hour, 0), []);
    assert_eq!(take(&[], &hour, 3600), hour);
    assert_eq!(take(&[(0, 1800, 1800)], &[(5, 1805, 1800)], 1800), [(1800, 1805, 5)], "the same app on two PCs");
    assert_eq!(take(&[(600, 900, 300)], &hour, 5000), [(0, 600, 600), (900, 3600, 2700)], "around what is here");
    assert_eq!(take(&[], &[(0, 1000, 500), (1000, 2000, 900)], 1000), [(900, 1000, 100), (1000, 2000, 900)]);
    // a row with gaps keeps its length when all of it comes, and never gives more than it has
    assert_eq!(take(&[(400, 500, 100)], &[(0, 1000, 600)], 3600), [(0, 400, 100), (500, 1000, 500)]);
    // two apps there are one here
    let mut two = st(1, &[(0, 600, 600)]);
    two.extend(st(1, &[(300, 900, 600)]));
    let mut v: Vec<_> = super::take(&[], two, 3600).iter().map(|r| (r.start, r.end)).collect();
    v.sort();
    assert_eq!(v, [(0, 300), (300, 900)]);
}

#[test]
fn stretches_that_touch_are_shown_as_one() {
    let mut list = st(1, &[(0, 3600, 3600), (3600, 7200, 3000), (7210, 7300, 90), (7311, 7400, 80)]);
    assert_eq!(joined(&list), st(1, &[(0, 7300, 6690), (7311, 7400, 80)]));
    // the other app had the few seconds in between
    list.extend(st(2, &[(7200, 7205, 5)]));
    list.sort_by_key(|r| (r.start, r.app));
    assert_eq!(joined(&list).iter().filter(|r| r.app == 1).count(), 3);
    // two computers at the same time
    let mut list = st(1, &[(0, 3600, 3600), (3600, 4000, 400)]);
    list.extend(st(2, &[(100, 3600, 3500), (3600, 5000, 1400)]));
    list.sort_by_key(|r| (r.start, r.app));
    assert_eq!(joined(&list).iter().map(|r| (r.app, r.start, r.end)).collect::<Vec<_>>(), [(1, 0, 4000), (2, 100, 5000)]);
}

/// From the engine to the rows, with the settings that say whether they are kept.
#[test]
fn through_the_tracker() {
    let db = std::sync::Arc::new(Db::open_in_memory().unwrap());
    let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
    let (mut engine, mut runs) = (Engine::new(), RunTracker::default());
    let mut go = |from: &str, app: Option<&str>, secs: i64| {
        for s in 0..secs {
            let now = at(from) + chrono::Duration::seconds(s);
            let foreground = app.map(|p| Observed { process: p.into(), exe_path: String::new(), trackable: true, title: None });
            let o = Observation { now, foreground, idle_ms: 0, locked: false, audio_playing: false, sleep_watch: true, paused: false, fullscreen: false };
            let segs = engine.tick(&o);
            commit(&shared, &mut runs, now, Ticked::of(&mut engine, segs));
        }
    };
    go("05 08:00:00", Some("a"), 90);
    go("05 08:01:30", None, 1);
    assert!(!db.has_timeline().unwrap(), "the user does not know yet");
    let mut c = Config::default();
    c.behavior.mark_told();
    shared.set_config(c.clone());
    go("05 09:00:00", Some("a"), 300);
    go("05 09:05:00", None, 2);
    go("05 09:05:02", Some("a"), 300);
    go("05 09:10:02", Some("b"), 60);
    go("05 09:11:02", None, 5);
    assert_eq!(rows(&db), ["a 05 09:00:00-09:10:02 600", "b 05 09:10:02-09:11:02 60"]);
    c.behavior.is_timeline_enabled = false;
    shared.set_config(c.clone());
    go("05 10:00:00", Some("a"), 90);
    go("05 10:01:30", None, 1);
    assert_eq!(db.app_day_seconds(1, day(5)).unwrap(), 780);
    assert_eq!(rows(&db).len(), 2, "off: nothing new, and what is there stays");
    // 1.x 风格 records the time and nothing else; 完整 goes on with it
    c.behavior.is_timeline_enabled = true;
    c.general.ui_mode = crate::config::UI_SIMPLE.into();
    shared.set_config(c.clone());
    assert!(!shared.filter.read().records_title("a"));
    go("05 11:00:00", Some("a"), 90);
    go("05 11:01:30", None, 1);
    assert_eq!((db.app_day_seconds(1, day(5)).unwrap(), rows(&db).len()), (870, 2));
    assert_eq!(*shared.config.read(), c, "what the user has chosen stays");
    c.general.ui_mode = "full".into();
    shared.set_config(c);
    assert!(shared.filter.read().records_title("a"));
    go("05 12:00:00", Some("a"), 90);
    go("05 12:01:30", None, 1);
    assert_eq!(rows(&db).len(), 3);
}

/// The newest row before a moment and the rows of a day are asked for all the time.
#[test]
fn questions_use_the_key() {
    let db = with_apps();
    let c = db.conn();
    for sql in [
        "SELECT Start, AppModelID, Seconds, Used FROM SessionLogModels WHERE Start<=5 ORDER BY Start DESC, AppModelID DESC LIMIT 1",
        "SELECT Seconds FROM SessionLogModels WHERE Start>=5 AND Start<=9 ORDER BY Start, AppModelID",
        "DELETE FROM SessionLogModels WHERE Start>=5 AND Start<5+3600 AND AppModelID=1",
    ] {
        let mut s = c.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let plan: Vec<String> = s.query_map([], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
        assert!(plan.iter().all(|p| p.starts_with("SEARCH")), "{plan:?}");
    }
    drop(c);
    assert_eq!(q(&db, "SELECT COUNT(*) FROM SessionLogModels"), 0);
}
