//! Background time (#386, #258): how long the apps the user picked ran, or played sound, without being the app in front.
//!
//! It has a table of its own (`BackgroundLogModels`) and is never part of a total: several apps can have it at once, and
//! it goes on while nobody is at the computer. One app never has both kinds of time for the same second.
//!
//! [`Looks`] turns single looks at the computer into runs, [`Clock`] turns runs into time. Neither asks Windows, so both
//! are tested here; [`Watch`] does the looking, on threads of its own: an audio driver that hangs must not stop the
//! tracker.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, NaiveDateTime};
use parking_lot::Mutex;

use crate::app_names::{Names, Who};
use crate::config::BackgroundApp;
use crate::db::Db;
use crate::filter::{process_key, Filter};
use crate::models::App;
use crate::session::State;
use crate::store::{date_end, date_start, BACKGROUND, HOUR_CAP};
use crate::usage_days::{usage_in, usage_sql};
use crate::tracker::Shared;

/// When an app has background time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum When {
    /// While it runs.
    Run,
    /// While it plays sound.
    Sound,
}

impl When {
    /// None for what a later version may have written: such an app is not timed.
    pub fn of(app: &BackgroundApp) -> Option<Self> {
        match app.when.as_str() {
            "run" => Some(When::Run),
            "sound" => Some(When::Sound),
            _ => None,
        }
    }

    fn every(self) -> Duration {
        Duration::from_secs(if self == When::Run { 10 } else { 2 })
    }

    /// Two looks that saw an app belong together when they are at most this many seconds apart. For sound that is the
    /// pause between two songs.
    fn bridge(self) -> i64 {
        if self == When::Run { 25 } else { 10 }
    }
}

/// An app that every look has seen from `since` to `until`. What comes after `until` is not known yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    /// As the program calls itself, not the app its time goes to.
    pub process: String,
    /// Empty when the program cannot be opened.
    pub exe_path: String,
    pub since: NaiveDateTime,
    pub until: NaiveDateTime,
}

/// The runs that the looks of one kind have found, by [`process_key`].
#[derive(Debug)]
pub(crate) struct Looks {
    when: When,
    runs: HashMap<String, Run>,
}

impl Looks {
    pub fn new(when: When) -> Self {
        Self { when, runs: HashMap::new() }
    }

    /// One look: `(process, path)` of the programs it saw.
    pub fn add(&mut self, now: NaiveDateTime, seen: Vec<(String, String)>) {
        let mut here = HashSet::new();
        for (process, exe_path) in seen {
            let key = process_key(&process);
            if !here.insert(key.clone()) {
                continue;
            }
            match self.runs.get_mut(&key) {
                Some(r) if now >= r.until && (now - r.until).num_seconds() <= self.when.bridge() => r.until = now,
                _ => drop(self.runs.insert(key, Run { process, exe_path, since: now, until: now })),
            }
        }
        // A program that is gone has ended. Sound can come back: until then its run stays as it was, and grows no more.
        let (when, bridge) = (self.when, self.when.bridge());
        self.runs.retain(|key, r| here.contains(key) || (when == When::Sound && now >= r.until && (now - r.until).num_seconds() <= bridge));
    }
}

/// The name under which an app is timed: of the app its time goes to.
pub(crate) fn app_name(names: &Names, process: &str) -> String {
    match names.who(process) {
        Who::App(id) => names.of(id).unwrap_or(process).to_string(),
        Who::Name(n) => n,
    }
}

/// A run of an app the user picked, for [`Clock`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Active {
    /// See [`app_name`].
    pub app: String,
    pub since: NaiveDateTime,
    pub until: NaiveDateTime,
}

/// What the engine says after a tick.
#[derive(Debug, Clone)]
pub(crate) struct Front {
    pub state: State,
    /// The app that has the time in front now, see [`app_name`].
    pub app: Option<String>,
    /// The same **before** the tick, and from when on its time was not given out ([`crate::session::Engine::open_from`]):
    /// afterwards nobody knows that any more.
    pub was: Option<(String, NaiveDateTime)>,
    /// [`crate::session::Engine::asleep_since`].
    pub asleep: Option<NaiveDateTime>,
    /// The computer slept before this tick.
    pub gap: bool,
}

/// Background time to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    pub app: String,
    pub start: NaiveDateTime,
    pub seconds: i64,
}

#[derive(Debug)]
struct Open {
    /// Start of its run, which tells it from the next one.
    run: NaiveDateTime,
    /// Not given out yet: from here …
    from: NaiveDateTime,
    /// … to here, the last look that saw it.
    to: NaiveDateTime,
}

