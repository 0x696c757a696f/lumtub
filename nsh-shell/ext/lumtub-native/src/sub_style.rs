//! How libmpv draws the first subtitle, as the Flutter app's subtitle
//! style settings (lib/ui/pages/settings_subpages.dart,
//! lib/player_option_applicator.dart `libassOptions`): the font, size,
//! colour and opacity, where it sits, its outline or background box and
//! weight. A change reaches a playing video at once. The second subtitle
//! (mpv's `secondary-sid`) takes the first one's look at its own size and
//! sits just above it (lib/libass_layout.dart `secondaryPosition`).

use nsh_core::prelude::*;
use std::sync::{OnceLock, RwLock};

/// The longest font name taken.
const MAX_FONT: usize = 64;

/// mpv lays text subtitles out on a canvas this many units tall.
const CANVAS: f64 = 720.0;

/// A line's height at size 1 (`sub-font-size`), in canvas units.
const FONT: f64 = 38.0;

/// The room libass leaves at each side of a line, in canvas units.
const SIDE: f64 = 25.0;

/// `sub-margin-y`, set here: mpv's default changed between versions.
const MARGIN_Y: u32 = 34;

/// The gap between the two subtitles, in canvas units.
const GAP: f64 = 7.2;

/// The most characters of a cue measured for its lines.
const MAX_CUE: usize = 2000;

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
    /// The second subtitle's size, times the first one's font.
    second_scale: f64,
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
            second_scale: 0.8,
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
            second_scale: Style::default().second_scale,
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
            ("sub-font-size", format!("{FONT:.0}")),
            ("sub-margin-y", MARGIN_Y.to_string()),
            ("secondary-sub-scale", format!("{:.2}", self.second_scale)),
            (
                "secondary-sub-pos",
                format!("{:.1}", self.second_position("", 16.0 / 9.0)),
            ),
        ]
    }

    /// `secondary-sub-pos` while the first subtitle shows [main] in a
    /// picture [aspect] wide for its height: the second one's bottom just
    /// above the first one's top, as a share of the room above the margin.
    pub(crate) fn second_position(&self, main: &str, aspect: f64) -> f64 {
        let room = CANVAS - f64::from(MARGIN_Y);
        let lines = line_count(main, self.scale, aspect).max(1) as f64;
        let bottom = room * f64::from(self.position) / 100.0 - lines * FONT * self.scale - GAP;
        ((bottom / room * 1000.0).floor().clamp(0.0, 1000.0)) / 10.0
    }
}

/// How many lines libass draws [text] on at [scale] in a picture [aspect]
/// wide, wrapping at spaces as it does (`LibassLayout.lineCount`).
fn line_count(text: &str, scale: f64, aspect: f64) -> usize {
    let room = (CANVAS * aspect.max(0.2) - 2.0 * SIDE) / (FONT * scale);
    text.chars()
        .take(MAX_CUE)
        .collect::<String>()
        .split('\n')
        .map(|line| ems(line.trim()))
        .filter(|width| *width > 0.0)
        .map(|width| ((width / room).ceil() as usize).max(1))
        .sum()
}

/// The width of [line] in ems: a CJK letter is one, Latin ones less.
fn ems(line: &str) -> f64 {
    line.chars()
        .filter(|c| !invisible(*c))
        .map(|c| if wide(c) { 1.0 } else { latin(c) })
        .sum()
}

/// Zero-width and direction marks and combining marks, which take no room.
fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
        || matches!(c, '\u{0300}'..='\u{036F}' | '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}' | '\u{0900}'..='\u{0903}' | '\u{093A}'..='\u{094F}')
}

/// Letters as wide as they are tall: CJK, kana, Hangul, full-width forms
/// and emoji.
fn wide(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{115F}' | '\u{2E80}'..='\u{A4CF}' | '\u{AC00}'..='\u{D7A3}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE4F}' | '\u{FF00}'..='\u{FF60}' | '\u{FFE0}'..='\u{FFE6}' | '\u{1F300}'..='\u{1FAFF}' | '\u{20000}'..='\u{3FFFD}')
}

/// A narrower letter's width in ems (`LibassLayout._latin`).
fn latin(c: char) -> f64 {
    if " .,:;'!|il\u{0131}jI[]()".contains(c) {
        0.26
    } else if "ftr-\"/".contains(c) {
        0.33
    } else if "mwMW".contains(c) {
        0.85
    } else if c.is_ascii_uppercase() {
        0.66
    } else if c.is_ascii_lowercase() || c.is_ascii_digit() || ('\u{00C0}'..='\u{024F}').contains(&c)
    {
        0.54
    } else {
        0.58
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
        let mut kept = kept().write().expect("lock poisoned by a panic");
        *kept = Style {
            second_scale: kept.second_scale,
            ..style
        };
        true
    }

    /// Draws the second subtitle at [scale] times the first one's font;
    /// false, and nothing changed, when that is not offered.
    pub fn set_second(scale: f64) -> bool {
        if !(0.5..=3.0).contains(&scale) {
            return false;
        }
        kept()
            .write()
            .expect("lock poisoned by a panic")
            .second_scale = scale;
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

    #[test]
    fn the_second_subtitle_sits_above_the_first() {
        let style = Style::default();
        let one = style.second_position("Hello there", 16.0 / 9.0);
        let two = style.second_position("Hello there\nand again", 16.0 / 9.0);
        assert!(one > two && two > 0.0, "{one} {two}");
        let long = "字".repeat(60);
        assert!(style.second_position(&long, 16.0 / 9.0) < one);
        let top = Style {
            position: 5,
            ..Style::default()
        };
        assert_eq!(top.second_position("Hi", 16.0 / 9.0), 0.0);
    }
}
