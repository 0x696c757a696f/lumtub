//! Which formats play, as the Flutter app's quality settings
//! (lib/player_settings.dart): the playback strategy, the codecs turned
//! off, the audio quality and the HDR choice, handed to the core's playback
//! rules (lumtub_player::format_policy) for every video resolved after, with
//! what the GPU decodes in hardware and the strategy on battery.

use lumtub_player::format_policy::{Codec, CodecRefusal, Settings, Strategy, codec_refusal};
use lumtub_player::hw_decode::Decoders;
use nsh_core::prelude::*;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

/// The strategies offered (`PlaybackStrategy`), the first the default.
const STRATEGIES: [&str; 3] = ["auto", "quality", "lowResource"];
/// The strategies on battery (`BatteryStrategy`), `same` following mains.
const BATTERY: [&str; 4] = ["same", "auto", "quality", "lowResource"];
/// The codecs that may be turned off ([Formats::refusal] guards them).
const CODECS: [&str; 4] = ["av1", "vp9", "h264", "vp8"];
const AUDIO: [&str; 3] = ["best", "medium", "low"];
const HDR: [&str; 3] = ["auto", "sdr", "hdr"];

#[derive(Debug, Clone, PartialEq)]
struct Chosen {
    strategy: &'static str,
    battery: &'static str,
    /// Left to Lumtub (`automaticCodecs`): VP9 and AV1 off unless decoded
    /// in hardware; else [Chosen::disabled].
    automatic: bool,
    disabled: Vec<&'static str>,
    audio: &'static str,
    hdr: &'static str,
}

impl Default for Chosen {
    fn default() -> Self {
        Self {
            strategy: STRATEGIES[0],
            battery: BATTERY[0],
            automatic: true,
            disabled: Vec::new(),
            audio: AUDIO[0],
            hdr: HDR[0],
        }
    }
}

fn offered(list: &[&'static str], value: &str) -> Option<&'static str> {
    list.iter().copied().find(|v| *v == value)
}

impl Chosen {
    fn of(
        strategy: &str,
        battery: &str,
        automatic: bool,
        disabled: &[String],
        audio: &str,
        hdr: &str,
    ) -> Option<Self> {
        let mut codecs = Vec::new();
        for codec in disabled {
            let codec = offered(&CODECS, codec)?;
            if !codecs.contains(&codec) {
                codecs.push(codec);
            }
        }
        if ["av1", "vp9", "h264"].iter().all(|c| codecs.contains(c)) {
            return None;
        }
        Some(Self {
            strategy: offered(&STRATEGIES, strategy)?,
            battery: offered(&BATTERY, battery)?,
            automatic,
            disabled: codecs,
            audio: offered(&AUDIO, audio)?,
            hdr: offered(&HDR, hdr)?,
        })
    }
}

fn kept() -> &'static RwLock<Chosen> {
    static KEPT: OnceLock<RwLock<Chosen>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Chosen::default()))
}

/// Held by tests that change or read the choices kept.
#[cfg(test)]
pub(crate) static TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What the GPU decodes in hardware, asked once in the background (the
/// driver's answer stands while the app runs); none until it answers, and
/// none with `LUMTUB_NSH_NO_HARDWARE` set (the app tests, which expect a
/// machine without video decoding, as the Windows and Linux runners are).
fn decoders() -> Option<&'static Decoders> {
    static PROBED: OnceLock<Option<Decoders>> = OnceLock::new();
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        if std::env::var_os("LUMTUB_NSH_NO_HARDWARE").is_some() {
            let _ = PROBED.set(None);
            return;
        }
        std::thread::spawn(|| {
            #[cfg(target_os = "android")]
            let found = crate::android_output::decoders();
            #[cfg(not(target_os = "android"))]
            let found = lumtub_player::hw_decode::probe();
            let found = found.filter(|d| !d.adapter.is_empty());
            if let Some(d) = &found {
                crate::app_info!(
                    "Hardware decoding on {}: H.264 {}p, VP9 {}p, AV1 {}p",
                    d.adapter,
                    d.h264,
                    d.vp9,
                    d.av1
                );
            }
            let _ = PROBED.set(found);
        });
    });
    PROBED.get().and_then(Option::as_ref)
}

/// The graphics adapter the probe found, none until it has answered.
pub(crate) fn adapter() -> Option<String> {
    decoders().map(|d| d.adapter.clone())
}

