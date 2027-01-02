//! `lumtub.player`, the video player as a native component, with the
//! options the Flutter app plays with (gpu-next, hardware decoding with
//! software fallback, the buffer of PERFORMANCE.md). What every platform
//! shares is here: libmpv, its event thread, the props and commands. Where
//! the picture goes is the platform's (`player_windows.rs`: a composition
//! swap chain; `player_linux.rs`: a GTK GL area drawn by libmpv's render
//! API); either way the controls TSX draws after the view lie over it.
//!
//! Props: `source`, the number of a video resolved by `YouTube.resolve` or
//! `Bench.video` (null stops); `title`, `channel` and `thumbnail`, what the
//! system's media controls show, and `hasNext` and `hasPrevious`, whether
//! their Next and Previous can be pressed. Commands: `toggle`, `seek` (`{seconds}`),
//! `volume` (`{value}`, 0 to 100), `mute` (`{on}`), `pause` (`{on}`),
//! `audioOnly` (`{on}`, no picture decoded), `frame` (`{back}`, one
//! frame), `speed` (`{value}`),
//! `subtitle` (`{source, index}`, a place in `Playable.subtitles`; -1 hides),
//! `second` (the same, for the second subtitle above it), `abLoop`
//! (`{a, b}` seconds; anything else stops looping), `picture` (`{mirror,
//! rotate, zoom}`), `fit` (`{fit, boxAspect}`), `audioTrack` (`{id}` of the `tracks` event),
//! `screenshot` (`{path}`, a .png Screenshots.path named), `subSeek`
//! (`{skip}`: -1 the line before, 1 the next, 0 the line shown again),
//! `lineLoop` (loops the line shown, or ends a loop), `linePause` (`{on?,
//! starts?, ends?}`: pauses as each of those lines ends), `stats` (the
//! statistics once, as a `stats` event), `subtitlesShown` (`{on, main?, second?}`: `main` false hides only the
//! first subtitle, `second` false only the second, as the app draws that line itself),
//! `blurSecond` (`{on}`, the second subtitle mpv draws),
//! `progressEvery` (`{ms}`, 20 to 250: the least time between `progress` events),
//! `lineSound` (`{start, end}` seconds: the sound of that line is cut out of the
//! video's cache for line shadowing, as a `lineSound` event `{start, ok}`).
//! Events: `state` (`{state, message?}`) and `progress` (`{position,
//! duration, buffered, time, length}`, `time` and `length` as clocks,
//! "1:02", at most four times a second), `tracks` (`{audio: [{id, title,
//! language, selected}]}`) when the track list changes, `subText`
//! (`{text}`) when the subtitle shown changes, `secondText` (the same for the
//! second subtitle), `loop` (`{a, b}` seconds,
//! null when unset) when the A-B loop changes, `aspect` (`{aspect}`, width
//! over height as turned) when the picture's shape is known or changes,
//! `notice` (`{text}`, a message to say), `fonts` when fonts came the
//! system lacks (`FontPacks.ready`), `reconnect` (`{at}`) when the page
//! is to open the video again, `button` (`{button}`: `next` or `previous`)
//! when that button of the system's media controls is pressed, or `raise`
//! when they ask for the window (Linux).
//!
//! States follow REQUIREMENTS.md section 2: idle, loading, buffering,
//! playing, paused, seeking, ended, error. Each `loadfile` starts a new
//! generation; the end of an earlier file (mpv reports the one it replaced
//! as stopped) never changes the state of the current one.
//!
//! Release order (REQUIREMENTS.md section 1): the platform frees what draws
//! the picture, then the event thread is told to stop and waited for (at
//! most [STOP_WAIT]), then the media controls go, then libmpv is destroyed.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lumtub_player::recovery;
use nsh_core::JsonValue;
use serde_json::json;

use crate::mpv::{self, Mpv};
use crate::picture_health::Fix;
use crate::search::clock;
use crate::stream;
use crate::subtitle_files;

/// How long stopping the player waits for its event thread.
const STOP_WAIT: Duration = Duration::from_secs(3);

/// The shortest time between two `progress` events, in ms: a quarter of a
/// second, a twentieth while a study stops playback at the end of lines
/// (`progressEvery`).
static PROGRESS_EVERY: AtomicU64 = AtomicU64::new(250);

/// Whether nothing on screen shows the position (`progressQuiet`): the
/// bars are hidden, so `progress` comes once a second, as saving it needs,
/// and the window is not drawn again four times a second for nothing.
static PROGRESS_QUIET: AtomicBool = AtomicBool::new(false);
/// When the first progress the interface has not taken yet was sent, ms
/// since [since_start] counts from; 0 when it has taken them all.
static UNTAKEN_SINCE: AtomicU64 = AtomicU64::new(0);
static STALLED: AtomicBool = AtomicBool::new(false);
/// How long progress may wait for the interface before the log says so.
const STALL_MS: u64 = 10_000;

fn since_start() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// The interface took a player's progress.
pub(crate) fn progress_taken() {
    UNTAKEN_SINCE.store(0, Ordering::Relaxed);
    if STALLED.swap(false, Ordering::Relaxed) {
        crate::app_warn!("player: the interface takes progress again");
    }
}

/// A progress was sent: the log says once when the interface, busy or
/// stuck, has taken none for [STALL_MS], so what came before can be found.
fn progress_sent() {
    let now = since_start();
    let since = match UNTAKEN_SINCE.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => now,
        Err(since) => since,
    };
    if now.saturating_sub(since) >= STALL_MS && !STALLED.swap(true, Ordering::Relaxed) {
        crate::app_warn!(
            "player: the interface has taken no progress for {} s",
            (now - since) / 1000
        );
    }
}

/// The players not taken down yet.
static LIVE: Mutex<Vec<Weak<Mpv>>> = Mutex::new(Vec::new());

/// Volume balance as last asked for, and the loudness of the video playing.
#[derive(Default)]
struct Balance {
    strength: u32,
    live: bool,
    loudness: Option<f64>,
}

static BALANCE: Mutex<Balance> = Mutex::new(Balance {
    strength: 0,
    live: false,
    loudness: None,
});

/// The time between two `progress` events while [PROGRESS_QUIET].
const QUIET_EVERY: u64 = 1000;

/// The shortest time between two `progress` events now, in ms.
fn progress_every() -> u64 {
    let every = PROGRESS_EVERY.load(Ordering::Relaxed);
    if PROGRESS_QUIET.load(Ordering::Relaxed) && every >= 250 {
        QUIET_EVERY
    } else {
        every
    }
}

/// How often the media controls' timeline moves.
const TIMELINE_EVERY: Duration = Duration::from_secs(1);
/// How often a video's drawing time is read until the scaling was
/// lightened: often while it starts, where a picture far too slow shows at
/// once, then seldom.
const DRAW_CHECK_SOON: Duration = Duration::from_secs(1);
const DRAW_CHECKS_SOON: u32 = 8;
const DRAW_CHECK_EVERY: Duration = Duration::from_secs(5);

/// How often the memory in use is read while a video plays, how often it
/// is noted in the log, and the change since the last note that brings one
/// at once (lib/app/picture_health.dart `_logMemory`). The first look comes
/// early: opening a 4K video takes the most.
const MEMORY_FIRST_LOOK: Duration = Duration::from_secs(3);
const MEMORY_LOOK_EVERY: Duration = Duration::from_secs(10);
const MEMORY_NOTE_EVERY: Duration = Duration::from_secs(300);
const MEMORY_NOTE_CHANGE_MB: u64 = 256;

/// Tags of the observed properties.
const PAUSE: u64 = 1;
const TIME: u64 = 2;
const DURATION: u64 = 3;
const CACHE_WAIT: u64 = 4;
const SEEKING: u64 = 5;
const EOF: u64 = 6;
const CACHE_TIME: u64 = 7;
const SPEED: u64 = 8;
const SILENCE: u64 = 9;
const SUB_TEXT: u64 = 10;
const TRACKS: u64 = 11;
const LOOP_A: u64 = 12;
const LOOP_B: u64 = 13;
const ASPECT: u64 = 14;
const SECOND_TEXT: u64 = 15;
const VID: u64 = 16;
const ROTATE: u64 = 17;
const OSD_SIZE: u64 = 18;

/// The most of mpv's track list read, in bytes.
const MAX_TRACK_LIST: usize = 256 * 1024;
/// The longest subtitle line told to the page, in bytes.
const MAX_SUB_TEXT: usize = 4096;
/// The longest `demuxer-cache-state` read, in bytes.
const MAX_CACHE_STATE: usize = 64 * 1024;
/// The longest `audio-files` read, in bytes (only whether there are any).
const MAX_AUDIO_FILES: usize = 64 * 1024;
/// The most tracks of one kind told to the page.
const MAX_TRACKS: usize = 32;
/// The zoom levels and turns the picture takes (lib/picture_transform.dart).
const MAX_ZOOM: f64 = 4.0;

/// The audio tracks, a sound of its own address among them, and the
/// subtitles the file itself holds (those added beside it are the page's
/// own list), of mpv's track list: id, title, language and whether it
/// plays.
fn tracks(mpv: &Mpv) -> serde_json::Value {
    let list = mpv
        .string("track-list", MAX_TRACK_LIST)
        .and_then(|text| serde_json::from_str::<Vec<serde_json::Value>>(&text).ok())
        .unwrap_or_default();
    json!({"audio": listed(&list, "audio"), "subtitles": listed(&list, "sub")})
}

