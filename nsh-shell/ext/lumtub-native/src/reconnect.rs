//! A video opened again after a drop, a stall, an expired address or a long
//! pause (lib/app/playback_open.dart `_recover`): lumtub-player's
//! `recovery` decides, the page resolves the video again (the `reconnect`
//! event) and the new file starts where the last one stopped.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_player::playback_relay::{self, Route};
use lumtub_player::recovery::{self, DecodeErrors, Recovery, ResumePoint};
use serde_json::json;

use crate::mpv::Mpv;
use crate::search::clock;

/// What outlives one file: the attempts, the video they are for and where
/// its next file starts.
struct Shared {
    recovery: Recovery,
    video: String,
    start: Option<f64>,
    /// How the relay and the live split are used for this video.
    route: Route,
    live: bool,
    /// When broken data last opened it again.
    broken: Option<Instant>,
    /// The page was asked to open it again: its next file is that one, not
    /// the viewer's own new try.
    reopening: bool,
    /// How many times YouTube refused its addresses.
    refusals: u32,
    /// Whether its address is one the TV app was given.
    tv: bool,
    /// How the file open now is read, for the log.
    how: &'static str,
    /// Until when quick start addresses are not asked for: they were refused
    /// for a new visitor too.
    quick_off: Option<Instant>,
}

/// How the addresses of a video are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    /// The core's quick start, else yt-dlp.
    Quick,
    /// The same as a new visitor: YouTube may refuse one visitor's
    /// addresses and give another good ones (`quickRetry`).
    NewVisitor,
    /// yt-dlp first (`_ytDlpAfterQuick`).
    YtDlp,
    /// Refused every way here: Piped and Invidious first, as Settings
    /// allow, else yt-dlp.
    Servers,
}

/// The least time between two reopenings for broken data.
const BROKEN_EVERY: Duration = Duration::from_secs(30);

/// How many new visitors are asked before yt-dlp (`quickVisitorTries`).
const VISITORS: u32 = 3;

/// How long quick start stays off after that.
const QUICK_OFF: Duration = Duration::from_secs(5 * 60);

/// How often the player looks whether the plug moved.
const POWER_EVERY: Duration = Duration::from_secs(5);

impl Shared {
    const fn new() -> Self {
        Self {
            recovery: Recovery::new(),
            video: String::new(),
            start: None,
            route: Route::new(),
            live: false,
            broken: None,
            reopening: false,
            refusals: 0,
            tv: false,
            how: "direct",
            quick_off: None,
        }
    }

    fn ask(&self, id: &str) -> Ask {
        let quick = if self.quick_off.is_some_and(|until| Instant::now() < until) {
            Ask::YtDlp
        } else {
            Ask::Quick
        };
        match self.refusals {
            _ if self.video != id => quick,
            0 => quick,
            // Each new visitor costs a fraction of a second, yt-dlp
            // several, so a few are asked first.
            1..=VISITORS => Ask::NewVisitor,
            4 => Ask::YtDlp,
            _ => Ask::Servers,
        }
    }

    /// Video [id] is being opened: where to start it. The viewer's own try
    /// of the same video has all the attempts again.
    fn opened(&mut self, id: &str) -> Option<f64> {
        let same = !id.is_empty() && self.video == id;
        if same && std::mem::take(&mut self.reopening) {
            return self.start.take();
        }
        self.recovery.reset();
        self.start = None;
        self.reopening = false;
        self.broken = None;
        if !same {
            self.video = id.to_owned();
            self.route = Route::new();
            self.refusals = 0;
        }
        None
    }
}

static SHARED: Mutex<Shared> = Mutex::new(Shared::new());

fn lock(state: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    state.lock().expect("lock poisoned by a panic")
}

fn shared() -> MutexGuard<'static, Shared> {
    lock(&SHARED)
}

/// Video [id] is being opened (empty when it cannot be resolved again):
/// where to start it, when it is one being reconnected.
pub(crate) fn opened(id: &str) -> Option<f64> {
    shared().opened(id)
}

/// The page is given [address] for the video it opens.
pub(crate) fn opened_with(address: &str) {
    shared().tv = address.contains("c=TVHTML5");
}

/// How video [id] is to be resolved, after what its last addresses met.
pub(crate) fn ask(id: &str) -> Ask {
    shared().ask(id)
}

/// Whether the video may still go through the relay, and split if live.
pub(crate) fn allowed() -> (bool, bool) {
    let shared = shared();
    (shared.route.use_relay(), shared.route.use_split())
}

