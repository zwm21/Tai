//! Writing recorded time, and keeping what could not be written.
//!
//! A write can fail for a while: the disk is full, an I/O error, another program holds the file. The time waits here
//! then and is written later. Kept in memory only: what still waits when Tai exits is lost (and logged).
//!
//! When only some writes fail (a damaged spot in the file), the others go on, and those few are given up after a while.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use anyhow::Result;
use chrono::NaiveDateTime;
use rusqlite::ErrorCode;

use crate::diag::{clip, scrub_urls, Throttle};
use crate::session::{Segment, TitleSpan};
use crate::tracker::Shared;

/// Recorded time on its way to the database.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Write {
    App(Segment),
    /// Time of an app that is linked to the one in front.
    Link { process: String, start: NaiveDateTime, seconds: i64 },
    /// After the time of their apps, which limits them.
    Titles(Vec<TitleSpan>),
    Page { url: String, title: String, start: NaiveDateTime, seconds: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    App,
    Link,
    Titles,
    Page,
}

impl Write {
    fn kind(&self) -> Kind {
        match self {
            Write::App(_) => Kind::App,
            Write::Link { .. } => Kind::Link,
            Write::Titles(_) => Kind::Titles,
            Write::Page { .. } => Kind::Page,
        }
    }

    /// For the log: no title and no full address.
    fn what(&self) -> String {
        match self {
            Write::App(s) => s.process.clone(),
            Write::Link { process, .. } => format!("link {process}"),
            Write::Titles(_) => "window titles".into(),
            Write::Page { url, .. } => format!("web {}", crate::url::domain(url)),
        }
    }

    /// Seconds of use that are lost without it.
    fn seconds(&self) -> i64 {
        match self {
            Write::App(s) => s.seconds,
            Write::Page { seconds, .. } => *seconds,
            Write::Link { .. } | Write::Titles(_) => 0,
        }
    }
}

/// The oldest go first when there are more.
const MAX_WAITING: usize = 5000;
/// Wait after the first, second, … failed try in a row.
const WAIT: [Duration; 3] = [Duration::from_secs(5), Duration::from_secs(30), Duration::from_secs(60)];
/// Failing for this long counts as an error the user should see.
const TELL_AFTER: Duration = Duration::from_secs(60);
/// A failure that goes on is logged again after this long.
const LOG_EVERY: Duration = Duration::from_secs(600);
/// A write that fails this often although others work is given up, after about eight minutes.
const GIVE_UP: u32 = 10;
/// After this many failures of one kind the rest of that kind waits for the next round.
const TRIES: usize = 3;
/// The same for the last try before Tai exits: a dying disk can take long for each.
const LAST_TRIES: usize = 10;

#[derive(Debug)]
struct Waiting {
    write: Write,
    /// How often it failed although the database could be written.
    alone: u32,
    /// Not before.
    next: Option<Instant>,
}

pub(crate) struct Pending {
    queue: VecDeque<Waiting>,
    trouble: Option<Trouble>,
    /// Something new came since the last round.
    fresh: bool,
    /// By [`Kind`]: since when not one of it works although other writes do.
    broken: [Option<Instant>; 4],
    /// Longest time for one round: a tick must not take too long.
    round: Duration,
    log: Throttle,
}

impl Default for Pending {
    fn default() -> Self {
        Self { queue: VecDeque::new(), trouble: None, fresh: false, broken: [None; 4], round: Duration::from_secs(5), log: Throttle::new(LOG_EVERY, 6) }
    }
}

/// Nothing can be written for now.
#[derive(Debug)]
struct Trouble {
    since: Instant,
    tries: usize,
    next: Instant,
    /// The last error was about the whole file, see [`hits_all`].
    all: bool,
    /// When it was logged last; None = not at all, there was too much of it.
    logged: Option<Instant>,
}

fn code(e: &anyhow::Error) -> Option<ErrorCode> {
    e.chain().find_map(|c| c.downcast_ref::<rusqlite::Error>()).and_then(|e| e.sqlite_error_code())
}

/// Whether the same write can work later. Not for errors that are about the data itself.
fn can_wait(e: &anyhow::Error) -> bool {
    code(e).is_some_and(|c| {
        !matches!(
            c,
            ErrorCode::ConstraintViolation
                | ErrorCode::TypeMismatch
                | ErrorCode::TooBig
                | ErrorCode::ParameterOutOfRange
                | ErrorCode::ApiMisuse
                | ErrorCode::NotFound
                | ErrorCode::Unknown
        )
    })
}

