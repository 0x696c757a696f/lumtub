//! The system's media controls on iPhone, iPad and Mac, as the Flutter app
//! has them (ios/Runner/AppDelegate.swift and media_kit_video's
//! PlayerLayer.swift on iOS, macos/Runner/MacShell.swift on macOS): Now
//! Playing (the Lock Screen and Control Center, the Mac's menu bar and
//! Control Center) with the title, the channel, the thumbnail and the
//! timeline, and its buttons and the media keys (play, pause, seeks act on
//! libmpv straight away; next and previous go to the page as the `button`
//! event). On iOS also the audio session in the `playback` category (videos
//! keep their sound with the silent switch on and in the background, which
//! Info.plist's `UIBackgroundModes` `audio` allows) and picture in picture
//! on the player's AVSampleBufferDisplayLayer, which starts and ends as the
//! `pip` event (`{on}`); the Flutter app's Mac build has neither.
//!
//! AVFoundation, AVKit and MediaPlayer are loaded on first use, and their
//! classes and constants found by name, as NSH's own `<video>` does.

use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, OnceLock};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{Encode, Encoding, MainThreadMarker, msg_send};
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;
use serde_json::json;

use crate::mpv::Mpv;
use crate::player::{Controls, Emit, Shown};

#[cfg(target_os = "ios")]
pub(crate) use pip::{Pip, PipWindow};

/// The most of a thumbnail fetched for Now Playing.
const MAX_ARTWORK: usize = 8 << 20;
/// `MPRemoteCommandHandlerStatus`: success, and commandFailed.
const HANDLED: isize = 0;
const FAILED: isize = 200;

/// CoreMedia's `CMTime`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: the layout and encoding of CoreMedia's `CMTime` (`{?=qiIq}`).
unsafe impl Encode for CMTime {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

impl CMTime {
    /// [seconds], in milliseconds.
    pub(crate) fn from_seconds(seconds: f64) -> CMTime {
        CMTime {
            value: (seconds.max(0.0) * 1000.0).round() as i64,
            timescale: 1000,
            flags: 1,
            epoch: 0,
        }
    }

    /// No time (`kCMTimeInvalid`).
    pub(crate) fn invalid() -> CMTime {
        CMTime {
            value: 0,
            timescale: 0,
            flags: 0,
            epoch: 0,
        }
    }

    /// Positive or negative infinity (`kCMTimePositiveInfinity`, ...).
    #[cfg(target_os = "ios")]
    fn infinity(positive: bool) -> CMTime {
        CMTime {
            value: 0,
            timescale: 0,
            flags: 1 | if positive { 4 } else { 8 },
            epoch: 0,
        }
    }

    /// Seconds; 0 when invalid or indefinite.
    #[cfg(target_os = "ios")]
    fn seconds(self) -> f64 {
        if self.flags & 1 == 0 || self.flags & 0x1c != 0 || self.timescale == 0 {
            0.0
        } else {
            self.value as f64 / f64::from(self.timescale)
        }
    }
}

/// CoreMedia's `CMTimeRange`.
#[cfg(target_os = "ios")]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct CMTimeRange {
    start: CMTime,
    duration: CMTime,
}

// SAFETY: the layout and encoding of CoreMedia's `CMTimeRange`.
#[cfg(target_os = "ios")]
unsafe impl Encode for CMTimeRange {
    const ENCODING: Encoding = Encoding::Struct("?", &[CMTime::ENCODING, CMTime::ENCODING]);
}

/// CoreMedia's `CMVideoDimensions`.
#[cfg(target_os = "ios")]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct CMVideoDimensions {
    width: i32,
    height: i32,
}

