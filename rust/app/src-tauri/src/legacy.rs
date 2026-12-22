//! "从 1.x 导入": IPC commands around `tai_core::legacy` (discovery, import, marker, 1.x autostart).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tai_core::legacy::{self, Env, ImportError, LegacyCandidate, LegacyStatus};
use tai_core::tracker::Tracker;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{is_sandbox, AppState};

type R<T> = Result<T, String>;

/// One import at a time.
static IMPORTING: AtomicBool = AtomicBool::new(false);

fn root(st: &State<AppState>) -> PathBuf {
    st.shared.data_dir.clone()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(crate::diagnostics::ipc_err("legacy (blocking task)"))?
}

/// Marker state, whether 2.0 is a fresh install (no records older than 7 days) and whether it has any records.
#[tauri::command]
pub fn legacy_status(st: State<AppState>) -> R<LegacyStatus> {
    legacy::status(&st.shared.db, &root(&st)).map_err(crate::diagnostics::ipc_err("legacy_status"))
}

/// Every 1.x folder found on this machine, most days first (none in a sandbox without `TAI_LEGACY_DIRS`).
#[tauri::command]
pub async fn legacy_scan(st: State<'_, AppState>) -> R<Vec<LegacyCandidate>> {
    let root = root(&st);
    blocking(move || Ok(legacy::scan(&root, is_sandbox()))).await
}

/// Validate a folder the user picked (the 1.x folder or its `Data` folder).
#[tauri::command]
pub async fn legacy_inspect(st: State<'_, AppState>, dir: String) -> R<LegacyCandidate> {
    let root = root(&st);
    blocking(move || legacy::inspect_picked(Path::new(&dir), &root).ok_or_else(|| "这个文件夹里没有 Tai 1.x 的数据".to_string()))
        .await
}

#[tauri::command]
pub fn legacy_dismiss(st: State<AppState>) -> R<()> {
    legacy::write_marker(&root(&st), "dismissed", None).map_err(crate::diagnostics::ipc_err("legacy_dismiss"))
}

/// Turn off the 1.x autostart task. Ok(false) when Windows refused (no admin rights) or in a sandbox.
#[tauri::command]
pub async fn legacy_disable_autostart() -> R<bool> {
    if is_sandbox() {
        log::info!("sandbox: skip disabling the 1.x autostart task");
        return Ok(false);
    }
    blocking(|| {
        let ok = legacy::disable_autostart();
        log::info!("disable 1.x autostart task: {ok}");
        Ok(ok)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    #[serde(flatten)]
    report: legacy::ImportReport,
    /// The 1.x autostart task still starts the imported folder.
    autostart: bool,
    config_imported: bool,
}

/// Import the 1.x folder `dir`: database content (in place), missing icons, settings. Runs off the main thread.
#[tauri::command]
pub async fn legacy_import(app: AppHandle, dir: String) -> R<ImportSummary> {
    if IMPORTING.swap(true, Ordering::SeqCst) {
        return Err("正在导入".into());
    }
    let h = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || import(&h, Path::new(&dir))).await.map_err(crate::diagnostics::ipc_err("legacy_import (task)"));
    IMPORTING.store(false, Ordering::SeqCst);
    let r = r?;
    if let Err(msg) = &r {
        log::warn!("legacy import refused or failed: {msg}");
    }
    if r.is_ok() {
        let _ = app.emit("tai://updated", ());
    }
    r
}

fn import(app: &AppHandle, dir: &Path) -> R<ImportSummary> {
    let st = app.state::<AppState>();
    let shared = st.shared.clone();
    let root = shared.data_dir.clone();
    let dir = legacy::resolve_dir(dir).ok_or("这个文件夹里没有 Tai 1.x 的数据")?;
    if legacy::path_key(&dir) == legacy::path_key(&root) {
        return Err("这是 2.0 自己的数据文件夹".into());
    }
    if Env::current().running_in(&dir) {
        return Err("请先退出 1.x 再导入".into());
    }
    log::info!("legacy import from {}", dir.display());

    // Stop writers: the web server first, then the tracker (flushes the open session).
    crate::apply_web_server(app, false);
    if let Some(mut t) = st.tracker.lock().take() {
        t.stop();
    }
    let restart = |web: bool| {
        *st.tracker.lock() = Some(Tracker::start(shared.clone()));
        crate::apply_web_server(app, web && !is_sandbox());
    };

    let report = match legacy::import_data(&shared.db, &root, &dir) {
        Ok(r) => r,
        Err(e) => {
            log::error!("legacy import: {e}");
            restart(shared.config.read().general.is_web_enabled);
            return Err(match e {
                ImportError::Unchanged(_) => "导入失败，2.0 的记录没有改动".into(),
                ImportError::Restored(_) => "导入失败，已恢复原来的记录".into(),
                ImportError::RestoreFailed { backup: Some(b), .. } => format!("导入失败，恢复也失败了，备份在 {b}"),
                ImportError::RestoreFailed { backup: None, .. } => "导入失败，恢复也失败了".into(),
            });
        }
    };

    // Settings: the 1.x config, with 2.0's own autostart choice kept.
    let current = shared.config.read().clone();
    let mut config_imported = false;
    if let Some(cfg) = legacy::merged_config(&dir, &current) {
        if let Err(e) = cfg.save(&st.config_path) {
            log::error!("legacy import: save config: {e:#}");
            let back = legacy::restore(&shared.db, report.backup.as_deref().map(Path::new));
            restart(current.general.is_web_enabled);
            return Err(match back {
                Ok(()) => "导入失败，已恢复原来的记录".into(),
                Err(re) => {
                    log::error!("legacy import: restore failed: {re:#}");
                    match report.backup.as_deref() {
                        Some(b) => format!("导入失败，恢复也失败了，备份在 {b}"),
                        None => "导入失败，恢复也失败了".into(),
                    }
                }
            });
        }
        crate::diagnostics::apply_level(&cfg);
        shared.set_config(cfg);
        config_imported = true;
    }

    restart(shared.config.read().general.is_web_enabled);
    if let Err(e) = legacy::write_marker(&root, "imported", Some(&legacy::display_path(&dir))) {
        log::error!("legacy import: marker: {e:#}");
    }
    log::info!("legacy import done: {} days, {} apps, {} icons", report.days, report.apps, report.icons_copied);
    Ok(ImportSummary { autostart: Env::current().autostart_in(&dir), config_imported, report })
}
