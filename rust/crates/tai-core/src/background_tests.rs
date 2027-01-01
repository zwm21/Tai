//! Tests of `background.rs`: a made-up computer goes through [`Engine`] and [`Clock`] like in the tracker, and every
//! second of every app is looked at.

use std::collections::BTreeSet;

use super::*;
use crate::session::{Engine, Observation, Observed};

fn at(s: i64) -> NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(8, 0, 0).unwrap() + chrono::Duration::seconds(s)
}

/// One second of the computer.
#[derive(Clone, Default)]
struct Sec {
    t: i64,
    front: Option<&'static str>,
    idle: i64,
    /// Picked apps that run or play now.
    on: Vec<&'static str>,
    audio: bool,
    full: bool,
    paused: bool,
    locked: bool,
}

type Seconds = BTreeSet<i64>;

#[derive(Default)]
struct Pc {
    engine: Engine,
    clock: Clock,
    looks: Option<Looks>,
    /// `(app, start, seconds)`
    front: Vec<(String, i64, i64)>,
    back: Vec<(String, i64, i64)>,
    /// When background time was given out.
    writes: Vec<i64>,
}

fn secs(t: NaiveDateTime) -> i64 {
    (t - at(0)).num_seconds()
}

impl Pc {
    /// Looks every `every` seconds.
    fn go(&mut self, s: &Sec, every: i64) {
        let now = at(s.t);
        let looks = self.looks.get_or_insert_with(|| Looks::new(When::Run));
        if !s.paused && !s.locked && s.t % every == 0 {
            looks.add(now, s.on.iter().map(|p| (p.to_string(), String::new())).collect());
        }
        let mut active: Vec<Active> =
            looks.runs.values().map(|r| Active { app: r.process.clone(), since: r.since, until: r.until, while_locked: r.while_locked }).collect();
        active.sort_by(|a, b| a.app.cmp(&b.app));

        let was = self.engine.open_from().map(|(p, t)| (p.to_string(), t));
        let segs = self.engine.tick(&Observation {
            now,
            foreground: s.front.map(|p| Observed { process: p.into(), exe_path: String::new(), trackable: true, title: None }),
            idle_ms: s.idle as u64 * 1000,
            locked: s.locked,
            audio_playing: s.audio,
            sleep_watch: true,
            paused: s.paused,
            fullscreen: s.full,
        });
        let front = Front {
            state: self.engine.state(),
            app: self.engine.current_process().map(str::to_owned),
            was,
            asleep: self.engine.asleep_since(),
            gap: self.engine.last_gap().is_some(),
        };
        let spans = self.clock.tick(now, &front, &active, !segs.is_empty(), false);
        self.keep(segs, spans, s.t);
    }

    fn keep(&mut self, segs: Vec<crate::session::Segment>, spans: Vec<Span>, t: i64) {
        if !spans.is_empty() {
            self.writes.push(t);
        }
        self.front.extend(segs.into_iter().map(|s| (s.process, secs(s.start), s.seconds)));
        self.back.extend(spans.into_iter().map(|s| (s.app, secs(s.start), s.seconds)));
    }

    fn end(&mut self, t: i64) {
        let (segs, spans) = (self.engine.finish(at(t)), self.clock.finish(at(t)));
        self.keep(segs, spans, t);
    }

    fn of(rows: &[(String, i64, i64)], app: &str) -> Seconds {
        let mut out = Seconds::new();
        for (_, start, n) in rows.iter().filter(|r| r.0 == app) {
            for s in *start..start + n {
                assert!(out.insert(s), "{app}: second {s} is there twice");
            }
        }
        out
    }

    fn in_front(&self, app: &str) -> Seconds {
        Self::of(&self.front, app)
    }

    fn in_back(&self, app: &str) -> Seconds {
        Self::of(&self.back, app)
    }
}

/// `make(t)` for every second of `0..=end`.
fn play(end: i64, every: i64, make: impl Fn(i64) -> Sec) -> Pc {
    let mut pc = Pc::default();
    for t in 0..=end {
        pc.go(&Sec { t, ..make(t) }, every);
    }
    pc.end(end);
    pc
}

fn range(a: i64, b: i64) -> Seconds {
    (a..b).collect()
}

/// A VR game: its window is in front, and there is no keyboard or mouse for an hour.
#[test]
fn in_front_and_then_away() {
    let pc = play(3600, 1, |t| Sec { front: Some("game"), idle: (t - 100).max(0), on: vec!["game"], ..Default::default() });
    assert_eq!(pc.in_front("game"), range(0, 100));
    assert_eq!(pc.in_back("game"), range(100, 3600));
}

