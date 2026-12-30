//! `/player` requests made for lists, not for a video being opened: when
//! they may go is the Rust core's to say ([lumtub_discover::list_lookups]);
//! here they wait for it, and rest under the name the Flutter app's file of
//! pauses shares.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_discover::list_lookups::{Gate, REFUSED_MOST, REST, Turn};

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

pub(crate) fn hidden(on: bool) {
    HIDDEN.store(on, Ordering::Relaxed);
}

/// Waits for a lookup's turn; false when none is to be asked for now.
pub(crate) async fn turn() -> bool {
    while cooldowns::until(PAUSE).is_none() {
        if HIDDEN.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(500)).await;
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
