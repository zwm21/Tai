//! Import from Tai 1.x (the C# WPF build).
//!
//! 1.x is folder-portable: `Tai.exe`, `Data/data.db` (+ `data.db.version`, `AppConfig.json`), `AppIcons/`,
//! `WebFavicons/`. Its database schema is the one [`crate::db`] reads, so an import is: copy the database content
//! into the live connection, copy the icon files that are missing, take over the settings.
//!
//! Everything here only *reads* the 1.x folder: its database is opened read-only, its files are copied, never moved.
//! The only write that touches 1.x is [`disable_autostart`] (its scheduled task), and only on request.
//!
//! Discovery ([`scan`]) looks at the 1.x autostart task, running `Tai.exe` processes and a shallow scan of the usual
//! download / program folders. `TAI_LEGACY_DIRS` (`;`-separated) replaces discovery entirely (tests), and a sandbox
//! instance without it finds nothing, so a test run never opens a real install.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::config::Config;
use crate::db::Db;

/// Name of the 1.x autostart scheduled task.
pub const TASK_NAME: &str = "Tai task";
/// Marker file (under `Data/`) recording that the import was done or declined.
pub const MARKER_FILE: &str = "legacy-import.json";
/// Overrides discovery with these folders (`;`-separated).
pub const DIRS_ENV: &str = "TAI_LEGACY_DIRS";

/// One folder holding 1.x data.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyCandidate {
    pub dir: String,
    /// Size of `Data/data.db` in bytes.
    pub db_bytes: u64,
    /// First / last day with recorded app time (`yyyy-MM-dd`).
    pub first_day: Option<String>,
    pub last_day: Option<String>,
    pub days: i64,
    pub apps: i64,
    pub has_icons: bool,
    pub has_favicons: bool,
    pub has_config: bool,
    /// A `Tai.exe` from this folder is running.
    pub running: bool,
    /// The enabled 1.x autostart task starts this folder's `Tai.exe`.
    pub autostart: bool,
    /// The database could not be read (the candidate is still listed).
    pub error: Option<String>,
}

/// The action of the 1.x scheduled task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskInfo {
    pub command: String,
    pub working_dir: Option<String>,
    pub enabled: bool,
}

impl TaskInfo {
    /// Folder of the started executable (`Command`'s parent, else `WorkingDirectory`).
    pub fn dir(&self) -> Option<PathBuf> {
        let cmd = self.command.trim().trim_matches('"');
        if !cmd.is_empty() {
            if let Some(p) = Path::new(cmd).parent().filter(|p| !p.as_os_str().is_empty()) {
                return Some(p.to_path_buf());
            }
        }
        self.working_dir.as_deref().map(|w| PathBuf::from(w.trim().trim_matches('"'))).filter(|p| !p.as_os_str().is_empty())
    }
}

/// System facts shared by all candidates of one scan: running `Tai.exe` folders and the autostart task.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// [`path_key`]s of the folders of running `Tai.exe` processes.
    pub running: Vec<String>,
    pub task: Option<TaskInfo>,
}

impl Env {
    /// Read the live system state (read-only: process list + `schtasks /query`).
    pub fn current() -> Self {
        Self { running: running_dirs().iter().map(|p| path_key(p)).collect(), task: query_task() }
    }

    /// A running `Tai.exe` lives in `dir`.
    pub fn running_in(&self, dir: &Path) -> bool {
        let k = path_key(dir);
        self.running.contains(&k)
    }

    /// The enabled autostart task starts `dir`'s `Tai.exe`.
    pub fn autostart_in(&self, dir: &Path) -> bool {
        self.task.as_ref().is_some_and(|t| t.enabled && t.dir().is_some_and(|d| path_key(&d) == path_key(dir)))
    }
}

// ------------------------------------------------------------------ discovery

/// All 1.x candidates, most days first. `own_root` (2.0's data root) is never listed. In a sandbox without
/// `TAI_LEGACY_DIRS` nothing is returned.
pub fn scan(own_root: &Path, sandbox: bool) -> Vec<LegacyCandidate> {
    let dirs = match std::env::var(DIRS_ENV) {
        Ok(v) => v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).collect(),
        Err(_) if sandbox => return Vec::new(),
        Err(_) => discover_dirs(),
    };
    let env = Env::current();
    let own = path_key(own_root);
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for d in dirs {
        let k = path_key(&d);
        if k == own || seen.contains(&k) {
            continue;
        }
        seen.push(k);
        if let Some(c) = inspect(&d, &env) {
            out.push(c);
        }
    }
    out.sort_by(|a, b| b.days.cmp(&a.days).then(b.db_bytes.cmp(&a.db_bytes)));
    out
}

