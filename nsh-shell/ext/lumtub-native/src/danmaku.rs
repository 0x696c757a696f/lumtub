//! 弹幕: the chat flying over the picture (lib/danmaku.dart
//! `DanmakuOverlay`), laid out by lumtub_core and drawn by libmpv as an ASS
//! overlay at the display's rate, with the emoji pictures of a message
//! (`danmaku_pictures`) drawn over the gaps its text leaves for them. A replay's messages fly at their
//! place in the video; a live stream's at the times they were sent, on a
//! clock that stops while paused.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_player::danmaku::{self, Danmaku, HEIGHT, WIDTH};
use serde_json::Value as JsonValue;

use crate::danmaku_pictures as pictures;
use crate::mpv::Mpv;
use crate::sub_style;

/// The overlay's id among libmpv's OSD overlays.
const OVERLAY: &str = "61";
/// How often the overlay is drawn again when the display's rate is unknown.
const FRAME: Duration = Duration::from_millis(16);
/// Slower looks at a paused video for pictures still being fetched, before
/// it is left as it is: about 5 s.
const LOOKS: u32 = 40;
/// The most unpaid messages of one live batch that fly (`_danmakuPerFlush`).
const PER_FLUSH: usize = 40;

/// The drawing threads, which rest while nothing of theirs can change.
static DRAWING: Mutex<Vec<Thread>> = Mutex::new(Vec::new());

/// Something the bullets show may have changed in the player: paused or
/// playing, the moment shown or the picture's size.
pub(crate) fn wake() {
    DRAWING
        .lock()
        .expect("lock poisoned by a panic")
        .iter()
        .for_each(Thread::unpark);
}
/// Later than this past on time, a live message flies at once.
const MOST_BEHIND_MS: f64 = 15_000.0;
/// The most messages taken from one `danmakuAdd`.
const MAX_ADDED: usize = 2_000;
/// The ids of a live chat's messages remembered as flown.
const LIVE_IDS: usize = 5_000;
/// How far ahead of the moment shown a replay's messages are laid out.
const AHEAD_MS: f64 = 30_000.0;
/// What stands for an emoji picture in a message's text: the Hangul
/// filler, a blank as wide as a CJK character that the layout does not
/// trim away as it does spaces; libass keeps the gap open and the picture
/// is drawn over it.
const GAP: char = '\u{3164}';
/// A picture is this many times the text's size, as the Flutter app's.
const PICTURE_SCALE: f64 = 1.1;
/// The most pictures drawn at once: each is one overlay (libmpv numbers
/// them 0 to 63).
const MOST_PICTURES: usize = 24;

/// A frame of the display's [fps], every second one past 120 a second, where
/// more would only cost power; [FRAME] when libmpv cannot tell it.
fn frame_time(fps: Option<f64>) -> Duration {
    fps.filter(|fps| fps.is_finite() && *fps > 0.0)
        .map_or(FRAME, |fps| {
            let fps = if fps > 121.0 { fps / 2.0 } else { fps };
            Duration::from_secs_f64(1.0 / fps.clamp(30.0, 120.0))
        })
}

/// The messages of a busy live batch that fly: every paid one and the
/// newest [PER_FLUSH] others, in order (`_busiest`).
fn busiest(list: &[JsonValue]) -> Vec<&JsonValue> {
    let mut others = 0;
    let mut kept: Vec<&JsonValue> = list
        .iter()
        .rev()
        .filter(|m| {
            m.get("kind").and_then(JsonValue::as_str) != Some("message") || {
                others += 1;
                others <= PER_FLUSH
            }
        })
        .collect();
    kept.reverse();
    kept
}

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
    /// The messages with emoji pictures, by their picture id.
    rich: HashMap<u32, Rich>,
    next_picture: u32,
    /// Text height at 1080 lines.
    size: f64,
}

