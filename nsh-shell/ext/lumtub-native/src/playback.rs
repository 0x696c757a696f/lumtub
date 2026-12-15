//! The picture and sound settings libmpv starts with, as the Flutter app's
//! (lib/player_settings.dart, lib/player_option_applicator.dart): the
//! scaling, debanding and volume normalization. They take effect on the next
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) scale: &'static str,
    pub(crate) deband: bool,
    pub(crate) filter: &'static str,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scale: SCALES[0],
            deband: false,
            filter: FILTERS[0],
        }
    }
}

impl Settings {
    /// The settings named, or none when one is not offered.
    fn of(scale: &str, deband: bool, filter: &str) -> Option<Self> {
        Some(Self {
            scale: SCALES.into_iter().find(|s| *s == scale)?,
            deband,
            filter: FILTERS.into_iter().find(|f| *f == filter)?,
        })
    }

    /// The mpv options for them.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub(crate) fn options(&self) -> [(&'static str, &'static str); 3] {
        [
            ("scale", self.scale),
            ("deband", if self.deband { "yes" } else { "no" }),
            ("af", self.filter),
        ]
    }

    /// Whether the scaling may be lightened when frames draw slowly: not
    /// when the person chose a kind of scaling or debanding themselves
    /// (lib/app/picture_health.dart).
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub(crate) fn lightenable(&self) -> bool {
        self.scale == SCALES[0] && !self.deband
    }
}

fn kept() -> &'static RwLock<Settings> {
    static KEPT: OnceLock<RwLock<Settings>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Settings::default()))
}

/// The settings now.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn settings() -> Settings {
    *kept().read().expect("lock poisoned by a panic")
}

/// Playback settings handed over from the settings page.
#[module]
pub struct Playback;

#[module]
impl Playback {
    /// Uses [scale], [deband] and normalization [filter] from the next
    /// video on; false, and nothing changed, when one is not offered.
    pub fn set(scale: String, deband: bool, filter: String) -> bool {
        let Some(settings) = Settings::of(&scale, deband, &filter) else {
            return false;
        };
        *kept().write().expect("lock poisoned by a panic") = settings;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_offered_settings_are_taken() {
        assert!(Settings::of("lanczos", true, FILTERS[2]).is_some());
        assert!(Settings::of("nearest", false, "").is_none());
        assert!(Settings::of("spline36", false, "lavfi=[anull]").is_none());
    }

    #[test]
    fn chosen_scaling_is_never_lightened() {
        assert!(Settings::default().lightenable());
        let sharper = Settings::of("lanczos", false, "").expect("offered");
        assert!(!sharper.lightenable());
        let deband = Settings::of("spline36", true, "").expect("offered");
        assert!(!deband.lightenable());
        assert_eq!(deband.options()[1], ("deband", "yes"));
    }
}
