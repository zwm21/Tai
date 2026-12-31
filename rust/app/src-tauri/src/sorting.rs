//! Sorting by the category library: 整理未分类, the switch for new apps and websites, and taking it back
//! (`tai_core::sorter`, `tai_core::sort_log`). Also 让 AI 判断 with the key of the user (`tai_core::ai_run`).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;
use serde_json::json;
use tai_core::ai_run::{self, Known, News, Wrong};
use tai_core::config::{Config, Sorting};
use tai_core::decide::{self, AiError, AiStatus, Provider};
use tai_core::extend::Model;
use tai_core::filter::Filter;
use tai_core::overview::{self, CatNames};
use tai_core::resort::{self, Changes, Resolved, ResortError, ResortPlan, Resorted};
use tai_core::sort_log::{BatchKind, ItemKind, SortBatch, Undone};
use tai_core::sort_news::ItemHint;
use tai_core::sorter::{self, Choice, Idea, Pick, SetOption, SortHint, SortPlan, Sorted, SortedBy};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::diagnostics::ipc_err;
use crate::err::coded;
use crate::AppState;

type R<T> = Result<T, String>;

/// The page reads the categories and everything that depends on them again.
fn changed(app: &AppHandle) {
    let _ = app.emit(crate::CHANGED_EVENT, ());
    let _ = app.emit("tai://updated", ());
}

/// Change the settings of the sorting. `save_config` leaves them alone.
fn update(st: &AppState, change: impl FnOnce(&mut Sorting)) -> anyhow::Result<Sorting> {
    let _w = st.config_write.lock();
    let old = st.shared.config.read().clone();
    let mut new = old.sorting.clone();
    change(&mut new);
    if new != old.sorting {
        let config = Config { sorting: new.clone(), ..old.clone() };
        config.save(&st.config_path)?;
        let diff = config.switch_diff(&old);
        if !diff.is_empty() {
            log::info!("settings saved: {}", diff.join(", "));
        }
        st.shared.set_config(config);
    }
    Ok(new)
}

/// `work` changes the database and then the settings that go with it.
fn with_settings<T, E>(st: &AppState, cmd: &str, work: impl FnOnce(&mut Config) -> Result<T, E>) -> Result<T, E> {
    let _w = st.config_write.lock();
    let old = st.shared.config.read().clone();
    let mut config = old.clone();
    let before = CatNames::of(&st.shared.db);
    let done = work(&mut config)?;
    overview::categories_renamed(&mut config.overview, &before, &CatNames::of(&st.shared.db));
    if config != old {
        // The database is changed: the settings must follow, for now at least.
        if let Err(e) = config.save(&st.config_path) {
            log::error!("{cmd}: save config: {e:#}");
        }
        st.shared.set_config(config);
    }
    Ok(done)
}

fn keep(s: &mut Sorting, choice: Choice) {
    (s.set, s.own, s.count_sites) = (choice.set, choice.own, choice.count_sites);
}

/// What new apps and websites are sorted by, else what the lists would begin with.
fn last(st: &AppState) -> Choice {
    let s = st.shared.config.read().sorting.clone();
    s.for_new().unwrap_or_else(|| sorter::last_choice(&s))
}

#[tauri::command(async)]
pub fn sort_options() -> Vec<SetOption> {
    sorter::options()
}

