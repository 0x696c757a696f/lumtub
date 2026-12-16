//! 弹幕: the chat flying over the picture (lib/danmaku.dart
//! `DanmakuOverlay`), laid out by lumtub_core and drawn by libmpv as an ASS
//! overlay a few dozen times a second. A replay's messages fly at their
//! place in the video; a live stream's at the times they were sent, on a
//! clock that stops while paused.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_core::danmaku::{self, Danmaku, HEIGHT, WIDTH};
use serde_json::Value as JsonValue;

use crate::mpv::Mpv;

/// The overlay's id among libmpv's OSD overlays.
const OVERLAY: &str = "61";
/// How often the overlay is drawn again.
const FRAME: Duration = Duration::from_millis(33);
/// Later than this past on time, a live message flies at once.
const MOST_BEHIND_MS: f64 = 15_000.0;
/// The most messages taken from one `danmakuAdd`.
const MAX_ADDED: usize = 2_000;
/// The ids of a live chat's messages remembered as flown.
const LIVE_IDS: usize = 5_000;
/// How far ahead of the moment shown a replay's messages are laid out.
const AHEAD_MS: f64 = 30_000.0;

/// When a live message flies (`LiveDanmakuTiming`): at its own time, so a
/// batch fetched at once keeps the gaps it was sent with. The least
/// lateness seen counts as on time, and the chat runs behind by the most
/// lateness seen past that.
#[derive(Default)]
struct LiveTiming {
    on_time: Option<f64>,
    delay: f64,
}

impl LiveTiming {
    /// Takes in a message sent at [sent_usec] that arrived at [wall] (ms).
    fn see(&mut self, sent_usec: Option<f64>, wall: f64) {
        if let Some(sent) = sent_usec {
            let late = wall - sent / 1000.0;
            self.on_time = Some(self.on_time.map_or(late, |t| t.min(late)));
        }
    }

    /// When that message flies, once its whole batch was [see]n.
    fn start(&mut self, sent_usec: Option<f64>, now: f64, wall: f64) -> f64 {
        let (Some(sent), Some(on_time)) = (sent_usec, self.on_time) else {
            return now;
        };
        let behind = wall - sent / 1000.0 - on_time;
        if behind > MOST_BEHIND_MS {
            return now;
        }
        self.delay = self.delay.max(behind);
        now - behind + self.delay
    }
}

#[derive(Default)]
struct State {
    layout: Option<Danmaku>,
    live: bool,
    /// Super Chats, stickers and memberships fly too.
    paid: bool,
    timing: LiveTiming,
    /// The live clock, in ms: time played since it began.
    clock: f64,
    duration_ms: f64,
    /// The ids of the messages taken, the oldest first.
    added: HashSet<String>,
    added_order: VecDeque<String>,
    /// A replay's messages by when they fly, laid out up to [given] once
    /// the moment shown comes near.
    waiting: Vec<danmaku::Message>,
    given: usize,
}

impl State {
    /// Lays out the replay's messages that fly before [now] and a little
    /// after, in order.
    fn give_up_to(&mut self, now: f64) {
        let Some(layout) = self.layout.as_mut() else {
            return;
        };
        while let Some(message) = self.waiting.get(self.given) {
            if message.start_ms > now + AHEAD_MS {
                break;
            }
            layout.add(message.clone());
            self.given += 1;
        }
    }
}

/// The bullets and the thread that draws them.
pub(crate) struct Bullets {
    state: Arc<Mutex<State>>,
    thread: Option<JoinHandle<()>>,
}

fn wall_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

impl Bullets {
    /// Starts the drawing thread on [mpv], ending with [stop].
    pub(crate) fn start(mpv: Arc<Mpv>, stop: Arc<AtomicBool>) -> Self {
        let state: Arc<Mutex<State>> = Arc::default();
        let thread = {
            let state = Arc::clone(&state);
            std::thread::Builder::new()
                .name("lumtub-danmaku".into())
                .spawn(move || draw(&mpv, &stop, &state))
                .ok()
        };
        Bullets { state, thread }
    }

    /// Waits for the drawing thread, once stop is set.
    pub(crate) fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    /// The `danmaku` command: on with its look (`size` at 1080 lines,
    /// `seconds` to cross, `area` of the height, `opacity`) for a `live`
    /// chat or a replay, or off. Messages laid out before are dropped.
    pub(crate) fn set(&self, args: &JsonValue) {
        let number = |key: &str, min: f64, max: f64, or: f64| {
            args.get(key)
                .and_then(JsonValue::as_f64)
                .filter(|n| n.is_finite())
                .map_or(or, |n| n.clamp(min, max))
        };
        let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
        let mut state = self.state.lock().expect("lock poisoned by a panic");
        *state = State::default();
        if !on {
            return;
        }
        let settings = danmaku::Settings {
            font_size: number("size", 24.0, 96.0, 52.0),
            duration_ms: number("seconds", 4.0, 20.0, 16.0) * 1000.0,
            area: number("area", 0.25, 1.0, 0.5),
            opacity: number("opacity", 0.2, 1.0, 0.85),
            ..danmaku::Settings::default()
        };
        state.duration_ms = settings.duration_ms;
        state.paid = args
            .get("paid")
            .and_then(JsonValue::as_bool)
            .unwrap_or(true);
        state.live = args
            .get("live")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        state.layout = Some(Danmaku::new(settings));
    }

