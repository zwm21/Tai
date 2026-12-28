//! Tests of `usage_days.rs` and of every query that reads through it.
//!
//! The main one is [`twins`]: what a database gives for a day that starts at N must be what one gives for a day that
//! starts at midnight when everything in it happened N hours earlier.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDateTime};
use serde_json::Value;

use super::*;
use crate::catalog::{HourWindow, Kind};
use crate::cleared::Cleared;
use crate::config::Behavior;
use crate::db::{fmt_dt, parse_dt};
use crate::detail::DetailArgs;
use crate::filter::Filter;
use crate::models::{Category, CategoryBucket, DateRange, WebCategory};
use crate::session::TitleSpan;
use crate::site_share::ShareArgs;
use crate::timeutil::{clock_time, usage_time, with_day_start};

const HOURS: [u32; 4] = [1, 2, 5, 6];

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn at(s: &str) -> NaiveDateTime {
    parse_dt(s).unwrap()
}

/// xorshift, so that every run is the same.
struct Dice(u64);

impl Dice {
    fn next(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) as i64 % n
    }
}

/// One thing that happened.
#[derive(Clone)]
enum Op {
    App(&'static str, i64),
    Title(&'static str, String, i64),
    Web(String, i64),
    Link(i64),
    Back(i64),
}

const APPS: [&str; 6] = ["code", "chrome", "word", "game", "chat", "player"];
const SITES: [&str; 6] = ["https://a.com/", "https://www.a.com/x", "https://sub.a.com/", "https://b.org/", "https://c.net/", "https://d.io/"];

/// Seven weeks around new year with nights, breaks and days without use. One app at a time, so that no hour is full.
fn life(seed: u64) -> Vec<(NaiveDateTime, Op)> {
    let mut d = Dice(seed);
    let mut out = Vec::new();
    let mut t = at("2025-12-15 09:13:20");
    while t < at("2026-02-02 00:00:00") {
        t += Duration::seconds(match d.next(20) {
            0 => 20 * 3600 + d.next(30 * 3600),
            1..=2 => 5 * 3600 + d.next(5 * 3600),
            3..=8 => 600 + d.next(3600),
            _ => d.next(40),
        });
        let app = APPS[d.next(5) as usize];
        let secs = if d.next(4) == 0 { 60 + d.next(7000) } else { 5 + d.next(1500) };
        out.push((t, Op::App(app, secs)));
        match app {
            "chrome" => {
                let mut from = 0;
                while from < secs {
                    let n = (30 + d.next(900)).min(secs - from);
                    let page = format!("{}{}", SITES[d.next(6) as usize], d.next(4));
                    out.push((t + Duration::seconds(from), Op::Web(page, n)));
                    from += n;
                }
            }
            "word" | "game" => {
                let first = secs * d.next(100) / 100;
                for (from, n) in [(0, first), (first, secs - first)] {
                    if n > 0 {
                        out.push((t + Duration::seconds(from), Op::Title(app, format!("window {}", d.next(5)), n)));
                    }
                }
            }
            "code" if d.next(3) == 0 => out.push((t, Op::Link(secs))),
            "chat" => out.push((t, Op::Back(secs))),
            _ => {}
        }
        t += Duration::seconds(secs);
    }
    out
}

fn play(db: &Db, ops: &[(NaiveDateTime, Op)], earlier: i64) {
    for (t, op) in ops {
        let t = *t - Duration::hours(earlier);
        match op {
            Op::App(app, secs) => {
                db.ensure_app(app, "", "", "").unwrap();
                assert!(db.record_app_duration(app, *secs, t).unwrap());
            }
            Op::Title(app, title, seconds) => {
                db.record_title_spans(&[TitleSpan { process: app.to_string(), start: t, seconds: *seconds, title: Some(title.as_str().into()) }]).unwrap()
            }
            Op::Web(page, secs) => db.record_web_duration(page, "a page", *secs, t).unwrap(),
            Op::Link(secs) => {
                db.ensure_app("player", "", "", "").unwrap();
                assert!(db.record_link_duration("player", *secs, t).unwrap());
            }
            Op::Back(secs) => {
                db.ensure_app("player", "", "", "").unwrap();
                assert!(db.record_background_duration("player", *secs, t).unwrap());
            }
        }
    }
}

fn app(db: &Db, name: &str) -> i64 {
    db.app_by_name(name).unwrap().unwrap().id
}

/// Categories, with websites and windows of other ones in them.
fn sort(db: &Db) {
    let cat = |name: &str| db.create_category(&Category { name: name.into(), ..Default::default() }).unwrap();
    let (work, fun) = (cat("work"), cat("fun"));
    db.set_app_category(&[app(db, "code"), app(db, "word")], work).unwrap();
    db.set_app_category(&[app(db, "game")], fun).unwrap();
    db.set_app_category_members(&[], &[1, 4], fun).unwrap();
    db.set_window_category(app(db, "word"), "window 2", Some(fun)).unwrap();
    let news = db.create_web_category(&WebCategory { name: "news".into(), ..Default::default() }).unwrap();
    db.set_site_category(&[2, 3], news).unwrap();
}

fn json(v: impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}

/// The categories of an hour, day or month come in any order.
fn stacks(mut v: Vec<CategoryBucket>) -> Value {
    v.iter_mut().for_each(|b| b.values.sort());
    json(v)
}

/// Take fields out of an object, or out of all in a list.
fn without(mut v: Value, keys: &[&str]) -> Value {
    let one = |v: &mut Value| {
        for k in keys {
            assert!(v.as_object_mut().unwrap().remove(*k).is_some(), "{k}");
        }
    };
    match &mut v {
        Value::Array(list) => list.iter_mut().for_each(one),
        o => one(o),
    }
    v
}

/// A detail page without what is drawn on another axis when the day starts at midnight ([`the_axis_of_a_detail_page`]).
fn page(v: impl serde::Serialize) -> Value {
    let mut v = json(v);
    if v["trend"]["unit"] == "hour" {
        for k in ["keys", "values", "band"] {
            v["trend"][k].as_array_mut().unwrap().truncate(24);
        }
        // names for the lanes, which are left out below
        for k in ["apps", "sites"] {
            v.as_object_mut().unwrap().remove(k);
        }
    }
    for k in ["runs", "gantt", "lanes"] {
        v.as_object_mut().unwrap().remove(k);
    }
    // the last week has the time of all apps up to the end of that axis only
    if let Some(last) = v["share"].as_array_mut().and_then(|s| s.last_mut()) {
        last["all"] = Value::Null;
    }
    v
}

/// Everything the pages, the panel and the reminders read, by name.
fn reads(db: &Db) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    let mut put = |name: String, v: Value| assert!(out.insert(name.clone(), v).is_none(), "{name} twice");
    let filter = Filter::new(&Behavior::default());
    let ids: Vec<i64> = db.all_apps().unwrap().iter().map(|a| a.id).collect();
    let sites: Vec<i64> = db.all_sites().unwrap().iter().map(|s| s.id).collect();
    let end = date(2026, 2, 1);
    let kinds = [(Kind::App, "app", &ids), (Kind::Site, "site", &sites)];

    put("apps".into(), json(db.all_apps().unwrap()));
    let mut ranges = vec![
        (date(2026, 1, 12), date(2026, 1, 18), date(2026, 1, 5), date(2026, 1, 11)),
        (date(2026, 1, 1), date(2026, 1, 31), date(2025, 12, 1), date(2025, 12, 31)),
        (date(2026, 1, 1), date(2026, 12, 31), date(2025, 1, 1), date(2025, 12, 31)),
        (date(2000, 1, 1), date(9999, 12, 31), date(1990, 1, 1), date(1999, 12, 31)),
    ];
    ranges.extend((12..20).map(|d| (date(2026, 1, d), date(2026, 1, d), date(2026, 1, d - 1), date(2026, 1, d - 1))));
    for (a, b, pa, pb) in ranges {
        let mut put = |name: &str, v: Value| put(format!("{name} {a}..{b}"), v);
        put("app_usage", json(db.app_usage(a, b, None, 0).unwrap()));
        put("app_count", json(db.app_count(a, b).unwrap()));
        put("total_seconds", json(db.total_seconds(a, b).unwrap()));
        put("category_totals", json(db.category_totals(a, b).unwrap()));
        put("punchcard", json(db.punchcard(a, b).unwrap()));
        put("app_trends", json(db.app_trends(a, b, 5).unwrap()));
        put("period_compare", json(db.period_compare(a, b, pa, pb, 9).unwrap()));
        put("new_apps", json(db.new_apps(a, b).unwrap()));
        put("hour_profile", json(db.hour_profile(a, b, None).unwrap()));
        put("focus_blocks", json(db.focus_blocks(a, b).unwrap()));
        put("category_apps", json(db.category_apps(a, b, 3).unwrap()));
        put("app_hour_cells", json(db.app_hour_cells(a, b).unwrap()));
        put("app_cat_cells", json(db.app_cat_cells(a, b).unwrap()));
        put("site_app_usage", json(db.site_app_usage(a, b).unwrap()));
        put("window_usage", json(db.window_usage(a, b).unwrap()));
        put("background_days", json(db.background_days(a, b, &filter).unwrap()));
        put("app_day_rows", json(db.app_day_rows(a, b).unwrap()));
        put("site_day_rows", json(db.site_day_rows(a, b).unwrap()));
        put("table", json(crate::export::table_text(db, a, b, true).unwrap()));
        put("table_all", json(crate::export::table_text(db, a, b, false).unwrap()));
        put("site_usage", json(db.site_usage(a, b, None, 0).unwrap()));
        put("web_totals", json(db.web_totals(a, b).unwrap()));
        put("web_category_totals", json(db.web_category_totals(a, b).unwrap()));
        put("web_hours", json(db.web_hours(a, b).unwrap()));
        put("web_duration_histogram", json(db.web_duration_histogram(a, b).unwrap()));
        put("top_pages", json(db.top_pages(a, b, 20).unwrap()));
        put("web_coverage", json(db.web_coverage(a, b).unwrap()));
        put("web_history", json(db.web_history(a, b, 100, 3).unwrap()));
        put("web_punchcard", json(db.web_punchcard(a, b).unwrap()));
        put("web_hour_profile", json(db.web_hour_profile(a, b, None).unwrap()));
        for &id in &ids {
            put(&format!("windows {id}"), json(db.app_windows(id, a, b).unwrap()));
            put(&format!("links {id}"), format!("{:?}", db.link_hours(id, a, b).unwrap()).into());
            put(&format!("clear {id}"), json(db.app_clear_preview(id, Some((a, b))).unwrap()));
            put(&format!("hour_profile {id}"), json(db.hour_profile(a, b, Some(id)).unwrap()));
        }
        for &id in &sites {
            put(&format!("visits {id}"), json(db.page_visits(a, b, id).unwrap()));
            put(&format!("clear site {id}"), json(db.site_clear_preview(id, true, Some((a, b))).unwrap()));
            put(&format!("web_hour_profile {id}"), json(db.web_hour_profile(a, b, Some(id)).unwrap()));
        }
        for cut in [None, Some(3), Some(20)] {
            put(&format!("app_catalog {cut:?}"), json(db.app_catalog(a, b, pa, pb, cut, Some(&filter)).unwrap()));
            put(&format!("site_catalog {cut:?}"), json(db.site_catalog(a, b, pa, pb, cut, Some(&filter)).unwrap()));
            let args = ShareArgs { start: a, end: b, prev_start: pa, prev_end: pb, prev_cut_hour: cut, data_end: b.min(end), months_end: b.min(end), hours: None };
            put(&format!("shared {cut:?}"), json(db.app_catalog_shared(&args, None).unwrap()));
            // the same hours of the day, on the clock
            let hours = Some(HourWindow { from: 9 + day_start(), to: 18 + day_start() });
            put(&format!("site_catalog hours {cut:?}"), json(db.site_catalog_in((a, b), (pa, pb), cut, hours, Some(&filter)).unwrap()));
            put(&format!("shared hours {cut:?}"), json(db.app_catalog_shared(&ShareArgs { hours, ..args }, None).unwrap()));
        }
        for (kind, k, ids) in kinds {
            put(&format!("hour_profiles {k}"), json(db.hour_profiles(kind, ids, a, b).unwrap()));
            put(&format!("co_use {k}"), json(db.co_use(kind, a, b, a, a, 60, 6, true).unwrap()));
            for cat in 0..3 {
                put(&format!("category_hours {k} {cat}"), json(db.category_hours(kind, cat, a, b).unwrap()));
            }
        }
        if b.year() == 9999 {
            continue;
        }
        put("daily", json(db.daily(a, b, None).unwrap()));
        put("daily 1", json(db.daily(a, b, Some(1)).unwrap()));
        put("category_daily", stacks(db.category_daily(a, b).unwrap()));
        put("web_series", json(db.web_series(a, b, None).unwrap()));
        put("web_series 1", json(db.web_series(a, b, Some(1)).unwrap()));
        put("web_category_series", stacks(db.web_category_series(a, b).unwrap()));
        put("daily_rhythm", without(json(db.daily_rhythm(a, b).unwrap()), &["lateNightSeconds"]));
        put("site_trends", json(db.site_trends(a, b, 4).unwrap()));
        put("site_hour_matrix", json(db.site_hour_matrix(a, b, 4).unwrap()));
        put("web_daily_by_site", json(db.web_daily_by_site(a, b, 4).unwrap()));
        for (_, k, _) in kinds {
            for bucket in ["day", "week", "month"] {
                put(&format!("hour_tops {k} {bucket}"), json(db.hour_tops(k, a, b, bucket).unwrap()));
            }
        }
        let nows = ["2026-01-18 01:30:00", "2026-01-18 21:40:00", "2026-03-01 12:00:00"];
        for now in &nows[..if a == b && a != date(2026, 1, 18) { 1 } else { 3 }] {
            let args = DetailArgs { start: a, end: b, prev_start: pa, prev_end: pb, prev_cut_hour: Some(4), now: at(now) };
            for &id in &ids {
                put(&format!("app_detail {id} {now}"), page(db.app_detail(id, args).unwrap()));
            }
            for &id in &sites {
                put(&format!("site_detail {id} {now}"), page(db.site_detail(id, args).unwrap()));
            }
        }
    }
    for d in 12..20 {
        let day = date(2026, 1, d);
        put(format!("hourly {day}"), json(db.hourly(day, None).unwrap()));
        put(format!("hourly 1 {day}"), json(db.hourly(day, Some(1)).unwrap()));
        put(format!("category_hourly {day}"), stacks(db.category_hourly(day).unwrap()));
        put(format!("panel {day}"), format!("{:?}", db.panel_data(day).unwrap()).into());
        for a in APPS {
            put(format!("live {a} {day}"), json(db.live_totals(a, day).unwrap()));
            put(format!("day of {a} {day}"), json(db.app_day_seconds(app(db, a), day).unwrap()));
        }
        for &id in &sites {
            put(format!("day of site {id} {day}"), json(db.site_day_seconds(id, day).unwrap()));
        }
        for h in 0..24 {
            let t = day.and_hms_opt(h, 0, 0).unwrap();
            put(format!("apps at {t}"), json(db.app_usage_in_hour(t).unwrap()));
            put(format!("sites at {t}"), json(db.site_usage_in_hour(t).unwrap()));
        }
        for &id in &ids {
            put(format!("streak {id} {day}"), json(db.app_streak_at(id, day).unwrap()));
        }
        put(format!("streaks {day}"), json(db.top_streaks_at(5, day).unwrap()));
    }
    for y in [2025, 2026] {
        put(format!("monthly {y}"), json(db.monthly(y, None).unwrap()));
        put(format!("monthly 1 {y}"), json(db.monthly(y, Some(1)).unwrap()));
        put(format!("category_monthly {y}"), stacks(db.category_monthly(y).unwrap()));
        put(format!("web_monthly {y}"), json(db.web_monthly(y, None).unwrap()));
        put(format!("calendar {y}"), json(db.year_calendar(y, None).unwrap()));
        put(format!("calendar 1 {y}"), json(db.year_calendar(y, Some(1)).unwrap()));
    }
    put("window rule".into(), json(db.window_rule_preview(app(db, "word"), "window*").unwrap()));
    for (kind, k, ids) in kinds {
        for end in [date(2025, 12, 31), date(2026, 1, 15), end] {
            put(format!("category_timeline {k} {end}"), json(db.category_timeline(kind, end, 60).unwrap()));
            put(format!("category_year 2025 {k} {end}"), json(db.category_year(kind, 2025, end).unwrap()));
            put(format!("category_year {k} {end}"), json(db.category_year(kind, 2026, end).unwrap()));
            put(format!("hints {k} {end}"), json(db.uncategorized_hints(kind, end).unwrap()));
            put(format!("changes {k} {end}"), json(db.category_changes(kind, 1, end).unwrap()));
            put(format!("sparks {k} {end}"), json(db.catalog_sparks(kind, ids, end).unwrap()));
            put(format!("lifelines {k} {end}"), json(db.lifelines(kind, ids, end).unwrap()));
            put(format!("stopped {k} {end}"), json(db.stopped_items(kind, end, 60, 9).unwrap()));
        }
    }
    out
}

/// Where two results differ first.
fn diff(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().find_map(|(i, (x, y))| diff(&format!("{path}[{i}]"), x, y)),
        (Value::Object(x), Value::Object(y)) if x.keys().eq(y.keys()) => x.iter().find_map(|(k, v)| diff(&format!("{path}.{k}"), v, &y[k])),
        _ if a == b => None,
        _ => {
            let short = |v: &Value| v.to_string().chars().take(300).collect::<String>();
            Some(format!("{path}: {}\n   instead of {}", short(a), short(b)))
        }
    }
}

