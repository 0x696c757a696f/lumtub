//! When a `/player` request made for a list, not for a video being opened,
//! may go (docs/specs/explore-language.md, "Asking YouTube"). YouTube
//! answers who asks too much with "Sign in to confirm you're not a bot",
//! playback included, so these lookups start at least [SPACING] apart,
//! pause for [PAUSE] after each [BURST] (as NewPipe does when it refreshes
//! its feed), wait while a video starts, are [HOURLY] an hour at most, and
//! rest for [REST] after YouTube refused [REFUSED_MOST] videos in a row.
//!
//! Each call takes constant time, amortised; the hour's lookups held are
//! [HOURLY] times at most.

use std::collections::VecDeque;
use std::os::raw::c_char;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::taste::give_json;

pub const SPACING: Duration = Duration::from_millis(15);
/// Lookups in a row before a pause, and how long it is.
pub const BURST: usize = 50;
pub const PAUSE: Duration = Duration::from_secs(6);
/// How long after a video's start was answered none is asked.
pub const AFTER_START: Duration = Duration::from_secs(3);
/// How often a lookup looks whether the start is over.
pub const LOOK_AGAIN: Duration = Duration::from_millis(200);
/// Videos refused in a row before lookups rest. A refused video is not
/// asked about again, as another app or whole: it once counted up to six
/// times, so that one video stopped every lookup.
pub const REFUSED_MOST: u32 = 5;
pub const REST: Duration = Duration::from_secs(600);
/// Lookups an hour. yt-dlp's wiki gives about 1000 page and player
/// requests an hour for a visitor who is not signed in; playback, whose
/// starts are not counted here, keeps the rest.
pub const HOURLY: usize = 800;
const HOUR: Duration = Duration::from_secs(3600);

/// The lookups of one running app.
#[derive(Debug, Default)]
pub struct Gate {
    /// Videos being started now, and when the last start ended.
    starts: usize,
    started: Option<Instant>,
    /// When the next lookup may go.
    next: Option<Instant>,
    /// Lookups since the last pause.
    burst: usize,
    /// Videos in a row YouTube refused.
    refused: u32,
    /// When each lookup of the last hour went, the oldest first.
    asked: VecDeque<Instant>,
}

/// What a lookup does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    /// A video starts: look again after this long.
    Wait(Duration),
    /// The lookup's own turn comes in this long.
    Go(Duration),
    /// The hour's lookups are used up: none is to be asked.
    Spent,
}

impl Gate {
    pub fn turn(&mut self, now: Instant) -> Turn {
        if self.starts > 0 {
            return Turn::Wait(LOOK_AGAIN);
        }
        if let Some(free) = self.started.map(|at| at + AFTER_START)
            && now < free
        {
            return Turn::Wait(free - now);
        }
        if self.spent(now) {
            return Turn::Spent;
        }
        // A quiet spell as long as the pause counts as one.
        if self.next.is_some_and(|next| now >= next + PAUSE) {
            self.burst = 0;
        }
        let at = self.next.map_or(now, |next| next.max(now));
        self.burst += 1;
        self.next = Some(if self.burst == BURST {
            self.burst = 0;
            at + PAUSE
        } else {
            at + SPACING
        });
        self.asked.push_back(at);
        Turn::Go(at - now)
    }

    /// Whether the hour's lookups are used up.
    pub fn spent(&mut self, now: Instant) -> bool {
        while self.asked.front().is_some_and(|at| *at + HOUR <= now) {
            self.asked.pop_front();
        }
        self.asked.len() >= HOURLY
    }

    /// A video starts, until [Gate::started].
    pub fn start(&mut self) {
        self.starts += 1;
    }

    /// A start was answered.
    pub fn started(&mut self, now: Instant) {
        self.starts = self.starts.saturating_sub(1);
        self.started = Some(now);
    }

    /// Whether a video is being started.
    pub fn starting(&self) -> bool {
        self.starts > 0
    }