fn codec_name(codec: &Codec) -> String {
    serde_json::to_value(codec)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// mpv's name for the hardware decoder on [adapter] (`DecoderStatus.hardware`).
fn decoder_name(adapter: &str) -> &'static str {
    if cfg!(windows) {
        "d3d11va"
    } else if cfg!(target_os = "macos") {
        "videotoolbox"
    } else if cfg!(target_os = "android") {
        "mediacodec"
    } else if adapter.contains("NVDEC") {
        "nvdec"
    } else {
        "vaapi"
    }
}

/// The tallest picture each codec decodes in hardware with hardware
/// decoding on, 1080p at least to count (`DecoderStatus.hardware`).
fn hardware() -> Vec<(Codec, u32)> {
    if crate::playback::settings().hwdec == "no" {
        return Vec::new();
    }
    let Some(d) = decoders() else {
        return Vec::new();
    };
    [
        (Codec::H264, d.h264),
        (Codec::Vp9, d.vp9),
        (Codec::Av1, d.av1),
    ]
    .into_iter()
    .filter(|&(_, h)| h >= 1080)
    .collect()
}

/// Whether mpv's [codec] is one of them.
#[cfg(target_os = "android")]
pub(crate) fn in_hardware(codec: &str) -> bool {
    Codec::of(codec).is_some_and(|codec| hardware().iter().any(|(c, _)| *c == codec))
}

/// The codecs Lumtub turns off (`automaticCodecs`): VP9 and AV1 unless
/// decoded in hardware; above a chosen 1080p, which H.264 cannot reach,
/// VP9 stays on even in software.
fn automatic(hardware: &[Codec], chosen: u32) -> Vec<Codec> {
    let mut off: Vec<Codec> = [Codec::Av1, Codec::Vp9]
        .into_iter()
        .filter(|c| !hardware.contains(c))
        .collect();
    if chosen > 1080 && off.len() == 2 {
        off.retain(|&c| c != Codec::Vp9);
    }
    off
}

/// The dub to play instead of the original sound, as YouTube starts its
/// audio language codes (`zh`, `it`); empty for the original.
fn dub() -> &'static RwLock<String> {
    static DUB: OnceLock<RwLock<String>> = OnceLock::new();
    DUB.get_or_init(|| RwLock::new(String::new()))
}

/// Settings' audio description: the described sound track where a video has one.
static DESCRIBED: AtomicBool = AtomicBool::new(false);

/// Whether the system asks for audio description (Windows' Narrator
/// setting `SPI_GETAUDIODESCRIPTION`, a phone's Audio Descriptions), read
/// once.
fn system_describes() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| {
        #[cfg(windows)]
        {
            #[repr(C)]
            struct AudioDescription {
                size: u32,
                enabled: i32,
                locale: u32,
            }
            const SPI_GETAUDIODESCRIPTION: u32 = 0x0074;
            let mut asked = AudioDescription {
                size: std::mem::size_of::<AudioDescription>() as u32,
                enabled: 0,
                locale: 0,
            };
            // SAFETY: the buffer is an AUDIODESCRIPTION of the size given,
            // which the call only writes into.
            let ok = unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
                    SPI_GETAUDIODESCRIPTION,
                    asked.size,
                    std::ptr::from_mut(&mut asked).cast(),
                    0,
                )
            };
            ok != 0 && asked.enabled != 0
        }
        #[cfg(not(windows))]
        crate::system_access::SystemSettings::access().audio_description
    })
}

/// The playback strategy now: the battery's choice while power is short.
pub(crate) fn strategy() -> &'static str {
    let chosen = kept().read().expect("lock poisoned by a panic").clone();
    if chosen.battery != "same" && crate::power::saving() {
        chosen.battery
    } else {
        chosen.strategy
    }
}

/// Whether power is short now, when that changes the strategy; none while
/// the battery follows the mains one.
pub(crate) fn battery_follows() -> Option<bool> {
    let chosen = kept().read().expect("lock poisoned by a panic");
    (chosen.battery != "same" && chosen.battery != chosen.strategy).then(crate::power::saving)
}

/// The codecs the rules turn off now, as the failure text names them
/// (`FormatPolicy.disabledNames`).
pub(crate) fn disabled_names() -> String {
    let off = crate::stream::settings(&[], 0).disabled;
    [
        (Codec::Av1, "AV1"),
        (Codec::Vp9, "VP9"),
        (Codec::H264, "H.264"),
        (Codec::Vp8, "VP8"),
    ]
    .iter()
    .filter(|(codec, _)| off.contains(codec))
    .map(|(_, name)| *name)
    .collect::<Vec<_>>()
    .join(", ")
}