/// The error is about the whole file: no other write would do better, and trying can take ten seconds each.
fn hits_all(e: &anyhow::Error) -> bool {
    code(e).is_some_and(|c| {
        matches!(
            c,
            ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::DiskFull
                | ErrorCode::ReadOnly
                | ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied
                | ErrorCode::OutOfMemory
                | ErrorCode::NotADatabase
                | ErrorCode::FileLockingProtocolFailed
        )
    })
}

fn text(e: &anyhow::Error) -> String {
    clip(&scrub_urls(&format!("{e:#}")), 300)
}

impl Pending {
    /// One round: write what is in the queue, oldest first. After a round in which nothing worked nothing is tried until
    /// the wait is over. `now_or_never`: try everything, whatever the waits.
    fn drain(&mut self, now: Instant, now_or_never: bool, mut write: impl FnMut(&Write) -> Result<()>) {
        // Something new can tell at once whether only some writes fail.
        let fresh = std::mem::take(&mut self.fresh);
        if !now_or_never && self.trouble.as_ref().is_some_and(|t| now < t.next && (t.all || !fresh)) {
            return;
        }
        let started = Instant::now();
        let (mut i, mut written, mut all) = (0, 0, false);
        // By place in the queue.
        let mut failed: Vec<(usize, anyhow::Error)> = Vec::new();
        let mut fails = [0; 4];
        let tries = if now_or_never { LAST_TRIES } else { TRIES };
        let mut app_waits = false;
        while i < self.queue.len() && !all {
            let w = &self.queue[i];
            let kind = w.write.kind();
            if !now_or_never && started.elapsed() > self.round {
                break;
            }
            // Window titles are limited by the time of their app: not before that.
            let early = !now_or_never && (w.next.is_some_and(|t| now < t) || kind == Kind::Titles && app_waits);
            if early || fails[kind as usize] >= tries {
                app_waits |= kind == Kind::App;
                i += 1;
                continue;
            }
            // Taken out for the try: a write that panics is lost, not tried again and again.
            let Some(w) = self.queue.remove(i) else { break };
            match write(&w.write) {
                Ok(()) => {
                    written += 1;
                    self.broken[kind as usize] = None;
                }
                Err(e) if can_wait(&e) => {
                    all = hits_all(&e);
                    app_waits |= kind == Kind::App;
                    fails[kind as usize] += 1;
                    self.queue.insert(i, w);
                    failed.push((i, e));
                    i += 1;
                }
                Err(e) => {
                    self.log(now, format!("record {}: {}", w.write.what(), text(&e)));
                }
            }
        }
        if written > 0 {
            if let Some(t) = self.trouble.take().filter(|t| t.logged.is_some()) {
                log::info!("the database can be written again after {} s: {written} record(s) caught up", now.duration_since(t.since).as_secs());
            }
        }
        // Not known to be about these few.
        let unsure = |i: usize| self.queue[i].alone == 0 && self.broken[self.queue[i].write.kind() as usize].is_none();
        if all || written == 0 && (self.trouble.is_some() || failed.iter().any(|(i, _)| unsure(*i))) {
            if let Some((i, e)) = failed.pop() {
                self.failed(now, i, &e, all);
            }
            return;
        }
        // The others work, these do not. From the back, so the places stay right.
        for (i, e) in failed.into_iter().rev() {
            let w = &mut self.queue[i];
            self.broken[w.write.kind() as usize].get_or_insert(now);
            w.next = Some(now + WAIT[(w.alone as usize).min(WAIT.len() - 1)]);
            w.alone += 1;
            let (what, seconds, alone) = (w.write.what(), w.write.seconds(), w.alone);
            if alone >= GIVE_UP {
                self.queue.remove(i);
                self.log(now, format!("record {what}: {}; given up, {seconds} s are lost", text(&e)));
            } else if alone == 1 {
                self.log(now, format!("record {what}: {}; kept, trying again", text(&e)));
            }
        }
    }

    /// Since when recorded time may get lost, all of it or one kind.
    fn failing_since(&self) -> Option<Instant> {
        self.trouble.as_ref().map(|t| t.since).into_iter().chain(self.broken.into_iter().flatten()).min()
    }

    /// False when it was left out: the same line, or many of them, a short time ago.
    fn log(&mut self, now: Instant, line: String) -> bool {
        let Some(n) = self.log.check(&line, now) else { return false };
        log::error!("{line}{}", if n > 0 { format!(" ({n} more like this)") } else { String::new() });
        true
    }