    /// The `danmakuAdd` command: `messages` not taken before, each `id`,
    /// `kind`, `text`, `amount`, and a replay's `offsetMs` or a live
    /// chat's `sentUsec`. System messages, and paid ones unless asked
    /// for, stay out; a replay's are laid out as their moment comes near.
    pub(crate) fn add(&self, args: &JsonValue) {
        let Some(list) = args.get("messages").and_then(JsonValue::as_array) else {
            return;
        };
        let mut state = self.state.lock().expect("lock poisoned by a panic");
        if state.layout.is_none() {
            return;
        }
        let wall = wall_ms();
        let text_of = |m: &JsonValue, key: &str| {
            m.get(key)
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let sent = |m: &JsonValue| m.get("sentUsec").and_then(JsonValue::as_f64);
        let mut taken = Vec::new();
        for m in &list[..list.len().min(MAX_ADDED)] {
            let id = text_of(m, "id");
            if !state.added.insert(id.clone()) {
                continue;
            }
            state.added_order.push_back(id);
            let kind = text_of(m, "kind");
            let paid = kind != "message";
            if kind == "system" || (paid && !state.paid) {
                continue;
            }
            let text = match text_of(m, "text") {
                t if t.trim().is_empty() => text_of(m, "amount"),
                t => t,
            };
            if text.trim().is_empty() {
                continue;
            }
            let start = m.get("offsetMs").and_then(JsonValue::as_f64);
            if !state.live && start.is_none() {
                continue;
            }
            taken.push((
                sent(m),
                danmaku::Message {
                    start_ms: start.unwrap_or(0.0),
                    text,
                    paid,
                    picture: None,
                    width: None,
                },
            ));
        }
        let State {
            layout,
            live,
            timing,
            clock,
            added,
            added_order,
            waiting,
            given,
            ..
        } = &mut *state;
        if *live {
            while added_order.len() > LIVE_IDS {
                if let Some(old) = added_order.pop_front() {
                    added.remove(&old);
                }
            }
            taken.iter().for_each(|(at, _)| timing.see(*at, wall));
            let mut batch: Vec<_> = taken
                .into_iter()
                .map(|(at, message)| danmaku::Message {
                    start_ms: timing.start(at, *clock, wall),
                    ..message
                })
                .collect();
            batch.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
            if let Some(layout) = layout {
                for message in batch {
                    layout.add(message);
                }
            }
            return;
        }
        waiting.extend(taken.into_iter().map(|(_, message)| message));
        waiting[*given..].sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    }
}

/// Draws the bullets on [mpv] until [stop].
fn draw(mpv: &Mpv, stop: &AtomicBool, state: &Mutex<State>) {
    let mut shown = false;
    let mut last = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(FRAME);
        let elapsed = last.elapsed().as_secs_f64() * 1000.0;
        last = Instant::now();
        let frame = {
            let mut state = state.lock().expect("lock poisoned by a panic");
            let live = state.live;
            if state.layout.is_none() {
                None
            } else {
                let paused = mpv.string("pause", 8).is_none_or(|p| p == "yes");
                if live && !paused {
                    state.clock += elapsed;
                }
                let now = if live {
                    state.clock
                } else {
                    mpv.double("time-pos").unwrap_or(0.0) * 1000.0
                };
                if live {
                    // A live chat keeps growing: what left the picture is
                    // forgotten.
                    let keep = state.duration_ms;
                    if let Some(layout) = state.layout.as_mut() {
                        layout.forget_before(now - keep);
                    }
                } else {
                    state.give_up_to(now);
                }
                state.layout.as_mut().map(|layout| layout.frame(now))
            }
        };
        match frame {
            Some(ass) => {
                // Pictures (`!id x y` lines) are the app's to draw; libass
                // draws only the text.
                let events: Vec<&str> = ass.lines().filter(|l| !l.starts_with('!')).collect();
                let (w, h) = (WIDTH.to_string(), HEIGHT.to_string());
                mpv.command(&[
                    "osd-overlay",
                    OVERLAY,
                    "ass-events",
                    &events.join("\n"),
                    &w,
                    &h,
                    "0",
                    "no",
                    "no",
                ]);
                shown = true;
            }
            None if shown => {
                mpv.command(&["osd-overlay", OVERLAY, "none", ""]);
                shown = false;
            }
            None => std::thread::sleep(FRAME * 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_batch_keeps_its_gaps_and_runs_behind_by_the_lateness_seen() {
        let mut timing = LiveTiming::default();
        let wall = 100_000.0;
        // Sent 3 s and 1 s ago, arriving together.
        let sent = [
            Some((wall - 3000.0) * 1000.0),
            Some((wall - 1000.0) * 1000.0),
        ];
        sent.iter().for_each(|s| timing.see(*s, wall));
        let first = timing.start(sent[0], 0.0, wall);
        let second = timing.start(sent[1], 0.0, wall);
        assert!((second - first - 2000.0).abs() < 1e-6);
        assert!(timing.start(None, 42.0, wall) == 42.0);
    }
}