fn listed(list: &[serde_json::Value], kind: &str) -> Vec<serde_json::Value> {
    list.iter()
        .filter(|t| t.get("type").and_then(serde_json::Value::as_str) == Some(kind))
        .filter(|t| {
            kind != "sub" || t.get("external").and_then(serde_json::Value::as_bool) != Some(true)
        })
        .take(MAX_TRACKS)
        .map(|t| {
            let text = |key: &str| {
                t.get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect::<String>()
            };
            json!({
                "id": t.get("id").and_then(serde_json::Value::as_i64).unwrap_or(0),
                "title": text("title"),
                "language": text("lang"),
                "selected": t.get("selected").and_then(serde_json::Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// The times of the picture shown and of the sound heard, in seconds. While
/// a picture plays, libmpv's `time-pos` is its last frame's, so it stands
/// still with the picture while `audio-pts` goes on. None without either.
fn picture_time(mpv: &Mpv) -> Option<(f64, f64)> {
    Some((mpv.double("time-pos")?, mpv.double("audio-pts")?))
}

/// Whether the sound of the file open now, which comes from an address of
/// its own, is missing: the picture alone would play on in silence.
fn silent(mpv: &Mpv) -> bool {
    mpv.string("options/audio-files", MAX_AUDIO_FILES)
        .is_some_and(|files| !files.is_empty())
        && tracks(mpv)["audio"]
            .as_array()
            .is_none_or(|audio| audio.is_empty())
}

/// Sends one of the component's events (any thread).
pub(crate) type Emit = Arc<dyn Fn(&str, JsonValue) + Send + Sync>;

/// What the event thread tells the platform's video output.
#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) enum Moment {
    /// mpv reconfigured its video output.
    Reconfigured,
    /// Time passed: at least twice a second, and with every event.
    Passing { playing: bool },
}

/// The platform's video output, told on the event thread.
pub(crate) type Told = Box<dyn Fn(&Mpv, Moment) + Send>;

/// The system's media controls, as the event thread updates them.
pub(crate) trait Controls: Send + Sync {
    /// Shows [shown], when it changed.
    fn show(&self, shown: &Shown);
    /// The player's state changed to [state].
    fn state(&self, state: &str);
    /// The video is at [position] of [duration] seconds and plays at speed
    /// [rate].
    fn timeline(&self, position: f64, duration: f64, rate: f64);
    /// Keeps the screen on [on], on the systems that ask through the
    /// controls (`screen_awake`).
    fn awake(&self, _on: bool) {}
}

/// The media controls, made on the UI thread once the window shows.
pub(crate) type Media = Arc<Mutex<Option<Arc<dyn Controls>>>>;

/// What the media controls show of the video.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Shown {
    pub(crate) title: String,
    pub(crate) channel: String,
    pub(crate) thumbnail: String,
    /// Whether the page has a video to play after and before this one: the
    /// controls' Next and Previous, which come back as `button`.
    pub(crate) next: bool,
    pub(crate) previous: bool,
}

impl Shown {
    /// Whether [other] is of the same video: only its buttons may differ.
    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn same_video(&self, other: &Shown) -> bool {
        (&self.title, &self.channel, &self.thumbnail)
            == (&other.title, &other.channel, &other.thumbnail)
    }

    /// Takes prop [name]; true when it is one of these.
    pub(crate) fn set(&mut self, name: &str, value: Option<&JsonValue>) -> bool {
        let text = || {
            value
                .and_then(JsonValue::as_str)
                .map(|t| t.chars().take(300).collect::<String>())
                .unwrap_or_default()
        };
        let on = || value.and_then(JsonValue::as_bool).unwrap_or(false);
        match name {
            "hasNext" => self.next = on(),
            "hasPrevious" => self.previous = on(),
            "title" => self.title = text(),
            "channel" => self.channel = text(),
            "thumbnail" => self.thumbnail = text(),
            _ => return false,
        }
        true
    }
}

/// The options every platform plays with; the platform adds its video
/// output's.
pub(crate) const OPTIONS: [(&str, &str); 18] = [
    ("hwdec", "auto-safe"),
    ("keep-open", "yes"),
    ("cache", "yes"),
    ("cache-secs", "60"),
    ("demuxer-max-bytes", "100MiB"),
    ("cache-on-disk", "no"),
    ("ytdl", "no"),
    ("config", "no"),
    ("load-scripts", "no"),
    ("osc", "no"),
    ("osd-level", "0"),
    // The frames kept with saved words: enough for a card, a fraction of
    // the default's size. Screenshots are PNG files.
    ("screenshot-jpeg-quality", "80"),
    ("input-default-bindings", "no"),
    ("input-vo-keyboard", "no"),
    ("input-cursor", "no"),
    ("cursor-autohide", "no"),
    ("terminal", "no"),
    ("network-timeout", "20"),
];

/// How an HDR picture is mapped to standard range where mpv draws it; on
/// iOS and macOS the system's video layer takes the frames as they are.
const TONE_MAPPING: &[(&str, &str)] = if cfg!(any(target_os = "ios", target_os = "macos")) {
    &[]
} else {
    &lumtub_player::dynamic_range::TONE_MAPPING
};

/// libmpv and its event thread.
pub(crate) struct Running {
    pub(crate) mpv: Arc<Mpv>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    finished: mpsc::Receiver<()>,
    /// The generation of the file playing; events of earlier ones are
    /// dropped.
    generation: Arc<AtomicU64>,
    pub(crate) media: Media,
    emit: Emit,
    /// The playing video's SponsorBlock segments: start, end, category.
    skips: Skips,
    /// Whether silence is skipped, and the viewer's own speed.
    silence: Silence,
    stops: Stops,
    /// The options libmpv has of what Settings chose; empty in a
    /// measurement, which keeps its own.
    applied: Mutex<Vec<(String, String)>>,
    /// The statistics are being read.
    stats_reading: Arc<AtomicBool>,
    /// The video held until its translated subtitles are loaded.
    held: Arc<crate::subtitle_hold::Hold>,
    /// Nobody sees the window.
    unseen: Arc<AtomicBool>,
    /// Danmaku over the picture.
    bullets: crate::danmaku::Bullets,
    /// Pauses when the headphones are pulled out.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    _output: crate::output_watch::OutputWatch,
}

/// How long before a line's end playback pauses at normal speed: libmpv
/// takes that long to stop, and the next line may start where this ends.
const LINE_LEAD: f64 = 0.12;
/// A step longer than this between two positions is a seek.
const LINE_SEEK: f64 = 1.5;
/// The most lines kept to pause after.
const MOST_STOPS: usize = 200_000;

/// "Pause after each line" (`LinePause`): the lines of the video playing,
/// in order of start, and where playback was last.
#[derive(Default)]
pub(crate) struct LineStops {
    /// The video playing, which the lines and an A-B loop belong to.
    video: String,
    on: bool,
    lines: Vec<(f64, f64)>,
    last: Option<f64>,
}

impl LineStops {
    /// Takes the video now playing; true when it is another one, whose
    /// lines are then forgotten.
    fn open(&mut self, video: &str) -> bool {
        let other = self.video != video;
        self.last = None;
        if other {
            video.clone_into(&mut self.video);
            self.lines.clear();
        }
        other
    }

    /// Whether playback, now at `position`, passed where the line playing
    /// at the last one pauses. A seek never pauses.
    fn observe(&mut self, position: f64, rate: f64) -> bool {
        let Some(last) = self.last.replace(position) else {
            return false;
        };
        let speed = rate.clamp(0.25, 4.0);
        if !self.on || position <= last || position - last > LINE_SEEK * speed {
            return false;
        }
        let Some(index) = self.lines.partition_point(|l| l.0 <= last).checked_sub(1) else {
            return false;
        };
        let (start, end) = self.lines[index];
        let at = (end - LINE_LEAD * speed).max(start);
        last < at && position >= at
    }
}

type Stops = Arc<Mutex<LineStops>>;

/// Skip silence's state, shared with the event thread.
type Silence = Arc<Mutex<crate::silence::Skipper>>;

/// Parts of the playing video to skip, as the watch page hands them over.
type Skips = Arc<Mutex<SkipParts>>;

/// The parts still to skip, and where those already skipped start: each is
/// skipped once, so seeking back into one plays it.
#[derive(Default)]
struct SkipParts {
    list: Vec<(f64, f64, String)>,
    done: Vec<f64>,
}

impl SkipParts {
    /// Takes the parts of the video; none at all belong to another one.
    fn set(&mut self, mut parts: Vec<(f64, f64, String)>) {
        if parts.is_empty() {
            self.done.clear();
        }
        parts.retain(|(start, ..)| !self.done.contains(start));
        self.list = parts;
    }

    /// Where to jump from [position], and the category left out.
    fn take(&mut self, position: f64, duration: f64) -> Option<(f64, String)> {
        let (end, category) = crate::extras::skip_from(&self.list, position, duration)?;
        let category = category.to_owned();
        let done = &mut self.done;
        self.list.retain(|(start, other, _)| {
            let jumped = *start < end && *other > position;
            if jumped {
                done.push(*start);
            }
            !jumped
        });
        Some((end, category))
    }
}

/// The options every player has and those that follow from what Settings
/// chose, the later of a name winning.
fn options(chosen: &crate::playback::Settings) -> Vec<(String, String)> {
    let fixed = OPTIONS.into_iter().chain(TONE_MAPPING.iter().copied());
    let own = |(name, value): (&str, String)| (name.to_owned(), value);
    fixed
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .chain(chosen.options().into_iter().map(own))
        .chain(crate::engine_options::options(chosen))
        .chain(crate::sub_style::style().options().into_iter().map(own))
        .chain(crate::tuning::tuning().options())
        .collect()
}

/// The options that are not as [before] any more in [now], each with the
/// value that wins; none for one that is gone.
fn changed<'a>(
    before: &'a [(String, String)],
    now: &'a [(String, String)],
) -> Vec<(&'a str, Option<&'a str>)> {
    let last = |list: &'a [(String, String)]| -> BTreeMap<&'a str, &'a str> {
        list.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect()
    };
    let (before, now) = (last(before), last(now));
    let gone = before.keys().filter(|name| !now.contains_key(*name));
    now.iter()
        .filter(|(name, value)| before.get(*name) != Some(value))
        .map(|(name, value)| (*name, Some(*value)))
        .chain(gone.map(|name| (*name, None)))
        .collect()
}

/// Creates libmpv with [OPTIONS] and the platform's [video] options, and
/// its event thread; none when libmpv is missing or refuses to start.
pub(crate) fn start(video: &[(&str, String)], emit: Emit, told: Told) -> Option<Running> {
    let mpv = Mpv::new()?;
    let measured = crate::bench::mpv_options();
    let chosen = crate::playback::settings();
    let applied = options(&chosen);
    let all = video
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .chain(
            applied
                .iter()
                .chain(&measured)
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
    let custom = crate::tuning::tuning().custom_names();
    let mut refused = Vec::new();
    for (name, value) in all {
        if !mpv.option(name, value) {
            if custom.iter().any(|c| c.as_str() == name) {
                refused.push(name.to_owned());
            }
            // A libmpv built without Lua (iOS's) has neither of the first
            // two, nothing to turn off; one before 0.41 keeps libass's own
            // cache sizes.
            if matches!(name, "ytdl" | "osc") || name.ends_with("-bitmap-max-size") {
                crate::app_debug!("player: this libmpv has no option {name}");
            } else {
                crate::app_warn!("player: mpv refused option {name}");
            }
        }
    }
    if !mpv.initialize() {
        crate::app_warn!("player: mpv did not initialise");
        mpv.destroy();
        return None;
    }
    let version = mpv.string("mpv-version", 200).unwrap_or_default();
    crate::components::note_libmpv(&version);
    crate::app_info!("player: {version}");
    mpv.observe(PAUSE, "pause", mpv::FORMAT_FLAG);
    mpv.observe(TIME, "time-pos", mpv::FORMAT_DOUBLE);
    mpv.observe(DURATION, "duration", mpv::FORMAT_DOUBLE);
    mpv.observe(CACHE_WAIT, "paused-for-cache", mpv::FORMAT_FLAG);
    mpv.observe(SEEKING, "seeking", mpv::FORMAT_FLAG);
    mpv.observe(EOF, "eof-reached", mpv::FORMAT_FLAG);
    mpv.observe(CACHE_TIME, "demuxer-cache-time", mpv::FORMAT_DOUBLE);
    mpv.observe(SPEED, "speed", mpv::FORMAT_DOUBLE);
    mpv.observe(SILENCE, crate::silence::PROPERTY, mpv::FORMAT_NONE);
    observe_lines(&mpv);
    mpv.observe(TRACKS, "track-list", mpv::FORMAT_NONE);
    mpv.observe(LOOP_A, "ab-loop-a", mpv::FORMAT_NONE);
    mpv.observe(LOOP_B, "ab-loop-b", mpv::FORMAT_NONE);
    mpv.observe(ASPECT, "video-params/aspect", mpv::FORMAT_DOUBLE);
    mpv.observe(ROTATE, "video-params/rotate", mpv::FORMAT_DOUBLE);
    mpv.observe(VID, "vid", mpv::FORMAT_NONE);
    mpv.log_messages(log_level());
    let mpv = Arc::new(mpv);
    LIVE.lock()
        .expect("lock poisoned by a panic")
        .push(Arc::downgrade(&mpv));
    PROGRESS_QUIET.store(false, Ordering::Relaxed);
    let lighten = measured.is_empty() && chosen.lightenable();
    let stop = Arc::new(AtomicBool::new(false));
    let generation = Arc::new(AtomicU64::new(0));
    let media: Media = Arc::new(Mutex::new(None));
    let skips: Skips = Arc::default();
    let silence: Silence = Arc::default();
    let stops: Stops = Arc::default();
    let unseen: Arc<AtomicBool> = Arc::default();
    let (done, finished) = mpsc::channel();
    let thread = {
        let (mpv, stop, generation, media, emit, skips, silence, unseen, stops) = (
            Arc::clone(&mpv),
            Arc::clone(&stop),
            Arc::clone(&generation),
            Arc::clone(&media),
            Arc::clone(&emit),
            Arc::clone(&skips),
            Arc::clone(&silence),
            Arc::clone(&unseen),
            Arc::clone(&stops),
        );
        std::thread::Builder::new()
            .name("lumtub-mpv-events".into())
            .spawn(move || {
                events(
                    &mpv,
                    &stop,
                    Playing {
                        generation: &generation,
                        skips: &skips,
                        silence: &silence,
                        unseen: &unseen,
                        stops: &stops,
                        refused,
                    },
                    &media,
                    &*emit,
                    &*told,
                    lighten,
                );
                let _ = done.send(());
            })
            .ok()?
    };
    let bullets = crate::danmaku::Bullets::start(Arc::clone(&mpv), Arc::clone(&stop));
    Some(Running {
        bullets,
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        _output: crate::output_watch::OutputWatch::new(Arc::downgrade(&mpv)),
        mpv,
        stop,
        thread,
        finished,
        generation,
        media,
        emit,
        skips,
        silence,
        stops,
        unseen,
        stats_reading: Arc::new(AtomicBool::new(false)),
        applied: Mutex::new(if measured.is_empty() {
            applied
        } else {
            Vec::new()
        }),
        held: Arc::default(),
    })
}

/// Silences every player at once, before the page or the app takes them
/// down: a view is dropped only when the interface comes to it, and at the
/// app's end that is after its engine has stopped.
pub(crate) fn hush_all() {
    for mpv in LIVE.lock().expect("lock poisoned by a panic").iter() {
        if let Some(mpv) = mpv.upgrade() {
            mpv.hush();
            crate::app_info!("player: silenced before it closes");
        }
    }
}

/// Has every player open its audio output again, after iOS lent the audio
/// session to the microphone.
#[cfg(target_os = "ios")]
pub(crate) fn reload_audio() {
    for mpv in LIVE.lock().expect("lock poisoned by a panic").iter() {
        if let Some(mpv) = mpv.upgrade() {
            mpv.command(&["ao-reload"]);
        }
    }
}

/// Whether a player has not been taken down yet.
#[cfg(windows)]
pub(crate) fn any_live() -> bool {
    LIVE.lock()
        .expect("lock poisoned by a panic")
        .iter()
        .any(|mpv| mpv.strong_count() > 0)
}

/// How much libmpv tells: what it does as well while Lumtub's log keeps
/// everything.
fn log_level() -> &'static str {
    if crate::app_log::kept(log::Level::Debug) {
        "info"
    } else {
        "warn"
    }
}

/// Reports the state the player starts in when libmpv is missing.
pub(crate) fn missing(emit: &Emit) {
    emit("state", json!({"state": "error", "message": mpv::LIBRARY}));
}

impl Running {
    fn state(&self, state: &str, message: Option<&str>) {
        (self.emit)("state", json!({"state": state, "message": message}));
    }

    /// Plays video [source] (a `Playable` number); none stops.
    pub(crate) fn play(&self, source: Option<u64>) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        // A player silenced to close is used again after all.
        if source.is_some() && self.mpv.unhush() {
            self.mpv.set_property("pause", "no");
        }
        self.skips
            .lock()
            .expect("lock poisoned by a panic")
            .list
            .clear();
        if source.is_some() {
            self.take_settings();
        }
        // A new video starts at the viewer's speed, not in silence.
        if let Some(back) = self
            .silence
            .lock()
            .expect("lock poisoned by a panic")
            .disable()
        {
            self.mpv.set_property("speed", &format!("{back:.2}"));
        }
        let Some(number) = source else {
            crate::reconnect::opened("");
            self.mpv.command(&["stop"]);
            self.state("idle", None);
            return;
        };
        let Some(addresses) = stream::addresses(number) else {
            self.state("error", Some("This video has to be opened again."));
            return;
        };
        {
            let mut balance = BALANCE.lock().expect("lock poisoned by a panic");
            balance.loudness = addresses.loudness;
            let (strength, live) = (balance.strength, balance.live);
            drop(balance);
            if strength > 0 {
                self.balance(strength, live);
            }
        }
        // A loop, a turned or zoomed picture and the lines to pause after
        // belong to the video they were set on.
        let video = if addresses.id.is_empty() {
            number.to_string()
        } else {
            addresses.id.clone()
        };
        if self
            .stops
            .lock()
            .expect("lock poisoned by a panic")
            .open(&video)
        {
            for (name, value) in [
                ("ab-loop-a", "no"),
                ("ab-loop-b", "no"),
                ("vf", ""),
                ("video-rotate", "0"),
                ("video-zoom", "0"),
            ] {
                self.mpv.set_property(name, value);
            }
            crate::scrobble::begin();
        }
        // A video opened again after a failure goes on where it stopped;
        // a live one at its live edge.
        // A file is not read again from the network after a failure.
        let reopened = if addresses.local() { "" } else { &addresses.id };
        let start = crate::reconnect::opened(reopened).filter(|_| addresses.live.is_none());
        let (use_relay, use_split) = crate::reconnect::allowed();
        let opening = crate::stream_relay::open(&addresses, use_relay, use_split);
        crate::reconnect::routed(opening.relayed, opening.split, addresses.live.is_some());
        // The relay asks YouTube in chunks itself; libmpv asking it in small
        // pieces would only cut those short. Not every libmpv has the option.
        let request = if opening.relayed {
            "64MiB"
        } else {
            lumtub_player::engine::CURL_REQUEST_SIZE
        };
        self.mpv.set_property("curl-max-request-size", request);
        let mut options = Vec::new();
        if !opening.user_agent.is_empty() {
            options.push(format!("user-agent={}", quoted(&opening.user_agent)));
        }
        if let Some(proxy) = &opening.proxy {
            options.push(format!("http-proxy={}", quoted(proxy)));
        }
        if let Some(audio) = &opening.audio {
            options.push(format!("audio-files-append={}", quoted(audio)));
        }
        if let Some(start) = start {
            options.push(format!("start={start:.3}"));
        }
        // The subtitles of a file are the ones picked here, as when it
        // streams: not a track inside it nor those beside it.
        if addresses.local() {
            options.push("sid=no,sub-auto=no".to_owned());
        }
        let options = options.join(",");
        self.state("loading", None);
        crate::learning_media::playing(&self.mpv, &addresses.id);
        #[cfg(windows)]
        crate::libmpv_copies::starting();
        // mpv 0.38 put an index before the options; the distributions'
        // older libmpv takes the options third.
        let video = opening.video.as_str();
        if !self
            .mpv
            .command(&["loadfile", video, "replace", "-1", &options])
            && !self.mpv.command(&["loadfile", video, "replace", &options])
        {
            self.state("error", Some("Did not start"));
        }
    }

    /// Gives libmpv what Settings changed since the last video, as the page
    /// keeps one player from video to video.
    fn take_settings(&self) {
        self.mpv.log_messages(log_level());
        let mut applied = self.applied.lock().expect("lock poisoned by a panic");
        if applied.is_empty() {
            return;
        }
        let now = options(&crate::playback::settings());
        let changes = changed(&applied, &now);
        for (name, value) in &changes {
            let value = match value {
                Some(value) => (*value).to_owned(),
                None => self
                    .mpv
                    .string(&format!("option-info/{name}/default-value"), 4096)
                    .unwrap_or_default(),
            };
            if !self.mpv.set_property(name, &value) {
                crate::app_warn!("player: mpv refused {name} between videos");
            }
        }
        if !changes.is_empty() {
            let names: Vec<&str> = changes.iter().map(|(name, _)| *name).collect();
            crate::app_info!("player: settings changed: {}", names.join(", "));
        }
        *applied = now;
    }

    /// Plays silent stretches faster [on], or no longer.
    fn skip_silence(&self, on: bool) {
        let mut silence = self.silence.lock().expect("lock poisoned by a panic");
        if self
            .mpv
            .string("af", 64 * 1024)
            .is_some_and(|chain| chain.contains(&format!("@{}:", crate::silence::LABEL)))
        {
            self.mpv
                .command(&["af", "remove", &format!("@{}", crate::silence::LABEL)]);
        }
        if let Some(back) = silence.disable() {
            self.mpv.set_property("speed", &format!("{back:.2}"));
        }
        if on {
            silence.enable(self.mpv.double("speed").unwrap_or(1.0));
            if !self.mpv.command(&["af", "add", crate::silence::FILTER]) {
                crate::app_warn!("player: mpv refused the silence filter");
                silence.disable();
            }
        }
    }

    /// Volume balance at [strength] (0 takes it out); setting `af` replaces the
    /// chain, so the filter is put in again.
    fn balance(&self, strength: u32, live: bool) {
        let loudness = {
            let mut balance = BALANCE.lock().expect("lock poisoned by a panic");
            (balance.strength, balance.live) = (strength, live);
            balance.loudness
        };
        let label = format!("@{}", crate::volume_balance::LABEL);
        if self
            .mpv
            .string("af", 64 * 1024)
            .is_some_and(|chain| chain.contains(&format!("{label}:")))
        {
            self.mpv.command(&["af", "remove", &label]);
        }
        if strength == 0 {
            return;
        }
        // A libmpv built without alimiter still has the normaliser.
        if !self.mpv.command(&[
            "af",
            "add",
            &crate::volume_balance::filter(strength, loudness, live, true),
        ]) && !self.mpv.command(&[
            "af",
            "add",
            &crate::volume_balance::filter(strength, loudness, live, false),
        ]) {
            crate::app_warn!("player: mpv refused the volume balance filter");
        }
    }

    /// Goes to [seconds], as every seek does (`reconnect::seek`).
    fn seek(&self, seconds: f64) {
        crate::reconnect::seek(&self.mpv, &*self.emit, seconds);
    }

    /// Goes `seconds` on from where it is, back when negative. mpv adds up
    /// those asked for while it still seeks, so every press of a key counts.
    fn seek_by(&self, seconds: f64) {
        if crate::reconnect::split() {
            let now = self.mpv.double("time-pos").unwrap_or(0.0);
            return self.seek((now + seconds).max(0.0));
        }
        self.mpv
            .command(&["seek", &format!("{seconds:.3}"), "relative+exact"]);
    }

    /// The player as the translated subtitles reach it from other threads.
    fn files(&self) -> subtitle_files::Player {
        subtitle_files::Player {
            mpv: Arc::downgrade(&self.mpv),
            stop: Arc::clone(&self.stop),
            generation: Arc::clone(&self.generation),
            emit: Arc::clone(&self.emit),
            held: Arc::clone(&self.held),
        }
    }

    /// Shows subtitle [index] of video [source] (`Playable::subtitles`)
    /// in place of the one shown; a negative index hides subtitles. The
    /// video that just [opens] waits for a translation.
    fn subtitle(&self, source: Option<f64>, index: Option<f64>, opens: bool) {
        let ask = subtitle_files::MAIN.ask();
        // A shown subtitle's track number; none when subtitles are hidden.
        if self.mpv.int64("sid").is_some() {
            self.mpv.command(&["sub-remove"]);
        }
        let (Some(source), Some(index)) = (source, index) else {
            subtitle_files::main_off(self.files());
            return;
        };
        if index < 0.0 || source < 1.0 {
            subtitle_files::main_off(self.files());
            self.mpv.set_property("sid", "no");
            self.none_comes(false);
            return;
        }
        let url = stream::addresses(source as u64).and_then(|a| a.subtitle(index as usize));
        let Some(url) = url else {
            crate::app_debug!("player: no subtitle {index} for this video");
            return;
        };
        let files = self.files();
        if opens && subtitle_files::translated(&url) {
            files.hold(false);
        }
        subtitle_files::add(&files, &url, "select", (&subtitle_files::MAIN, ask), |_| {});
    }

    /// The first or [second] subtitle is hidden: no video waits for it.
    fn none_comes(&self, second: bool) {
        self.files()
            .subtitle_came(self.generation.load(Ordering::SeqCst), second);
    }

    /// Shows subtitle [index] of video [source] above the first as the
    /// second subtitle, in place of the one shown; a negative index hides
    /// it. The video that just [opens] waits for a translation.
    fn second(&self, source: Option<f64>, index: Option<f64>, opens: bool) {
        let ask = subtitle_files::SECOND.ask();
        if let Some(id) = self.mpv.int64("secondary-sid") {
            self.mpv.command(&["sub-remove", &id.to_string()]);
        }
        let (Some(source), Some(index)) = (source, index) else {
            return;
        };
        if index < 0.0 || source < 1.0 {
            self.mpv.set_property("secondary-sid", "no");
            self.none_comes(true);
            return;
        }
        let url = stream::addresses(source as u64).and_then(|a| a.subtitle(index as usize));
        let Some(url) = url else {
            crate::app_debug!("player: no subtitle {index} for this video");
            return;
        };
        let url = subtitle_files::from_first(url);
        // Added without taking the first subtitle's place, then shown as
        // the second: the newest track is the one just added.
        let show = |mpv: &Mpv| {
            let added = mpv
                .int64("track-list/count")
                .and_then(|n| mpv.int64(&format!("track-list/{}/id", n - 1)));
            if let Some(id) = added {
                mpv.set_property("secondary-sid", &id.to_string());
                place_second(mpv);
            }
        };
        let files = self.files();
        if opens && subtitle_files::translated(&url) {
            files.hold(true);
        }
        subtitle_files::add(&files, &url, "auto", (&subtitle_files::SECOND, ask), show);
    }

    /// Shows or hides the first and second subtitle mpv draws.
    fn show_subtitles(&self, (main, second): (bool, bool)) {
        let shown = |on: bool| if on { "yes" } else { "no" };
        self.mpv.set_property("sub-visibility", shown(main));
        self.mpv
            .set_property("secondary-sub-visibility", shown(second));
    }

    /// Runs the component's command [name] with [args].
    pub(crate) fn command(&self, name: &str, args: &JsonValue) {
        let number = |key: &str| {
            args.get(key)
                .and_then(JsonValue::as_f64)
                .filter(|n| n.is_finite())
        };
        match name {
            // The same video again after a failure.
            "reload" => self.play(number("source").map(|n| n as u64)),
            "toggle" => {
                self.files().let_go();
                self.mpv.command(&["cycle", "pause"]);
            }
            "seek" => {
                if let Some(seconds) = number("seconds").filter(|s| *s >= 0.0) {
                    self.seek(seconds);
                }
            }
            "seekBy" => {
                if let Some(seconds) = number("seconds").filter(|s| s.is_finite()) {
                    self.seek_by(seconds);
                }
            }
            "volume" => {
                let loudest = f64::from(crate::playback::settings().volume_max);
                if let Some(value) = number("value") {
                    self.mpv
                        .set_property("volume", &format!("{:.0}", value.clamp(0.0, loudest)));
                }
            }
            "pause" => {
                self.files().let_go();
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.mpv
                    .set_property("pause", if on { "yes" } else { "no" });
            }
            "frame" => {
                // One frame back or on; mpv pauses on it.
                let back = args
                    .get("back")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                self.mpv.command(&[if back {
                    "frame-back-step"
                } else {
                    "frame-step"
                }]);
            }
            "audioOnly" => {
                // No picture is decoded while the window is hidden; the
                // video track comes back as it was.
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.mpv.set_property("vid", if on { "no" } else { "auto" });
            }
            // A desktop's window is minimised, in the tray or behind the
            // lock screen.
            "unseen" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.unseen.store(on, Ordering::Relaxed);
            }
            "subtitlesShown" => {
                // Picture in picture and the mini player may hide them; the
                // tracks chosen stay as they are.
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(true);
                let main = args.get("main").and_then(JsonValue::as_bool).unwrap_or(on);
                let second = args
                    .get("second")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(on);
                self.show_subtitles(crate::sub_style::ask_shown(main, second));
            }
            "subtitleBars" => {
                let up = args.get("up").and_then(JsonValue::as_bool) == Some(true);
                let touch = args.get("touch").and_then(JsonValue::as_bool) == Some(true);
                let position = crate::sub_style::set_bars(up, touch);
                self.mpv.set_property("sub-pos", &position.to_string());
                place_second(&self.mpv);
            }
            "mute" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.mpv.set_property("mute", if on { "yes" } else { "no" });
            }
            "loop" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.mpv
                    .set_property("loop-file", if on { "inf" } else { "no" });
            }
            "speed" => {
                if let Some(value) = number("value") {
                    self.mpv
                        .set_property("speed", &format!("{:.2}", value.clamp(0.1, 5.0)));
                }
            }
            "subtitle" | "second" => {
                let opens = args
                    .get("opens")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                let (source, index) = (number("source"), number("index"));
                if name == "second" {
                    self.second(source, index, opens);
                } else {
                    self.subtitle(source, index, opens);
                }
            }
            "silence" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                self.skip_silence(on);
            }
            "balance" => {
                let strength = number("strength").unwrap_or(0.0).clamp(0.0, 100.0) as u32;
                let live = args
                    .get("live")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                self.balance(strength, live);
            }
            "tune" => {
                for (name, value) in crate::tuning::tuning().live() {
                    self.mpv.set_property(name, &value);
                }
                // The audio session is set as the output opens: opened
                // again when the audio mix changed.
                if cfg!(target_os = "ios") {
                    let wanted = crate::tuning::tuning().options();
                    if let Some((name, value)) =
                        wanted.iter().rev().find(|(n, _)| n == "audio-exclusive")
                        && self.mpv.string(name, 8).as_ref() != Some(value)
                    {
                        self.mpv.set_property(name, value);
                        self.mpv.command(&["ao-reload"]);
                    }
                }
            }
            "subtitleView" => {
                let small = args.get("small").and_then(JsonValue::as_bool) == Some(true);
                let mini = args.get("mini").and_then(JsonValue::as_bool) == Some(true);
                if let Some(shown) = number("width")
                    .zip(number("height"))
                    .and_then(|(w, h)| crate::sub_style::mini_view(w, h, mini))
                {
                    self.show_subtitles(shown);
                }
                let stretched = args.get("stretched").and_then(JsonValue::as_bool) == Some(true);
                let view = number("width").zip(number("height")).and_then(|(w, h)| {
                    let aspect = if stretched && STRETCHES_LINES {
                        w / h
                    } else {
                        number("aspect").unwrap_or(0.0)
                    };
                    crate::sub_style::View::new(w, h, aspect, small)
                });
                if view.is_some_and(crate::sub_style::set_view) {
                    for (name, value) in crate::sub_style::style().options() {
                        self.mpv.set_property(name, &value);
                    }
                    place_second(&self.mpv);
                    subtitle_files::restyle(self.files());
                }
            }
            "restyle" => {
                for (name, value) in crate::sub_style::style().options() {
                    self.mpv.set_property(name, &value);
                }
                place_second(&self.mpv);
                subtitle_files::restyle(self.files());
            }
            "blurSecond" => {
                let on = args.get("on").and_then(JsonValue::as_bool) == Some(true);
                if crate::sub_style::set_blurred(on) {
                    subtitle_files::restyle(self.files());
                }
            }
            "linePause" => {
                let numbers = |key: &str| {
                    args.get(key)
                        .and_then(JsonValue::as_array)
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                        .iter()
                        .take(MOST_STOPS)
                        .map(|n| n.as_f64().unwrap_or(f64::NAN))
                };
                let mut stops = self.stops.lock().expect("lock poisoned by a panic");
                if let Some(on) = args.get("on").and_then(JsonValue::as_bool) {
                    stops.on = on;
                }
                // Without lines, only the switch changes.
                if args.get("starts").is_some() {
                    stops.lines = numbers("starts").zip(numbers("ends")).collect();
                    stops.last = None;
                }
            }
            "skips" => {
                let list = args
                    .get("segments")
                    .and_then(JsonValue::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let mut kept: Vec<(f64, f64, String)> = list
                    .iter()
                    .take(crate::extras::MAX_SEGMENTS)
                    .filter_map(|s| {
                        let start = s.get("start")?.as_f64().filter(|n| n.is_finite())?;
                        let end = s
                            .get("end")?
                            .as_f64()
                            .filter(|n| n.is_finite() && *n > start)?;
                        let category = s.get("category")?.as_str()?;
                        crate::extras::CATEGORIES
                            .contains(&category)
                            .then(|| (start, end, category.to_owned()))
                    })
                    .collect();
                kept.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.skips
                    .lock()
                    .expect("lock poisoned by a panic")
                    .set(kept);
            }
            "abLoop" => {
                // Both points, or neither: mpv loops from A to B.
                let point = |key: &str| number(key).filter(|n| *n >= 0.0);
                let (a, b) = match (point("a"), point("b")) {
                    (Some(a), Some(b)) if b > a => (format!("{a:.3}"), format!("{b:.3}")),
                    _ => ("no".to_owned(), "no".to_owned()),
                };
                self.mpv.set_property("ab-loop-a", &a);
                self.mpv.set_property("ab-loop-b", &b);
            }
            "progressEvery" => {
                let ms = number("ms").map_or(250.0, |m| m.clamp(20.0, 250.0));
                PROGRESS_EVERY.store(ms as u64, Ordering::Relaxed);
            }
            "progressQuiet" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                PROGRESS_QUIET.store(on, Ordering::Relaxed);
            }
            "lineSound" => {
                if let (Some(start), Some(end)) = (number("start"), number("end")) {
                    crate::learning_shadow::cut(&self.mpv, &self.emit, start, end);
                }
            }
            "stats" => crate::stats::read(&self.mpv, &self.emit, &self.stats_reading),
            "subSeek" => {
                // To the line [skip] lines on; 0 replays the line shown.
                let skip = number("skip").map_or(0, |s| s.clamp(-1.0, 1.0) as i64);
                self.mpv.command(&["sub-seek", &skip.to_string()]);
            }
            "lineLoop" => {
                // Loops the line shown, or ends a loop (`toggleLineLoop`).
                let looping = self.mpv.double("ab-loop-a").is_some();
                let line = (self.mpv.double("sub-start"), self.mpv.double("sub-end"));
                let (a, b) = match line {
                    (Some(a), Some(b)) if !looping && b > a => {
                        (format!("{a:.3}"), format!("{b:.3}"))
                    }
                    _ => ("no".to_owned(), "no".to_owned()),
                };
                self.mpv.set_property("ab-loop-a", &a);
                self.mpv.set_property("ab-loop-b", &b);
            }
            "picture" => {
                // Mirrored, turned and zoomed by the renderer
                // (PictureTransform): hflip, video-rotate, video-zoom (log2).
                let mirror = args
                    .get("mirror")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                self.mpv
                    .set_property("vf", if mirror { "hflip" } else { "" });
                let turn = number("rotate").map_or(0, |r| (r.round() as i64).rem_euclid(360));
                let turn = if turn % 90 == 0 { turn } else { 0 };
                self.mpv.set_property("video-rotate", &turn.to_string());
                let zoom = number("zoom").map_or(1.0, |z| z.clamp(1.0, MAX_ZOOM));
                self.mpv
                    .set_property("video-zoom", &format!("{:.4}", zoom.log2()));
            }
            "fit" => {
                // How the picture fills its box (VideoFit): `contain`,
                // `fill` (stretched), `cover` (cropped), `fitWidth` and
                // `fitHeight` (one side meets the box's, the other cropped
                // or bordered), `none` (its own pixels), `4:3`, `16:9`.
                let fit = args
                    .get("fit")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("contain");
                let box_aspect = number("boxAspect").filter(|a| *a > 0.0);
                let video_aspect = shown_aspect(&self.mpv);
                let wider = match (box_aspect, video_aspect) {
                    (Some(b), Some(v)) => Some(b > v),
                    _ => None,
                };
                let crop = match fit {
                    "cover" => true,
                    "fitWidth" => wider == Some(true),
                    "fitHeight" => wider == Some(false),
                    _ => false,
                };
                self.mpv
                    .set_property("keepaspect", if fit == "fill" { "no" } else { "yes" });
                self.mpv
                    .set_property("panscan", if crop { "1.0" } else { "0.0" });
                self.mpv
                    .set_property("video-unscaled", if fit == "none" { "yes" } else { "no" });
                let ratio = match fit {
                    "4:3" => "4:3",
                    "16:9" => "16:9",
                    _ => "-1",
                };
                // A ratio stretches the picture to it, bordered in the box.
                self.mpv.set_property("video-aspect-override", ratio);
            }
            "fileSubtitle" => {
                if let Some(id) = number("id").filter(|id| *id >= 1.0) {
                    self.mpv.set_property("sid", &format!("{id:.0}"));
                }
            }
            "audioTrack" => {
                if let Some(id) = number("id").filter(|id| *id >= 1.0) {
                    self.mpv.set_property("aid", &format!("{id:.0}"));
                }
            }
            "screenshot" => {
                if let Some(path) = screenshot_path(args) {
                    self.mpv.command(&["screenshot-to-file", path, "video"]);
                }
            }
            "danmaku" => self.bullets.set(args),
            "danmakuAdd" => self.bullets.add(args),
            _ => crate::app_debug!("player: unknown command {name}"),
        }
    }

    /// Stops the event thread, drops the media controls, then destroys
    /// libmpv. When the thread is stuck inside libmpv, the handle is left
    /// to it rather than destroyed under it.
    pub(crate) fn stop(self) {
        self.mpv.hush();
        self.end();
    }

    /// [Running::stop] off this thread, then [after]: libmpv may take
    /// seconds to let go of a stream or a video output, which the window
    /// must not wait for. The media controls belong to the window and go
    /// at once.
    #[cfg(windows)]
    pub(crate) fn stop_aside(self, after: impl FnOnce() + Send + 'static) {
        self.mpv.hush();
        self.media.lock().expect("lock poisoned by a panic").take();
        std::thread::spawn(move || {
            self.end();
            after();
        });
    }

    fn end(mut self) {
        let asked = Instant::now();
        // Its sound ends now, however long the rest takes.
        self.mpv.hush();
        self.stop.store(true, Ordering::SeqCst);
        self.bullets.join();
        self.mpv.wakeup();
        if self.finished.recv_timeout(STOP_WAIT).is_err() {
            crate::app_warn!("player: the event thread did not stop in time");
            return;
        }
        let _ = self.thread.join();
        let threads = asked.elapsed().as_millis();
        // What was sent last is nobody's to take any more.
        UNTAKEN_SINCE.store(0, Ordering::Relaxed);
        STALLED.store(false, Ordering::Relaxed);
        // The controls' handlers hold libmpv: they go before it.
        self.media.lock().expect("lock poisoned by a panic").take();
        LIVE.lock()
            .expect("lock poisoned by a panic")
            .retain(|live| live.strong_count() > 0 && !std::ptr::eq(live.as_ptr(), &*self.mpv));
        match Arc::try_unwrap(self.mpv) {
            Ok(mpv) => {
                mpv.destroy();
                crate::app_info!(
                    "player: closed in {} ms, {threads} ms of them for its threads",
                    asked.elapsed().as_millis()
                );
            }
            Err(_) => crate::app_warn!("player: libmpv still in use; left running"),
        }
    }
}