// SAFETY: the layout and encoding of CoreMedia's `CMVideoDimensions`.
#[cfg(target_os = "ios")]
unsafe impl Encode for CMVideoDimensions {
    const ENCODING: Encoding = Encoding::Struct("?", &[i32::ENCODING, i32::ENCODING]);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMClockGetHostTimeClock() -> *mut c_void;
    fn CMClockGetTime(clock: *mut c_void) -> CMTime;
    fn CMTimebaseCreateWithSourceClock(
        allocator: *const c_void,
        clock: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn CMTimebaseSetTime(timebase: *mut c_void, time: CMTime) -> i32;
    fn CMTimebaseSetRate(timebase: *mut c_void, rate: f64) -> i32;
    fn CMTimebaseSetRateAndAnchorTime(
        timebase: *mut c_void,
        rate: f64,
        anchor: CMTime,
        source: CMTime,
    ) -> i32;
    pub(crate) fn CMTimebaseGetTime(timebase: *mut c_void) -> CMTime;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub(crate) fn CFRetain(object: *const c_void) -> *const c_void;
    pub(crate) fn CFRelease(object: *const c_void);
}

/// An object made and used on the main thread only, kept in state the
/// player's other threads share.
pub(crate) struct MainObject(pub(crate) Retained<AnyObject>);

// SAFETY: the object is only ever messaged on the main thread (every use
// is inside a main queue block or a method UIKit or AppKit calls there); other
// threads only move the handle, and the last release happens on the main
// thread too (`on_main`).
unsafe impl Send for MainObject {}
// SAFETY: as above.
unsafe impl Sync for MainObject {}

/// Runs [work] on the main thread: now when this is it.
pub(crate) fn on_main(work: impl FnOnce() + Send + 'static) {
    if MainThreadMarker::new().is_some() {
        work();
    } else {
        DispatchQueue::main().exec_async(work);
    }
}

/// Loads the frameworks the player uses; false when one is missing.
pub(crate) fn frameworks() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        [
            c"/System/Library/Frameworks/AVFoundation.framework/AVFoundation",
            // Picture in picture, iOS's only.
            #[cfg(target_os = "ios")]
            c"/System/Library/Frameworks/AVKit.framework/AVKit",
            // Subtitles drawn into its frames (`pip_compose.rs`).
            #[cfg(target_os = "ios")]
            c"/System/Library/Frameworks/CoreImage.framework/CoreImage",
            c"/System/Library/Frameworks/MediaPlayer.framework/MediaPlayer",
        ]
        .iter()
        .all(|path| {
            // SAFETY: loads a system framework; the handle is never closed.
            !unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY) }.is_null()
        })
    })
}

pub(crate) fn class(name: &CStr) -> Option<&'static AnyClass> {
    AnyClass::get(name)
}

/// The NSString constant [name] of a loaded framework.
pub(crate) fn constant(name: &CStr) -> Option<Retained<AnyObject>> {
    // SAFETY: looks up a symbol by a NUL-terminated name.
    let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    if address.is_null() {
        return None;
    }
    // SAFETY: the symbol is an `NSString *const`, set when the framework
    // loaded and never freed.
    unsafe { Retained::retain(*address.cast::<*mut AnyObject>()) }
}

/// Puts the audio session in the `playback` category, as the Flutter app
/// does when it starts: sound with the silent switch on and in the
/// background. libmpv's audio output activates it (`audio-exclusive`).
#[cfg(target_os = "ios")]
pub(crate) fn audio_session() {
    static SET: std::sync::Once = std::sync::Once::new();
    SET.call_once(|| {
        let Some(cls) = class(c"AVAudioSession") else {
            return;
        };
        // SAFETY: AVAudioSession's documented API.
        let session: Retained<AnyObject> = unsafe { msg_send![cls, sharedInstance] };
        let category = NSString::from_str("AVAudioSessionCategoryPlayback");
        let mode = NSString::from_str("AVAudioSessionModeMoviePlayback");
        let mut error: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: as above; no options.
        let ok: Bool = unsafe {
            msg_send![&session, setCategory: &*category, mode: &*mode, options: 0usize, error: &mut error]
        };
        if !ok.as_bool() {
            crate::app_warn!("media controls: the audio session could not be set");
        }
    });
}

/// Takes the sound again after a call, which switched the session off:
/// libmpv only switches it on as it opens its output.
#[cfg(target_os = "ios")]
pub(crate) fn take_sound() {
    let Some(cls) = class(c"AVAudioSession") else {
        return;
    };
    // SAFETY: AVAudioSession's documented API; no error is asked for.
    let ok: Bool = unsafe {
        let session: Retained<AnyObject> = msg_send![cls, sharedInstance];
        msg_send![&session, setActive: true, error: std::ptr::null_mut::<*mut AnyObject>()]
    };
    if !ok.as_bool() {
        crate::app_info!("media controls: the sound could not be taken again");
    }
}

/// Before a recording (`on`), asks for the microphone and moves the audio
/// session to one that records; after, back to the one videos play in.
/// Whether recording may start.
#[cfg(target_os = "ios")]
pub(crate) async fn microphone(on: bool) -> bool {
    let Some(cls) = class(c"AVAudioSession") else {
        return false;
    };
    if on {
        let (send, granted) = tokio::sync::oneshot::channel();
        {
            let send = std::sync::Mutex::new(Some(send));
            let answer = RcBlock::new(move |yes: Bool| {
                if let Some(send) = send.lock().expect("lock poisoned by a panic").take() {
                    let _ = send.send(yes.as_bool());
                }
            });
            // SAFETY: AVAudioSession's documented API; it copies the block.
            let session: Retained<AnyObject> = unsafe { msg_send![cls, sharedInstance] };
            // SAFETY: as above.
            let _: () = unsafe { msg_send![&session, requestRecordPermission: &*answer] };
        }
        if !granted.await.unwrap_or(false) {
            return false;
        }
    }
    let (category, mode, options) = if on {
        // 0x8: AVAudioSessionCategoryOptionDefaultToSpeaker.
        (
            "AVAudioSessionCategoryPlayAndRecord",
            "AVAudioSessionModeDefault",
            0x8usize,
        )
    } else {
        (
            "AVAudioSessionCategoryPlayback",
            "AVAudioSessionModeMoviePlayback",
            // 0x1: AVAudioSessionCategoryOptionMixWithOthers.
            usize::from(crate::tuning::tuning().mixes_with_others()),
        )
    };
    // SAFETY: as above.
    let session: Retained<AnyObject> = unsafe { msg_send![cls, sharedInstance] };
    let category = NSString::from_str(category);
    let mode = NSString::from_str(mode);
    let mut error: *mut AnyObject = std::ptr::null_mut();
    // SAFETY: as above.
    let ok: Bool = unsafe {
        msg_send![&session, setCategory: &*category, mode: &*mode, options: options, error: &mut error]
    };
    ok.as_bool()
}

