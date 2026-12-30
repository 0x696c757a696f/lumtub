//! The picture and sound settings libmpv starts with, as the Flutter app's
//! (lib/player_settings.dart, lib/player_option_applicator.dart): the
//! hardware decoder, scaling, debanding, frame interpolation, video sync,
//! volume normalization and boost, and how far ahead it reads. They take effect on the next
//! video.

use nsh_core::prelude::*;
use std::sync::{OnceLock, RwLock};

/// The scaling kinds offered, the first the default (`_scaleModes`).
pub(crate) const SCALES: [&str; 4] = ["spline36", "bilinear", "lanczos", "ewa_lanczossharp"];

/// The normalization presets as mpv `--af` filters, none first
/// (`audioFilterPresets`).
pub(crate) const FILTERS: [&str; 3] = [
    "",
    "dynaudnorm=g=5:f=250:r=0.9:p=0.5",
    "loudnorm=I=-16:LRA=11:TP=-1.5",
];

/// mpv's `--hwdec` decoders offered on this system (`hwdecChoicesFor`),
/// software decoding first and the default second. A zero-copy decoder is
/// listed only where mpv can hand its frames to the renderer in use
/// (mpv's `ra_hwdec_drivers`): on Windows that is Direct3D 11, which only
/// D3D11VA and DXVA2 frames reach (D3D12, AMF, Quick Sync have no interop,
/// CUDA and Vulkan need desktop OpenGL or a Vulkan renderer),
/// and the libmpv has no CUDA `cuvid` decoders anywhere; mpv would skip
/// the decoder and decode in software.
#[cfg(windows)]
pub(crate) const DECODERS: &[&str] = &[
    "no",
    "auto-safe",
    "auto",
    "auto-copy",
    "d3d12va-copy",
    "d3d11va",
    "d3d11va-copy",
    "dxva2",
    "dxva2-copy",
    "nvdec-copy",
    "vulkan-copy",
    "amf-copy",
    "qsv-copy",
];
#[cfg(target_os = "macos")]
pub(crate) const DECODERS: &[&str] = &[
    "no",
    "auto-safe",
    "auto",
    "auto-copy",
    "videotoolbox",
    "videotoolbox-copy",
];
#[cfg(target_os = "android")]
pub(crate) const DECODERS: &[&str] = &["no", "auto-safe", "auto", "mediacodec", "mediacodec-copy"];
#[cfg(target_os = "ios")]
pub(crate) const DECODERS: &[&str] = &["no", "auto-safe", "videotoolbox", "videotoolbox-copy"];
#[cfg(not(any(windows, target_os = "macos", target_os = "android", target_os = "ios")))]
pub(crate) const DECODERS: &[&str] = &[
    "no",
    "auto-safe",
    "auto",
    "auto-copy",
    "vaapi",
    "vaapi-copy",
    "nvdec",
    "nvdec-copy",
    "vulkan-copy",
];

/// The decoders only one maker's graphics have.
fn maker_only(decoder: &str) -> Option<&'static str> {
    match decoder {
        "nvdec" | "nvdec-copy" => Some("nvidia"),
        "amf-copy" => Some("amd"),
        "qsv-copy" => Some("intel"),
        _ => None,
    }
}

/// Who made the graphics [adapter]: from its PCI vendor id on Windows
/// ("Name (10de:2484) driver"), from its name elsewhere; none when unknown.
fn maker_of(adapter: &str) -> Option<&'static str> {
    let text = adapter.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["(10de:", "nvidia", "nvdec"]) {
        Some("nvidia")
    } else if has(&["(1002:", "(1022:", "amd", "radeon"]) {
        Some("amd")
    } else if has(&["(8086:", "intel"]) {
        Some("intel")
    } else {
        None
    }
}

/// The [DECODERS] this graphics [adapter] can use: every one when its
/// maker is not known, else without the other makers' own.
pub(crate) fn offered(adapter: &str) -> Vec<&'static str> {
    let maker = maker_of(adapter);
    DECODERS
        .iter()
        .copied()
        .filter(|d| maker.is_none() || maker_only(d).is_none_or(|only| Some(only) == maker))
        .collect()
}

