//! `lumtub.player`, the video player as a native component on Windows,
//! with the options the Flutter app plays with (gpu-next on Direct3D 11,
//! hardware decoding with software fallback, the buffer of PERFORMANCE.md).
//!
//! libmpv draws into a swap chain made for composition
//! (`d3d11-output-mode=composition`, its `display-swapchain`), which the
//! component shows as its composition visual: NSH stacks it in order with
//! what it draws, so the player's controls and anything else drawn after
//! the view (menus, dialogs) lie over the picture, as in the Flutter app,
//! where a child window would cover them. The swap chain is sized to the
//! view in pixels (`d3d11-composition-size`).
//!
//! Props: `source`, the number of a video resolved by `YouTube.resolve` or
//! `Bench.video` (null stops); `title`, `channel` and `thumbnail`, what the
//! system's media controls show (`smtc.rs`). Commands: `toggle`, `seek` (`{seconds}`),
//! `volume` (`{value}`, 0 to 100), `mute` (`{on}`), `speed` (`{value}`).
//! Events: `state` (`{state, message?}`) and `progress` (`{position,
//! duration, buffered, time, length}`, `time` and `length` as clocks,
//! "1:02", at most four times a second).
//!
//! States follow REQUIREMENTS.md section 2: idle, loading, buffering,
//! playing, paused, seeking, ended, error. Each `loadfile` starts a new
//! generation; the end of an earlier file (mpv reports the one it replaced
//! as stopped) never changes the state of the current one.
//!
//! Release order (REQUIREMENTS.md section 1): the event thread is told to
//! stop and waited for (at most [STOP_WAIT]), then libmpv is destroyed with
//! its video output, then the visuals and the swap chain the component
//! still holds.

use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nsh_core::JsonValue;
use nsh_platform_windows::windows::Win32::Graphics::DirectComposition::{
    IDCompositionDesktopDevice, IDCompositionRectangleClip, IDCompositionVisual2,
    IDCompositionVisual3,
};
use nsh_platform_windows::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use nsh_platform_windows::windows::core::{IUnknown, Interface};
use nsh_platform_windows::{ComponentContext, Components, NativeComponent, Placement};
use serde_json::json;

use crate::mpv::{self, Mpv};
use crate::search::clock;
use crate::smtc::{MediaControls, Shown};
use crate::stream;

/// How long dropping the player waits for its event thread.
const STOP_WAIT: Duration = Duration::from_secs(3);

/// The shortest time between two `progress` events.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// Tags of the observed properties.
const PAUSE: u64 = 1;
const TIME: u64 = 2;
const DURATION: u64 = 3;
const CACHE_WAIT: u64 = 4;
const SEEKING: u64 = 5;
const EOF: u64 = 6;
const CACHE_TIME: u64 = 7;

/// How often the media controls' timeline moves.
const TIMELINE_EVERY: Duration = Duration::from_secs(1);

/// The system's media controls, made on the UI thread once the window
/// shows, updated from the event thread.
type Media = Arc<Mutex<Option<Arc<MediaControls>>>>;

/// The swap chain's size before the view is placed: mpv needs one to
/// start its video output.
const FIRST_SIZE: (i32, i32) = (64, 36);

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

/// A swap chain mpv made, handed from the event thread to the UI thread:
/// the address of an `IUnknown` reference this side owns (0: none waiting).
#[derive(Default)]
struct Handoff(AtomicUsize);

impl Handoff {
    /// Keeps a reference to the swap chain at `address` (mpv's
    /// `display-swapchain`) for the UI thread, dropping one not taken yet.
    fn offer(&self, address: usize) {
        if address == 0 {
            return;
        }
        let raw = address as *mut std::ffi::c_void;
        // SAFETY: mpv's live swap chain, an IUnknown; borrowed for the
        // AddRef that makes the reference kept here.
        let Some(owned) = (unsafe { IUnknown::from_raw_borrowed(&raw) }).cloned() else {
            return;
        };
        let old = self.0.swap(owned.into_raw() as usize, Ordering::AcqRel);
        Self::release(old);
    }