/// Where a screenshot goes, the frame without subtitles or the interface: a
/// file the page named (Screenshots.path).
pub(crate) fn screenshot_path(args: &JsonValue) -> Option<&str> {
    args.get("path")
        .and_then(JsonValue::as_str)
        .filter(|path| path.ends_with(".png") && std::path::Path::new(path).is_absolute())
}

/// Has the lines of both subtitles told when they change, and the size
/// they are drawn in. As text, which libmpv compares itself: asked for
/// with no format it tells of them on every frame, changed or not, 60
/// times a second for a video of 60 frames.
fn observe_lines(mpv: &Mpv) {
    mpv.observe(SUB_TEXT, "sub-text", mpv::FORMAT_STRING);
    mpv.observe(SECOND_TEXT, "secondary-sub-text", mpv::FORMAT_STRING);
    mpv.observe(OSD_SIZE, "osd-width", mpv::FORMAT_INT64);
    mpv.observe(OSD_SIZE, "osd-height", mpv::FORMAT_INT64);
}

/// Moves the second subtitle, when one shows, just above the first one's
/// lines now.
pub(crate) fn place_second(mpv: &Mpv) {
    if mpv.int64("secondary-sid").is_none() {
        return;
    }
    let main = mpv.string("sub-text", 8 * 1024).unwrap_or_default();
    let aspect = shown_aspect(mpv).unwrap_or(16.0 / 9.0);
    let (width, height) = match (mpv.int64("osd-width"), mpv.int64("osd-height")) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w as f64, h as f64),
        _ => (aspect, 1.0),
    };
    let stretched = STRETCHES_LINES && mpv.string("keepaspect", 8).as_deref() == Some("no");
    let aspect = if stretched { width / height } else { aspect };
    let canvas = crate::sub_style::Canvas::of(width, height, aspect);
    let style = crate::sub_style::style();
    let position = if subtitle_files::UNDER.load(Ordering::Relaxed) {
        style.under_position(canvas)
    } else {
        style.second_position(&main, canvas)
    };
    mpv.set_property("secondary-sub-pos", &format!("{position:.1}"));
}