/// Folder the user picked: accepts the 1.x folder itself or its `Data` folder. None when there is no `Data/data.db`
/// (or it is 2.0's own folder).
pub fn inspect_picked(dir: &Path, own_root: &Path) -> Option<LegacyCandidate> {
    let dir = resolve_dir(dir)?;
    if path_key(&dir) == path_key(own_root) {
        return None;
    }
    inspect(&dir, &Env::current())
}

/// `dir` or, for a picked `Data` folder, its parent: the folder that has `Data/data.db`.
pub fn resolve_dir(dir: &Path) -> Option<PathBuf> {
    if dir.join("Data").join("data.db").is_file() {
        return Some(dir.to_path_buf());
    }
    let is_data = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Data"));
    match dir.parent() {
        Some(p) if is_data && dir.join("data.db").is_file() => Some(p.to_path_buf()),
        _ => None,
    }
}

/// Describe one folder. None when it has no `Data/data.db`; a database that cannot be read gives `error`.
pub fn inspect(dir: &Path, env: &Env) -> Option<LegacyCandidate> {
    let db_path = dir.join("Data").join("data.db");
    let meta = std::fs::metadata(&db_path).ok().filter(|m| m.is_file())?;
    let mut c = LegacyCandidate {
        dir: display_path(dir),
        db_bytes: meta.len(),
        has_icons: dir.join("AppIcons").is_dir(),
        has_favicons: dir.join("WebFavicons").is_dir(),
        has_config: dir.join("Data").join("AppConfig.json").is_file(),
        running: env.running_in(dir),
        autostart: env.autostart_in(dir),
        ..Default::default()
    };
    match read_stats(&db_path) {
        Ok(s) => (c.first_day, c.last_day, c.days, c.apps) = (s.first_day, s.last_day, s.days, s.apps),
        Err(e) => c.error = Some(format!("{e:#}")),
    }
    Some(c)
}

#[derive(Debug, Default)]
struct Stats {
    first_day: Option<String>,
    last_day: Option<String>,
    days: i64,
    apps: i64,
}

/// Open read-only with a short busy timeout (1.x may be writing) and run the cheap summary queries.
fn read_stats(db_path: &Path) -> Result<Stats> {
    let c = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .with_context(|| format!("open {}", db_path.display()))?;
    c.busy_timeout(Duration::from_millis(500))?;
    stats(&c)
}

fn stats(c: &Connection) -> Result<Stats> {
    let (first_day, last_day, days) = c.query_row(
        "SELECT MIN(substr(Date,1,10)), MAX(substr(Date,1,10)), COUNT(DISTINCT substr(Date,1,10)) FROM DailyLogModels WHERE Time > 0",
        [],
        |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?)),
    )?;
    let apps = c.query_row("SELECT COUNT(*) FROM AppModels", [], |r| r.get::<_, i64>(0))?;
    Ok(Stats { first_day, last_day, days, apps })
}

/// Folders that may hold 1.x: autostart task, running `Tai.exe`, then a shallow folder scan.
pub fn discover_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(d) = query_task().and_then(|t| t.dir()) {
        out.push(d);
    }
    out.extend(running_dirs());
    out.extend(scan_folders(Duration::from_millis(400)));
    out
}

/// Folders of running `Tai.exe` processes.
fn running_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        crate::win::processes_named("Tai.exe")
            .into_iter()
            .filter_map(|(_, p)| Path::new(&p).parent().map(Path::to_path_buf))
            .collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Folder names never worth descending into.
const SKIP_DIRS: &[&str] = &[
    "windows", "$recycle.bin", "system volume information", "programdata", "recovery", "node_modules", ".git",
    "msocache", "perflogs", "$windows.~bt", "$windows.~ws", "$winreagent", "config.msi",
];

