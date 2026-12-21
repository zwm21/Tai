//! Background tracking: polls the foreground window once a second, feeds the
//! [`session::Engine`] and writes finished segments to the database.
//!
//! Polling (instead of the C# WinEvent hook + timers + events) keeps one owner of
//! all state on one thread: no races between "app changed", "timer fired" and
//! "went to sleep" callbacks, which caused most of the old counting bugs.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use chrono::{Local, NaiveDateTime};
use parking_lot::{Mutex, RwLock};

use crate::config::Config;
use crate::db::Db;
use crate::filter::Filter;
use crate::session::{Engine, Observation, Observed, Segment, State};

/// What the tracker is doing right now (for the UI).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: State,
    pub process: Option<String>,
}

/// Status-change callback, see [`Shared::on_status`].
pub type StatusHook = Box<dyn Fn(&Status) + Send + Sync>;

/// Shared, live-updatable tracking context.
pub struct Shared {
    pub db: Arc<Db>,
    pub data_dir: PathBuf,
    pub config: RwLock<Config>,
    pub filter: RwLock<Filter>,
    pub status: Mutex<Status>,
    /// Recording paused by the user. Runtime only: not persisted, a restart records again.
    paused: AtomicBool,
    /// Called after segments are written (UI refresh hook).
    pub on_update: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// Called from the tracker thread whenever [`Status`] changes (state or process).
    pub on_status: Mutex<Option<StatusHook>>,
}

impl Shared {
    pub fn new(db: Arc<Db>, data_dir: PathBuf, config: Config) -> Arc<Self> {
        let filter = Filter::new(&config.behavior);
        Arc::new(Self {
            db,
            data_dir,
            config: RwLock::new(config),
            filter: RwLock::new(filter),
            status: Mutex::new(Status { state: State::Idle, process: None }),
            paused: AtomicBool::new(false),
            on_update: Mutex::new(None),
            on_status: Mutex::new(None),
        })
    }

    /// Pause or resume recording. The tracker notices within ~100 ms: on pause it closes
    /// the open session at that tick, on resume it starts a fresh session.
    /// Returns whether the flag changed.
    pub fn set_paused(&self, paused: bool) -> bool {
        self.paused.swap(paused, Ordering::SeqCst) != paused
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn status(&self) -> Status {
        self.status.lock().clone()
    }

    /// Store a new status; fires `on_status` only when it differs from the old one.
    fn publish_status(&self, st: Status) {
        {
            let mut cur = self.status.lock();
            if *cur == st {
                return;
            }
            *cur = st.clone();
        }
        if let Some(f) = self.on_status.lock().as_ref() {
            f(&st);
        }
    }

    /// Replace the config and rebuild the filter.
    pub fn set_config(&self, c: Config) {
        *self.filter.write() = Filter::new(&c.behavior);
        *self.config.write() = c;
    }

    pub fn icons_dir(&self) -> PathBuf {
        self.data_dir.join("AppIcons")
    }

    fn notify(&self) {
        if let Some(f) = self.on_update.lock().as_ref() {
            f();
        }
    }
}

pub struct Tracker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Tracker {
    pub fn start(shared: Arc<Shared>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let handle = std::thread::Builder::new()
            .name("tai-tracker".into())
            .spawn(move || run(shared, s2))
            .expect("spawn tracker");
        Self { stop, handle: Some(handle) }
    }