    /// The swap chain offered last, if one is waiting.
    fn take(&self) -> Option<IDXGISwapChain1> {
        let address = self.0.swap(0, Ordering::AcqRel);
        if address == 0 {
            return None;
        }
        // SAFETY: the reference `offer` made, owned from here on.
        let unknown = unsafe { IUnknown::from_raw(address as *mut std::ffi::c_void) };
        unknown.cast::<IDXGISwapChain1>().ok()
    }

    fn release(address: usize) {
        if address != 0 {
            // SAFETY: a reference `offer` made and nobody took.
            drop(unsafe { IUnknown::from_raw(address as *mut std::ffi::c_void) });
        }
    }
}

impl Drop for Handoff {
    fn drop(&mut self) {
        Self::release(*self.0.get_mut());
    }
}

struct Running {
    mpv: Arc<Mpv>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    finished: mpsc::Receiver<()>,
    /// The generation of the file playing; events of earlier ones are
    /// dropped.
    generation: Arc<AtomicU64>,
    handoff: Arc<Handoff>,
    media: Media,
}

/// The visuals the picture shows in: `outer` clips to what the view's
/// ancestors leave visible, `inner` holds the swap chain, placed and
/// clipped to the view's rounded corners.
struct Visuals {
    outer: IDCompositionVisual2,
    inner: IDCompositionVisual2,
    corners: IDCompositionRectangleClip,
}

struct Player {
    context: ComponentContext,
    running: Option<Running>,
    visuals: Option<Visuals>,
    swap: Option<IDXGISwapChain1>,
    /// The size last asked of mpv, in pixels.
    asked: (i32, i32),
    placed: Option<Placement>,
    shown: Shown,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let running = start(&context);
        Player {
            context,
            running,
            visuals: None,
            swap: None,
            asked: FIRST_SIZE,
            placed: None,
            shown: Shown::default(),
        }
    }

    fn state(&self, state: &str, message: Option<&str>) {
        self.context
            .emit("state", json!({"state": state, "message": message}));
    }

    fn play(&mut self, source: Option<u64>) {
        let Some(running) = &self.running else {
            self.state("error", Some("libmpv-2.dll"));
            return;
        };
        running.generation.fetch_add(1, Ordering::SeqCst);
        let Some(number) = source else {
            running.mpv.command(&["stop"]);
            self.state("idle", None);
            return;
        };
        let Some(addresses) = stream::addresses(number) else {
            self.state("error", Some("This video has to be opened again."));
            return;
        };
        let mut options = format!("user-agent={}", quoted(&addresses.user_agent));
        if let Some(audio) = &addresses.audio {
            options.push_str(&format!(",audio-files-append={}", quoted(audio)));
        }
        self.state("loading", None);
        if !running
            .mpv
            .command(&["loadfile", &addresses.video, "replace", "-1", &options])
        {
            self.state("error", Some("The video could not be opened."));
        }
    }

    /// The media controls, made once the window shows; what they show.
    fn media(&mut self) {
        let Some(running) = &self.running else { return };
        let mut media = running.media.lock().expect("lock poisoned by a panic");
        if media.is_none() {
            *media = MediaControls::new(Arc::clone(&running.mpv)).map(Arc::new);
        }
        if let Some(controls) = media.as_ref() {
            controls.show(&self.shown);
        }
    }

    /// Shows the swap chain mpv made last, when there is a new one.
    fn adopt_swap_chain(&mut self) {
        let Some(running) = &self.running else { return };
        let Some(swap) = running.handoff.take() else {
            return;
        };
        if let Some(visuals) = &self.visuals {
            // SAFETY: plain calls on live visuals, on their thread.
            if let Err(err) = unsafe { visuals.inner.SetContent(&swap) } {
                log::warn!("player: the picture could not be shown: {err}");
            }
        }
        self.swap = Some(swap);
    }

    /// Asks mpv for a swap chain of the view's size in pixels.
    fn resize(&mut self, size: (i32, i32)) {
        let size = (size.0.clamp(1, 16_384), size.1.clamp(1, 16_384));
        if size == self.asked {
            return;
        }
        self.asked = size;
        if let Some(running) = &self.running {
            running
                .mpv
                .set_property("d3d11-composition-size", &format!("{}x{}", size.0, size.1));
        }
    }

    /// Puts the picture where the view was drawn: the swap chain scaled
    /// from its buffers to the view while mpv resizes them.
    fn arrange(&self, at: &Placement) {
        let Some(visuals) = &self.visuals else { return };
        let (w, h) = (at.size.0 as f32, at.size.1 as f32);
        let mut matrix = at.matrix;
        if let Some(swap) = &self.swap {
            // SAFETY: a plain call on a live swap chain.
            if let Ok(desc) = unsafe { swap.GetDesc1() }
                && desc.Width > 0
                && desc.Height > 0
            {
                let (sx, sy) = (w / desc.Width as f32, h / desc.Height as f32);
                matrix.M11 *= sx;
                matrix.M12 *= sx;
                matrix.M21 *= sy;
                matrix.M22 *= sy;
            }
        }
        // SAFETY: plain calls on live visuals, on their thread; the window
        // commits after `placed`.
        unsafe {
            let _ = visuals.inner.SetTransform2(&matrix);
            let c = &visuals.corners;
            let _ = c.SetLeft2(0.0);
            let _ = c.SetTop2(0.0);
            let _ = c.SetRight2(w);
            let _ = c.SetBottom2(h);
            let [tl, tr, br, bl] = at.radii;
            let _ = c.SetTopLeftRadiusX2(tl);
            let _ = c.SetTopLeftRadiusY2(tl);
            let _ = c.SetTopRightRadiusX2(tr);
            let _ = c.SetTopRightRadiusY2(tr);
            let _ = c.SetBottomRightRadiusX2(br);
            let _ = c.SetBottomRightRadiusY2(br);
            let _ = c.SetBottomLeftRadiusX2(bl);
            let _ = c.SetBottomLeftRadiusY2(bl);
            let _ = visuals.outer.SetClip2(&at.clip);
            if let Ok(v) = visuals.outer.cast::<IDCompositionVisual3>() {
                let _ = v.SetOpacity2(at.alpha.clamp(0.0, 1.0));
            }
        }
    }
}

