//! Tauri shell around `tai-core`: window, tray, single instance, autostart,
//! background tracker + browser websocket server, and IPC commands.

mod commands;
mod detail;
mod insight_app;
mod insight_web;
mod legacy;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use tai_core::session::State as TrackState;
use tai_core::tracker::{Shared, Status, Tracker};
use tai_core::webserver::WebServer;
use tai_core::{Config, Db};
use tauri::http::{Request, Response, StatusCode};
use tauri::menu::{Menu, MenuItem};
use tauri::Wry;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub const SELF_START_ARG: &str = "--selfStart";

pub struct AppState {
    pub shared: Arc<Shared>,
    pub config_path: PathBuf,
    pub tracker: Mutex<Option<Tracker>>,
    pub web: Mutex<Option<WebServer>>,
    /// Tray "暂停记录 / 继续记录" item, relabelled when the pause state changes.
    pub pause_item: Mutex<Option<MenuItem<Wry>>>,
}

pub const STATUS_EVENT: &str = "tai://status";

fn pause_label(paused: bool) -> &'static str {
    if paused { "继续记录" } else { "暂停记录" }
}

fn tray_tooltip(paused: bool) -> &'static str {
    if paused { "Tai · 已暂停" } else { "Tai" }
}

/// Reflect the pause state in the tray (menu label + tooltip). Safe from any thread.
fn sync_tray_pause(app: &AppHandle, paused: bool) {
    if let Some(item) = app.state::<AppState>().pause_item.lock().as_ref() {
        let _ = item.set_text(pause_label(paused));
    }
    if let Some(tray) = app.tray_by_id("tai") {
        let _ = tray.set_tooltip(Some(tray_tooltip(paused)));
    }
}

/// Pause/resume recording (runtime only). Waits until the tracker thread has applied it,
/// so the returned [`Status`] already shows `paused` (or the resumed state).
pub fn apply_paused(app: &AppHandle, paused: bool) -> Status {
    let shared = app.state::<AppState>().shared.clone();
    if shared.set_paused(paused) {
        log::info!("recording {}", if paused { "paused" } else { "resumed" });
        sync_tray_pause(app, paused);
    }
    // The tracker wakes within ~100 ms of the toggle; allow up to 2 s.
    for _ in 0..40 {
        let st = shared.status();
        if (st.state == TrackState::Paused) == paused {
            return st;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let st = shared.status();
    if paused { Status { state: TrackState::Paused, process: None } } else { st }
}

/// `set_paused(paused)`: pause (true) or resume (false) recording; returns the new status.
/// The status is also broadcast as `tai://status`.
#[tauri::command]
async fn set_paused(app: AppHandle, paused: bool) -> Status {
    let h = app.clone();
    tauri::async_runtime::spawn_blocking(move || apply_paused(&h, paused))
        .await
        .unwrap_or_else(|_| app.state::<AppState>().shared.status())
}

/// Root folder holding `Data/`, `AppIcons/`, `WebFavicons/`, `Log/`.
///
/// Same layout as the C# version: everything lives next to the executable, so an
/// old install can be migrated by copying those folders. `TAI_ROOT` overrides it
/// (useful in development).
fn root_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("TAI_ROOT") {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn init_log(root: &Path) {
    use simplelog::*;
    let dir = root.join("Log");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("{}.log", chrono::Local::now().format("%Y-%m-%d")));
    let mut loggers: Vec<Box<dyn SharedLogger>> = Vec::new();
    let cfg = ConfigBuilder::new().set_time_offset_to_local().unwrap_or_else(|b| b).build();
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        loggers.push(WriteLogger::new(LevelFilter::Info, cfg.clone(), f));
    }
    #[cfg(debug_assertions)]
    loggers.push(TermLogger::new(LevelFilter::Debug, cfg, TerminalMode::Mixed, ColorChoice::Auto));
    let _ = CombinedLogger::init(loggers);
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// `TAI_ROOT` marks a dev/test instance: it must never touch the OS autostart entry
/// (it would register the test exe at login) and never takes the extension port from a real install.
pub fn is_sandbox() -> bool {
    std::env::var_os("TAI_ROOT").is_some()
}

pub fn set_autostart(app: &AppHandle, on: bool) {
    if is_sandbox() {
        log::info!("sandbox: skip autostart {on}");
        return;
    }
    let al = app.autolaunch();
    let r = if on { al.enable() } else { al.disable() };
    if let Err(e) = r {
        log::error!("autostart {on}: {e}");
    }
}

/// Start/stop the browser extension websocket server.
pub fn apply_web_server(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    let mut web = st.web.lock();
    if on && web.is_none() {
        match WebServer::start(st.shared.clone()) {
            Ok(s) => *web = Some(s),
            Err(e) => log::error!("web server start failed: {e}"),
        }
    } else if !on {
        if let Some(mut s) = web.take() {
            s.stop();
        }
    }
}

/// `taiicon://localhost/<relative path>` serves icons from the data root only.
/// On Windows the webview URL form is `http://taiicon.localhost/<path>`.
fn icon_protocol(root: &Path, req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    // CORS: lib/iconColor.ts draws icons on a canvas with crossOrigin="anonymous" to read their dominant colour.
    let not_found = || {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header("Access-Control-Allow-Origin", "*")
            .body(Cow::Borrowed(&[][..]))
            .unwrap()
    };
    let raw = req.uri().path().trim_start_matches('/');
    let rel = percent_decode(raw).replace('\\', "/");
    let ok_prefix = rel.starts_with("AppIcons/") || rel.starts_with("WebFavicons/");
    if !ok_prefix || rel.split('/').any(|c| c == ".." || c.contains(':')) {
        return not_found();
    }
    let mut path = root.join(&rel);
    let mut bytes = std::fs::read(&path).unwrap_or_default();
    if bytes.is_empty() {
        // a 0-byte or missing `NameYYYYMM.ext` favicon: serve the newest non-empty `NameYYYYMM.ext` beside it
        match newest_sibling(&path) {
            Some((p, b)) => (path, bytes) = (p, b),
            None => return not_found(),
        }
    }
    let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    };
    Response::builder()
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "max-age=3600")
        .body(Cow::Owned(bytes))
        .unwrap()
}