/// The display layer's clock and what picture in picture shows of the
/// timeline.
pub(crate) struct Clock {
    /// The `CMTimebase` of the display layer, retained here.
    timebase: usize,
    now: Mutex<(f64, f64, bool)>,
    /// The picture-in-picture controller, once made.
    pip: Mutex<Option<MainObject>>,
}

impl Clock {
    /// A clock stopped at 0; none when CoreMedia cannot make one.
    pub(crate) fn new() -> Option<Clock> {
        let mut timebase: *mut c_void = std::ptr::null_mut();
        // SAFETY: CoreMedia's documented API; the host clock is shared and
        // never released.
        let made = unsafe {
            CMTimebaseCreateWithSourceClock(
                std::ptr::null(),
                CMClockGetHostTimeClock(),
                &mut timebase,
            )
        };
        if made != 0 || timebase.is_null() {
            return None;
        }
        // SAFETY: the timebase just made.
        unsafe {
            CMTimebaseSetTime(timebase, CMTime::from_seconds(0.0));
            CMTimebaseSetRate(timebase, 0.0);
        }
        Some(Clock {
            timebase: timebase as usize,
            now: Mutex::new((0.0, 0.0, false)),
            pip: Mutex::new(None),
        })
    }

    /// The `CMTimebaseRef`, owned by the clock.
    pub(crate) fn timebase(&self) -> *mut c_void {
        self.timebase as *mut c_void
    }

    /// Playback is at [position] of [duration] seconds, [playing] or not:
    /// the layer's clock follows, and picture in picture shows it.
    fn set(&self, position: Option<f64>, duration: Option<f64>, playing: Option<bool>) {
        let (position, playing) = {
            let mut now = self.now.lock().expect("lock poisoned by a panic");
            if let Some(position) = position {
                now.0 = position;
            }
            if let Some(duration) = duration {
                now.1 = duration;
            }
            if let Some(playing) = playing {
                now.2 = playing;
            }
            (now.0, now.2)
        };
        // SAFETY: the clock's own timebase; CoreMedia's timebases may be
        // set from any thread.
        unsafe {
            CMTimebaseSetRateAndAnchorTime(
                self.timebase(),
                if playing { 1.0 } else { 0.0 },
                CMTime::from_seconds(position),
                CMClockGetTime(CMClockGetHostTimeClock()),
            );
        }
    }

    /// Where playback is, for picture in picture.
    #[cfg(target_os = "ios")]
    fn now(&self) -> (f64, f64, bool) {
        *self.now.lock().expect("lock poisoned by a panic")
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        // SAFETY: the timebase this clock made and retained.
        unsafe { CFRelease(self.timebase()) };
    }
}

/// What Now Playing shows.
#[derive(Debug, Default, Clone, PartialEq)]
struct Now {
    shown: Shown,
    playing: bool,
    stopped: bool,
    position: f64,
    duration: f64,
    /// The speed chosen, which the system counts on with.
    rate: f64,
}

/// Now Playing, its buttons and the layer's clock, for one player.
pub(crate) struct MediaControls {
    now: Arc<Mutex<Now>>,
    artwork: Arc<Mutex<Option<MainObject>>>,
    clock: Arc<Clock>,
    /// The remote commands handled, and their targets, to remove.
    targets: Mutex<Vec<(MainObject, MainObject)>>,
}