    /// Nothing works for now; `i`: the write that showed it.
    fn failed(&mut self, now: Instant, i: usize, e: &anyhow::Error, all: bool) {
        let n = self.queue.len();
        if self.trouble.is_none() {
            let logged = self.log(now, format!("record {}: {}; kept, trying again", self.queue[i].write.what(), text(e)));
            self.trouble = Some(Trouble { since: now, tries: 0, next: now, all, logged: logged.then_some(now) });
        }
        let Some(t) = &mut self.trouble else { return };
        t.next = now + WAIT[t.tries.min(WAIT.len() - 1)];
        t.tries += 1;
        t.all = all;
        if now.duration_since(t.logged.unwrap_or(t.since)) >= LOG_EVERY {
            t.logged = Some(now);
            log::error!("still cannot write to the database ({} s, {n} record(s) wait): {}", now.duration_since(t.since).as_secs(), text(e));
        }
    }

    fn add(&mut self, writes: Vec<Write>) {
        self.fresh |= !writes.is_empty();
        self.queue.extend(writes.into_iter().map(|write| Waiting { write, alone: 0, next: None }));
        let over = self.queue.len().saturating_sub(MAX_WAITING);
        if over > 0 {
            let lost: i64 = self.queue.drain(..over).map(|w| w.write.seconds()).sum();
            log::error!("too much waits for the database: {over} record(s) dropped, {lost} s");
        }
    }
}

impl Shared {
    /// Write recorded time, after what still waits from before.
    pub(crate) fn write_time(&self, writes: Vec<Write>) {
        self.write_time_at(writes, Instant::now(), false);
    }

    /// Try once more to write what waits, whatever the waits: the tracker ends. What still fails stays.
    pub(crate) fn write_waiting(&self) {
        self.write_time_at(Vec::new(), Instant::now(), true);
    }

    /// Forget what still waits: Tai exits, or the records were replaced.
    pub fn drop_waiting(&self) {
        let left = std::mem::take(&mut *self.pending.lock()).queue;
        *self.failing_since.lock() = None;
        if !left.is_empty() {
            log::error!("{} record(s) could not be written, {} s are lost", left.len(), left.iter().map(|w| w.write.seconds()).sum::<i64>());
        }
    }

    pub(crate) fn write_time_at(&self, writes: Vec<Write>, now: Instant, now_or_never: bool) {
        // Held while writing: the tracker and the extension threads both get here, and the order must stay.
        let mut p = self.pending.lock();
        p.add(writes);
        p.drain(now, now_or_never, |w| self.write_one(w));
        *self.failing_since.lock() = p.failing_since();
    }

    fn write_one(&self, w: &Write) -> Result<()> {
        let db = &self.db;
        match w {
            Write::App(s) => {
                // The app is not known when storing it failed as well.
                if !db.record_app_duration(&s.process, s.seconds, s.start)? && !s.process.is_empty() && s.seconds > 0 {
                    db.ensure_app(&s.process, "", &s.exe_path, "")?;
                    db.record_app_duration(&s.process, s.seconds, s.start)?;
                }
            }
            Write::Link { process, start, seconds } => {
                db.record_link_duration(process, *seconds, *start)?;
            }
            Write::Titles(spans) => db.record_title_spans(spans)?,
            Write::Page { url, title, start, seconds } => db.record_web_duration(url, title, *seconds, *start)?,
        }
        Ok(())
    }

    /// Something still has to be written. False while another thread is at it: a tick must not wait for that.
    pub(crate) fn has_pending(&self) -> bool {
        self.pending.try_lock().is_some_and(|p| !p.queue.is_empty())
    }

    /// Writing has failed for a while: what is recorded now may get lost.
    pub fn writes_failing(&self) -> bool {
        self.writes_failing_at(Instant::now())
    }

    pub(crate) fn writes_failing_at(&self, now: Instant) -> bool {
        self.failing_since.lock().is_some_and(|t| now.duration_since(t) >= TELL_AFTER)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::config::Config;
    use crate::db::Db;
    use crate::diag::testlog::capture;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(&format!("2026-01-05 {s}"), "%Y-%m-%d %H:%M:%S").unwrap()
    }

    fn shared() -> Arc<Shared> {
        Shared::new(Arc::new(Db::open_in_memory().unwrap()), std::env::temp_dir(), Config::default())
    }

    fn app(process: &str, start: &str, seconds: i64) -> Write {
        Write::App(Segment { process: process.into(), exe_path: format!(r"C:\{process}.exe"), start: at(start), seconds })
    }