/// Shallow scan of the usual places a portable 1.x was unpacked to. User folders and `%LOCALAPPDATA%\Programs`
/// are checked down to their grandchildren (`Downloads\Tai\Tai1.5.0.6`), program files folders and drive roots
/// down to their children. Junctions / symlinks are never followed. Stops at `budget`.
pub fn scan_folders(budget: Duration) -> Vec<PathBuf> {
    let deadline = Instant::now() + budget;
    let mut bases: Vec<(PathBuf, u32)> = Vec::new();
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
    if let Some(home) = env("USERPROFILE") {
        for sub in ["Downloads", "Desktop", "Documents"] {
            bases.push((home.join(sub), 2));
        }
    }
    if let Some(p) = env("LOCALAPPDATA") {
        bases.push((p.join("Programs"), 2));
    }
    for k in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = env(k) {
            bases.push((p, 1));
        }
    }
    #[cfg(windows)]
    for d in crate::win::fixed_drives() {
        bases.push((PathBuf::from(d), 1));
    }
    let mut out = Vec::new();
    for (base, depth) in bases {
        walk(&base, depth, deadline, &mut out);
    }
    out
}

fn walk(dir: &Path, depth: u32, deadline: Instant, out: &mut Vec<PathBuf>) {
    if Instant::now() > deadline {
        return;
    }
    if looks_like_legacy(dir) {
        out.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        // DirEntry::file_type comes from the directory listing (no extra stat); junctions report as symlinks.
        let Ok(ft) = e.file_type() else { continue };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_lowercase();
        if SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        walk(&e.path(), depth - 1, deadline, out);
        if Instant::now() > deadline {
            return;
        }
    }
}

/// `Tai.exe` + `Data/data.db`, and not a 2.0 install (1.x is a .NET Framework app: `Tai.exe.config` / `Core.dll`).
fn looks_like_legacy(dir: &Path) -> bool {
    dir.join("Tai.exe").is_file()
        && (dir.join("Tai.exe.config").is_file() || dir.join("Core.dll").is_file())
        && dir.join("Data").join("data.db").is_file()
}

// ------------------------------------------------------------------ scheduled task

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> Option<std::process::Output> {
    let mut cmd = std::process::Command::new("schtasks");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.output().ok()
}

/// The 1.x autostart task, read-only (`schtasks /query /xml`). None when it does not exist.
pub fn query_task() -> Option<TaskInfo> {
    if !cfg!(windows) {
        return None;
    }
    let out = schtasks(&["/query", "/tn", TASK_NAME, "/xml"])?;
    if !out.status.success() {
        return None;
    }
    parse_task_xml(&decode_output(&out.stdout))
}

/// Disable the 1.x autostart task. False when it failed (typically: no admin rights for a "highest" task).
pub fn disable_autostart() -> bool {
    match schtasks(&["/change", "/tn", TASK_NAME, "/disable"]) {
        Some(o) if o.status.success() => true,
        Some(o) => {
            log::warn!("schtasks /disable failed: {}", decode_output(&o.stderr).trim());
            false
        }
        None => false,
    }
}

/// Console tool output: UTF-16 (BOM or NUL-interleaved), else UTF-8, else the OEM code page.
pub fn decode_output(b: &[u8]) -> String {
    let utf16 = |b: &[u8], le: bool| {
        let w: Vec<u16> =
            b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&w)
    };
    if let Some(rest) = b.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = b.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    if b.len() >= 4 && b[1] == 0 && b[3] == 0 && b[0] != 0 {
        return utf16(b, true);
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        #[cfg(windows)]
        Err(_) => crate::win::decode_oem(b),
        #[cfg(not(windows))]
        Err(_) => String::from_utf8_lossy(b).into_owned(),
    }
}

/// `<Exec><Command>` / `<WorkingDirectory>` and `<Settings><Enabled>` of a task XML.
pub fn parse_task_xml(xml: &str) -> Option<TaskInfo> {
    let exec = between(xml, "<Exec>", "</Exec>").unwrap_or(xml);
    let command = xml_text(exec, "Command")?;
    let working_dir = xml_text(exec, "WorkingDirectory");
    let enabled = between(xml, "<Settings>", "</Settings>")
        .and_then(|s| xml_text(s, "Enabled"))
        .map(|v| !v.trim().eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    Some(TaskInfo { command, working_dir, enabled })
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let i = s.find(open)? + open.len();
    let j = s[i..].find(close)? + i;
    Some(&s[i..j])
}

fn xml_text(s: &str, tag: &str) -> Option<String> {
    let v = between(s, &format!("<{tag}>"), &format!("</{tag}>"))?;
    let v = v.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    let v = v.trim().to_string();
    (!v.is_empty()).then_some(v)
}

// ------------------------------------------------------------------ import

/// Result of [`import_data`].
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub days: i64,
    pub apps: i64,
    pub first_day: Option<String>,
    pub last_day: Option<String>,
    pub icons_copied: usize,
    /// Backup of 2.0's database made before the import (None when it was empty).
    pub backup: Option<String>,
}