/// [value] as one value of an mpv option list: `%length%` quoting keeps
/// commas and equals signs in addresses from splitting it.
fn quoted(value: &str) -> String {
    format!("%{}%{value}", value.len())
}

/// Creates libmpv and its event thread; none when libmpv is missing or
/// refuses to start.
fn start(context: &ComponentContext) -> Option<Running> {
    let mpv = Mpv::new()?;
    let options: [(&str, String); 22] = [
        ("vo", "gpu-next".into()),
        ("gpu-api", "d3d11".into()),
        ("gpu-context", "d3d11".into()),
        ("d3d11-output-mode", "composition".into()),
        (
            "d3d11-composition-size",
            format!("{}x{}", FIRST_SIZE.0, FIRST_SIZE.1),
        ),
        ("hwdec", "auto-safe".into()),
        ("keep-open", "yes".into()),
        ("cache", "yes".into()),
        ("cache-secs", "60".into()),
        ("demuxer-max-bytes", "100MiB".into()),
        ("cache-on-disk", "no".into()),
        ("ytdl", "no".into()),
        ("config", "no".into()),
        ("load-scripts", "no".into()),
        ("osc", "no".into()),
        ("osd-level", "0".into()),
        ("input-default-bindings", "no".into()),
        ("input-vo-keyboard", "no".into()),
        ("input-cursor", "no".into()),
        ("cursor-autohide", "no".into()),
        ("terminal", "no".into()),
        ("network-timeout", "20".into()),
    ];
    for (name, value) in &options {
        if !mpv.option(name, value) {
            log::warn!("player: mpv refused option {name}");
        }
    }
    if !mpv.initialize() {
        log::warn!("player: mpv did not initialise");
        mpv.destroy();
        return None;
    }
    mpv.observe(PAUSE, "pause", mpv::FORMAT_FLAG);
    mpv.observe(TIME, "time-pos", mpv::FORMAT_DOUBLE);
    mpv.observe(DURATION, "duration", mpv::FORMAT_DOUBLE);
    mpv.observe(CACHE_WAIT, "paused-for-cache", mpv::FORMAT_FLAG);
    mpv.observe(SEEKING, "seeking", mpv::FORMAT_FLAG);
    mpv.observe(EOF, "eof-reached", mpv::FORMAT_FLAG);
    mpv.observe(CACHE_TIME, "demuxer-cache-time", mpv::FORMAT_DOUBLE);
    let mpv = Arc::new(mpv);
    let stop = Arc::new(AtomicBool::new(false));
    let generation = Arc::new(AtomicU64::new(0));
    let handoff = Arc::new(Handoff::default());
    let media: Media = Arc::new(Mutex::new(None));
    let (done, finished) = mpsc::channel();
    let thread = {
        let (mpv, stop, generation, handoff, media, context) = (
            Arc::clone(&mpv),
            Arc::clone(&stop),
            Arc::clone(&generation),
            Arc::clone(&handoff),
            Arc::clone(&media),
            context.clone(),
        );
        std::thread::Builder::new()
            .name("lumtub-mpv-events".into())
            .spawn(move || {
                events(&mpv, &stop, &generation, &handoff, &media, &context);
                let _ = done.send(());
            })
            .ok()?
    };
    Some(Running {
        mpv,
        stop,
        thread,
        finished,
        generation,
        handoff,
        media,
    })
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
}