    fn page(url: &str, start: &str, seconds: i64) -> Write {
        Write::Page { url: url.into(), title: "Secret title".into(), start: at(start), seconds }
    }

    fn read_only(s: &Shared, on: bool) {
        s.db.conn().pragma_update(None, "query_only", on).unwrap();
    }

    fn day(s: &Shared) -> (i64, i64) {
        let d = at("00:00:00").date();
        (s.db.total_seconds(d, d).unwrap(), s.db.web_totals(d, d).unwrap().0)
    }

    #[test]
    fn what_fails_is_written_later_and_once() {
        let s = shared();
        let t0 = Instant::now();
        let after = |secs: u64| t0 + Duration::from_secs(secs);
        s.write_time_at(vec![app("code", "10:00:00", 60)], t0, false);
        assert_eq!(day(&s), (60, 0), "an app nobody stored before is stored now");
        assert!(!s.has_pending());

        read_only(&s, true);
        let logs = capture(|| {
            s.write_time_at(vec![app("code", "10:01:00", 60), page("https://mail.example.com/secret?x=1", "10:01:00", 30)], after(60), false);
            s.write_time_at(vec![app("term", "10:02:00", 60)], after(61), false);
            s.write_time_at(vec![], after(66), false);
        });
        assert_eq!(day(&s), (60, 0));
        assert_eq!(logs.len(), 1, "{logs:?}");
        assert!(logs[0].starts_with("ERROR record code: ") && logs[0].ends_with("kept, trying again"), "{logs:?}");
        assert!(!s.writes_failing_at(after(100)));
        assert!(s.writes_failing_at(after(120)));

        read_only(&s, false);
        let logs = capture(|| s.write_time_at(vec![], after(90), false));
        assert!(logs.is_empty() && s.has_pending(), "the second try failed at 66 s: nothing before 96 s");
        let logs = capture(|| s.write_time_at(vec![], after(96), false));
        assert_eq!(logs, ["INFO the database can be written again after 36 s: 3 record(s) caught up"]);
        assert_eq!(day(&s), (180, 30));
        assert!(!s.has_pending() && !s.writes_failing_at(after(1000)));
        s.write_time_at(vec![], after(200), false);
        assert_eq!(day(&s), (180, 30), "nothing twice");
    }