/// The codecs the GPU says it cannot decode; none until it has answered.
pub(crate) fn software_codecs() -> Vec<&'static str> {
    let Some(d) = decoders() else {
        return Vec::new();
    };
    [("h264", d.h264), ("vp9", d.vp9), ("av1", d.av1)]
        .into_iter()
        .filter(|&(_, tallest)| tallest == 0)
        .map(|(codec, _)| codec)
        .collect()
}

/// Whether automatic quality keeps to 1080p here because neither VP9 nor
/// AV1 decodes in hardware (`_tellSoftwareQuality`). On an iPhone or iPad
/// only where the chip has no VP9 decoder: a newer chip has one, which its
/// system may keep from apps.
pub(crate) fn software_only() -> bool {
    let measured = decoders().is_some_and(|d| d.vp9.max(d.av1) < 1080);
    let kept = kept().read().expect("lock poisoned by a panic");
    measured
        && (!cfg!(target_os = "ios") || chip_has_vp9(&model()) == Some(false))
        && kept.strategy == "auto"
        && crate::playback::settings().hwdec != "no"
}

/// Whether the chip of the iPhone or iPad called `model` has a VP9 decoder:
/// the A12 (iPhone11,x and iPad8,x on) and every later one, as has Vision
/// Pro. None when the name says nothing, as in the simulator.
fn chip_has_vp9(model: &str) -> Option<bool> {
    if model.starts_with("RealityDevice") {
        return Some(true);
    }
    let (family, least) = [("iPhone", 11), ("iPad", 8), ("iPod", u32::MAX)]
        .into_iter()
        .find(|(family, _)| model.starts_with(family))?;
    let (major, minor) = model.strip_prefix(family)?.split_once(',')?;
    minor.parse::<u32>().ok()?;
    Some(major.parse::<u32>().ok()? >= least)
}

/// The device's model name, such as `iPhone11,2`; empty off iOS.
fn model() -> String {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: all-zero is a valid `utsname`.
        let mut name: libc::utsname = unsafe { std::mem::zeroed() };
        // SAFETY: a struct of the size `uname` fills.
        if unsafe { libc::uname(&mut name) } == 0 {
            // SAFETY: `uname` ends each field with a NUL inside the field.
            let machine = unsafe { std::ffi::CStr::from_ptr(name.machine.as_ptr()) };
            return machine.to_string_lossy().into_owned();
        }
    }
    String::new()
}

/// Whether Picture enhancement may run: not with Low resource use first, nor on
/// battery with Smart auto.
pub(crate) fn upscaling_allowed() -> bool {
    let strategy = strategy();
    strategy != "lowResource" && !(strategy == "auto" && crate::power::saving())
}

/// [settings] with the choices made in Settings, for a [chosen] cap (0
/// for automatic quality).
pub(crate) fn apply(settings: &mut Settings, chosen: u32) -> bool {
    let chosen_now = kept().read().expect("lock poisoned by a panic").clone();
    let battery = chosen_now.battery != "same" && crate::power::saving();
    let Ok(read) = serde_json::from_value::<Settings>(json!({
        "strategy": if battery { chosen_now.battery } else { chosen_now.strategy },
        "disabled": chosen_now.disabled,
        "audio": chosen_now.audio,
        "hdr": chosen_now.hdr,
    })) else {
        return true;
    };
    let hardware = hardware();
    settings.hardware = hardware.iter().map(|&(c, _)| c).collect();
    settings.hardware_heights = hardware.into_iter().collect();
    settings.strategy = read.strategy;
    settings.battery = battery;
    settings.disabled = if chosen_now.automatic {
        automatic(&settings.hardware, chosen)
    } else {
        read.disabled
    };
    settings.audio = read.audio;
    settings.hdr = read.hdr;
    // An HDR screen whose output shows HDR as HDR makes automatic prefer it.
    settings.native_hdr =
        lumtub_player::dynamic_range::shows_hdr(crate::screen_hdr::screen().headroom);
    // Described sound, when wanted, before any dub: yt-dlp falls back to
    // the usual order for a video without it.
    settings.audio_language = if DESCRIBED.load(Ordering::Relaxed) || system_describes() {
        "desc".to_owned()
    } else {
        dub().read().expect("lock poisoned by a panic").clone()
    };
    chosen_now.automatic
}

/// [Formats::quality_warning] under [settings]; [known] once it is known
/// what decodes in hardware.
fn warning(settings: &Settings, height: f64, known: bool) -> &'static str {
    if height <= 1080.0 {
        return "";
    }
    let usable = |c: &Codec| settings.allows(*c);
    let above = [Codec::Vp9, Codec::Av1];
    if !above.iter().any(usable) {
        return "disabled";
    }
    let hardware = above
        .iter()
        .filter(|c| usable(c))
        .any(|c| settings.hardware.contains(c));
    if hardware || !known { "" } else { "software" }
}