/// mpv's `--video-sync` modes (`VideoSync`), the default first.
pub(crate) const SYNCS: [&str; 9] = [
    "audio",
    "display-resample",
    "display-resample-vdrop",
    "display-resample-desync",
    "display-tempo",
    "display-vdrop",
    "display-adrop",
    "display-desync",
    "desync",
];
/// The loudest volume offered, in percent (`_volumeMaxes`).
pub(crate) const VOLUME_MAXES: [u32; 4] = [100, 130, 150, 200];
/// How far ahead mpv may read: seconds, and MiB of memory.
const CACHE_SECONDS: std::ops::RangeInclusive<u32> = 1..=600;
const CACHE_MIB: std::ops::RangeInclusive<u32> = 16..=1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
    /// The decoder tried first.
    pub(crate) hwdec: &'static str,
    /// The decoders tried after it, in order; an empty one ends them.
    hwdec_then: [&'static str; DECODERS_AFTER],
    pub(crate) interpolation: bool,
    pub(crate) sync: &'static str,
    pub(crate) volume_max: u32,
    pub(crate) cache_seconds: u32,
    pub(crate) cache_mib: u32,
    pub(crate) scale: &'static str,
    pub(crate) deband: bool,
    pub(crate) filter: &'static str,
    /// Picture enhancement (`upscale::TIERS`).
    pub(crate) upscaling: &'static str,
    /// mpv's `--cache` ([CACHE_MODES]).
    pub(crate) cache: &'static str,
}

/// The most decoders tried after the first.
const DECODERS_AFTER: usize = 7;
/// The buffering modes (`_cacheModes`), automatic first.
const CACHE_MODES: [&str; 3] = ["auto", "yes", "no"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            hwdec: DECODERS[1],
            hwdec_then: [""; DECODERS_AFTER],
            interpolation: false,
            sync: SYNCS[0],
            volume_max: VOLUME_MAXES[0],
            cache_seconds: 60,
            cache_mib: if lumtub_platform::memory::low() {
                32
            } else if cfg!(any(target_os = "android", target_os = "ios")) {
                64
            } else {
                100
            },
            scale: SCALES[0],
            deband: false,
            filter: FILTERS[0],
            upscaling: crate::upscale::TIERS[0],
            cache: CACHE_MODES[0],
        }
    }
}

/// The decoders `list` names, with commas between them: the first and
/// those after it. None when one is not offered or named twice, when they
/// are too many, or when "no" stands among others.
fn ordered(list: &str) -> Option<(&'static str, [&'static str; DECODERS_AFTER])> {
    let mut names = list.split(',');
    let name = names.next()?;
    let first = DECODERS.iter().copied().find(|d| *d == name)?;
    let mut then = [""; DECODERS_AFTER];
    for (place, name) in names.enumerate() {
        let found = DECODERS.iter().copied().find(|d| *d == name)?;
        let twice = found == first || then[..place.min(DECODERS_AFTER)].contains(&found);
        if first == "no" || found == "no" || twice {
            return None;
        }
        *then.get_mut(place)? = found;
    }
    Some((first, then))
}

impl Settings {
    /// mpv's `--hwdec`: the decoders in the order they are tried.
    pub(crate) fn decoders(&self) -> String {
        let after = self.hwdec_then.iter().take_while(|d| !d.is_empty());
        std::iter::once(&self.hwdec)
            .chain(after)
            .copied()
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The settings named, or none when one is not offered.
    #[cfg(test)]
    fn of(hwdec: &str, scale: &str, deband: bool, filter: &str) -> Option<Self> {
        Self::default().with_main(hwdec, scale, deband, filter)
    }

    /// These settings with decoder [hwdec], [scale], [deband] and
    /// normalization [filter]; none when one is not offered.
    fn with_main(self, hwdec: &str, scale: &str, deband: bool, filter: &str) -> Option<Self> {
        let (first, then) = ordered(hwdec)?;
        Some(Self {
            hwdec: first,
            hwdec_then: then,
            scale: SCALES.into_iter().find(|s| *s == scale)?,
            deband,
            filter: FILTERS.into_iter().find(|f| *f == filter)?,
            ..self
        })
    }

    /// These settings with [interpolation], video [sync], the loudest
    /// volume [volume_max] and reading [cache_seconds] and [cache_mib]
    /// ahead; none when one is not offered.
    fn with_more(
        self,
        interpolation: bool,
        sync: &str,
        volume_max: u32,
        cache_seconds: u32,
        cache_mib: u32,
    ) -> Option<Self> {
        Some(Self {
            interpolation,
            sync: SYNCS.into_iter().find(|s| *s == sync)?,
            volume_max: VOLUME_MAXES.into_iter().find(|v| *v == volume_max)?,
            cache_seconds: Some(cache_seconds).filter(|s| CACHE_SECONDS.contains(s))?,
            cache_mib: Some(cache_mib).filter(|m| CACHE_MIB.contains(m))?,
            ..self
        })
    }

    /// The mpv options for them.
    #[cfg_attr(
        not(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "ios",
            target_os = "macos"
        )),
        allow(dead_code)
    )]
    pub(crate) fn options(&self) -> Vec<(&'static str, String)> {
        // Interpolation works only when video is timed to the display.
        let sync = if self.interpolation && self.sync == SYNCS[0] {
            SYNCS[1]
        } else {
            self.sync
        };
        vec![
            ("hwdec", self.decoders()),
            ("scale", self.scale.into()),
            ("deband", if self.deband { "yes" } else { "no" }.into()),
            ("af", self.filter.into()),
            (
                "interpolation",
                if self.interpolation { "yes" } else { "no" }.into(),
            ),
            ("video-sync", sync.into()),
            ("volume-max", self.volume_max.to_string()),
            ("cache", self.cache.into()),
            ("cache-secs", self.cache_seconds.to_string()),
            ("demuxer-max-bytes", format!("{}MiB", self.cache_mib)),
        ]
    }

    /// Whether the scaling may be lightened when frames draw slowly: not
    /// when the person chose a kind of scaling or debanding themselves
    /// (lib/app/picture_health.dart).
    #[cfg_attr(
        not(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "ios",
            target_os = "macos"
        )),
        allow(dead_code)
    )]
    pub(crate) fn lightenable(&self) -> bool {
        self.scale == SCALES[0] && !self.deband && !self.interpolation
    }
}