/// [value] as one value of an mpv option list: `%length%` quoting keeps
/// commas and equals signs in addresses from splitting it.
pub(crate) fn quoted(value: &str) -> String {
    format!("%{}%{value}", value.len())
}

/// What the event thread knows of the current file.
#[derive(Default)]
struct Seen {
    generation: u64,
    paused: bool,
    waiting: bool,
    seeking: bool,
    ended: bool,
    loaded: bool,
    position: f64,
    duration: f64,
    buffered: f64,
    last_state: &'static str,
    last_progress: Option<Instant>,
    last_timeline: Option<Instant>,
    /// A decoded picture has been seen.
    pictured: bool,
    /// What decides the picture's look was logged.
    traced: bool,
    rate: f64,
    watch: crate::reconnect::Watch,
}

impl Seen {
    fn state(&self) -> &'static str {
        match () {
            _ if !self.loaded => "loading",
            _ if self.ended => "ended",
            _ if self.seeking => "seeking",
            _ if self.waiting => "buffering",
            _ if self.paused => "paused",
            _ => "playing",
        }
    }

    /// Whether the video is left paused. The pause itself, not the state:
    /// letting the cache go seeks, which is no return of the viewer.
    fn rests(&self) -> bool {
        self.loaded && self.paused && !self.ended
    }
}