    /// Stop and flush the open session.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn now() -> NaiveDateTime {
    // Whole seconds keep stored durations integral and stable.
    let n = Local::now().naive_local();
    n - chrono::Duration::nanoseconds(n.and_utc().timestamp_subsec_nanos() as i64)
}

fn run(shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    #[cfg(windows)]
    crate::win::com_init();
    #[cfg(windows)]
    let mut audio = crate::win::AudioMeter::new();

    let mut engine = Engine::new();
    // Apps whose metadata/icon was refreshed today (C# refreshed once per day too).
    let mut refreshed: HashSet<String> = HashSet::new();
    let mut refreshed_day = now().date();

    while !stop.load(Ordering::SeqCst) {
        let t = now();
        if t.date() != refreshed_day {
            refreshed.clear();
            refreshed_day = t.date();
        }
        let sleep_watch = shared.config.read().behavior.is_sleep_watch;
        let paused = shared.is_paused();

        #[cfg(windows)]
        let obs = {
            let idle = crate::win::idle_millis();
            // While paused nothing is recorded, so skip the window/filter/audio work.
            let fg = if paused { None } else { crate::win::foreground_app() }.map(|f| {
                let trackable = !f.is_system && shared.filter.read().should_track_app(&f.process, &f.exe_path);
                Observed { process: f.process, exe_path: f.exe_path, trackable }
            });
            Observation {
                now: t,
                foreground: fg,
                idle_ms: idle,
                locked: crate::win::is_session_locked(),
                // Only sample audio when it matters (idle), it's a COM call.
                audio_playing: !paused && idle >= crate::session::AWAY_AFTER_MS && audio.is_playing(),
                sleep_watch,
                paused,
            }
        };
        #[cfg(not(windows))]
        let obs = Observation { now: t, foreground: None, idle_ms: 0, locked: false, audio_playing: false, sleep_watch, paused };

        if let Some(f) = obs.foreground.as_ref().filter(|f| f.trackable) {
            if !refreshed.contains(&f.process) {
                refreshed.insert(f.process.clone());
                ensure_app(&shared, &f.process, &f.exe_path);
            }
        }

        let segs = engine.tick(&obs);
        write(&shared, segs);
        shared.publish_status(Status { state: engine.state(), process: engine.current_process().map(str::to_owned) });

        // Sleep ~1s, but wake promptly on stop or on a pause/resume toggle, so the session
        // is closed (or restarted) at the moment the user clicked.
        for _ in 0..10 {
            if stop.load(Ordering::SeqCst) || shared.is_paused() != paused {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    write(&shared, engine.finish(now()));
}

/// Create or refresh the app row (description, path, icon).
fn ensure_app(shared: &Shared, process: &str, exe: &str) {
    #[cfg(windows)]
    let description = crate::win::file_description(exe);
    #[cfg(not(windows))]
    let description = String::new();

    let icon_name = icon_file_name(process, &description);
    let rel = format!("AppIcons\\{icon_name}");
    let abs = shared.icons_dir().join(&icon_name);
    #[cfg(windows)]
    let icon = if abs.exists() || crate::win::extract_icon_png(exe, &abs) { rel } else { String::new() };
    #[cfg(not(windows))]
    let icon = { let _ = (&abs, &rel); String::new() };

    let db = &shared.db;
    let result = (|| -> anyhow::Result<()> {
        let mut app = db.ensure_app(process, &description, exe, &icon)?;
        let mut changed = false;
        if !description.is_empty() && app.description != description {
            app.description = description.clone();
            changed = true;
        }
        if app.file != exe {
            app.file = exe.to_string();
            changed = true;
        }
        if !icon.is_empty() && app.icon_file != icon {
            app.icon_file = icon.clone();
            changed = true;
        }
        // Directory-match auto categorization.
        if app.category_id == 0 {
            if let Some(cat) = match_category(db, exe)? {
                app.category_id = cat;
                changed = true;
            }
        }
        if changed {
            db.update_app(&app)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        log::error!("ensure_app {process}: {e:#}");
    }
}

/// Same naming rule as the C# `Iconer`, so existing `AppIcons` files are reused.
pub fn icon_file_name(process: &str, description: &str) -> String {
    let mut s: String = format!("{process}{description}").chars().filter(|c| !c.is_whitespace()).collect();
    s.retain(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '\'' | '<' | '>' | '|'));
    format!("{s}.png")
}

fn match_category(db: &Db, exe: &str) -> anyhow::Result<Option<i64>> {
    let exe_l = exe.to_lowercase();
    for c in db.categories()? {
        if c.is_directory_match
            && c.directories.iter().any(|d| !d.is_empty() && exe_l.starts_with(&d.to_lowercase()))
        {
            return Ok(Some(c.id));
        }
    }
    Ok(None)
}

fn write(shared: &Shared, segs: Vec<Segment>) {
    if segs.is_empty() {
        return;
    }
    let links = shared.config.read().links.clone();
    let mut running: Option<HashSet<String>> = None;
    for s in &segs {
        if let Err(e) = shared.db.record_app_duration(&s.process, s.seconds, s.start) {
            log::error!("record {}: {e:#}", s.process);
        }
        // Linked processes get the same time if they are running.
        for link in links.iter().filter(|l| l.process_list.len() >= 2 && l.process_list.contains(&s.process)) {
            #[cfg(windows)]
            let run = running.get_or_insert_with(|| crate::win::running_process_names().into_iter().collect());
            #[cfg(not(windows))]
            let run = running.get_or_insert_with(HashSet::new);
            for other in link.process_list.iter().filter(|p| **p != s.process && run.contains(*p)) {
                if let Err(e) = shared.db.record_app_duration(other, s.seconds, s.start) {
                    log::error!("record link {other}: {e:#}");
                }
            }
        }
    }
    shared.notify();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_flag_and_status_events() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db, std::env::temp_dir(), Config::default());
        let seen = Arc::new(Mutex::new(Vec::<State>::new()));
        let s2 = seen.clone();
        *shared.on_status.lock() = Some(Box::new(move |st| s2.lock().push(st.state)));
        assert!(!shared.is_paused());
        assert!(shared.set_paused(true));
        assert!(!shared.set_paused(true));
        assert!(shared.is_paused());
        shared.publish_status(Status { state: State::Paused, process: None });
        shared.publish_status(Status { state: State::Paused, process: None });
        assert!(shared.set_paused(false));
        shared.publish_status(Status { state: State::Tracking, process: Some("a".into()) });
        assert_eq!(*seen.lock(), vec![State::Paused, State::Tracking]);
        assert_eq!(shared.status().process.as_deref(), Some("a"));
    }

    /// Real tracker thread: toggling pause is reflected in the status within a tick.
    #[test]
    fn tracker_thread_reports_paused() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        // Unpaused ticks see the real foreground window; keep any icon it extracts out of real data.
        let shared = Shared::new(db, std::env::temp_dir().join("tai-test-tracker"), Config::default());
        let mut tr = Tracker::start(shared.clone());
        let wait = |want: bool| {
            for _ in 0..50 {
                if (shared.status().state == State::Paused) == want {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
        shared.set_paused(true);
        assert!(wait(true));
        assert_eq!(shared.status().process, None);
        shared.set_paused(false);
        assert!(wait(false));
        tr.stop();
    }

    #[test]
    fn icon_names_match_csharp() {
        assert_eq!(icon_file_name("Code", "Visual Studio Code"), "CodeVisualStudioCode.png");
        assert_eq!(icon_file_name("a", "x/y:z?"), "axyz.png");
    }
}