fn kept() -> &'static RwLock<Settings> {
    static KEPT: OnceLock<RwLock<Settings>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Settings::default()))
}

/// The settings now.
#[cfg_attr(
    not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "ios",
        target_os = "macos"
    )),
    allow(dead_code)
)]
pub(crate) fn settings() -> Settings {
    *kept().read().expect("lock poisoned by a panic")
}

/// One option a player starts with ([Playback::options]).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct MpvOption {
    pub name: String,
    pub value: String,
    /// One of the custom lines.
    pub custom: bool,
}

/// Playback settings handed over from the settings page.
#[module]
pub struct Playback;

#[module]
impl Playback {
    /// The interface took a player's progress.
    pub fn seen() {
        crate::player::progress_taken();
    }

    /// Silences what plays at once, before it is closed or the app ends.
    pub fn hush() {
        crate::player::hush_all();
    }

    /// Uses decoder [hwdec], [scale], [deband] and normalization [filter]
    /// from the next video on; false, and nothing changed, when one is not
    /// offered.
    pub fn set(hwdec: String, scale: String, deband: bool, filter: String) -> bool {
        let mut kept = kept().write().expect("lock poisoned by a panic");
        let Some(settings) = kept.with_main(&hwdec, &scale, deband, &filter) else {
            return false;
        };
        *kept = settings;
        true
    }

    /// The decoders to offer for this system's graphics card (every one
    /// until the card is known), as `hwdecChoicesFor` with an adapter.
    pub fn decoders() -> Vec<String> {
        let adapter = crate::formats::adapter().unwrap_or_default();
        offered(&adapter).into_iter().map(str::to_owned).collect()
    }

    /// The options a player starts with now, each once with the value that
    /// wins.
    pub fn options() -> Vec<MpvOption> {
        let tuning = crate::tuning::tuning();
        let custom = tuning.custom_names();
        let mut out: Vec<MpvOption> = Vec::new();
        let all = settings()
            .options()
            .into_iter()
            .map(|(n, v)| (n.to_owned(), v))
            .chain([(
                "hwdec-codecs".to_owned(),
                lumtub_player::engine::HWDEC_CODECS.to_owned(),
            )])
            .chain(tuning.options());
        for (name, value) in all {
            out.retain(|o| o.name != name);
            let custom = custom.contains(&name);
            out.push(MpvOption {
                name,
                value,
                custom,
            });
        }
        out
    }

    /// Buffers as [mode] says (`auto`, `yes`, `no`: mpv's `--cache`) from
    /// the next video on; false, and nothing changed, for another.
    pub fn set_cache_mode(mode: String) -> bool {
        let Some(mode) = CACHE_MODES.iter().copied().find(|m| *m == mode) else {
            return false;
        };
        kept().write().expect("lock poisoned by a panic").cache = mode;
        true
    }

    /// Uses picture enhancement [tier] (`off`, `light`, `strong`, `anime`) from the
    /// next video on; false, and nothing changed, when it is not offered.
    pub fn set_upscaling(tier: String) -> bool {
        let Some(tier) = crate::upscale::TIERS.iter().copied().find(|t| *t == tier) else {
            return false;
        };
        kept().write().expect("lock poisoned by a panic").upscaling = tier;
        true
    }