    #[test]
    fn a_full_disk_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let s = Shared::new(Arc::new(Db::open(&dir.path().join("data.db")).unwrap()), dir.path().into(), Config::default());
        let t0 = Instant::now();
        let limit = |n: i64| s.db.conn().query_row(&format!("PRAGMA max_page_count={n}"), [], |r| r.get::<_, i64>(0)).unwrap();
        let used: i64 = s.db.conn().query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
        limit(used);
        for i in 0..200u64 {
            let url = format!("https://example.com/{i}/{}", "x".repeat(400));
            s.write_time_at(vec![page(&url, "10:00:00", 1)], t0 + Duration::from_secs(i * 60), false);
        }
        assert!(s.has_pending(), "the disk is full");
        assert!(day(&s).1 < 200);
        limit(1_000_000);
        s.write_time_at(vec![], t0 + Duration::from_secs(20_000), false);
        assert_eq!(day(&s).1, 200);
    }

    /// A write the database refuses for its content does not hold up the others.
    #[test]
    fn bad_data_is_dropped() {
        let s = shared();
        s.db.ensure_app("bad", "", "", "").unwrap();
        s.db.conn()
            .execute_batch("CREATE TRIGGER t BEFORE INSERT ON HoursLogModels WHEN NEW.AppModelID=1 BEGIN SELECT RAISE(ABORT, 'no'); END")
            .unwrap();
        let logs = capture(|| s.write_time(vec![app("bad", "10:00:00", 60), app("good", "10:00:00", 60)]));
        assert_eq!(day(&s).0, 60);
        assert!(!s.has_pending());
        assert_eq!(logs.len(), 1, "{logs:?}");
        assert!(logs[0].starts_with("ERROR record bad: no") && !logs[0].contains("kept"), "{logs:?}");
    }

    #[test]
    fn a_write_that_panics_does_not_come_back() {
        let mut p = Pending::default();
        p.add(vec![app("bad", "10:00:00", 60), app("good", "10:00:00", 60)]);
        let mut seen = Vec::new();
        let mut write = |w: &Write| {
            assert_ne!(w.what(), "bad");
            seen.push(w.what());
            Ok(())
        };
        let now = Instant::now();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.drain(now, false, &mut write))).is_err());
        p.drain(now, false, &mut write);
        assert_eq!(seen, ["good"]);
    }

    fn sqlite(code: i32) -> anyhow::Error {
        rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None).into()
    }

    const DAMAGED: i32 = rusqlite::ffi::SQLITE_CORRUPT;

    /// A damaged spot: one write never works, all the others do.
    #[test]
    fn one_write_that_never_works_does_not_hold_up_the_others() {
        let mut p = Pending::default();
        let t0 = Instant::now();
        let mut written = Vec::new();
        let mut tries = 0;
        p.add(vec![page("https://bad.com/", "10:00:00", 30)]);
        let logs = capture(|| {
            for s in 0..1200u64 {
                if s % 60 == 0 {
                    p.add(vec![app("code", "10:00:00", 60), Write::Titles(vec![]), page("https://good.com/", "10:00:00", 60)]);
                }
                p.drain(t0 + Duration::from_secs(s), false, |w| {
                    if w.what() == "web bad.com" {
                        tries += 1;
                        return Err(sqlite(DAMAGED));
                    }
                    written.push((s, w.what()));
                    Ok(())
                });
                assert!(p.trouble.is_none(), "the database works");
            }
        });
        assert_eq!(written.len(), 60);
        assert!(written.iter().all(|(s, _)| s % 60 == 0), "nobody waits: {written:?}");
        assert_eq!(tries, GIVE_UP);
        assert!(p.queue.is_empty());
        assert_eq!(p.failing_since(), None, "other websites are recorded");
        assert_eq!(logs.len(), 2, "{logs:?}");
        assert!(logs[0].starts_with("ERROR record web bad.com: ") && logs[0].ends_with("; kept, trying again"), "{logs:?}");
        assert!(logs[1].ends_with("; given up, 30 s are lost"), "{logs:?}");
    }

    #[test]
    fn nothing_is_given_up_while_nothing_works() {
        for (code, per_round) in [(rusqlite::ffi::SQLITE_IOERR, 2 * TRIES), (rusqlite::ffi::SQLITE_BUSY, 1)] {
            let mut p = Pending::default();
            let t0 = Instant::now();
            for i in 0..10 {
                p.add(vec![app("code", "10:00:00", i), page("https://a.com/", "10:00:00", i)]);
            }
            let mut rounds = Vec::new();
            for s in 0..7200u64 {
                let mut n = 0;
                p.drain(t0 + Duration::from_secs(s), false, |_| {
                    n += 1;
                    Err(sqlite(code))
                });
                if n > 0 {
                    rounds.push(n);
                }
            }
            assert!(rounds.iter().all(|n| *n == per_round), "{rounds:?}");
            assert!((100..150).contains(&rounds.len()), "{}", rounds.len());
            assert!(p.trouble.is_some());
            let mut order = Vec::new();
            p.drain(t0 + Duration::from_secs(9000), false, |w| {
                order.push((w.kind() == Kind::Page, w.seconds()));
                Ok(())
            });
            assert_eq!(order, (0..10).flat_map(|i| [(false, i), (true, i)]).collect::<Vec<_>>(), "all there, in order");
        }
    }

    /// The same, and nothing arrives together: pages that never work must not delay the apps nor fill the log.
    #[test]
    fn apps_do_not_wait_for_pages_that_never_work() {
        let mut p = Pending::default();
        let t0 = Instant::now();
        let mut late = Vec::new();
        let logs = capture(|| {
            for s in 0..7200u64 {
                if s % 60 == 10 {
                    p.add(vec![page(&format!("https://{s}.com/"), "10:00:00", 60)]);
                }
                if s % 60 == 50 {
                    p.add(vec![app("code", "10:00:00", s as i64)]);
                }
                p.drain(t0 + Duration::from_secs(s), false, |w| match w {
                    Write::App(a) => {
                        late.push(s as i64 - a.seconds);
                        Ok(())
                    }
                    _ => Err(sqlite(DAMAGED)),
                });
                assert!(p.trouble.as_ref().is_none_or(|t| s < 60 || now_secs(t0, s, t.since) < 60), "no lasting error at {s}");
            }
        });
        assert_eq!(late, [0; 120]);
        assert!(p.queue.len() <= 12, "{}", p.queue.len());
        assert!(logs.len() <= 12 * 8, "{} lines in two hours", logs.len());
    }

    fn now_secs(t0: Instant, s: u64, since: Instant) -> u64 {
        (t0 + Duration::from_secs(s)).duration_since(since).as_secs()
    }

    /// Titles are limited by the time of their app, so they wait for it.
    #[test]
    fn titles_wait_for_their_app() {
        let mut p = Pending::default();
        let t0 = Instant::now();
        p.add(vec![app("code", "10:00:00", 60), Write::Titles(vec![]), page("https://a.com/", "10:00:00", 1)]);
        let mut works = false;
        let mut seen = Vec::new();
        for s in 0..60 {
            works |= s == 10;
            p.drain(t0 + Duration::from_secs(s), false, |w| {
                if w.kind() == Kind::App && !works {
                    return Err(sqlite(DAMAGED));
                }
                seen.push(w.what());
                Ok(())
            });
        }
        assert_eq!(seen, ["web a.com", "code", "window titles"]);
    }

    /// Catching up is spread over the ticks: one long tick would look like a sleeping computer.
    #[test]
    fn a_round_has_an_end() {
        let mut p = Pending { round: Duration::from_millis(30), ..Default::default() };
        p.add((0..40).map(|_| app("code", "10:00:00", 1)).collect());
        let (now, mut n) = (Instant::now(), 0);
        let mut slow = |_: &Write| {
            n += 1;
            std::thread::sleep(Duration::from_millis(10));
            Ok(())
        };
        p.drain(now, false, &mut slow);
        let left = p.queue.len();
        assert!((20..40).contains(&left), "{left}");
        p.drain(now, true, &mut slow);
        assert_eq!((p.queue.len(), n), (0, 40), "not before the end of Tai");
    }

    /// The table of the websites is damaged in the file itself: the apps are still recorded.
    #[test]
    fn a_damaged_table_costs_only_its_own_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.db");
        let (root, size): (i64, i64) = {
            let db = Db::open(&path).unwrap();
            let c = db.conn();
            (
                c.query_row("SELECT rootpage FROM sqlite_master WHERE name='WebBrowseLogModels'", [], |r| r.get(0)).unwrap(),
                c.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap(),
            )
        };
        let mut bytes = std::fs::read(&path).unwrap();
        let at = ((root - 1) * size) as usize;
        bytes[at..at + size as usize].fill(0x5a);
        std::fs::write(&path, bytes).unwrap();

        let s = Shared::new(Arc::new(Db::open(&path).unwrap()), dir.path().into(), Config::default());
        let t0 = Instant::now();
        let logs = capture(|| {
            for i in 0..30u64 {
                let writes = vec![page("https://a.com/", "10:00:00", 1), page("https://b.com/", "10:00:00", 1), page("https://c.com/", "10:00:00", 1), page("https://d.com/", "10:00:00", 1), app("code", "10:00:00", 60)];
                s.write_time_at(writes, t0 + Duration::from_secs(i * 60), false);
            }
        });
        let d = at_day();
        assert_eq!(s.db.total_seconds(d, d).unwrap(), 1800);
        assert!(s.writes_failing_at(t0 + Duration::from_secs(1800)), "the user has to know that websites get lost");
        assert!(logs.iter().any(|l| l.contains("malformed")), "{logs:?}");
        assert!(logs.len() <= 24, "{} lines", logs.len());
    }

    fn at_day() -> chrono::NaiveDate {
        at("00:00:00").date()
    }

    #[test]
    fn the_last_chance_and_the_limit() {
        let s = shared();
        let t0 = Instant::now();
        read_only(&s, true);
        s.write_time_at(vec![app("code", "10:00:00", 60)], t0, false);
        read_only(&s, false);
        s.write_waiting();
        assert_eq!(day(&s).0, 60, "tried at once, whatever the wait");

        read_only(&s, true);
        s.write_time_at(vec![app("code", "10:01:00", 7), page("https://a.com/", "10:01:00", 5)], t0, false);
        s.write_waiting();
        assert!(s.has_pending(), "an import that fails goes on with them");
        let logs = capture(|| s.drop_waiting());
        assert_eq!(logs, ["ERROR 2 record(s) could not be written, 12 s are lost"]);
        assert!(!s.has_pending());
        assert!(capture(|| s.drop_waiting()).is_empty());

        let logs = capture(|| s.write_time_at((0..MAX_WAITING + 2).map(|_| app("code", "10:02:00", 1)).collect(), t0 + Duration::from_secs(3600), false));
        assert_eq!(logs[0], "ERROR too much waits for the database: 2 record(s) dropped, 2 s");
        read_only(&s, false);
        s.write_waiting();
        assert_eq!(day(&s).0, 60 + MAX_WAITING as i64);
    }
}
