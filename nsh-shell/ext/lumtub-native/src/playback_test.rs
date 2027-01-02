//! The playback test (lib/app/diagnostics.dart `_sampleCodec`): the same
//! test video played as one codec at up to 1080p for a while, on a libmpv
//! of its own that shows and plays nothing, while the processor, memory
//! and dropped frames are measured. The player on the page is not touched.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lumtub_player::format_policy::Codec;
use lumtub_player::playback_test::Tests;
use nsh_core::prelude::*;

use crate::mpv::{self, Mpv};
use crate::player::{OPTIONS, quoted};
use crate::stream::{self, Addresses};
use crate::youtube::{found, message, on_core};

/// "Big Buck Bunny": long enough to play for the test, with every codec.
const TEST_VIDEO: &str = "aqz-KE-bpKQ";
/// How long the video may take to play its first second.
const START_WITHIN: Duration = Duration::from_secs(40);
/// Settling time before the measuring starts.
const SETTLE: Duration = Duration::from_secs(3);
/// The tallest picture the test plays.
const HEIGHT: u32 = 1080;
/// The longest a property is read, in bytes.
const MAX_NAME: usize = 256;

/// How one codec played in the playback test.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlaybackSample {
    /// `h264`, `vp9` or `av1`.
    pub codec: String,
    /// Why it was not measured, as a message for `trMessage`; empty when it was.
    pub error: String,
    /// The hardware decoder, or `Software`.
    pub decoder: String,
    pub picture: String,
    /// Processor use while it played, as a share of one core.
    pub cpu_percent: Option<f64>,
    pub memory_mb: Option<f64>,
    pub dropped: Option<f64>,
}

/// The runs of the test; only one at a time.
static TESTS: Tests = Tests::new();

/// A run that began: its id and the codec measured first.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PlaybackStart {
    pub id: f64,
    pub codec: String,
}

/// One codec measured, and the one that comes next.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PlaybackStep {
    /// Empty when the run was stopped.
    pub sample: Option<PlaybackSample>,
    /// Empty after the last codec or when the run was stopped.
    pub next: Option<String>,
}

/// Begins a run, or `None` while one is running.
pub(crate) fn start() -> Option<PlaybackStart> {
    let id = TESTS.start()?;
    let (codec, _) = TESTS.current(id)?;
    Some(PlaybackStart {
        id: id as f64,
        codec: codec.label().to_owned(),
    })
}

/// Stops the run [id].
pub(crate) fn cancel(id: f64) {
    TESTS.cancel(id as u64);
}

/// Waits [time] in short slices; false when the run was stopped meanwhile.
fn pause(time: Duration, cancelled: &AtomicBool) -> bool {
    let end = Instant::now() + time;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return false;
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(100)));
    }
}

/// The codec libmpv names [text] (`DecoderStatus.codecKey`).
fn codec_named(text: &str) -> Option<Codec> {
    let text = text.to_lowercase();
    if text.contains("av1") || text.contains("av01") {
        Some(Codec::Av1)
    } else if text.contains("vp9") || text.contains("vp09") {
        Some(Codec::Vp9)
    } else if text.contains("264") || text.contains("avc") {
        Some(Codec::H264)
    } else {
        None
    }
}

/// [hwdec], libmpv's decoder choice, as the one that copies frames back,
/// as a player with no picture to show them on needs.
fn copying(hwdec: &str) -> String {
    match hwdec {
        "no" => "no".to_owned(),
        "auto-safe" => "auto-copy-safe".to_owned(),
        other if other.ends_with("-copy") || other.ends_with("-copy-safe") => other.to_owned(),
        other => format!("{other}-copy"),
    }
}

/// The memory this process holds in megabytes, 0 where it cannot be read.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn resident_mb() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .unwrap_or(0);
    // SAFETY: `sysconf` takes a plain integer and touches no memory.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    (pages * u64::try_from(size).unwrap_or(4096)) >> 20
}

/// The memory this process holds in megabytes, 0 where it cannot be read.
#[cfg(windows)]
pub(crate) fn resident_mb() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: all-zero is a valid `PROCESS_MEMORY_COUNTERS`.
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: the current process pseudo-handle and a counters struct of
    // the size it says, which the call fills.
    let read = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if read == 0 {
        0
    } else {
        counters.WorkingSetSize as u64 >> 20
    }
}

