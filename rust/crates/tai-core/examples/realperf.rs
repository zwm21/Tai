//! Time the tai-core queries behind every page on a real (copied) database and print
//! `EXPLAIN QUERY PLAN` for the SQL they run.
//!
//! Usage: cargo run -p tai-core --example realperf -- <path to a COPY of data.db> [today yyyy-mm-dd] [runs]
//!
//! Opening the file through `Db::open` adds the `INDEXES` from db.rs (additive, C#-compatible),
//! so never point this at a live install.

use std::time::Instant;

use chrono::{Datelike, Duration, NaiveDate};
use tai_core::Db;

fn time<T>(runs: usize, name: &str, mut f: impl FnMut() -> anyhow::Result<T>, size: impl Fn(&T) -> usize) {
    let mut ms = Vec::new();
    let mut n = 0;
    for _ in 0..runs {
        let t = Instant::now();
        let v = f().unwrap_or_else(|e| panic!("{name}: {e:#}"));
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        n = size(&v);
    }
    let first = ms[0];
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = ms[ms.len() / 2];
    let flag = if med > 150.0 { "  <-- SLOW" } else { "" };
    println!("{name:<44} {first:>9.1} {med:>9.1} {n:>7}{flag}");
}

fn plan(db: &Db, name: &str, sql: &str) {
    let c = db.conn();
    let mut s = c.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap_or_else(|e| panic!("{name}: {e}"));
    // Unbound parameters (e.g. `?3`) are bound as NULL so the planner sees them as unknown, like at runtime.
    let nulls = vec![rusqlite::types::Null; s.parameter_count()];
    let rows: Vec<(i64, i64, String)> = s
        .query_map(rusqlite::params_from_iter(nulls), |r| Ok((r.get(0)?, r.get(1)?, r.get(3)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    println!("-- {name}");
    // indent by depth
    let mut depth: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    for (id, parent, detail) in rows {
        let d = depth.get(&parent).map_or(0, |d| d + 1);
        depth.insert(id, d);
        let warn = if detail.starts_with("SCAN ")
            && (detail.contains("WebBrowseLogModels") || detail.contains("WebUrlModels") || detail.contains("HoursLogModels"))
            && !detail.contains("USING")
        {
            "   <-- FULL SCAN"
        } else {
            ""
        };
        println!("   {}{detail}{warn}", "  ".repeat(d));
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: realperf <db copy> [today] [runs]");
    let today = args
        .get(2)
        .map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("today"))
        .unwrap_or_else(|| chrono::Local::now().date_naive());
    let runs: usize = args.get(3).map(|s| s.parse().expect("runs")).unwrap_or(3);

    let t = Instant::now();
    let db = Db::open(std::path::Path::new(path))?;
    println!("open (schema + indexes): {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);

    let week_s = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let week_e = week_s + Duration::days(6);
    let month_s = today.with_day(1).unwrap();
    let month_e = (month_s + Duration::days(32)).with_day(1).unwrap() - Duration::days(1);
    let year = today.year();
    let year_s = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
    let year_e = NaiveDate::from_ymd_opt(year, 12, 31).unwrap();
    let last30_s = today - Duration::days(29);
    let all_s = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();

    // biggest site (by visit rows) and app over the year
    let (big_site, big_app): (i64, i64) = {
        let c = db.conn();
        let s: i64 = c.query_row(
            "SELECT SiteId FROM WebBrowseLogModels GROUP BY SiteId ORDER BY COUNT(*) DESC LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        let a: i64 = c.query_row(
            "SELECT AppModelID FROM DailyLogModels WHERE AppModelID<>0 GROUP BY AppModelID ORDER BY SUM(Time) DESC LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        (s, a)
    };
    let big_cat: i64 = db.categories()?.first().map_or(0, |c| c.id);
    let big_wcat: i64 = db.web_categories()?.first().map_or(0, |c| c.id);
    println!("today={today} week={week_s}..{week_e} month={month_s}..{month_e} year={year} bigSite={big_site} bigApp={big_app}");
    println!();
    println!("{:<44} {:>9} {:>9} {:>7}", "query", "first ms", "median ms", "rows");

    let hour = today.and_hms_opt(10, 0, 0).unwrap();
    macro_rules! t {
        ($name:expr, $e:expr) => {
            time(runs, $name, || $e, |v| v.len())
        };
    }
    // ---- store.rs
    t!("all_apps", db.all_apps());
    t!("categories", db.categories());
    t!("apps_by_category", db.apps_by_category(big_cat));
    time(runs, "app_by_id", || db.app_by_id(big_app), |v| v.iter().count());
    t!("app_usage day", db.app_usage(today, today, None, 0));
    t!("app_usage year", db.app_usage(year_s, year_e, None, 0));
    t!("app_usage all-time", db.app_usage(all_s, today, None, 0));
    t!("app_usage_in_hour", db.app_usage_in_hour(hour));
    time(runs, "app_count year", || db.app_count(year_s, year_e), |_| 1);
    time(runs, "total_seconds year", || db.total_seconds(year_s, year_e), |_| 1);
    t!("hourly day", db.hourly(today, None));
    t!("hourly day app", db.hourly(today, Some(big_app)));
    t!("daily month", db.daily(month_s, month_e, None));
    t!("daily year app", db.daily(year_s, year_e, Some(big_app)));
    t!("monthly year", db.monthly(year, None));
    t!("monthly year app", db.monthly(year, Some(big_app)));
    t!("category_hourly day", db.category_hourly(today));
    t!("category_daily month", db.category_daily(month_s, month_e));
    t!("category_monthly year", db.category_monthly(year));
    t!("category_totals year", db.category_totals(year_s, year_e));
    t!("category_totals all-time", db.category_totals(all_s, today));
    // ---- web.rs
    t!("all_sites", db.all_sites());
    t!("web_categories", db.web_categories());
    t!("sites_by_category", db.sites_by_category(big_wcat));
    time(runs, "site_by_id", || db.site_by_id(big_site), |v| v.iter().count());
    t!("site_usage day", db.site_usage(today, today, None, 0));
    t!("site_usage month", db.site_usage(month_s, month_e, None, 0));
    t!("site_usage year", db.site_usage(year_s, year_e, None, 0));
    t!("site_usage_in_hour", db.site_usage_in_hour(hour));
    time(runs, "web_totals month", || db.web_totals(month_s, month_e), |_| 1);
    time(runs, "web_totals year", || db.web_totals(year_s, year_e), |_| 1);
    t!("web_series day", db.web_series(today, today, None));
    t!("web_series month", db.web_series(month_s, month_e, None));
    t!("web_series year site", db.web_series(year_s, year_e, Some(big_site)));
    t!("web_monthly year", db.web_monthly(year, None));
    t!("web_monthly year site", db.web_monthly(year, Some(big_site)));
    t!("web_category_series month", db.web_category_series(month_s, month_e));
    t!("web_category_series year", db.web_category_series(year_s, year_e));
    t!("web_category_totals year", db.web_category_totals(year_s, year_e));
    t!("page_visits bigSite week", db.page_visits(week_s, week_e, big_site));
    t!("page_visits bigSite year", db.page_visits(year_s, year_e, big_site));
    // ---- insights.rs
    t!("punchcard week", db.punchcard(week_s, week_e));
    t!("punchcard year", db.punchcard(year_s, year_e));
    t!("daily_rhythm month", db.daily_rhythm(month_s, month_e));
    t!("daily_rhythm year", db.daily_rhythm(year_s, year_e));
    t!("app_trends month top8", db.app_trends(month_s, month_e, 8));
    t!("app_trends year top8", db.app_trends(year_s, year_e, 8));
    t!(
        "period_compare month",
        db.period_compare(month_s, month_e, month_s - Duration::days(30), month_s - Duration::days(1), 10)
    );
    time(runs, "app_streak bigApp", || db.app_streak_at(big_app, today), |_| 1);
    t!("top_streaks 10", db.top_streaks_at(10, today));
    t!("new_apps month", db.new_apps(month_s, month_e));
    t!("new_apps year", db.new_apps(year_s, year_e));
    t!("year_calendar", db.year_calendar(year, None));
    t!("year_calendar app", db.year_calendar(year, Some(big_app)));
    t!("hour_profile month", db.hour_profile(month_s, month_e, None));
    t!("hour_profile year app", db.hour_profile(year_s, year_e, Some(big_app)));
    t!("focus_blocks week", db.focus_blocks(week_s, week_e));
    t!("focus_blocks month", db.focus_blocks(month_s, month_e));
    t!("category_apps month", db.category_apps(month_s, month_e, 0));
    // ---- web_insights.rs
    t!("web_hours month", db.web_hours(month_s, month_e));
    t!("web_hours year", db.web_hours(year_s, year_e));
    t!("web_duration_histogram month", db.web_duration_histogram(month_s, month_e));
    t!("web_duration_histogram year", db.web_duration_histogram(year_s, year_e));
    t!("top_pages month 20", db.top_pages(month_s, month_e, 20));
    t!("top_pages year 20", db.top_pages(year_s, year_e, 20));
    time(runs, "web_coverage month", || db.web_coverage(month_s, month_e), |v| v.browsers.len());
    time(runs, "web_coverage year", || db.web_coverage(year_s, year_e), |v| v.browsers.len());
    t!("site_trends last30 top26", db.site_trends(last30_s, today, 26));
    t!("site_trends month top26", db.site_trends(month_s, month_e, 26));
    t!("site_trends year top26", db.site_trends(year_s, year_e, 26));
    t!("web_punchcard year", db.web_punchcard(year_s, year_e));

    // ---- raw SQL (debug-built SQLite only, rows drained without decoding) to split SQL vs Rust cost
    println!();
    println!("==== raw SQL, year {year} ====");
    let raw = |name: &str, sql: &str| {
        let (a, b) = (format!("{year}-01-01 00:00:00"), format!("{year}-12-31 23:59:59"));
        time(runs, &format!("raw {name}"), || {
            let c = db.conn();
            let mut s = c.prepare(sql)?;
            let n = s.parameter_count();
            let mut rows = if n >= 2 { s.query(rusqlite::params![a, b])? } else { s.query([])? };
            let mut k = 0usize;
            while rows.next()?.is_some() {
                k += 1;
            }
            Ok(k)
        }, |k| *k);
    };
    let v = "SELECT UrlId, LogTime, MAX(SiteId) SiteId, SUM(COALESCE(Duration,0)) secs FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 GROUP BY UrlId, LogTime HAVING SUM(COALESCE(Duration,0)) > 0";
    raw("web_category_series", "SELECT l.LogTime, COALESCE(s.CategoryID,0), SUM(l.Duration) FROM WebBrowseLogModels l JOIN WebSiteModels s ON s.ID=l.SiteId WHERE l.LogTime>=?1 AND l.LogTime<=?2 GROUP BY l.LogTime, s.CategoryID");
    raw("web_category_series by day", "SELECT substr(l.LogTime,1,10) d, COALESCE(s.CategoryID,0), SUM(l.Duration) FROM WebBrowseLogModels l JOIN WebSiteModels s ON s.ID=l.SiteId WHERE l.LogTime>=?1 AND l.LogTime<=?2 GROUP BY d, s.CategoryID");
    raw("web_hour_buckets", &format!("SELECT LogTime, SUM(secs), COUNT(*) FROM ({v}) GROUP BY LogTime"));
    raw("web_hour_buckets flat", "SELECT LogTime, SUM(Duration), COUNT(DISTINCT CASE WHEN Duration>0 THEN UrlId END) FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 GROUP BY LogTime HAVING SUM(Duration)>0");
    raw("histogram", &format!("SELECT secs, COUNT(*) FROM ({v}) GROUP BY secs"));
    raw("top_pages", &format!("SELECT u.Url, u.Title, t.site, s.Domain, s.IconFile, u.IconFile, t.secs, t.visits, t.last FROM (SELECT UrlId, MAX(SiteId) site, SUM(secs) secs, COUNT(*) visits, MAX(LogTime) last FROM ({v}) GROUP BY UrlId) t JOIN WebUrlModels u ON u.ID=t.UrlId LEFT JOIN WebSiteModels s ON s.ID=t.site ORDER BY t.secs DESC, t.last DESC, t.UrlId LIMIT 20"));
    raw("site_usage", "SELECT SiteId, SUM(Duration) secs FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 GROUP BY SiteId");
    raw("site_trends series top26", "SELECT SiteId, LogTime, SUM(Duration) FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 AND SiteId IN (SELECT SiteId FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 GROUP BY SiteId ORDER BY SUM(Duration) DESC LIMIT 26) GROUP BY SiteId, LogTime");
    raw("site_trends series by day", "SELECT SiteId, substr(LogTime,1,10) d, SUM(Duration) FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 AND SiteId IN (SELECT SiteId FROM WebBrowseLogModels WHERE LogTime>=?1 AND LogTime<=?2 GROUP BY SiteId ORDER BY SUM(Duration) DESC LIMIT 26) GROUP BY SiteId, d");
    raw("page_visits", &format!("SELECT u.Url, u.Title, l.LogTime, l.Duration FROM WebBrowseLogModels l JOIN WebUrlModels u ON u.ID=l.UrlId WHERE l.SiteId={big_site} AND l.LogTime>=?1 AND l.LogTime<=?2 ORDER BY l.LogTime DESC, l.Duration DESC"));
    raw("all_sites", "SELECT s.ID, s.Title, s.Domain, s.Alias, s.CategoryID, s.IconFile, s.Duration FROM WebSiteModels s ORDER BY s.Duration DESC");

    // ---- query plans (literal year bounds; same SQL text as the library)
    println!();
    println!("==== EXPLAIN QUERY PLAN (year {year}) ====");
    let (ys, ye) = (format!("'{year}-01-01 00:00:00'"), format!("'{year}-12-31 23:59:59'"));
    let visits = format!(
        "SELECT UrlId, LogTime, MAX(SiteId) SiteId, SUM(COALESCE(Duration,0)) secs FROM WebBrowseLogModels \
         WHERE LogTime>={ys} AND LogTime<={ye} GROUP BY UrlId, LogTime HAVING SUM(COALESCE(Duration,0)) > 0"
    );
    let plans: Vec<(&str, String)> = vec![
        ("all_apps (derived TotalTime)", "SELECT a.ID, (SELECT COALESCE(SUM(dl.Time),0) FROM DailyLogModels dl WHERE dl.AppModelID = a.ID) FROM AppModels a ORDER BY a.ID".into()),
        ("merged_hours all (hour_sums/punchcard)", format!("SELECT DataTime, SUM(Time) FROM (SELECT DataTime, AppModelID, MIN(SUM(COALESCE(Time,0)), 3600) AS Time FROM HoursLogModels WHERE DataTime >= {ys} AND DataTime <= {ye} AND AppModelID <> 0 GROUP BY DataTime, AppModelID) GROUP BY DataTime")),
        ("merged_hours app", format!("SELECT DataTime, SUM(Time) FROM (SELECT DataTime, AppModelID, MIN(SUM(COALESCE(Time,0)), 3600) AS Time FROM HoursLogModels WHERE DataTime >= {ys} AND DataTime <= {ye} AND AppModelID = {big_app} GROUP BY DataTime, AppModelID) GROUP BY DataTime")),
        ("web_hour_buckets (new flat)", format!("SELECT LogTime, SUM(COALESCE(Duration,0)), COUNT(DISTINCT CASE WHEN Duration > 0 THEN UrlId END) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} GROUP BY LogTime HAVING SUM(COALESCE(Duration,0)) > 0")),
        ("top_pages (new 2-phase)", format!("WITH sums AS (SELECT UrlId, SUM(COALESCE(Duration,0)) secs FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} GROUP BY UrlId HAVING SUM(COALESCE(Duration,0)) > 0), t AS (SELECT l.UrlId, MAX(l.SiteId) site, s.secs, COUNT(DISTINCT l.LogTime) visits, MAX(l.LogTime) last FROM sums s JOIN WebBrowseLogModels l ON l.UrlId=s.UrlId AND l.LogTime>={ys} AND l.LogTime<={ye} AND l.Duration > 0 WHERE s.secs >= COALESCE((SELECT secs FROM sums ORDER BY secs DESC LIMIT 1 OFFSET 19), 0) GROUP BY l.UrlId) SELECT u.Url, t.secs FROM t JOIN WebUrlModels u ON u.ID=t.UrlId LEFT JOIN WebSiteModels s ON s.ID=t.site ORDER BY t.secs DESC, t.last DESC, t.UrlId LIMIT 20")),
        ("web_coverage web seconds (new)", format!("SELECT COALESCE(SUM(Duration),0) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye}")),
        ("all_sites", "SELECT s.ID FROM WebSiteModels s ORDER BY s.Duration DESC".into()),
        ("app_usage", format!("SELECT a.ID, t.secs FROM (SELECT AppModelID, SUM(Time) AS secs FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID <> 0 GROUP BY AppModelID) t JOIN AppModels a ON a.ID = t.AppModelID ORDER BY t.secs DESC LIMIT -1 OFFSET 0")),
        ("app_usage_in_hour", format!("SELECT a.ID, h.Time FROM HoursLogModels h JOIN AppModels a ON a.ID = h.AppModelID WHERE h.DataTime = {ys} AND h.Time > 0 ORDER BY h.Time DESC")),
        ("app_count", format!("SELECT COUNT(DISTINCT AppModelID) FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID <> 0 AND Time > 0")),
        ("hourly (all)", format!("SELECT DataTime, SUM(Time) FROM HoursLogModels WHERE DataTime >= {ys} AND DataTime <= {ye} AND AppModelID <> 0 GROUP BY DataTime")),
        ("hourly (app) / hour_sums app", format!("SELECT DataTime, SUM(Time) FROM HoursLogModels WHERE DataTime >= {ys} AND DataTime <= {ye} AND AppModelID = {big_app} GROUP BY DataTime")),
        ("daily_map (all)", format!("SELECT Date, SUM(Time) FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID <> 0 GROUP BY Date")),
        ("daily_map (app)", format!("SELECT Date, SUM(Time) FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID = {big_app} GROUP BY Date")),
        ("category_hourly", format!("SELECT h.DataTime, COALESCE(a.CategoryID,0), SUM(h.Time) FROM HoursLogModels h JOIN AppModels a ON a.ID = h.AppModelID WHERE h.DataTime >= {ys} AND h.DataTime <= {ye} GROUP BY h.DataTime, a.CategoryID")),
        ("category_daily", format!("SELECT d.Date, COALESCE(a.CategoryID,0), SUM(d.Time) FROM DailyLogModels d JOIN AppModels a ON a.ID = d.AppModelID WHERE d.Date >= {ys} AND d.Date <= {ye} GROUP BY d.Date, a.CategoryID")),
        ("category_totals", format!("SELECT COALESCE(a.CategoryID,0), SUM(d.Time) FROM DailyLogModels d JOIN AppModels a ON a.ID = d.AppModelID WHERE d.Date >= {ys} AND d.Date <= {ye} GROUP BY a.CategoryID ORDER BY 2 DESC")),
        ("site_usage", format!("SELECT s.ID, t.secs FROM (SELECT SiteId, SUM(Duration) secs FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} GROUP BY SiteId) t JOIN WebSiteModels s ON s.ID=t.SiteId ORDER BY t.secs DESC LIMIT -1 OFFSET 0")),
        ("site_usage_in_hour", format!("SELECT s.ID, t.secs FROM (SELECT SiteId, SUM(Duration) secs FROM WebBrowseLogModels WHERE LogTime={ys} GROUP BY SiteId) t JOIN WebSiteModels s ON s.ID=t.SiteId ORDER BY t.secs DESC")),
        ("web_totals", format!("SELECT COALESCE(SUM(Duration),0), COUNT(DISTINCT SiteId), COUNT(DISTINCT UrlId) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye}")),
        ("web_series (all, ?3=0)", format!("SELECT LogTime, SUM(Duration) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} AND (0 = 0 OR SiteId = 0) GROUP BY LogTime")),
        ("web_series (site) [bound ?3]", format!("SELECT LogTime, SUM(Duration) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} AND (?3 = 0 OR SiteId = ?3) GROUP BY LogTime")),
        ("web_category_series", format!("SELECT l.LogTime, COALESCE(s.CategoryID,0), SUM(l.Duration) FROM WebBrowseLogModels l JOIN WebSiteModels s ON s.ID=l.SiteId WHERE l.LogTime>={ys} AND l.LogTime<={ye} GROUP BY l.LogTime, s.CategoryID")),
        ("web_category_totals", format!("SELECT COALESCE(s.CategoryID,0), SUM(l.Duration) FROM WebBrowseLogModels l JOIN WebSiteModels s ON s.ID=l.SiteId WHERE l.LogTime>={ys} AND l.LogTime<={ye} GROUP BY s.CategoryID ORDER BY 2 DESC")),
        ("page_visits", format!("SELECT u.Url, u.Title, l.LogTime, l.Duration FROM WebBrowseLogModels l JOIN WebUrlModels u ON u.ID=l.UrlId WHERE l.SiteId={big_site} AND l.LogTime>={ys} AND l.LogTime<={ye} ORDER BY l.LogTime DESC, l.Duration DESC")),
        ("app_trends series", format!("SELECT AppModelID, Date, SUM(Time) FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID IN (1,2,3) GROUP BY AppModelID, Date")),
        ("active_days_of", "SELECT AppModelID, Date FROM DailyLogModels WHERE AppModelID IN (1,2,3) AND Time > 0".into()),
        ("top_streaks ids", format!("SELECT DISTINCT AppModelID FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID <> 0 AND Time > 0")),
        ("new_apps", format!("SELECT a.ID, t.first, t.secs FROM (SELECT AppModelID, MIN(Date) AS first, SUM(Time) AS secs FROM DailyLogModels WHERE Date >= {ys} AND Date <= {ye} AND AppModelID <> 0 AND Time > 0 GROUP BY AppModelID) t JOIN AppModels a ON a.ID = t.AppModelID WHERE NOT EXISTS (SELECT 1 FROM DailyLogModels p WHERE p.AppModelID = t.AppModelID AND p.Date < {ys} AND p.Time > 0) ORDER BY t.first DESC, t.secs DESC, a.ID")),
        ("focus_blocks", format!("SELECT DataTime, AppModelID, SUM(Time) FROM HoursLogModels WHERE DataTime >= {ys} AND DataTime <= {ye} AND AppModelID <> 0 GROUP BY DataTime, AppModelID")),
        ("web_hour_buckets (hours/punchcard)", format!("SELECT LogTime, SUM(secs), COUNT(*) FROM ({visits}) GROUP BY LogTime")),
        ("web_duration_histogram", format!("SELECT secs, COUNT(*) FROM ({visits}) GROUP BY secs")),
        ("top_pages", format!("SELECT u.Url, u.Title, t.site, s.Domain, s.IconFile, u.IconFile, t.secs, t.visits, t.last FROM (SELECT UrlId, MAX(SiteId) site, SUM(secs) secs, COUNT(*) visits, MAX(LogTime) last FROM ({visits}) GROUP BY UrlId) t JOIN WebUrlModels u ON u.ID=t.UrlId LEFT JOIN WebSiteModels s ON s.ID=t.site ORDER BY t.secs DESC, t.last DESC, t.UrlId LIMIT 20")),
        ("web_coverage", format!("SELECT a.ID, t.secs FROM (SELECT AppModelID, SUM(Time) secs FROM HoursLogModels WHERE DataTime>={ys} AND DataTime<={ye} GROUP BY AppModelID) t JOIN AppModels a ON a.ID=t.AppModelID WHERE t.secs > 0 ORDER BY t.secs DESC, a.ID")),
        ("site_trends series", format!("SELECT SiteId, LogTime, SUM(Duration) FROM WebBrowseLogModels WHERE LogTime>={ys} AND LogTime<={ye} AND SiteId IN (1,36,972) GROUP BY SiteId, LogTime")),
    ];
    for (name, sql) in plans {
        plan(&db, name, &sql);
    }
    Ok(())
}