/// Why [`import_data`] failed, and what state 2.0's database is left in. The inner error is for the log.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// Failed before 2.0's content was touched.
    #[error("import failed, database unchanged: {0:#}")]
    Unchanged(anyhow::Error),
    /// The content was replaced, then put back from the backup (or emptied again when 2.0 was empty).
    #[error("import failed, previous content restored: {0:#}")]
    Restored(anyhow::Error),
    /// The content was replaced and putting it back failed too: the database is in an unknown state.
    #[error("import failed and restoring failed too ({restore:#}): {error:#}")]
    RestoreFailed { error: anyhow::Error, restore: anyhow::Error, backup: Option<String> },
}

/// Import the database and files of the 1.x folder `src_dir` into 2.0's `root` (whose database is `db`).
/// The caller stops the tracker first. Backs up a non-empty 2.0 database to
/// `Data/backup/data-before-import-<stamp>.db`, replaces the live content in place, copies missing `AppIcons` /
/// `WebFavicons` files (never overwriting) and `data.db.version`. Any failure after the content was replaced
/// restores 2.0's content; the error variant tells which state the database is in.
pub fn import_data(db: &Db, root: &Path, src_dir: &Path) -> Result<ImportReport, ImportError> {
    let src_db = src_dir.join("Data").join("data.db");
    if !src_db.is_file() {
        return Err(ImportError::Unchanged(anyhow::anyhow!("no Data/data.db in {}", src_dir.display())));
    }
    // Open and validate the source before anything is touched.
    let source = crate::db::open_tai_source(&src_db).map_err(ImportError::Unchanged)?;
    let backup = (|| -> Result<Option<PathBuf>> {
        if !db.has_rows()? {
            return Ok(None);
        }
        let p = backup_path(root);
        db.backup_to(&p)?;
        Ok(Some(p))
    })()
    .map_err(ImportError::Unchanged)?;
    let s = match db.replace_from_conn(&source).and_then(|()| stats(&db.conn())) {
        Ok(s) => s,
        Err(e) => {
            return Err(match restore(db, backup.as_deref()) {
                Ok(()) => ImportError::Restored(e),
                Err(re) => ImportError::RestoreFailed { error: e, restore: re, backup: backup.map(|p| display_path(&p)) },
            });
        }
    };
    let mut icons_copied = 0;
    for sub in ["AppIcons", "WebFavicons"] {
        icons_copied += copy_missing(&src_dir.join(sub), &root.join(sub));
    }
    let ver = root.join("Data").join("data.db.version");
    if !ver.exists() {
        let _ = std::fs::copy(src_dir.join("Data").join("data.db.version"), &ver);
    }
    Ok(ImportReport {
        days: s.days,
        apps: s.apps,
        first_day: s.first_day,
        last_day: s.last_day,
        icons_copied,
        backup: backup.map(|p| display_path(&p)),
    })
}

/// Put back the content saved by [`import_data`] (`None` = 2.0 was empty).
pub fn restore(db: &Db, backup: Option<&Path>) -> Result<()> {
    match backup {
        Some(p) => db.replace_from(p),
        None => db.replace_with_empty(),
    }
}

fn backup_path(root: &Path) -> PathBuf {
    let dir = root.join("Data").join("backup");
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut p = dir.join(format!("data-before-import-{stamp}.db"));
    let mut n = 1;
    while p.exists() {
        n += 1;
        p = dir.join(format!("data-before-import-{stamp}-{n}.db"));
    }
    p
}

/// Copy the files of `src` (recursively) that do not exist in `dst`. Returns the number copied; errors are logged.
fn copy_missing(src: &Path, dst: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(src) else { return 0 };
    let mut n = 0;
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let to = dst.join(e.file_name());
        if ft.is_dir() && !ft.is_symlink() {
            n += copy_missing(&e.path(), &to);
        } else if ft.is_file() && !to.exists() {
            if let Err(err) = std::fs::create_dir_all(dst).and_then(|_| std::fs::copy(e.path(), &to)) {
                log::warn!("copy {}: {err}", e.path().display());
            } else {
                n += 1;
            }
        }
    }
    n
}