impl MediaControls {
    /// Handles the remote commands, which act on [mpv] or reach the page
    /// through [emit]. Main thread.
    pub(crate) fn new(mpv: Arc<Mpv>, emit: Emit, clock: Arc<Clock>) -> MediaControls {
        let controls = MediaControls {
            now: Arc::new(Mutex::new(Now {
                stopped: true,
                rate: 1.0,
                ..Now::default()
            })),
            artwork: Arc::new(Mutex::new(None)),
            clock,
            targets: Mutex::new(Vec::new()),
        };
        let Some(center) = class(c"MPRemoteCommandCenter") else {
            return controls;
        };
        // SAFETY: MPRemoteCommandCenter's documented API.
        let center: Retained<AnyObject> = unsafe { msg_send![center, sharedCommandCenter] };
        let mut targets = Vec::new();
        for button in [
            "play",
            "pause",
            "playpause",
            "stop",
            "next",
            "previous",
            "position",
        ] {
            // SAFETY: the command center's documented getters.
            let command: Retained<AnyObject> = unsafe {
                match button {
                    "play" => msg_send![&center, playCommand],
                    "pause" => msg_send![&center, pauseCommand],
                    "playpause" => msg_send![&center, togglePlayPauseCommand],
                    "stop" => msg_send![&center, stopCommand],
                    "next" => msg_send![&center, nextTrackCommand],
                    "previous" => msg_send![&center, previousTrackCommand],
                    _ => msg_send![&center, changePlaybackPositionCommand],
                }
            };
            // The system keeps the handler after the player goes: it holds
            // libmpv only weakly, so libmpv can be destroyed.
            let (mpv, emit) = (Arc::downgrade(&mpv), Arc::clone(&emit));
            let handler = RcBlock::new(move |event: NonNull<AnyObject>| -> isize {
                let Some(mpv) = mpv.upgrade() else {
                    return FAILED;
                };
                match button {
                    "play" => mpv.set_property("pause", "no"),
                    "pause" | "stop" => mpv.set_property("pause", "yes"),
                    "playpause" => mpv.command(&["cycle", "pause"]),
                    "next" | "previous" => {
                        emit("button", json!({"button": button}));
                        true
                    }
                    _ => {
                        // SAFETY: the event of this command is an
                        // MPChangePlaybackPositionCommandEvent.
                        let at: f64 = unsafe { msg_send![event.as_ref(), positionTime] };
                        if !at.is_finite() || at < 0.0 {
                            return FAILED;
                        }
                        crate::reconnect::seek(&mpv, &*emit, at);
                        true
                    }
                };
                HANDLED
            });
            // SAFETY: MPRemoteCommand's documented API; the target it gives
            // back removes the handler.
            let target: Option<Retained<AnyObject>> =
                unsafe { msg_send![&command, addTargetWithHandler: &*handler] };
            let enabled = !matches!(button, "next" | "previous");
            // SAFETY: as above.
            let _: () = unsafe { msg_send![&command, setEnabled: Bool::new(enabled)] };
            if let Some(target) = target {
                targets.push((MainObject(command), MainObject(target)));
            }
        }
        *controls.targets.lock().expect("lock poisoned by a panic") = targets;
        controls
    }

    /// Whether the page has a video to play `next` and `previous`.
    fn buttons(next: bool, previous: bool) {
        on_main(move || {
            let Some(center) = class(c"MPRemoteCommandCenter") else {
                return;
            };
            // SAFETY: MPRemoteCommandCenter's documented API, on the main
            // thread.
            unsafe {
                let center: Retained<AnyObject> = msg_send![center, sharedCommandCenter];
                let command: Retained<AnyObject> = msg_send![&center, nextTrackCommand];
                let _: () = msg_send![&command, setEnabled: Bool::new(next)];
                let command: Retained<AnyObject> = msg_send![&center, previousTrackCommand];
                let _: () = msg_send![&command, setEnabled: Bool::new(previous)];
            }
        });
    }

    fn change(&self, f: impl FnOnce(&mut Now)) {
        let now = {
            let mut now = self.now.lock().expect("lock poisoned by a panic");
            let before = now.clone();
            f(&mut now);
            if *now == before {
                return;
            }
            now.clone()
        };
        let artwork = Arc::clone(&self.artwork);
        on_main(move || publish(&now, &artwork));
    }
}