/// Reads libmpv's events until told to stop, turning them into the
/// component's events, and hands each new swap chain to the UI thread.
fn events(
    mpv: &Mpv,
    stop: &AtomicBool,
    generation: &AtomicU64,
    handoff: &Handoff,
    media: &Media,
    context: &ComponentContext,
) {
    let controls = || media.lock().expect("lock poisoned by a panic").clone();
    let mut seen = Seen::default();
    let mut swap_chain = 0;
    while !stop.load(Ordering::SeqCst) {
        let Some(event) = mpv.wait(0.5) else { continue };
        let now = generation.load(Ordering::SeqCst);
        if now != seen.generation {
            seen = Seen {
                generation: now,
                ..Seen::default()
            };
        }
        match event.event_id {
            mpv::EVENT_SHUTDOWN => break,
            mpv::EVENT_VIDEO_RECONFIG => {
                let address = mpv.int64("display-swapchain").unwrap_or(0) as usize;
                if address != 0 && address != swap_chain {
                    swap_chain = address;
                    handoff.offer(address);
                    context.redraw();
                }
                continue;
            }
            mpv::EVENT_FILE_LOADED => seen.loaded = true,
            mpv::EVENT_END_FILE if !event.data.is_null() => {
                // SAFETY: an END_FILE event carries an mpv_event_end_file.
                let end = unsafe { &*(event.data as *const mpv::EventEndFile) };
                if end.reason == mpv::END_FILE_ERROR {
                    context.emit(
                        "state",
                        json!({"state": "error", "message": "The video stopped with an error. Try again."}),
                    );
                    seen.last_state = "error";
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
                    PAUSE => seen.paused = flag.unwrap_or(false),
                    CACHE_WAIT => seen.waiting = flag.unwrap_or(false),
                    SEEKING => seen.seeking = flag.unwrap_or(false),
                    EOF => seen.ended = flag.unwrap_or(false),
                    TIME => seen.position = number.unwrap_or(0.0),
                    DURATION => seen.duration = number.unwrap_or(0.0),
                    CACHE_TIME => seen.buffered = number.unwrap_or(0.0),
                    _ => {}
                }
            }
            _ => continue,
        }
        if seen.last_state == "error" {
            continue;
        }
        let state = seen.state();
        if state != seen.last_state {
            seen.last_state = state;
            context.emit("state", json!({"state": state}));
            if let Some(controls) = controls() {
                controls.state(state);
            }
        }
        let due = seen
            .last_progress
            .is_none_or(|at| at.elapsed() >= PROGRESS_EVERY);
        let timeline_due = seen
            .last_timeline
            .is_none_or(|at| at.elapsed() >= TIMELINE_EVERY);
        if timeline_due
            && seen.loaded
            && seen.duration > 0.0
            && let Some(controls) = controls()
        {
            seen.last_timeline = Some(Instant::now());
            controls.timeline(seen.position, seen.duration);
        }
        if due && seen.loaded {
            seen.last_progress = Some(Instant::now());
            context.emit(
                "progress",
                json!({
                    "position": seen.position,
                    "duration": seen.duration,
                    "buffered": seen.buffered.max(seen.position),
                    "time": clock(seen.position),
                    "length": clock(seen.duration),
                }),
            );
        }
    }
}