    /// Uses [interpolation], video [sync] (mpv's `--video-sync`), the
    /// loudest volume [volume_max] in percent and reading [cache_seconds]
    /// and [cache_mib] ahead from the next video on; false, and nothing
    /// changed, when one is not offered.
    pub fn set_more(
        interpolation: bool,
        sync: String,
        volume_max: f64,
        cache_seconds: f64,
        cache_mib: f64,
    ) -> bool {
        let whole = |n: f64| {
            (n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n)).then_some(n as u32)
        };
        let (Some(volume_max), Some(cache_seconds), Some(cache_mib)) =
            (whole(volume_max), whole(cache_seconds), whole(cache_mib))
        else {
            return false;
        };
        let mut kept = kept().write().expect("lock poisoned by a panic");
        let Some(settings) =
            kept.with_more(interpolation, &sync, volume_max, cache_seconds, cache_mib)
        else {
            return false;
        };
        *kept = settings;
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_decoder_of_another_makers_graphics_is_not_offered() {
        let all = DECODERS.len();
        assert_eq!(offered("").len(), all);
        assert_eq!(offered("Some GPU").len(), all);
        let intel = offered("Intel(R) UHD (8086:9a49) 31.0");
        assert!(!intel.contains(&"nvdec-copy") && !intel.contains(&"amf-copy"));
        assert!(intel.contains(&"auto-safe"));
        let nvidia = offered("NVIDIA GeForce RTX (10de:2484)");
        assert!(!nvidia.contains(&"qsv-copy") && !nvidia.contains(&"amf-copy"));
        assert!(
            offered("AMD Radeon (1002:73bf)")
                .iter()
                .all(|d| !d.starts_with("qsv"))
        );
    }

    #[test]
    fn no_decoder_mpv_would_skip_is_offered() {
        for retired in ["cuda", "cuda-copy", "amf", "qsv", "d3d12va"] {
            assert!(!DECODERS.contains(&retired), "{retired}");
        }
        assert!(
            !cfg!(any(
                windows,
                not(any(
                    target_os = "macos",
                    target_os = "android",
                    target_os = "ios"
                ))
            )) || !DECODERS.contains(&"vulkan")
        );
    }

    use super::*;

    #[test]
    fn only_offered_settings_are_taken() {
        assert!(Settings::of("no", "lanczos", true, FILTERS[2]).is_some());
        assert!(Settings::of("auto-safe", "nearest", false, "").is_none());
        assert!(Settings::of("auto-safe", "spline36", false, "lavfi=[anull]").is_none());
        assert!(Settings::of("rkmpp", "spline36", false, "").is_none());
        let several = format!("{},{}", DECODERS[2], DECODERS[1]);
        let kept = Settings::of(&several, "spline36", false, "").expect("both are offered");
        assert_eq!((kept.hwdec, kept.decoders()), (DECODERS[2], several));
        assert!(Settings::of(&format!("{0},{0}", DECODERS[1]), "spline36", false, "").is_none());
        assert!(Settings::of(&format!("{},no", DECODERS[1]), "spline36", false, "").is_none());
        assert!(Settings::of(&format!("no,{}", DECODERS[1]), "spline36", false, "").is_none());
    }

    #[test]
    fn chosen_scaling_is_never_lightened() {
        assert!(Settings::default().lightenable());
        let sharper = Settings::of("auto-safe", "lanczos", false, "").expect("offered");
        assert!(!sharper.lightenable());
        let deband = Settings::of("auto-safe", "spline36", true, "").expect("offered");
        assert!(!deband.lightenable());
        assert_eq!(deband.options()[2], ("deband", "yes".to_string()));
    }

    #[test]
    fn interpolation_times_video_to_the_display() {
        let smooth = Settings::default()
            .with_more(true, "audio", 150, 30, 64)
            .expect("offered");
        assert!(!smooth.lightenable());
        let options = smooth.options();
        assert!(options.contains(&("video-sync", "display-resample".to_string())));
        assert!(options.contains(&("volume-max", "150".to_string())));
        assert!(options.contains(&("demuxer-max-bytes", "64MiB".to_string())));
        let default = Settings::default();
        assert!(default.with_more(false, "vsync", 100, 60, 100).is_none());
        assert!(default.with_more(false, "audio", 120, 60, 100).is_none());
        assert!(default.with_more(false, "audio", 100, 0, 100).is_none());
        assert!(default.with_more(false, "audio", 100, 60, 4096).is_none());
    }
}