/// Whether the scaling may still be lightened, and when to look next.
struct Lightening {
    allowed: bool,
    next: Instant,
    looks: u32,
    /// What the options were before the battery or decoding on the
    /// processor lightened them.
    before: Vec<(&'static str, String)>,
    /// The processor's decoding lightened them, not the battery.
    decoding: bool,
}

impl Lightening {
    /// Whether the fast scaling draws: the strategy's, or the one switched
    /// to in a player that may [lighten].
    fn fast(&self, lighten: bool) -> bool {
        !self.allowed && lighten || crate::formats::strategy() == "lowResource"
    }

    /// While a video plays, switches to the lighter scaling once for good
    /// when the processor decodes a tall picture or drawing a frame takes
    /// most of its time ([crate::rendering]); whether it switched now, either
    /// way.
    fn check(&mut self, mpv: &Mpv, playing: bool) -> bool {
        if !playing || Instant::now() < self.next {
            return false;
        }
        if !self.allowed {
            self.next = Instant::now() + DRAW_CHECK_EVERY;
            // Back when what asked for it is over: a later picture
            // decodes in hardware, or the computer is plugged in.
            let over = if self.decoding {
                mpv.string("hwdec-current", 32)
                    .is_some_and(|d| !d.is_empty() && d != "no")
            } else {
                !crate::power::saving()
            };
            if !self.before.is_empty() && over {
                for (name, value) in self.before.drain(..) {
                    mpv.set_property(name, &value);
                }
                self.allowed = true;
                self.looks = 0;
                crate::app_info!("Scaling back to normal");
                return true;
            }
            return false;
        }
        self.looks += 1;
        self.next = Instant::now()
            + if self.looks <= DRAW_CHECKS_SOON {
                DRAW_CHECK_SOON
            } else {
                DRAW_CHECK_EVERY
            };
        // Only the automatic strategy lightens, and no scaling or debanding
        // the viewer chose since the player was made.
        if crate::formats::strategy() != "auto" || !crate::playback::settings().lightenable() {
            return false;
        }
        let mut decoding = false;
        // On battery at once, as the Flutter app; else once drawing is slow.
        let why = if crate::power::saving() {
            "On battery".to_owned()
        } else if self.looks > 1
            && crate::rendering::decodes_heavily(
                // Asked a second into the video: libmpv says "no" until the
                // first picture is out.
                &mpv.string("hwdec-current", 32).unwrap_or_default(),
                mpv.int64("height").unwrap_or(0),
            )
        {
            decoding = true;
            "player: the processor decodes the picture".to_owned()
        } else {
            let fps = mpv.double("container-fps").unwrap_or(0.0);
            let Some(draw) = mpv
                .string("vo-passes", crate::rendering::MAX_PASSES)
                .and_then(|passes| crate::rendering::slow_drawing(&passes, fps))
            else {
                return false;
            };
            format!("player: frames take {draw:.1} ms to draw")
        };
        self.allowed = false;
        // The viewer's own mpv lines stay.
        let own = crate::tuning::tuning().custom_names();
        let fast = || {
            crate::rendering::FAST
                .into_iter()
                .filter(|(name, _)| !own.iter().any(|o| o == name))
        };
        self.decoding = decoding;
        if decoding || crate::power::saving() {
            self.before = fast()
                .filter_map(|(name, _)| Some((name, mpv.string(name, 256)?)))
                .collect();
        }
        for (name, value) in fast() {
            if !mpv.set_property(name, value) {
                crate::app_debug!("player: mpv refused {name}");
            }
        }
        crate::app_info!("{why}; scaling switched to the fast kind");
        true
    }
}

/// The memory the app holds and what libmpv's cache holds of it, noted in
/// the log while a video plays, so the log shows where memory goes.
struct MemoryNote {
    look: Instant,
    next: Instant,
    noted: u64,
    most: u64,
}

impl MemoryNote {
    fn new() -> Self {
        let now = Instant::now();
        MemoryNote {
            look: now + MEMORY_FIRST_LOOK,
            next: now,
            noted: 0,
            most: 0,
        }
    }