/// Given out together with time in front when the last time is this long ago, in seconds: every write makes the open
/// page load again, so background time adds none of its own while somebody is there.
const WITH_FRONT: i64 = 45;
/// Without time in front, after this many seconds.
const ALONE: i64 = 300;

/// Which seconds are background time. Pausing, locking and sleeping stop it, being away does not.
#[derive(Debug)]
pub(crate) struct Clock {
    open: HashMap<String, Open>,
    /// From when on an app that was in front is not any more.
    free: HashMap<String, NaiveDateTime>,
    /// Nothing before this moment counts.
    floor: NaiveDateTime,
    /// Paused or locked at the last tick.
    off: bool,
    last: Option<NaiveDateTime>,
    ready: Vec<Span>,
    given: NaiveDateTime,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            open: HashMap::new(),
            free: HashMap::new(),
            floor: NaiveDateTime::MIN,
            off: false,
            last: None,
            ready: Vec::new(),
            given: NaiveDateTime::MIN,
        }
    }
}

impl Clock {
    /// One tick. `front_written`: it gave time in front. Returns what is to be stored now.
    pub fn tick(&mut self, now: NaiveDateTime, front: &Front, active: &[Active], front_written: bool) -> Vec<Span> {
        let last = self.last.replace(now);
        if front.gap || last.is_some_and(|l| now < l) {
            self.stop(last.unwrap_or(now), now);
        }
        if matches!(front.state, State::Paused | State::Locked | State::Error) {
            self.stop(now, now);
            self.off = true;
            return self.give(now);
        }
        if std::mem::take(&mut self.off) {
            self.floor = now;
        }

        let ready = &mut self.ready;
        self.open.retain(|app, o| {
            let run = active.iter().find(|a| a.app == *app && a.since == o.run);
            if let Some(a) = run {
                o.to = o.to.max(a.until.min(now));
            }
            let goes_on = run.is_some() && front.app.as_ref() != Some(app);
            if !goes_on {
                put(ready, app, o);
            }
            goes_on
        });

        if let Some((app, from)) = front.was.as_ref().filter(|w| front.app.as_ref() != Some(&w.0)) {
            // Away: the time without input was taken off the time in front, down to what is stored already.
            let free = front.asleep.filter(|_| front.state == State::Away).map_or(now, |t| t.max(*from));
            self.free.insert(app.clone(), free);
        }
        for a in active.iter().filter(|a| front.app.as_ref() != Some(&a.app)) {
            let (floor, free) = (self.floor, self.free.get(&a.app).copied());
            self.open.entry(a.app.clone()).or_insert_with(|| {
                let from = a.since.max(floor).max(free.unwrap_or(floor));
                Open { run: a.since, from, to: from.max(a.until.min(now)) }
            });
        }

        let waited = now.signed_duration_since(self.given).num_seconds();
        if !(0..ALONE).contains(&waited) || (front_written && waited >= WITH_FRONT) {
            self.give(now)
        } else {
            Vec::new()
        }
    }

    /// The tracker ends, or starts over after errors: everything that is left.
    pub fn finish(&mut self, now: NaiveDateTime) -> Vec<Span> {
        self.stop(now, now);
        self.give(now)
    }

    /// An app has background time now.
    pub fn counts(&self) -> bool {
        !self.open.is_empty()
    }

    /// Nothing between `end` and `again` counts.
    fn stop(&mut self, end: NaiveDateTime, again: NaiveDateTime) {
        for (app, mut o) in self.open.drain() {
            o.to = o.to.min(end);
            put(&mut self.ready, &app, &o);
        }
        self.free.clear();
        self.floor = again;
    }

    fn give(&mut self, now: NaiveDateTime) -> Vec<Span> {
        for (app, o) in &mut self.open {
            put(&mut self.ready, app, o);
            o.from = o.from.max(o.to);
        }
        self.given = now;
        std::mem::take(&mut self.ready)
    }
}

fn put(ready: &mut Vec<Span>, app: &str, o: &Open) {
    let seconds = (o.to - o.from).num_seconds();
    if seconds > 0 {
        ready.push(Span { app: app.to_string(), start: o.from, seconds });
    }
}

/// The background time of one app on one day, for the list of the page.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackDay {
    /// `yyyy-MM-dd`
    pub day: String,
    pub id: i64,
    pub seconds: i64,
}