/// How the file now opening is read.
pub(crate) fn routed(relayed: bool, split: bool, live: bool) {
    let mut shared = shared();
    shared.live = live;
    shared.how = match (split, relayed) {
        (true, _) => "split live",
        (false, true) => "through the relay",
        (false, false) => "direct",
    };
    shared.route.opened(relayed, split, Instant::now());
}

/// Whether the file open now is a split live stream.
pub(crate) fn split() -> bool {
    shared().route.split()
}

/// The most of libmpv's cache state that is read.
const MAX_CACHE_STATE: usize = 64 * 1024;

/// Goes to [seconds]. Outside what a split live stream has fetched, forward
/// opens it again at its newest moment, and backward stays where it is and
/// says so (`PlaybackControls.seek`). Every seek to a moment goes through
/// this: the page's, the media keys' and the notification's.
pub(crate) fn seek(
    mpv: &Mpv,
    emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    seconds: f64,
) {
    let held = || {
        mpv.string("demuxer-cache-state", MAX_CACHE_STATE)
            .is_some_and(|state| playback_relay::holds(&state, seconds))
    };
    if split() && !held() {
        if seconds > mpv.double("time-pos").unwrap_or(0.0) {
            emit("reconnect", json!({"at": ""}));
        } else {
            let text = crate::youtube::message(
                "This live stream cannot go back further at this quality",
                &[],
            );
            emit("notice", json!({"text": text}));
        }
        return;
    }
    // A new seek replaces a pending one inside mpv.
    mpv.command(&["seek", &format!("{seconds:.3}"), "absolute"]);
}

/// [seek] by [seconds] from where it is, back when negative.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) fn seek_by(
    mpv: &Mpv,
    emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    seconds: f64,
) {
    if split() {
        let now = mpv.double("time-pos").unwrap_or(0.0);
        return seek(mpv, emit, (now + seconds).max(0.0));
    }
    mpv.command(&["seek", &format!("{seconds:.3}"), "relative"]);
}

/// What the event thread watches of one file.
#[derive(Default)]
pub(crate) struct Watch {
    resume: ResumePoint,
    waiting_since: Option<Instant>,
    paused_since: Option<Instant>,
    /// The relay refused libmpv.
    refused: bool,
    /// YouTube refused an address (403, or 410 once it expired).
    forbidden: bool,
    /// [Watch::forbidden] was acted on.
    told: bool,
    /// Why the video is being opened again, for the log.
    why: Option<&'static str>,
    decode: DecodeErrors,
    /// Whether power was short when last looked, while the battery has a
    /// strategy of its own.
    power: Option<bool>,
    power_looked: Option<Instant>,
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

    /// Whether YouTube refused an address of the video now.
    pub(crate) fn was_refused(&self) -> bool {
        self.forbidden
    }

    /// The video stopped for the network: asks the page to open it again.
    /// False when it cannot be, or the attempts are used up.
    pub(crate) fn lost(
        &mut self,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        self.lost_in(&SHARED, emit)
    }

    fn lost_in(
        &mut self,
        state: &Mutex<Shared>,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        if self.sent {
            return true;
        }
        let now = Instant::now();
        let mut shared = lock(state);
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
        crate::stream_relay::drain_log();
        let strict = crate::stream_relay::strict_tls();
        let reason = if self.forbidden {
            "YouTube refused an address"
        } else if self.refused {
            "the relay refused libmpv"
        } else {
            self.why.take().unwrap_or("playback stopped")
        };
        crate::app_warn!(
            "player: playback interrupted, opening {} again at {} ({reason}; {})",
            shared.video,
            clock(position),
            shared.how
        );
        if self.forbidden {
            // Not the relay's doing: other addresses are what is needed.
            shared.refusals += 1;
            // The first new visitors do not use up the reopenings, which
            // yt-dlp and the other servers still need.
            if shared.refusals < VISITORS {
                shared.recovery.forgive();
            }
            if shared.refusals == VISITORS + 1 {
                shared.quick_off = Some(now + QUICK_OFF);
                // Not visionOS alone again: it was just refused.
                if !shared.tv && !cfg!(test) {
                    crate::ytdlp::ask_default_clients(Some(QUICK_OFF));
                }
            }
            // YouTube refuses the TV client's addresses for a while at a
            // time: the next ones are asked for without it (`avoidTv`).
            if shared.tv && !cfg!(test) && !crate::youtube::cut_short_now() {
                crate::ytdlp::ask_default_clients(None);
            }
            // A yt-dlp behind YouTube's latest change looks like this too.
            if shared.refusals == VISITORS + 2 && !cfg!(test) {
                lumtub_net::http::runtime().spawn(async { crate::published::newer().await });
            }
            // A live's picture and sound apart refused twice: its HLS
            // stream comes from other addresses.
            if shared.route.split() {
                shared.route.failed(true, strict, now);
                if !shared.route.use_split() {
                    crate::app_warn!("player: playing {} from HLS, up to 1080p", shared.video);
                }
            }
        } else {
            shared.route.failed(self.refused, strict, now);
        }
        self.send(&mut shared, position, emit);
        true
    }