/// The 1.x settings, keeping 2.0's own autostart choice. Read-only: a missing or unreadable file gives None
/// (unlike [`Config::load`], which would write defaults into the 1.x folder).
pub fn merged_config(src_dir: &Path, current: &Config) -> Option<Config> {
    let text = std::fs::read_to_string(src_dir.join("Data").join("AppConfig.json")).ok()?;
    let mut c: Config = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("legacy AppConfig.json unreadable ({e}); keeping 2.0 settings");
            return None;
        }
    };
    c.general.is_startatboot = current.general.is_startatboot;
    // 1.x has no log level: keep 2.0's (the running logger uses it, and the diagnostics must agree with the file).
    c.general.log_level = current.general.log_level.clone();
    Some(c)
}

// ------------------------------------------------------------------ marker / status

/// `Data/legacy-import.json`: `{"state":"imported"|"dismissed", "from", "at"}`.
pub fn write_marker(root: &Path, state: &str, from: Option<&str>) -> Result<()> {
    let p = root.join("Data").join(MARKER_FILE);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let v = serde_json::json!({
        "state": state,
        "from": from,
        "at": chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    });
    std::fs::write(&p, serde_json::to_string_pretty(&v)?).with_context(|| format!("write {}", p.display()))
}

pub fn marker_state(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("Data").join(MARKER_FILE)).ok()?;
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get("state")?.as_str().map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyStatus {
    /// "imported" / "dismissed", or None when the user never decided.
    pub state: Option<String>,
    /// 2.0 has no app records older than 7 days (a new install).
    pub fresh: bool,
    /// 2.0 has any records at all (an import replaces them).
    pub has_rows: bool,
}

pub fn status(db: &Db, root: &Path) -> Result<LegacyStatus> {
    let cut = (chrono::Local::now().date_naive() - chrono::Duration::days(7)).format("%Y-%m-%d").to_string();
    let old: bool = db.conn().query_row(
        "SELECT EXISTS(SELECT 1 FROM DailyLogModels WHERE Date < ?1 AND Time > 0)",
        [&cut],
        |r| r.get(0),
    )?;
    Ok(LegacyStatus { state: marker_state(root), fresh: !old, has_rows: db.has_rows()? })
}

// ------------------------------------------------------------------ paths

/// Comparison key: canonical, without the `\\?\` prefix and trailing separators, lower case (Windows paths are
/// case-insensitive).
pub fn path_key(p: &Path) -> String {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    display_path(&c).trim_end_matches(['\\', '/']).to_lowercase()
}