/// `(day, app) -> seconds` worked out here from the stored tables.
fn expected(db: &Db) -> BTreeMap<(String, i64), i64> {
    let c = db.conn();
    let read = |sql: &str| -> Vec<(String, i64, i64)> {
        c.prepare(sql).unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, f64>(2)? as i64))).unwrap().map(Result::unwrap).collect()
    };
    let (mut out, mut hours) = (BTreeMap::new(), BTreeMap::new());
    for (t, app, secs) in read("SELECT DataTime, AppModelID, TOTAL(Time) FROM main.HoursLogModels GROUP BY 1, 2") {
        let secs = secs.min(HOUR_CAP);
        *out.entry((fmt_dt(usage_time(at(&t)).date().and_hms_opt(0, 0, 0).unwrap()), app)).or_insert(0) += secs;
        *hours.entry((format!("{} 00:00:00", &t[..10]), app)).or_insert(0) += secs;
    }
    for (day, app, secs) in read("SELECT Date, AppModelID, TOTAL(Time) FROM main.DailyLogModels GROUP BY 1, 2") {
        let rest = secs.min(DAY_CAP) - hours.get(&(day.clone(), app)).unwrap_or(&0);
        if rest > 0 {
            *out.entry((day, app)).or_insert(0) += rest;
        }
    }
    out.into_iter().filter(|x| x.1 > 0).map(|(k, v)| (k, v.min(DAY_CAP))).collect()
}

