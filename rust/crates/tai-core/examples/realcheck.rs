//! Dump many statistics/insight calls on a real database as JSON (data-correctness check).
//!
//! Usage: cargo run -p tai-core --example realcheck -- <copy of data.db> <out.json>
//!
//! Always point it at a COPY: `Db::open` adds indexes / missing columns. The output is
//! diffed against independent SQL computations (tai_tools/realcheck.py).

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;
use serde_json::{json, Value};
use tai_core::timeutil::{month_range, week_range, year_range};
use tai_core::Db;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("date")
}

struct Out(BTreeMap<String, Value>);

impl Out {
    fn put<T: Serialize>(&mut self, key: String, v: Result<T>) {
        let v = match v {
            Ok(v) => serde_json::to_value(v).expect("json"),
            Err(e) => json!({ "error": e.to_string() }),
        };
        self.0.insert(key, v);
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (db_path, out_path) = (&args[1], &args[2]);
    let db = Db::open(std::path::Path::new(db_path))?;
    let today = d("2026-12-14");
    let mut o = Out(BTreeMap::new());

    // Ranges: (label, start, end)
    let days = ["2026-12-14", "2026-12-13", "2025-06-15", "2024-05-24"];
    let mut ranges: Vec<(String, NaiveDate, NaiveDate)> = Vec::new();
    for s in days {
        ranges.push((format!("day:{s}"), d(s), d(s)));
    }
    for s in days {
        let (a, b) = week_range(d(s));
        ranges.push((format!("week:{a}"), a, b));
    }
    for (y, m) in [(2026, 12), (2026, 11), (2025, 6), (2024, 5)] {
        let (a, b) = month_range(y, m);
        ranges.push((format!("month:{y}-{m:02}"), a, b));
    }
    for y in [2025, 2024, 2026] {
        let (a, b) = year_range(y);
        ranges.push((format!("year:{y}"), a, b));
    }

    for (label, s, e) in &ranges {
        let (s, e) = (*s, *e);
        let single = s == e;
        let is_year = label.starts_with("year");
        o.put(format!("app_usage|{label}"), db.app_usage(s, e, None, 0));
        o.put(format!("app_usage_take3_skip2|{label}"), db.app_usage(s, e, Some(3), 2));
        o.put(format!("total_seconds|{label}"), db.total_seconds(s, e));
        o.put(format!("app_count|{label}"), db.app_count(s, e));
        o.put(format!("category_totals|{label}"), db.category_totals(s, e));
        o.put(format!("web_totals|{label}"), db.web_totals(s, e));
        o.put(format!("site_usage|{label}"), db.site_usage(s, e, None, 0));
        o.put(format!("web_category_totals|{label}"), db.web_category_totals(s, e));
        o.put(format!("web_category_series|{label}"), db.web_category_series(s, e));
        o.put(format!("web_series|{label}"), db.web_series(s, e, None));
        if single {
            o.put(format!("hourly|{label}"), db.hourly(s, None));
            o.put(format!("hourly_app7|{label}"), db.hourly(s, Some(7)));
            o.put(format!("category_hourly|{label}"), db.category_hourly(s));
        } else {
            o.put(format!("daily|{label}"), db.daily(s, e, None));
            o.put(format!("daily_app7|{label}"), db.daily(s, e, Some(7)));
            o.put(format!("category_daily|{label}"), db.category_daily(s, e));
        }
        if let Ok(top) = db.site_usage(s, e, Some(1), 0) {
            if let Some(t) = top.first() {
                o.put(format!("web_series_topsite|{label}"), db.web_series(s, e, Some(t.site.id)).map(|v| json!({"site": t.site.id, "series": v})));
                if !is_year {
                    o.put(format!("page_visits_topsite|{label}"), db.page_visits(s, e, t.site.id).map(|v| json!({"site": t.site.id, "visits": v})));
                }
            }
        }
        // insights (app)
        o.put(format!("punchcard|{label}"), db.punchcard(s, e));
        o.put(format!("daily_rhythm|{label}"), db.daily_rhythm(s, e));
        o.put(format!("app_trends|{label}"), db.app_trends(s, e, 10));
        let len = (e - s).num_days() + 1;
        let (ps, pe) = if label.starts_with("month") {
            let p = s - Duration::days(1);
            month_range(p.year(), p.month())
        } else if is_year {
            year_range(s.year() - 1)
        } else {
            (s - Duration::days(len), s - Duration::days(1))
        };
        o.put(format!("period_compare|{label}"), db.period_compare(s, e, ps, pe, 20).map(|v| json!({"prev": [ps.to_string(), pe.to_string()], "rows": v})));
        o.put(format!("new_apps|{label}"), db.new_apps(s, e));
        o.put(format!("hour_profile|{label}"), db.hour_profile(s, e, None));
        o.put(format!("hour_profile_app7|{label}"), db.hour_profile(s, e, Some(7)));
        o.put(format!("focus_blocks|{label}"), db.focus_blocks(s, e));
        o.put(format!("category_apps|{label}"), db.category_apps(s, e, 0));
        o.put(format!("category_apps_top2|{label}"), db.category_apps(s, e, 2));
        // insights (web)
        o.put(format!("web_hours|{label}"), db.web_hours(s, e));
        o.put(format!("web_duration_histogram|{label}"), db.web_duration_histogram(s, e));
        o.put(format!("top_pages|{label}"), db.top_pages(s, e, 20));
        o.put(format!("web_coverage|{label}"), db.web_coverage(s, e));
        o.put(format!("site_trends|{label}"), db.site_trends(s, e, 10));
        o.put(format!("web_punchcard|{label}"), db.web_punchcard(s, e));
    }

    for y in [2024, 2025, 2026] {
        o.put(format!("monthly|{y}"), db.monthly(y, None));
        o.put(format!("monthly_app7|{y}"), db.monthly(y, Some(7)));
        o.put(format!("category_monthly|{y}"), db.category_monthly(y));
        o.put(format!("web_monthly|{y}"), db.web_monthly(y, None));
        o.put(format!("year_calendar|{y}"), db.year_calendar(y, None));
        o.put(format!("year_calendar_app7|{y}"), db.year_calendar(y, Some(7)));
    }

    for h in ["2026-12-14 10:00:00", "2026-12-13 21:00:00", "2025-06-15 15:00:00", "2024-08-23 18:00:00", "2024-11-02 19:00:00"] {
        let t = NaiveDateTime::parse_from_str(h, "%Y-%m-%d %H:%M:%S")?;
        o.put(format!("app_usage_in_hour|{h}"), db.app_usage_in_hour(t));
        o.put(format!("site_usage_in_hour|{h}"), db.site_usage_in_hour(t));
    }

    o.put("top_streaks|2026-12-14".into(), db.top_streaks_at(15, today));
    for id in [7, 332, 1040, 9, 20, 29, 620, 884, 1] {
        o.put(format!("app_streak|{id}"), db.app_streak_at(id, today));
    }

    std::fs::write(out_path, serde_json::to_string(&o.0)?)?;
    println!("wrote {} checks to {out_path}", o.0.len());
    Ok(())
}