    /// Reads one of mpv's lines while the file is [playing]: a transfer
    /// curl gave up on, or frames that keep failing to decode, open the
    /// video again at once. False when the attempts are used up.
    pub(crate) fn said(
        &mut self,
        prefix: &str,
        text: &str,
        playing: bool,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        self.said_in(&SHARED, prefix, text, playing, emit)
    }

    fn said_in(
        &mut self,
        state: &Mutex<Shared>,
        prefix: &str,
        text: &str,
        playing: bool,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        let text = text.trim();
        self.refused |= playback_relay::loopback_refused(text);
        self.forbidden |= playback_relay::forbidden(text);
        let lost = prefix == "curl" && text.starts_with("transfer failed");
        let now = Instant::now();
        let broken = prefix == "vd"
            && text.starts_with("Error while decoding frame")
            && self.decode.failed(now);
        if self.sent || !playing || !(lost || broken) {
            return true;
        }
        {
            let mut shared = lock(state);
            if shared
                .broken
                .is_some_and(|at| now.duration_since(at) < BROKEN_EVERY)
            {
                return true;
            }
            shared.broken = Some(now);
        }
        self.why = Some(if lost {
            "a transfer failed"
        } else {
            "frames failed to decode"
        });
        self.lost_in(state, emit)
    }

    /// A new decoder was made: the old one's errors say nothing of it.
    pub(crate) fn decoder_renewed(&mut self) {
        self.decode = DecodeErrors::default();
    }

    /// Whether the file ending at [duration] stopped short of its end; a
    /// live stream's ends only when its fragments stopped coming.
    pub(crate) fn ended_early(&self, duration: f64) -> bool {
        shared().live || recovery::ended_early(self.resume.before_failure(Instant::now()), duration)
    }

    /// The file opened; [silent] when its sound, a stream of its own, did
    /// not: it is opened again rather than played without. False when the
    /// attempts are used up.
    pub(crate) fn loaded(
        &mut self,
        silent: bool,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        if silent {
            self.why = Some("the sound did not open");
        }
        !silent || self.lost(emit)
    }

    /// Looks for a stall, for a refused address and for the end of a long
    /// pause.
    pub(crate) fn tick(
        &mut self,
        state: &Now,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) -> bool {
        if self.sent || !state.loaded {
            return true;
        }
        let now = Instant::now();
        // A paused video is left until it plays.
        if !state.paused
            && self
                .power_looked
                .is_none_or(|at| now.duration_since(at) >= POWER_EVERY)
        {
            self.power_looked = Some(now);
            // The relay's lines while it streams, not at the next video.
            crate::stream_relay::drain_log();
            if self.plugged(crate::formats::battery_follows()) {
                let mut shared = shared();
                if !shared.video.is_empty() && !shared.live {
                    let position = self.resume.before_failure(now);
                    self.send(&mut shared, position, emit);
                    return true;
                }
            }
        }
        if state.paused {
            self.waiting_since = None;
            self.paused_since.get_or_insert(now);
            return true;
        }
        if let Some(at) = self.paused_since.take()
            && now.duration_since(at) >= recovery::LONG_PAUSE
        {
            let mut shared = shared();
            if !shared.video.is_empty() && !shared.live {
                let position = self.resume.before_failure(now);
                self.send(&mut shared, position, emit);
            }
            return true;
        }
        // The rest of the stream will not come: what is buffered would only
        // run out. With the attempts used up it still may.
        if self.forbidden && !std::mem::replace(&mut self.told, true) {
            self.lost(emit);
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
            self.why = Some("playback stalled");
            return self.lost(emit);
        }
        true
    }

