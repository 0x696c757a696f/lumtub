//! When the bell counts the account's new notifications
//! (lib/youtube_notifications.dart `NotificationBell`): every quarter hour
//! while the window shows, later after failures, one count at a time. The
//! page holds the timer and does the asking.

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;

/// How often the count is asked, in milliseconds (PERFORMANCE.md).
const EVERY: f64 = 15.0 * 60.0 * 1000.0;
/// The longest wait after failures.
const LONGEST: f64 = 2.0 * 60.0 * 60.0 * 1000.0;

struct State {
    visible: bool,
    counting: bool,
    failures: u32,
    /// When the count was last asked; 0 for not yet.
    asked: f64,
    /// Goes up when what was read is forgotten or read again, so a late
    /// reply is dropped.
    generation: u32,
}

impl State {
    const NEW: State = State {
        visible: true,
        counting: false,
        failures: 0,
        asked: 0.0,
        generation: 0,
    };

    fn update(&mut self, available: bool, counts: bool, pending: bool, now: f64) -> BellStep {
        let mut step = BellStep::default();
        if !available || !counts {
            self.asked = 0.0;
            self.failures = 0;
            if !available {
                self.generation += 1;
                step.forget = true;
            }
            step.clear_unseen = true;
            step.stop = true;
        } else if !self.visible {
            step.stop = true;
        } else if !pending && !self.counting {
            let since = now - self.asked;
            if self.asked == 0.0 || since >= EVERY {
                step.count = true;
            } else {
                step.wait = Some(EVERY - since);
            }
        }
        step
    }

    fn start(&mut self, available: bool, counts: bool, unlocked: bool, now: f64) -> BellCount {
        let mut count = BellCount::default();
        if self.counting || !available || !self.visible || !counts {
            return count;
        }
        if unlocked {
            self.counting = true;
            count.generation = Some(f64::from(self.generation));
        } else {
            self.asked = now;
            count.wait = Some(EVERY);
        }
        count
    }

    fn done(&mut self, available: bool, counts: bool, now: f64, jitter: f64) -> Option<f64> {
        self.counting = false;
        self.asked = now;
        (available && self.visible && counts).then(|| wait(self.failures, jitter))
    }
}

/// The wait after a count: [EVERY], doubled for each failure in a row up to
/// [LONGEST], with a tenth more or less of `jitter` (-1 to 1).
fn wait(failures: u32, jitter: f64) -> f64 {
    let base = if failures == 0 {
        EVERY
    } else {
        (EVERY * f64::from(1u32 << failures.min(8))).min(LONGEST)
    };
    (base + base * 0.1 * jitter).round()
}

static STATE: Mutex<State> = Mutex::new(State::NEW);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

fn now() -> (f64, f64) {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let jitter = f64::from(since.subsec_micros() % 2001) / 1000.0 - 1.0;
    (since.as_millis() as f64, jitter)
}

/// What the page does after the sign-in, the setting or the window changed.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct BellStep {
    /// Forget the list read and the count.
    pub forget: bool,
    pub clear_unseen: bool,
    /// Stop the timer.
    pub stop: bool,
    /// Count now.
    pub count: bool,
    /// Count after this many milliseconds.
    pub wait: Option<f64>,
}

/// A count about to start.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct BellCount {
    /// Ask YouTube; the list's generation the answer is for.
    pub generation: Option<f64>,
    /// Nothing is asked yet: count again after this many milliseconds.
    pub wait: Option<f64>,
}

/// The bell's schedule.
#[module]
pub struct NoticeBell;

#[module]
impl NoticeBell {
    /// Whether the window shows; true when that changed.
    pub fn set_visible(visible: bool) -> bool {
        let mut state = state();
        let changed = state.visible != visible;
        state.visible = visible;
        changed
    }

    /// The bell shows (`available`), its count is on (`counts`), and a
    /// timer is `pending`.
    pub fn update(available: bool, counts: bool, pending: bool) -> BellStep {
        state().update(available, counts, pending, now().0)
    }

    /// Starts a count, once the sign-in was opened (`unlocked`).
    pub fn start(available: bool, counts: bool, unlocked: bool) -> BellCount {
        state().start(available, counts, unlocked, now().0)
    }

    /// The count of `generation` was answered; whether to show it.
    pub fn answered(generation: f64, counts: bool) -> bool {
        let mut state = state();
        let current = generation == f64::from(state.generation) && counts;
        if current {
            state.failures = 0;
        }
        current
    }

    /// The count could not be read.
    pub fn failed() {
        state().failures += 1;
    }

    /// The count ended; how long until the next one.
    pub fn done(available: bool, counts: bool) -> Option<f64> {
        let (now, jitter) = now();
        state().done(available, counts, now, jitter)
    }

    /// The list is opened afresh: earlier replies are dropped.
    pub fn reopen() {
        state().generation += 1;
    }

    /// The generation of the list being read.
    pub fn generation() -> f64 {
        f64::from(state().generation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_double_the_wait_up_to_two_hours() {
        assert_eq!(wait(0, 0.0), EVERY);
        assert_eq!(wait(1, 0.0), 2.0 * EVERY);
        assert_eq!(wait(3, 0.0), LONGEST);
        assert_eq!(wait(40, 0.0), LONGEST);
        assert_eq!(wait(0, 1.0), 990_000.0);
        assert_eq!(wait(0, -1.0), 810_000.0);
    }

    #[test]
    fn one_count_at_a_time_while_shown() {
        let mut s = State::NEW;
        assert!(s.update(true, true, false, 1000.0).count);
        let count = s.start(true, true, true, 1000.0);
        assert_eq!(count.generation, Some(0.0));
        assert_eq!(s.start(true, true, true, 1000.0), BellCount::default());
        assert_eq!(s.update(true, true, false, 1000.0), BellStep::default());
        assert_eq!(s.done(true, true, 2000.0, 0.0), Some(EVERY));
        assert_eq!(
            s.update(true, true, false, 3000.0).wait,
            Some(EVERY - 1000.0)
        );
        s.visible = false;
        assert!(s.update(true, true, false, 3000.0).stop);
        assert_eq!(s.start(true, true, true, 3000.0), BellCount::default());
    }

    #[test]
    fn a_shut_sign_in_waits_and_signing_out_forgets() {
        let mut s = State::NEW;
        assert_eq!(s.start(true, true, false, 5.0).wait, Some(EVERY));
        let off = s.update(true, false, false, 5.0);
        assert!(off.clear_unseen && off.stop && !off.forget);
        let out = s.update(false, true, false, 5.0);
        assert!(out.forget && s.generation == 1 && s.asked == 0.0);
    }
}
