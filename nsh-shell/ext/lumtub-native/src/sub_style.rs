//! How libmpv draws the first subtitle, as the Flutter app's subtitle
//! style settings (lib/ui/pages/settings_subpages.dart,
//! lib/player_option_applicator.dart `libassOptions`): the font, size,
//! colour and opacity, where it sits, its outline or background box and
//! weight. A change reaches a playing video at once.

use nsh_core::prelude::*;
use std::sync::{OnceLock, RwLock};

/// The longest font name taken.
const MAX_FONT: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Style {
    /// A family name; empty for mpv's default.
    font: String,
    scale: f64,
    /// 0xRRGGBB.
    color: u32,
    opacity: f64,
    /// Where the line sits, 0 the top of the picture and 100 its bottom.
    position: u32,
    border: f64,
    background: bool,
    bold: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: "Microsoft YaHei".into(),
            scale: 1.0,
            color: 0xff_ffff,
            opacity: 1.0,
            position: 100,
            border: 3.0,
            background: false,
            bold: false,
        }
    }
}

/// [rgb] at [opacity] as mpv's `#AARRGGBB`.
fn mpv_color(rgb: u32, opacity: f64) -> String {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    format!("#{alpha:02X}{:06X}", rgb & 0xff_ffff)
}

/// [font] as a family name mpv may take, empty for none; none when it is
/// not one (`PlayerSettings.cleanFont`).
fn clean_font(font: &str) -> Option<String> {
    let font = font.trim();
    let bad = font.chars().count() > MAX_FONT
        || font
            .chars()
            .any(|c| c.is_control() || matches!(c, ',' | ';' | '"'));
    (!bad).then(|| font.to_owned())
}

impl Style {
    #[allow(clippy::too_many_arguments)]
    fn of(
        font: &str,
        scale: f64,
        color: f64,
        opacity: f64,
        position: f64,
        border: f64,
        background: bool,
        bold: bool,
    ) -> Option<Self> {
        let whole =
            |n: f64, max: f64| (n.fract() == 0.0 && (0.0..=max).contains(&n)).then_some(n as u32);
        Some(Self {
            font: clean_font(font)?,
            scale: Some(scale).filter(|s| (0.5..=3.0).contains(s))?,
            color: whole(color, f64::from(0xff_ffffu32))?,
            opacity: Some(opacity).filter(|o| (0.0..=1.0).contains(o))?,
            position: whole(position, 100.0)?,
            border: Some(border).filter(|b| (0.0..=8.0).contains(b))?,
            background,
            bold,
        })
    }

    /// The mpv options for it.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub(crate) fn options(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "sub-font",
                if self.font.is_empty() {
                    "sans-serif".into()
                } else {
                    self.font.clone()
                },
            ),
            ("sub-scale", format!("{:.2}", self.scale)),
            ("sub-color", mpv_color(self.color, self.opacity)),
            ("sub-border-color", mpv_color(0, self.opacity)),
            ("sub-back-color", mpv_color(0, 0.67 * self.opacity)),
            ("sub-shadow-offset", "0".into()),
            (
                "sub-border-style",
                if self.background {
                    "background-box"
                } else {
                    "outline-and-shadow"
                }
                .into(),
            ),
            ("sub-bold", if self.bold { "yes" } else { "no" }.into()),
            ("sub-pos", self.position.to_string()),
            ("sub-border-size", format!("{:.1}", self.border)),
        ]
    }
}

fn kept() -> &'static RwLock<Style> {
    static KEPT: OnceLock<RwLock<Style>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Style::default()))
}

/// The style now.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn style() -> Style {
    kept().read().expect("lock poisoned by a panic").clone()
}

/// The subtitle style handed over from Settings.
#[module]
pub struct SubtitleStyle;

#[module]
impl SubtitleStyle {
    /// Draws the first subtitle in [font] (empty for the default) at
    /// [scale] times its size, in colour [color] (0xRRGGBB) at [opacity],
    /// at [position] (100 the bottom), with an outline [border] thick or a
    /// [background] box, [bold] or not; a player restyles at its
    /// `restyle` command. False, and nothing changed, when one is not
    /// offered.
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        font: String,
        scale: f64,
        color: f64,
        opacity: f64,
        position: f64,
        border: f64,
        background: bool,
        bold: bool,
    ) -> bool {
        let Some(style) = Style::of(
            &font, scale, color, opacity, position, border, background, bold,
        ) else {
            return false;
        };
        *kept().write().expect("lock poisoned by a panic") = style;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_carry_their_opacity() {
        assert_eq!(mpv_color(0xffe7a8, 1.0), "#FFFFE7A8");
        assert_eq!(mpv_color(0, 0.5), "#80000000");
    }

    #[test]
    fn only_offered_styles_are_taken() {
        assert!(Style::of("Arial", 1.2, 16_777_215.0, 0.8, 90.0, 2.5, true, true).is_some());
        assert!(Style::of("Arial, Evil", 1.0, 0.0, 1.0, 100.0, 3.0, false, false).is_none());
        assert!(Style::of("", 4.0, 0.0, 1.0, 100.0, 3.0, false, false).is_none());
        assert!(Style::of("", 1.0, 16_777_216.0, 1.0, 100.0, 3.0, false, false).is_none());
        assert!(Style::of("", 1.0, 0.0, 1.0, 101.0, 3.0, false, false).is_none());
        let boxed = Style::of("", 1.0, 0.0, 1.0, 100.0, 3.0, true, false).expect("offered");
        let options = boxed.options();
        assert!(options.contains(&("sub-font", "sans-serif".to_string())));
        assert!(options.contains(&("sub-border-style", "background-box".to_string())));
    }
}