/// Hands [now] to Now Playing. Main thread.
fn publish(now: &Now, artwork: &Mutex<Option<MainObject>>) {
    let Some(center) = class(c"MPNowPlayingInfoCenter") else {
        return;
    };
    // SAFETY: MPNowPlayingInfoCenter's documented API.
    let center: Retained<AnyObject> = unsafe { msg_send![center, defaultCenter] };
    // The Mac reads whether something plays from the state, not the rate
    // (MacShell.swift `setStatus`): MPNowPlayingPlaybackState playing 1,
    // paused 2, stopped 3.
    #[cfg(target_os = "macos")]
    {
        let state: usize = if now.stopped {
            3
        } else if now.playing {
            1
        } else {
            2
        };
        // SAFETY: MPNowPlayingInfoCenter's documented setter (macOS 10.12.2).
        let _: () = unsafe { msg_send![&center, setPlaybackState: state] };
    }
    if now.stopped {
        // SAFETY: as above; nil clears what shows.
        let _: () = unsafe { msg_send![&center, setNowPlayingInfo: std::ptr::null::<AnyObject>()] };
        return;
    }
    let Some(dictionary) = class(c"NSMutableDictionary") else {
        return;
    };
    // SAFETY: NSMutableDictionary's documented API.
    let info: Retained<AnyObject> = unsafe { msg_send![dictionary, new] };
    let put = |key: &CStr, value: &AnyObject| {
        if let Some(key) = constant(key) {
            // SAFETY: as above, with a string key.
            let _: () = unsafe { msg_send![&info, setObject: value, forKey: &*key] };
        }
    };
    let number = |value: f64| -> Option<Retained<AnyObject>> {
        let cls = class(c"NSNumber")?;
        // SAFETY: NSNumber's documented API.
        Some(unsafe { msg_send![cls, numberWithDouble: value] })
    };
    put(
        c"MPMediaItemPropertyTitle",
        &NSString::from_str(&now.shown.title),
    );
    put(
        c"MPMediaItemPropertyArtist",
        &NSString::from_str(&now.shown.channel),
    );
    if let Some(at) = number(now.position.max(0.0)) {
        put(c"MPNowPlayingInfoPropertyElapsedPlaybackTime", &at);
    }
    if now.duration > 0.0
        && let Some(duration) = number(now.duration)
    {
        put(c"MPMediaItemPropertyPlaybackDuration", &duration);
    }
    if let Some(rate) = number(if now.playing { now.rate } else { 0.0 }) {
        put(c"MPNowPlayingInfoPropertyPlaybackRate", &rate);
    }
    // MPNowPlayingInfoMediaType.video is 2.
    if let Some(video) = number(2.0) {
        put(c"MPNowPlayingInfoPropertyMediaType", &video);
    }
    if let Some(picture) = artwork.lock().expect("lock poisoned by a panic").as_ref() {
        put(c"MPMediaItemPropertyArtwork", &picture.0);
    }
    // SAFETY: as above.
    let _: () = unsafe { msg_send![&center, setNowPlayingInfo: &*info] };
}

/// The thumbnail at [address], fetched with the core's HTTPS (its own
/// certificate checks, which the system's would not follow), shown if
/// Now Playing still shows that video.
fn fetch_artwork(address: String, now: Arc<Mutex<Now>>, artwork: Arc<Mutex<Option<MainObject>>>) {
    lumtub_net::http::runtime().spawn(async move {
        let Ok(response) = lumtub_net::http::client().get(&address).send().await else {
            return;
        };
        if !response.status().is_success() {
            return;
        }
        let Some(bytes) = lumtub_net::http::read_capped(response).await else {
            return;
        };
        if bytes.len() > MAX_ARTWORK {
            return;
        }
        on_main(move || {
            let current = now.lock().expect("lock poisoned by a panic").clone();
            if current.shown.thumbnail != address {
                return;
            }
            let Some(picture) = make_artwork(&bytes) else {
                return;
            };
            *artwork.lock().expect("lock poisoned by a panic") = Some(MainObject(picture));
            publish(&current, &artwork);
        });
    });
}

/// An `MPMediaItemArtwork` of the picture [bytes]. Main thread.
fn make_artwork(bytes: &[u8]) -> Option<Retained<AnyObject>> {
    let data = class(c"NSData")?;
    let artwork = class(c"MPMediaItemArtwork")?;
    // SAFETY: NSData copies the bytes it is given.
    let data: Retained<AnyObject> = unsafe {
        msg_send![data, dataWithBytes: bytes.as_ptr().cast::<c_void>(), length: bytes.len()]
    };
    // SAFETY: UIImage's documented API; nil for bytes that are no picture.
    #[cfg(target_os = "ios")]
    let image: Option<Retained<AnyObject>> =
        unsafe { msg_send![class(c"UIImage")?, imageWithData: &*data] };
    // SAFETY: NSImage's documented initializer; nil for bytes that are no
    // picture.
    #[cfg(target_os = "macos")]
    let image: Option<Retained<AnyObject>> =
        unsafe { msg_send![msg_send![class(c"NSImage")?, alloc], initWithData: &*data] };
    let image = image?;
    // SAFETY: as above.
    let size: CGSize = unsafe { msg_send![&image, size] };
    // MediaPlayer asks for the picture on a queue of its own; the image
    // never changes once made.
    let kept = MainObject(image);
    let handler =
        RcBlock::new(move |_: CGSize| -> *mut AnyObject { Retained::as_ptr(&kept.0).cast_mut() });
    // SAFETY: MPMediaItemArtwork's documented initializer.
    let made: Retained<AnyObject> = unsafe {
        msg_send![msg_send![artwork, alloc], initWithBoundsSize: size, requestHandler: &*handler]
    };
    Some(made)
}

impl Controls for MediaControls {
    fn show(&self, shown: &Shown) {
        let (picture, buttons) = {
            let now = &self.now.lock().expect("lock poisoned by a panic").shown;
            (
                now.thumbnail != shown.thumbnail,
                (now.next, now.previous) != (shown.next, shown.previous),
            )
        };
        if buttons {
            Self::buttons(shown.next, shown.previous);
        }
        if picture {
            *self.artwork.lock().expect("lock poisoned by a panic") = None;
        }
        self.change(|now| now.shown = shown.clone());
        if picture && shown.thumbnail.starts_with("https://") {
            fetch_artwork(
                shown.thumbnail.clone(),
                Arc::clone(&self.now),
                Arc::clone(&self.artwork),
            );
        }
    }

