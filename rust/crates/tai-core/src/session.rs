//! Pure session state machine: turns a stream of observations (polled once a second)
//! into usage segments. No OS calls here, so every rule is unit-tested.
//!
//! Rules (fixing the C# version's known problems):
//! - A time gap between ticks (sleep/hibernate) ends the session at the last tick.
//! - Lock screen ends the session immediately (C# kept counting, issue #412).
//! - "Away" (no input for the away time, 5 min by default, and no sound, or sound with no input
//!   for 2 h) ends the session at the moment of last input or lasting sound, so idle minutes are
//!   not counted. Input ends it, and so does lasting sound. Gamepad input counts as input (the
//!   tracker folds it into `idle_ms`, see [`PadWatch`]), and a Direct3D full-screen app (an
//!   exclusive full-screen game) never starts an away stretch (#99).
//! - Long sessions are flushed every minute, so a crash loses at most a minute and the
//!   UI shows live numbers.
//! - Paused by the user: the session ends at the pause moment, nothing is recorded while
//!   paused, and resuming starts a fresh session.

use chrono::{Duration, NaiveDateTime};

use crate::titles::{Span, TitleTrack, WindowTitle};

/// Default away time (`Behavior.AwayMinutes` = 5); the engine uses [`Engine::set_away_ms`].
pub const AWAY_AFTER_MS: u64 = 5 * 60 * 1000;
pub const AUDIO_AWAY_AFTER: i64 = 2 * 60 * 60;
pub const FLUSH_EVERY_SECS: i64 = 60;
/// Idle this long at a flush point: the flushed segment ends at the last input instead of now.
const FLUSH_IDLE_MS: u64 = 1000;
/// The tracker measures sound and full screen from this idle time on: [`Sound`] looks back on half a minute, and the
/// shortest away time is one.
pub const SAMPLE_FROM_MS: u64 = 30 * 1000;
/// A gap between ticks longer than this means the machine was suspended.
pub const SUSPEND_GAP_SECS: i64 = 15;

/// Idle time in whole seconds, rounded up. Ticks are whole seconds and idle time is not: a segment that ends at a
/// fraction loses that fraction, because only whole seconds are stored.
fn idle_span(ms: u64) -> Duration {
    Duration::seconds(ms.div_ceil(1000) as i64)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    pub process: String,
    pub exe_path: String,
    /// Already decided by the filter + system-component check.
    pub trackable: bool,
    /// Title of the window, cleaned; None = titles of this app are not recorded.
    pub title: Option<WindowTitle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub now: NaiveDateTime,
    pub foreground: Option<Observed>,
    pub idle_ms: u64,
    pub locked: bool,
    /// Only meaningful when idle; the tracker may skip measuring otherwise.
    pub audio_playing: bool,
    /// Sleep watch enabled in settings.
    pub sleep_watch: bool,
    /// Recording paused by the user (runtime toggle).
    pub paused: bool,
    /// A Direct3D exclusive full-screen app is running (`QUNS_RUNNING_D3D_FULL_SCREEN`): idle time does not start an
    /// away stretch. Only meaningful when idle; the tracker may skip measuring otherwise.
    pub fullscreen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub process: String,
    pub exe_path: String,
    pub start: NaiveDateTime,
    pub seconds: i64,
}

/// Time of one window inside the time of its app, see [`Engine::take_titles`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleSpan {
    pub process: String,
    pub start: NaiveDateTime,
    pub seconds: i64,
    /// None = other windows: without a name, or many in a short time.
    pub title: Option<WindowTitle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Idle,
    Tracking,
    Away,
    Locked,
    /// Recording paused by the user.
    Paused,
    /// Ticks keep failing (set by the tracker, never by the engine); recording may be off until it recovers.
    Error,
}

#[derive(Debug, Clone)]
struct Current {
    process: String,
    exe_path: String,
    start: NaiveDateTime,
    titles: Option<TitleTrack>,
}

/// Whether something is playing. A tick hears only a hundredth of a second, and every video has silent ones (#459), so
/// it goes by the last half minute.
#[derive(Debug, Default)]
struct Sound {
    /// One bit for each tick, the latest is the lowest.
    ticks: u32,
    lasting: bool,
    begun: bool,
}

impl Sound {
    const TICKS: u32 = 30;
    /// Of these ticks so many have to be heard: a notification now and then is not enough, ...
    const BEGINS: u32 = 10;
    /// ... and it goes on through the pause between two songs.
    const GOES_ON: u32 = 5;

    fn hear(&mut self, playing: bool) {
        // What plays when Tai starts has played before.
        if !std::mem::replace(&mut self.begun, true) && playing {
            self.ticks = u32::MAX;
        }
        self.ticks = (self.ticks << 1 | playing as u32) & ((1 << Self::TICKS) - 1);
        self.lasting = self.ticks.count_ones() >= if self.lasting { Self::GOES_ON } else { Self::BEGINS };
    }
}