    /// Counts a video's answer, `bot` when YouTube took the lookup for a
    /// bot's; whether that was one refusal too many, for a [REST].
    pub fn answered(&mut self, bot: bool) -> bool {
        self.refused = if bot { self.refused + 1 } else { 0 };
        if self.refused < REFUSED_MOST {
            return false;
        }
        self.refused = 0;
        true
    }
}

/// A [Gate] behind a lock, as Dart holds it.
pub struct SharedGate(Mutex<Gate>);

impl SharedGate {
    fn lock(&self) -> MutexGuard<'_, Gate> {
        self.0.lock().expect("lock poisoned by a panic")
    }
}

/// [Turn] in milliseconds, one field set.
#[derive(Serialize)]
struct TurnAnswer {
    #[serde(skip_serializing_if = "Option::is_none")]
    wait: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    go: Option<u64>,
}

/// Milliseconds, rounded up: a timer that ends early would only ask again.
fn millis(d: Duration) -> u64 {
    d.as_micros().div_ceil(1000) as u64
}

/// A gate for lookups. Free it with [lumtub_lookups_free].
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_lookups_new() -> *mut SharedGate {
    Box::into_raw(Box::new(SharedGate(Mutex::default())))
}

/// Frees what [lumtub_lookups_new] returned.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new], and is freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_free(gate: *mut SharedGate) {
    if !gate.is_null() {
        // SAFETY: `gate` is non-null here and, per this function's `# Safety`, came from
        // `lumtub_lookups_new` and is freed once.
        drop(unsafe { Box::from_raw(gate) });
    }
}

/// What the next lookup does, as JSON: `{"go": ms}`, `{"wait": ms}` to
/// look again then, or `{}` when none is to be asked. Free the answer with
/// `lumtub_string_free`.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new] and is not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_turn(gate: *const SharedGate) -> *mut c_char {
    // SAFETY: `gate` is null (`as_ref` gives None) or a live pointer from `lumtub_lookups_new`.
    let turn = unsafe { gate.as_ref() }.map_or(Turn::Spent, |g| g.lock().turn(Instant::now()));
    let (wait, go) = match turn {
        Turn::Wait(for_) => (Some(millis(for_)), None),
        Turn::Go(in_) => (None, Some(millis(in_))),
        Turn::Spent => (None, None),
    };
    give_json(&TurnAnswer { wait, go })
}

/// A video starts (`begins`), or its start was answered.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new] and is not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_start(gate: *const SharedGate, begins: bool) {
    // SAFETY: `gate` is null (`as_ref` gives None) or a live pointer from `lumtub_lookups_new`.
    let Some(gate) = (unsafe { gate.as_ref() }) else {
        return;
    };
    if begins {
        gate.lock().start();
    } else {
        gate.lock().started(Instant::now());
    }
}

/// Whether a video is being started.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new] and is not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_starting(gate: *const SharedGate) -> bool {
    // SAFETY: `gate` is null (`as_ref` gives None) or a live pointer from `lumtub_lookups_new`.
    unsafe { gate.as_ref() }.is_some_and(|g| g.lock().starting())
}

/// Whether the hour's lookups are used up.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new] and is not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_spent(gate: *const SharedGate) -> bool {
    // SAFETY: `gate` is null (`as_ref` gives None) or a live pointer from `lumtub_lookups_new`.
    unsafe { gate.as_ref() }.is_some_and(|g| g.lock().spent(Instant::now()))
}