/// Path for display: canonical form without the verbatim `\\?\` prefix (UNC paths keep `\\server`).
pub fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small 1.x-style folder: `Tai.exe`, `Tai.exe.config`, `Data/data.db` with 3 days / 2 apps, icons, config.
    fn legacy_folder(dir: &Path) {
        std::fs::create_dir_all(dir.join("Data")).unwrap();
        std::fs::create_dir_all(dir.join("AppIcons")).unwrap();
        std::fs::create_dir_all(dir.join("WebFavicons")).unwrap();
        std::fs::write(dir.join("Tai.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("Tai.exe.config"), b"<configuration/>").unwrap();
        std::fs::write(dir.join("AppIcons").join("a.png"), b"new-a").unwrap();
        std::fs::write(dir.join("AppIcons").join("b.png"), b"new-b").unwrap();
        std::fs::write(dir.join("WebFavicons").join("s.ico"), b"ico").unwrap();
        std::fs::write(dir.join("Data").join("data.db.version"), b"1.5.0.6").unwrap();
        std::fs::write(
            dir.join("Data").join("AppConfig.json"),
            "\u{feff}{\"General\":{\"IsStartatboot\":true,\"Theme\":1},\"Behavior\":{\"IgnoreProcessList\":[\"steam\"]}}",
        )
        .unwrap();
        // The C# schema exactly (no 2.0 indexes, AppModels without the late Alias column).
        let c = Connection::open(dir.join("Data").join("data.db")).unwrap();
        c.execute_batch(
            r#"
            CREATE TABLE "AppModels" ([ID] INTEGER PRIMARY KEY,[Name] nvarchar NULL DEFAULT '',[Description] nvarchar NULL DEFAULT '',[File] nvarchar NULL DEFAULT '',[CategoryID] int NULL DEFAULT 0,[IconFile] nvarchar NULL DEFAULT '',[TotalTime] int NULL DEFAULT 0);
            CREATE TABLE "DailyLogModels" ([ID] INTEGER PRIMARY KEY,[Date] datetime NULL DEFAULT '',[Time] int NULL DEFAULT 0,[AppModelID] int NULL DEFAULT 0);
            CREATE TABLE "HoursLogModels" ([ID] INTEGER PRIMARY KEY,[DataTime] datetime NULL DEFAULT '',[Time] int NULL DEFAULT 0,[AppModelID] int NULL DEFAULT 0);
            INSERT INTO AppModels (ID, Name, IconFile) VALUES (1, 'old1', 'C:\x\Tai1.5.0.6\AppIcons\a.png'), (2, 'old2', '');
            INSERT INTO DailyLogModels (Date, Time, AppModelID) VALUES
              ('2024-05-24 00:00:00', 60, 1), ('2024-05-25 00:00:00', 30, 2), ('2024-05-25 00:00:00', 10, 1),
              ('2024-06-01 00:00:00', 5, 1), ('2024-07-01 00:00:00', 0, 1);
            "#,
        )
        .unwrap();
    }

    /// Record time for `process` (creating the app row first).
    fn rec(db: &Db, process: &str, secs: i64, at: chrono::NaiveDateTime) {
        db.ensure_app(process, "", "", "").unwrap();
        assert!(db.record_app_duration(process, secs, at).unwrap());
    }

    fn rows(db: &Db, table: &str) -> i64 {
        db.conn().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn inspects_candidate_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Tai1.5.0.6");
        legacy_folder(&dir);
        let env = Env { running: vec![path_key(&dir)], task: None };
        let c = inspect(&dir, &env).unwrap();
        assert_eq!(c.first_day.as_deref(), Some("2024-05-24"));
        assert_eq!(c.last_day.as_deref(), Some("2024-06-01"));
        assert_eq!((c.days, c.apps), (3, 2));
        assert!(c.has_icons && c.has_favicons && c.has_config && c.running && !c.autostart);
        assert!(c.db_bytes > 0 && c.error.is_none());
        assert!(looks_like_legacy(&dir));

        // the task points here (trailing separator, other case) -> autostart; a disabled task does not count
        let task = |enabled| TaskInfo {
            command: format!("\"{}\"", dir.join("Tai.exe").display()),
            working_dir: Some(format!("{}\\", dir.display()).to_uppercase()),
            enabled,
        };
        assert!(inspect(&dir, &Env { running: vec![], task: Some(task(true)) }).unwrap().autostart);
        assert!(!inspect(&dir, &Env { running: vec![], task: Some(task(false)) }).unwrap().autostart);

        // picking the Data folder resolves to the 1.x folder; an empty folder is no candidate
        assert_eq!(path_key(&resolve_dir(&dir.join("Data")).unwrap()), path_key(&dir));
        assert!(inspect(tmp.path(), &Env::default()).is_none());
        assert!(inspect_picked(&dir, &dir).is_none(), "2.0's own root is never a candidate");

        // unreadable database: still listed, with an error
        let bad = tmp.path().join("bad");
        std::fs::create_dir_all(bad.join("Data")).unwrap();
        std::fs::write(bad.join("Data").join("data.db"), vec![7u8; 4096]).unwrap();
        let c = inspect(&bad, &Env::default()).unwrap();
        assert!(c.error.is_some() && c.days == 0);
    }

    #[test]
    fn env_dirs_override_discovery() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        legacy_folder(&a);
        legacy_folder(&b);
        let own = tmp.path().join("own");
        std::fs::create_dir_all(&own).unwrap();
        // b is listed twice and once as the own root's sibling; `own` has no data
        std::env::set_var(DIRS_ENV, format!("{};{};{}; ;{}", a.display(), b.display(), b.display(), own.display()));
        let list = scan(&own, true);
        std::env::remove_var(DIRS_ENV);
        assert_eq!(list.len(), 2);
        assert!(scan(&own, true).is_empty(), "sandbox without the override finds nothing");
    }

    #[test]
    fn import_replaces_in_place_and_copies_missing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("old");
        legacy_folder(&src);
        let root = tmp.path().join("new");
        std::fs::create_dir_all(root.join("AppIcons")).unwrap();
        std::fs::write(root.join("AppIcons").join("a.png"), b"mine").unwrap();
        let db = Db::open(&root.join("Data").join("data.db")).unwrap();
        rec(&db, "mine", 100, crate::db::parse_dt("2026-12-01 10:00:00").unwrap());
        *db.site_days.lock() = Some((0, 0, Default::default()));
        let (gen0, epoch0) = (db.web_gen.load(std::sync::atomic::Ordering::Relaxed), db.cache_key().1);

        let rep = import_data(&db, &root, &src).unwrap();
        assert_eq!((rep.days, rep.apps), (3, 2));
        assert_eq!(rep.icons_copied, 2, "b.png + s.ico; a.png already existed");
        assert_eq!(std::fs::read(root.join("AppIcons").join("a.png")).unwrap(), b"mine");
        assert_eq!(std::fs::read(root.join("Data").join("data.db.version")).unwrap(), b"1.5.0.6");
        let backup = PathBuf::from(rep.backup.unwrap());
        assert!(backup.file_name().unwrap().to_string_lossy().starts_with("data-before-import-"));

        // 1.x rows visible on the same connection; late column, missing tables and 2.0 indexes are back
        assert_eq!(rows(&db, "AppModels"), 2);
        assert_eq!(rows(&db, "DailyLogModels"), 5);
        assert_eq!(rows(&db, "WebBrowseLogModels"), 0);
        let c = db.conn();
        let idx: i64 = c
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_daily_date_cover'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(idx, 1);
        c.query_row("SELECT Alias FROM AppModels WHERE ID=1", [], |r| r.get::<_, Option<String>>(0)).unwrap();
        drop(c);
        assert!(db.site_days.lock().is_none());
        assert!(db.web_gen.load(std::sync::atomic::Ordering::Relaxed) > gen0);
        assert!(db.cache_key().1 > epoch0);
        // still a working database: tracking writes go on
        rec(&db, "after", 5, crate::db::parse_dt("2026-12-02 10:00:00").unwrap());
        assert_eq!(rows(&db, "AppModels"), 3);
        // the source folder was not modified (still no 2.0 index in it)
        let s = Connection::open_with_flags(src.join("Data").join("data.db"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let n: i64 = s.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='index'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);

        // restoring the backup brings the 2.0 content back
        restore(&db, Some(&backup)).unwrap();
        let name: String = db.conn().query_row("SELECT Name FROM AppModels", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "mine");
    }

    #[test]
    fn failed_import_restores_previous_content() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("old");
        legacy_folder(&src);
        // Grow the daily table over many pages, then corrupt pages past the schema page: the copy succeeds, the
        // integrity check of the result fails.
        let p = src.join("Data").join("data.db");
        {
            let c = Connection::open(&p).unwrap();
            c.execute_batch("PRAGMA page_size=1024; VACUUM;").unwrap();
            let tx = c.unchecked_transaction().unwrap();
            for i in 0..3000 {
                tx.execute("INSERT INTO DailyLogModels (Date, Time, AppModelID) VALUES ('2024-08-01 00:00:00', ?1, 1)", [i]).unwrap();
            }
            tx.commit().unwrap();
        }
        let mut bytes = std::fs::read(&p).unwrap();
        let page = 1024;
        assert!(bytes.len() > page * 20);
        for b in &mut bytes[page * 6..page * 14] {
            *b = 0xA5;
        }
        std::fs::write(&p, bytes).unwrap();

        let root = tmp.path().join("new");
        let db = Db::open(&root.join("Data").join("data.db")).unwrap();
        rec(&db, "mine", 100, crate::db::parse_dt("2026-12-01 10:00:00").unwrap());
        assert!(matches!(import_data(&db, &root, &src), Err(ImportError::Restored(_))));
        let name: String = db.conn().query_row("SELECT Name FROM AppModels", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "mine");
        assert_eq!(rows(&db, "DailyLogModels"), 1);

        // an empty 2.0 is put back to empty
        let root2 = tmp.path().join("new2");
        let db2 = Db::open(&root2.join("Data").join("data.db")).unwrap();
        assert!(matches!(import_data(&db2, &root2, &src), Err(ImportError::Restored(_))));
        assert!(!db2.has_rows().unwrap());
        assert!(!root2.join("Data").join("backup").exists(), "no backup of an empty database");

        // not a database at all: refused before anything changes
        std::fs::write(&p, vec![1u8; 2048]).unwrap();
        assert!(matches!(import_data(&db, &root, &src), Err(ImportError::Unchanged(_))));
        // no database file: refused up front
        std::fs::remove_file(&p).unwrap();
        assert!(matches!(import_data(&db, &root, &src), Err(ImportError::Unchanged(_))));
        assert_eq!(rows(&db, "AppModels"), 1);
    }

    #[test]
    fn parses_task_xml_in_any_encoding() {
        let xml = r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Tai开机自启服务</Description><URI>\Tai task</URI></RegistrationInfo>
  <Settings>
    <IdleSettings><Duration>PT10M</Duration></IdleSettings>
    <Enabled>false</Enabled>
  </Settings>
  <Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
  <Actions Context="Author">
    <Exec>
      <Command>C:\Users\me\下载\Tai &amp; co\Tai.exe</Command>
      <Arguments>--selfStart</Arguments>
      <WorkingDirectory>C:\Users\me\下载\Tai &amp; co\</WorkingDirectory>
    </Exec>
  </Actions>
</Task>"#;
        let want = TaskInfo {
            command: r"C:\Users\me\下载\Tai & co\Tai.exe".into(),
            working_dir: Some(r"C:\Users\me\下载\Tai & co\".into()),
            enabled: false,
        };
        // UTF-16 LE with BOM (schtasks to a file), UTF-16 LE without BOM, UTF-8 (console code page 65001)
        let mut le: Vec<u8> = vec![0xFF, 0xFE];
        le.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        let le_nobom: Vec<u8> = xml.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut be: Vec<u8> = vec![0xFE, 0xFF];
        be.extend(xml.encode_utf16().flat_map(u16::to_be_bytes));
        for bytes in [le, le_nobom, be, xml.as_bytes().to_vec()] {
            assert_eq!(parse_task_xml(&decode_output(&bytes)).as_ref(), Some(&want));
        }
        assert_eq!(want.dir().unwrap(), PathBuf::from(r"C:\Users\me\下载\Tai & co"));
        // enabled by default, no Exec = None
        let on = parse_task_xml("<Task><Exec><Command>\"D:\\T\\Tai.exe\"</Command></Exec></Task>").unwrap();
        assert!(on.enabled);
        assert_eq!(on.dir().unwrap(), PathBuf::from(r"D:\T"));
        assert!(parse_task_xml("<Task><Settings/></Task>").is_none());
    }

    #[test]
    fn config_marker_and_status() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("old");
        legacy_folder(&src);
        let before = std::fs::read(src.join("Data").join("AppConfig.json")).unwrap();
        let mut cur = Config::default();
        cur.general.log_level = "debug".into();
        let c = merged_config(&src, &cur).unwrap();
        assert!(!c.general.is_startatboot, "2.0's autostart choice is kept");
        assert_eq!(c.general.log_level, "debug", "2.0's log level is kept");
        assert_eq!(c.general.theme, 1);
        assert_eq!(c.behavior.ignore_process_list, vec!["steam"]);
        assert!(merged_config(tmp.path(), &cur).is_none());
        std::fs::write(src.join("Data").join("AppConfig.json"), "{bad").unwrap();
        assert!(merged_config(&src, &cur).is_none());
        assert!(!src.join("Data").join("AppConfig.json.bad").exists(), "the 1.x folder is never written");
        assert_ne!(before.len(), 0);

        let root = tmp.path().join("new");
        let db = Db::open(&root.join("Data").join("data.db")).unwrap();
        assert_eq!(marker_state(&root), None);
        let st = status(&db, &root).unwrap();
        assert!(st.fresh && !st.has_rows);
        rec(&db, "x", 60, chrono::Local::now().naive_local() - chrono::Duration::days(1));
        let st = status(&db, &root).unwrap();
        assert!(st.fresh, "records of the last week still count as fresh");
        assert!(st.has_rows, "but they would be replaced");
        rec(&db, "x", 60, chrono::Local::now().naive_local() - chrono::Duration::days(30));
        assert!(!status(&db, &root).unwrap().fresh);
        write_marker(&root, "dismissed", None).unwrap();
        assert_eq!(status(&db, &root).unwrap().state.as_deref(), Some("dismissed"));
        write_marker(&root, "imported", Some(r"C:\x")).unwrap();
        assert_eq!(marker_state(&root).as_deref(), Some("imported"));
    }

    #[test]
    fn display_and_key_paths() {
        assert_eq!(display_path(Path::new(r"\\?\C:\a\b")), r"C:\a\b");
        assert_eq!(display_path(Path::new(r"\\?\UNC\srv\share\x")), r"\\srv\share\x");
        let tmp = tempfile::tempdir().unwrap();
        let k = path_key(tmp.path());
        assert_eq!(path_key(&tmp.path().join(".")), k);
        assert!(!k.starts_with(r"\\?\") && k == k.to_lowercase());
    }

    /// Timing of the folder walk on this machine (stats only, never opens a database). `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn folder_scan_is_fast() {
        let t = Instant::now();
        let found = scan_folders(Duration::from_millis(400));
        eprintln!("scan_folders: {:?} in {:?}", found, t.elapsed());
        assert!(t.elapsed() < Duration::from_millis(600));
    }
}