#[derive(Debug)]
pub struct Engine {
    /// No input for this long = away (see [`Engine::set_away_ms`]).
    away_ms: u64,
    current: Option<Current>,
    last_tick: Option<NaiveDateTime>,
    away: bool,
    locked: bool,
    paused: bool,
    sound: Sound,
    /// Lasting sound was first heard after the away time, since the last input.
    sound_since: Option<NaiveDateTime>,
    /// See [`Engine::set_sound_wakes`].
    sound_wakes: bool,
    /// Start of the current Away / Locked / Paused stretch (the moment nothing is counted from), None while counting.
    asleep_since: Option<NaiveDateTime>,
    /// Without input the time counts up to here: the last moment with lasting sound or full screen.
    used_to: Option<NaiveDateTime>,
    /// Suspend gap `(last tick, this tick)` detected by the latest [`Engine::tick`].
    gap: Option<(NaiveDateTime, NaiveDateTime)>,
    /// See [`Engine::next_is_late`].
    late: bool,
    /// See [`Engine::settled`].
    settled: NaiveDateTime,
    /// See [`Engine::take_titles`].
    titles: Vec<TitleSpan>,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            away_ms: AWAY_AFTER_MS,
            current: None,
            last_tick: None,
            away: false,
            locked: false,
            paused: false,
            sound: Sound::default(),
            sound_since: None,
            sound_wakes: true,
            asleep_since: None,
            used_to: None,
            gap: None,
            late: false,
            settled: NaiveDateTime::MIN,
            titles: Vec::new(),
        }
    }
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Change the away time (`Behavior.AwayMinutes`); takes effect on the next tick. A stretch already judged away
    /// stays away until input or lasting sound comes back.
    pub fn set_away_ms(&mut self, ms: u64) {
        self.away_ms = ms.max(1);
    }

    /// Lasting sound ends an away stretch. Not in 1.x: there it only kept one from beginning.
    pub fn set_sound_wakes(&mut self, on: bool) {
        self.sound_wakes = on;
    }

    /// The next tick comes long after the last one because the tracker was held up (the database was locked), not
    /// because the computer slept: the time in between counts.
    pub fn next_is_late(&mut self) {
        self.late = true;
    }

    pub fn away_ms(&self) -> u64 {
        self.away_ms
    }

    pub fn state(&self) -> State {
        if self.paused {
            State::Paused
        } else if self.locked {
            State::Locked
        } else if self.away {
            State::Away
        } else if self.current.is_some() {
            State::Tracking
        } else {
            State::Idle
        }
    }

    pub fn current_process(&self) -> Option<&str> {
        self.current.as_ref().map(|c| c.process.as_str())
    }

    /// The app in front and the start of its time that [`Engine::tick`] has not given out yet.
    pub fn open_from(&self) -> Option<(&str, NaiveDateTime)> {
        self.current.as_ref().map(|c| (c.process.as_str(), c.start))
    }

    /// While Away / Locked / Paused: the moment counting stopped (away: the last input or lasting sound, so idle minutes
    /// before the away threshold are included). None while tracking or idle-active. Browser time inside it is not counted
    /// either (issue #326).
    pub fn asleep_since(&self) -> Option<NaiveDateTime> {
        self.asleep_since
    }

    /// Suspend gap `(last tick before, first tick after)` seen by the latest tick, if any.
    pub fn last_gap(&self) -> Option<(NaiveDateTime, NaiveDateTime)> {
        self.gap
    }

    /// Up to here it is decided whether the user was there: the time counts, or it lies in a stretch without the user
    /// ([`Engine::asleep_since`], [`Engine::last_gap`]). What comes after the last input is open: it can turn out to
    /// belong to an away stretch.
    pub fn settled(&self) -> NaiveDateTime {
        self.settled
    }

    /// The window times since the last call. They come a little later than the segments they belong to, because a
    /// short title is only decided by the one after it: record them after the segments.
    pub fn take_titles(&mut self) -> Vec<TitleSpan> {
        std::mem::take(&mut self.titles)
    }

    fn add_titles(&mut self, process: &str, spans: Vec<Span>) {
        self.titles.extend(spans.into_iter().map(|(a, b, title)| TitleSpan {
            process: process.to_string(),
            start: a,
            seconds: (b - a).num_seconds(),
            title: Some(title).filter(|t| !t.is_empty()),
        }));
    }

    /// Feed one observation; returns finished segments to record.
    pub fn tick(&mut self, o: &Observation) -> Vec<Segment> {
        let mut out = Vec::new();

        // 1. Suspend/resume: the clock jumped, close at the last tick we saw.
        self.gap = None;
        let late = std::mem::take(&mut self.late);
        // When a pause or lock that is seen now began.
        let mut stopped = o.now;
        if let Some(last) = self.last_tick {
            if (o.now - last).num_seconds() > SUSPEND_GAP_SECS && !late || o.now < last {
                self.close(last.min(o.now), &mut out);
                // Sound can go on after it: what was heard stays known, but nothing of it lies in the future.
                for t in [&mut self.used_to, &mut self.sound_since] {
                    *t = t.map(|t| t.min(o.now));
                }
                if o.now > last {
                    self.gap = Some((last, o.now));
                }
            } else if late {
                // Nobody looked for a while: pausing and locking take a key or a click.
                stopped = (o.now - idle_span(o.idle_ms)).max(last);
            }
        }
        self.last_tick = Some(o.now);
        self.settled = o.now;

        // 2. Paused by the user: close at the pause moment, then record nothing. Away/lock
        //    state is reset so resuming starts a fresh session from the resume tick.
        if o.paused {
            self.close(stopped, &mut out);
            self.asleep_since.get_or_insert(stopped);
            self.paused = true;
            self.away = false;
            self.locked = false;
            self.sound = Sound::default();
            self.sound_since = None;
            return out;
        }
        self.paused = false;

        // 3. Lock screen.
        if o.locked {
            self.close(stopped, &mut out);
            self.asleep_since.get_or_insert(stopped);
            self.locked = true;
            self.sound = Sound::default();
            self.sound_since = None;
            return out;
        }
        self.locked = false;

        // 4. Away detection. A D3D full-screen app (exclusive full-screen game) keeps an active session from going
        //    away; once away, only input or lasting sound ends the stretch, and it starts fresh from now.
        self.sound.hear(o.audio_playing);
        let since = if !o.sleep_watch || o.idle_ms < self.away_ms {
            self.sound_since = None;
            self.away = false;
            None
        } else {
            if self.sound.lasting {
                self.sound_since.get_or_insert(o.now);
            }
            self.sound_since
        };
        // Sound for 2 h without input (C# rule): nobody listens any more, whatever comes after it.
        let heard = self.sound.lasting && since.is_none_or(|t| (o.now - t).num_seconds() < AUDIO_AWAY_AFTER);
        if heard && o.audio_playing && (!self.away || self.sound_wakes) || o.fullscreen && !self.away {
            self.used_to = Some(o.now);
        }
        // The user was there up to this moment.
        let used = if o.sleep_watch && o.idle_ms >= FLUSH_IDLE_MS {
            let input = o.now - idle_span(o.idle_ms);
            self.used_to.map_or(input, |t| t.max(input))
        } else {
            o.now
        };
        if o.sleep_watch && o.idle_ms >= self.away_ms {
            if self.away {
                self.away = !(heard && self.sound_wakes);
            } else if !heard && !o.fullscreen {
                // Drop the minutes after the last input or sound.
                self.close(used, &mut out);
                self.asleep_since.get_or_insert(used);
                self.away = true;
            }
            if self.away {
                return out;
            }
        }
        self.asleep_since = None;

        // 5. Foreground app changes.
        let fg = o.foreground.as_ref().filter(|f| f.trackable);
        match (&mut self.current, fg) {
            (Some(c), Some(f)) if c.process == f.process => match (&mut c.titles, &f.title) {
                (Some(t), Some(title)) => t.see(o.now, title),
                // switched on or off meanwhile
                (t, title) => *t = title.clone().map(|title| TitleTrack::new(o.now, title)),
            },
            (_, f) => {
                self.close(o.now, &mut out);
                if let Some(f) = f {
                    let titles = f.title.clone().map(|t| TitleTrack::new(o.now, t));
                    self.current = Some(Current { process: f.process.clone(), exe_path: f.exe_path.clone(), start: o.now, titles });
                }
            }
        }

        // 6. Periodic flush of long sessions. While the user is silently idle, flush only up
        //    to the last input: if they turn out to be away, those seconds must not count (with a
        //    1 min away time even a few idle seconds matter). Nothing is lost: the tail is in the next segment.
        //    With lasting sound or a full-screen game the idle time is use, so it is written as well.
        let mut spans = None;
        if let Some(c) = &mut self.current {
            let secs = (used - c.start).num_seconds();
            if secs >= FLUSH_EVERY_SECS {
                out.push(Segment { process: c.process.clone(), exe_path: c.exe_path.clone(), start: c.start, seconds: secs });
                c.start = used;
                spans = c.titles.as_mut().map(|t| (c.process.clone(), t.cut(used, o.now, false)));
            }
        }
        if let Some((process, spans)) = spans {
            self.add_titles(&process, spans);
        }
        self.settled = used;
        out
    }

    /// End everything now (app exit / tracking stopped).
    pub fn finish(&mut self, now: NaiveDateTime) -> Vec<Segment> {
        let mut out = Vec::new();
        self.close(now, &mut out);
        out
    }

    fn close(&mut self, end: NaiveDateTime, out: &mut Vec<Segment>) {
        if let Some(c) = self.current.take() {
            let secs = (end - c.start).num_seconds();
            // `end` can lie before what is written already (sound that stopped long ago): that stays written.
            let end = end.max(c.start);
            if let Some(spans) = c.titles.map(|mut t| t.cut(end, end, true)) {
                self.add_titles(&c.process, spans);
            }
            if secs > 0 {
                out.push(Segment { process: c.process, exe_path: c.exe_path, start: c.start, seconds: secs });
            }
        }
    }
}

