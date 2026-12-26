//! `/player` requests made for lists, not for a video being opened
//! (lib/youtube_player_probe.dart `_waitForPlayback`, `_backgroundAnswered`;
//! docs/specs/explore-language.md, "Asking YouTube"). YouTube answers who
//! asks too much with "Sign in to confirm you're not a bot", playback
//! included, so they start at least [SPACING] apart, wait while a video
//! starts, and rest for [REST] after [REFUSED_MOST] such answers in a row.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::cooldowns;

const SPACING: Duration = Duration::from_millis(15);
/// How long after a video's start was answered none is asked.
const AFTER_START: Duration = Duration::from_secs(3);
/// How often a lookup looks whether the start is over.
const LOOK_AGAIN: Duration = Duration::from_millis(200);
const REFUSED_MOST: u32 = 5;
const REST: Duration = Duration::from_secs(600);
/// The pause's name in the file shared with the Flutter app.
const PAUSE: &str = "listLookups";

struct Gate {
    /// Videos being started now, and when the last start ended.
    starts: usize,
    started: Option<Instant>,
    /// When the next lookup may go.
    next: Option<Instant>,
    /// Lookups in a row YouTube took for a bot's.
    refused: u32,
}

static GATE: Mutex<Gate> = Mutex::new(Gate {
    starts: 0,
    started: None,
    next: None,
    refused: 0,
});

fn gate() -> MutexGuard<'static, Gate> {
    GATE.lock().expect("lock poisoned by a panic")
}

/// What a lookup does next.
#[derive(Debug, PartialEq)]
enum Turn {
    /// A video starts: look again after this long.
    Wait(Duration),
    /// The lookup's own turn comes in this long.
    Go(Duration),
}

impl Gate {
    fn turn(&mut self, now: Instant) -> Turn {
        if self.starts > 0 {
            return Turn::Wait(LOOK_AGAIN);
        }
        if let Some(free) = self.started.map(|at| at + AFTER_START)
            && now < free
        {
            return Turn::Wait(free - now);
        }
        let at = self.next.map_or(now, |next| next.max(now));
        self.next = Some(at + SPACING);
        Turn::Go(at - now)
    }

    /// Counts an answer; whether it was one refusal too many.
    fn answered(&mut self, bot: bool) -> bool {
        self.refused = if bot { self.refused + 1 } else { 0 };
        if self.refused < REFUSED_MOST {
            return false;
        }
        self.refused = 0;
        true
    }
}

/// A video being started; lookups wait until it is dropped.
pub(crate) struct Starting;

pub(crate) fn starting() -> Starting {
    gate().starts += 1;
    Starting
}

impl Drop for Starting {
    fn drop(&mut self) {
        let mut gate = gate();
        gate.starts = gate.starts.saturating_sub(1);
        gate.started = Some(Instant::now());
    }
}

/// Whether lookups rest for now.
pub(crate) fn resting() -> bool {
    cooldowns::until(PAUSE).is_some()
}

/// Waits for a lookup's turn; false when none is to be asked for now.
pub(crate) async fn turn() -> bool {
    while !resting() {
        let turn = gate().turn(Instant::now());
        match turn {
            Turn::Wait(for_) => tokio::time::sleep(for_).await,
            Turn::Go(in_) => {
                tokio::time::sleep(in_).await;
                // A start or a refusal may have come meanwhile.
                if gate().starts == 0 {
                    return !resting();
                }
            }
        }
    }
    false
}

/// Counts a lookup's answer, `bot` when YouTube took it for a bot's.
pub(crate) fn answered(bot: bool) {
    if !gate().answered(bot) {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    cooldowns::set(PAUSE, Some(now + REST.as_millis() as i64));
    crate::app_warn!(
        "YouTube took {REFUSED_MOST} lookups in a row for a bot's; lookups for lists rest {} minutes so playback is not refused too",
        REST.as_secs() / 60
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Gate {
        Gate {
            starts: 0,
            started: None,
            next: None,
            refused: 0,
        }
    }

    #[test]
    fn lookups_go_one_after_another() {
        let (mut gate, now) = (open(), Instant::now());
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
        let (mut gate, now) = (open(), Instant::now());
        gate.starts = 1;
        assert_eq!(gate.turn(now), Turn::Wait(LOOK_AGAIN));
        gate.starts = 0;
        gate.started = Some(now);
        assert_eq!(gate.turn(now), Turn::Wait(AFTER_START));
        assert_eq!(gate.turn(now + AFTER_START), Turn::Go(Duration::ZERO));
    }

    #[test]
    fn five_refusals_in_a_row_are_too_many() {
        let mut gate = open();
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
}
