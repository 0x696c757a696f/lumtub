//! `lumtub.player`, the video player as a native component on Windows: a
//! child window that libmpv draws into (`wid`), with the options the
//! Flutter app plays with (gpu-next on Direct3D 11, hardware decoding with
//! software fallback, the buffer of PERFORMANCE.md).
//!
//! Props: `source`, the number of a video resolved by `YouTube.resolve` or
//! `Bench.video` (null stops). Commands: `toggle`, `seek` (`{seconds}`).
//! Events: `state` (`{state, message?}`), `progress` (`{position,
//! duration, time}`, `time` as "1:02 / 4:05", at most four times a
//! second) and `press` (the picture was clicked).
//!
//! States follow REQUIREMENTS.md section 2: idle, loading, buffering,
//! playing, paused, seeking, ended, error. Each `loadfile` starts a new
//! generation; the end of an earlier file (mpv reports the one it replaced
//! as stopped) never changes the state of the current one.
//!
//! Release order (REQUIREMENTS.md section 1): the event thread is told to
//! stop and waited for (at most [STOP_WAIT]), then libmpv is destroyed with
//! its video output, then the window.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nsh_core::JsonValue;
use nsh_platform_windows::{ComponentContext, Components, NativeComponent};
use serde_json::json;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
    RegisterClassW, SetWindowLongPtrW, WM_LBUTTONUP, WM_NCDESTROY, WNDCLASSW, WS_CLIPCHILDREN,
    WS_POPUP,
};

use crate::mpv::{self, Mpv};
use crate::search::clock;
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

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The window class, registered once.
fn class() -> &'static [u16] {
    static CLASS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| {
        let name = wide("LumtubNshVideo");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            // SAFETY: the module of this process.
            hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
            // SAFETY: a stock object, never freed.
            hbrBackground: unsafe { GetStockObject(BLACK_BRUSH) } as HBRUSH,
            lpszClassName: name.as_ptr(),
            // SAFETY: the rest of the structure is zero, as Win32 allows.
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: a filled class whose name lives for the process.
        unsafe { RegisterClassW(&class) };
        name
    })
}

/// The window's procedure: a click on the picture becomes a `press` event
/// (the context is kept in the window's user data and freed with it);
/// everything else is Windows' default.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this with a live window of this class.
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut ComponentContext;
    match message {
        WM_LBUTTONUP if !data.is_null() => {
            // SAFETY: set from a Box in Player::new, freed only below.
            unsafe { &*data }.emit("press", JsonValue::Null);
            0
        }
        WM_NCDESTROY if !data.is_null() => {
            // SAFETY: the last message of the window; the Box is freed once.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(data));
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
        }
        // SAFETY: Windows' default handling.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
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
}

struct Player {
    context: ComponentContext,
    hwnd: HWND,
    running: Option<Running>,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let title = wide("");
        // SAFETY: a registered class; a top-level popup that nsh makes a
        // child of the window its view shows in.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class().as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            )
        };
        if !hwnd.is_null() {
            let data = Box::into_raw(Box::new(context.clone()));
            // SAFETY: our own window; freed at WM_NCDESTROY.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize) };
        }
        let running = start(&context, hwnd);
        Player {
            context,
            hwnd,
            running,
        }
    }

    fn state(&self, state: &str, message: Option<&str>) {
        self.context
            .emit("state", json!({"state": state, "message": message}));
    }

    fn play(&mut self, source: Option<u64>) {
        let Some(running) = &self.running else {
            self.state(
                "error",
                Some("The player could not start: libmpv is missing."),
            );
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
}

/// [value] as one value of an mpv option list: `%length%` quoting keeps
/// commas and equals signs in addresses from splitting it.
fn quoted(value: &str) -> String {
    format!("%{}%{value}", value.len())
}

/// Creates libmpv on [hwnd] and its event thread; none when libmpv is
/// missing or refuses to start.
fn start(context: &ComponentContext, hwnd: HWND) -> Option<Running> {
    let mpv = Mpv::new()?;
    let options: [(&str, String); 20] = [
        ("wid", (hwnd as isize).to_string()),
        ("vo", "gpu-next".into()),
        ("gpu-api", "d3d11".into()),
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
    let mpv = Arc::new(mpv);
    let stop = Arc::new(AtomicBool::new(false));
    let generation = Arc::new(AtomicU64::new(0));
    let (done, finished) = mpsc::channel();
    let thread = {
        let (mpv, stop, generation, context) = (
            Arc::clone(&mpv),
            Arc::clone(&stop),
            Arc::clone(&generation),
            context.clone(),
        );
        std::thread::Builder::new()
            .name("lumtub-mpv-events".into())
            .spawn(move || {
                events(&mpv, &stop, &generation, &context);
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
    last_state: &'static str,
    last_progress: Option<Instant>,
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
/// component's events.
fn events(mpv: &Mpv, stop: &AtomicBool, generation: &AtomicU64, context: &ComponentContext) {
    let mut seen = Seen::default();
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
                match (event.reply_userdata, mpv::property_name(property)) {
                    (PAUSE, _) => seen.paused = flag.unwrap_or(false),
                    (CACHE_WAIT, _) => seen.waiting = flag.unwrap_or(false),
                    (SEEKING, _) => seen.seeking = flag.unwrap_or(false),
                    (EOF, _) => seen.ended = flag.unwrap_or(false),
                    (TIME, _) => seen.position = number.unwrap_or(0.0),
                    (DURATION, _) => seen.duration = number.unwrap_or(0.0),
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
        }
        let due = seen
            .last_progress
            .is_none_or(|at| at.elapsed() >= PROGRESS_EVERY);
        if due && seen.loaded {
            seen.last_progress = Some(Instant::now());
            let time = format!("{} / {}", clock(seen.position), clock(seen.duration));
            context.emit(
                "progress",
                json!({"position": seen.position, "duration": seen.duration, "time": time}),
            );
        }
    }
}

impl NativeComponent for Player {
    fn window(&self) -> Option<nsh_platform_windows::windows::Win32::Foundation::HWND> {
        (!self.hwnd.is_null())
            .then(|| nsh_platform_windows::windows::Win32::Foundation::HWND(self.hwnd))
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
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
        match name {
            "toggle" => {
                running.mpv.command(&["cycle", "pause"]);
            }
            "seek" => {
                let Some(seconds) = args.get("seconds").and_then(JsonValue::as_f64) else {
                    return;
                };
                if seconds.is_finite() && seconds >= 0.0 {
                    // A new seek replaces a pending one inside mpv.
                    running
                        .mpv
                        .command(&["seek", &format!("{seconds:.3}"), "absolute"]);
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
        if !self.hwnd.is_null() {
            // SAFETY: our own window, destroyed once.
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}
