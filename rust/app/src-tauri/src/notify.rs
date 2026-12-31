//! Windows notifications for the usage reminders (#416) and for what was sorted by itself. They are sent under an
//! AppUserModelID of our own, registered in the registry, so the portable and Scoop builds can show them too (no start
//! menu shortcut needed).

use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tai_core::reminders::Notice;
use tai_core::sort_news::{self, SortNews};
use tauri::{AppHandle, Emitter, State};

use crate::diagnostics::ipc_err;
use crate::AppState;

/// The bundle identifier: the installer puts it on the start menu shortcut, so both belong together.
#[cfg(windows)]
const APP_ID: &str = "io.github.woijfwefw.tai";
/// A test instance keeps off the entry of a real install.
#[cfg(windows)]
const SANDBOX_ID: &str = "io.github.woijfwefw.tai.sandbox";
/// `IconUri` takes an image file, not an exe.
#[cfg(windows)]
const ICON: &[u8] = include_bytes!("../icons/128x128.png");

#[cfg(windows)]
fn app_id() -> &'static str {
    if crate::is_sandbox() {
        SANDBOX_ID
    } else {
        APP_ID
    }
}

/// Before any window exists.
pub fn init() {
    #[cfg(windows)]
    if let Err(e) = tai_core::win::set_app_id(app_id()) {
        log::warn!("app id: {e}");
    }
}

/// Register the id with the name and icon Windows shows. Once per run, and only when notifications are used.
#[cfg(windows)]
fn register(app: &AppHandle) {
    use tauri::Manager;
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let icon = app.state::<crate::AppState>().shared.data_dir.join("Data").join("notify-icon.png");
        if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
            if let Err(e) = std::fs::write(&icon, ICON) {
                log::warn!("notification icon: {e}");
            }
        }
        if let Err(e) = tai_core::win::register_app_id(app_id(), "Tai", &icon) {
            log::warn!("notification id not registered: {e}");
        }
    });
}

/// Show a reminder on a thread of its own: the caller is the tracker or an extension connection.
pub fn show(app: &AppHandle, n: Notice) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = toast(&app, "reminder", &n, None);
    });
}

/// `path`: the page a click opens. An error is in the log already.
fn toast(app: &AppHandle, what: &str, n: &Notice, path: Option<String>) -> Result<(), String> {
    #[cfg(windows)]
    {
        register(app);
        let click = path.map(|path| {
            let app = app.clone();
            Box::new(move || open(&app, path.clone())) as Box<dyn Fn() + Send>
        });
        if let Err(e) = tai_core::win::show_toast(app_id(), &n.title, &n.body, click) {
            log::warn!("{what} notification failed: {e}");
            return Err(e.to_string());
        }
        if tai_core::win::toasts_blocked(app_id()) {
            log::warn!("{what} notification not shown: switched off in the Windows settings");
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (app, &path);
        if let Err(e) = tai_core::macos::show_notification(&n.title, &n.body) {
            log::warn!("{what} notification failed: {e}");
            return Err(e);
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = (app, what, n, path);
    Ok(())
}

/// The page to open, until the window has asked for it: it may have to be made first.
#[cfg_attr(not(windows), allow(dead_code))]
static OPEN: Mutex<Option<String>> = Mutex::new(None);
#[cfg_attr(not(windows), allow(dead_code))]
const OPEN_EVENT: &str = "tai://open";

#[cfg_attr(not(windows), allow(dead_code))]
fn open(app: &AppHandle, path: String) {
    *OPEN.lock() = Some(path);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::show_main_window(&h);
        let _ = h.emit(OPEN_EVENT, ());
    });
}

/// The page a notification was clicked for. Once.
#[tauri::command]
pub fn take_open() -> Option<String> {
    OPEN.lock().take()
}

/// Windows shows no notification of Tai.
#[tauri::command(async)]
pub fn notify_blocked(app: AppHandle) -> bool {
    blocked(&app)
}

/// Show what the notification for a new website looks like.
#[tauri::command(async)]
pub fn notify_sample(app: AppHandle, st: State<AppState>) -> Result<(), String> {
    let sorting = st.shared.config.read().sorting.clone();
    match st.shared.db.sample_notice(&sorting).map_err(ipc_err("notify_sample"))? {
        Some((n, path)) => toast(&app, "sample", &n, Some(path)),
        None => Ok(()),
    }
}

/// Sorted, and not told yet. A thread is there to tell it as long as this is not empty.
static NEWS: Mutex<Vec<SortNews>> = Mutex::new(Vec::new());

/// New apps and websites were sorted. What comes within a few seconds is told together: a page can bring several.
pub fn sorted(app: &AppHandle, news: Vec<SortNews>) {
    const QUIET: Duration = Duration::from_secs(4);
    const LONGEST: Duration = Duration::from_secs(20);
    let mut n = news.len();
    let is_first = {
        let mut waiting = NEWS.lock();
        let is_first = waiting.is_empty();
        waiting.extend(news);
        is_first
    };
    if !is_first || n == 0 {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        let all = loop {
            std::thread::sleep(QUIET);
            let mut waiting = NEWS.lock();
            if waiting.len() == n || start.elapsed() >= LONGEST {
                break std::mem::take(&mut *waiting);
            }
            n = waiting.len();
        };
        // 1.x style was chosen while this waited.
        if tauri::Manager::state::<crate::AppState>(&app).shared.active.read().general.is_simple() {
            return;
        }
        if let Some((n, path)) = sort_news::notice(&all) {
            let _ = toast(&app, "sorting", &n, Some(path));
        }
    });
}

/// Windows would not show our notifications (switched off for Tai or for everything).
pub fn blocked(app: &AppHandle) -> bool {
    #[cfg(windows)]
    {
        register(app);
        tai_core::win::toasts_blocked(app_id())
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}
