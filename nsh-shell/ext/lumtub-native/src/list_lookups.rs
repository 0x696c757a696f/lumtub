//! `/player` requests made for lists, not for a video being opened: when
//! they may go is the Rust core's to say ([lumtub_discover::list_lookups]);
//! here they wait for it, and rest under the name the Flutter app's file of
//! pauses shares.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use lumtub_discover::list_lookups::{Gate, REFUSED_MOST, REST, Turn};
use tokio::sync::Notify;

use crate::cooldowns;

/// The pause's name in the file shared with the Flutter app.
const PAUSE: &str = "listLookups";

static GATE: LazyLock<Mutex<Gate>> = LazyLock::new(Mutex::default);

fn gate() -> MutexGuard<'static, Gate> {
    GATE.lock().expect("lock poisoned by a panic")
}

/// A video being started; lookups wait until it is dropped.
pub(crate) struct Starting;

pub(crate) fn starting() -> Starting {
    gate().start();
    Starting
}

impl Drop for Starting {
    fn drop(&mut self) {
        gate().started(Instant::now());
    }
}

/// Whether no lookup is asked for now: YouTube refused too many, or the
/// hour's are used up.
pub(crate) fn resting() -> bool {
    cooldowns::until(PAUSE).is_some() || gate().spent(Instant::now())
}

/// Whether a phone's app is out of sight: the system suspends it within
/// seconds, and a lookup started then stalls until it times out.
static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Wakes the lookups waiting for the app to be looked at again.
static SHOWN: Notify = Notify::const_new();

pub(crate) fn hidden(on: bool) {
    set_hidden(on, &HIDDEN, &SHOWN);
}

fn set_hidden(on: bool, hidden: &AtomicBool, shown: &Notify) {
    hidden.store(on, Ordering::SeqCst);
    if !on {
        shown.notify_waiters();
    }
}

/// Waits while [hidden] is set, with no timer.
async fn until_shown(hidden: &AtomicBool, shown: &Notify) {
    loop {
        // Made before the look: it is woken by a call between the two.
        let woken = shown.notified();
        if !hidden.load(Ordering::SeqCst) {
            return;
        }
        woken.await;
    }
}

/// Waits for a lookup's turn; false when none is to be asked for now.
pub(crate) async fn turn() -> bool {
    while cooldowns::until(PAUSE).is_none() {
        if HIDDEN.load(Ordering::SeqCst) {
            until_shown(&HIDDEN, &SHOWN).await;
            continue;
        }
        let turn = gate().turn(Instant::now());
        match turn {
            Turn::Wait(for_) => tokio::time::sleep(for_).await,
            Turn::Go(in_) => {
                tokio::time::sleep(in_).await;
                // A start or a refusal may have come meanwhile.
                if !gate().starting() {
                    return cooldowns::until(PAUSE).is_none();
                }
            }
            Turn::Spent => return false,
        }
    }
    false
}

/// Counts a video's answer, `bot` when YouTube took the lookup for a bot's.
pub(crate) fn answered(bot: bool) {
    if !gate().answered(bot) {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    cooldowns::set(PAUSE, Some(now + REST.as_millis() as i64));
    crate::app_warn!(
        "YouTube took the lookups of {REFUSED_MOST} videos in a row for a bot's; lookups for lists rest {} minutes so playback is not refused too",
        REST.as_secs() / 60
    );
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Waker};

    use super::*;

    #[test]
    fn a_hidden_app_waits_until_it_is_shown() {
        let (hidden, shown) = (AtomicBool::new(true), Notify::new());
        let mut context = Context::from_waker(Waker::noop());
        // No runtime: a wait on a timer would panic here.
        let mut waiting = pin!(until_shown(&hidden, &shown));
        assert!(waiting.as_mut().poll(&mut context).is_pending());
        set_hidden(false, &hidden, &shown);
        assert!(waiting.as_mut().poll(&mut context).is_ready());
    }
}