/// `Dir/NameYYYYMM.ext` → the newest non-empty `Dir/NameYYYYMM.ext` (same name and extension, other month).
fn newest_sibling(path: &Path) -> Option<(std::path::PathBuf, Vec<u8>)> {
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let base = stamp_base(stem)?;
    let mut cands: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(path.parent()?)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let s = p.file_stem()?.to_str()?.to_string();
            let same_ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").eq_ignore_ascii_case(ext);
            (same_ext && stamp_base(&s) == Some(base) && p != path).then_some((s, p))
        })
        .collect();
    cands.sort_by(|a, b| b.0.cmp(&a.0));
    cands.into_iter().find_map(|(_, p)| {
        let b = std::fs::read(&p).ok()?;
        (!b.is_empty()).then_some((p, b))
    })
}

/// `Linux202609` → `Linux` (a name followed by a 6-digit YYYYMM stamp); None without the stamp.
fn stamp_base(stem: &str) -> Option<&str> {
    let n = stem.len();
    if n <= 6 || !stem.is_char_boundary(n - 6) {
        return None;
    }
    let (base, tail) = stem.split_at(n - 6);
    tail.bytes().all(|b| b.is_ascii_digit()).then_some(base)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let root = root_dir();
    init_log(&root);
    log::info!("Tai {} starting, root {}", env!("CARGO_PKG_VERSION"), root.display());

    let config_path = root.join("Data").join("AppConfig.json");
    let config = Config::load(&config_path).unwrap_or_else(|e| {
        log::error!("config load: {e:#}");
        Config::default()
    });
    let db = match Db::open(&root.join("Data").join("data.db")) {
        Ok(db) => Arc::new(db),
        Err(e) => {
            log::error!("database open failed: {e:#}");
            panic!("database open failed: {e:#}");
        }
    };
    let shared = Shared::new(db, root.clone(), config);
    let self_start = std::env::args().any(|a| a == SELF_START_ARG);
    let icon_root = root.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![SELF_START_ARG])))
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("taiicon", move |_ctx, req| icon_protocol(&icon_root, &req))
        .manage(AppState {
            shared: shared.clone(),
            config_path,
            tracker: Mutex::new(None),
            web: Mutex::new(None),
            pause_item: Mutex::new(None),
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            // Push "data changed" to the UI (throttled by the tracker's write cadence).
            let h2 = handle.clone();
            *shared.on_update.lock() = Some(Box::new(move || {
                let _ = h2.emit("tai://updated", ());
            }));
            // Push tracker status changes (state / foreground app / paused) to the UI.
            let h3 = handle.clone();
            *shared.on_status.lock() = Some(Box::new(move |st: &Status| {
                let _ = h3.emit(STATUS_EVENT, st);
            }));

            let cfg = shared.config.read().clone();
            *app.state::<AppState>().tracker.lock() = Some(Tracker::start(shared.clone()));
            apply_web_server(&handle, cfg.general.is_web_enabled && !is_sandbox());

            // Keep the OS autostart entry in sync with the setting.
            if app.autolaunch().is_enabled().unwrap_or(false) != cfg.general.is_startatboot {
                set_autostart(&handle, cfg.general.is_startatboot);
            }

            // Tray.
            let paused = shared.is_paused();
            let open_i = MenuItem::with_id(app, "open", "主界面", true, None::<&str>)?;
            let pause_i = MenuItem::with_id(app, "pause", pause_label(paused), true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_i, &pause_i, &quit_i])?;
            *app.state::<AppState>().pause_item.lock() = Some(pause_i);
            TrayIconBuilder::with_id("tai")
                .icon(app.default_window_icon().cloned().expect("window icon"))
                .tooltip(tray_tooltip(paused))
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => show_main_window(app),
                    "pause" => {
                        // Off the main thread: apply_paused waits for the tracker to apply it.
                        let h = app.clone();
                        let paused = !app.state::<AppState>().shared.is_paused();
                        std::thread::spawn(move || {
                            apply_paused(&h, paused);
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            if let Some(w) = app.get_webview_window("main") {
                if cfg.general.is_save_window_size && cfg.general.window_width >= 860.0 && cfg.general.window_height >= 560.0 {
                    let _ = w.set_size(tauri::LogicalSize::new(cfg.general.window_width, cfg.general.window_height));
                    let _ = w.center();
                }
                if !self_start && cfg.general.is_startup_show_main_window {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                if window.label() == "main" {
                    // Closing the window keeps tracking in the tray.
                    api.prevent_close();
                    let _ = window.hide();
                    remember_size(window);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            set_paused,
            commands::get_config,
            commands::save_config,
            commands::app_info,
            commands::app_usage,
            commands::app_usage_in_hour,
            commands::app_summary,
            commands::app_series,
            commands::category_series,
            commands::category_totals,
            commands::all_apps,
            commands::get_app,
            commands::apps_by_category,
            commands::set_app_category,
            commands::set_app_alias,
            commands::clear_app,
            commands::app_ignore_state,
            commands::apps_ignored,
            commands::set_list_entry,
            commands::add_to_link,
            commands::categories,
            commands::save_category,
            commands::delete_category,
            commands::site_usage,
            commands::site_usage_in_hour,
            commands::web_summary,
            commands::web_series,
            commands::web_category_series,
            commands::web_category_totals,
            commands::get_site,
            commands::page_visits,
            commands::all_sites,
            commands::sites_by_category,
            commands::set_site_category,
            commands::set_site_alias,
            commands::clear_site,
            commands::url_ignore_state,
            commands::web_categories,
            commands::save_web_category,
            commands::delete_web_category,
            commands::clear_range,
            commands::export_data,
            commands::read_text_file,
            commands::write_text_file,
            commands::open_path,
            commands::reveal_in_folder,
            commands::open_url,
            commands::show_main,
            commands::quit,
            legacy::legacy_status,
            legacy::legacy_scan,
            legacy::legacy_inspect,
            legacy::legacy_import,
            legacy::legacy_dismiss,
            legacy::legacy_disable_autostart,
            // @insight-app commands (backend-app agent adds entries below this line)
            insight_app::insight_punchcard,
            insight_app::insight_daily_rhythm,
            insight_app::insight_app_trends,
            insight_app::insight_period_compare,
            insight_app::insight_app_streak,
            insight_app::insight_top_streaks,
            insight_app::insight_new_apps,
            insight_app::insight_year_calendar,
            insight_app::insight_hour_profile,
            insight_app::insight_focus_blocks,
            insight_app::insight_category_apps,
            insight_app::insight_hour_tops,
            insight_app::app_catalog,
            insight_app::site_catalog,
            insight_app::catalog_sparks,
            insight_app::insight_hour_profiles,
            insight_app::insight_co_use,
            insight_app::insight_lifelines,
            insight_app::insight_stopped,
            detail::app_detail,
            detail::site_detail,
            insight_app::app_hour_cells,
            insight_app::category_timeline,
            insight_app::category_year,
            insight_app::uncategorized_hints,
            insight_app::category_hours,
            insight_app::category_near,
            insight_app::category_changes,
            // @insight-web commands (backend-web agent adds entries below this line)
            insight_web::insight_web_hours,
            insight_web::insight_web_duration_hist,
            insight_web::insight_top_pages,
            insight_web::insight_web_coverage,
            insight_web::insight_site_trends,
            insight_web::insight_web_punchcard,
            insight_web::insight_web_history,
            insight_web::insight_site_hour_matrix,
            insight_web::insight_web_daily_by_site,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|handle, ev| {
        if let RunEvent::Exit = ev {
            let st = handle.state::<AppState>();
            if let Some(mut w) = st.web.lock().take() {
                w.stop();
            }
            // Flushes the open session to the database.
            if let Some(mut t) = st.tracker.lock().take() {
                t.stop();
            }
            log::info!("Tai exited");
        }
    });
}

fn remember_size(window: &tauri::Window) {
    let st = window.state::<AppState>();
    let mut cfg = st.shared.config.read().clone();
    if !cfg.general.is_save_window_size {
        return;
    }
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else { return };
    let logical = size.to_logical::<f64>(scale);
    cfg.general.window_width = logical.width;
    cfg.general.window_height = logical.height;
    if cfg.save(&st.config_path).is_ok() {
        st.shared.set_config(cfg);
    }
}