impl NativeComponent for Player {
    fn composed(&self) -> bool {
        true
    }

    fn visual(&mut self, device: &IDCompositionDesktopDevice) -> Option<IDCompositionVisual2> {
        // SAFETY: plain calls on the window's live composition device.
        let made = unsafe {
            (|| -> nsh_platform_windows::windows::core::Result<Visuals> {
                let outer = device.CreateVisual()?;
                let inner = device.CreateVisual()?;
                let corners = device.CreateRectangleClip()?;
                inner.SetClip(&corners)?;
                outer.AddVisual(&inner, true, None)?;
                Ok(Visuals {
                    outer,
                    inner,
                    corners,
                })
            })()
        };
        let visuals = match made {
            Ok(visuals) => visuals,
            Err(err) => {
                log::warn!("player: no visual for the picture: {err}");
                return None;
            }
        };
        if let Some(swap) = &self.swap {
            // SAFETY: plain calls on live objects, on the UI thread.
            let _ = unsafe { visuals.inner.SetContent(swap) };
        }
        let outer = visuals.outer.clone();
        self.visuals = Some(visuals);
        if let Some(at) = self.placed {
            self.arrange(&at);
        }
        Some(outer)
    }

    fn placed(&mut self, at: Option<Placement>) {
        self.adopt_swap_chain();
        self.media();
        self.placed = at;
        if let Some(at) = at {
            self.resize(at.size);
            self.arrange(&at);
        }
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        let text = || {
            value
                .and_then(JsonValue::as_str)
                .map(|t| t.chars().take(300).collect::<String>())
                .unwrap_or_default()
        };
        match name {
            "title" => self.shown.title = text(),
            "channel" => self.shown.channel = text(),
            "thumbnail" => self.shown.thumbnail = text(),
            _ => {}
        }
        if name == "source" {
            let source = value
                .and_then(JsonValue::as_f64)
                .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
                .map(|n| n as u64);
            self.play(source);
        }
    }

    fn command(&mut self, name: &str, args: &JsonValue) {
        let Some(running) = &self.running else { return };
        let number = |key: &str| {
            args.get(key)
                .and_then(JsonValue::as_f64)
                .filter(|n| n.is_finite())
        };
        match name {
            "toggle" => {
                running.mpv.command(&["cycle", "pause"]);
            }
            "seek" => {
                if let Some(seconds) = number("seconds").filter(|s| *s >= 0.0) {
                    // A new seek replaces a pending one inside mpv.
                    running
                        .mpv
                        .command(&["seek", &format!("{seconds:.3}"), "absolute"]);
                }
            }
            "volume" => {
                if let Some(value) = number("value") {
                    running
                        .mpv
                        .set_property("volume", &format!("{:.0}", value.clamp(0.0, 100.0)));
                }
            }
            "mute" => {
                let on = args.get("on").and_then(JsonValue::as_bool).unwrap_or(false);
                running
                    .mpv
                    .set_property("mute", if on { "yes" } else { "no" });
            }
            "speed" => {
                if let Some(value) = number("value") {
                    running
                        .mpv
                        .set_property("speed", &format!("{:.2}", value.clamp(0.25, 4.0)));
                }
            }
            _ => log::debug!("player: unknown command {name}"),
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(running) = self.running.take() {
            running.stop.store(true, Ordering::SeqCst);
            running.mpv.wakeup();
            if running.finished.recv_timeout(STOP_WAIT).is_ok() {
                let _ = running.thread.join();
                // The controls' handlers hold libmpv: they go before it.
                running
                    .media
                    .lock()
                    .expect("lock poisoned by a panic")
                    .take();
                match Arc::try_unwrap(running.mpv) {
                    Ok(mpv) => mpv.destroy(),
                    Err(_) => log::warn!("player: libmpv still in use; left running"),
                }
            } else {
                // The thread is stuck inside libmpv: leave the handle to it
                // rather than destroy what it is using.
                log::warn!("player: the event thread did not stop in time");
            }
        }
        if let Some(visuals) = self.visuals.take() {
            // SAFETY: a plain call on a live visual, on its thread.
            let _ = unsafe { visuals.inner.SetContent(None::<&IUnknown>) };
        }
        self.swap = None;
    }
}