/// The memory only Lumtub uses, in MB: [resident_mb] on Windows counts the
/// graphics driver's and other shared pages too.
#[cfg(windows)]
pub(crate) fn private_mb() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: all-zero is a valid `PROCESS_MEMORY_COUNTERS_EX`.
    let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: the current process pseudo-handle and a counters struct of
    // the size it says, which the call fills; the longer struct starts as
    // the one the call names.
    let read = unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), counters.cb)
    };
    (read != 0).then_some(counters.PrivateUsage as u64 >> 20)
}

#[cfg(not(windows))]
pub(crate) fn private_mb() -> Option<u64> {
    None
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) fn resident_mb() -> u64 {
    // SAFETY: all-zero is a valid `mach_task_basic_info`.
    let mut info: libc::mach_task_basic_info = unsafe { std::mem::zeroed() };
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    // SAFETY: this task's port and a struct of `count` words, which the call
    // fills.
    #[allow(deprecated)]
    let read = unsafe {
        libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            (&raw mut info).cast(),
            &raw mut count,
        )
    };
    if read == libc::KERN_SUCCESS {
        let size = info.resident_size;
        size >> 20
    } else {
        0
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    windows
)))]
pub(crate) fn resident_mb() -> u64 {
    0
}

/// The decoder libmpv uses, or `Software`.
fn decoder(player: &Mpv) -> String {
    player
        .string("hwdec-current", MAX_NAME)
        .map(|d| d.trim().to_owned())
        .filter(|d| !d.is_empty() && d != "no")
        .unwrap_or_else(|| "Software".to_owned())
}

fn drops(player: &Mpv) -> f64 {
    ["decoder-frame-drop-count", "frame-drop-count"]
        .iter()
        .map(|name| player.int64(name).unwrap_or(0) as f64)
        .sum()
}

/// Plays [addresses] on a player of its own and measures it for [seconds].
fn measure(
    codec: Codec,
    addresses: &Addresses,
    seconds: u64,
    cancelled: &AtomicBool,
) -> PlaybackSample {
    let label = codec.label();
    let failed = |error: String| PlaybackSample {
        codec: label.to_owned(),
        error,
        ..PlaybackSample::default()
    };
    let Some(player) = Mpv::new() else {
        return failed(message("No player", &[]));
    };
    let hwdec = crate::playback::settings().hwdec;
    for (name, value) in OPTIONS.iter().map(|(n, v)| (*n, (*v).to_owned())).chain([
        ("hwdec", copying(hwdec)),
        ("vo", "null".to_owned()),
        ("ao", "null".to_owned()),
        ("keep-open", "no".to_owned()),
    ]) {
        player.option(name, &value);
    }
    let mut options = Vec::new();
    if !addresses.user_agent.is_empty() {
        options.push(format!("user-agent={}", quoted(&addresses.user_agent)));
    }
    if let Some(proxy) = &addresses.proxy {
        options.push(format!("http-proxy={}", quoted(proxy)));
    }
    if let Some(audio) = &addresses.audio {
        options.push(format!("audio-files-append={}", quoted(audio)));
    }
    let options = options.join(",");
    let started = player.initialize()
        && (player.command(&["loadfile", &addresses.video, "replace", "-1", &options])
            || player.command(&["loadfile", &addresses.video, "replace", &options]));
    let sample = if started {
        play(&player, codec, seconds, cancelled).unwrap_or_else(failed)
    } else {
        failed(message("Did not start", &[]))
    };
    player.destroy();
    sample
}

