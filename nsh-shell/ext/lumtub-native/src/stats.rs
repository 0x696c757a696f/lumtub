//! The player's statistics over the picture (lib/ui/player_stats.dart): the
//! mpv properties standalone mpv's stats page (key i) shows, read off the
//! UI thread once a second while they are open, so the two compare
//! directly. Formatting and labels are the page's.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value as JsonValue, json};

use crate::mpv::Mpv;
use crate::player::Emit;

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

/// The figures, each null while mpv has none (before the first frame, or
/// for audio only).
fn figures(mpv: &Mpv) -> JsonValue {
    let name = |key: &str| mpv.string(key, MAX_NAME).filter(|s| !s.trim().is_empty());
    let number = |key: &str| mpv.double(key).filter(|n| n.is_finite());
    // Newer libmpv has no video-codec; the others name it instead.
    let codec = ["video-codec", "video-format", "current-tracks/video/codec"]
        .iter()
        .find_map(|key| name(key));
    json!({
        "codec": codec,
        "width": number("video-params/w"),
        "height": number("video-params/h"),
        "transfer": name("video-params/gamma"),
        "primaries": name("video-params/primaries"),
        // What the renderer draws for the screen (gpu-next): a PQ or HLG
        // target shows HDR as HDR, anything else maps it to standard range.
        "target": name("video-target-params/gamma"),
        "hwdec": name("hwdec-current"),
        "fps": number("estimated-vf-fps"),
        "sourceFps": number("container-fps"),
        "dropped": number("frame-drop-count"),
        "decoderDropped": number("decoder-frame-drop-count"),
        "delayed": number("vo-delayed-frame-count"),
        "avsync": number("avsync"),
        "displayFps": number("display-fps"),
        "videoBitrate": number("video-bitrate"),
        "audioBitrate": number("audio-bitrate"),
        "audioCodec": name("audio-codec-name"),
        "cache": number("demuxer-cache-duration"),
        "speed": number("cache-speed"),
    })
}