/// The window in front changes without input. The time since the last input has been stored by then, as one kind or the
/// other, and must not be stored again.
#[test]
fn the_window_changes_without_input() {
    // behind another window until 340 s, then in front
    let pc = play(1000, 1, |t| Sec { front: Some(if t < 340 { "code" } else { "game" }), idle: (t - 100).max(0), on: vec!["game"], ..Default::default() });
    let (front, back) = (pc.in_front("game"), pc.in_back("game"));
    assert!(front.is_disjoint(&back));
    assert_eq!(front.len() + back.len(), 1000);
    // in front, another window for two minutes, in front again
    let pc = play(1000, 1, |t| Sec {
        front: Some(if (200..320).contains(&t) { "code" } else { "game" }),
        idle: (t - 100).max(0),
        on: vec!["game"],
        ..Default::default()
    });
    let (front, back) = (pc.in_front("game"), pc.in_back("game"));
    assert!(front.is_disjoint(&back));
    assert_eq!(front.len() + back.len(), 1000);
}

#[test]
fn behind_another_window_and_back() {
    let pc = play(2000, 1, |t| Sec { front: Some(if t < 1000 { "code" } else { "music" }), on: vec!["music"], ..Default::default() });
    assert_eq!(pc.in_back("music"), range(0, 1000));
    assert_eq!(pc.in_front("music"), range(1000, 2000));
    assert!(pc.in_back("code").is_empty(), "nobody picked it");
}

/// Not before it was started, and not after the last look that saw it.
#[test]
fn only_while_it_was_seen() {
    let pc = play(1000, 1, |t| Sec { front: Some("game"), idle: t, on: if t >= 100 { vec!["game"] } else { vec![] }, ..Default::default() });
    assert_eq!(pc.in_back("game").first(), Some(&100));
    // looked for every 10 s, closed at 505: the last look that saw it was at 500
    let pc = play(1000, 10, |t| Sec { front: Some("code"), on: if t < 505 { vec!["music"] } else { vec![] }, ..Default::default() });
    assert_eq!(pc.in_back("music"), range(0, 500));
    // used in front and closed there: nothing is added
    let pc = play(100, 10, |t| Sec { front: Some(if t < 47 { "game" } else { "code" }), on: if t < 47 { vec!["game"] } else { vec![] }, ..Default::default() });
    assert!(pc.in_back("game").is_empty());
    // ended and started again between two looks far apart
    let mut looks = Looks::new(When::Run);
    for t in [0, 10, 60, 70] {
        looks.add(at(t), vec![("Game.exe".into(), String::new()), ("game".into(), String::new())]);
    }
    assert_eq!(looks.runs.len(), 1);
    assert_eq!((secs(looks.runs["game"].since), secs(looks.runs["game"].until)), (60, 70));
}

/// The pause between two songs belongs to the music, the silence after the last one does not.
#[test]
fn sound_with_pauses() {
    let mut looks = Looks::new(When::Sound);
    let mut run = |from: i64, to: i64, on: bool| {
        for t in (from..to).step_by(2) {
            looks.add(at(t), if on { vec![("music".into(), String::new())] } else { vec![] });
        }
        looks.runs.get("music").map(|r| (secs(r.since), secs(r.until)))
    };
    assert_eq!(run(0, 100, true), Some((0, 98)));
    assert_eq!(run(100, 106, false), Some((0, 98)), "not longer than it was heard");
    assert_eq!(run(106, 120, true), Some((0, 118)));
    assert_eq!(run(120, 140, false), None);
    assert_eq!(run(140, 160, true), Some((140, 158)));
}

#[test]
fn pause_lock_and_sleep_stop_it() {
    let off = range(300, 400);
    for what in 0..3 {
        let mut pc = Pc::default();
        for t in 0..=1000 {
            if what == 2 && off.contains(&t) {
                continue;
            }
            let off = off.contains(&t);
            pc.go(&Sec { t, front: Some("code"), on: vec!["music"], paused: off && what == 0, locked: off && what == 1, ..Default::default() }, 1);
        }
        pc.end(1000);
        let got = pc.in_back("music");
        assert!(got.is_disjoint(&range(300, 400)), "case {what}");
        assert!(got.is_superset(&range(0, 299)) && got.is_superset(&range(401, 1000)), "case {what}");
    }
}