    /// Whether the plug came out or went in while the battery's strategy is
    /// another one (`_followPower`): the video is then opened again. Turning
    /// that strategy on or off is not this; the page follows Settings.
    fn plugged(&mut self, saving: Option<bool>) -> bool {
        let before = std::mem::replace(&mut self.power, saving);
        matches!((before, saving), (Some(a), Some(b)) if a != b)
    }

    fn send(
        &mut self,
        shared: &mut Shared,
        position: f64,
        emit: &(dyn Fn(&str, nsh_core::JsonValue) + Send + Sync),
    ) {
        self.sent = true;
        shared.reopening = true;
        shared.start = (position > 0.0).then_some(position);
        emit("state", json!({"state": "buffering"}));
        emit("reconnect", json!({"at": clock(position)}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_transfer_opens_the_video_again_once() {
        let sent = Mutex::new(Vec::new());
        let emit = |name: &str, _: nsh_core::JsonValue| {
            sent.lock()
                .expect("lock poisoned by a panic")
                .push(name.to_owned());
        };
        let state = Mutex::new(Shared::new());
        {
            let mut shared = lock(&state);
            shared.video = "reconnect-test".to_owned();
            shared.route.opened(true, false, Instant::now());
        }
        let mut watch = Watch::default();
        let mut said = |prefix: &str, text: &str, playing: bool| {
            assert!(watch.said_in(&state, prefix, text, playing, &emit));
            watch.sent
        };
        // Not while paused or for other lines.
        assert!(!said("curl", "transfer failed: reset", false));
        assert!(!said("ffmpeg", "transfer failed", true));
        assert!(said("curl", "transfer failed: reset", true));
        assert!(!lock(&state).route.use_relay() || crate::stream_relay::strict_tls());
        assert!(said("curl", "transfer failed: reset", true));
        let names = sent.lock().expect("lock poisoned by a panic").clone();
        assert_eq!(names, ["state", "reconnect"]);
    }

    #[test]
    fn only_the_plug_opens_the_video_again() {
        let mut watch = Watch::default();
        let seen = [None, Some(false), Some(true), Some(true), None, Some(true)];
        let moved = seen.map(|saving| watch.plugged(saving));
        assert_eq!(moved, [false, false, true, false, false, false]);
    }

    #[test]
    fn a_split_live_refused_twice_is_played_from_hls() {
        let emit = |_: &str, _: nsh_core::JsonValue| {};
        let state = Mutex::new(Shared::new());
        lock(&state).opened("split-test");
        for split_after in [true, false] {
            lock(&state).route.opened(false, true, Instant::now());
            let mut watch = Watch::default();
            assert!(watch.said_in(&state, "curl", "HTTP error 403", false, &emit));
            assert!(watch.lost_in(&state, &emit));
            assert_eq!(lock(&state).route.use_split(), split_after);
            lock(&state).opened("split-test");
        }
    }

    #[test]
    fn refused_addresses_are_asked_for_another_way() {
        let emit = |_: &str, _: nsh_core::JsonValue| {};
        let state = Mutex::new(Shared::new());
        lock(&state).opened("refused-test");
        assert_eq!(lock(&state).ask("refused-test"), Ask::Quick);
        use Ask::{NewVisitor, Servers, YtDlp};
        for ask in [NewVisitor, NewVisitor, NewVisitor, YtDlp, Servers] {
            let mut watch = Watch::default();
            assert!(watch.said_in(&state, "curl", "HTTP error 403", false, &emit));
            assert!(watch.lost_in(&state, &emit));
            assert_eq!(lock(&state).ask("refused-test"), ask);
            // Refused for a new visitor too: no quick start for a while.
            let other = if ask == NewVisitor {
                Ask::Quick
            } else {
                Ask::YtDlp
            };
            assert_eq!(lock(&state).ask("another"), other);
            assert_eq!(lock(&state).opened("refused-test"), None);
        }
        // Out of attempts, until the viewer tries again.
        assert!(!Watch::default().lost_in(&state, &emit));
        lock(&state).opened("refused-test");
        assert_eq!(lock(&state).ask("refused-test"), Ask::Servers);
        assert!(Watch::default().lost_in(&state, &emit));
        lock(&state).opened("another");
        assert_eq!(lock(&state).ask("another"), Ask::YtDlp);
        lock(&state).quick_off = None;
        assert_eq!(lock(&state).ask("another"), Ask::Quick);
    }
}