/// Buttons, triggers and sticks of one controller as XInput reports them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadState {
    pub buttons: u16,
    /// Left, right.
    pub triggers: [u8; 2],
    /// Left, right `(x, y)`.
    pub sticks: [(i16, i16); 2],
}

impl PadState {
    /// `XINPUT_GAMEPAD_TRIGGER_THRESHOLD`.
    const TRIGGER_THRESHOLD: u8 = 30;
    /// `XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE` / `XINPUT_GAMEPAD_RIGHT_THUMB_DEADZONE`.
    const DEAD_ZONES: [i64; 2] = [7849, 8689];

    /// The state with everything inside the dead zones set to rest: a controller lying on the desk keeps reporting
    /// slightly different stick values, which are not input.
    fn without_noise(mut self) -> Self {
        for t in &mut self.triggers {
            if *t <= Self::TRIGGER_THRESHOLD {
                *t = 0;
            }
        }
        for (s, zone) in self.sticks.iter_mut().zip(Self::DEAD_ZONES) {
            let (x, y) = (s.0 as i64, s.1 as i64);
            if x * x + y * y <= zone * zone {
                *s = (0, 0);
            }
        }
        self
    }
}

/// Gamepad activity as input (#99). A controller state that differs from the last poll (leaving out the noise of
/// resting sticks and triggers) counts as input. Pure state: the tracker passes the clock and a reader for the
/// slots, so the rules are unit-tested.
///
/// Polling starts after a few seconds without keyboard / mouse input ([`PadWatch::START_MS`]), well before any away
/// time, so a pause in the game around the away time is measured from the last gamepad input. It stops as soon as
/// keyboard / mouse input comes back. An empty slot (`XInputGetState` on it is slow) is retried every
/// [`PadWatch::EMPTY_RETRY_MS`] only.
#[derive(Debug, Default)]
pub struct PadWatch {
    /// Last state per slot, without noise; None = not read yet in this idle stretch / no controller.
    pads: [Option<PadState>; PadWatch::SLOTS],
    /// Monotonic ms before which an empty slot is not read again.
    retry_at: [u64; PadWatch::SLOTS],
    /// Monotonic ms of the last gamepad input seen in this idle stretch.
    last_input: Option<u64>,
}

impl PadWatch {
    pub const SLOTS: usize = 4;
    pub const START_MS: u64 = 5_000;
    pub const EMPTY_RETRY_MS: u64 = 10_000;

    pub fn new() -> Self {
        Self::default()
    }