#[test]
fn the_clock_is_set_back() {
    let mut pc = Pc::default();
    for t in (0..500).chain(200..600) {
        pc.go(&Sec { t, front: Some("code"), on: vec!["music"], ..Default::default() }, 1);
    }
    pc.end(600);
    let total: i64 = pc.back.iter().map(|r| r.2).sum();
    assert!((890..=900).contains(&total), "{total}");
}

/// The tick after a short pause is the first that counts, although the looks before and after it belong to one run.
#[test]
fn a_short_pause() {
    for every in [1, 2, 10] {
        let pc = play(100, every, |t| Sec { front: Some("code"), on: vec!["music"], paused: (40..45).contains(&t), ..Default::default() });
        assert!(pc.in_back("music").is_disjoint(&range(40, 45)), "looks every {every} s");
        assert!(pc.in_back("music").is_superset(&range(50, 90)));
    }
}

/// Two hours of sound without input end the time in front at that moment: background time goes on from there.
#[test]
fn a_long_video() {
    let pc = play(8000, 1, |t| Sec { front: Some("video"), idle: t, audio: true, on: vec!["video"], ..Default::default() });
    let (front, back) = (pc.in_front("video"), pc.in_back("video"));
    assert!(front.is_disjoint(&back));
    assert_eq!(front.len() + back.len(), 8000);
    assert!(front.len() >= 7200);
}

