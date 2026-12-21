//! Tauri commands for website insights (owned by the backend-web agent).
//! Contract: `app/src/lib/insights.ts`. Dates are `yyyy-MM-dd`, inclusive.

use chrono::NaiveDate;
use tai_core::web_insights::*;
use tauri::State;

use crate::AppState;

type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(err: E) -> String {
    format!("{err:#}")
}

fn d(s: &str) -> R<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("bad date: {s}"))
}

#[tauri::command]
pub fn insight_web_hours(st: State<AppState>, start: String, end: String) -> R<Vec<WebHour>> {
    st.shared.db.web_hours(d(&start)?, d(&end)?).map_err(e)
}

#[tauri::command]
pub fn insight_web_duration_hist(st: State<AppState>, start: String, end: String) -> R<Vec<DurationBucket>> {
    st.shared.db.web_duration_histogram(d(&start)?, d(&end)?).map_err(e)
}

#[tauri::command]
pub fn insight_top_pages(st: State<AppState>, start: String, end: String, limit: usize) -> R<Vec<TopPage>> {
    st.shared.db.top_pages(d(&start)?, d(&end)?, limit).map_err(e)
}

#[tauri::command]
pub fn insight_web_coverage(st: State<AppState>, start: String, end: String) -> R<WebCoverage> {
    st.shared.db.web_coverage(d(&start)?, d(&end)?).map_err(e)
}

#[tauri::command]
pub fn insight_site_trends(st: State<AppState>, start: String, end: String, top: usize) -> R<Vec<SiteTrend>> {
    st.shared.db.site_trends(d(&start)?, d(&end)?, top).map_err(e)
}

#[tauri::command]
pub fn insight_web_punchcard(st: State<AppState>, start: String, end: String) -> R<Vec<WebPunchCell>> {
    st.shared.db.web_punchcard(d(&start)?, d(&end)?).map_err(e)
}

/// Visit history (newest first), paged. Async: years of rows must not block the UI thread.
#[tauri::command(async)]
pub fn insight_web_history(st: State<AppState>, start: String, end: String, limit: usize, offset: usize) -> R<WebHistory> {
    st.shared.db.web_history(d(&start)?, d(&end)?, limit, offset).map_err(e)
}

#[tauri::command(async)]
pub fn insight_site_hour_matrix(st: State<AppState>, start: String, end: String, top: usize) -> R<Vec<SiteHours>> {
    st.shared.db.site_hour_matrix(d(&start)?, d(&end)?, top).map_err(e)
}

#[tauri::command(async)]
pub fn insight_web_daily_by_site(st: State<AppState>, start: String, end: String, top: usize) -> R<SiteStream> {
    st.shared.db.web_daily_by_site(d(&start)?, d(&end)?, top).map_err(e)
}
