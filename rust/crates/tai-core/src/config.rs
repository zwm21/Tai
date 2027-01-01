//! `Data/AppConfig.json`, field-compatible with the C# `ConfigModel` (PascalCase keys).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::timeutil::DAY_STARTS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct General {
    pub is_startatboot: bool,
    /// 0 = light, 1 = dark, 2 = follow system (new in the Rust version).
    pub theme: i32,
    pub theme_color: String,
    /// Light skin family id (#434): "" = Tai default (rules in `lib/skins.ts`).
    pub theme_skin: String,
    /// Dark override (#434): "" = pair with `theme_skin`, "default" = Tai default dark, else a family id.
    pub dark_theme_skin: String,
    pub is_save_window_size: bool,
    pub window_width: f64,
    pub window_height: f64,
    /// The main window was maximized when last closed / quit (with `IsSaveWindowSize`); restored on start (#392).
    /// `WindowWidth` / `WindowHeight` keep the size it returns to. New in the Rust version; 1.x ignores the key.
    pub is_window_maximized: bool,
    /// 0 overview, 1 chart, 2 detail, 3 category.
    pub start_page: i32,
    pub is_startup_show_main_window: bool,
    /// Show the tray icon (#389). Off: starting Tai again brings the window back. New in the Rust version; 1.x ignores
    /// the unknown key.
    pub show_tray_icon: bool,
    /// Option index: shows `value + 1` items.
    pub index_page_frequent_use_num: i32,
    /// Option index: shows `value + 1` items.
    pub index_page_more_num: i32,
    pub is_web_enabled: bool,
    /// Leave apps on the ignore list out of statistics (overview totals, rankings, charts, category totals).
    /// New in the Rust version; 1.x ignores the unknown key.
    pub hide_ignored_in_stats: bool,
    /// Page zoom in percent (100 / 110 / 125, see [`General::zoom_percent`]) (#115). New in the Rust version; 1.x
    /// ignores the unknown key.
    pub ui_zoom: u32,
    /// UI font (#296): empty = built-in, [`SYSTEM_FONT`] = the font Windows uses, else a font family name. Numbers and
    /// code keep their own fonts. New in the Rust version.
    pub font_family: String,
    /// Ask GitHub for the latest version after starting, at most once a day (#294). New in the Rust version.
    pub check_update_on_start: bool,
    /// Corner radius of a card in px (0–16, the page clamps it); the other corners keep their proportion to it. New in
    /// the Rust version.
    pub corner_size: u32,
    /// Squircle corners instead of circular ones. New in the Rust version.
    pub is_squircle: bool,
    /// Which pages the window has: [`UI_SIMPLE`] (those of 1.x) or `full`; empty = not chosen yet, the window asks once.
    /// New in the Rust version.
    pub ui_mode: String,
    /// Language of the UI: a code of [`crate::i18n::LANGS`], empty (or unknown) = the one Windows uses. New in the Rust
    /// version; for a file without the key see [`Config::load`].
    pub language: String,
    /// Log level (`debug` / `info` / `warn`; empty = default Info). Hidden: no UI, written only when set; the
    /// `TAI_LOG` environment variable wins over it. New in the Rust version; 1.x ignores the unknown key.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub log_level: String,
}

/// Smallest window size restored on start (the window's own minimum, `tauri.conf.json` minWidth / minHeight).
pub const MIN_WINDOW_SIZE: (f64, f64) = (860.0, 560.0);
/// The same for 极简: the window of 1.x.
pub const MIN_WINDOW_SIZE_SIMPLE: (f64, f64) = (814.0, 585.0);
/// How large the window of 1.x opens.
const WINDOW_SIZE_SIMPLE: (f64, f64) = (815.0, 585.0);

/// Range of `General.UiZoom`.
pub const UI_ZOOM_RANGE: std::ops::RangeInclusive<u32> = 100..=125;
/// `General.FontFamily` for 跟随系统 (the CSS keyword).
pub const SYSTEM_FONT: &str = "system-ui";
/// `General.UiMode` for 极简.
pub const UI_SIMPLE: &str = "simple";
/// `General.Language` for a settings file from before the setting: Tai spoke only Chinese then.
const LANGUAGE_BEFORE: &str = "zh-CN";

impl General {
    /// The page zoom in percent; values outside 100–125 (a hand-edited file) are clamped.
    pub fn zoom_percent(&self) -> u32 {
        self.ui_zoom.clamp(*UI_ZOOM_RANGE.start(), *UI_ZOOM_RANGE.end())
    }

    /// The pages of 1.x are chosen.
    pub fn is_simple(&self) -> bool {
        self.ui_mode == UI_SIMPLE
    }

    fn smallest(&self) -> (f64, f64) {
        if self.is_simple() { MIN_WINDOW_SIZE_SIMPLE } else { MIN_WINDOW_SIZE }
    }

    /// Smallest window size that gives the page the same room as [`MIN_WINDOW_SIZE`] does at 100 %, but never more
    /// than `screen` (the usable part of the monitor, logical).
    pub fn min_window_size(&self, screen: Option<(f64, f64)>) -> (f64, f64) {
        let f = self.zoom_percent() as f64 / 100.0;
        let (w, h) = self.smallest();
        screen.map_or((w * f, h * f), |(sw, sh)| ((w * f).min(sw), (h * f).min(sh)))
    }

    /// The size the window opens with every time, as in 1.x: only in 极简, and unless the size is kept.
    pub fn opening_size(&self) -> Option<(f64, f64)> {
        let f = self.zoom_percent() as f64 / 100.0;
        (self.is_simple() && !self.is_save_window_size).then_some((WINDOW_SIZE_SIMPLE.0 * f, WINDOW_SIZE_SIMPLE.1 * f))
    }

