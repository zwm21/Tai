//! 检查更新 (#294): the button in 设置 › 关于 and the optional check after starting. The request itself is in
//! `tai_core::update`.

use std::path::PathBuf;
use std::time::Duration;

use chrono::Local;
use tai_core::diag::scrub_urls;
use tai_core::update::{fetch_latest, Release, State, STATE_FILE};
use tauri::{AppHandle, Emitter, Manager};

use crate::diagnostics::{ipc_err, ipc_fail};
use crate::AppState;

/// Payload: the newer [`Release`] found by the check after starting.
const UPDATE_EVENT: &str = "tai://update";
/// Leaves the login rush and a slow network time to settle.
const START_DELAY: Duration = Duration::from_secs(30);

fn state_path(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().shared.data_dir.join("Data").join(STATE_FILE)
}

fn check_on_start(app: &AppHandle) -> bool {
    app.state::<AppState>().shared.config.read().general.check_update_on_start
}

/// Ask GitHub and remember the answer; None = up to date. A failed check does not count as today's.
fn check(app: &AppHandle) -> anyhow::Result<Option<Release>> {
    let latest = fetch_latest()?;
    let current = app.package_info().version.to_string();
    log::info!("update check: latest release {}, running {current}", latest.version);
    let state = State { checked: Some(Local::now().date_naive()), latest: Some(latest) };
    if let Err(e) = state.save(&state_path(app)) {
        log::warn!("update check: remembering the answer failed: {e:#}");
    }
    Ok(state.newer_than(&current).cloned())
}

/// The newer release, None = up to date. Why a check failed goes to the log only.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<Release>, String> {
    let checked = tauri::async_runtime::spawn_blocking(move || check(&app)).await.map_err(ipc_err("check_update (task)"))?;
    checked.map_err(|e| {
        ipc_fail("check_update", format!("{e:#}"));
        crate::err::coded("check_update", "updateFailed", serde_json::json!({}))
    })
}

/// The newer release found by the last check, without asking again; None while 启动时检查更新 is off.
#[tauri::command]
pub fn known_update(app: AppHandle) -> Option<Release> {
    if !check_on_start(&app) {
        return None;
    }
    State::load(&state_path(&app)).newer_than(&app.package_info().version.to_string()).cloned()
}

/// Check once after starting when 启动时检查更新 is on, at most once a day.
pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("tai-update".into()).spawn(move || {
        std::thread::sleep(START_DELAY);
        if !check_on_start(&app) || State::load(&state_path(&app)).checked == Some(Local::now().date_naive()) {
            return;
        }
        match check(&app) {
            Ok(Some(release)) => {
                let _ = app.emit(UPDATE_EVENT, release);
            }
            Ok(None) => {}
            Err(e) => log::warn!("update check failed: {}", scrub_urls(&format!("{e:#}"))),
        }
    });
}