fn days(db: &Db) -> BTreeMap<(String, i64), i64> {
    let c = db.conn();
    let mut s = c.prepare("SELECT Date, AppModelID, Time FROM UsageDays").unwrap();
    let mut out = BTreeMap::new();
    for r in s.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?))).unwrap() {
        let (k, v) = r.unwrap();
        assert!(out.insert(k, v).is_none(), "a day of an app twice");
    }
    out
}

fn check_days(db: &Db) {
    assert_eq!(days(db), expected(db), "day starts at {}", day_start());
}

/// Every stored row.
fn rows(db: &Db) -> Vec<String> {
    let c = db.conn();
    let tables: Vec<String> =
        c.prepare("SELECT name FROM main.sqlite_master WHERE type='table' ORDER BY 1").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    let mut out = Vec::new();
    for t in tables {
        let mut s = c.prepare(&format!("SELECT * FROM main.{t}")).unwrap();
        let n = s.column_count();
        let rows = s.query_map([], |r| (0..n).map(|i| Ok(format!("{:?}", r.get_ref(i)?))).collect::<rusqlite::Result<Vec<_>>>()).unwrap();
        out.extend(rows.map(|r| format!("{t} {:?}", r.unwrap())));
    }
    out.sort();
    out
}

fn q(db: &Db, sql: &str) -> i64 {
    db.conn().query_row(sql, [], |r| r.get::<_, Option<i64>>(0)).unwrap().unwrap_or(0)
}

