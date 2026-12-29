//! The player's statistics over the picture (lib/ui/player_stats.dart): the
//! mpv properties standalone mpv's stats page (key i) shows, read off the
//! UI thread once a second while they are open, so the two compare
//! directly. Formatting and labels are the page's.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lumtub_player::dynamic_range::{self, Way};
use serde_json::{Value as JsonValue, json};

use crate::mpv::Mpv;
use crate::player::Emit;
use crate::system_access::power_saving;

/// The longest name read (a codec, a decoder, a colour space).
const MAX_NAME: usize = 256;

/// Reads the statistics on a thread of their own and emits them as a
/// `stats` event; a read still running is not started again, as a busy
/// player answers slowly.
pub(crate) fn read(mpv: &Arc<Mpv>, emit: &Emit, reading: &Arc<AtomicBool>) {
    if reading.swap(true, Ordering::SeqCst) {
        return;
    }
    let (mpv, emit, done) = (Arc::clone(mpv), Arc::clone(emit), Arc::clone(reading));
    let spawned = std::thread::Builder::new()
        .name("player stats".into())
        .spawn(move || {
            emit("stats", figures(&mpv));
            done.store(false, Ordering::SeqCst);
        });
    if spawned.is_err() {
        reading.store(false, Ordering::SeqCst);
    }
}

fn screen_kinds() -> Option<Vec<&'static str>> {
    #[cfg(target_os = "android")]
    {
        let kinds = crate::android_output::hdr_kinds();
        let named = [(kinds.pq, "HDR10"), (kinds.hlg, "HLG")];
        Some(named.iter().filter(|k| k.0).map(|k| k.1).collect())
    }
    #[cfg(not(target_os = "android"))]
    None
}

/// Whether the picture goes out on an HDR surface of its own.
fn hdr_surface() -> bool {
    #[cfg(target_os = "linux")]
    return crate::linux_hdr::shown();
    #[cfg(not(target_os = "linux"))]
    false
}

/// The screen's own rate, where mpv is not told it (Android's embedded
/// outputs).
fn screen_fps() -> Option<f64> {
    #[cfg(target_os = "android")]
    return crate::android_output::refresh_rate();
    #[cfg(not(target_os = "android"))]
    None
}

/// The way the picture takes to the screen here, with the screen as it is
/// now: read again every few seconds while the statistics show.
fn way<'a>(target: Option<&'a str>, output: Option<&str>) -> Way<'a> {
    let screen = crate::screen_hdr::screen();
    if cfg!(target_os = "ios") {
        Way::PhoneLayer {
            headroom: screen.headroom,
            now: screen.now,
        }
    } else if cfg!(target_os = "macos") {
        Way::MacLayer {
            headroom: screen.headroom,
            now: screen.now,
        }
    } else if cfg!(windows) {
        Way::Swapchain {
            headroom: screen.headroom,
            target,
        }
    } else if output == Some("mediacodec_embed") {
        Way::Decoder { now: screen.now }
    } else if hdr_surface() {
        Way::Subsurface {
            headroom: screen.headroom,
        }
    } else {
        Way::ToneMapped
    }
}

/// The figures, each null while mpv has none (before the first frame, or
/// for audio only).
fn figures(mpv: &Mpv) -> JsonValue {
    let name = |key: &str| mpv.string(key, MAX_NAME).filter(|s| !s.trim().is_empty());
    let number = |key: &str| mpv.double(key).filter(|n| n.is_finite());
    // Newer libmpv has no video-codec; the others name it instead.
    let codec = ["video-codec", "video-format", "current-tracks/video/codec"]
        .iter()
        .find_map(|key| name(key));
    let transfer = name("video-params/gamma");
    let target = name("video-target-params/gamma");
    let way = way(target.as_deref(), name("current-vo").as_deref());
    let gamma = transfer.as_deref();
    json!({
        "codec": codec,
        "width": number("video-params/w"),
        "height": number("video-params/h"),
        "transfer": transfer,
        "primaries": name("video-params/primaries"),
        // What is seen of it: "sdr", "hdr", "mapped" or "unknown".
        "range": gamma.map(|t| dynamic_range::output(t, way).name()),
        // The way it takes: "standard", "layer", "swapchain",
        // "subsurface", "decoder" or "mapped".
        "path": gamma.map(|t| dynamic_range::path(t, way)),
        // Whether the screen shows HDR, null where the system does not say.
        "screenHdr": dynamic_range::screen_shows_hdr(way),
        // Android names the kinds of HDR its screen shows, none for a
        // standard one.
        "screenKinds": screen_kinds(),
        // Whether the phone saves power, which turns its screen's HDR off.
        "savingPower": power_saving(),
        "hwdec": name("hwdec-current"),
        "pixelFormat": name("video-out-params/pixelformat"),
        "fps": number("estimated-vf-fps"),
        "sourceFps": number("container-fps"),
        "dropped": number("frame-drop-count"),
        "decoderDropped": number("decoder-frame-drop-count"),
        "delayed": number("vo-delayed-frame-count"),
        "avsync": number("avsync"),
        "displayFps": number("display-fps").or_else(screen_fps),
        "videoBitrate": number("video-bitrate"),
        "audioBitrate": number("audio-bitrate"),
        "audioCodec": name("audio-codec-name"),
        "cache": number("demuxer-cache-duration"),
        "speed": number("cache-speed"),
    })
}