#[test]
fn several_at_once_and_when_they_are_written() {
    let pc = play(3600, 10, |t| Sec { front: Some("code"), idle: (t - 1000).max(0), on: vec!["game", "music"], ..Default::default() });
    assert_eq!(pc.in_back("game"), pc.in_back("music"));
    assert_eq!(pc.in_back("game"), range(0, 3600));
    let fronts: Vec<i64> = pc.front.iter().map(|r| r.1 + r.2).collect();
    let (there, away): (Vec<i64>, Vec<i64>) = pc.writes.iter().partition(|t| **t <= 1000);
    assert!(there.iter().filter(|t| **t > 0).all(|t| fronts.contains(t)), "together with the time in front: {there:?}");
    assert!((6..=10).contains(&away.len()), "every five minutes while away: {away:?}");
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// Random use, the window in front also changes without input. No second is there twice, and none while the computer
/// was paused, locked or asleep.
#[test]
fn no_second_is_counted_twice() {
    for seed in 0..60 {
        let mut r = Rng(seed * 7919 + 1);
        let every = [1, 2, 10][seed as usize % 3];
        let (mut s, mut off, mut stop) = (Sec { front: Some("game"), on: vec!["game", "music"], ..Default::default() }, Seconds::new(), (0, false));
        let mut pc = Pc::default();
        let mut all_on = Seconds::new();
        for _ in 0..6000 {
            let step = if r.one_in(1500) { 20 + r.below(900) as i64 } else { 1 };
            if step > 1 {
                off.extend(s.t..s.t + step);
            }
            s.t += step;
            s.idle = if r.one_in(200) { 0 } else { s.idle + step };
            if r.one_in(100) {
                s.front = [Some("game"), Some("music"), Some("code"), None][r.below(4) as usize];
                if r.one_in(2) {
                    s.idle = 0;
                }
            }
            if r.one_in(300) {
                s.on = ["game", "music"].into_iter().filter(|_| !r.one_in(3)).collect();
            }
            if r.one_in(300) {
                (s.full, s.audio) = (r.one_in(4), r.one_in(3));
            }
            if stop.0 > 0 {
                stop.0 -= 1;
            } else if r.one_in(1000) {
                stop = (5 + r.below(400), r.one_in(2));
            }
            (s.paused, s.locked) = (stop.0 > 0 && stop.1, stop.0 > 0 && !stop.1);
            if stop.0 > 0 {
                off.insert(s.t);
            }
            if s.on.contains(&"game") {
                all_on.insert(s.t);
            }
            pc.go(&s, every);
        }
        pc.end(s.t);
        for app in ["game", "music", "code"] {
            let (front, back) = (pc.in_front(app), pc.in_back(app));
            assert!(front.is_disjoint(&back), "seed {seed}: {app} has seconds of both kinds");
            assert!(back.is_disjoint(&off), "seed {seed}: {app} was counted while nothing counts");
        }
        assert!(pc.in_back("code").is_empty());
        // Looks ten seconds apart cannot tell a shorter end from none.
        let wrong = pc.in_back("game").difference(&all_on).count();
        assert!(every > 1 || wrong <= 60, "seed {seed}: {wrong} s without the program");
    }
}

/// One row per app and day, without what is too short to matter.
#[test]
fn days_for_the_list() {
    let db = Db::open_in_memory().unwrap();
    for a in ["game", "music", "chat"] {
        db.ensure_app(a, "", "", "").unwrap();
    }
    let h = 3600;
    db.record_background_duration("game", 2 * h, at(14 * h)).unwrap();
    db.record_background_duration("music", 1800, at(0)).unwrap();
    db.record_background_duration("music", 3 * h, at(h)).unwrap();
    db.record_background_duration("chat", 59, at(0)).unwrap();
    let day = at(0).date();
    let next = day.succ_opt().unwrap();
    let rule = Filter::new(&crate::config::Behavior { ignore_process_list: vec!["music".into()], ..Default::default() });
    let r = db.background_days(day, next, &rule).unwrap();
    assert_eq!(r.ignored, [2]);
    let rows: Vec<_> = r.days.iter().map(|d| (&d.day[8..], d.id, d.seconds)).collect();
    assert_eq!(rows, [("05", 2, 3 * h + 1800), ("05", 1, 2 * h)]);
    assert_eq!(r.apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["game", "music"]);
    db.record_background_duration("game", h, at(16 * h)).unwrap();
    let r = db.background_days(next, next, &rule).unwrap();
    assert_eq!(r.days, [BackDay { day: next.to_string(), id: 1, seconds: h }], "from midnight on");
    assert!(db.background_days(day - chrono::Duration::days(1), day - chrono::Duration::days(1), &rule).unwrap().apps.is_empty());
}

/// Reported external tasks (#464): continue counting across screen lock, pause when in front or manually paused,
/// stop on suspend gap, and flush immediately when paused/stopped.
#[test]
fn reported_tasks_count_while_locked_and_flush_on_stop() {
    let mut engine = Engine::new();
    let mut clock = Clock::default();
    let mut front_rows = Vec::new();
    let mut back_rows = Vec::new();

    for t in 0..=400 {
        let now = at(t);
        let locked = (100..200).contains(&t);
        let paused = (250..260).contains(&t);
        let fg_app = if locked { None } else if t < 50 { Some("Claude") } else { Some("WINWORD") };

        let was = engine.open_from().map(|(p, ts)| (p.to_string(), ts));
        let segs = engine.tick(&Observation {
            now,
            foreground: fg_app.map(|p| Observed { process: p.into(), exe_path: String::new(), trackable: true, title: None }),
            idle_ms: 0,
            locked,
            audio_playing: false,
            sleep_watch: true,
            paused,
            fullscreen: false,
        });
        let front = Front {
            state: engine.state(),
            app: engine.current_process().map(str::to_owned),
            was,
            asleep: engine.asleep_since(),
            gap: engine.last_gap().is_some(),
        };

        let mut active = vec![Active { app: "music".into(), since: at(0), until: now, while_locked: false }];
        if t < 300 {
            active.push(Active { app: "Claude".into(), since: at(0), until: now, while_locked: true });
        }
        let spans = clock.tick(now, &front, &active, !segs.is_empty(), t == 300);
        if t == 300 {
            assert!(!spans.is_empty(), "task stop at t=300 flushes immediately");
        }
        front_rows.extend(segs.into_iter().map(|s| (s.process, secs(s.start), s.seconds)));
        back_rows.extend(spans.into_iter().map(|s| (s.app, secs(s.start), s.seconds)));
    }
    back_rows.extend(clock.finish(at(400)).into_iter().map(|s| (s.app, secs(s.start), s.seconds)));
    front_rows.extend(engine.finish(at(400)).into_iter().map(|s| (s.process, secs(s.start), s.seconds)));

    let claude_front = Pc::of(&front_rows, "Claude");
    let claude_back = Pc::of(&back_rows, "Claude");
    let music_back = Pc::of(&back_rows, "music");

    // Claude: 0..50 in foreground -> 50..250 in background (including 100..200 locked!) -> 250..260 paused -> 260..300 background
    assert!(claude_front.is_disjoint(&claude_back));
    assert_eq!(claude_front, range(0, 50));
    assert!(claude_back.is_superset(&range(100, 200)), "Claude keeps counting while screen is locked");
    assert!(claude_back.is_disjoint(&range(250, 260)), "manual pause stops reported tasks too");
    assert!(claude_back.is_disjoint(&range(300, 401)), "stopped at t=300");

    // Passive music: must NOT count during screen lock (100..200) or pause (250..260)
    assert!(music_back.is_disjoint(&range(100, 200)));
    assert!(music_back.is_disjoint(&range(250, 260)));
}