/// A message with emoji pictures: its text with a gap for each, and where
/// each picture goes.
struct Rich {
    text: String,
    paid: bool,
    /// Each picture's address and how far from the text's start its gap
    /// begins, in text heights.
    pictures: Vec<(f64, String)>,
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
            if let Some(rich) = message.picture.and_then(|id| self.rich.get(&id)) {
                rich.pictures
                    .iter()
                    .for_each(|(_, url)| pictures::fetch(url));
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

/// A message's parts as one text with a gap in place of each emoji picture,
/// and the pictures with where their gaps begin; none when it has no
/// picture to draw.
fn rich_of(message: &JsonValue, size: f64) -> Option<(String, Vec<(f64, String)>)> {
    let parts = message.get("parts")?.as_array()?;
    let field = |part: &JsonValue, key: &str| {
        part.get(key)
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let mut text = String::new();
    let mut found = Vec::new();
    for part in parts {
        let picture = field(part, "picture");
        if !pictures::allowed(&picture) {
            text.push_str(&field(part, "text"));
        } else {
            found.push((danmaku::text_width(&text, size) / size, picture));
            text.push(GAP);
        }
    }
    // The layout trims the message: what came before its first character
    // is not there.
    let lead = text.len() - text.trim_start().len();
    let lead_width = danmaku::text_width(&text[..lead], size) / size;
    for (offset, _) in &mut found {
        *offset = (*offset - lead_width).max(0.0);
    }
    (!found.is_empty()).then(|| (text.trim().to_owned(), found))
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
        if let Some(thread) = &thread {
            DRAWING
                .lock()
                .expect("lock poisoned by a panic")
                .push(thread.thread().clone());
        }
        Bullets { state, thread }
    }

    /// Has the drawing thread look again.
    fn changed(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// Waits for the drawing thread, once stop is set.
    pub(crate) fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let id = thread.thread().id();
            DRAWING
                .lock()
                .expect("lock poisoned by a panic")
                .retain(|t| t.id() != id);
            thread.thread().unpark();
            let _ = thread.join();
        }
    }

    /// The `danmaku` command: on with its look (`size` at 1080 lines,
    /// `seconds` to cross, `area` of the height, `opacity`, and whether to
    /// `merge` what is said again) for a `live` chat or a replay, or off.
    /// Messages laid out before are dropped.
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
        // It waits for the lock, so it sees the whole change.
        self.changed();
        if !on {
            return;
        }
        let settings = danmaku::Settings {
            font_size: number("size", 24.0, 96.0, 52.0),
            duration_ms: number("seconds", 4.0, 20.0, 16.0) * 1000.0,
            area: number("area", 0.25, 1.0, 0.5),
            opacity: number("opacity", 0.2, 1.0, 0.85),
            merge: args
                .get("merge")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false),
            font: sub_style::bullet_font(),
        };
        state.duration_ms = settings.duration_ms;
        state.size = settings.font_size;
        pictures::set_opacity(settings.opacity);
        state.paid = args
            .get("paid")
            .and_then(JsonValue::as_bool)
            .unwrap_or(true);
        state.live = args
            .get("live")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        state.layout = Some(Danmaku::new(settings).with_fonts(sub_style::fallbacks()));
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
        self.changed();
        let wall = wall_ms();
        let text_of = |m: &JsonValue, key: &str| {
            m.get(key)
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let sent = |m: &JsonValue| m.get("sentUsec").and_then(JsonValue::as_f64);
        let mut taken = Vec::new();
        let list: Vec<&JsonValue> = if state.live {
            busiest(list)
        } else {
            list.iter().collect()
        };
        for m in list.into_iter().take(MAX_ADDED) {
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
            let rich = rich_of(m, state.size);
            let text = match text_of(m, "text") {
                t if t.trim().is_empty() => text_of(m, "amount"),
                t => t,
            };
            if text.trim().is_empty() && rich.is_none() {
                continue;
            }
            let start = m.get("offsetMs").and_then(JsonValue::as_f64);
            if !state.live && start.is_none() {
                continue;
            }
            // A message with pictures is laid out by its text with a gap
            // for each, and drawn by `draw` from its picture's id.
            let (text, picture) = match rich {
                Some((text, pictures)) => {
                    let id = state.next_picture;
                    state.next_picture = id.wrapping_add(1);
                    let text = danmaku::literal(&text);
                    let drawn = state
                        .layout
                        .as_ref()
                        .map_or_else(|| text.clone(), |layout| layout.in_fonts(&text));
                    state.rich.insert(
                        id,
                        Rich {
                            text: drawn,
                            paid,
                            pictures,
                        },
                    );
                    (text, Some(id))
                }
                None => (text, None),
            };
            taken.push((
                sent(m),
                danmaku::Message {
                    start_ms: start.unwrap_or(0.0),
                    text,
                    paid,
                    picture,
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
            rich,
            next_picture,
            ..
        } = &mut *state;
        if *live {
            while added_order.len() > LIVE_IDS {
                if let Some(old) = added_order.pop_front() {
                    added.remove(&old);
                }
            }
            for (at, _) in &taken {
                timing.see(*at, wall);
            }
            let mut batch: Vec<_> = taken
                .into_iter()
                .map(|(at, message)| danmaku::Message {
                    start_ms: timing.start(at, *clock, wall),
                    ..message
                })
                .collect();
            batch.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
            let kept = *next_picture;
            rich.retain(|id, _| kept.wrapping_sub(*id) <= LIVE_IDS as u32);
            if let Some(layout) = layout {
                for message in batch {
                    if let Some(found) = message.picture.and_then(|id| rich.get(&id)) {
                        found
                            .pictures
                            .iter()
                            .for_each(|(_, url)| pictures::fetch(url));
                    }
                    layout.add(message);
                }
            }
            return;
        }
        waiting.extend(taken.into_iter().map(|(_, message)| message));
        waiting[*given..].sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    }
}

/// Where an emoji picture goes: its message's left edge and lane top at
/// [HEIGHT], and how far into the text its gap begins, in text heights.
struct Placement {
    url: String,
    x: f64,
    top: f64,
    offset: f64,
}

/// The frame's ASS events, one per line, with each message that has
/// pictures written as text, and where its pictures go.
fn arrange(layout: &Danmaku, rich: &HashMap<u32, Rich>, ass: &str) -> (String, Vec<Placement>) {
    let mut events = Vec::new();
    let mut placed = Vec::new();
    for line in ass.lines() {
        let Some(picture) = line.strip_prefix('!') else {
            events.push(line.to_owned());
            continue;
        };
        let mut fields = picture.split(' ');
        let (Some(id), Some(x), Some(top)) = (
            fields.next().and_then(|f| f.parse::<u32>().ok()),
            fields.next().and_then(|f| f.parse::<f64>().ok()),
            fields.next().and_then(|f| f.parse::<f64>().ok()),
        ) else {
            continue;
        };
        let Some(message) = rich.get(&id) else {
            continue;
        };
        events.push(
            layout
                .event(x, top, message.paid, &message.text)
                .trim_end()
                .to_owned(),
        );
        placed.extend(message.pictures.iter().map(|(offset, url)| Placement {
            url: url.clone(),
            x,
            top,
            offset: *offset,
        }));
    }
    (events.join("\n"), placed)
}

/// Puts the pictures that are ready over their gaps, as libmpv overlays
/// from 0 up, and takes away the ones left over from the frame before
/// ([shown] of them). The overlays' places are in the OSD's pixels. Whether
/// one of them is not fetched yet.
fn draw_pictures(mpv: &Mpv, placed: &[Placement], size: f64, shown: &mut usize) -> bool {
    let osd = |name: &str| mpv.int64(name).filter(|n| *n > 0);
    let mut count = 0;
    let mut missing = false;
    if let (Some(width), Some(height)) = (osd("osd-width"), osd("osd-height")) {
        let (across, down) = (width as f64 / WIDTH, height as f64 / HEIGHT);
        let side = size * PICTURE_SCALE * down;
        for p in placed {
            if count == MOST_PICTURES {
                break;
            }
            let side_px = (side.round() as i64).clamp(1, 256) as u32;
            let Some(bitmap) = pictures::ready(&p.url, side_px) else {
                missing = true;
                continue;
            };
            // Centred on its gap, which is one text height wide, and on
            // the lane.
            let x = p.x * across + (p.offset * size + (size - size * PICTURE_SCALE) / 2.0) * down;
            let y = (p.top + size * 1.25 / 2.0) * down - side / 2.0;
            if x >= width as f64 || x + side <= 0.0 {
                continue;
            }
            let sent = mpv.command(&[
                "overlay-add",
                &count.to_string(),
                &(x.round() as i64).to_string(),
                &(y.round() as i64).to_string(),
                // The pixels are read from this address while the command
                // runs, which the `bitmap` held here outlasts.
                &format!("&{}", bitmap.as_ptr() as usize),
                "0",
                "bgra",
                &side_px.to_string(),
                &side_px.to_string(),
                &(side_px * 4).to_string(),
            ]);
            if sent {
                count += 1;
            }
        }
    }
    for id in count..*shown {
        mpv.command(&["overlay-remove", &id.to_string()]);
    }
    *shown = count;
    missing
}

/// The moment a replay shows: mpv's position, which steps once a frame of
/// the video, carried by the time passed since (`ReplayClock`).
#[derive(Default)]
struct ReplayClock {
    shown: f64,
    /// The speed added to make up what it is behind, over half a second.
    catch_up: f64,
    reported: Option<f64>,
    running: bool,
}

impl ReplayClock {
    /// The moment to show in ms, [elapsed] ms after the last one, with mpv
    /// now at [reported].
    fn at(&mut self, reported: f64, elapsed: f64, playing: bool, rate: f64) -> f64 {
        let rate = if rate > 0.0 { rate } else { 1.0 };
        let new = self.reported != Some(reported);
        self.reported = Some(reported);
        if !playing || !self.running {
            self.running = playing;
            self.catch_up = 0.0;
            if !playing || new {
                self.shown = reported;
            }
            return self.shown;
        }
        self.shown += elapsed * (rate + self.catch_up);
        if new {
            let behind = reported - self.shown;
            if behind.abs() > 300.0 {
                // A seek, or a stall: there at once.
                self.shown = reported;
                self.catch_up = 0.0;
            } else {
                // Never going backwards.
                self.catch_up = (behind / 500.0).clamp(-0.5 * rate, 0.5 * rate);
            }
        }
        self.shown
    }
}

/// Draws the bullets on [mpv] until [stop].
fn draw(mpv: &Mpv, stop: &AtomicBool, state: &Mutex<State>) {
    let mut shown = false;
    let mut pictures_shown = 0;
    let mut last = Instant::now();
    // What the overlay holds: a still picture (paused) is not sent again.
    let mut sent = String::new();
    let mut replay = ReplayClock::default();
    let mut still = false;
    // Nothing can change until [wake] or a command says so.
    let mut rest = false;
    let mut looks = 0;
    while !stop.load(Ordering::SeqCst) {
        if rest {
            rest = false;
            std::thread::park();
            // The time rested is not time played, and the pictures may
            // have a new size to go to.
            last = Instant::now();
            sent.clear();
        } else {
            std::thread::sleep(frame_time(mpv.double("display-fps")));
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let elapsed = last.elapsed().as_secs_f64() * 1000.0;
        last = Instant::now();
        let (frame, size) = {
            let mut state = state.lock().expect("lock poisoned by a panic");
            let live = state.live;
            if state.layout.is_none() {
                (None, 0.0)
            } else {
                let paused = mpv.string("pause", 8).is_none_or(|p| p == "yes");
                if live && !paused {
                    state.clock += elapsed;
                }
                let now = if live {
                    state.clock
                } else {
                    replay.at(
                        mpv.double("time-pos").unwrap_or(0.0) * 1000.0,
                        elapsed,
                        !paused && mpv.string("core-idle", 8).is_none_or(|i| i != "yes"),
                        mpv.double("speed").unwrap_or(1.0),
                    )
                };
                still = paused;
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
                let frame = state
                    .layout
                    .as_ref()
                    .map(|layout| arrange(layout, &state.rich, &layout.frame(now)));
                (frame, state.size)
            }
        };
        match frame {
            Some((events, placed)) => {
                if shown && placed.is_empty() && events == sent {
                    rest = still;
                    continue;
                }
                let (w, h) = (WIDTH.to_string(), HEIGHT.to_string());
                mpv.command(&[
                    "osd-overlay",
                    OVERLAY,
                    "ass-events",
                    &events,
                    &w,
                    &h,
                    "0",
                    "no",
                    "no",
                ]);
                let missing = draw_pictures(mpv, &placed, size, &mut pictures_shown);
                sent = events;
                shown = true;
                // Nothing moves on a paused video: left as it is, after a
                // few slower looks for pictures still on their way.
                looks = if still && missing { looks + 1 } else { 0 };
                rest = still && (!missing || looks > LOOKS);
                if still && !rest {
                    std::thread::sleep(FRAME * 7);
                }
            }
            None if shown => {
                mpv.command(&["osd-overlay", OVERLAY, "none", ""]);
                draw_pictures(mpv, &[], 0.0, &mut pictures_shown);
                shown = false;
            }
            None => rest = true,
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
        for s in sent {
            timing.see(s, wall);
        }
        let first = timing.start(sent[0], 0.0, wall);
        let second = timing.start(sent[1], 0.0, wall);
        assert!((second - first - 2000.0).abs() < 1e-6);
        assert!(timing.start(None, 42.0, wall) == 42.0);
    }

    fn emoji(url: &str) -> JsonValue {
        serde_json::json!({"text": ":wave:", "picture": url})
    }

    #[test]
    fn a_message_with_pictures_has_a_gap_for_each() {
        let own = "https://yt3.ggpht.com/a=w48-h48";
        let message = serde_json::json!({"parts": [
            {"text": "hi ", "picture": ""},
            emoji(own),
            {"text": " yo", "picture": ""},
            emoji(own),
            emoji("https://example.com/not-youtube.png"),
        ]});
        let (text, found) = rich_of(&message, 52.0).expect("it has pictures");
        // A picture from elsewhere is left as its text.
        assert_eq!(text, format!("hi {GAP} yo{GAP}:wave:"));
        let offsets: Vec<f64> = found.iter().map(|(offset, _)| *offset).collect();
        // "hi " is 0.6 + 0.6 + 0.3 text heights, the gap one more.
        assert!(
            (offsets[0] - 1.5).abs() < 1e-9 && (offsets[1] - 4.0).abs() < 1e-9,
            "{offsets:?}"
        );
        assert!(rich_of(&serde_json::json!({"parts": []}), 52.0).is_none());
        assert!(rich_of(&serde_json::json!({"text": "plain"}), 52.0).is_none());
        // Spaces the layout trims off do not move a gap.
        let spaced = serde_json::json!({"parts": [{"text": "  ", "picture": ""}, emoji(own)]});
        assert_eq!(rich_of(&spaced, 52.0).unwrap().1[0].0, 0.0);
    }

    #[test]
    fn a_frame_writes_such_a_message_as_text_and_places_its_pictures() {
        let mut layout = Danmaku::new(danmaku::Settings::default());
        let size = danmaku::Settings::default().font_size;
        let (text, found) = rich_of(
            &serde_json::json!({"parts": [
                {"text": "wow ", "picture": ""},
                emoji("https://yt3.ggpht.com/a"),
            ]}),
            size,
        )
        .unwrap();
        let literal = danmaku::literal(&text);
        let rich = HashMap::from([(
            5,
            Rich {
                text: literal.clone(),
                paid: false,
                pictures: found,
            },
        )]);
        layout.add(danmaku::Message {
            start_ms: 0.0,
            text: literal.clone(),
            paid: false,
            picture: Some(5),
            width: None,
        });
        layout.add(danmaku::Message {
            start_ms: 0.0,
            text: "plain".into(),
            paid: false,
            picture: None,
            width: None,
        });
        let frame = layout.frame(1000.0);
        assert!(frame.contains("!5 "), "{frame}");
        let (events, placed) = arrange(&layout, &rich, &frame);
        assert!(!events.contains('!'));
        assert_eq!(events.lines().count(), 2);
        assert!(events.contains(&format!("}}{literal}")));
        assert!(events.contains("}plain"));
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].url, "https://yt3.ggpht.com/a");
        assert_eq!(placed[0].top, 0.0);
        assert!(
            (placed[0].offset - 2.1).abs() < 1e-9,
            "{}",
            placed[0].offset
        );
        // The text is drawn as the layout draws any message's.
        let own = layout.event(placed[0].x, 0.0, false, &literal);
        assert!(events.contains(own.trim_end()), "{own}");
    }

    #[test]
    fn libmpv_takes_a_picture_as_an_overlay() {
        let Some(mpv) = Mpv::new() else {
            return;
        };
        for (name, value) in [
            ("vo", "null"),
            ("ao", "null"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("terminal", "no"),
            ("idle", "yes"),
        ] {
            mpv.option(name, value);
        }
        assert!(mpv.initialize());
        let bitmap = vec![255u8; (pictures::SIDE * pictures::SIDE * 4) as usize];
        let side = pictures::SIDE.to_string();
        let stride = (pictures::SIDE * 4).to_string();
        assert!(mpv.command(&[
            "overlay-add",
            "0",
            "10",
            "20",
            &format!("&{}", bitmap.as_ptr() as usize),
            "0",
            "bgra",
            &side,
            &side,
            &stride,
        ]));
        assert!(mpv.command(&["overlay-remove", "0"]));
        mpv.destroy();
    }

    #[test]
    fn a_busy_live_batch_flies_the_paid_and_the_newest_others() {
        let list: Vec<JsonValue> = (0..100)
            .map(|n| {
                let kind = if n == 3 { "paidMessage" } else { "message" };
                serde_json::json!({"id": n, "kind": kind})
            })
            .collect();
        let ids: Vec<i64> = busiest(&list)
            .iter()
            .filter_map(|m| m["id"].as_i64())
            .collect();
        assert_eq!(ids.len(), PER_FLUSH + 1);
        assert_eq!(&ids[..3], [3, 60, 61]);
        assert_eq!(ids.last(), Some(&99));
    }

    #[test]
    fn a_frame_follows_the_display() {
        assert_eq!(frame_time(None), FRAME);
        assert_eq!(frame_time(Some(0.0)), FRAME);
        assert_eq!(
            frame_time(Some(120.0)),
            Duration::from_secs_f64(1.0 / 120.0)
        );
        assert_eq!(frame_time(Some(144.0)), Duration::from_secs_f64(1.0 / 72.0));
    }

    #[test]
    fn a_replay_glides_between_the_video_s_frames() {
        let mut clock = ReplayClock::default();
        assert_eq!(clock.at(1000.0, 16.0, true, 1.0), 1000.0);
        assert_eq!(clock.at(1000.0, 16.0, true, 1.0), 1016.0);
        assert_eq!(clock.at(9000.0, 16.0, true, 1.0), 9000.0);
        assert_eq!(clock.at(9000.0, 16.0, false, 1.0), 9000.0);
    }
}