/// What decides the formats now ([Formats::status]).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct FormatStatus {
    /// The strategy followed: the battery's on battery.
    pub strategy: String,
    /// The codecs allowed, most preferred first.
    pub order: Vec<String>,
    pub disabled: Vec<String>,
    pub has_battery: bool,
    pub on_battery: bool,
    /// The graphics adapter, none until the GPU has answered.
    pub adapter: Option<String>,
    /// mpv's name for the hardware decoder used here (`d3d11va`, `vaapi`).
    pub decoder: String,
    /// The tallest picture each decodes in hardware, 0 for none (also with
    /// hardware decoding off).
    pub h264: f64,
    pub vp9: f64,
    pub av1: f64,
}

/// The format choices handed over from Settings.
#[module]
pub struct Formats;

#[module]
impl Formats {
    /// Uses playback [strategy], with the [disabled] codecs left out, audio
    /// of [audio] quality and the [hdr] choice from the next video on;
    /// false, and nothing changed, when one is not offered.
    pub fn set(
        strategy: String,
        battery: String,
        automatic: bool,
        disabled: Vec<String>,
        audio: String,
        hdr: String,
    ) -> bool {
        let Some(chosen) = Chosen::of(&strategy, &battery, automatic, &disabled, &audio, &hdr)
        else {
            return false;
        };
        *kept().write().expect("lock poisoned by a panic") = chosen;
        true
    }

    /// Why the codecs turned off may not change from [current] to [next]:
    /// "last" when no video could play, "h264" when H.264 has to stay, ""
    /// when they may.
    pub fn refusal(current: Vec<String>, next: Vec<String>) -> String {
        let codecs = |names: &[String]| -> Vec<Codec> {
            Codec::ALL
                .into_iter()
                .filter(|c| names.contains(&codec_name(c)))
                .collect()
        };
        let hardware: Vec<Codec> = hardware().into_iter().map(|(c, _)| c).collect();
        match codec_refusal(&codecs(&current), &codecs(&next), &hardware) {
            Some(CodecRefusal::NothingLeft) => "last",
            Some(CodecRefusal::H264Needed) => "h264",
            None => "",
        }
        .to_owned()
    }

    /// What to warn of when quality [height] is chosen: "disabled" when it
    /// is above 1080p with VP9 and AV1 both turned off, "software" when
    /// neither decodes in hardware here; "" for nothing, also until the GPU
    /// has answered (`setMaxHeight`).
    pub fn quality_warning(height: f64) -> String {
        let mut settings = Settings::default();
        apply(&mut settings, height.clamp(0.0, 8640.0) as u32);
        let known = decoders().is_some() || crate::playback::settings().hwdec == "no";
        warning(&settings, height, known).to_owned()
    }