    fn check(&mut self, mpv: &Mpv, playing: bool) {
        let now = Instant::now();
        if !playing || now < self.look {
            return;
        }
        self.look = now + MEMORY_LOOK_EVERY;
        let holds = crate::playback_test::resident_mb();
        self.most = self.most.max(holds);
        if holds == 0 || (now < self.next && holds.abs_diff(self.noted) < MEMORY_NOTE_CHANGE_MB) {
            return;
        }
        self.next = now + MEMORY_NOTE_EVERY;
        self.noted = holds;
        let state = mpv
            .string("demuxer-cache-state", MAX_CACHE_STATE)
            .unwrap_or_default();
        let mib = |key: &str| cache_bytes(&state, key).unwrap_or(0) >> 20;
        let count = |name: &str| mpv.int64(name).unwrap_or(0);
        let text = |name: &str| mpv.string(name, 64).unwrap_or_default();
        let subtitles = ["sid", "secondary-sid"]
            .iter()
            .filter(|name| mpv.int64(name).is_some())
            .count();
        crate::app_info!(
            "player: the app holds {holds} MB{}, {} MB at most; the cache {} MB, {} MB of it ahead; pictures {} MB; {}x{} {} with {} as {}, drawn {}x{}; {subtitles} subtitles",
            crate::playback_test::private_mb()
                .map_or_else(String::new, |own| format!(" ({own} MB its own)")),
            self.most,
            mib("total-bytes"),
            mib("fw-bytes"),
            nsh_core::image::budget().used() >> 20,
            count("width"),
            count("height"),
            text("video-codec"),
            text("hwdec-current"),
            text("video-out-params/pixelformat"),
            count("osd-width"),
            count("osd-height"),
        );
    }
}

/// The whole number libmpv's cache [state] gives under [key], as it writes
/// the state out as text.
fn cache_bytes(state: &str, key: &str) -> Option<u64> {
    let at = state.find(&format!("\"{key}\":"))? + key.len() + 3;
    let digits: String = state[at..]
        .chars()
        .skip_while(|c| c.is_whitespace())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The most of mpv's lines logged for one video.
const MPV_LINES: usize = 200;
/// As many while the log keeps everything.
const MPV_LINES_DEBUG: usize = 2000;

/// mpv's own warnings and errors in the log, a repeated line once.
#[derive(Default)]
struct MpvLines {
    last: String,
    count: usize,
    /// The last errors of this file, for why it did not play.
    errors: std::collections::VecDeque<String>,
}

impl MpvLines {
    /// Logs the line of [event]; whether it says the picture fell behind
    /// the sound.
    fn log(&mut self, event: &mpv::Event) -> bool {
        let Some((prefix, level, text)) = mpv::log_message(event) else {
            return false;
        };
        let text = without_paths(text.trim());
        if matches!(&*level, "error" | "fatal") && !prefix.contains("sub") && text != self.last {
            if self.errors.len() >= KEPT_ERRORS {
                self.errors.pop_front();
            }
            self.errors.push_back(text.clone());
        }
        let most = if crate::app_log::kept(log::Level::Debug) {
            MPV_LINES_DEBUG
        } else {
            MPV_LINES
        };
        if text == self.last || self.count >= most {
            return false;
        }
        self.count += 1;
        let line = format!("mpv [{prefix}] {level}: {text}");
        // Composed by the window itself, the picture has no screen to ask.
        let expected = cfg!(windows) && text == "Failed to query swap chain's output information";
        let behind = text.starts_with("Audio/Video desynchronisation");
        self.last = text;
        if expected || !matches!(&*level, "warn" | "error" | "fatal") {
            crate::app_debug!("{line}");
        } else if level == "warn" {
            crate::app_warn!("{line}");
        } else {
            crate::app_error!("{line}");
        }
        behind
    }
}

/// How far into a video what decides its look is logged: the first frames
/// of a picture are drawn by then.
const LOOK_AFTER: f64 = 5.0;

/// What decides the picture's look, for the log: how its colours are coded
/// and reach the screen, the warm light over them, and whether the shaders
/// of picture enhancement run, which is only on a picture scaled up.
fn look(mpv: &Mpv) -> String {
    let text = |name: &str| mpv.string(name, 64).unwrap_or_else(|| "?".to_owned());
    let mut line = format!(
        "player: colours {} {}, {}, {}, pixels {}/{}, output {}, screen {:.1} times white, warm light {:.2}",
        text("video-params/colormatrix"),
        text("video-params/colorlevels"),
        text("video-params/primaries"),
        text("video-params/gamma"),
        text("video-params/hw-pixelformat"),
        text("video-out-params/pixelformat"),
        text("current-vo"),
        crate::screen_hdr::screen().headroom,
        crate::warm::warmth(),
    );
    let tier = crate::playback::settings().upscaling;
    if tier != crate::upscale::TIERS[0] {
        let passes = mpv
            .string("vo-passes", crate::rendering::MAX_PASSES)
            .unwrap_or_default();
        line.push_str(&format!(
            "; enhancement {tier}: {} drawing passes for {} lines in {}{}",
            crate::rendering::slowest(&passes, usize::MAX).len(),
            text("video-params/h"),
            text("osd-height"),
            if text("glsl-shaders").is_empty() {
                ", no shaders"
            } else {
                ""
            }
        ));
    }
    line
}

/// What the picture that fell behind is and where its time goes, for the
/// log: its size and rate, the size drawn, the decoder, the frames lost
/// and the passes that take longest to draw.
fn behind(mpv: &Mpv) -> String {
    let count = |name: &str| mpv.int64(name).unwrap_or(0);
    let passes = mpv
        .string("vo-passes", crate::rendering::MAX_PASSES)
        .unwrap_or_default();
    let draw = crate::rendering::draw_time(&passes, 0).unwrap_or(0.0);
    let slowest: Vec<String> = crate::rendering::slowest(&passes, 4)
        .iter()
        .map(|(name, took)| format!("{name} {took:.1}"))
        .collect();
    let subtitles = ["sid", "secondary-sid"]
        .iter()
        .filter(|name| mpv.int64(name).is_some())
        .count();
    format!(
        "player: behind at {}x{} {:.0} fps drawn {}x{} with {}: {} frames dropped, {} by the decoder, {} late; drawing takes {draw:.1} ms ({}); {subtitles} subtitles",
        count("width"),
        count("height"),
        mpv.double("container-fps").unwrap_or(0.0),
        count("osd-width"),
        count("osd-height"),
        mpv.string("hwdec-current", 32).unwrap_or_default(),
        count("frame-drop-count"),
        count("decoder-frame-drop-count"),
        count("vo-delayed-frame-count"),
        slowest.join(", "),
    )
}

/// [text] with every address cut to its host: paths and queries may be
/// signed stream addresses.
fn without_paths(text: &str) -> String {
    let mut rest = text;
    let mut out = String::new();
    while let Some(at) = rest.find("://") {
        let (before, address) = rest.split_at(at + 3);
        out.push_str(before);
        let end = address
            .find(|c: char| c.is_whitespace() || matches!(c, '\'' | '"'))
            .unwrap_or(address.len());
        let (address, after) = address.split_at(end);
        let (host, cut) = match address.split_once(['/', '?']) {
            Some((host, _)) => (host, "/…"),
            None => (address, ""),
        };
        // A proxy's address may hold its password before the host.
        out.push_str(host.rsplit('@').next().unwrap_or_default());
        out.push_str(cut);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// What the event thread reads of the file playing: its generation, the
/// parts of it to skip and whether nobody sees it.
struct Playing<'a> {
    stops: &'a Mutex<LineStops>,
    generation: &'a AtomicU64,
    skips: &'a Mutex<SkipParts>,
    silence: &'a Mutex<crate::silence::Skipper>,
    unseen: &'a AtomicBool,
    /// The custom options mpv did not take.
    refused: Vec<String>,
}

/// Whether mpv sizes the subtitles by the whole player when the picture is
/// stretched over it; on Apple's systems the layer stretches the picture,
/// which mpv does not know.
const STRETCHES_LINES: bool = !cfg!(any(target_os = "ios", target_os = "macos"));

/// The shape of the picture as shown, its sides changing places when the
/// file or the viewer turns it a quarter; none before the first picture.
pub(crate) fn shown_aspect(mpv: &Mpv) -> Option<f64> {
    let aspect = mpv.double("video-params/aspect").filter(|a| *a > 0.0)?;
    let turned = mpv.int64("video-params/rotate").unwrap_or(0) % 180 == 90;
    Some(if turned { 1.0 / aspect } else { aspect })
}

/// The most of mpv's error lines kept for a file.
const KEPT_ERRORS: usize = 20;

/// The first of mpv's [errors] that says why a video did not play.
fn cause<'a>(errors: impl IntoIterator<Item = &'a String>) -> Option<&'a str> {
    use lumtub_extractor::failure::{self, FailureKind};
    errors.into_iter().map(String::as_str).find(|line| {
        failure::classify(&[line]).kind != FailureKind::Unknown
            || failure::is_bare_open_failure(line)
    })
}

/// Tells the page the video stopped for good, by YouTube when it [refused]
/// the address, else by what mpv's [said] errors tell.
fn stopped(refused: bool, said: &MpvLines, emit: &(dyn Fn(&str, JsonValue) + Send + Sync)) {
    let message = if refused {
        "HTTP error 403 Forbidden"
    } else {
        cause(&said.errors).unwrap_or("Something went wrong; please try again")
    };
    // Nothing is asked for ahead for a while after "too many requests".
    use lumtub_extractor::failure::{FailureKind, classify};
    if classify(&[message]).kind == FailureKind::RateLimited {
        crate::ahead::pause();
    }
    emit("state", json!({"state": "error", "message": message}));
}

/// Makes the picture's output again after its surfaces were lost, decoding
/// in software the second time; at most three times in ten minutes, and
/// once for the lines one loss brings.
fn remake_output(
    mpv: &Mpv,
    remade: &mut Vec<Instant>,
    emit: &(dyn Fn(&str, JsonValue) + Send + Sync),
) {
    let now = Instant::now();
    remade.retain(|at| now.duration_since(*at) < Duration::from_secs(600));
    let just = remade
        .last()
        .is_some_and(|at| now.duration_since(*at) < Duration::from_secs(5));
    if just || remade.len() >= 3 {
        return;
    }
    let again = !remade.is_empty();
    remade.push(now);
    if again {
        mpv.set_property("hwdec", "no");
    }
    mpv.set_property("vid", "no");
    mpv.set_property("vid", "auto");
    crate::app_warn!("player: the graphics surfaces were lost; making the picture again");
    let text = if again {
        "The graphics driver reset again; decoding in software until Lumtub restarts"
    } else {
        "The graphics driver reset; the picture was made again"
    };
    emit(
        "notice",
        json!({"text": crate::youtube::message(text, &[])}),
    );
}

/// Crops the picture as [fast] scaling or the full one needs it, when that
/// is not the [crop] it has.
fn fit_crop(mpv: &Mpv, crop: &mut String, fast: bool) {
    let now = padding_crop(mpv, fast);
    if now != *crop && mpv.set_property("video-crop", &now) {
        *crop = now;
    }
}

/// Makes the video's decoder again after the system took it away, unless
/// it [renewed] one just now.
fn renew_decoder(mpv: &Mpv, renewed: &mut Option<Instant>) -> bool {
    let now = Instant::now();
    if renewed.is_some_and(|at| now.duration_since(at) < recovery::RENEWAL) {
        return false;
    }
    *renewed = Some(now);
    crate::app_warn!("player: the system took the video decoder; making it again");
    mpv.set_property("vid", "no");
    mpv.set_property("vid", "auto");
    mpv.command(&["seek", "0", "relative+exact"]);
    true
}

/// The `video-crop` for the picture now decoded, empty for none.
fn padding_crop(mpv: &Mpv, fast: bool) -> String {
    let hardware = mpv
        .string("hwdec-current", 64)
        .is_some_and(|d| !d.is_empty() && d != "no");
    let size = |name: &str| {
        mpv.int64(name)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
    };
    lumtub_player::engine::padding_crop(
        size("video-params/w"),
        size("video-params/h"),
        hardware,
        fast,
    )
}

/// Reads libmpv's events until told to stop, turning them into the
/// component's events and the media controls' state.
fn events(
    mpv: &Mpv,
    stop: &AtomicBool,
    file: Playing<'_>,
    media: &Media,
    emit: &(dyn Fn(&str, JsonValue) + Send + Sync),
    told: &(dyn Fn(&Mpv, Moment) + Send),
    lighten: bool,
) {
    let Playing {
        generation,
        skips,
        silence,
        unseen,
        stops,
        mut refused,
    } = file;
    let controls = || media.lock().expect("lock poisoned by a panic").clone();
    let mut seen = Seen::default();
    let mut said = MpvLines::default();
    let mut screen = crate::screen_awake::Screen::default();
    // No picture is decoded: the `vid` property, which outlives a file.
    let mut audio_only = false;
    let mut crop = String::new();
    let mut light = Lightening {
        allowed: lighten,
        next: Instant::now(),
        looks: 0,
        before: Vec::new(),
        decoding: false,
    };
    // When the video output was made again, the last 10 minutes of it.
    let mut remade: Vec<Instant> = Vec::new();
    // When a new decoder was made for one the system took.
    let mut renewed: Option<Instant> = None;
    let mut frozen = crate::picture_health::Frozen::default();
    let mut memory = MemoryNote::new();
    let mut parking = crate::parking::Parking::default();
    while !stop.load(Ordering::SeqCst) {
        let playing = seen.last_state == "playing";
        if light.check(mpv, playing) {
            fit_crop(mpv, &mut crop, light.fast(lighten));
        }
        memory.check(mpv, playing);
        let idle = unseen.load(Ordering::Relaxed) && seen.rests();
        parking.check(mpv, idle);
        told(mpv, Moment::Passing { playing });
        let current = seen.generation == generation.load(Ordering::SeqCst);
        screen.set(
            current
                && !unseen.load(Ordering::Relaxed)
                && lumtub_player::engine::keeps_awake(seen.last_state, audio_only),
            controls().as_deref(),
        );
        if current && seen.last_state != "error" {
            let now = crate::reconnect::Now {
                loaded: seen.loaded,
                paused: seen.paused,
                waiting: seen.waiting,
            };
            if !seen.watch.tick(&now, emit) {
                stopped(seen.watch.was_refused(), &said, emit);
                seen.last_state = "error";
            }
        }
        // Only a picture somebody sees, and not at the end, where the sound
        // may outlast it.
        let watched = current
            && seen.loaded
            && seen.last_state == "playing"
            && !audio_only
            && !unseen.load(Ordering::Relaxed)
            && (seen.duration <= 0.0 || seen.duration - seen.position > 15.0)
            && mpv
                .string("current-tracks/video/image", 8)
                .is_none_or(|image| image != "yes");
        frozen.open(&stops.lock().expect("lock poisoned by a panic").video);
        let times = picture_time(mpv).filter(|_| watched).map(|times| {
            // libmpv has a picture's shape once one was decoded.
            crate::picture_health::picture_or_none(
                times,
                mpv.string("current-tracks/video/id", 16).is_some(),
                mpv.double("video-params/aspect").is_some(),
            )
        });
        match frozen.look(times, Instant::now()) {
            Some(Fix::RestartDecoder) => {
                crate::app_warn!("player: the picture stopped; restarting the decoder");
                mpv.command(&["seek", "0", "relative+exact"]);
            }
            Some(Fix::Reopen) => {
                crate::app_warn!("player: the picture is gone; opening the video again");
                if !seen.watch.lost(emit) {
                    stopped(seen.watch.was_refused(), &said, emit);
                    seen.last_state = "error";
                }
            }
            None => {}
        }
        let Some(event) = mpv.wait(0.5) else { continue };
        let now = generation.load(Ordering::SeqCst);
        if now != seen.generation {
            seen = Seen {
                generation: now,
                ..Seen::default()
            };
            said = MpvLines::default();
        }
        match event.event_id {
            mpv::EVENT_SHUTDOWN => break,
            mpv::EVENT_VIDEO_RECONFIG => {
                told(mpv, Moment::Reconfigured);
                fit_crop(mpv, &mut crop, light.fast(lighten));
                continue;
            }
            mpv::EVENT_LOG_MESSAGE if !event.data.is_null() => {
                if said.log(event) {
                    crate::app_info!("{}", behind(mpv));
                }
                if let Some((prefix, _, text)) = mpv::log_message(event) {
                    if recovery::graphics_lost(&text) {
                        remake_output(mpv, &mut remade, emit);
                    }
                    if !audio_only
                        && recovery::decoder_lost(&text)
                        && renew_decoder(mpv, &mut renewed)
                    {
                        seen.watch.decoder_renewed();
                    }
                    // The lost decoder's last errors.
                    let late = prefix == "vd"
                        && renewed.is_some_and(|at| at.elapsed() < recovery::RENEWAL);
                    if !late
                        && seen.last_state != "error"
                        && !seen.watch.said(
                            &prefix,
                            &text,
                            seen.loaded && seen.last_state == "playing",
                            emit,
                        )
                    {
                        stopped(seen.watch.was_refused(), &said, emit);
                        seen.last_state = "error";
                    }
                }
                continue;
            }
            mpv::EVENT_FILE_LOADED => {
                seen.loaded = true;
                if !refused.is_empty() {
                    let names = std::mem::take(&mut refused).join(", ");
                    let text = crate::youtube::message(
                        "Saved; not supported by this libmpv: {0}.",
                        &[&names],
                    );
                    emit("notice", json!({"text": text}));
                }
                if !seen.watch.loaded(silent(mpv), emit) {
                    stopped(seen.watch.was_refused(), &said, emit);
                    seen.last_state = "error";
                    mpv.command(&["stop"]);
                }
            }
            mpv::EVENT_END_FILE if !event.data.is_null() => {
                // SAFETY: an END_FILE event carries an mpv_event_end_file.
                let end = unsafe { &*(event.data as *const mpv::EventEndFile) };
                if end.reason == mpv::END_FILE_ERROR {
                    crate::app_error!("player: the video stopped with mpv error {}", end.error);
                    if !seen.watch.lost(emit) {
                        stopped(seen.watch.was_refused(), &said, emit);
                        seen.last_state = "error";
                    }
                }
                // Other ends are the file a new one replaced: stale.
                continue;
            }
            mpv::EVENT_PROPERTY_CHANGE if !event.data.is_null() => {
                // SAFETY: a PROPERTY_CHANGE event carries an mpv_event_property.
                let property = unsafe { &*(event.data as *const mpv::EventProperty) };
                let flag = mpv::property_flag(property);
                let number = mpv::property_double(property);
                match event.reply_userdata {
                    PAUSE => {
                        seen.paused = flag.unwrap_or(false);
                        crate::danmaku::wake();
                    }
                    CACHE_WAIT => seen.waiting = flag.unwrap_or(false),
                    SEEKING => seen.seeking = flag.unwrap_or(false),
                    EOF => {
                        seen.ended = flag.unwrap_or(false);
                        // An early end is a stream that broke, not the next
                        // video's turn.
                        if seen.ended && seen.loaded && seen.watch.ended_early(seen.duration) {
                            seen.watch.lost(emit);
                        }
                    }
                    VID => {
                        audio_only = mpv.string("vid", 16).as_deref() == Some("no");
                        continue;
                    }
                    TIME => {
                        seen.position = number.unwrap_or(0.0);
                        if seen.pictured && !seen.traced && !audio_only && !seen.paused {
                            seen.traced = seen.position >= LOOK_AFTER;
                            if seen.traced {
                                crate::app_info!("{}", look(mpv));
                            }
                        }
                        // A paused video was moved: its bullets too.
                        if seen.paused {
                            crate::danmaku::wake();
                        }
                        #[cfg(windows)]
                        if seen.loaded && !seen.seeking && seen.position >= 1.0 {
                            crate::libmpv_copies::played();
                        }
                        if number.is_some() && !seen.seeking {
                            let playing =
                                !seen.paused && !seen.waiting && (seen.pictured || audio_only);
                            let rate = if seen.rate > 0.0 { seen.rate } else { 1.0 };
                            seen.watch.time(seen.position, playing, rate);
                        }
                        if number.is_some() && !seen.seeking {
                            let rate = silence.lock().expect("lock poisoned by a panic").on_lines(
                                &stops.lock().expect("lock poisoned by a panic").lines,
                                seen.position,
                            );
                            if let Some(rate) = rate {
                                mpv.set_property("speed", &format!("{rate:.2}"));
                            }
                        }
                        if number.is_some() {
                            let mut stops = stops.lock().expect("lock poisoned by a panic");
                            if seen.seeking || seen.paused || seen.waiting {
                                stops.last = None;
                            } else if stops.observe(seen.position, seen.rate)
                                // A line looping plays again instead.
                                && mpv.double("ab-loop-b").is_none()
                            {
                                mpv.set_property("pause", "yes");
                                // This position reaches the page before the
                                // pause does: a study moves on with it.
                                seen.last_progress = None;
                            }
                        }
                        if !seen.seeking
                            && let Some((end, category)) = skips
                                .lock()
                                .expect("lock poisoned by a panic")
                                .take(seen.position, seen.duration)
                        {
                            mpv.command(&["seek", &format!("{end:.3}"), "absolute"]);
                            emit("skipped", json!({"category": category, "to": end}));
                        }
                    }
                    DURATION => seen.duration = number.unwrap_or(0.0),
                    SPEED => {
                        if let Some(rate) = number {
                            seen.rate = rate;
                            silence
                                .lock()
                                .expect("lock poisoned by a panic")
                                .observe_rate(rate);
                        }
                        continue;
                    }
                    SILENCE => {
                        let said = mpv
                            .string(crate::silence::PROPERTY, 4096)
                            .unwrap_or_default();
                        let rate = silence
                            .lock()
                            .expect("lock poisoned by a panic")
                            .on_metadata(&said);
                        if let Some(rate) = rate {
                            mpv.set_property("speed", &format!("{rate:.2}"));
                        }
                        continue;
                    }
                    SUB_TEXT => {
                        place_second(mpv);
                        let text = mpv::property_string(property, MAX_SUB_TEXT).unwrap_or_default();
                        if crate::sub_style::cant_draw(&text, false) {
                            emit("cantDraw", json!({}));
                        }
                        emit("subText", json!({"text": text}));
                        continue;
                    }
                    SECOND_TEXT => {
                        let text = mpv::property_string(property, MAX_SUB_TEXT).unwrap_or_default();
                        let text = crate::sub_style::own_text(&text);
                        if crate::sub_style::cant_draw(&text, true) {
                            emit("cantDraw", json!({}));
                        }
                        emit("secondText", json!({"text": text}));
                        continue;
                    }
                    OSD_SIZE => {
                        crate::danmaku::wake();
                        place_second(mpv);
                        continue;
                    }
                    TRACKS => {
                        emit("tracks", tracks(mpv));
                        continue;
                    }
                    LOOP_A | LOOP_B => {
                        let a = mpv.double("ab-loop-a");
                        let b = mpv.double("ab-loop-b");
                        emit("loop", json!({"a": a, "b": b}));
                        continue;
                    }
                    ASPECT | ROTATE => {
                        if let Some(aspect) = shown_aspect(mpv) {
                            if !seen.pictured {
                                crate::app_info!(
                                    "Decoding {} with {}",
                                    mpv.string("video-codec", 64).unwrap_or_default(),
                                    mpv.string("hwdec-current", 32).unwrap_or_default()
                                );
                            }
                            seen.pictured = true;
                            let fps = mpv.double("container-fps").unwrap_or(0.0);
                            emit("aspect", json!({"aspect": aspect, "fps": fps}));
                        }
                        continue;
                    }
                    CACHE_TIME => seen.buffered = number.unwrap_or(0.0),
                    _ => {}
                }
            }
            _ => continue,
        }
        if seen.last_state == "error" || seen.watch.sent {
            continue;
        }
        let state = seen.state();
        if state != seen.last_state {
            seen.last_state = state;
            emit("state", json!({"state": state}));
            if let Some(controls) = controls() {
                controls.state(state);
            }
        }
        let due = seen
            .last_progress
            .is_none_or(|at| at.elapsed() >= Duration::from_millis(progress_every()));
        let timeline_due = seen
            .last_timeline
            .is_none_or(|at| at.elapsed() >= TIMELINE_EVERY);
        if timeline_due
            && seen.loaded
            && seen.duration > 0.0
            && let Some(controls) = controls()
        {
            seen.last_timeline = Some(Instant::now());
            controls.timeline(seen.position, seen.duration, seen.rate);
        }
        if due && seen.loaded {
            seen.last_progress = Some(Instant::now());
            emit(
                "progress",
                json!({
                    "position": seen.position,
                    "duration": seen.duration,
                    "buffered": seen.buffered.max(seen.position),
                    "time": clock(seen.position),
                    "length": clock(seen.duration),
                }),
            );
            progress_sent();
        }
    }
    screen.set(false, controls().as_deref());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_settings_changed_is_given_between_videos() {
        let list = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(n, v)| ((*n).into(), (*v).into()))
                .collect()
        };
        let before = list(&[
            ("scale", "spline36"),
            ("scale", "bilinear"),
            ("deband", "no"),
        ]);
        assert!(changed(&before, &before).is_empty());
        let now = list(&[("scale", "spline36"), ("cache", "yes")]);
        assert_eq!(
            changed(&before, &now),
            [
                ("cache", Some("yes")),
                ("scale", Some("spline36")),
                ("deband", None),
            ]
        );
    }

    #[test]
    fn a_paused_video_that_seeks_still_rests() {
        let mut seen = Seen {
            loaded: true,
            paused: true,
            seeking: true,
            ..Seen::default()
        };
        assert_eq!((seen.state(), seen.rests()), ("seeking", true));
        seen.paused = false;
        assert!(!seen.rests());
    }

    #[test]
    fn the_cache_state_gives_its_sizes() {
        let state = r#"{"cache-end":63.2,"reader-pts":3.1,"total-bytes":81788928,"fw-bytes": 67108864,"seekable-ranges":[{"start":0.0,"end":63.2}]}"#;
        assert_eq!(cache_bytes(state, "total-bytes"), Some(81_788_928));
        assert_eq!(cache_bytes(state, "fw-bytes"), Some(67_108_864));
        assert_eq!(cache_bytes(state, "file-cache-bytes"), None);
        assert_eq!(cache_bytes("", "fw-bytes"), None);
    }

    #[test]
    fn a_sound_of_its_own_address_is_not_missing() {
        let folder = std::env::temp_dir().join(format!("lumtub-sound-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // A second of silence: 8 kHz, one channel, 8 bits.
        let mut wav = b"RIFF\x64\x1f\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x40\x1f\0\0".to_vec();
        wav.resize(44 + 8000, 0x80);
        let sound = folder.join("sound.wav");
        std::fs::write(&sound, wav).unwrap();
        for (file, missing) in [(sound, false), (folder.join("none.wav"), true)] {
            let Some(mpv) = Mpv::new() else {
                // The build machine has a libmpv, so that this is run there.
                assert!(std::env::var_os("LUMTUB_TESTS_PLAY").is_none(), "no libmpv");
                return;
            };
            for (name, value) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
                mpv.option(name, value);
            }
            mpv.option("audio-files", &file.to_string_lossy());
            assert!(mpv.initialize());
            assert!(mpv.command(&["loadfile", "av://lavfi:testsrc2=rate=10:duration=2"]));
            let asked = Instant::now();
            while mpv.wait(0.2).map(|e| e.event_id) != Some(mpv::EVENT_FILE_LOADED) {
                assert!(asked.elapsed() < Duration::from_secs(10), "not loaded");
            }
            assert_eq!(silent(&mpv), missing);
            assert_eq!(tracks(&mpv)["audio"][0]["selected"] == true, !missing);
            mpv.destroy();
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_video_of_two_addresses_that_plays_is_not_taken_for_stopped() {
        let Some(mpv) = Mpv::new() else {
            // The build machine has a libmpv, so that this is run there.
            assert!(std::env::var_os("LUMTUB_TESTS_PLAY").is_none(), "no libmpv");
            return;
        };
        let folder = std::env::temp_dir().join(format!("lumtub-plays-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // Five seconds of silence: 8 kHz, one channel, 8 bits.
        let mut wav = b"RIFF\x64\x9c\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x40\x9c\0\0".to_vec();
        wav.resize(44 + 40_000, 0x80);
        let sound = folder.join("sound.wav");
        std::fs::write(&sound, wav).unwrap();
        for (name, value) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
            mpv.option(name, value);
        }
        mpv.option("audio-files", &sound.to_string_lossy());
        assert!(mpv.initialize());
        assert!(mpv.command(&["loadfile", "av://lavfi:testsrc2=rate=10:duration=5"]));
        // What the watch reads, twice with a second of playing between.
        let mut read = Vec::new();
        let asked = Instant::now();
        while read.len() < 2 {
            assert!(asked.elapsed() < Duration::from_secs(20), "not playing");
            mpv.wait(0.2);
            let Some(times) = picture_time(&mpv).filter(|(picture, _)| *picture > 0.3) else {
                continue;
            };
            if read
                .last()
                .is_none_or(|(picture, _): &(f64, f64)| times.0 - picture > 1.0)
            {
                read.push(times);
            }
        }
        assert!(read[1].1 > read[0].1, "the sound went on: {read:?}");
        let mut frozen = crate::picture_health::Frozen::default();
        let start = Instant::now();
        assert_eq!(frozen.look(Some(read[0]), start), None);
        assert_eq!(
            frozen.look(Some(read[1]), start + Duration::from_secs(11)),
            None
        );
        mpv.destroy();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_line_is_told_when_it_changes_not_on_every_frame() {
        let Some(mpv) = Mpv::new() else {
            return;
        };
        for (name, value) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
            mpv.option(name, value);
        }
        let folder = std::env::temp_dir().join(format!("lumtub-lines-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let lines = folder.join("lines.srt");
        std::fs::write(&lines, "1\n00:00:00,000 --> 00:00:30,000\nOne line\n").unwrap();
        mpv.option("sub-files", &lines.to_string_lossy());
        assert!(mpv.initialize());
        observe_lines(&mpv);
        // Two seconds of 60 frames each, drawn nowhere.
        assert!(mpv.command(&["loadfile", "av://lavfi:testsrc2=rate=60:duration=2"]));
        let (mut told, mut said, mut frames) = (0, String::new(), 0.0);
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_secs(10) {
            let Some(event) = mpv.wait(0.2) else { continue };
            if event.event_id == mpv::EVENT_END_FILE {
                break;
            }
            if event.event_id == mpv::EVENT_PROPERTY_CHANGE && event.reply_userdata == SUB_TEXT {
                told += 1;
                // SAFETY: a PROPERTY_CHANGE event carries an mpv_event_property.
                let property = unsafe { &*(event.data as *const mpv::EventProperty) };
                if let Some(text) = mpv::property_string(property, MAX_SUB_TEXT) {
                    said = text;
                }
            }
            frames = mpv.double("estimated-frame-number").unwrap_or(frames);
        }
        mpv.destroy();
        let _ = std::fs::remove_dir_all(&folder);
        // A libmpv that cannot make the test picture played nothing.
        if frames < 30.0 {
            return;
        }
        assert!(told <= 4, "{told} times for one line over {frames} frames");
        assert_eq!(said, "One line");
    }

    #[test]
    fn hushing_pauses_every_player_without_taking_it_down() {
        let Some(mpv) = Mpv::new() else {
            return;
        };
        for (name, value) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
            mpv.option(name, value);
        }
        assert!(mpv.initialize());
        assert_eq!(mpv.string("pause", 8).as_deref(), Some("no"));
        let mpv = Arc::new(mpv);
        LIVE.lock()
            .expect("lock poisoned by a panic")
            .push(Arc::downgrade(&mpv));
        hush_all();
        let asked = Instant::now();
        while mpv.string("pause", 8).as_deref() != Some("yes") {
            assert!(asked.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(5));
        }
        // Nothing plays it on: not the press that closed it, a page's last
        // effect nor a media key.
        assert!(!mpv.set_property("pause", "no"));
        assert!(!mpv.command(&["cycle", "pause"]));
        assert_eq!(mpv.string("pause", 8).as_deref(), Some("yes"));
        // But a video the app starts in it.
        assert!(mpv.unhush());
        assert!(!mpv.unhush());
        assert!(mpv.set_property("pause", "no"));
        assert_eq!(mpv.string("pause", 8).as_deref(), Some("no"));
        if let Ok(mpv) = Arc::try_unwrap(mpv) {
            mpv.destroy();
        }
    }

    #[test]
    fn playback_pauses_as_a_line_ends_and_never_on_a_seek() {
        let mut stops = super::LineStops {
            on: true,
            // Back to back, as automatic captions are.
            lines: vec![(0.0, 2.0), (2.0, 4.0)],
            ..Default::default()
        };
        assert!(!stops.observe(1.8, 1.0));
        assert!(stops.observe(1.9, 1.0));
        assert!(!stops.observe(2.0, 1.0));
        assert!(!stops.observe(9.0, 1.0));
        assert!(stops.open("another"));
        assert!(stops.lines.is_empty() && !stops.open("another"));
    }

    #[test]
    fn a_skipped_part_is_skipped_once() {
        let part = || vec![(10.0, 20.0, "sponsor".to_owned())];
        let mut parts = super::SkipParts::default();
        parts.set(part());
        assert!(parts.take(11.0, 100.0).is_some());
        assert!(parts.take(11.0, 100.0).is_none());
        parts.set(part());
        assert!(parts.take(11.0, 100.0).is_none());
        parts.set(Vec::new());
        parts.set(part());
        assert!(parts.take(11.0, 100.0).is_some());
    }

    #[test]
    fn mpv_errors_say_why_it_did_not_play() {
        let lines = ["noise".to_owned(), "HTTP error 403 Forbidden".to_owned()];
        assert_eq!(super::cause(&lines), Some("HTTP error 403 Forbidden"));
        assert_eq!(super::cause(&lines[..1]), None);
    }
}