/// Counts a video's answer, `bot` when YouTube took the lookup for a
/// bot's: how many milliseconds lookups rest from now on, 0 for not at all.
///
/// # Safety
/// `gate` is null or came from [lumtub_lookups_new] and is not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lookups_answered(gate: *const SharedGate, bot: bool) -> u64 {
    // SAFETY: `gate` is null (`as_ref` gives None) or a live pointer from `lumtub_lookups_new`.
    let rests = unsafe { gate.as_ref() }.is_some_and(|g| g.lock().answered(bot));
    if rests { millis(REST) } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups_go_one_after_another() {
        let (mut gate, now) = (Gate::default(), Instant::now());
        assert_eq!(gate.turn(now), Turn::Go(Duration::ZERO));
        assert_eq!(gate.turn(now), Turn::Go(SPACING));
        assert_eq!(gate.turn(now), Turn::Go(SPACING * 2));
        assert_eq!(
            gate.turn(now + Duration::from_secs(1)),
            Turn::Go(Duration::ZERO)
        );
    }

    #[test]
    fn lookups_wait_for_a_video_that_starts() {
        let (mut gate, now) = (Gate::default(), Instant::now());
        gate.start();
        assert!(gate.starting());
        assert_eq!(gate.turn(now), Turn::Wait(LOOK_AGAIN));
        gate.started(now);
        assert_eq!(gate.turn(now), Turn::Wait(AFTER_START));
        assert_eq!(gate.turn(now + AFTER_START), Turn::Go(Duration::ZERO));
    }

    #[test]
    fn five_refusals_in_a_row_are_too_many() {
        let mut gate = Gate::default();
        for _ in 0..4 {
            assert!(!gate.answered(true));
        }
        assert!(!gate.answered(false));
        for _ in 0..4 {
            assert!(!gate.answered(true));
        }
        assert!(gate.answered(true));
        assert!(!gate.answered(true));
    }

    #[test]
    fn lookups_pause_after_a_burst() {
        let (mut gate, now) = (Gate::default(), Instant::now());
        let last = SPACING * (BURST as u32 - 1);
        for _ in 1..BURST {
            gate.turn(now);
        }
        assert_eq!(gate.turn(now), Turn::Go(last));
        assert_eq!(gate.turn(now), Turn::Go(last + PAUSE));
        assert_eq!(gate.turn(now), Turn::Go(last + PAUSE + SPACING));
        // After a quiet spell a whole burst goes again.
        let later = now + PAUSE * 3;
        for _ in 1..BURST {
            gate.turn(later);
        }
        assert_eq!(gate.turn(later), Turn::Go(last));
    }

    #[test]
    fn an_hour_has_so_many_lookups() {
        let (mut gate, now) = (Gate::default(), Instant::now());
        for _ in 0..HOURLY {
            assert!(matches!(gate.turn(now), Turn::Go(_)));
        }
        assert_eq!(gate.turn(now), Turn::Spent);
        assert!(gate.spent(now + HOUR - Duration::from_secs(1)));
        let later = now + HOUR + (SPACING * BURST as u32 + PAUSE) * (HOURLY / BURST) as u32;
        assert_eq!(gate.turn(later), Turn::Go(Duration::ZERO));
        assert_eq!(gate.asked.len(), 1);
    }

    #[test]
    fn the_gate_is_asked_from_outside() {
        let gate = lumtub_lookups_new();
        // SAFETY: `gate` came from `lumtub_lookups_new` and is freed once, at the end; each answer
        // came from `CString::into_raw` and is taken back once.
        unsafe {
            let turn = || {
                std::ffi::CString::from_raw(lumtub_lookups_turn(gate))
                    .into_string()
                    .unwrap()
            };
            assert_eq!(turn(), r#"{"go":0}"#);
            lumtub_lookups_start(gate, true);
            assert!(lumtub_lookups_starting(gate));
            assert_eq!(turn(), r#"{"wait":200}"#);
            lumtub_lookups_start(gate, false);
            assert!(!lumtub_lookups_starting(gate));
            assert!(turn().starts_with(r#"{"wait":"#));
            assert!(!lumtub_lookups_spent(gate));
            for _ in 0..4 {
                assert_eq!(lumtub_lookups_answered(gate, true), 0);
            }
            assert_eq!(lumtub_lookups_answered(gate, true), 600_000);
            lumtub_lookups_free(gate);
            assert!(!lumtub_lookups_starting(std::ptr::null()));
        }
    }
}
