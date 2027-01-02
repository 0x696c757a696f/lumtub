//! The libmpv options that follow from the device and the playback
//! strategy (lib/player_option_applicator.dart), the decoder padding crop
//! (lib/decoder_status.dart) and when the screen is kept on
//! (lib/ui/awake_while_playing.dart).

/// How much of a stream libmpv's curl asks for at a time: YouTube cuts a
/// download that sits unread, and a piece this small is sent in full before
/// reading pauses.
pub const CURL_REQUEST_SIZE: &str = "1MiB";

/// The codecs libmpv may decode in hardware (`defaultHwdecCodecs`).
pub const HWDEC_CODECS: &str = "h264,vc1,hevc,vp8,vp9,av1,prores,ffv1";

/// How far ahead libmpv reads and how much of what was played it keeps, for
/// the chosen [seconds] and [mib]. [light] is low resource use first; [background] a
/// phone or tablet with the app away. Without `demuxer-donate-buffer=no`
/// libmpv lends the back cache whatever the forward one leaves unused. With
/// a full cache it reads on only once half of [seconds] is left
/// (`demuxer-hysteresis-secs`): in between the network, its radio and the
/// thread that reads rest, where they would work all the time for a little.
pub fn cache_options(
    seconds: u32,
    mib: u32,
    light: bool,
    background: bool,
) -> [(&'static str, String); 5] {
    let seconds = if light || background {
        seconds.min(30)
    } else {
        seconds
    };
    let ahead = if background {
        mib.min(24)
    } else if light {
        mib.min(64)
    } else {
        mib
    };
    let back = if background {
        4
    } else if light {
        16
    } else {
        (mib / 4).clamp(16, 50)
    };
    [
        ("cache-secs", seconds.to_string()),
        ("demuxer-max-bytes", format!("{ahead}MiB")),
        ("demuxer-max-back-bytes", format!("{back}MiB")),
        ("demuxer-donate-buffer", "no".to_owned()),
        ("demuxer-hysteresis-secs", (seconds / 2).to_string()),
    ]
}

/// The most libass keeps of the text it has drawn, in MiB, for each
/// subtitle (`sub-bitmap-max-size`) and for the danmaku, which libmpv draws
/// as its own text (`osd-bitmap-max-size`): the pieces of the lines, and
/// half as much again of the lines put together; what it drew longest ago
/// leaves first. Left to itself it keeps 128 and 64 MiB for each of them,
/// 576 MiB for two subtitles and the danmaku once enough different lines
/// have passed. A subtitle's line is drawn once and stays for seconds, so
/// its cache can be small; danmaku moves, and each line is drawn again for
/// every part of a pixel it stands at, so it keeps more. [small] is low
/// resource use first or a device with little memory.
pub fn text_cache_options(small: bool) -> [(&'static str, String); 2] {
    let (subtitle, danmaku) = if small { (16, 32) } else { (32, 64) };
    [
        ("sub-bitmap-max-size", subtitle.to_string()),
        ("osd-bitmap-max-size", danmaku.to_string()),
    ]
}

/// Who adds AV1's film grain: where the renderer cannot, `auto` has the CPU
/// do it on every frame, so a phone and low resource use first leave it to the
/// renderer only.
pub fn film_grain(quality: bool, light: bool, phone: bool) -> &'static str {
    if quality || !(light || phone) {
        "auto"
    } else {
        "gpu"
    }
}

/// [HWDEC_CODECS] without those in [software], which the graphics card says
/// it cannot decode: they would first fail in hardware, then open again.
pub fn hwdec_codecs(software: &[&str]) -> String {
    HWDEC_CODECS
        .split(',')
        .filter(|codec| !software.contains(codec))
        .collect::<Vec<_>>()
        .join(",")
}

/// How many frames FFmpeg decodes at once on the graphics card, for the
/// decoders [hwdec] names; none keeps libmpv's 4. Each holds a picture of
/// its own, 12 MB at 4K and 25 MB in 10 bit, and gains nothing where only
/// one may work at a time ([apart]: Direct3D 11, VideoToolbox; FFmpeg's
/// `HWACCEL_CAP_ASYNC_SAFE` names the others, VA-API and Vulkan).
pub fn hwdec_threads(hwdec: &str, apart: bool) -> Option<&'static str> {
    (apart && !hwdec.starts_with("vulkan")).then_some("1")
}

/// Where the PipeWire server's socket would be, from the environment
/// variables [var] reads; none when no folder for it is named.
pub fn pipewire_socket(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let remote = var("PIPEWIRE_REMOTE").unwrap_or_else(|| "pipewire-0".to_owned());
    if remote.starts_with('/') {
        return Some(remote);
    }
    var("PIPEWIRE_RUNTIME_DIR")
        .or_else(|| var("XDG_RUNTIME_DIR"))
        .filter(|dir| !dir.is_empty())
        .map(|dir| format!("{dir}/{remote}"))
}

/// The audio outputs for a Linux system with no PipeWire server, where
/// libmpv's PipeWire output can crash starting.
pub const AO_WITHOUT_PIPEWIRE: &str = "pulse,alsa,null";