/// Product name and company of a program, from its file.
fn about() -> impl Fn(&str) -> (String, String) {
    #[cfg(windows)]
    {
        // A share that does not answer would hold up the list.
        let disks = tai_core::win::fixed_drives();
        move |path: &str| {
            if !path.get(..3).is_some_and(|p| disks.iter().any(|d| d.eq_ignore_ascii_case(p))) {
                return Default::default();
            }
            let a = tai_core::win::file_about(path);
            (a.product, a.company)
        }
    }
    #[cfg(target_os = "macos")]
    {
        move |path: &str| {
            if !path.starts_with('/') || path.starts_with("/Volumes/") || path.starts_with("/net/") {
                return Default::default();
            }
            let a = tai_core::macos::file_about(path);
            (a.product, a.company)
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        move |_: &str| Default::default()
    }
}

/// What the user ignores. One of its own: that of the recording is not held while files are read.
fn filter(st: &AppState) -> Filter {
    let behavior = st.shared.config.read().behavior.clone();
    Filter::new(&behavior)
}

/// What 整理未分类 would do. Writes nothing.
#[tauri::command(async)]
pub fn sort_plan(st: State<AppState>, choice: Choice) -> R<SortPlan> {
    st.shared.db.sort_plan(&choice, &filter(&st), about()).map_err(ipc_err("sort_plan"))
}

/// What the library knows of the items without a category, for the category page.
#[tauri::command(async)]
pub fn sort_hints(st: State<AppState>) -> R<Vec<SortHint>> {
    st.shared.db.sort_hints(&last(&st)).map_err(ipc_err("sort_hints"))
}

#[tauri::command(async)]
pub fn sort_apply(app: AppHandle, st: State<AppState>, choice: Choice, picks: Vec<Pick>, ideas: Vec<Idea>) -> R<Sorted> {
    let Some(_one) = crate::legacy::Importing::begin() else { return Err(coded("sort_apply", "busy", json!({}))) };
    let done = st.shared.db.sort_apply(&choice, &picks, &ideas).map_err(ipc_err("sort_apply"))?;
    // Sorted already: only what is proposed the next time depends on it.
    if let Err(e) = update(&st, |s| keep(s, choice)) {
        log::warn!("sort_apply: save settings: {e:#}");
    }
    changed(&app);
    Ok(done)
}

/// The switch for new apps and websites. `choice`: None = as chosen last.
#[tauri::command(async)]
pub fn set_sorting(st: State<AppState>, enabled: bool, choice: Option<Choice>) -> R<Sorting> {
    update(&st, |s| {
        s.is_enabled = enabled;
        if let Some(c) = choice {
            keep(s, c);
        }
    })
    .map_err(ipc_err("set_sorting"))
}

/// A notification for what the switch has sorted, or none.
#[tauri::command(async)]
pub fn set_sort_notice(st: State<AppState>, on: bool) -> R<Sorting> {
    update(&st, |s| s.is_silent = !on).map_err(ipc_err("set_sort_notice"))
}

/// What the lists show about an app or website under the pointer.
#[tauri::command(async)]
pub fn item_hint(st: State<AppState>, kind: ItemKind, id: i64) -> R<ItemHint> {
    st.shared.db.item_hint(kind, id).map_err(ipc_err("item_hint"))
}

/// The list of 重新整理全部 that is open. What the user changes and confirms is about this one.
static RESORT: Mutex<Option<ResortPlan>> = Mutex::new(None);
/// How many were asked for. One that takes longer than the next one must not take its place.
static RESORTS: AtomicU64 = AtomicU64::new(0);

/// What 重新整理全部 would do, or 换成系统分类 (`fresh`). Writes nothing.
#[tauri::command(async)]
pub fn resort_plan(st: State<AppState>, choice: Choice, fresh: bool) -> R<ResortPlan> {
    let mine = RESORTS.fetch_add(1, Ordering::SeqCst) + 1;
    let reminders = st.shared.config.read().reminders.clone();
    let plan = st.shared.db.resort_plan(&choice, fresh, &reminders, about()).map_err(ipc_err("resort_plan"))?;
    let mut open = RESORT.lock();
    if mine == RESORTS.load(Ordering::SeqCst) {
        *open = Some(plan.clone());
    }
    Ok(plan)
}

/// What comes out with the changes of the user. Writes nothing. `plan`: its id; None = there is a newer one.
#[tauri::command(async)]
pub fn resort_preview(plan: u64, changes: Changes) -> Option<Resolved> {
    RESORT.lock().as_ref().filter(|p| p.id == plan).map(|p| resort::resolve(p, &changes))
}

/// The list is closed.
#[tauri::command]
pub fn resort_close(plan: u64) {
    RESORT.lock().take_if(|p| p.id == plan);
}

/// Do it, after a copy of the database.
#[tauri::command(async)]
pub fn resort_apply(app: AppHandle, st: State<AppState>, plan: u64, changes: Changes) -> R<Resorted> {
    const CMD: &str = "resort_apply";
    let Some(_one) = crate::legacy::Importing::begin() else { return Err(coded(CMD, "busy", json!({}))) };
    // A backup in between would keep half of it.
    let _no_backup = st.backup.hold();
    let changed_since = || coded(CMD, "resortChanged", json!({}));
    let Some(plan) = RESORT.lock().clone().filter(|p| p.id == plan) else { return Err(changed_since()) };
    let shared = &st.shared;
    let done = with_settings(&st, CMD, |config| resort::resort_with_backup(&shared.db, &shared.data_dir, &plan, &changes, config));
    let done = done.map_err(|e| match e {
        ResortError::Changed => changed_since(),
        ResortError::NoSpace { need } => coded(CMD, "diskFull", json!({ "size": crate::backup::size_text(need) })),
        ResortError::Failed(x) => {
            log::error!("{CMD}: {x:#}");
            coded(CMD, "resortFailed", json!({}))
        }
    })?;
    *RESORT.lock() = None;
    crate::tray::refresh_tooltip(&app);
    changed(&app);
    Ok(done)
}

/// The runs that can be taken back, newest first.
#[tauri::command(async)]
pub fn sort_batches(st: State<AppState>) -> R<Vec<SortBatch>> {
    st.shared.db.sort_batches().map_err(ipc_err("sort_batches"))
}

/// Take a run back. After that of the new apps and websites the switch is off.
#[tauri::command(async)]
pub fn sort_undo(app: AppHandle, st: State<AppState>, batch: i64) -> R<Undone> {
    let Some(_one) = crate::legacy::Importing::begin() else { return Err(coded("sort_undo", "busy", json!({}))) };
    let db = &st.shared.db;
    let kind = db.sort_batches().map_err(ipc_err("sort_undo"))?.into_iter().find(|b| b.id == batch).map(|b| b.kind);
    // First: a new app would be sorted again right away.
    if kind == Some(BatchKind::Auto) {
        update(&st, |s| s.is_enabled = false).map_err(ipc_err("sort_undo"))?;
    }
    // A category with a reminder stays. 重新整理全部 has changed reminders too: they go back with it.
    let done = with_settings(&st, "sort_undo", |config| db.undo_sort(batch, config)).map_err(ipc_err("sort_undo"))?;
    changed(&app);
    Ok(done)
}

/// Why Tai has put an app or website into its category; None when the user has.
#[tauri::command(async)]
pub fn sorted_by(st: State<AppState>, kind: ItemKind, id: i64) -> R<Option<SortedBy>> {
    st.shared.db.sorted_by(kind, id).map_err(ipc_err("sorted_by"))
}

// ------------------------------------------------------------------ 让 AI 判断

/// What a run does and finds, [`Told`].
const AI_EVENT: &str = "tai://ai";

#[derive(Clone, serde::Serialize)]
struct Told {
    run: u32,
    #[serde(flatten)]
    news: News,
}

/// The run that is under way: there is one at a time.
static RUN: Mutex<Option<(u32, Arc<AtomicBool>)>> = Mutex::new(None);

fn ai_err(cmd: &'static str) -> impl FnOnce(AiError) -> String {
    move |e| {
        let args = if let AiError::Failed(status) = e { json!({ "status": status }) } else { json!({}) };
        coded(cmd, e.code(), args)
    }
}

/// Which services have a key. Never the key.
#[tauri::command(async)]
pub fn ai_status(st: State<AppState>) -> AiStatus {
    decide::status(&st.shared.data_dir)
}

/// Try the key with one small question, and keep it when it works. `switch`: decide with this service from now on.
#[tauri::command(async)]
pub fn ai_save_key(st: State<AppState>, provider: Provider, key: String, switch: bool) -> R<AiStatus> {
    decide::check(provider, &key).map_err(ai_err("ai_save_key"))?;
    decide::save_key(&st.shared.data_dir, provider, &key, switch).map_err(ipc_err("ai_save_key"))?;
    Ok(decide::status(&st.shared.data_dir))
}

/// The user's own service (`chat.rs`): tried with one small question, and kept when it works. `key`: "" = the one that is kept for
/// this address, or none.
#[tauri::command]
pub async fn ai_save_own(app: AppHandle, url: String, model: String, key: String, switch: bool) -> R<AiStatus> {
    const CMD: &str = "ai_save_own";
    // It can load the model first.
    let work = move || {
        let root = &app.state::<AppState>().shared.data_dir;
        let key = decide::own_key(root, &url, &key).map_err(ai_err(CMD))?;
        let own = decide::check_own(&url, &model, &key).map_err(ai_err(CMD))?;
        decide::save_own(root, own, &key, switch).map_err(ipc_err(CMD))?;
        Ok(decide::status(root))
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(ipc_err(CMD))?
}

/// The models of the service at this address.
#[tauri::command]
pub async fn ai_own_models(app: AppHandle, url: String, key: String) -> R<Vec<String>> {
    const CMD: &str = "ai_own_models";
    let work = move || {
        let key = decide::own_key(&app.state::<AppState>().shared.data_dir, &url, &key).map_err(ai_err(CMD))?;
        decide::own_models(&url, &key).map_err(ai_err(CMD))
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(ipc_err(CMD))?
}

#[tauri::command(async)]
pub fn ai_remove_key(st: State<AppState>, provider: Provider) -> R<AiStatus> {
    decide::remove_key(&st.shared.data_dir, provider).map_err(ipc_err("ai_remove_key"))?;
    Ok(decide::status(&st.shared.data_dir))
}

/// Use another service that has a key.
#[tauri::command(async)]
pub fn ai_use(st: State<AppState>, provider: Provider) -> R<AiStatus> {
    decide::set_provider(&st.shared.data_dir, provider).map_err(ipc_err("ai_use"))?;
    Ok(decide::status(&st.shared.data_dir))
}

/// What was found out about programs and websites since Tai was started.
static KNOWN: LazyLock<Known> = LazyLock::new(Default::default);

/// Find a category for everything without one that the library is not sure of (`tai_core::ai_run`). Writes nothing: the
/// answers go to the list of 整理未分类 as [`AI_EVENT`]. Ends when all are there, or with what went wrong. `run`: a number of
/// the page. `answered`: not again. `ideas`: new categories of a run before, to choose from too; `thought`: this one goes on
/// with it and needs no others. `model` is remembered.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_sort(app: AppHandle, run: u32, choice: Choice, answered: Vec<(ItemKind, i64)>, ideas: Vec<Idea>, thought: bool, model: Model) -> R<()> {
    // It takes minutes: not on a thread the other commands need.
    let work = move || sort_now(&app, run, &choice, &answered, &ideas, thought, model.known());
    tauri::async_runtime::spawn_blocking(work).await.map_err(ipc_err("ai_sort"))?
}

fn sort_now(app: &AppHandle, run: u32, choice: &Choice, answered: &[(ItemKind, i64)], ideas: &[Idea], thought: bool, model: Model) -> R<()> {
    const CMD: &str = "ai_sort";
    let st = app.state::<AppState>();
    let stop = begin(run);
    if let Err(e) = decide::save_model(&st.shared.data_dir, &model) {
        log::warn!("{CMD}: remember the model: {e:#}");
    }
    let db = &st.shared.db;
    let mut q = db.sort_questions(choice, answered, &filter(&st), about()).map_err(ipc_err(CMD))?;
    q.add(ideas);
    let shares = db.category_shares().map_err(ipc_err(CMD))?;
    let dress = |new: Vec<Idea>| db.dress_ideas(choice, ideas, new);
    let done = ai_run::run(&st.shared.data_dir, &model, q, thought, &shares, &KNOWN, &stop, &about(), &dress, &|news| {
        let _ = app.emit(AI_EVENT, Told { run, news });
    });
    RUN.lock().take_if(|r| r.0 == run);
    done.map_err(|Wrong { error, writer }| {
        let status = if let AiError::Failed(status) = error { status } else { 0 };
        // There is no choice of a model for the decisions, but of the user's own service.
        let fixed = !writer && decide::status(&st.shared.data_dir).provider != Provider::Custom;
        let code = if error == AiError::Model && fixed { "aiNoModel" } else { error.code() };
        coded(CMD, code, json!({ "status": status, "writer": writer }))
    })
}

/// Ends the run of before.
fn begin(run: u32) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some((_, old)) = RUN.lock().replace((run, stop.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    stop
}

#[tauri::command]
pub fn ai_stop(run: u32) {
    if let Some((_, stop)) = RUN.lock().as_ref().filter(|r| r.0 == run) {
        stop.store(true, Ordering::Relaxed);
    }
}
