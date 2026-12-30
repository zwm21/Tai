//! 下载并更新: gets the new version in the background and puts it in place, see `tai_core::update_get`. The dialog
//! (`UpdateDialog.vue`) shows the [`Job`]. An installed Tai starts the setup and quits; a portable one replaces its
//! program and restarts. Scoop does it itself.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::json;
use tai_core::errcode;
use tai_core::update::{fetch_latest, is_newer, Asset, Installing, Release, Source, State, Update, TEST};
use tai_core::update_get::{self as get, GetError, SETUP_STARTED};
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, Manager};

use crate::err::coded;
use crate::legacy::Importing;
use crate::update::{change, current, state_path, UPDATE_EVENT};
use crate::{is_sandbox, AppState};

/// Payload: the [`Job`], null = none.
const JOB_EVENT: &str = "tai://update-job";
/// The setup, or the new program, has to show within this time that it runs; antivirus programs look at it first.
const SETUP_WAIT: Duration = Duration::from_secs(30);
/// Tai with this argument only ends, without an error: can this program be started here?
pub const PROBE_ARG: &str = "--probe";

/// The way this copy of Tai gets a new version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Setup,
    Portable,
    /// `scoop update`: the dialog shows the command.
    Scoop,
    /// Not clear, or a test instance: only the download page.
    Page,
}

fn exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

fn how(app: &AppHandle) -> How {
    // A sandbox must not touch what is installed. The build that tests updating may replace its own program.
    if tauri::is_dev() || (is_sandbox() && !TEST) {
        return How::Page;
    }
    let Some(dir) = exe().and_then(|e| e.parent().map(Path::to_path_buf)) else { return How::Page };
    if get::is_scoop(&dir) {
        return How::Scoop;
    }
    match tauri::utils::platform::bundle_type() {
        // A copy of an installed program is neither.
        Some(BundleType::Nsis) if get::is_installed(&app.package_info().name, &dir) => How::Setup,
        None if get::can_unpack() => How::Portable,
        _ => How::Page,
    }
}

/// An [`Update`] with the way to get it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    #[serde(flatten)]
    update: Update,
    how: How,
    /// Bytes to download; 0 when Tai does not do it.
    size: u64,
}

pub fn news(app: &AppHandle, update: Update) -> News {
    let how = how(app);
    let size = match how {
        How::Setup => update.release.setup_size,
        How::Portable => update.release.zip_size,
        _ => 0,
    };
    // A release without the file for this copy.
    let how = if size == 0 && how != How::Scoop { How::Page } else { how };
    News { update, how, size }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Downloading,
    Ready,
    Installing,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    version: String,
    phase: Phase,
    done: u64,
    total: u64,
    /// Why it failed, an error code like those of the commands.
    error: Option<String>,
}

struct Running {
    job: Job,
    cancel: Arc<AtomicBool>,
    /// The checked file, from [`Phase::Ready`] on.
    file: Option<(PathBuf, Asset)>,
}

static JOB: Mutex<Option<Running>> = Mutex::new(None);

/// Change the job and tell the page; nothing when there is none.
fn step(app: &AppHandle, f: impl FnOnce(&mut Running)) {
    let mut job = JOB.lock();
    if let Some(r) = job.as_mut() {
        f(r);
        let _ = app.emit(JOB_EVENT, &r.job);
    }
}

fn drop_job(app: &AppHandle) {
    *JOB.lock() = None;
    let _ = app.emit(JOB_EVENT, None::<Job>);
}

fn failed(app: &AppHandle, code: &'static str, args: serde_json::Value, why: &str) {
    log::warn!("update: {code}: {why}");
    step(app, |r| {
        r.job.phase = Phase::Failed;
        r.job.error = Some(errcode::json(code, args));
        r.file = None;
    });
}

fn root(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().shared.data_dir.clone()
}

/// A download or its installation goes on, or waits for the user.
pub fn is_busy() -> bool {
    JOB.lock().as_ref().is_some_and(|r| r.job.phase != Phase::Failed)
}

/// What is going on, for a page that was loaded again.
#[tauri::command]
pub fn update_job() -> Option<Job> {
    JOB.lock().as_ref().map(|r| r.job.clone())
}