fn play(
    player: &Mpv,
    codec: Codec,
    seconds: u64,
    cancelled: &AtomicBool,
) -> Result<PlaybackSample, String> {
    let label = codec.label();
    let stopped = || message("Did not start", &[]);
    let began = Instant::now();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(stopped());
        }
        let event = player.wait(0.25).map(|e| e.event_id);
        if let Some(mpv::EVENT_END_FILE | mpv::EVENT_SHUTDOWN) = event {
            return Err(message("Did not start", &[]));
        }
        let playing = player.double("time-pos").is_some_and(|t| t > 1.0)
            && player.string("pause", 8).as_deref() == Some("no");
        if playing {
            break;
        }
        if began.elapsed() > START_WITHIN {
            return Err(message("Did not start", &[]));
        }
    }
    let actual = ["video-codec", "video-format", "current-tracks/video/codec"]
        .iter()
        .find_map(|name| player.string(name, MAX_NAME))
        .and_then(|name| codec_named(&name));
    if actual != Some(codec) {
        return Err(message(
            "YouTube has no {0} stream of the test video",
            &[label],
        ));
    }
    if !pause(SETTLE, cancelled) {
        return Err(stopped());
    }
    let cpu = lumtub_platform::process_cpu::used_ms();
    let watch = Instant::now();
    let before = drops(player);
    let mut memory = resident_mb();
    for _ in 0..seconds * 2 {
        if !pause(Duration::from_millis(500), cancelled) {
            return Err(stopped());
        }
        memory = memory.max(resident_mb());
    }
    let used = lumtub_platform::process_cpu::used_ms();
    let elapsed = watch.elapsed().as_secs_f64() * 1000.0;
    let size = |name: &str| player.int64(name).unwrap_or(0);
    Ok(PlaybackSample {
        codec: label.to_owned(),
        error: String::new(),
        decoder: decoder(player),
        picture: format!("{}×{}", size("video-params/w"), size("video-params/h")),
        cpu_percent: Some(used.saturating_sub(cpu) as f64 / elapsed * 100.0),
        memory_mb: Some(memory as f64),
        dropped: Some(drops(player) - before),
    })
}

/// Plays the test video as [codec] for [seconds] and measures it.
async fn sample(codec: Codec, seconds: u64, cancelled: Arc<AtomicBool>) -> PlaybackSample {
    let failed = |error: String| PlaybackSample {
        codec: codec.label().to_owned(),
        error,
        ..PlaybackSample::default()
    };
    let displays = crate::displays::sizes();
    let mut settings = stream::settings(&displays, HEIGHT);
    settings.disabled = [Codec::Av1, Codec::Vp9, Codec::H264, Codec::Vp8]
        .into_iter()
        .filter(|c| *c != codec)
        .collect();
    // Stopping drops the lookup, which ends the process it started.
    let flag = Arc::clone(&cancelled);
    let stopped = async move {
        while !flag.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let resolved = on_core(async {
        tokio::select! {
            found = found(TEST_VIDEO.to_owned(), settings, false, crate::reconnect::Ask::Quick) => found.map(Some),
            () = stopped => Ok(None),
        }
    })
    .await;
    let addresses = match resolved {
        Ok(Some((_, addresses))) => addresses,
        Ok(None) => return failed(message("Did not start", &[])),
        Err(error) => return failed(error),
    };
    let flag = Arc::clone(&cancelled);
    lumtub_net::http::runtime()
        .spawn_blocking(move || measure(codec, &addresses, seconds, &flag))
        .await
        .unwrap_or_else(|_| failed(message("Did not start", &[])))
}

/// Measures the codec the run [id] is at, for [seconds].
pub(crate) async fn step(id: f64, seconds: u64) -> PlaybackStep {
    let id = id as u64;
    let Some((codec, cancelled)) = TESTS.current(id) else {
        return PlaybackStep::default();
    };
    let measured = sample(codec, seconds, Arc::clone(&cancelled)).await;
    if cancelled.load(Ordering::Relaxed) {
        return PlaybackStep::default();
    }
    PlaybackStep {
        sample: Some(measured),
        next: TESTS.advance(id).map(|codec| codec.label().to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libmpv_names_the_codec_played() {
        assert_eq!(codec_named("h264"), Some(Codec::H264));
        assert_eq!(codec_named("H.264 / AVC"), Some(Codec::H264));
        assert_eq!(codec_named("vp9"), Some(Codec::Vp9));
        assert_eq!(codec_named("av01"), Some(Codec::Av1));
        assert_eq!(codec_named("mpeg2"), None);
    }

    #[test]
    fn a_player_with_no_picture_copies_frames_back() {
        assert_eq!(copying("no"), "no");
        assert_eq!(copying("auto-safe"), "auto-copy-safe");
        assert_eq!(copying("d3d11va"), "d3d11va-copy");
        assert_eq!(copying("auto-copy"), "auto-copy");
    }

    #[test]
    fn a_cancelled_pause_ends_at_once() {
        let cancelled = AtomicBool::new(true);
        assert!(!pause(Duration::from_secs(60), &cancelled));
    }
}