    /// Plays the dub in [language] (`zh`, `it`) where a video has one, the
    /// original sound for an empty one; false for a code that is no
    /// language's.
    pub fn set_dub(language: String) -> bool {
        if language.len() > 8 || !language.chars().all(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        *dub().write().expect("lock poisoned by a panic") = language;
        true
    }

    /// Plays the described sound track where a video has one, with [on].
    pub fn set_described(on: bool) {
        DESCRIBED.store(on, Ordering::Relaxed);
    }

    /// The codecs Lumtub turns off on its own now (`automaticCodecs`).
    pub fn automatic() -> Vec<String> {
        let hardware: Vec<Codec> = hardware().into_iter().map(|(c, _)| c).collect();
        automatic(&hardware, 0).iter().map(codec_name).collect()
    }

    /// What Windows says about video here: the graphics adapters and the
    /// Store's VP9 and AV1 extensions; nothing on other systems.
    pub async fn windows_video() -> crate::windows_video::WindowsVideo {
        lumtub_net::http::runtime()
            .spawn(crate::windows_video::video())
            .await
            .unwrap_or_default()
    }

    /// What decides the formats now: the strategy followed (the battery's
    /// on battery), the codecs allowed in order, those turned off, whether
    /// the device has a battery and runs on it, the graphics adapter and
    /// the tallest picture H.264, VP9 and AV1 decode in hardware (0 for
    /// none, also with hardware decoding off), and whether the GPU has
    /// answered yet.
    pub fn status() -> FormatStatus {
        let mut settings = Settings::default();
        apply(&mut settings, 0);
        let height =
            |codec: Codec| f64::from(settings.hardware_heights.get(&codec).copied().unwrap_or(0));
        FormatStatus {
            strategy: match settings.strategy {
                Strategy::Auto => "auto",
                Strategy::Quality => "quality",
                Strategy::LowResource => "lowResource",
            }
            .to_owned(),
            order: settings
                .policy()
                .order
                .into_iter()
                .map(str::to_owned)
                .collect(),
            disabled: settings.disabled.iter().map(codec_name).collect(),
            has_battery: crate::power::has_battery(),
            on_battery: crate::power::saving(),
            adapter: decoders().map(|d| d.adapter.clone()),
            decoder: decoder_name(decoders().map_or("", |d| &d.adapter)).to_owned(),
            h264: height(Codec::H264),
            vp9: height(Codec::Vp9),
            av1: height(Codec::Av1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumtub_player::format_policy::{Audio, Hdr};

    #[test]
    fn only_offered_choices_are_taken() {
        let of = |strategy, battery, disabled: &[String], audio| {
            Chosen::of(strategy, battery, false, disabled, audio, "auto")
        };
        assert!(of("quality", "lowResource", &["av1".into()], "low").is_some());
        assert!(of("fastest", "same", &[], "best").is_none());
        assert!(of("auto", "slowest", &[], "best").is_none());
        assert!(of("auto", "same", &["h264".into()], "best").is_some());
        let all = ["av1".into(), "vp9".into(), "h264".into()];
        assert!(of("auto", "same", &all, "best").is_none());
        assert!(of("auto", "same", &[], "loudest").is_none());
    }

    #[test]
    fn lumtub_turns_off_what_the_gpu_does_not_decode() {
        assert_eq!(automatic(&[], 0), vec![Codec::Av1, Codec::Vp9]);
        assert_eq!(automatic(&[Codec::Vp9], 0), vec![Codec::Av1]);
        assert_eq!(automatic(&[Codec::Vp9, Codec::Av1], 2160), vec![]);
        assert_eq!(automatic(&[], 1440), vec![Codec::Av1]);
    }

    #[test]
    fn only_chips_before_the_a12_lack_vp9() {
        assert_eq!(chip_has_vp9("iPhone10,6"), Some(false));
        assert_eq!(chip_has_vp9("iPhone11,2"), Some(true));
        assert_eq!(chip_has_vp9("iPad7,11"), Some(false));
        assert_eq!(chip_has_vp9("iPad8,1"), Some(true));
        assert_eq!(chip_has_vp9("arm64"), None);
    }

    #[test]
    fn a_quality_above_1080p_warns_of_what_decodes_it() {
        let with = |disabled: Vec<Codec>, hardware: Vec<Codec>| Settings {
            disabled,
            hardware,
            ..Settings::default()
        };
        let both = with(vec![Codec::Vp9, Codec::Av1], vec![]);
        assert_eq!(warning(&both, 1440.0, true), "disabled");
        assert_eq!(warning(&both, 1080.0, true), "");
        let software = with(vec![], vec![Codec::H264]);
        assert_eq!(warning(&software, 2160.0, true), "software");
        assert_eq!(warning(&software, 2160.0, false), "");
        let off = with(vec![Codec::Vp9], vec![Codec::Vp9]);
        assert_eq!(warning(&off, 2160.0, true), "software");
        assert_eq!(warning(&with(vec![], vec![Codec::Av1]), 2160.0, true), "");
    }

    #[test]
    fn the_choices_reach_the_playback_rules() {
        let _held = TESTS.lock();
        let set = |strategy: &str, automatic, disabled: Vec<String>, audio: &str, hdr: &str| {
            Formats::set(
                strategy.into(),
                "same".into(),
                automatic,
                disabled,
                audio.into(),
                hdr.into(),
            )
        };
        assert!(set(
            "lowResource",
            false,
            vec!["av1".into(), "vp9".into(), "av1".into()],
            "medium",
            "hdr"
        ));
        let mut settings = Settings::default();
        apply(&mut settings, 0);
        assert!(settings.strategy == Strategy::LowResource);
        assert!(!settings.battery);
        assert_eq!(settings.disabled, vec![Codec::Av1, Codec::Vp9]);
        assert!(settings.audio == Audio::Medium);
        assert!(settings.hdr == Hdr::Hdr);
        assert!(set("auto", false, vec![], "best", "auto"));
        apply(&mut settings, 0);
        assert!(settings.disabled.is_empty());
        assert!(set("auto", true, vec![], "best", "auto"));
    }
}