/// The apps of a [`BackDay`] list come along: one that was never in front is in no other list.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackDays {
    pub days: Vec<BackDay>,
    pub apps: Vec<App>,
    /// Which of them the ignore list matches.
    pub ignored: Vec<i64>,
}

/// Less than this on a day is not listed: a chat app plays a sound now and then.
const LISTED: i64 = 60;

impl Db {
    /// Background time per app and day in `[start, end]`, last day first, most time first.
    pub fn background_days(&self, start: NaiveDate, end: NaiveDate, filter: &Filter) -> anyhow::Result<BackDays> {
        let c = self.conn();
        let mut s = c.prepare(&format!(
            "SELECT substr(DataTime,1,10) d, AppModelID, SUM(t) FROM
               (SELECT {} DataTime, AppModelID, MIN(SUM(COALESCE(Time,0)), {HOUR_CAP}) t FROM {BACKGROUND}
                WHERE {} GROUP BY AppModelID, {BACKGROUND}.DataTime)
             GROUP BY d, AppModelID HAVING SUM(t) >= {LISTED} ORDER BY d DESC, 3 DESC, 2",
            usage_sql("DataTime"),
            usage_in("DataTime")
        ))?;
        let days = s
            .query_map([date_start(start), date_end(end)], |r| Ok(BackDay { day: r.get(0)?, id: r.get(1)?, seconds: r.get(2)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(s);
        drop(c);
        let ids: HashSet<i64> = days.iter().map(|d| d.id).collect();
        let apps: Vec<App> = if ids.is_empty() { vec![] } else { self.all_apps()?.into_iter().filter(|a| ids.contains(&a.id)).collect() };
        let known: HashSet<i64> = apps.iter().map(|a| a.id).collect();
        let ignored = apps.iter().filter(|a| filter.is_app_ignored(&a.name, &a.file)).map(|a| a.id).collect();
        Ok(BackDays { days: days.into_iter().filter(|d| known.contains(&d.id)).collect(), apps, ignored })
    }
}

// ------------------------------------------------------------------ looking

/// What the tracker and one looking thread share.
struct Slot {
    /// [`process_key`]s to look for.
    wanted: Mutex<HashSet<String>>,
    looks: Mutex<Looks>,
    /// The end of the last look.
    beat: Mutex<Instant>,
    stop: AtomicBool,
}

struct Looker {
    slot: Arc<Slot>,
    thread: JoinHandle<()>,
}

impl Drop for Looker {
    fn drop(&mut self) {
        // Not joined: a call into an audio driver can hang, and nobody may wait for it.
        self.slot.stop.store(true, Ordering::SeqCst);
    }
}

/// A look takes milliseconds. After this long without one the thread is given up.
const HANGS: Duration = Duration::from_secs(60);
/// A thread that failed is not started again before: one that hangs is left behind each time.
const START_AGAIN: Duration = Duration::from_secs(600);

/// Looks for the picked apps while there are any, one thread per kind.
#[derive(Default)]
pub(crate) struct Watch {
    lookers: HashMap<When, Looker>,
    failed: HashMap<When, Instant>,
}

impl Watch {
    /// The picked apps that run or play, each once. `stopped`: paused or locked, nobody looks then. Fast, called every
    /// second by the tracker.
    pub fn runs(&mut self, shared: &Shared, stopped: bool) -> Vec<(String, Run)> {
        let picked = shared.active.read().behavior.background_apps.clone();
        if stopped || picked.is_empty() {
            self.lookers.clear();
            return Vec::new();
        }
        let names = shared.db.names();
        let mut found = Vec::new();
        let mut done = HashSet::new();
        for when in [When::Run, When::Sound] {
            // app -> what its programs are called
            let mut apps: Vec<(String, HashSet<String>)> = Vec::new();
            for p in picked.iter().filter(|p| When::of(p) == Some(when) && !p.process.is_empty()) {
                let app = app_name(&names, &p.process);
                if done.insert(app.clone()) {
                    let mut all = HashSet::from([process_key(&p.process), process_key(&app)]);
                    if let Who::App(id) = names.who(&p.process) {
                        all.extend(names.aliases.iter().filter(|a| a.1 == id).map(|a| process_key(&a.0)));
                    }
                    apps.push((app, all));
                }
            }
            if apps.is_empty() {
                self.lookers.remove(&when);
                continue;
            }
            let wanted = apps.iter().flat_map(|a| a.1.iter().cloned()).collect();
            let Some(slot) = self.slot(when, wanted) else { continue };
            let looks = slot.looks.lock();
            for (app, all) in apps {
                // Of several programs of one app the one that has run the longest.
                if let Some(r) = all.iter().filter_map(|n| looks.runs.get(n)).min_by_key(|r| r.since) {
                    found.push((app, r.clone()));
                }
            }
        }
        found.retain(|(app, r)| {
            let to = shared.db.leads_to(&r.process);
            let to = to.as_ref().map(|(name, path)| (name.as_str(), path.as_str()));
            let filter = shared.filter.read();
            filter.counts(&r.process, &r.exe_path, to) && !filter.is_app_ignored(app, "")
        });
        found
    }

    /// The thread of this kind, started when there is none. None after it failed.
    fn slot(&mut self, when: When, wanted: HashSet<String>) -> Option<Arc<Slot>> {
        if let Some(l) = self.lookers.get(&when) {
            let hangs = l.slot.beat.lock().elapsed() > HANGS;
            if !hangs && !l.thread.is_finished() {
                *l.slot.wanted.lock() = wanted;
                return Some(l.slot.clone());
            }
            log::error!("background time ({when:?}): the look {}", if hangs { "hangs" } else { "ended" });
            self.lookers.remove(&when);
            self.failed.insert(when, Instant::now());
        }
        if self.failed.get(&when).is_some_and(|t| t.elapsed() < START_AGAIN) {
            return None;
        }
        let slot = Arc::new(Slot {
            wanted: Mutex::new(wanted),
            looks: Mutex::new(Looks::new(when)),
            beat: Mutex::new(Instant::now()),
            stop: AtomicBool::new(false),
        });
        let mine = slot.clone();
        match std::thread::Builder::new().name(format!("tai-back-{when:?}").to_lowercase()).spawn(move || look_loop(when, &mine)) {
            Ok(thread) => {
                self.lookers.insert(when, Looker { slot: slot.clone(), thread });
                Some(slot)
            }
            Err(e) => {
                log::error!("background time ({when:?}): {e}");
                self.failed.insert(when, Instant::now());
                None
            }
        }
    }
}

/// Never touches the database: an import replaces it and waits for the tracker thread only.
fn look_loop(when: When, slot: &Slot) {
    let mut eye = Eye::new();
    while !slot.stop.load(Ordering::SeqCst) {
        let wanted = slot.wanted.lock().clone();
        let seen = eye.look(when, &wanted);
        let n = Local::now().naive_local();
        slot.looks.lock().add(n - chrono::Duration::nanoseconds(n.and_utc().timestamp_subsec_nanos() as i64), seen);
        *slot.beat.lock() = Instant::now();
        let next = Instant::now() + when.every();
        while Instant::now() < next && !slot.stop.load(Ordering::SeqCst) {
            // A newly picked app is looked for at once.
            if *slot.wanted.lock() != wanted {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[cfg(windows)]
struct Eye {
    audio: crate::win::AudioSessions,
}

#[cfg(windows)]
impl Eye {
    fn new() -> Self {
        crate::win::com_init();
        Self { audio: crate::win::AudioSessions::new() }
    }

    fn look(&mut self, when: When, wanted: &HashSet<String>) -> Vec<(String, String)> {
        match when {
            When::Run => crate::win::running_in_session(|name| wanted.contains(&process_key(name))),
            When::Sound => {
                let playing = self.audio.playing().into_iter().filter_map(crate::win::process_identity);
                playing.filter(|p| wanted.contains(&process_key(&p.0))).collect()
            }
        }
    }
}

#[cfg(target_os = "macos")]
struct Eye {
    audio: crate::macos::AudioSessions,
}

#[cfg(target_os = "macos")]
impl Eye {
    fn new() -> Self {
        Self { audio: crate::macos::AudioSessions::new() }
    }

    fn look(&mut self, when: When, wanted: &HashSet<String>) -> Vec<(String, String)> {
        match when {
            When::Run => crate::macos::running_in_session(|name| wanted.contains(&process_key(name))),
            When::Sound => {
                let playing = self.audio.playing().into_iter().filter_map(crate::macos::process_identity);
                playing.filter(|p| wanted.contains(&process_key(&p.0))).collect()
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
struct Eye;

#[cfg(not(any(windows, target_os = "macos")))]
impl Eye {
    fn new() -> Self {
        Self
    }

    fn look(&mut self, _: When, _: &HashSet<String>) -> Vec<(String, String)> {
        Vec::new()
    }
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod tests;