    /// The font choice for the log, without the name.
    fn font_kind(&self) -> &'static str {
        match self.font_family.trim() {
            "" => "default",
            SYSTEM_FONT => "system",
            _ => "custom",
        }
    }

    /// The choice of pages for the log.
    fn mode_kind(&self) -> &'static str {
        match self.ui_mode.as_str() {
            "" => "not chosen",
            UI_SIMPLE => "simple",
            _ => "full",
        }
    }

    /// The language choice for the log.
    fn language_kind(&self) -> &str {
        match self.language.as_str() {
            "" => "default",
            l if crate::i18n::LANGS.iter().any(|x| x.code == l) => l,
            _ => "unknown",
        }
    }

    /// Store the window geometry; returns true when anything changed (so callers can skip a pointless save).
    /// `size` is the logical size of the restored (non-maximized) window; None keeps the stored one (e.g. the
    /// window was only ever shown maximized). Sizes below [`MIN_WINDOW_SIZE`] (a minimized window reports 0×0) are
    /// ignored.
    pub fn set_window(&mut self, size: Option<(f64, f64)>, maximized: bool) -> bool {
        let mut changed = self.is_window_maximized != maximized;
        self.is_window_maximized = maximized;
        let least = self.smallest();
        if let Some((w, h)) = size.filter(|&(w, h)| w >= least.0 && h >= least.1) {
            let (w, h) = ((w * 10.0).round() / 10.0, (h * 10.0).round() / 10.0);
            if (self.window_width - w).abs() > 0.05 || (self.window_height - h).abs() > 0.05 {
                self.window_width = w;
                self.window_height = h;
                changed = true;
            }
        }
        changed
    }

    /// `(size to restore, maximize)` on start: None when `IsSaveWindowSize` is off; the size is None when the stored
    /// one is below the minimum (the default 815×585 of 1.x is, in 完整).
    pub fn window_to_restore(&self) -> Option<(Option<(f64, f64)>, bool)> {
        if !self.is_save_window_size {
            return None;
        }
        let least = self.smallest();
        let size = (self.window_width >= least.0 && self.window_height >= least.1).then_some((self.window_width, self.window_height));
        Some((size, self.is_window_maximized))
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            is_startatboot: false,
            theme: 0,
            theme_color: "#2b20d9".into(),
            theme_skin: String::new(),
            dark_theme_skin: String::new(),
            is_save_window_size: false,
            window_width: 815.0,
            window_height: 585.0,
            is_window_maximized: false,
            start_page: 0,
            is_startup_show_main_window: true,
            show_tray_icon: true,
            index_page_frequent_use_num: 2,
            index_page_more_num: 11,
            is_web_enabled: false,
            hide_ignored_in_stats: true,
            ui_zoom: 100,
            font_family: String::new(),
            check_update_on_start: false,
            corner_size: 8,
            is_squircle: false,
            ui_mode: String::new(),
            language: String::new(),
            log_level: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Behavior {
    pub is_sleep_watch: bool,
    #[serde(rename = "IgnoreProcessList")]
    pub ignore_process_list: Vec<String>,
    #[serde(rename = "IgnoreURLList")]
    pub ignore_url_list: Vec<String>,
    pub is_white_list: bool,
    pub process_white_list: Vec<String>,
    /// Record only the websites on `URLWhiteList` (#325). New in the Rust version, like the list.
    #[serde(rename = "IsURLWhiteList")]
    pub is_url_white_list: bool,
    #[serde(rename = "URLWhiteList")]
    pub url_white_list: Vec<String>,
    /// Minutes without input (and without sound) before the user counts as away (1–30, see [`Behavior::away_ms`]).
    /// New in the Rust version; 1.x ignores the unknown key and always used 5.
    pub away_minutes: u32,
    /// Extra overlay processes (frame generation, GPU overlays...): while one of them is in front, the time goes to
    /// the window below it. Process names, case-insensitive, `.exe` optional. New in the Rust version.
    pub overlay_process_list: Vec<String>,
    /// Record window titles. New in the Rust version, like the two below; see [`Behavior::records_titles`].
    pub is_window_title_enabled: bool,
    /// Programs without window titles, as process names.
    pub title_ignore_process_list: Vec<String>,
    /// The user has been told that titles are recorded.
    pub is_title_notice_shown: bool,
    /// Record from when to when each app is used. New in the Rust version, like the one below; see
    /// [`Behavior::records_timeline`].
    pub is_timeline_enabled: bool,
    /// The user has been told that the timeline is recorded.
    pub is_timeline_notice_shown: bool,
    /// Apps that are also timed while they are not in front, see [`crate::background`]. New in the Rust version.
    pub background_apps: Vec<BackgroundApp>,
    /// Hour at which a day starts, see [`Behavior::day_start`]. New in the Rust version.
    pub day_start_hour: u32,
    /// The working hours of 分类 on the clock, see [`Behavior::work_hours`]. New in the Rust version, like the one below.
    pub work_from: u32,
    pub work_to: u32,
}

/// An entry of `Behavior.BackgroundApps`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct BackgroundApp {
    pub process: String,
    /// "run" = while it runs, "sound" = while it plays sound. As text: with a value this version does not know the
    /// file must still be readable, such an app is not timed.
    pub when: String,
}

/// Default and allowed range of `Behavior.AwayMinutes`.
pub const AWAY_MINUTES_DEFAULT: u32 = 5;
pub const AWAY_MINUTES_RANGE: std::ops::RangeInclusive<u32> = 1..=30;

impl Behavior {
    /// The away threshold in milliseconds; values outside 1–30 minutes (a hand-edited file) are clamped.
    pub fn away_ms(&self) -> u64 {
        let m = self.away_minutes.clamp(*AWAY_MINUTES_RANGE.start(), *AWAY_MINUTES_RANGE.end());
        m as u64 * 60 * 1000
    }

    /// Use before this hour counts for the day before (`usage_days.rs`); a hand-edited value is clamped.
    pub fn day_start(&self) -> u32 {
        self.day_start_hour.min(*DAY_STARTS.end())
    }

    /// From when to when work lasts: at least an hour, not over midnight; hand-edited values are clamped.
    pub fn work_hours(&self) -> (u32, u32) {
        let from = self.work_from.min(23);
        (from, self.work_to.clamp(from + 1, 24))
    }

    /// Window titles are recorded only once the user knows about it.
    pub fn records_titles(&self) -> bool {
        self.is_window_title_enabled && self.is_title_notice_shown
    }

    /// The timeline, like the titles, is recorded only once the user knows about it.
    pub fn records_timeline(&self) -> bool {
        self.is_timeline_enabled && self.is_timeline_notice_shown
    }

    /// The user was told about everything that is on. False = nothing was new.
    pub fn mark_told(&mut self) -> bool {
        let told = (self.is_title_notice_shown, self.is_timeline_notice_shown);
        self.is_title_notice_shown |= self.is_window_title_enabled;
        self.is_timeline_notice_shown |= self.is_timeline_enabled;
        told != (self.is_title_notice_shown, self.is_timeline_notice_shown)
    }
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            is_sleep_watch: true,
            ignore_process_list: vec![],
            ignore_url_list: vec![],
            is_white_list: false,
            process_white_list: vec![],
            is_url_white_list: false,
            url_white_list: vec![],
            away_minutes: AWAY_MINUTES_DEFAULT,
            overlay_process_list: vec![],
            is_window_title_enabled: true,
            title_ignore_process_list: vec![],
            is_title_notice_shown: false,
            is_timeline_enabled: true,
            is_timeline_notice_shown: false,
            background_apps: vec![],
            day_start_hour: 0,
            work_from: 9,
            work_to: 18,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Link {
    pub name: String,
    pub process_list: Vec<String>,
}

impl Default for Link {
    fn default() -> Self {
        Self { name: "新的关联".into(), process_list: vec![] }
    }
}

/// What a [`Reminder`] watches. App and site categories are separate tables, so their ids overlap.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReminderKind {
    #[default]
    App,
    Site,
    Category,
    SiteCategory,
}

/// Longest limit of a [`Reminder`]: a whole day.
pub const REMINDER_MINUTES_MAX: u32 = 24 * 60;

/// A usage reminder (#416, #276): a notification once the target's time today reaches `minutes`, at most once a day
/// (see `reminders.rs`). New in the Rust version; 1.x ignores the unknown `Reminders` key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Reminder {
    /// Unique and never reused (creation time in ms): the rules that fired today are remembered by it.
    pub id: i64,
    pub kind: ReminderKind,
    /// App / site / category id in the database.
    pub target_id: i64,
    /// The target's display name when the rule was made, shown when the target no longer exists.
    pub name: String,
    pub minutes: u32,
    pub enabled: bool,
}

impl Default for Reminder {
    fn default() -> Self {
        Self { id: 0, kind: ReminderKind::App, target_id: 0, name: String::new(), minutes: 60, enabled: true }
    }
}

impl Reminder {
    /// The limit in minutes; values outside one minute to one day (a hand-edited file) are clamped.
    pub fn limit_minutes(&self) -> i64 {
        self.minutes.clamp(1, REMINDER_MINUTES_MAX) as i64
    }
}

/// Automatic backup (`backup.rs`, #221). New in the Rust version; 1.x ignores the unknown `Backup` key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Backup {
    pub is_enabled: bool,
    /// Where the copies go; empty = not chosen.
    pub folder: String,
    /// See [`Backup::days`] and [`Backup::keep`].
    pub every_days: u32,
    pub keep_count: u32,
}