/// The `video-crop` that keeps a hardware decoder's padding off a picture of
/// [width] x [height]: rows and columns beside the padding are cut where a
/// side is not a multiple of 64, evenly in both directions so the shape
/// stays. With the fast scaling ([fast]) the picture is sampled from the
/// padded frame, so the cut shrinks by the padding's share. Empty for none.
pub fn padding_crop(width: u32, height: u32, hardware: bool, fast: bool) -> String {
    const MARGIN: u64 = 4;
    let (width, height) = (u64::from(width), u64::from(height));
    if !hardware || width <= 64 || height <= 64 || width > 1 << 20 || height > 1 << 20 {
        return String::new();
    }
    let side = |size: u64| {
        if size.is_multiple_of(64) {
            size
        } else if !fast {
            size - MARGIN
        } else {
            let padded = size.div_ceil(16) * 16;
            size * size / padded - if padded == size { MARGIN } else { 0 }
        }
    };
    let (cut_w, cut_h) = (side(width), side(height));
    if cut_w == width && cut_h == height {
        return String::new();
    }
    let (mut w, mut h) = (cut_w, cut_h);
    // Whichever side lost the larger share sets how much both lose.
    if cut_w * height > cut_h * width {
        w = cut_w.min((cut_h * width + height / 2) / height);
    } else {
        h = cut_h.min((cut_w * height + width / 2) / width);
    }
    // A side without padding is cut evenly; a padded one keeps its left or
    // top edge, where the picture starts.
    let x = if cut_w == width { (width - w) / 2 } else { 0 };
    let y = if cut_h == height { (height - h) / 2 } else { 0 };
    format!("{w}x{h}+{x}+{y}")
}

/// Whether the screen stays on in player state [state]: while a picture
/// plays, waiting for data included, not while paused, ended or only the
/// sound plays.
pub fn keeps_awake(state: &str, audio_only: bool) -> bool {
    !audio_only && matches!(state, "playing" | "buffering" | "seeking")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values<const N: usize>(options: [(&str, String); N]) -> Vec<String> {
        options.into_iter().map(|(_, v)| v).collect()
    }

    #[test]
    fn the_cache_shrinks_for_low_resource_use_and_the_background() {
        assert_eq!(
            values(cache_options(60, 100, false, false)),
            ["60", "100MiB", "25MiB", "no", "30"]
        );
        assert_eq!(
            values(cache_options(60, 400, false, false)),
            ["60", "400MiB", "50MiB", "no", "30"]
        );
        assert_eq!(
            values(cache_options(60, 100, true, false)),
            ["30", "64MiB", "16MiB", "no", "15"]
        );
        assert_eq!(
            values(cache_options(60, 100, false, true)),
            ["30", "24MiB", "4MiB", "no", "15"]
        );
    }

    #[test]
    fn the_drawn_text_kept_is_capped_and_smaller_on_a_small_device() {
        assert_eq!(values(text_cache_options(false)), ["32", "64"]);
        assert_eq!(values(text_cache_options(true)), ["16", "32"]);
        assert_eq!(
            text_cache_options(false).map(|(name, _)| name),
            ["sub-bitmap-max-size", "osd-bitmap-max-size"]
        );
    }

    #[test]
    fn film_grain_and_decoders_follow_the_device() {
        assert_eq!(film_grain(false, false, false), "auto");
        assert_eq!(film_grain(false, false, true), "gpu");
        assert_eq!(film_grain(true, false, true), "auto");
        assert_eq!(hwdec_codecs(&["av1"]), "h264,vc1,hevc,vp8,vp9,prores,ffv1");
        assert_eq!(hwdec_codecs(&[]), HWDEC_CODECS);
        assert_eq!(hwdec_threads("auto-safe", true), Some("1"));
        assert_eq!(hwdec_threads("vulkan-copy", true), None);
        assert_eq!(hwdec_threads("auto-safe", false), None);
    }

    #[test]
    fn the_pipewire_socket_is_found_from_the_environment() {
        let env = |name: &str| (name == "XDG_RUNTIME_DIR").then(|| "/run/u".to_owned());
        assert_eq!(pipewire_socket(env).as_deref(), Some("/run/u/pipewire-0"));
        assert_eq!(pipewire_socket(|_| None), None);
    }

    #[test]
    fn only_padded_hardware_frames_are_cropped() {
        assert_eq!(padding_crop(1920, 1080, false, false), "");
        assert_eq!(padding_crop(1280, 768, true, false), "");
        // 1080 rows are padded: 1076 of them, and the width by the same share.
        assert_eq!(padding_crop(1920, 1080, true, false), "1913x1076+3+0");
        assert_eq!(padding_crop(1920, 1080, true, true), "1906x1072+7+0");
    }

    #[test]
    fn the_screen_stays_on_only_while_a_picture_plays() {
        assert!(keeps_awake("playing", false) && keeps_awake("buffering", false));
        for state in ["paused", "ended", "idle", "error", "loading"] {
            assert!(!keeps_awake(state, false), "{state}");
        }
        assert!(!keeps_awake("playing", true));
    }
}
