//! Tauri commands for the app / site detail pages (round-2 design A). Contract: `app/src/lib/api.ts`
//! (`AppDetail`, `SiteDetail`) + `app/src/lib/detail.ts`. Dates `yyyy-MM-dd`, inclusive.

use chrono::NaiveDate;
use tai_core::detail::{AppDetail, DetailArgs, SiteDetail};
use tai_core::timeutil::usage_now;
use tauri::State;

use crate::AppState;

type R<T> = Result<T, String>;

fn d(s: &str) -> R<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| crate::diagnostics::ipc_fail("(argument)", format!("bad date: {s}")))
}

fn args(start: &str, end: &str, prev_start: &str, prev_end: &str, prev_cut_hour: Option<u32>) -> R<DetailArgs> {
    Ok(DetailArgs {
        start: d(start)?,
        end: d(end)?,
        prev_start: d(prev_start)?,
        prev_end: d(prev_end)?,
        prev_cut_hour,
        now: usage_now(),
    })
}

/// Everything the app detail page shows for one period. `prev_*` / `prev_cut_hour` like `app_catalog`.
#[tauri::command(async)]
pub fn app_detail(
    st: State<AppState>,
    app_id: i64,
    start: String,
    end: String,
    prev_start: String,
    prev_end: String,
    prev_cut_hour: Option<u32>,
) -> R<AppDetail> {
    let a = args(&start, &end, &prev_start, &prev_end, prev_cut_hour)?;
    st.shared.db.app_detail(app_id, a).map_err(crate::diagnostics::ipc_err("app_detail"))
}

/// Everything the site detail page shows. A main-domain root site (`www.bilibili.com`) includes its sub-domains.
#[tauri::command(async)]
pub fn site_detail(
    st: State<AppState>,
    site_id: i64,
    start: String,
    end: String,
    prev_start: String,
    prev_end: String,
    prev_cut_hour: Option<u32>,
) -> R<SiteDetail> {
    let a = args(&start, &end, &prev_start, &prev_end, prev_cut_hour)?;
    st.shared.db.site_detail(site_id, a).map_err(crate::diagnostics::ipc_err("site_detail"))
}