/// 下载并更新: start to download. Nothing when that goes on already.
#[tauri::command]
pub fn update_start(app: AppHandle) -> Result<(), String> {
    const CMD: &str = "update_start";
    let how = how(&app);
    if !matches!(how, How::Setup | How::Portable) {
        return Err(coded(CMD, "updateInstall", json!({})));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut job = JOB.lock();
        if job.as_ref().is_some_and(|r| r.job.phase != Phase::Failed) {
            return Ok(());
        }
        let latest = State::load(&state_path(&app)).latest.unwrap_or_default();
        let total = if how == How::Setup { latest.setup_size } else { latest.zip_size };
        let new = Job { version: latest.version, phase: Phase::Downloading, done: 0, total, error: None };
        let _ = app.emit(JOB_EVENT, &new);
        *job = Some(Running { job: new, cancel: cancel.clone(), file: None });
    }
    let h = app.clone();
    let spawned = std::thread::Builder::new().name("tai-update-get".into()).spawn(move || match download(&h, how, &cancel) {
        Ok(()) => {}
        // Whatever ended it, the user did not want it any more.
        Err(e) if matches!(e, GetError::Cancelled) || cancel.load(Ordering::Relaxed) => {
            log::info!("update: stopped by the user");
            get::clean_tmp(&root(&h));
            drop_job(&h);
        }
        Err(e) => {
            let (code, args) = match &e {
                GetError::DiskFull { need } => ("diskFull", json!({ "size": crate::backup::size_text(*need) })),
                GetError::Damaged => ("updateDamaged", json!({})),
                GetError::File(e) => (file_code(e), json!({})),
                _ => ("updateDownload", json!({})),
            };
            failed(&h, code, args, &e.to_string());
        }
    });
    if let Err(e) = spawned {
        failed(&app, "updateDownload", json!({}), &e.to_string());
    }
    Ok(())
}

/// What to say about a file or program that cannot be used.
fn file_code(e: &std::io::Error) -> &'static str {
    // ERROR_VIRUS_INFECTED, ERROR_VIRUS_DELETED, ERROR_ACCESS_DISABLED_BY_POLICY, ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION
    if matches!(e.raw_os_error(), Some(225 | 226 | 1260 | 4551)) { "updateBlocked" } else { "updateInstall" }
}

fn download(app: &AppHandle, how: How, cancel: &AtomicBool) -> Result<(), GetError> {
    let source = Source::of_build();
    // Asked again: the file comes from this answer, never from what was kept on the disk.
    let release = fetch_latest(&source).map_err(|e| GetError::Net(tai_core::diag::scrub_urls(&format!("{e:#}"))))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(GetError::Cancelled);
    }
    let now = current(app);
    let asset = if how == How::Setup { release.setup.clone() } else { release.zip.clone() };
    let asset = asset.filter(|_| is_newer(&release.version, &now)).ok_or_else(|| GetError::Net(format!("no file in release {}", release.version)))?;
    log::info!("update: getting {}, {} bytes, running {now}", asset.name, asset.size);
    let state = change(app, |s| {
        s.checked = Some(Local::now().date_naive());
        s.latest = Some(release);
    });
    if let Some(u) = state.newer_than(&now) {
        let _ = app.emit(UPDATE_EVENT, news(app, u));
    }
    let version = state.latest.map(|r| r.version).unwrap_or_default();
    step(app, |r| (r.job.version, r.job.total) = (version, asset.size));

    let root = root(app);
    get::check_space(&root, asset.size, exe().and_then(|e| e.metadata().ok()).map_or(0, |m| m.len()))?;
    get::clean_tmp(&root);
    let mut told = Instant::now();
    let path = get::download(&source, &asset, &get::tmp_dir(&root), cancel, &mut |done| {
        if told.elapsed() >= Duration::from_millis(200) {
            told = Instant::now();
            step(app, |r| r.job.done = done);
        }
    })?;
    log::info!("update: {} is here and checked", asset.name);
    let mut late = false;
    step(app, |r| {
        // 取消 came after the last piece
        late = r.cancel.load(Ordering::Relaxed);
        if !late {
            r.job.phase = Phase::Ready;
            r.job.done = asset.size;
            r.file = Some((path, asset));
        }
    });
    if late { Err(GetError::Cancelled) } else { Ok(()) }
}

/// 取消, and closing the dialog about a failure.
#[tauri::command]
pub fn update_cancel(app: AppHandle) {
    let mut over = false;
    if let Some(r) = JOB.lock().as_ref() {
        r.cancel.store(true, Ordering::Relaxed);
        over = r.job.phase == Phase::Failed;
    }
    if over {
        drop_job(&app);
    }
}

/// Put the downloaded version in place. Tai ends when that works; a failure is told by the job.
#[tauri::command]
pub fn update_install(app: AppHandle) -> Result<(), String> {
    const CMD: &str = "update_install";
    let how = how(&app);
    // A second click, or a button that was left over.
    if JOB.lock().as_ref().is_none_or(|r| r.job.phase != Phase::Ready) {
        return Ok(());
    }
    // An import or a merge would be cut off. A backup can be: the exit stops it.
    let Some(one) = Importing::begin() else { return Err(coded(CMD, "busy", json!({}))) };
    let (mut file, mut version) = (None, String::new());
    step(&app, |r| {
        if r.job.phase == Phase::Ready {
            file = r.file.clone();
            version = r.job.version.clone();
            r.job.phase = Phase::Installing;
        }
    });
    let Some((path, asset)) = file else { return Ok(()) };
    let h = app.clone();
    let spawned = std::thread::Builder::new().name("tai-update-put".into()).spawn(move || {
        let from = current(&h);
        change(&h, |s| s.installing = Some(Installing { from, to: version }));
        let unusable = |e: GetError| (if let GetError::File(e) = &e { file_code(e) } else { "updateDamaged" }, e.to_string());
        let r = get::hold(&path, &asset).map_err(unusable).and_then(|held| {
            if how == How::Portable {
                put_portable(&path, held).map_err(|e| (file_code(&e), e.to_string()))
            } else {
                start_setup(&h, &path, held)
            }
        });
        match r {
            // Until the end of the process: no import begins any more.
            Ok(()) => {
                std::mem::forget(one);
                log::info!("update: closing for the new version");
                if how == How::Portable {
                    h.request_restart();
                } else {
                    crate::commands::quit(h);
                }
            }
            Err((code, why)) => {
                change(&h, |s| s.installing = None);
                failed(&h, code, json!({}), &why);
            }
        }
    });
    if let Err(e) = spawned {
        failed(&app, "updateInstall", json!({}), &e.to_string());
    }
    Ok(())
}