impl Default for Backup {
    fn default() -> Self {
        Self { is_enabled: false, folder: String::new(), every_days: 1, keep_count: 7 }
    }
}

impl Backup {
    /// Days between two backups, 1–30.
    pub fn days(&self) -> u32 {
        self.every_days.clamp(1, 30)
    }

    /// Copies to keep, 1–99.
    pub fn keep(&self) -> usize {
        self.keep_count.clamp(1, 99) as usize
    }

    /// For the log. The folder is a path of the user's and stays out of it.
    fn text(&self) -> String {
        if self.is_enabled { format!("on (every {} day(s), keep {})", self.days(), self.keep()) } else { "off".into() }
    }
}

/// The displays outside the window: the taskbar timer and the desktop panel. All off by default. Their places are in
/// `Data\\live-state.json` (`live_place.rs`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Live {
    /// The taskbar timer.
    pub strip: bool,
    /// Its second line is the screen time today instead of the app's.
    pub screen_line: bool,
    /// The desktop panel.
    pub panel: bool,
    /// Neither can be dragged, and clicks go through them.
    pub locked: bool,
}

/// A change to [`Live`]: the page, the tray and the menus of the displays change one switch at a time, so none of them
/// writes back an old value of another.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct LivePatch {
    pub strip: Option<bool>,
    pub screen_line: Option<bool>,
    pub panel: Option<bool>,
    pub locked: Option<bool>,
}

impl Live {
    pub fn patched(&self, p: &LivePatch) -> Live {
        Live {
            strip: p.strip.unwrap_or(self.strip),
            screen_line: p.screen_line.unwrap_or(self.screen_line),
            panel: p.panel.unwrap_or(self.panel),
            locked: p.locked.unwrap_or(self.locked),
        }
    }
}

/// Sorting by the category library (`sorter.rs`). New in the Rust version, and off for everybody.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Sorting {
    /// Sort new apps and websites.
    pub is_enabled: bool,
    /// Without a notification for each of them.
    pub is_silent: bool,
    /// What was chosen last, see [`crate::sorter::Choice`].
    pub set: String,
    pub own: Vec<String>,
    pub count_sites: bool,
}

impl Sorting {
    /// The choice for new apps and websites, None = they are left alone.
    pub fn for_new(&self) -> Option<crate::sorter::Choice> {
        self.is_enabled.then(|| crate::sorter::Choice { set: self.set.clone(), own: self.own.clone(), count_sites: self.count_sites })
    }
}

/// Questions of AI tools about the records (`mcp.rs`). Off for everybody.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Mcp {
    pub is_enabled: bool,
}

/// Local task timing interface for external scripts and AI agents (`task_api.rs`, #464). Off by default.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct TaskApi {
    pub is_enabled: bool,
    pub port: u16,
}

impl Default for TaskApi {
    fn default() -> Self {
        Self { is_enabled: false, port: crate::task_api::DEFAULT_PORT }
    }
}

impl TaskApi {
    /// Port on `127.0.0.1`; `0` in a hand-edited file falls back to [`crate::task_api::DEFAULT_PORT`].
    pub fn effective_port(&self) -> u16 {
        if self.port == 0 { crate::task_api::DEFAULT_PORT } else { self.port }
    }