    /// The player's state (REQUIREMENTS.md section 2) as Now Playing's: a
    /// video loading or waiting for data is going to play.
    fn state(&self, state: &str) {
        let playing = matches!(state, "playing" | "buffering" | "seeking" | "loading");
        let stopped = matches!(state, "idle" | "error");
        self.change(|now| {
            now.playing = playing;
            now.stopped = stopped;
        });
        self.clock.set(None, None, Some(state == "playing"));
        invalidate(&self.clock);
    }

    #[cfg(target_os = "ios")]
    fn awake(&self, on: bool) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        /// The players holding the screen on.
        static HOLDERS: AtomicUsize = AtomicUsize::new(0);
        if on {
            HOLDERS.fetch_add(1, Ordering::SeqCst);
        } else {
            HOLDERS.fetch_sub(1, Ordering::SeqCst);
        }
        on_main(|| {
            let Some(cls) = class(c"UIApplication") else {
                return;
            };
            let held = Bool::new(HOLDERS.load(Ordering::SeqCst) > 0);
            // SAFETY: UIApplication's documented API, on the main thread.
            unsafe {
                let app: Retained<AnyObject> = msg_send![cls, sharedApplication];
                let _: () = msg_send![&app, setIdleTimerDisabled: held];
            }
        });
    }

    fn timeline(&self, position: f64, duration: f64, rate: f64) {
        self.change(|now| {
            now.position = position;
            now.duration = duration;
            now.rate = rate;
        });
        self.clock.set(Some(position), Some(duration), None);
        invalidate(&self.clock);
    }
}

impl Drop for MediaControls {
    fn drop(&mut self) {
        let targets = std::mem::take(&mut *self.targets.lock().expect("lock poisoned by a panic"));
        let artwork = Arc::clone(&self.artwork);
        on_main(move || {
            for (command, target) in &targets {
                // SAFETY: MPRemoteCommand's documented API, with the
                // target it gave.
                let _: () = unsafe { msg_send![&command.0, removeTarget: &*target.0] };
            }
            drop(targets);
            publish(
                &Now {
                    stopped: true,
                    ..Now::default()
                },
                &artwork,
            );
        });
    }
}

/// Tells picture in picture that the playback state changed.
fn invalidate(clock: &Arc<Clock>) {
    if clock
        .pip
        .lock()
        .expect("lock poisoned by a panic")
        .is_none()
    {
        return;
    }
    let clock = Arc::clone(clock);
    on_main(move || {
        if let Some(pip) = clock.pip.lock().expect("lock poisoned by a panic").as_ref() {
            // SAFETY: AVPictureInPictureController's documented API, on
            // the main thread.
            let _: () = unsafe { msg_send![&pip.0, invalidatePlaybackState] };
        }
    });
}

