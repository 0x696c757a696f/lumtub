//! A video opened again after a drop, a stall, an expired address or a long
//! pause (lib/app/playback_open.dart `_recover`): lumtub-player's
//! `recovery` decides, the page resolves the video again (the `reconnect`
//! event) and the new file starts where the last one stopped.

use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use lumtub_player::recovery::{self, Recovery, ResumePoint};
use serde_json::json;

use crate::search::clock;

/// What outlives one file: the attempts, the video they are for and where
/// its next file starts.
struct Shared {
    recovery: Recovery,
    video: String,
    start: Option<f64>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    recovery: Recovery::new(),
    video: String::new(),
    start: None,
});

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Video [id] is being opened (empty when it cannot be resolved again):
/// where to start it, when it is one being reconnected. Another video
/// starts its attempts afresh.
pub(crate) fn opened(id: &str) -> Option<f64> {
    let mut shared = shared();
    if !id.is_empty() && shared.video == id {
        return shared.start.take();
    }
    shared.recovery.reset();
    shared.video = id.to_owned();
    shared.start = None;
    None
}

/// What the event thread watches of one file.
#[derive(Default)]
pub(crate) struct Watch {
    resume: ResumePoint,
    waiting_since: Option<Instant>,
    paused_since: Option<Instant>,
    /// The page was asked to open the video again.
    pub(crate) sent: bool,
}

/// What the player is doing, for [Watch::tick].
pub(crate) struct Now {
    pub(crate) loaded: bool,
    pub(crate) paused: bool,
    pub(crate) waiting: bool,
}

impl Watch {
    /// The file is at [position], [playing] decoded picture or sound at
    /// [rate].
    pub(crate) fn time(&mut self, position: f64, playing: bool, rate: f64) {
        let now = Instant::now();
        self.resume.observe(position, rate, now);
        shared().recovery.observe(position, playing, rate, now);
    }

    /// The video stopped for the network: asks the page to open it again.
    /// False when it cannot be, or the attempts are used up.
    pub(crate) fn lost(
        &mut self,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        if self.sent {
            return true;
        }
        let now = Instant::now();
        let mut shared = shared();
        if shared.video.is_empty() {
            return false;
        }
        // A file that failed before playing goes on where the last one
        // should have.
        let seen = self.resume.before_failure(now);
        let position = if seen > 0.0 {
            seen
        } else {
            shared.start.unwrap_or(0.0)
        };
        if !shared.recovery.try_attempt(position, now) {
            return false;
        }
        crate::app_warn!("player: playback interrupted, opening the video again");
        self.send(&mut shared, position, emit);
        true
    }

    /// Whether the file ending at [duration] stopped short of its end.
    pub(crate) fn ended_early(&self, duration: f64) -> bool {
        recovery::ended_early(self.resume.before_failure(Instant::now()), duration)
    }

    /// Looks for a stall and for the end of a long pause.
    pub(crate) fn tick(
        &mut self,
        state: &Now,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        if self.sent || !state.loaded {
            return true;
        }
        let now = Instant::now();
        if state.paused {
            self.waiting_since = None;
            self.paused_since.get_or_insert(now);
            return true;
        }
        if let Some(at) = self.paused_since.take()
            && now.duration_since(at) >= recovery::LONG_PAUSE
        {
            let mut shared = shared();
            if !shared.video.is_empty() {
                let position = self.resume.before_failure(now);
                self.send(&mut shared, position, emit);
            }
            return true;
        }
        if state.waiting {
            self.waiting_since.get_or_insert(now);
        } else {
            self.waiting_since = None;
        }
        let stuck = self
            .waiting_since
            .is_some_and(|at| now.duration_since(at) >= recovery::STALL)
            || shared().recovery.stalled(now);
        if stuck {
            self.waiting_since = None;
            return self.lost(emit);
        }
        true
    }

    fn send(
        &mut self,
        shared: &mut Shared,
        position: f64,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) {
        self.sent = true;
        shared.start = (position > 0.0).then_some(position);
        emit("state", json!({"state": "buffering"}));
        emit("reconnect", json!({"at": clock(position)}));
    }
}