    fn text(&self) -> String {
        if self.is_enabled { format!("on (port {})", self.effective_port()) } else { "off".into() }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Config {
    pub links: Vec<Link>,
    pub general: General,
    pub behavior: Behavior,
    pub reminders: Vec<Reminder>,
    pub backup: Backup,
    pub live: Live,
    pub sorting: Sorting,
    pub mcp: Mcp,
    pub task_api: TaskApi,
    /// The overview as the user has arranged it ([`crate::overview`]); null = as it comes. Whatever is in it, the rest of
    /// the file stays readable.
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub overview: serde_json::Value,
}

impl Config {
    /// Load the config; a missing file gives defaults, a corrupt one (bad JSON, not UTF-8) is backed up and replaced.
    /// An error means the file is there but could not be read or backed up: it is left as it is.
    ///
    /// A file without `General.Language` belongs to someone who has used Tai in Chinese: it stays Chinese. A new
    /// install follows Windows.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => {
                match Self::parse(&bytes) {
                    Ok(c) => Ok(c),
                    Err(e) => {
                        log::error!("config parse failed ({e}); backing up and using defaults");
                        let bak = backup_path(path);
                        std::fs::copy(path, &bak).with_context(|| format!("back up to {}", bak.display()))?;
                        let c = Config::default();
                        c.save(path)?;
                        Ok(c)
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let c = Config::default();
                c.save(path)?;
                Ok(c)
            }
            Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        }
    }

    /// The settings of a Tai that may be running, for another process: the file is never written. No file: as it comes.
    pub fn peek(path: &Path) -> Result<Self> {
        let mut tries = 0;
        loop {
            match std::fs::read(path) {
                Ok(bytes) => return Self::parse(&bytes).map_err(|e| anyhow::anyhow!(e)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
                // Tai is just putting a new file there
                Err(_) if tries < 10 => tries += 1,
                Err(e) => return Err(e.into()),
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn parse(bytes: &[u8]) -> std::result::Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?.trim_start_matches('\u{feff}');
        let mut c: Config = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let all: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if all.pointer("/General/Language").is_none() {
            c.general.language = LANGUAGE_BEFORE.into();
        }
        Ok(c)
    }

    /// Atomic save (write temp file, then rename).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// The arrangement of the overview for the log, without what is in it.
    fn overview_text(&self) -> String {
        crate::overview::own_cards(&self.overview).map_or("default".into(), |n| format!("arranged ({n} own cards)"))
    }

    pub fn frequent_count(&self) -> usize {
        (self.general.index_page_frequent_use_num.max(0) + 1) as usize
    }

    pub fn more_count(&self) -> usize {
        (self.general.index_page_more_num.max(0) + 1) as usize
    }

    /// One line with the switches and list sizes, for the log and the diagnostics text. Never the list contents.
    pub fn summary(&self) -> String {
        let (g, b, l) = (&self.general, &self.behavior, &self.live);
        let on = |v: bool| if v { "on" } else { "off" };
        let told = |v: bool, told: bool| if v && !told { "on (notice pending)" } else { on(v) };
        format!(
            "web stats {}, sleep watch {} ({} min), whitelist {} ({} entries), url whitelist {} ({} entries), ignored apps {}, ignored urls {}, overlay apps {}, background apps {}, task timing {}, day starts at {}, office hours {}-{}, window titles {} ({} apps excluded), timeline {}, hide ignored in stats {}, links {} ({} active), reminders {} ({} on), auto backup {}, live strip {} (second line {}), desktop panel {}, live locked {}, sorting {}, questions of AI tools {}, autostart {}, tray icon {}, pages {}, overview {}, language {}, zoom {}%, font {}, corners {}{}, update check {}, log level {}",
            on(g.is_web_enabled),
            on(b.is_sleep_watch),
            b.away_ms() / 60_000,
            on(b.is_white_list),
            b.process_white_list.len(),
            on(b.is_url_white_list),
            b.url_white_list.len(),
            b.ignore_process_list.len(),
            b.ignore_url_list.len(),
            b.overlay_process_list.len(),
            b.background_apps.len(),
            self.task_api.text(),
            b.day_start(),
            b.work_hours().0,
            b.work_hours().1,
            told(b.is_window_title_enabled, b.is_title_notice_shown),
            b.title_ignore_process_list.len(),
            told(b.is_timeline_enabled, b.is_timeline_notice_shown),
            on(g.hide_ignored_in_stats),
            self.links.len(),
            self.links.iter().filter(|l| l.process_list.len() >= 2).count(),
            self.reminders.len(),
            self.reminders.iter().filter(|r| r.enabled).count(),
            self.backup.text(),
            on(l.strip),
            if l.screen_line { "screen time" } else { "app" },
            on(l.panel),
            on(l.locked),
            on(self.sorting.is_enabled),
            on(self.mcp.is_enabled),
            on(g.is_startatboot),
            on(g.show_tray_icon),
            if g.is_simple() { "simple (functions of 2.x off)" } else { g.mode_kind() },
            self.overview_text(),
            g.language_kind(),
            g.zoom_percent(),
            g.font_kind(),
            g.corner_size,
            if g.is_squircle { " (squircle)" } else { "" },
            on(g.check_update_on_start),
            if g.log_level.is_empty() { "default" } else { g.log_level.as_str() },
        )
    }

    /// The settings in force. 1.x 风格 has the functions of Tai 1.x and no others: whatever came later is off there and
    /// records nothing. Only what 1.x had is taken over, so a new setting is off there by itself (a new one in
    /// [`General`], or one that is on by default, has to be named here). What the user has chosen stays in the file,
    /// 完整 goes on with it.
    pub fn active(&self) -> Config {
        if !self.general.is_simple() {
            return self.clone();
        }
        let (g, b) = (self.general.clone(), self.behavior.clone());
        Config {
            links: self.links.clone(),
            general: General {
                hide_ignored_in_stats: false,
                check_update_on_start: false,
                show_tray_icon: true,
                ui_zoom: *UI_ZOOM_RANGE.start(),
                font_family: String::new(),
                ..g
            },
            behavior: Behavior {
                is_sleep_watch: b.is_sleep_watch,
                ignore_process_list: b.ignore_process_list,
                ignore_url_list: b.ignore_url_list,
                is_white_list: b.is_white_list,
                process_white_list: b.process_white_list,
                is_window_title_enabled: false,
                is_timeline_enabled: false,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Take over what has a command of its own from the settings in use: `self` can be an older copy (the page's, or the
    /// one an import began with).
    pub fn keep_switches(&mut self, now: &Config) {
        self.behavior.is_title_notice_shown |= now.behavior.is_title_notice_shown;
        self.behavior.is_timeline_notice_shown |= now.behavior.is_timeline_notice_shown;
        self.behavior.day_start_hour = now.behavior.day_start_hour;
        self.general.check_update_on_start = now.general.check_update_on_start;
        self.live = now.live.clone();
        self.sorting = now.sorting.clone();
        self.overview = now.overview.clone();
    }

    /// What changed from `old` to `self`, for the log: switches by value, lists by size only (never their contents).
    /// Window size and other cosmetic fields are left out. Empty = nothing worth logging.
    pub fn switch_diff(&self, old: &Config) -> Vec<String> {
        let mut out = Vec::new();
        let mut flag = |name: &str, a: bool, b: bool| {
            if a != b {
                out.push(format!("{name} {} -> {}", if a { "on" } else { "off" }, if b { "on" } else { "off" }));
            }
        };
        let (og, ng, ob, nb) = (&old.general, &self.general, &old.behavior, &self.behavior);
        flag("autostart", og.is_startatboot, ng.is_startatboot);
        flag("web stats", og.is_web_enabled, ng.is_web_enabled);
        flag("sleep watch", ob.is_sleep_watch, nb.is_sleep_watch);
        flag("whitelist", ob.is_white_list, nb.is_white_list);
        flag("url whitelist", ob.is_url_white_list, nb.is_url_white_list);
        flag("window titles", ob.is_window_title_enabled, nb.is_window_title_enabled);
        flag("timeline", ob.is_timeline_enabled, nb.is_timeline_enabled);
        flag("hide ignored in stats", og.hide_ignored_in_stats, ng.hide_ignored_in_stats);
        flag("show window at startup", og.is_startup_show_main_window, ng.is_startup_show_main_window);
        flag("tray icon", og.show_tray_icon, ng.show_tray_icon);
        flag("save window size", og.is_save_window_size, ng.is_save_window_size);
        flag("update check at startup", og.check_update_on_start, ng.check_update_on_start);
        flag("squircle corners", og.is_squircle, ng.is_squircle);
        flag("live strip", old.live.strip, self.live.strip);
        flag("live strip: screen time", old.live.screen_line, self.live.screen_line);
        flag("desktop panel", old.live.panel, self.live.panel);
        flag("live locked", old.live.locked, self.live.locked);
        flag("sorting of new items", old.sorting.is_enabled, self.sorting.is_enabled);
        flag("sorting without notifications", old.sorting.is_silent, self.sorting.is_silent);
        flag("questions of AI tools", old.mcp.is_enabled, self.mcp.is_enabled);
        let mut list = |name: &str, a: &[String], b: &[String]| {
            if a != b {
                out.push(format!("{name} {} -> {} entries", a.len(), b.len()));
            }
        };
        list("ignored apps", &ob.ignore_process_list, &nb.ignore_process_list);
        list("ignored urls", &ob.ignore_url_list, &nb.ignore_url_list);
        list("whitelist entries", &ob.process_white_list, &nb.process_white_list);
        list("url whitelist entries", &ob.url_white_list, &nb.url_white_list);
        list("overlay apps", &ob.overlay_process_list, &nb.overlay_process_list);
        list("apps without titles", &ob.title_ignore_process_list, &nb.title_ignore_process_list);
        if ob.background_apps != nb.background_apps {
            out.push(format!("background apps {} -> {} entries", ob.background_apps.len(), nb.background_apps.len()));
        }
        if ob.away_ms() != nb.away_ms() {
            out.push(format!("away after {} -> {} min", ob.away_ms() / 60_000, nb.away_ms() / 60_000));
        }
        if ob.day_start() != nb.day_start() {
            out.push(format!("day starts at {} -> {}", ob.day_start(), nb.day_start()));
        }
        let ((of, ot), (nf, nt)) = (ob.work_hours(), nb.work_hours());
        if (of, ot) != (nf, nt) {
            out.push(format!("office hours {of}-{ot} -> {nf}-{nt}"));
        }
        if og.mode_kind() != ng.mode_kind() {
            out.push(format!("pages {} -> {}", og.mode_kind(), ng.mode_kind()));
        }
        let (oo, no) = (old.overview_text(), self.overview_text());
        if oo != no {
            out.push(format!("overview {oo} -> {no}"));
        }
        if og.language != ng.language {
            out.push(format!("language {} -> {}", og.language_kind(), ng.language_kind()));
        }
        if og.zoom_percent() != ng.zoom_percent() {
            out.push(format!("zoom {}% -> {}%", og.zoom_percent(), ng.zoom_percent()));
        }
        if og.font_kind() != ng.font_kind() {
            out.push(format!("font {} -> {}", og.font_kind(), ng.font_kind()));
        }
        if og.corner_size != ng.corner_size {
            out.push(format!("corners {} -> {}", og.corner_size, ng.corner_size));
        }
        if old.links != self.links {
            let active = |c: &Config| c.links.iter().filter(|l| l.process_list.len() >= 2).count();
            out.push(format!("links {} ({} active) -> {} ({} active)", old.links.len(), active(old), self.links.len(), active(self)));
        }
        if old.reminders != self.reminders {
            let on = |c: &Config| c.reminders.iter().filter(|r| r.enabled).count();
            out.push(format!("reminders {} ({} on) -> {} ({} on)", old.reminders.len(), on(old), self.reminders.len(), on(self)));
        }
        let (oa, na) = (old.backup.text(), self.backup.text());
        if oa != na {
            out.push(format!("auto backup {oa} -> {na}"));
        }
        let (ot, nt) = (old.task_api.text(), self.task_api.text());
        if ot != nt {
            out.push(format!("task timing {ot} -> {nt}"));
        }
        if old.backup.folder != self.backup.folder {
            out.push("backup folder changed".into());
        }
        if og.log_level != ng.log_level {
            out.push(format!("log level '{}' -> '{}'", og.log_level, ng.log_level));
        }
        out
    }

    /// The rule for apps left out of statistics: the ignore list when `HideIgnoredInStats` is on and the list is not
    /// empty, else None (every app counts).
    pub fn stats_filter(&self) -> Option<crate::filter::Filter> {
        (self.general.hide_ignored_in_stats && self.behavior.ignore_process_list.iter().any(|s| !s.trim().is_empty()))
            .then(|| crate::filter::Filter::new(&self.behavior))
    }
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bad")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1.x 风格 has the functions of 1.x only; 完整, and nobody's choice yet, have all of them.
    #[test]
    fn functions_of_the_1x_style() {
        let v = |s: &str| vec![s.to_string()];
        let mut c = Config {
            links: vec![Link { name: "a".into(), process_list: vec!["x".into(), "y".into()] }],
            reminders: vec![Reminder { id: 1, target_id: 2, ..Default::default() }],
            backup: Backup { is_enabled: true, folder: "D:\\b".into(), every_days: 7, keep_count: 3 },
            live: Live { strip: true, screen_line: true, panel: true, locked: true },
            sorting: Sorting { is_enabled: true, set: "simple".into(), ..Default::default() },
            mcp: Mcp { is_enabled: true },
            task_api: TaskApi { is_enabled: true, port: 9900 },
            ..Default::default()
        };
        c.general = General { theme: 1, theme_color: "#ff0000".into(), is_web_enabled: true, start_page: 2, language: "en".into(), ..c.general };
        c.general = General { check_update_on_start: true, show_tray_icon: false, ui_zoom: 125, font_family: "Arial".into(), ..c.general };
        c.behavior = Behavior { ignore_process_list: v("i"), ignore_url_list: v("u"), is_white_list: true, process_white_list: v("w"), is_sleep_watch: false, ..c.behavior };
        c.behavior = Behavior { is_url_white_list: true, url_white_list: v("a.com"), away_minutes: 30, overlay_process_list: v("o"), day_start_hour: 5, ..c.behavior };
        c.behavior.background_apps = vec![BackgroundApp { process: "m".into(), when: "run".into() }];
        assert!(c.behavior.mark_told());
        for mode in ["", "full"] {
            c.general.ui_mode = mode.into();
            assert_eq!(c.active(), c);
        }

        c.general.ui_mode = UI_SIMPLE.into();
        let a = c.active();
        let (g, b) = (&a.general, &a.behavior);
        assert_eq!((&a.links, g.theme, g.theme_color.as_str(), g.is_web_enabled, g.start_page, g.language.as_str()), (&c.links, 1, "#ff0000", true, 2, "en"));
        assert_eq!((&b.ignore_process_list, &b.ignore_url_list, b.is_white_list, &b.process_white_list, b.is_sleep_watch), (&v("i"), &v("u"), true, &v("w"), false));
        assert!(!b.records_titles() && !b.records_timeline() && b.background_apps.is_empty() && b.overlay_process_list.is_empty() && !b.is_url_white_list);
        assert_eq!((b.away_ms(), b.day_start()), (300_000, 0));
        assert!(a.reminders.is_empty() && !a.backup.is_enabled && a.live == Live::default() && a.sorting.for_new().is_none() && a.stats_filter().is_none());
        assert!(!a.mcp.is_enabled && !a.task_api.is_enabled && a.task_api == TaskApi::default());
        assert_eq!((g.check_update_on_start, g.show_tray_icon, g.zoom_percent(), g.font_family.as_str()), (false, true, 100, ""));
        assert!(c.summary().contains("pages simple (functions of 2.x off), "), "{}", c.summary());
        assert_eq!(a.active(), a);
    }

    /// A new setting: is it off in 1.x 风格? Decide in [`Config::active`], test it above, and add it here.
    #[test]
    fn every_setting_is_known_to_the_1x_style() {
        let v = serde_json::to_value(Config::default()).unwrap();
        let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(" ");
        let sorted = |s: &str| {
            let mut l: Vec<&str> = s.split_whitespace().collect();
            l.sort_unstable();
            l.join(" ")
        };
        assert_eq!(sorted(&keys(&v)), sorted("Links General Behavior Reminders Backup Live Sorting Mcp TaskApi"));
        assert_eq!(sorted(&keys(&v["TaskApi"])), sorted("IsEnabled Port"));
        assert_eq!(
            sorted(&keys(&v["General"])),
            sorted(
                "IsStartatboot Theme ThemeColor ThemeSkin DarkThemeSkin IsSaveWindowSize WindowWidth WindowHeight IsWindowMaximized StartPage
                 IsStartupShowMainWindow ShowTrayIcon IndexPageFrequentUseNum IndexPageMoreNum IsWebEnabled HideIgnoredInStats UiZoom FontFamily
                 CheckUpdateOnStart CornerSize IsSquircle UiMode Language"
            )
        );
        assert_eq!(
            sorted(&keys(&v["Behavior"])),
            sorted(
                "IsSleepWatch IgnoreProcessList IgnoreURLList IsWhiteList ProcessWhiteList IsURLWhiteList URLWhiteList AwayMinutes OverlayProcessList
                 IsWindowTitleEnabled TitleIgnoreProcessList IsTitleNoticeShown IsTimelineEnabled IsTimelineNoticeShown BackgroundApps DayStartHour
                 WorkFrom WorkTo"
            )
        );
    }

    #[test]
    fn reads_csharp_config() {
        let json = r##"{"Links":[{"Name":"写代码","ProcessList":["Code","WindowsTerminal"]}],
            "General":{"IsStartatboot":true,"Theme":1,"ThemeColor":"#ff0000","IsSaveWindowSize":false,
            "WindowWidth":815.0,"WindowHeight":585.0,"StartPage":0,"IsStartupShowMainWindow":true,
            "IndexPageFrequentUseNum":2,"IndexPageMoreNum":11,"IsWebEnabled":true},
            "Behavior":{"IsSleepWatch":true,"IgnoreProcessList":["steam"],"IgnoreURLList":["localhost"],
            "IsWhiteList":false,"ProcessWhiteList":[]}}"##;
        let c: Config = serde_json::from_str(json).unwrap();
        assert!(c.general.is_startatboot);
        assert_eq!(c.general.theme, 1);
        assert_eq!(c.behavior.ignore_url_list, vec!["localhost"]);
        assert_eq!(c.links[0].process_list.len(), 2);
        assert_eq!(c.frequent_count(), 3);
        // round-trips with the same key names
        let out = serde_json::to_string(&c).unwrap();
        assert!(out.contains("\"IgnoreURLList\""));
        assert!(out.contains("\"IsStartatboot\""));
        // new in 2.0
        assert!(!c.behavior.is_url_white_list && c.behavior.url_white_list.is_empty());
        assert!(out.contains(r#""IsURLWhiteList":false,"URLWhiteList":[]"#), "{out}");
    }

    #[test]
    fn theme_skin_defaults() {
        let c: Config = serde_json::from_str(r#"{"General":{"Theme":2}}"#).unwrap();
        assert_eq!((c.general.theme_skin.as_str(), c.general.dark_theme_skin.as_str()), ("", ""));
        let c: Config = serde_json::from_str(r#"{"General":{"ThemeSkin":"catppuccin","DarkThemeSkin":"github"}}"#).unwrap();
        assert_eq!((c.general.theme_skin.as_str(), c.general.dark_theme_skin.as_str()), ("catppuccin", "github"));
        let out = serde_json::to_string(&c).unwrap();
        assert!(out.contains(r#""ThemeSkin":"catppuccin","DarkThemeSkin":"github""#), "{out}");
    }

    /// #392: geometry is stored only when it changed, a minimized / tiny size is ignored, maximized is kept apart
    /// from the restored size, and nothing is restored with the switch off.
    #[test]
    fn window_geometry_round_trip() {
        let mut g = General::default();
        assert_eq!(g.window_to_restore(), None, "IsSaveWindowSize off");
        g.is_save_window_size = true;
        assert_eq!(g.window_to_restore(), Some((None, false)), "1.x default 815x585 is below the minimum");
        assert!(g.set_window(Some((1200.04, 800.0)), false));
        assert_eq!((g.window_width, g.window_height), (1200.0, 800.0));
        assert!(!g.set_window(Some((1200.0, 800.0)), false), "same geometry: no save");
        assert!(!g.set_window(Some((0.0, 0.0)), false), "minimized reports 0x0");
        assert!(g.set_window(None, true), "maximized keeps the restored size");
        assert_eq!(g.window_to_restore(), Some((Some((1200.0, 800.0)), true)));
        let text = serde_json::to_string(&Config { general: g.clone(), ..Default::default() }).unwrap();
        assert!(text.contains(r#""IsWindowMaximized":true"#), "{text}");
        let old: Config = serde_json::from_str(r#"{"General":{"IsSaveWindowSize":true,"WindowWidth":1000.0,"WindowHeight":700.0}}"#).unwrap();
        assert_eq!(old.general.window_to_restore(), Some((Some((1000.0, 700.0)), false)), "1.x config: not maximized");
    }

    /// 极简 has the window of 1.x: its minimum, and its size at every start unless 保留窗口大小 is on.
    #[test]
    fn window_of_simple_mode() {
        let mut g = General::default();
        assert_eq!(g.opening_size(), None);
        g.ui_mode = UI_SIMPLE.into();
        assert_eq!((g.min_window_size(None), g.opening_size()), ((814.0, 585.0), Some((815.0, 585.0))));
        g.ui_zoom = 125;
        assert_eq!(g.min_window_size(Some((1000.0, 1000.0))), (1000.0, 731.25));
        g.ui_zoom = 100;
        g.is_save_window_size = true;
        assert_eq!((g.opening_size(), g.window_to_restore()), (None, Some((Some((815.0, 585.0)), false))));
        assert!(!g.set_window(Some((800.0, 585.0)), false));
        assert!(g.set_window(Some((820.0, 585.0)), false));
    }

    #[test]
    fn backup_settings() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!((c.backup.is_enabled, c.backup.folder.as_str(), c.backup.days(), c.backup.keep()), (false, "", 1, 7));
        let c: Config = serde_json::from_str(r#"{"Backup":{"IsEnabled":true,"Folder":"D:\\Private","EveryDays":0,"KeepCount":0}}"#).unwrap();
        assert_eq!((c.backup.days(), c.backup.keep()), (1, 1));
        let big = Backup { every_days: 999, keep_count: 999, ..c.backup.clone() };
        assert_eq!((big.days(), big.keep()), (30, 99));
        let text = format!("{} {:?}", c.summary(), c.switch_diff(&Config::default()));
        assert!(text.contains("auto backup on (every 1 day(s), keep 1)") && text.contains("backup folder changed"), "{text}");
        assert!(!text.contains("Private"), "{text}");
    }

    #[test]
    fn an_older_copy_keeps_the_switches() {
        let mut now = Config::default();
        now.general.check_update_on_start = true;
        assert!(now.behavior.mark_told());
        now.live.strip = !now.live.strip;
        now.sorting.is_enabled = true;
        let mut old = Config::default();
        old.general.theme = 1;
        now.overview = serde_json::json!({ "cards": {}, "l": [] });
        old.keep_switches(&now);
        assert_eq!(old.general.theme, 1);
        old.general.theme = now.general.theme;
        assert_eq!(old, now);
        old.keep_switches(&Config::default());
        assert!(!old.general.check_update_on_start && old.behavior.is_title_notice_shown && old.behavior.is_timeline_notice_shown, "the user stays told");
    }

    #[test]
    fn the_timeline_waits_for_the_notice() {
        let old: Config = serde_json::from_str(r#"{"Behavior":{"IsTitleNoticeShown":true}}"#).unwrap();
        assert!(old.behavior.is_timeline_enabled && !old.behavior.records_timeline());
        assert!(old.summary().contains("window titles on (0 apps excluded), timeline on (notice pending), hide"), "{}", old.summary());
        let mut new = old.clone();
        assert!(new.behavior.mark_told() && new.behavior.records_timeline());
        assert!(!new.behavior.mark_told(), "told once");
        let text = serde_json::to_string(&new).unwrap();
        assert!(text.contains(r#""IsTitleNoticeShown":true,"IsTimelineEnabled":true,"IsTimelineNoticeShown":true"#), "{text}");
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), new);
        assert!(new.switch_diff(&old).is_empty());
        // what is off is not told, and what was told stays so
        let mut off = old.clone();
        off.behavior.is_timeline_enabled = false;
        assert!(!off.behavior.mark_told() && !off.behavior.is_timeline_notice_shown);
        assert_eq!(off.switch_diff(&old), ["timeline on -> off"]);
        assert!(off.summary().contains("timeline off, hide"));
    }

    #[test]
    fn background_apps() {
        let old: Config = serde_json::from_str(r#"{"Behavior":{"IsSleepWatch":true}}"#).unwrap();
        assert!(old.behavior.background_apps.is_empty() && old.summary().contains("background apps 0, "), "{}", old.summary());
        let mut new = old.clone();
        new.behavior.background_apps = vec![BackgroundApp { process: "secretgame".into(), when: "run".into() }];
        let text = serde_json::to_string(&new).unwrap();
        assert!(text.contains(r#""BackgroundApps":[{"Process":"secretgame","When":"run"}]"#), "{text}");
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), new);
        assert_eq!(new.switch_diff(&old), ["background apps 0 -> 1 entries"]);
        assert!(new.summary().contains("background apps 1, ") && !new.summary().contains("secret"));
        // what a later version may write does not cost the other settings
        let later: Config = serde_json::from_str(r#"{"Behavior":{"AwayMinutes":7,"BackgroundApps":[{"Process":"a","When":"new","More":1},{}]}}"#).unwrap();
        assert_eq!((later.behavior.away_minutes, later.behavior.background_apps.len()), (7, 2));
    }

    #[test]
    fn task_api_settings() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!((c.task_api.is_enabled, c.task_api.effective_port()), (false, crate::task_api::DEFAULT_PORT));
        let zero: Config = serde_json::from_str(r#"{"TaskApi":{"IsEnabled":true,"Port":0}}"#).unwrap();
        assert_eq!((zero.task_api.is_enabled, zero.task_api.effective_port()), (true, crate::task_api::DEFAULT_PORT));
        let on: Config = serde_json::from_str(r#"{"TaskApi":{"IsEnabled":true,"Port":18909}}"#).unwrap();
        assert_eq!(on.task_api.effective_port(), 18909);
        assert_eq!(on.switch_diff(&c), ["task timing off -> on (port 18909)"]);
        assert!(on.summary().contains("task timing on (port 18909), "), "{}", on.summary());
    }

    #[test]
    fn start_of_the_day() {
        let old: Config = serde_json::from_str(r#"{"Behavior":{"IsSleepWatch":false}}"#).unwrap();
        assert_eq!((old.behavior.day_start_hour, old.behavior.day_start()), (0, 0));
        let mut new: Config = serde_json::from_str(r#"{"Behavior":{"DayStartHour":5}}"#).unwrap();
        assert!(serde_json::to_string(&new).unwrap().contains(r#""DayStartHour":5"#));
        assert_eq!(new.switch_diff(&Config::default()), ["day starts at 0 -> 5"]);
        assert!(new.summary().contains("day starts at 5"));
        // only its own command changes it, not an older copy of the settings
        let mut copy = Config::default();
        copy.keep_switches(&new);
        assert_eq!(copy.behavior.day_start_hour, 5);
        new.behavior.day_start_hour = 99;
        assert_eq!(new.behavior.day_start(), 6);
    }

    #[test]
    fn working_hours() {
        let old: Config = serde_json::from_str(r#"{"Behavior":{"IsSleepWatch":false}}"#).unwrap();
        assert_eq!(old.behavior.work_hours(), (9, 18));
        let mut new: Config = serde_json::from_str(r#"{"Behavior":{"WorkFrom":8,"WorkTo":17}}"#).unwrap();
        assert!(serde_json::to_string(&new).unwrap().contains(r#""WorkFrom":8,"WorkTo":17"#));
        assert_eq!(new.switch_diff(&Config::default()), ["office hours 9-18 -> 8-17"]);
        assert!(new.summary().contains("office hours 8-17, "));
        for (from, to, want) in [(0, 24, (0, 24)), (18, 9, (18, 19)), (9, 9, (9, 10)), (99, 99, (23, 24)), (9, 99, (9, 24)), (99, 0, (23, 24))] {
            (new.behavior.work_from, new.behavior.work_to) = (from, to);
            assert_eq!(new.behavior.work_hours(), want);
        }
    }

    #[test]
    fn window_title_settings() {
        let old: Config = serde_json::from_str(r#"{"Behavior":{"IsSleepWatch":true}}"#).unwrap();
        assert!(old.behavior.is_window_title_enabled && !old.behavior.records_titles(), "nothing is recorded before the notice");
        assert!(old.summary().contains("window titles on (notice pending) (0 apps excluded)"), "{}", old.summary());
        let mut new = old.clone();
        new.behavior.is_title_notice_shown = true;
        new.behavior.title_ignore_process_list = vec!["secretapp".into()];
        assert!(new.behavior.records_titles());
        let text = serde_json::to_string(&new).unwrap();
        assert!(text.contains(r#""IsWindowTitleEnabled":true,"TitleIgnoreProcessList":["secretapp"],"IsTitleNoticeShown":true"#), "{text}");
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), new);
        assert!(new.summary().contains("window titles on (1 apps excluded)"), "{}", new.summary());
        assert_eq!(new.switch_diff(&old), ["apps without titles 0 -> 1 entries"]);
        new.behavior.is_window_title_enabled = false;
        assert!(!new.behavior.records_titles() && new.switch_diff(&old).contains(&"window titles on -> off".to_string()));
    }

    #[test]
    fn log_level_is_hidden_unless_set() {
        let mut c = Config::default();
        assert!(!serde_json::to_string(&c).unwrap().contains("LogLevel"));
        c.general.log_level = "debug".into();
        let text = serde_json::to_string(&c).unwrap();
        assert!(text.contains(r#""LogLevel":"debug""#));
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back.general.log_level, "debug");
    }

    /// Diff and summary carry switches and counts, never list contents.
    #[test]
    fn live_displays() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.live, Live::default());
        assert!(serde_json::to_string(&c).unwrap().contains(r#""Live":{"Strip":false,"ScreenLine":false,"Panel":false,"Locked":false}"#));
        let old = Live { strip: true, locked: true, ..Live::default() };
        let patch: LivePatch = serde_json::from_str(r#"{"Panel":true}"#).unwrap();
        let new = old.patched(&patch);
        assert_eq!(new, Live { strip: true, screen_line: false, panel: true, locked: true });
        let new = Config { live: new, ..Config::default() };
        assert_eq!(serde_json::from_str::<Config>(&serde_json::to_string(&new).unwrap()).unwrap(), new);
        assert_eq!(new.switch_diff(&Config::default()), ["live strip off -> on", "desktop panel off -> on", "live locked off -> on"]);
        assert!(new.summary().contains("live strip on (second line app), desktop panel on, live locked on, sorting off, questions of AI tools off, autostart"), "{}", new.summary());
    }

    #[test]
    fn overview_of_the_user() {
        let text = serde_json::to_string(&Config::default()).unwrap();
        assert!(!text.contains("Overview"), "{text}");
        let json = r#"{"General":{"Theme":1},"Overview":{"cards":{"c1":{"title":"SecretCard","data":[{"m":"app","cats":["SecretCat"]}]}},"l":[{"id":"c1","x":0}]}}"#;
        let c: Config = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        assert!(c.summary().contains("overview arranged (1 own cards)") && !c.summary().contains("Secret"), "{}", c.summary());
        assert!(Config::default().summary().contains("overview default"));
        assert_eq!(c.switch_diff(&Config { general: c.general.clone(), ..Default::default() }), ["overview default -> arranged (1 own cards)"]);
        // never the reason to lose the other settings
        for bad in ["5", "[1]", "\"x\"", "{\"cards\":7}"] {
            let c: Config = serde_json::from_str(&format!(r#"{{"General":{{"Theme":1}},"Overview":{bad}}}"#)).unwrap();
            assert_eq!(c.general.theme, 1);
        }
    }

    #[test]
    fn diff_and_summary_keep_lists_private() {
        let old = Config::default();
        let mut new = old.clone();
        new.general.is_web_enabled = true;
        new.behavior.ignore_process_list = vec!["secretgame".into()];
        new.behavior.ignore_url_list = vec!["private.example.com".into()];
        new.behavior.is_url_white_list = true;
        new.behavior.url_white_list = vec!["private.example.com".into(), "private.example.org".into()];
        new.links = vec![Link { name: "work".into(), process_list: vec!["code".into(), "term".into()] }];
        new.general.window_width = 1000.0;
        new.reminders = vec![Reminder { id: 1, target_id: 3, name: "SecretSite".into(), ..Default::default() }];
        let d = new.switch_diff(&old);
        assert_eq!(
            d,
            [
                "web stats off -> on",
                "url whitelist off -> on",
                "ignored apps 0 -> 1 entries",
                "ignored urls 0 -> 1 entries",
                "url whitelist entries 0 -> 2 entries",
                "links 0 (0 active) -> 1 (1 active)",
                "reminders 0 (0 on) -> 1 (1 on)"
            ]
        );
        let s = new.summary();
        assert!(s.contains("web stats on") && s.contains("ignored apps 1") && s.contains("links 1 (1 active)"), "{s}");
        assert!(s.contains("reminders 1 (1 on)") && s.contains("url whitelist on (2 entries)"), "{s}");
        let all = format!("{d:?} {s}");
        assert!(!all.contains("secretgame") && !all.contains("private.example") && !all.contains("work"), "{all}");
        assert!(!all.contains("SecretSite"), "{all}");
        assert!(old.switch_diff(&old).is_empty());
    }

    /// #79: the away time is stored as `AwayMinutes`, clamped to 1–30 when read.
    #[test]
    fn away_minutes_round_trip_and_clamp() {
        let mut b = Behavior { away_minutes: 10, overlay_process_list: vec!["LosslessScaling".into()], ..Default::default() };
        let text = serde_json::to_string(&b).unwrap();
        assert!(text.contains(r#""AwayMinutes":10"#) && text.contains(r#""OverlayProcessList":["LosslessScaling"]"#), "{text}");
        assert_eq!(b.away_ms(), 600_000);
        b.away_minutes = 0;
        assert_eq!(b.away_ms(), 60_000);
        b.away_minutes = 999;
        assert_eq!(b.away_ms(), 30 * 60_000);
        let old = Config::default();
        let mut new = old.clone();
        new.behavior.away_minutes = 3;
        assert_eq!(new.switch_diff(&old), ["away after 5 -> 3 min"]);
        assert!(new.summary().contains("sleep watch on (3 min)"));
    }

    /// Round corners of the usual size unless the file says otherwise.
    #[test]
    fn corners() {
        let old: Config = serde_json::from_str(r#"{"General":{"UiZoom":110}}"#).unwrap();
        assert_eq!((old.general.corner_size, old.general.is_squircle), (8, false));
        assert!(old.summary().contains("corners 8, "), "{}", old.summary());
        let new: Config = serde_json::from_str(r#"{"General":{"UiZoom":110,"CornerSize":0,"IsSquircle":true}}"#).unwrap();
        assert_eq!(new.switch_diff(&old), ["squircle corners off -> on", "corners 8 -> 0"]);
        assert!(new.summary().contains("corners 0 (squircle), "), "{}", new.summary());
    }

    /// An older file has made no choice: the window asks.
    #[test]
    fn ui_mode() {
        let old: Config = serde_json::from_str(r#"{"General":{"UiZoom":110}}"#).unwrap();
        assert_eq!(old.general.ui_mode, "");
        assert!(old.summary().contains("pages not chosen, "), "{}", old.summary());
        let new: Config = serde_json::from_str(r#"{"General":{"UiZoom":110,"UiMode":"simple"}}"#).unwrap();
        assert_eq!(new.switch_diff(&old), ["pages not chosen -> simple"]);
        assert!(serde_json::to_string(&new).unwrap().contains(r#""UiMode":"simple""#));
    }

    /// #115 #296 #294: stored under their own keys, the zoom is clamped, and the window minimum grows with the zoom but
    /// not past the screen.
    #[test]
    fn zoom_font_and_update_check() {
        let old = Config::default();
        assert_eq!((old.general.zoom_percent(), old.general.min_window_size(None)), (100, MIN_WINDOW_SIZE));
        let mut new = old.clone();
        new.general.ui_zoom = 125;
        new.general.font_family = "My Font".into();
        new.general.check_update_on_start = true;
        let text = serde_json::to_string(&new).unwrap();
        assert!(text.contains(r#""UiZoom":125,"FontFamily":"My Font","CheckUpdateOnStart":true"#), "{text}");
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), new);
        assert_eq!(new.switch_diff(&old), ["update check at startup off -> on", "zoom 100% -> 125%", "font default -> custom"]);
        assert!(new.summary().contains("zoom 125%, font custom, corners 8, update check on"), "{}", new.summary());
        let mut g = new.general;
        assert_eq!(g.min_window_size(Some((1920.0, 1032.0))), (1075.0, 700.0));
        assert_eq!(g.min_window_size(Some((1280.0, 672.0))), (1075.0, 672.0), "1080p at 150 %");
        g.ui_zoom = 0;
        assert_eq!(g.zoom_percent(), 100);
        g.ui_zoom = 400;
        assert_eq!(g.zoom_percent(), 125);
        g.font_family = SYSTEM_FONT.into();
        assert_eq!(g.font_kind(), "system");
    }

    /// Whoever used Tai before it had languages keeps Chinese; a new install and a chosen "follow Windows" do not.
    #[test]
    fn language_of_old_and_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("AppConfig.json");
        let language = |text: &str| {
            std::fs::write(&p, text).unwrap();
            Config::load(&p).unwrap().general.language
        };
        assert_eq!(language(r#"{"General":{"Theme":1}}"#), "zh-CN");
        assert_eq!(language("\u{feff}{}"), "zh-CN");
        assert_eq!(language(r#"{"General":{"Language":""}}"#), "");
        assert_eq!(language(r#"{"General":{"Language":"en"}}"#), "en");
        assert_eq!(language("{bad"), "");
        std::fs::remove_file(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap().general.language, "");
        assert_eq!(Config::load(&p).unwrap().general.language, "", "the new file has the key");

        let old = Config::default();
        let mut new = old.clone();
        new.general.language = "en".into();
        assert_eq!(new.switch_diff(&old), ["language default -> en"]);
        assert!(new.summary().contains("language en, zoom"), "{}", new.summary());
        new.general.language = "my words".into();
        assert!(new.summary().contains("language unknown, zoom"), "{}", new.summary());
    }

    /// #416: reminders are stored PascalCase like the rest; missing fields get defaults, odd limits are clamped.
    #[test]
    fn reminders_round_trip() {
        let r = Reminder { id: 1700000000000, kind: ReminderKind::SiteCategory, target_id: 4, name: "视频".into(), minutes: 45, enabled: false };
        let c = Config { reminders: vec![r], ..Default::default() };
        let text = serde_json::to_string(&c).unwrap();
        let want = r#""Reminders":[{"Id":1700000000000,"Kind":"siteCategory","TargetId":4,"Name":"视频","Minutes":45,"Enabled":false}]"#;
        assert!(text.contains(want), "{text}");
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), c);
        let part: Config = serde_json::from_str(r#"{"Reminders":[{"Id":1,"TargetId":2,"Minutes":0}]}"#).unwrap();
        let p = &part.reminders[0];
        assert!(p.enabled && p.kind == ReminderKind::App);
        assert_eq!(p.limit_minutes(), 1);
        assert_eq!(Reminder { minutes: 99_999, ..Default::default() }.limit_minutes(), 1440);
    }

    #[test]
    fn missing_fields_use_defaults_and_corrupt_file_recovers() {
        let c: Config = serde_json::from_str(r#"{"General":{"Theme":1}}"#).unwrap();
        assert!(c.reminders.is_empty(), "a 1.x config (no key) has no reminders");
        assert!(c.behavior.is_sleep_watch);
        assert_eq!(c.behavior.away_ms(), 5 * 60 * 1000, "a 1.x config (no key) keeps the 5 min away rule");
        assert!(c.behavior.overlay_process_list.is_empty());
        assert!(c.general.hide_ignored_in_stats, "a 1.x config (no key) hides ignored apps from statistics");
        assert!(c.general.show_tray_icon, "a 1.x config (no key) keeps the tray icon");
        assert!(!c.general.check_update_on_start, "a 1.x config (no key) never asks GitHub by itself");
        assert_eq!((c.general.ui_zoom, c.general.font_family.as_str()), (100, ""));
        assert!(serde_json::to_string(&c).unwrap().contains(r#""ShowTrayIcon":true"#));
        assert_eq!(c.general.theme_color, "#2b20d9");

        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("AppConfig.json");
        std::fs::write(&p, "{not json").unwrap();
        let c = Config::load(&p).unwrap();
        assert_eq!(c, Config::default());
        assert!(p.with_extension("json.bad").exists());

        // saved as GBK by an old editor: backed up as well, the bytes unchanged
        let gbk = b"{\"Behavior\":{\"IgnoreProcessList\":[\"\xce\xa2\xd0\xc5\"]}}";
        std::fs::write(&p, gbk).unwrap();
        assert_eq!(Config::load(&p).unwrap(), Config::default());
        assert_eq!(std::fs::read(p.with_extension("json.bad")).unwrap(), gbk);
        // no backup possible: an error, and the file is not replaced
        std::fs::remove_file(p.with_extension("json.bad")).unwrap();
        std::fs::create_dir(p.with_extension("json.bad")).unwrap();
        std::fs::write(&p, gbk).unwrap();
        assert!(Config::load(&p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), gbk);
    }
}