/// Picture in picture on the display layer, iOS's only.
#[cfg(target_os = "ios")]
mod pip {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Weak};

    use block2::Block;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, AnyProtocol, Bool, NSObject};
    use objc2::{AllocAnyThread, ClassType, DefinedClass, define_class, msg_send};
    use serde_json::json;

    use super::{CMTime, CMTimeRange, CMVideoDimensions, Clock, MainObject, class};
    use crate::mpv::Mpv;
    use crate::player::Emit;

    /// What the picture-in-picture delegate acts on.
    pub(crate) struct PipParts {
        /// Weakly: the controller can keep its delegate after the player
        /// goes, and libmpv must still be destroyed.
        mpv: Weak<Mpv>,
        emit: Emit,
        clock: Arc<Clock>,
        active: Arc<AtomicBool>,
        /// Called when the window starts or ends.
        changed: Box<dyn Fn()>,
    }

    define_class!(
        /// The delegate and playback delegate of picture in picture on the
        /// display layer (`AVPictureInPictureControllerDelegate`,
        /// `AVPictureInPictureSampleBufferPlaybackDelegate`), as
        /// PlayerLayer.swift's.
        #[unsafe(super(NSObject))]
        #[name = "LumtubPipDelegate"]
        #[ivars = PipParts]
        struct PipDelegate;

        impl PipDelegate {
            #[unsafe(method(pictureInPictureController:setPlaying:))]
            fn set_playing(&self, _controller: &AnyObject, playing: Bool) {
                let parts = self.ivars();
                if let Some(mpv) = parts.mpv.upgrade() {
                    mpv.set_property("pause", if playing.as_bool() { "no" } else { "yes" });
                }
                parts.clock.set(None, None, Some(playing.as_bool()));
            }

            #[unsafe(method(pictureInPictureControllerTimeRangeForPlayback:))]
            fn time_range(&self, _controller: &AnyObject) -> CMTimeRange {
                let (_, duration, _) = self.ivars().clock.now();
                if duration > 0.0 {
                    CMTimeRange {
                        start: CMTime::from_seconds(0.0),
                        duration: CMTime::from_seconds(duration),
                    }
                } else {
                    CMTimeRange {
                        start: CMTime::infinity(false),
                        duration: CMTime::infinity(true),
                    }
                }
            }

            #[unsafe(method(pictureInPictureControllerIsPlaybackPaused:))]
            fn is_paused(&self, _controller: &AnyObject) -> Bool {
                Bool::new(!self.ivars().clock.now().2)
            }

            #[unsafe(method(pictureInPictureController:didTransitionToRenderSize:))]
            fn render_size(&self, _controller: &AnyObject, _size: CMVideoDimensions) {}

            #[unsafe(method(pictureInPictureController:skipByInterval:completionHandler:))]
            fn skip(&self, _controller: &AnyObject, interval: CMTime, done: &Block<dyn Fn()>) {
                let seconds = interval.seconds();
                if seconds != 0.0
                    && let Some(mpv) = self.ivars().mpv.upgrade()
                {
                    crate::reconnect::seek_by(&mpv, &*self.ivars().emit, seconds);
                }
                done.call(());
            }

            #[unsafe(method(pictureInPictureControllerDidStartPictureInPicture:))]
            fn did_start(&self, _controller: &AnyObject) {
                self.ivars().active.store(true, Ordering::SeqCst);
                (self.ivars().changed)();
                (self.ivars().emit)("pip", json!({"on": true}));
            }

            #[unsafe(method(pictureInPictureController:failedToStartPictureInPictureWithError:))]
            fn failed(&self, _controller: &AnyObject, _error: Option<&AnyObject>) {
                crate::app_info!("player: picture in picture did not start");
                self.ivars().active.store(false, Ordering::SeqCst);
                (self.ivars().changed)();
                (self.ivars().emit)("pip", json!({"on": false}));
            }

            #[unsafe(method(pictureInPictureControllerDidStopPictureInPicture:))]
            fn did_stop(&self, _controller: &AnyObject) {
                self.ivars().active.store(false, Ordering::SeqCst);
                (self.ivars().changed)();
                (self.ivars().emit)("pip", json!({"on": false}));
            }

            #[unsafe(method(pictureInPictureController:restoreUserInterfaceForPictureInPictureStopWithCompletionHandler:))]
            fn restore(&self, _controller: &AnyObject, done: &Block<dyn Fn(Bool)>) {
                done.call((Bool::YES,));
            }
        }
    );

    /// Picture in picture on the player's display layer.
    pub(crate) struct Pip {
        controller: Retained<AnyObject>,
        _delegate: Retained<PipDelegate>,
        /// Whether the window shows now.
        pub(crate) active: Arc<AtomicBool>,
        /// Counts the times the window was asked to open or to close on
        /// the app's return: a closing asked again goes on only while it
        /// is the newest.
        asked: Arc<AtomicU64>,
    }

    /// The window as what watches the app come back sees it: whether it
    /// shows, and its closing. Messaged on the main thread only.
    #[derive(Clone)]
    pub(crate) struct PipWindow {
        controller: Arc<MainObject>,
        pub(crate) active: Arc<AtomicBool>,
        asked: Arc<AtomicU64>,
    }

    impl PipWindow {
        /// A new asking, which ends every closing still asked again; its
        /// number.
        pub(crate) fn ask(&self) -> u64 {
            self.asked.fetch_add(1, Ordering::SeqCst) + 1
        }

        /// Whether [asking] is still the newest.
        pub(crate) fn newest(&self, asking: u64) -> bool {
            self.asked.load(Ordering::SeqCst) == asking
        }

        /// Closes the window. Main thread.
        pub(crate) fn stop(&self) {
            // SAFETY: AVPictureInPictureController's documented API.
            let _: () = unsafe { msg_send![&self.controller.0, stopPictureInPicture] };
        }
    }

    impl Pip {
        /// Picture in picture for [layer] (an AVSampleBufferDisplayLayer);
        /// none where this device has none. Main thread.
        pub(crate) fn new(
            layer: &AnyObject,
            mpv: Arc<Mpv>,
            emit: Emit,
            clock: Arc<Clock>,
            active: Arc<AtomicBool>,
            changed: Box<dyn Fn()>,
        ) -> Option<Pip> {
            let controller_class = class(c"AVPictureInPictureController")?;
            let source_class = class(c"AVPictureInPictureControllerContentSource")?;
            // SAFETY: AVPictureInPictureController's documented API.
            let supported: Bool =
                unsafe { msg_send![controller_class, isPictureInPictureSupported] };
            if !supported.as_bool() {
                return None;
            }
            conform();
            let delegate = PipDelegate::alloc().set_ivars(PipParts {
                mpv: Arc::downgrade(&mpv),
                emit,
                clock: Arc::clone(&clock),
                active: Arc::clone(&active),
                changed,
            });
            // SAFETY: NSObject's initializer.
            let delegate: Retained<PipDelegate> = unsafe { msg_send![super(delegate), init] };
            // SAFETY: the documented initializers (iOS 15); the source keeps the
            // layer, and the delegates are kept by this struct for as long as
            // the controller lives.
            let controller: Option<Retained<AnyObject>> = unsafe {
                let source: Retained<AnyObject> = msg_send![
                    msg_send![source_class, alloc],
                    initWithSampleBufferDisplayLayer: layer,
                    playbackDelegate: &*delegate
                ];
                msg_send![msg_send![controller_class, alloc], initWithContentSource: &*source]
            };
            let controller = controller?;
            // SAFETY: AVPictureInPictureController's documented setters.
            unsafe {
                let _: () = msg_send![&controller, setDelegate: &*delegate];
                let _: () = msg_send![&controller, setRequiresLinearPlayback: Bool::NO];
            }
            *clock.pip.lock().expect("lock poisoned by a panic") =
                Some(MainObject(controller.clone()));
            Some(Pip {
                controller,
                _delegate: delegate,
                asked: Arc::default(),
                active,
            })
        }

        /// Whether going to the Home Screen while the video plays opens
        /// picture in picture.
        pub(crate) fn auto(&self, on: bool) {
            // SAFETY: AVPictureInPictureController's documented setter (iOS 14.2).
            let _: () = unsafe {
                msg_send![&self.controller, setCanStartPictureInPictureAutomaticallyFromInline: Bool::new(on)]
            };
        }

        /// The window, for what watches the app come back.
        pub(crate) fn window(&self) -> PipWindow {
            PipWindow {
                controller: Arc::new(MainObject(self.controller.clone())),
                active: Arc::clone(&self.active),
                asked: Arc::clone(&self.asked),
            }
        }

        /// Starts picture in picture; false when it cannot start now.
        pub(crate) fn start(&self) -> bool {
            // Asked for now: a closing still asked again from a return ends.
            self.asked.fetch_add(1, Ordering::SeqCst);
            // SAFETY: AVPictureInPictureController's documented API.
            let possible: Bool = unsafe { msg_send![&self.controller, isPictureInPicturePossible] };
            if possible.as_bool() {
                // SAFETY: as above.
                let _: () = unsafe { msg_send![&self.controller, startPictureInPicture] };
            }
            possible.as_bool()
        }

        pub(crate) fn stop(&self) {
            // SAFETY: AVPictureInPictureController's documented API.
            let _: () = unsafe { msg_send![&self.controller, stopPictureInPicture] };
        }
    }

    /// Declares the delegate's protocols on its class, which AVKit may ask
    /// for (`conformsToProtocol:`).
    fn conform() {
        static DONE: std::sync::Once = std::sync::Once::new();
        DONE.call_once(|| {
            let cls = PipDelegate::class();
            for name in [
                c"AVPictureInPictureControllerDelegate",
                c"AVPictureInPictureSampleBufferPlaybackDelegate",
            ] {
                if let Some(protocol) = AnyProtocol::get(name) {
                    // SAFETY: adds a protocol whose methods the class has, before
                    // any instance of it is made.
                    unsafe {
                        objc2::ffi::class_addProtocol(std::ptr::from_ref(cls).cast_mut(), protocol)
                    };
                }
            }
        });
    }
}