fn put_portable(zip: &Path, held: File) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let new = get::unpack(zip)?;
        drop(held);
        probe(&new)?;
        let exe = exe().ok_or(std::io::ErrorKind::NotFound)?;
        tai_core::win::end_others();
        get::swap(&new, &exe)
    }
    #[cfg(not(windows))]
    {
        let _ = (zip, held);
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// Start the new program once while the old one still runs. What Windows or a virus scanner does not let start must not
/// take its place: nobody would be there to say so.
#[cfg(windows)]
fn probe(exe: &Path) -> std::io::Result<()> {
    let mut p = std::process::Command::new(exe).arg(PROBE_ARG).spawn()?;
    let begun = Instant::now();
    loop {
        match p.try_wait()? {
            Some(s) if s.success() => return Ok(()),
            Some(s) => return Err(std::io::Error::other(format!("the new program does not run: {s}"))),
            None if begun.elapsed() > SETUP_WAIT => {
                let _ = p.kill();
                let _ = p.wait();
                return Err(std::io::Error::other("the new program does not answer"));
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Start the setup and wait until its script runs: a setup that Windows lets start may still be stopped or broken, and
/// then nobody would start Tai again.
fn start_setup(app: &AppHandle, setup: &Path, held: File) -> Result<(), (&'static str, String)> {
    let mark = get::tmp_dir(&root(app)).join(SETUP_STARTED);
    let _ = std::fs::remove_file(&mark);
    // /P only a progress window, /UPDATE keep shortcuts and settings, /R start Tai afterwards
    let mut setup = std::process::Command::new(setup).args(["/P", "/UPDATE", "/R"]).spawn().map_err(|e| (file_code(&e), e.to_string()))?;
    let begun = Instant::now();
    while !mark.exists() {
        if let Ok(Some(status)) = setup.try_wait() {
            return Err(("updateInstall", format!("the setup ended at once: {status}")));
        }
        if begun.elapsed() > SETUP_WAIT {
            let _ = setup.kill();
            return Err(("updateInstall", "the setup does not run".into()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(held);
    #[cfg(windows)]
    tai_core::win::end_others();
    Ok(())
}

/// Tai ends. `scoop update` does nothing while a process of the program runs, also one that answers an AI tool.
pub fn leave_to_scoop() {
    #[cfg(windows)]
    if exe().and_then(|e| e.parent().map(get::is_scoop)).unwrap_or(false) {
        tai_core::win::end_others();
    }
}

// ------------------------------------------------------------------ the next start

/// How the last update went.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    ok: bool,
    /// The version it was about.
    update: News,
}

static OUTCOME: Mutex<Option<Outcome>> = Mutex::new(None);

/// After a start: did Tai come here from an update? Then the window opens, whatever the settings say, as the update
/// began in it.
pub fn finish(app: &AppHandle) -> bool {
    get::clean_tmp(&root(app));
    if State::load(&state_path(app)).installing.is_none() {
        return false;
    }
    let mut last = None;
    let state = change(app, |s| last = s.installing.take());
    let Some(Installing { from, to }) = last else { return false };
    let current = current(app);
    let ok = !is_newer(&to, &current);
    log::info!("update from {from} to {to}: {}", if ok { "done" } else { "not installed" });
    let release = state.latest.filter(|r| r.version == to).unwrap_or_else(|| Release::page_of(&to));
    let update = news(app, Update { release, current, told: true, skipped: false });
    if !ok {
        let job = Job { version: to, phase: Phase::Failed, done: 0, total: update.size, error: Some(errcode::json("updateInstall", json!({}))) };
        *JOB.lock() = Some(Running { job, cancel: Arc::default(), file: None });
    }
    *OUTCOME.lock() = Some(Outcome { ok, update });
    true
}

/// Told once.
#[tauri::command]
pub fn update_outcome() -> Option<Outcome> {
    OUTCOME.lock().take()
}

/// Remove what the update left, some time after the start: the setup that has started this Tai runs a little longer.
pub fn clean(app: &AppHandle) {
    let job = JOB.lock();
    if job.as_ref().is_some_and(|r| r.job.phase != Phase::Failed) {
        return;
    }
    get::clean_tmp(&root(app));
    if let Some(exe) = exe() {
        get::clean_beside(&exe);
    }
}