    /// Idle time with gamepad input taken into account: `min(input_idle_ms, time since the last gamepad input)`.
    /// `now_ms` is a monotonic clock; `read(slot)` returns the slot's state, None when no controller is connected
    /// there. `read` is only called while `input_idle_ms >= START_MS`.
    pub fn idle_ms(&mut self, now_ms: u64, input_idle_ms: u64, mut read: impl FnMut(u32) -> Option<PadState>) -> u64 {
        if input_idle_ms < Self::START_MS {
            // Keyboard / mouse are in use: forget this stretch, start from a fresh baseline next time.
            *self = Self::default();
            return input_idle_ms;
        }
        for slot in 0..Self::SLOTS {
            if self.pads[slot].is_none() && now_ms < self.retry_at[slot] {
                continue;
            }
            match read(slot as u32).map(PadState::without_noise) {
                Some(p) => {
                    if self.pads[slot].is_some_and(|old| old != p) {
                        self.last_input = Some(now_ms);
                    }
                    self.pads[slot] = Some(p);
                }
                None => {
                    self.pads[slot] = None;
                    self.retry_at[slot] = now_ms + Self::EMPTY_RETRY_MS;
                }
            }
        }
        match self.last_input {
            Some(t) => input_idle_ms.min(now_ms.saturating_sub(t)),
            None => input_idle_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(&format!("2026-01-05 {s}"), "%Y-%m-%d %H:%M:%S").unwrap()
    }

    fn obs(now: &str, app: Option<&str>) -> Observation {
        Observation {
            now: t(now),
            foreground: app.map(|a| Observed { process: a.into(), exe_path: format!(r"C:\{a}.exe"), trackable: true, title: None }),
            idle_ms: 0,
            locked: false,
            audio_playing: false,
            sleep_watch: true,
            paused: false,
            fullscreen: false,
        }
    }

    fn total(segs: &[Segment], app: &str) -> i64 {
        segs.iter().filter(|s| s.process == app).map(|s| s.seconds).sum()
    }

    /// Run a sequence of observations one second apart, collecting all segments.
    fn run(e: &mut Engine, from: &str, secs: i64, f: impl Fn(&mut Observation, i64)) -> Vec<Segment> {
        let mut out = Vec::new();
        for i in 0..secs {
            let mut o = obs(from, None);
            o.now += Duration::seconds(i);
            f(&mut o, i);
            out.extend(e.tick(&o));
        }
        out
    }

    #[test]
    fn switching_apps_closes_segments() {
        let mut e = Engine::new();
        assert!(e.tick(&obs("10:00:00", Some("a"))).is_empty());
        let s = e.tick(&obs("10:00:10", Some("b")));
        assert_eq!(s, vec![Segment { process: "a".into(), exe_path: r"C:\a.exe".into(), start: t("10:00:00"), seconds: 10 }]);
        assert_eq!(e.current_process(), Some("b"));
    }

    #[test]
    fn long_session_flushes_every_minute_without_losing_time() {
        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 150, |o, _| {
            o.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None })
        });
        segs.extend(e.finish(t("10:02:30")));
        assert_eq!(total(&segs, "a"), 150);
        assert!(segs.len() >= 3);
    }

    #[test]
    fn untrackable_foreground_stops_counting() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        let mut o = obs("10:00:05", Some("desktop"));
        o.foreground.as_mut().unwrap().trackable = false;
        let s = e.tick(&o);
        assert_eq!(total(&s, "a"), 5);
        assert_eq!(e.state(), State::Idle);
    }

    #[test]
    fn lock_screen_stops_and_unlock_resumes() {
        let mut e = Engine::new();
        let mut s = run(&mut e, "10:00:00", 20, |o, _| {
            o.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None })
        });
        let mut o = obs("10:00:20", Some("a"));
        o.locked = true;
        s.extend(e.tick(&o));
        assert_eq!(total(&s, "a"), 20);
        assert_eq!(e.state(), State::Locked);
        // ticks while locked add nothing
        let mut o2 = obs("10:00:21", Some("a"));
        o2.locked = true;
        assert!(e.tick(&o2).is_empty());
        // unlock: new session starts at unlock time
        assert!(e.tick(&obs("10:00:22", Some("a"))).is_empty());
        let s = e.finish(t("10:00:32"));
        assert_eq!(total(&s, "a"), 10);
    }

    #[test]
    fn away_excludes_idle_minutes() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        // At 10:10:00 the user has been idle since 10:04:00 (6 min).
        let mut o = obs("10:10:00", Some("a"));
        o.idle_ms = 6 * 60 * 1000;
        // feed intermediate ticks so it isn't treated as a suspend gap
        let mut segs = run(&mut e, "10:00:01", 599, |ob, i| {
            ob.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None });
            // idle grows from 10:04:00 onwards
            let elapsed_since_4 = (i + 1) - 240;
            ob.idle_ms = if elapsed_since_4 > 0 { elapsed_since_4 as u64 * 1000 } else { 0 };
        });
        segs.extend(e.tick(&o));
        assert_eq!(e.state(), State::Away);
        // counted only 10:00:00 -> 10:04:00
        assert_eq!(total(&segs, "a"), 240);
        // input again: resumes from now
        e.tick(&obs("10:10:01", Some("a")));
        let s = e.finish(t("10:10:11"));
        assert_eq!(total(&s, "a"), 10);
    }

    /// Short idle (reading, under 5 min) counts in full, even across flush points.
    #[test]
    fn short_idle_still_counts() {
        let mut e = Engine::new();
        // active 0..60s, idle 60..240s (3 min), active again 240..300s
        let mut segs = run(&mut e, "10:00:00", 300, |o, i| {
            o.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None });
            o.idle_ms = if (60..240).contains(&i) { ((i - 60) * 1000) as u64 } else { 0 };
        });
        segs.extend(e.finish(t("10:05:00")));
        assert_eq!(total(&segs, "a"), 300);
    }

    /// Reading or watching a page scroll by: every write falls into a moment without input. No second gets lost
    /// between two segments.
    #[test]
    fn fractions_of_idle_seconds_are_not_lost() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        for i in 1..70 {
            let mut o = obs("10:00:00", Some("a"));
            o.now += Duration::seconds(i);
            o.idle_ms = 60_000; // never a full minute up to the last input
            assert!(e.tick(&o).is_empty());
        }
        let mut o = obs("10:01:10", Some("a"));
        o.idle_ms = 5_400;
        let s = e.tick(&o);
        assert_eq!((s[0].start, s[0].seconds), (t("10:00:00"), 64), "5.4 s without input count as 6");
        let s = e.finish(t("10:01:20"));
        assert_eq!((s[0].start, s[0].seconds), (t("10:01:04"), 16));

        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 3600, |o, _| {
            app_a(o);
            o.idle_ms = 1_400;
        });
        segs.extend(e.finish(t("11:00:00")));
        assert_eq!(total(&segs, "a"), 3600);
    }

    #[test]
    fn audio_keeps_session_alive_until_two_hours() {
        let mut e = Engine::new();
        let segs = listening(&mut e, AUDIO_AWAY_AFTER, |_| true);
        assert_eq!((e.state(), total(&segs, "a")), (State::Tracking, 119 * 60));
    }

    #[test]
    fn sleep_watch_off_ignores_idle() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        let mut o = obs("10:00:01", Some("a"));
        o.idle_ms = 60 * 60 * 1000;
        o.sleep_watch = false;
        e.tick(&o);
        assert_eq!(e.state(), State::Tracking);
    }

    #[test]
    fn suspend_gap_closes_at_last_tick() {
        let mut e = Engine::new();
        let mut s = run(&mut e, "10:00:00", 31, |o, _| {
            o.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None })
        });
        // machine slept from 10:00:30 to 11:00:00
        s.extend(e.tick(&obs("11:00:00", Some("a"))));
        assert_eq!(total(&s, "a"), 30);
        let s = e.finish(t("11:00:05"));
        assert_eq!(total(&s, "a"), 5);
    }

    fn app_a(o: &mut Observation) {
        o.foreground = Some(Observed { process: "a".into(), exe_path: "x".into(), trackable: true, title: None });
    }

    #[test]
    fn pause_closes_at_pause_moment_and_records_nothing() {
        let mut e = Engine::new();
        // 10:00:00..10:01:29 tracked (one periodic flush at 10:01:00)
        let mut segs = run(&mut e, "10:00:00", 90, |o, _| app_a(o));
        // paused at 10:01:30: the open session closes exactly there
        let mut p = obs("10:01:30", Some("a"));
        p.paused = true;
        segs.extend(e.tick(&p));
        assert_eq!(total(&segs, "a"), 90);
        assert_eq!(e.state(), State::Paused);
        assert_eq!(e.current_process(), None);
        // 10 minutes paused, app in foreground, user active: nothing recorded
        let paused = run(&mut e, "10:01:31", 600, |o, _| {
            app_a(o);
            o.paused = true;
        });
        assert!(paused.is_empty());
        assert_eq!(e.state(), State::Paused);
        // finishing while paused writes nothing either (no double count)
        assert!(e.finish(t("10:11:31")).is_empty());
    }

    #[test]
    fn resume_starts_fresh_session() {
        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 30, |o, _| app_a(o));
        segs.extend(run(&mut e, "10:00:30", 120, |o, _| {
            app_a(o);
            o.paused = true;
        }));
        assert_eq!(total(&segs, "a"), 30);
        // resumed at 10:02:30, same app still in front: counts from the resume tick only
        let mut s = run(&mut e, "10:02:30", 20, |o, _| app_a(o));
        assert_eq!(e.state(), State::Tracking);
        assert_eq!(e.current_process(), Some("a"));
        s.extend(e.finish(t("10:02:50")));
        assert_eq!(total(&s, "a"), 20);
        assert_eq!(s[0].start, t("10:02:30"));
    }

    #[test]
    fn pause_wins_over_lock_and_away_and_resume_clears_them() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        let mut o = obs("10:00:01", Some("a"));
        o.locked = true;
        o.paused = true;
        assert_eq!(total(&e.tick(&o), "a"), 1);
        assert_eq!(e.state(), State::Paused);
        // resume while the user has been idle for a while but under the away threshold
        let mut r = obs("10:00:02", Some("a"));
        r.idle_ms = 60_000;
        assert!(e.tick(&r).is_empty());
        assert_eq!(e.state(), State::Tracking);
        assert_eq!(total(&e.finish(t("10:00:12")), "a"), 10);
    }

    /// #326: the web side needs the moment counting stopped (away: the last input) and when it resumed.
    #[test]
    fn asleep_since_marks_away_lock_and_pause() {
        let mut e = Engine::new();
        e.tick(&obs("10:00:00", Some("a")));
        assert_eq!(e.asleep_since(), None);
        // away detected at 10:06:00 after 6 min without input -> stopped at 10:00:00
        let mut away = run(&mut e, "10:00:01", 359, |o, _| app_a(o));
        let mut o = obs("10:06:00", Some("a"));
        o.idle_ms = 6 * 60 * 1000;
        away.extend(e.tick(&o));
        assert_eq!(e.state(), State::Away);
        assert_eq!(e.asleep_since(), Some(t("10:00:00")));
        // still away: unchanged
        let mut o = obs("10:06:01", Some("a"));
        o.idle_ms = 6 * 60 * 1000 + 1000;
        e.tick(&o);
        assert_eq!(e.asleep_since(), Some(t("10:00:00")));
        // input again: counting resumes, no stretch
        e.tick(&obs("10:06:02", Some("a")));
        assert_eq!(e.state(), State::Tracking);
        assert_eq!(e.asleep_since(), None);
        // lock then pause keeps the earliest moment
        let mut l = obs("10:06:03", Some("a"));
        l.locked = true;
        e.tick(&l);
        assert_eq!(e.asleep_since(), Some(t("10:06:03")));
        let mut p = obs("10:06:04", Some("a"));
        p.paused = true;
        e.tick(&p);
        assert_eq!(e.state(), State::Paused);
        assert_eq!(e.asleep_since(), Some(t("10:06:03")));
        e.tick(&obs("10:06:05", Some("a")));
        assert_eq!(e.asleep_since(), None);
    }

    #[test]
    fn suspend_gap_is_reported_for_one_tick() {
        let mut e = Engine::new();
        run(&mut e, "10:00:00", 5, |o, _| app_a(o));
        assert_eq!(e.last_gap(), None);
        e.tick(&obs("11:00:00", Some("a")));
        assert_eq!(e.last_gap(), Some((t("10:00:04"), t("11:00:00"))));
        e.tick(&obs("11:00:01", Some("a")));
        assert_eq!(e.last_gap(), None);
    }

    /// Everything after the last input stays open until there is new input or an away stretch.
    #[test]
    fn time_is_settled_up_to_the_last_input() {
        let mut e = Engine::new();
        let mut at = |now: &str, idle: u64, sound: bool, f: fn(&mut Observation)| {
            let mut o = obs(now, Some("a"));
            (o.idle_ms, o.audio_playing) = (idle, sound);
            f(&mut o);
            e.next_is_late(); // no suspend between the few ticks of this test
            e.tick(&o);
            (e.settled(), e.asleep_since())
        };
        assert_eq!(at("10:00:00", 0, false, |_| {}), (t("10:00:00"), None));
        assert_eq!(at("10:00:30", 900, false, |_| {}), (t("10:00:30"), None), "input just now");
        assert_eq!(at("10:01:00", 20_400, false, |_| {}), (t("10:00:39"), None));
        assert_eq!(at("10:03:00", 140_400, false, |_| {}), (t("10:00:39"), None));
        assert_eq!(at("10:03:10", 0, false, |_| {}), (t("10:03:10"), None), "input again");
        assert_eq!(at("10:08:10", 300_000, false, |_| {}), (t("10:08:10"), Some(t("10:03:10"))), "away");
        assert_eq!(at("10:09:00", 350_000, false, |_| {}), (t("10:09:00"), Some(t("10:03:10"))));
        assert_eq!(at("10:10:00", 0, false, |_| {}), (t("10:10:00"), None));
        // a video: the time with its sound is settled
        for i in 0..Sound::BEGINS as u64 {
            at(&format!("10:14:{:02}", 30 + i), 270_000 + i * 1000, true, |_| {});
        }
        assert_eq!(at("10:16:00", 360_000, true, |_| {}), (t("10:16:00"), None));
        assert_eq!(at("10:16:30", 390_000, false, |_| {}), (t("10:16:00"), None), "a silent moment");
        for i in 0..Sound::TICKS as u64 {
            at(&format!("10:17:{i:02}"), 420_000 + i * 1000, false, |_| {});
        }
        assert_eq!(at("10:17:40", 460_000, false, |_| {}), (t("10:17:40"), Some(t("10:16:00"))), "silent: away");
        assert_eq!(at("10:20:00", 60_000, false, |o| o.sleep_watch = false), (t("10:20:00"), None), "nobody is ever away");
        assert_eq!(at("10:21:00", 30_000, false, |o| o.locked = true).0, t("10:21:00"));
        assert_eq!(at("10:22:00", 90_000, false, |o| o.paused = true).0, t("10:22:00"));
    }

    /// Locked while the tracker was held up: the key press that did it is the end, not the tick that sees it.
    #[test]
    fn a_lock_seen_late_began_with_the_last_input() {
        let late = |idle: u64, f: fn(&mut Observation)| {
            let mut e = Engine::new();
            let mut segs = run(&mut e, "10:00:00", 11, |o, _| app_a(o));
            e.next_is_late();
            let mut o = obs("10:01:30", Some("a"));
            o.idle_ms = idle;
            f(&mut o);
            segs.extend(e.tick(&o));
            (total(&segs, "a"), e.asleep_since())
        };
        assert_eq!(late(60_000, |o| o.locked = true), (30, Some(t("10:00:30"))));
        assert_eq!(late(60_000, |o| o.paused = true), (30, Some(t("10:00:30"))));
        assert_eq!(late(3_600_000, |o| o.locked = true), (10, Some(t("10:00:10"))), "never before the last look");
        assert_eq!(late(60_000, |_| {}).0, 0, "not written yet");
    }

    /// The tracker itself was held up for a while: nobody slept, so nothing is cut out.
    #[test]
    fn a_late_tick_is_not_a_suspend() {
        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 11, |o, _| app_a(o));
        e.next_is_late();
        segs.extend(e.tick(&obs("10:00:50", Some("a"))));
        assert_eq!(e.last_gap(), None);
        e.next_is_late();
        segs.extend(e.tick(&obs("10:01:30", Some("b"))));
        assert_eq!(total(&segs, "a"), 90);
        // only that one tick
        e.tick(&obs("10:05:00", Some("b")));
        assert_eq!(e.last_gap(), Some((t("10:01:30"), t("10:05:00"))));
    }

    #[test]
    fn pause_after_suspend_closes_at_last_tick() {
        let mut e = Engine::new();
        let mut s = run(&mut e, "10:00:00", 11, |o, _| app_a(o));
        // machine slept 10:00:10 -> 11:00:00, pause noticed on the first tick after waking
        let mut p = obs("11:00:00", Some("a"));
        p.paused = true;
        s.extend(e.tick(&p));
        assert_eq!(total(&s, "a"), 10);
        assert_eq!(e.state(), State::Paused);
    }

    /// #79: the away time comes from the settings and can change while running.
    #[test]
    fn away_time_is_configurable() {
        let mut e = Engine::new();
        assert_eq!(e.away_ms(), AWAY_AFTER_MS);
        e.set_away_ms(60_000);
        // idle from 10:00:10; with a 1 min away time it is away at 10:01:10, counted up to the last input
        let mut segs = run(&mut e, "10:00:00", 71, |o, i| {
            app_a(o);
            o.idle_ms = if i > 10 { ((i - 10) * 1000) as u64 } else { 0 };
        });
        assert_eq!(e.state(), State::Away);
        segs.extend(e.finish(t("10:01:11")));
        assert_eq!(total(&segs, "a"), 10);
        // 3 min of silence under a 10 min away time: still counting, in full
        let mut e = Engine::new();
        e.set_away_ms(10 * 60_000);
        let mut segs = run(&mut e, "10:00:00", 400, |o, i| {
            app_a(o);
            o.idle_ms = if i >= 100 { ((i - 100) * 1000) as u64 } else { 0 };
        });
        assert_eq!(e.state(), State::Tracking, "6.6 min idle < 10 min");
        // input again at 10:06:40: everything counts
        segs.extend(e.tick(&obs("10:06:40", Some("a"))));
        segs.extend(e.finish(t("10:06:40")));
        assert_eq!(total(&segs, "a"), 400);
    }

    /// #99: a D3D full-screen game keeps counting without keyboard / mouse input; it does not end an away stretch.
    #[test]
    fn fullscreen_game_is_never_judged_away() {
        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 900, |o, i| {
            app_a(o);
            o.idle_ms = (i * 1000) as u64;
            o.fullscreen = true;
        });
        assert_eq!(e.state(), State::Tracking);
        segs.extend(e.finish(t("10:15:00")));
        assert_eq!(total(&segs, "a"), 900, "flushed every minute up to now, nothing dropped");
        assert!(segs.len() >= 14);

        // already away (not full screen), then a full-screen app shows up: still away until input
        let mut e = Engine::new();
        run(&mut e, "10:00:00", 400, |o, i| {
            app_a(o);
            o.idle_ms = (i * 1000) as u64;
        });
        assert_eq!(e.state(), State::Away);
        let mut o = obs("10:06:40", Some("a"));
        o.idle_ms = 400_000;
        o.fullscreen = true;
        assert!(e.tick(&o).is_empty());
        assert_eq!(e.state(), State::Away);
    }

    /// One session of `a`, one letter per second = its title ('x' and the digits: a new title every second, '_': no
    /// name). Returns the seconds of the app and `A50 B100`, with `?` for other windows.
    fn titled(seconds: &str, away_ms: u64, idle: impl Fn(i64) -> u64) -> (i64, String) {
        let mut e = Engine::new();
        e.set_away_ms(away_ms);
        let letters: Vec<char> = seconds.chars().collect();
        let (mut segs, mut spans) = (Vec::new(), Vec::new());
        for (i, l) in letters.iter().enumerate() {
            let mut o = obs("10:00:00", Some("a"));
            o.now += Duration::seconds(i as i64);
            o.idle_ms = idle(i as i64);
            o.foreground.as_mut().unwrap().title = Some(match l {
                '_' => WindowTitle::default(),
                'x' => format!("x{i}").as_str().into(),
                l => l.to_string().as_str().into(),
            });
            segs.extend(e.tick(&o));
            spans.extend(e.take_titles());
        }
        segs.extend(e.finish(t("10:00:00") + Duration::seconds(letters.len() as i64)));
        spans.extend(e.take_titles());
        let mut at = t("10:00:00");
        let mut row: Vec<(String, i64)> = Vec::new();
        for s in &spans {
            assert_eq!(s.start, at, "no gap and no overlap");
            at += Duration::seconds(s.seconds);
            let name = s.title.as_ref().map_or("?", |t| t.as_str()).to_string();
            match row.last_mut() {
                Some(l) if l.0 == name => l.1 += s.seconds,
                _ => row.push((name, s.seconds)),
            }
        }
        let secs = total(&segs, "a");
        assert_eq!(row.iter().map(|r| r.1).sum::<i64>(), secs, "the windows add up to the app");
        (secs, row.iter().map(|(n, s)| format!("{n}{s}")).collect::<Vec<_>>().join(" "))
    }

    /// `A50 B100` as one letter per second.
    fn letters(text: &str) -> String {
        text.split(' ').map(|p| p[..1].repeat(p[1..].parse().unwrap())).collect()
    }

    #[test]
    fn window_times() {
        let of = |text: &str| titled(&letters(text), AWAY_AFTER_MS, |_| 0).1;
        for (input, want) in [
            ("A50 B100", "A50 B100"),
            ("A30 x1 A30", "A61"),
            ("A30 x2 B40", "A32 B40"),
            ("x2 A60", "A62"),
            ("A2", "A2"),
            ("A1 B2", "B3"),
            ("A59 B2 A39", "A100"),
            ("A59 B10 A31", "A59 B10 A31"),
            ("A20 x120", "A20 ?120"),
            ("A20 x105", "A20 ?105"),
            ("A20 x12 A20", "A20 ?12 A20"),
            ("_30 A30", "?30 A30"),
            ("A3600", "A3600"),
            ("A59 B1", "A60"),
        ] {
            assert_eq!(of(input), want, "{input}");
        }
    }

    #[test]
    fn window_times_while_idle() {
        let since = |from: i64, to: i64| move |i: i64| if i > from && i < to { (i - from) as u64 * 1000 } else { 0 };
        // away after a minute: what came up after the last input does not count
        assert_eq!(titled(&letters("A120 B80"), 60_000, since(100, 999)), (100, "A100".into()));
        assert_eq!(titled(&letters("A120 B80"), 300_000, since(100, 150)), (200, "A120 B80".into()));
    }

    /// 59 s, then another title for the last second before the write: it is decided when the session ends, with no
    /// more app time to write.
    #[test]
    fn a_title_can_come_without_a_segment() {
        let mut e = Engine::new();
        let see = |e: &mut Engine, i: i64, title: &str| {
            let mut o = obs("10:00:00", Some("a"));
            o.now += Duration::seconds(i);
            o.foreground.as_mut().unwrap().title = Some(title.into());
            e.tick(&o)
        };
        for i in 0..59 {
            see(&mut e, i, "A");
        }
        see(&mut e, 59, "B");
        assert_eq!(see(&mut e, 60, "B").len(), 1);
        let first = e.take_titles();
        assert_eq!((first.len(), first[0].seconds), (1, 59));
        assert!(e.finish(t("10:01:00")).is_empty());
        let rest = e.take_titles();
        assert_eq!((rest.len(), rest[0].seconds, rest[0].title.clone()), (1, 1, Some("A".into())));
    }

    #[test]
    fn titles_never_change_the_app_time() {
        let mut seed = 7u64;
        let mut next = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        for round in 0..300 {
            let (mut with, mut without) = (Engine::new(), Engine::new());
            let (mut segs, mut windows) = (0, 0);
            let (mut now, mut idle, mut app, mut title) = (t("10:00:00"), 0u64, 0, 0);
            for _ in 0..400 {
                now += Duration::seconds(if next(150) == 0 { 40 } else { 1 });
                idle = if next(40) == 0 { 0 } else { idle + 1000 };
                if next(60) == 0 {
                    app = next(3);
                }
                if next(6) == 0 {
                    title = next(5);
                }
                let mut o = obs("10:00:00", (app < 2).then_some(["a", "b"][app as usize % 2]));
                (o.now, o.idle_ms, o.audio_playing) = (now, idle, idle > 60_000 && next(3) > 0);
                (o.locked, o.paused) = (next(90) == 0, next(120) == 0);
                let plain = without.tick(&o);
                if let Some(f) = &mut o.foreground {
                    f.title = Some(if title == 0 { WindowTitle::default() } else { title.to_string().as_str().into() });
                }
                let s = with.tick(&o);
                assert_eq!(s, plain, "round {round}");
                segs += s.iter().map(|s| s.seconds).sum::<i64>();
                windows += with.take_titles().iter().map(|s| s.seconds).sum::<i64>();
                assert!(windows <= segs);
            }
            segs += with.finish(now).iter().map(|s| s.seconds).sum::<i64>();
            windows += with.take_titles().iter().map(|s| s.seconds).sum::<i64>();
            assert_eq!(windows, segs, "round {round}");
        }
    }

    #[test]
    fn titles_can_be_switched_while_an_app_is_in_front() {
        let mut e = Engine::new();
        let mut segs = run(&mut e, "10:00:00", 150, |o, i| {
            app_a(o);
            if !(20..100).contains(&i) {
                o.foreground.as_mut().unwrap().title = Some("A".into());
            }
        });
        segs.extend(e.finish(t("10:02:30")));
        assert_eq!(total(&segs, "a"), 150);
        let spans = e.take_titles();
        assert!(spans.iter().all(|s| s.start >= t("10:01:40")), "what was not written when it was switched off is dropped");
        assert_eq!(spans.iter().map(|s| s.seconds).sum::<i64>(), 50);
    }

    /// Slot 0 holds a controller with these buttons pressed, the other slots are empty.
    fn pad(slot: u32, buttons: u16) -> Option<PadState> {
        (slot == 0).then_some(PadState { buttons, ..Default::default() })
    }

    /// #99: controller states that change count as input; empty slots are throttled; keyboard input resets the watch.
    #[test]
    fn gamepad_activity_counts_as_input() {
        let mut w = PadWatch::new();
        let reads = std::cell::RefCell::new(Vec::<u32>::new());
        // keyboard in use: no XInput calls at all
        assert_eq!(w.idle_ms(1_000, 4_000, |s| { reads.borrow_mut().push(s); pad(s, 0) }), 4_000);
        assert!(reads.borrow().is_empty());
        // a few seconds idle: polling starts, the first read is only the baseline
        let base = PadWatch::START_MS;
        assert_eq!(w.idle_ms(10_000, base, |s| { reads.borrow_mut().push(s); pad(s, 0) }), base);
        assert_eq!(*reads.borrow(), [0, 1, 2, 3]);
        // button pressed: input at 11 s
        reads.borrow_mut().clear();
        assert_eq!(w.idle_ms(11_000, base + 1_000, |s| { reads.borrow_mut().push(s); pad(s, 1) }), 0);
        assert_eq!(*reads.borrow(), [0], "empty slots wait 10 s");
        // no change: idle grows from the last pad input
        assert_eq!(w.idle_ms(14_000, base + 4_000, |s| pad(s, 1)), 3_000);
        // empty slots are read again after 10 s
        reads.borrow_mut().clear();
        w.idle_ms(20_000, base + 10_000, |s| { reads.borrow_mut().push(s); pad(s, 1) });
        assert_eq!(*reads.borrow(), [0, 1, 2, 3]);
        // keyboard back: reset; the next stretch starts from a fresh baseline (an old change is not input)
        assert_eq!(w.idle_ms(30_000, 0, |s| pad(s, 1)), 0);
        assert_eq!(w.idle_ms(40_000, base, |s| pad(s, 2)), base);
        // controller unplugged: no input, idle is the keyboard idle again
        let mut w = PadWatch::new();
        assert_eq!(w.idle_ms(0, base, |_| None), base);
        assert_eq!(w.idle_ms(1_000, base + 1_000, |_| None), base + 1_000);
    }

    /// A controller lying on the desk reports slightly different values all the time: that is not input.
    #[test]
    fn resting_gamepad_is_not_input() {
        let mut w = PadWatch::new();
        let rest = |i: i64| PadState {
            triggers: [(i % 3) as u8, 0],
            sticks: [(900 + (i % 7) as i16 * 40, -1200), (-(i % 5) as i16 * 100, 3000)],
            ..Default::default()
        };
        for i in 5..400i64 {
            let ms = i as u64 * 1000;
            assert_eq!(w.idle_ms(ms, ms, |s| (s == 0).then(|| rest(i))), ms);
        }
        // the stick pushed out of the dead zone, then a trigger pulled: input
        let pushed = PadState { sticks: [(20_000, 0), (0, 0)], ..Default::default() };
        assert_eq!(w.idle_ms(400_000, 400_000, |s| (s == 0).then_some(pushed)), 0);
        assert_eq!(w.idle_ms(401_000, 401_000, |s| (s == 0).then_some(PadState { triggers: [0, 200], ..pushed })), 0);
        // corners do not overflow
        assert_eq!(PadState { sticks: [(i16::MIN, i16::MIN); 2], ..Default::default() }.without_noise().sticks[0], (i16::MIN, i16::MIN));
    }

    /// End to end with the engine: a gamer using only the controller is never away.
    #[test]
    fn gamepad_keeps_session_alive() {
        let mut e = Engine::new();
        let mut w = PadWatch::new();
        let mut segs = Vec::new();
        for i in 0..900i64 {
            let mut o = obs("10:00:00", Some("game"));
            o.now += Duration::seconds(i);
            // a button changes every 20 s
            o.idle_ms = w.idle_ms(i as u64 * 1000, i as u64 * 1000, |s| pad(s, (i / 20) as u16));
            segs.extend(e.tick(&o));
        }
        assert_eq!(e.state(), State::Tracking);
        segs.extend(e.finish(t("10:15:00")));
        assert_eq!(total(&segs, "game"), 900);
    }

    /// Constant controller play with a short pause exactly around the away time: idle counts from the last gamepad
    /// input, not from the last key press.
    #[test]
    fn gamepad_pause_at_the_away_time_is_not_away() {
        let mut e = Engine::new();
        let mut w = PadWatch::new();
        let mut segs = Vec::new();
        for i in 0..900i64 {
            let mut o = obs("10:00:00", Some("game"));
            o.now += Duration::seconds(i);
            let p = if (292..=304).contains(&i) { 291 } else { i };
            o.idle_ms = w.idle_ms(i as u64 * 1000, i as u64 * 1000, |s| pad(s, p as u16));
            segs.extend(e.tick(&o));
            assert_eq!(e.state(), State::Tracking, "second {i}");
        }
        segs.extend(e.finish(t("10:15:00")));
        assert_eq!(total(&segs, "game"), 900);
    }

    /// A video under a long away time is written every minute, not only once the away time is reached, and stays
    /// counted when it ends before that.
    #[test]
    fn sound_before_the_away_time_is_written_as_it_plays() {
        let mut e = Engine::new();
        e.set_away_ms(30 * 60_000);
        // no input from 10:00:00 on, sound until 10:20:00
        let playing = |o: &mut Observation, i: i64| {
            app_a(o);
            o.idle_ms = (i * 1000) as u64;
            o.audio_playing = o.idle_ms >= SAMPLE_FROM_MS && i < 1200;
        };
        let mut segs = run(&mut e, "10:00:00", 600, playing);
        assert!(segs.len() >= 8 && total(&segs, "a") >= 530, "{} segments, {} s", segs.len(), total(&segs, "a"));
        // silence from 10:20:00: away at 10:30:00, the video stays, the silent minutes do not count
        segs.extend(run(&mut e, "10:10:00", 1201, |o, i| playing(o, i + 600)));
        assert_eq!(e.state(), State::Away);
        let counted = total(&segs, "a");
        assert!((1140..=1200).contains(&counted), "{counted}");
        assert_eq!(e.asleep_since(), Some(t("10:00:00") + Duration::seconds(counted)), "browser time is cut at the same moment");
    }

    /// Nobody touches the PC from 10:00:00 on. `heard`: which seconds have sound.
    fn listening(e: &mut Engine, to: i64, heard: impl Fn(i64) -> bool) -> Vec<Segment> {
        run(e, "10:00:00", to, |o, i| {
            app_a(o);
            o.idle_ms = (i * 1000) as u64;
            o.audio_playing = o.idle_ms >= SAMPLE_FROM_MS && heard(i);
        })
    }

    /// #459: a tick that hears nothing in the middle of a song, and the pause before the next one.
    #[test]
    fn silent_moments_of_music_are_no_absence() {
        let mut e = Engine::new();
        e.set_away_ms(60_000);
        for i in 0..1800 {
            let mut o = obs("10:00:00", Some("a"));
            o.now += Duration::seconds(i);
            o.idle_ms = (i * 1000) as u64;
            // every fourth tick is silent, and 12 s after every 4 min
            o.audio_playing = o.idle_ms >= SAMPLE_FROM_MS && i % 4 != 0 && i % 240 >= 12;
            e.tick(&o);
            assert_eq!(e.state(), State::Tracking, "second {i}");
        }
        assert!((t("10:30:00") - e.settled()).num_seconds() <= 3);
        // the music ends: the silence after it does not count
        let end = e.settled();
        let mut o = obs("10:30:00", Some("a"));
        for i in 0..40 {
            (o.now, o.idle_ms) = (t("10:30:00") + Duration::seconds(i), (1800 + i) as u64 * 1000);
            e.tick(&o);
        }
        assert_eq!((e.state(), e.asleep_since()), (State::Away, Some(end)));
    }

    /// #459: music that comes back while nobody has touched anything counts again; a notification does not.
    #[test]
    fn lasting_sound_ends_an_absence() {
        let play = |wakes: bool, heard: fn(i64) -> bool| {
            let mut e = Engine::new();
            e.set_away_ms(60_000);
            e.set_sound_wakes(wakes);
            let mut segs = listening(&mut e, 600, heard);
            let state = e.state();
            segs.extend(e.finish(t("10:10:00")));
            (state, total(&segs, "a"))
        };
        let (state, secs) = play(true, |i| i >= 300);
        assert_eq!(state, State::Tracking);
        assert!((285..=300).contains(&secs), "{secs}");
        assert_eq!(play(false, |i| i >= 300), (State::Away, 0), "1.x");
        assert_eq!(play(true, |i| i >= 300 && i % 30 < 5), (State::Away, 0), "a chat");
    }

    /// A film goes on while the clock is set, after a sleep, and when Tai starts in the middle of it.
    #[test]
    fn sound_goes_on_after_a_gap() {
        for wakes in [true, false] {
            for (jump, silent) in [(-2, false), (-2, true), (3600, false), (3600, true)] {
                let mut e = Engine::new();
                e.set_sound_wakes(wakes);
                listening(&mut e, 2400, |_| true);
                let last = e.settled();
                for i in 0..60 {
                    let mut o = obs("10:40:00", Some("a"));
                    o.now += Duration::seconds(jump + i);
                    o.idle_ms = (2400 + i) as u64 * 1000;
                    o.audio_playing = !(silent && i == 0);
                    e.tick(&o);
                    assert_eq!((e.state(), e.asleep_since()), (State::Tracking, None), "{wakes} {jump} {silent}, second {i}");
                    assert!(e.settled() >= last.min(o.now), "{jump} {silent}, second {i}");
                }
            }
            let mut e = Engine::new();
            e.set_sound_wakes(wakes);
            let mut o = obs("10:40:00", Some("a"));
            (o.idle_ms, o.audio_playing) = (2_400_000, true);
            e.tick(&o);
            assert_eq!(e.state(), State::Tracking);
        }
    }

    /// Two hours of sound without a touch: nobody listens any more, also not to what comes after a pause.
    #[test]
    fn sound_counts_for_two_hours() {
        let mut e = Engine::new();
        let mut segs = listening(&mut e, 4 * 3600, |i| !(8000..8100).contains(&i));
        assert_eq!(e.state(), State::Away);
        let secs = total(&segs, "a");
        assert!((AUDIO_AWAY_AFTER..=AUDIO_AWAY_AFTER + 301).contains(&secs), "{secs}");
        // somebody is there again
        e.next_is_late();
        segs.extend(e.tick(&obs("14:00:00", Some("a"))));
        assert_eq!((e.state(), total(&segs, "a")), (State::Tracking, secs));
    }

    /// Notification sounds (3 s every half minute, 60 s in all) while silently idle add nothing.
    #[test]
    fn short_sounds_do_not_count_idle_minutes() {
        let mut e = Engine::new();
        e.set_away_ms(10 * 60_000);
        let mut segs = run(&mut e, "10:00:00", 701, |o, i| {
            app_a(o);
            o.idle_ms = if i > 100 { ((i - 100) * 1000) as u64 } else { 0 };
            o.audio_playing = o.idle_ms >= SAMPLE_FROM_MS && i % 30 < 3 && i < 690;
        });
        assert_eq!(e.state(), State::Away);
        assert_eq!(e.asleep_since(), Some(t("10:01:40")));
        segs.extend(e.finish(t("10:11:41")));
        assert_eq!(total(&segs, "a"), 100);
    }
}