#[test]
fn twins() {
    let ops = life(11);
    let real = Db::open_in_memory().unwrap();
    real.set_timeline(true);
    // It must not matter what the day started at while it was recorded.
    for (i, part) in ops.chunks(ops.len() / 5 + 1).enumerate() {
        with_day_start([0, 5, 1, 0, 6][i], || play(&real, part, 0));
    }
    with_day_start(0, || sort(&real));
    let before = rows(&real);
    for n in HOURS {
        let twin = Db::open_in_memory().unwrap();
        twin.set_timeline(true);
        with_day_start(0, || {
            play(&twin, &ops, n.into());
            sort(&twin);
        });
        let got = with_day_start(n, || reads(&real));
        let want = with_day_start(0, || reads(&twin));
        assert!(got.keys().eq(want.keys()));
        assert!(got.len() > 1500 && got.values().filter(|v| v.to_string().len() > 4).count() * 2 > got.len(), "enough to compare");
        let wrong: Vec<String> = got.iter().filter_map(|(k, v)| diff(k, v, &want[k])).collect();
        assert!(wrong.is_empty(), "{} results differ with a day that starts at {n}:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));

        // These have the time on the clock.
        let (a, b) = (date(2026, 1, 12), date(2026, 1, 18));
        let on_clock = |t: &str| fmt_dt(at(t) + Duration::hours(n.into()));
        let ((d1, h1), (d2, h2)) = (with_day_start(n, || real.export_rows(a, b).unwrap()), with_day_start(0, || twin.export_rows(a, b).unwrap()));
        assert_eq!(d1, d2);
        assert_eq!(h1, h2.into_iter().map(|(t, a, s)| (on_clock(&t), a, s)).collect::<Vec<_>>());
        let (w1, w2) = (with_day_start(n, || real.web_export_rows(a, b).unwrap()), with_day_start(0, || twin.web_export_rows(a, b).unwrap()));
        assert!(!w1.is_empty());
        assert_eq!(w1, w2.into_iter().map(|(t, p, u, s)| (on_clock(&t), p, u, s)).collect::<Vec<_>>());
        let (t1, t2) = (with_day_start(n, || real.title_export_rows(a, b).unwrap()), with_day_start(0, || twin.title_export_rows(a, b).unwrap()));
        assert!(!t1.is_empty());
        assert_eq!(t1, t2.into_iter().map(|(t, a, p, s)| (on_clock(&t), a, p, s)).collect::<Vec<_>>());
        for d in 8..22 {
            // (rows are cut at the hours of the clock, which are the same)
            let day = date(2026, 1, d);
            let (x, y) = (with_day_start(n, || real.app_times(day).unwrap()), with_day_start(0, || twin.app_times(day).unwrap()));
            assert_eq!(x.iter().map(|r| (r.app, r.start - i64::from(n) * 3600, r.used)).collect::<Vec<_>>(), y.iter().map(|r| (r.app, r.start, r.used)).collect::<Vec<_>>());
        }
    }
    assert!(rows(&real) == before, "reading changed something");
}

/// The page of an app shows a day that starts at midnight from 6 to 6, any other one from its start to its end.
#[test]
fn the_axis_of_a_detail_page() {
    let db = Db::open_in_memory().unwrap();
    db.ensure_app("code", "", "", "").unwrap();
    for (t, secs) in [("2026-01-14 23:00:00", 1800), ("2026-01-15 02:00:00", 1200), ("2026-01-15 05:00:00", 600), ("2026-01-15 09:00:00", 300)] {
        db.record_app_duration("code", secs, at(t)).unwrap();
    }
    let read = |n: u32, d: u32| {
        with_day_start(n, || {
            let day = date(2026, 1, d);
            let args = DetailArgs { start: day, end: day, prev_start: date(2026, 1, d - 1), prev_end: date(2026, 1, d - 1), prev_cut_hour: None, now: at("2026-01-20 12:00:00") };
            json(db.app_detail(1, args).unwrap())
        })
    };
    let hours = |v: &Value| -> Vec<(usize, i64)> {
        let row = &v["gantt"]["rows"][0]["hours"];
        assert_eq!(row.as_array().unwrap().len(), 24);
        row.as_array().unwrap().iter().enumerate().filter(|x| x.1 != 0).map(|(i, s)| (i, s.as_i64().unwrap())).collect()
    };
    let v = read(0, 14);
    assert_eq!((v["trend"]["values"].as_array().unwrap().len(), hours(&v)), (30, vec![(17, 1800), (20, 1200), (23, 600)]));
    let v = read(5, 14);
    assert_eq!((v["trend"]["values"].as_array().unwrap().len(), hours(&v)), (24, vec![(18, 1800), (21, 1200)]));
    let v = read(5, 15);
    assert_eq!(hours(&v), [(0, 600), (4, 300)]);
}

/// Extra seconds in day rows, days without hours, short and doubled day rows: what 1.x can leave behind.
fn spoil(db: &Db) {
    db.conn()
        .execute_batch(
            "UPDATE DailyLogModels SET Time=Time+700 WHERE ID%5=0;
             UPDATE DailyLogModels SET Time=Time/2 WHERE ID%7=0;
             INSERT INTO DailyLogModels (Date, Time, AppModelID) VALUES ('2026-01-13 00:00:00',500,1),('2026-01-13 00:00:00',90,1),
               ('2025-11-02 00:00:00',4000,2),('2026-01-16 00:00:00',90000,3),('2026-01-15 00:00:00',0,4);
             INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2026-01-14 03:00:00',3000,1),('2026-01-14 03:00:00',3000,1),('2026-01-10 02:00:00',NULL,2);",
        )
        .unwrap();
    db.conn().execute_batch("UPDATE AppModels SET TotalTime=(SELECT COALESCE(SUM(Time),0) FROM DailyLogModels WHERE AppModelID=AppModels.ID)").unwrap();
}

#[test]
fn days_follow_every_write() {
    let ops = life(5);
    let db = Db::open_in_memory().unwrap();
    with_day_start(5, || {
        for (i, part) in ops.chunks(97).enumerate() {
            play(&db, part, 0);
            check_days(&db);
            if i == 3 {
                spoil(&db);
                // written behind its back: made again when something else changes the hour
                with_day_start(0, || db.app_count(date(2026, 1, 1), date(2026, 1, 2)).unwrap());
                check_days(&db);
            }
        }
        db.merge_apps(app(&db, "chat"), app(&db, "game")).unwrap();
        check_days(&db);
    });
}

#[test]
fn setting_it_changes_nothing_that_is_stored() {
    let db = Db::open_in_memory().unwrap();
    with_day_start(0, || {
        play(&db, &life(7), 0);
        spoil(&db);
        let (before, want) = (rows(&db), db.daily(date(2026, 1, 1), date(2026, 1, 9), None).unwrap());
        let epoch = db.version().unwrap();
        for n in [5, 6, 1, 0, 3, 0] {
            db.set_day_start(n).unwrap();
            assert_eq!(day_start(), n);
            if n > 0 {
                check_days(&db);
            }
            assert!(rows(&db) == before);
        }
        assert_ne!(db.version().unwrap(), epoch, "the panel reads again");
        assert_eq!(db.daily(date(2026, 1, 1), date(2026, 1, 9), None).unwrap(), want);
        // all of the time is somewhere
        db.set_day_start(5).unwrap();
        assert_eq!(days(&db).values().sum::<i64>(), expected(&db).values().sum::<i64>());
    });
}

#[test]
fn another_program_writes_and_the_file_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let (file, other) = (dir.path().join("a.db"), dir.path().join("b.db"));
    with_day_start(5, || {
        let db = Db::open(&file).unwrap();
        play(&db, &life(3)[..200], 0);
        check_days(&db);
        let c = rusqlite::Connection::open(&file).unwrap();
        c.execute_batch(
            "INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES ('2026-01-21 02:00:00',1000,1);
             INSERT INTO DailyLogModels (Date, Time, AppModelID) VALUES ('2026-01-21 00:00:00',1000,1);",
        )
        .unwrap();
        assert_eq!(db.app_day_seconds(1, date(2026, 1, 20)).unwrap(), 1000);
        check_days(&db);
        drop(c);

        let two = Db::open(&other).unwrap();
        play(&two, &life(4)[..150], 0);
        let want = days(&two);
        drop(two);
        db.replace_from(&other).unwrap();
        assert_eq!(days(&db), want);
        check_days(&db);
        // a file that is none
        std::fs::write(&other, "nothing").unwrap();
        assert!(db.replace_from(&other).is_err());
        assert_eq!(days(&db), want);
        db.replace_with_empty().unwrap();
        assert!(days(&db).is_empty());
    });
    // the file has nothing of it
    let c = rusqlite::Connection::open(&file).unwrap();
    assert_eq!(c.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name LIKE '%usage%'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

/// Clearing the days on the screen takes just these, and the days around them stay to the second.
#[test]
fn clearing_days() {
    let mut d = Dice(77);
    let ops = life(21);
    let whole = Db::open_in_memory().unwrap();
    with_day_start(0, || {
        play(&whole, &ops, 0);
        spoil(&whole);
    });
    for round in 0..24 {
        let db = Db::open_in_memory().unwrap();
        crate::db::copy_content(&whole.conn(), &mut db.conn()).unwrap();
        with_day_start(HOURS[round % 4], || {
            let a = date(2025, 12, 28) + Duration::days(d.next(25));
            let b = a + Duration::days(d.next(4) * d.next(4));
            let one = (d.next(2) == 0).then(|| 1 + d.next(5));
            let before = days(&db);
            let hours = "SELECT group_concat(x) FROM (SELECT DataTime||' '||AppModelID||' '||Time x FROM HoursLogModels WHERE Time>0 ORDER BY 1)";
            let text = |db: &Db| db.conn().query_row(hours, [], |r| r.get::<_, String>(0)).unwrap();
            let hours_before = text(&db);
            let now = at("2026-03-01 12:00:00");
            match one {
                Some(id) => {
                    let said = db.clear_app_at(id, Some((a, b)), now).unwrap();
                    let gone: i64 = before.iter().filter(|((day, app), _)| *app == id && (a..=b).contains(&at(day).date())).map(|x| x.1).sum();
                    assert_eq!(json(said)["seconds"], gone);
                }
                None => db.clear_range_at(a, b, now).unwrap(),
            }
            let hit = |day: NaiveDate, app: i64| (a..=b).contains(&day) && one.is_none_or(|id| id == app);
            let want: BTreeMap<_, _> = before.into_iter().filter(|((day, app), _)| !hit(at(day).date(), *app)).collect();
            assert_eq!(days(&db), want, "{a}..{b} of {one:?}, day starts at {}", day_start());
            check_days(&db);
            let left: Vec<&str> = hours_before
                .split(',')
                .filter(|x| {
                    let v: Vec<&str> = x.split(' ').collect();
                    !hit(usage_time(at(&format!("{} {}", v[0], v[1]))).date(), v[2].parse().unwrap())
                })
                .collect();
            assert_eq!(text(&db), left.join(","));
            assert_eq!(q(&db, "SELECT COUNT(*) FROM AppModels WHERE TotalTime<>(SELECT COALESCE(SUM(Time),0) FROM DailyLogModels WHERE AppModelID=AppModels.ID)"), 0);
        });
    }
}

/// Ranges somebody can type, and all time.
#[test]
fn clearing_odd_ranges() {
    let db = Db::open_in_memory().unwrap();
    with_day_start(5, || {
        play(&db, &life(9)[..300], 0);
        let before = (rows(&db), days(&db));
        // the wrong way round
        db.clear_range(date(2026, 1, 10), date(2025, 12, 10)).unwrap();
        assert!((rows(&db), days(&db)) == before);
        db.clear_app(1, None).unwrap();
        assert!(days(&db).keys().all(|k| k.1 != 1) && !days(&db).is_empty());
        check_days(&db);
        db.clear_range(date(2000, 1, 1), date(9999, 12, 31)).unwrap();
        assert!(days(&db).is_empty());
        for t in ["HoursLogModels", "DailyLogModels", "SessionLogModels", "TitleHourLogModels", "LinkLogModels", "BackgroundLogModels", "WebBrowseLogModels"] {
            assert_eq!(q(&db, &format!("SELECT COUNT(*) FROM {t}")), 0, "{t}");
        }
    });
}

/// What was cleared does not come back: not with the same file, and not with what the tracker writes late.
#[test]
fn cleared_days_stay_away() {
    let src = Db::open_in_memory().unwrap();
    with_day_start(0, || {
        play(&src, &life(31), 0);
        spoil(&src);
    });
    for n in HOURS {
        let here = Db::open_in_memory().unwrap();
        let merge = || {
            let rep = crate::merge::merge_into(&mut here.conn(), &src.conn()).unwrap();
            here.usage_replaced(&here.conn()).unwrap();
            (rep.added_seconds, rep.added_web_seconds)
        };
        with_day_start(n, || {
            assert!(merge().0 > 0);
            assert_eq!(merge(), (0, 0));
            let r: DateRange = Some((date(2026, 1, 13), date(2026, 1, 15)));
            here.clear_range_at(date(2026, 1, 13), date(2026, 1, 15), at("2026-03-01 12:00:00")).unwrap();
            let left = days(&here);
            assert_eq!(merge(), (0, 0), "day starts at {n}");
            here.clear_app_at(2, r, at("2026-03-01 12:00:00")).unwrap();
            assert_eq!(merge(), (0, 0));
            assert_eq!(days(&here), left);
            check_days(&here);
        });
    }

    let db = Db::open_in_memory().unwrap();
    db.ensure_app("code", "", "", "").unwrap();
    with_day_start(5, || {
        // at 3 at night "today" is the 14th
        db.clear_range_at(date(2026, 1, 14), date(2026, 1, 14), at("2026-01-15 03:00:00")).unwrap();
        db.record_app_duration("code", 3 * 3600, at("2026-01-15 01:00:00")).unwrap();
        db.record_app_duration("code", 7200, at("2026-01-14 04:00:00")).unwrap();
        assert_eq!(days(&db).into_iter().collect::<Vec<_>>(), [(("2026-01-13 00:00:00".into(), 1), 3600), (("2026-01-14 00:00:00".into(), 1), 3600)]);
        db.cleared.lock().add(Cleared::All, Some((date(2026, 1, 15), date(2026, 1, 15))), at("2026-02-01 00:00:00"));
        db.record_app_duration("code", 7200, at("2026-01-15 04:00:00")).unwrap();
        assert_eq!(db.app_day_seconds(1, date(2026, 1, 15)).unwrap(), 0);
        assert_eq!(db.app_day_seconds(1, date(2026, 1, 14)).unwrap(), 7200);
    });
}

#[test]
fn a_late_night_is_one_night() {
    let db = Db::open_in_memory().unwrap();
    db.ensure_app("code", "", "", "").unwrap();
    for (t, secs) in [("2026-01-14 23:00:00", 100), ("2026-01-15 00:00:00", 20), ("2026-01-15 02:00:00", 3), ("2026-01-15 05:00:00", 4000)] {
        db.record_app_duration("code", secs, at(t)).unwrap();
    }
    let night = |n: u32| {
        with_day_start(n, || {
            let v = db.daily_rhythm(date(2026, 1, 13), date(2026, 1, 15)).unwrap();
            v.iter().map(|d| (d.seconds, d.late_night_seconds)).collect::<Vec<_>>()
        })
    };
    // to 5 by the clock; with a later start of the day to that
    assert_eq!(night(0), [(0, 0), (100, 0), (4023, 23)]);
    assert_eq!(night(1), [(0, 0), (120, 20), (4003, 3)]);
    assert_eq!(night(5), [(0, 0), (123, 23), (4000, 0)]);
    assert_eq!(night(6), [(0, 0), (3723, 3623), (400, 0)]);
}

/// The start is read from the settings, and a hand-edited one cannot do harm.
#[test]
fn from_the_settings() {
    let shared = |hour: u32| {
        let mut c = crate::config::Config::default();
        c.behavior.day_start_hour = hour;
        crate::tracker::Shared::new(std::sync::Arc::new(Db::open_in_memory().unwrap()), std::env::temp_dir(), c)
    };
    with_day_start(0, || {
        assert_eq!((shared(5).config.read().behavior.day_start_hour, day_start()), (5, 5));
        shared(99);
        assert_eq!(day_start(), 6);
        shared(0);
        assert_eq!(day_start(), 0);
        // in 1.x 风格 it starts at midnight
        let s = shared(5);
        let mut c = s.config.read().clone();
        for (mode, hour) in [("simple", 0), ("full", 5), ("", 5), ("simple", 0)] {
            c.general.ui_mode = mode.into();
            s.set_config(c.clone());
            assert_eq!((day_start(), s.config.read().behavior.day_start_hour), (hour, 5), "{mode}");
        }
    });
}

#[test]
fn hours_there_and_back() {
    with_day_start(0, || {
        assert_eq!((usage_sql("x"), usage_in("x")), ("x".into(), "x >= ?1 AND x <= ?2".into()));
    });
    with_day_start(5, || {
        let t = at("2026-01-01 04:59:59");
        assert_eq!((usage_time(t), clock_time(usage_time(t))), (at("2025-12-31 23:59:59"), t));
        let c = rusqlite::Connection::open_in_memory().unwrap();
        let one = |sql: String, p: &str| c.query_row(&format!("SELECT {sql}"), [p], |r| r.get::<_, Option<String>>(0)).unwrap();
        assert_eq!(one(usage_sql("?1"), "2026-01-01 04:00:00").unwrap(), "2025-12-31 23:00:00");
        // no date: as it is
        assert_eq!(one(usage_sql("?1"), "").unwrap(), "");
        assert_eq!(one(stored("?1"), "2026-01-01 23:59:59").unwrap(), "2026-01-02 04:59:59");
        assert_eq!(one(stored("?1"), crate::store::ALL_HI).unwrap(), crate::store::ALL_HI);
    });
}