/// A `CGColorRef`, as messages take it.
#[repr(transparent)]
pub(crate) struct ColorRef(*mut c_void);

// SAFETY: a pointer to CoreGraphics' opaque `struct CGColor`.
unsafe impl Encode for ColorRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorCreateSRGB(red: f64, green: f64, blue: f64, alpha: f64) -> *mut c_void;
    fn CGColorRelease(color: *mut c_void);
}

/// White: no warm light.
pub(crate) const NO_WARMTH: u32 = 0x00ff_ffff;
/// Sets [layer]'s background to the sRGB colour [rgb] (0xRRGGBB).
pub(crate) fn set_background(layer: &AnyObject, rgb: u32) {
    let channel = |shift: u32| f64::from((rgb >> shift) & 0xff) / 255.0;
    // SAFETY: CoreGraphics makes a colour the layer retains; this reference
    // is released once it is set.
    unsafe {
        let color = CGColorCreateSRGB(channel(16), channel(8), channel(0), 1.0);
        if color.is_null() {
            return;
        }
        let _: () = msg_send![layer, setBackgroundColor: ColorRef(color)];
        CGColorRelease(color);
    }
}

/// The warm light's colour now (0xRRGGBB): white when it is off.
pub(crate) fn warm_now() -> u32 {
    let warmth = crate::warm::warmth();
    if warmth <= 0.001 {
        return NO_WARMTH;
    }
    let lamp = crate::warm::tint(warmth);
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    channel(lamp.r) << 16 | channel(lamp.g) << 8 | channel(lamp.b)
}
