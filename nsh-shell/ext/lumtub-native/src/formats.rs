//! Which formats play, as the Flutter app's quality settings
//! (lib/player_settings.dart): the playback strategy, the codecs turned
//! off, the audio quality and the HDR choice, handed to the core's playback
//! rules (lumtub_core::format_policy) for every video resolved after.

use lumtub_core::format_policy::Settings;
use nsh_core::prelude::*;
use serde_json::json;
use std::sync::{OnceLock, RwLock};

/// The strategies offered (`PlaybackStrategy`), the first the default.
const STRATEGIES: [&str; 3] = ["auto", "quality", "lowResource"];
/// The codecs that may be turned off. H.264 stays on: nothing verified
/// here that VP9 or AV1 decode in hardware (`canDisableH264`).
const CODECS: [&str; 3] = ["av1", "vp9", "vp8"];
const AUDIO: [&str; 3] = ["best", "medium", "low"];
const HDR: [&str; 3] = ["auto", "sdr", "hdr"];

#[derive(Debug, Clone, PartialEq)]
struct Chosen {
    strategy: &'static str,
    disabled: Vec<&'static str>,
    audio: &'static str,
    hdr: &'static str,
}

impl Default for Chosen {
    fn default() -> Self {
        Self {
            strategy: STRATEGIES[0],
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
    fn of(strategy: &str, disabled: &[String], audio: &str, hdr: &str) -> Option<Self> {
        let mut codecs = Vec::new();
        for codec in disabled {
            let codec = offered(&CODECS, codec)?;
            if !codecs.contains(&codec) {
                codecs.push(codec);
            }
        }
        Some(Self {
            strategy: offered(&STRATEGIES, strategy)?,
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

/// [settings] with the choices made in Settings.
pub(crate) fn apply(settings: &mut Settings) {
    let chosen = kept().read().expect("lock poisoned by a panic").clone();
    let Ok(read) = serde_json::from_value::<Settings>(json!({
        "strategy": chosen.strategy,
        "disabled": chosen.disabled,
        "audio": chosen.audio,
        "hdr": chosen.hdr,
    })) else {
        return;
    };
    settings.strategy = read.strategy;
    settings.disabled = read.disabled;
    settings.audio = read.audio;
    settings.hdr = read.hdr;
}

/// The format choices handed over from Settings.
#[module]
pub struct Formats;

#[module]
impl Formats {
    /// Uses playback [strategy], with the [disabled] codecs left out, audio
    /// of [audio] quality and the [hdr] choice from the next video on;
    /// false, and nothing changed, when one is not offered.
    pub fn set(strategy: String, disabled: Vec<String>, audio: String, hdr: String) -> bool {
        let Some(chosen) = Chosen::of(&strategy, &disabled, &audio, &hdr) else {
            return false;
        };
        *kept().write().expect("lock poisoned by a panic") = chosen;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumtub_core::format_policy::{Audio, Codec, Hdr, Strategy};

    #[test]
    fn only_offered_choices_are_taken() {
        assert!(Chosen::of("quality", &["av1".into()], "low", "sdr").is_some());
        assert!(Chosen::of("fastest", &[], "best", "auto").is_none());
        assert!(Chosen::of("auto", &["h264".into()], "best", "auto").is_none());
        assert!(Chosen::of("auto", &[], "loudest", "auto").is_none());
    }

    #[test]
    fn the_choices_reach_the_playback_rules() {
        assert!(Formats::set(
            "lowResource".into(),
            vec!["av1".into(), "vp9".into(), "av1".into()],
            "medium".into(),
            "hdr".into(),
        ));
        let mut settings = Settings::default();
        apply(&mut settings);
        assert!(settings.strategy == Strategy::LowResource);
        assert_eq!(settings.disabled, vec![Codec::Av1, Codec::Vp9]);
        assert!(settings.audio == Audio::Medium);
        assert!(settings.hdr == Hdr::Hdr);
        assert!(Formats::set(
            "auto".into(),
            vec![],
            "best".into(),
            "auto".into()
        ));
    }
}
