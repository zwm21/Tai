//! Sorting by the category library: 整理未分类, the switch for new apps and websites, and taking it back
//! (`tai_core::sorter`, `tai_core::sort_log`).

use parking_lot::Mutex;
use serde_json::json;
use tai_core::config::{Config, Sorting};
use tai_core::resort::{self, Changes, Resolved, ResortError, ResortPlan, Resorted};
use tai_core::sort_log::{BatchKind, ItemKind, SortBatch, Undone};
use tai_core::sorter::{self, Choice, Options, Pick, SortHint, SortPlan, Sorted, SortedBy};
use tauri::{AppHandle, Emitter, State};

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
    let done = work(&mut config)?;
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

/// What the user has chosen last.
fn last(st: &AppState) -> Choice {
    let s = st.shared.config.read().sorting.clone();
    Choice { set: s.set, own: s.own, count_sites: s.count_sites }
}

#[tauri::command(async)]
pub fn sort_options() -> Options {
    sorter::options()
}

/// Product name and company of a program, from its file.
fn about() -> impl Fn(&str) -> (String, String) {
    // A share that does not answer would hold up the list.
    let disks = tai_core::win::fixed_drives();
    move |path| {
        if !path.get(..3).is_some_and(|p| disks.iter().any(|d| d.eq_ignore_ascii_case(p))) {
            return Default::default();
        }
        let a = tai_core::win::file_about(path);
        (a.product, a.company)
    }
}

/// What 整理未分类 would do. Writes nothing.
#[tauri::command(async)]
pub fn sort_plan(st: State<AppState>, choice: Choice) -> R<SortPlan> {
    st.shared.db.sort_plan(&choice, about()).map_err(ipc_err("sort_plan"))
}

/// What the library knows of the items without a category, for the category page.
#[tauri::command(async)]
pub fn sort_hints(st: State<AppState>) -> R<Vec<SortHint>> {
    st.shared.db.sort_hints(&last(&st)).map_err(ipc_err("sort_hints"))
}

#[tauri::command(async)]
pub fn sort_apply(app: AppHandle, st: State<AppState>, choice: Choice, picks: Vec<Pick>) -> R<Sorted> {
    let Some(_one) = crate::legacy::Importing::begin() else { return Err(coded("sort_apply", "busy", json!({}))) };
    let done = st.shared.db.sort_apply(&choice, &picks).map_err(ipc_err("sort_apply"))?;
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

/// The list of 重新整理全部 that is open. What the user changes and confirms is about this one.
static RESORT: Mutex<Option<ResortPlan>> = Mutex::new(None);

/// What 重新整理全部 would do. Writes nothing.
#[tauri::command(async)]
pub fn resort_plan(st: State<AppState>, choice: Choice) -> R<ResortPlan> {
    let reminders = st.shared.config.read().reminders.clone();
    let plan = st.shared.db.resort_plan(&choice, &reminders, about()).map_err(ipc_err("resort_plan"))?;
    *RESORT.lock() = Some(plan.clone());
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
