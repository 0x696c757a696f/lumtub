//! How libmpv draws the first subtitle, as the Flutter app's subtitle
//! style settings (lib/ui/pages/settings_subpages.dart,
//! lib/player_option_applicator.dart `libassOptions`): the font, size,
//! colour and opacity, where it sits, its outline or background box and
//! weight. The letters, the room below and the outline follow the size of
//! the player, as the Flutter app's subtitle view does (lib/libass_layout.dart
//! `LibassLook`). A change reaches a playing video at once. The second subtitle
//! (mpv's `secondary-sid`) has its own font, colour, opacity and size, with
//! the first one's outline and weight, and sits just above it
//! (lib/libass_layout.dart `secondaryPosition`). mpv has one style for both,
//! so the second one is loaded as an ASS copy of its own ([second_ass],
//! lib/libass_layout.dart `secondAss`).

use crate::system_access::SystemSettings;
use nsh_core::prelude::*;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{OnceLock, RwLock};

/// The mini player shows no subtitles in a picture shorter than this, in
/// points (lib/ui/mini_player.dart `miniSubtitlesFrom`).
const MINI_FROM: f64 = 120.0;

/// The height of the player's bottom bar, in points: with rows sized for
/// fingers, and for a pointer.
const BAR_TOUCH: f64 = 92.0;
const BAR_POINTER: f64 = 60.0;

/// 0 while the bars are hidden, else 1 (pointer) or 2 (touch).
static BARS: AtomicU8 = AtomicU8::new(0);

/// What the page asked to show (bit 0 the first subtitle, bit 1 the
/// second), and whether the mini player hides both (bit 2).
static SHOWN: AtomicU8 = AtomicU8::new(0b011);

/// The longest font name taken.
const MAX_FONT: usize = 64;

/// mpv lays text subtitles out on a canvas this many units tall.
const CANVAS: f64 = 720.0;

/// The room libass leaves at each side of a line, in canvas units.
const SIDE: f64 = 25.0;

/// A letter of [second_ass] at `secondary-sub-scale` 1, in canvas units.
const SECOND_EM: f64 = 20.0;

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
    second_font: String,
    /// 0xRRGGBB.
    second_color: u32,
    second_opacity: f64,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: DEFAULT_FONT.into(),
            scale: 1.0,
            color: 0xff_ffff,
            opacity: 1.0,
            position: 100,
            border: 3.0,
            background: false,
            bold: false,
            second_scale: 0.9,
            second_font: DEFAULT_FONT.into(),
            second_color: 0xff_e7a8,
            second_opacity: 0.95,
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

/// The font a fresh install asks for, the same name on every system.
const DEFAULT_FONT: &str = "Microsoft YaHei";

/// [font] as libmpv is asked for it here (`PlayerSettings.fontForThisSystem`):
/// phones draw with their one Chinese face, and the default becomes the
/// system's own on macOS and Linux.
fn font_for_system(font: &str) -> String {
    if font.is_empty() {
        "sans-serif".into()
    } else if cfg!(target_os = "ios") {
        "Noto Sans SC".into()
    } else if cfg!(target_os = "android") {
        "Noto Sans CJK SC".into()
    } else if font != DEFAULT_FONT || cfg!(windows) {
        font.into()
    } else if cfg!(target_os = "macos") {
        "PingFang SC".into()
    } else {
        "Noto Sans CJK SC".into()
    }
}

/// The player subtitles are drawn in: its size in points, its video's shape,
/// and whether it is a small window (picture in picture, the mini player).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct View {
    width: f64,
    height: f64,
    aspect: f64,
    small: bool,
}

impl Default for View {
    /// A video filling a 16:9 player 720 tall, before the player is laid
    /// out (`LibassLook.standard`).
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 720.0,
            aspect: 16.0 / 9.0,
            small: false,
        }
    }
}

impl View {
    /// The view [width] by [height] points showing a picture [aspect] wide
    /// for its height (16:9 when unknown); none for an empty one.
    pub(crate) fn new(width: f64, height: f64, aspect: f64, small: bool) -> Option<Self> {
        let sized = |n: f64| n.is_finite() && (1.0..=100_000.0).contains(&n);
        (sized(width) && sized(height)).then(|| Self {
            width,
            height,
            aspect: if aspect.is_finite() && (0.1..=10.0).contains(&aspect) {
                aspect
            } else {
                16.0 / 9.0
            },
            small,
        })
    }

    /// The height of the picture fitted into the view.
    fn picture(&self) -> f64 {
        self.height.min(self.width / self.aspect)
    }

    /// How far, in percent of the canvas, subtitles go up to clear a bottom
    /// bar [bar] points tall (lib/ui/player_controls.dart `_updateLift`).
    fn lift(&self, bar: f64) -> u32 {
        let picture = self.picture().max(1.0);
        let covered = bar - (self.height - picture) / 2.0;
        if bar <= 0.0 || covered <= 0.0 {
            0
        } else {
            (covered / picture * 100.0).ceil().min(100.0) as u32
        }
    }

    /// Whether [other] looks the same: within 2 points.
    fn near(&self, other: &View) -> bool {
        (self.width - other.width).abs() < 2.0
            && (self.height - other.height).abs() < 2.0
            && (self.aspect - other.aspect).abs() < 0.01
            && self.small == other.small
    }
}

/// The subtitles' sizes in mpv's units of a 720-tall picture, so they look
/// as the Flutter subtitle view draws them in the same player.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// A letter's size (an em) at subtitle size 1.
    em: f64,
    /// `sub-margin-y`: the room under the first subtitle.
    margin: u32,
    /// `sub-border-size`.
    border: f64,
    /// The room between the two subtitles.
    gap: f64,
}

impl Style {
    /// The sizes in [view]; [by_height] sizes text as phones do, [caption]
    /// times 5.33% of the player's height, else by its area against 1080p.
    fn look(&self, view: View, by_height: bool, caption: f64) -> Look {
        let picture = view.picture();
        let unit = CANVAS / picture.max(1.0);
        let short = view.width.min(view.height);
        let scale = if by_height {
            let tall = view.height.min(view.width * 0.75);
            (tall * 0.0533 * caption).max(if view.small { 6.0 } else { 12.0 }) / 32.0
        } else if view.small {
            (short * 0.055).clamp(13.0, 32.0) / 32.0
        } else {
            (view.width * view.height / (1920.0 * 1080.0))
                .clamp(0.0, 1.0)
                .sqrt()
        };
        let padding = if view.small {
            (short / 720.0).clamp(0.3, 1.0)
        } else {
            1.0
        };
        // The view's bottom padding, less the band below the picture that
        // mpv does not draw in.
        let below = (24.0 + f64::from(100 - self.position.min(100)) * 4.0) * padding
            - ((view.height - picture) / 2.0).max(0.0);
        Look {
            em: 32.0 * scale * unit,
            margin: (below.max(0.0) * unit).round() as u32,
            border: 0.7 * self.border * unit,
            gap: 6.0 * scale * unit,
        }
    }

    /// [Style::look] for the player now.
    fn look_now(&self) -> Look {
        self.look(
            *view().read().expect("lock poisoned by a panic"),
            cfg!(any(target_os = "android", target_os = "ios")),
            SystemSettings::access().caption_scale.clamp(0.5, 3.0),
        )
    }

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
            ..Style::default()
        })
    }

    /// The mpv options for it.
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
        let font = font_for_system(&self.font);
        let look = self.look_now();
        // No box of the back colour unless asked for, whatever libmpv
        // takes the border style to be.
        let back = if self.background {
            0.67 * self.opacity
        } else {
            0.0
        };
        vec![
            ("sub-font-size", format!("{:.1}", look.em * line_ems(&font))),
            ("sub-font", font),
            ("sub-scale", format!("{:.2}", self.scale)),
            ("sub-color", mpv_color(self.color, self.opacity)),
            ("sub-border-color", mpv_color(0, self.opacity)),
            ("sub-back-color", mpv_color(0, back)),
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
            // The position setting is the room below (`sub-margin-y`); this
            // only lifts above the player's bars.
            ("sub-pos", (100 - lift_now()).to_string()),
            // As the Flutter app: over the whole player where it is the
            // canvas, sized by its height.
            ("sub-use-margins", "yes".into()),
            ("sub-ass-force-margins", "yes".into()),
            ("sub-ass-scale-with-window", "yes".into()),
            ("sub-border-size", format!("{:.1}", look.border)),
            ("sub-margin-y", look.margin.to_string()),
            // The second one's copy carries its own style, which mpv's
            // default (`strip`) would take away.
            ("secondary-sub-ass-override", "scale".into()),
            ("secondary-sub-scale", format!("{:.3}", look.em / SECOND_EM)),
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
        self.second_above(self.look_now(), main, aspect)
    }

    /// [Style::second_position] with the sizes [look].
    fn second_above(&self, look: Look, main: &str, aspect: f64) -> f64 {
        let room = (CANVAS - f64::from(look.margin)).max(1.0);
        let lines = line_count(main, look.em * self.scale, aspect).max(1) as f64;
        let height = look.em * line_ems(&font_for_system(&self.font)) * self.scale;
        let lifted = room * f64::from(100 - lift_now()) / 100.0;
        let bottom = lifted - lines * height - look.gap;
        ((bottom / room * 1000.0).floor().clamp(0.0, 1000.0)) / 10.0
    }
}

/// [Style]'s lift for the player and its bars now.
fn lift_now() -> u32 {
    let bar = match BARS.load(Ordering::Relaxed) {
        0 => 0.0,
        1 => BAR_POINTER,
        _ => BAR_TOUCH,
    };
    view().read().expect("lock poisoned by a panic").lift(bar)
}

/// The player's bars show ([up], with rows sized for fingers with [touch])
/// or not; the `sub-pos` for that.
pub(crate) fn set_bars(up: bool, touch: bool) -> u32 {
    let bars = match (up, touch) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    BARS.store(bars, Ordering::Relaxed);
    100 - lift_now()
}

/// [SHOWN] as the first and second subtitle's visibility.
fn visible(state: u8) -> (bool, bool) {
    let hidden = state & 0b100 != 0;
    (!hidden && state & 0b001 != 0, !hidden && state & 0b010 != 0)
}

/// The page asks for the first ([main]) and [second] subtitle; what shows.
pub(crate) fn ask_shown(main: bool, second: bool) -> (bool, bool) {
    let asked = u8::from(main) | u8::from(second) << 1;
    // Only the player's commands, on one thread, write this.
    let state = SHOWN.load(Ordering::SeqCst) & 0b100 | asked;
    SHOWN.store(state, Ordering::SeqCst);
    visible(state)
}

/// Whether the player [width] by [height] points, the mini player's with
/// [mini], is too small for subtitles.
fn too_small(width: f64, height: f64, mini: bool) -> bool {
    mini && width.min(height) < MINI_FROM
}

/// The player is [width] by [height] points now, in the mini player with
/// [mini]: what shows, when that changed.
pub(crate) fn mini_view(width: f64, height: f64, mini: bool) -> Option<(bool, bool)> {
    let hidden = u8::from(too_small(width, height, mini)) << 2;
    let old = SHOWN.load(Ordering::SeqCst);
    SHOWN.store(old & 0b011 | hidden, Ordering::SeqCst);
    (old & 0b100 != hidden).then(|| visible(old & 0b011 | hidden))
}

/// How many lines libass draws [text] on with letters [em] units wide in a
/// picture [aspect] wide, wrapping at spaces as it does
/// (`LibassLayout.lineCount`).
fn line_count(text: &str, em: f64, aspect: f64) -> usize {
    let room = (CANVAS * aspect.max(0.2) - 2.0 * SIDE) / em.max(1.0);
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

/// The canvas width of the styled ASS files beside downloads, 16:9.
const ASS_WIDTH: f64 = 1280.0;

/// libass sizes a font by its whole line, the subtitle view by its em: how
/// many ems a line of [font] is (`LibassLook.lineEms`).
fn line_ems(font: &str) -> f64 {
    match font.to_lowercase().as_str() {
        "microsoft yahei" | "microsoft yahei ui" | "微软雅黑" => 1.32,
        "noto sans cjk sc" | "noto sans cjk tc" | "noto sans cjk jp" | "noto sans cjk kr"
        | "noto sans sc" | "noto sans kr" | "source han sans sc" | "source han sans" => 1.448,
        "noto serif cjk sc" | "noto serif cjk tc" | "source han serif sc" => 1.438,
        "pingfang sc" | "pingfang tc" | "pingfang hk" => 1.4,
        "simhei" | "simsun" | "nsimsun" | "kaiti" | "fangsong" => 1.0,
        "segoe ui" => 1.33,
        "arial" | "liberation sans" | "helvetica" => 1.117,
        "inter" => 1.21,
        "roboto" => 1.172,
        "noto sans" => 1.519,
        "helvetica neue" => 1.193,
        "dejavu sans" | "dejavu serif" => 1.164,
        _ => 1.3,
    }
}

/// [text]'s lines broken where they fit [room] ems: CJK and other wide
/// letters anywhere, the rest at spaces, as libass cannot break text
/// written without spaces; balanced so the lines come out about as long
/// as each other (`LibassLayout.wrap`).
fn wrap(text: &str, room: f64) -> String {
    if room <= 2.0 || text.split('\n').all(|line| ems(line) <= room * 0.9) {
        return text.to_owned();
    }
    let lines_at = |width: f64| -> Vec<String> {
        let mut out = Vec::new();
        for paragraph in text.split('\n') {
            // Pieces a line may break after: a word with its space, or one
            // wide letter.
            let mut pieces: Vec<String> = Vec::new();
            let mut word = String::new();
            for c in paragraph.chars() {
                if wide(c) {
                    if !word.is_empty() {
                        pieces.push(std::mem::take(&mut word));
                    }
                    pieces.push(c.to_string());
                } else {
                    word.push(c);
                    if c == ' ' {
                        pieces.push(std::mem::take(&mut word));
                    }
                }
            }
            if !word.is_empty() {
                pieces.push(word);
            }
            let mut line = String::new();
            for piece in pieces {
                if !line.is_empty() && ems(line.trim_end()) + ems(piece.trim_end()) > width {
                    out.push(line.trim_end().to_owned());
                    line.clear();
                }
                line.push_str(&piece);
            }
            out.push(line.trim_end().to_owned());
        }
        out
    };
    let width = room * 0.92;
    let lines = lines_at(width);
    if lines.len() < 2 {
        return lines.join("\n");
    }
    let (mut narrow, mut wide_enough) = (width / lines.len() as f64, width);
    for _ in 0..10 {
        let middle = (narrow + wide_enough) / 2.0;
        if lines_at(middle).len() <= lines.len() {
            wide_enough = middle;
        } else {
            narrow = middle;
        }
    }
    lines_at(wide_enough).join("\n")
}

/// [lines] (start and end in ms, top and bottom text) as an ASS file that
/// looks as the subtitle settings make subtitles look: the first line in
/// the first subtitle's style (`Default`), the second at the second's size
/// (`Second`); lines broken where they would be shown (`styledAss`).
pub(crate) fn styled_ass(lines: &[(u64, u64, &str, &str)]) -> String {
    let look = style();
    // A 16:9 player 720 tall (`LibassLook.standard`).
    let em = 32.0 * (1280.0f64 * 720.0 / (1920.0 * 1080.0)).sqrt();
    let margin = (24.0 + f64::from(100 - look.position.min(100)) * 4.0).round();
    let family = |font: &str| {
        if font.is_empty() {
            "sans-serif".to_owned()
        } else {
            font.to_owned()
        }
    };
    let (font, second_font) = (family(&look.font), family(&look.second_font));
    let style_line = |name: &str, font: &str, scale: f64, rgb: u32, opacity: f64| {
        let edge = if look.background {
            ass_color(0, 0.67 * opacity)
        } else {
            ass_color(0, opacity)
        };
        let width = if look.background {
            em * scale * 0.12
        } else {
            0.7 * look.border * scale
        };
        let size = em * scale * line_ems(font);
        format!(
            "Style: {name},{},{size:.2},{},&H000000FF,{edge},{edge},{},0,0,0,100,100,0,0,{},{width:.2},0,2,25,25,{margin},1",
            font.replace(',', " "),
            ass_color(rgb, opacity),
            if look.bold { -1 } else { 0 },
            if look.background { 3 } else { 1 },
        )
    };
    let text =
        |line: &str, scale: f64| ass_text(line, ((ASS_WIDTH - 2.0 * SIDE) / (em * scale)).floor());
    let mut out = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\nScaledBorderAndShadow: yes\nWrapStyle: 0\n\n[V4+ Styles]\n{STYLE_FORMAT}\n{}\n{}\n\n[Events]\n{EVENT_FORMAT}\n",
        style_line("Default", &font, look.scale, look.color, look.opacity),
        style_line(
            "Second",
            &second_font,
            look.second_scale,
            look.second_color,
            look.second_opacity,
        ),
    );
    for (start, end, top, bottom) in lines {
        let mut parts = Vec::new();
        if !top.is_empty() {
            parts.push(text(top, look.scale));
        }
        if !bottom.is_empty() {
            parts.push(format!("{{\\rSecond}}{}", text(bottom, look.second_scale)));
        }
        out.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
            ass_stamp(*start),
            ass_stamp(*end),
            parts.join("\\N")
        ));
    }
    out
}

/// The second subtitle's [cues] (start and end in ms, text) as an ASS file
/// in its own look, on a canvas as wide as the player. Its letters are
/// [SECOND_EM] units, which `secondary-sub-scale` sizes to the player; with
/// a libmpv that has none (`scaled` false) they are sized here.
pub(crate) fn second_ass(cues: &[(u64, u64, &str)], scaled: bool) -> String {
    let view = *view().read().expect("lock poisoned by a panic");
    let style = style();
    style.second_copy(style.look_now(), view.width / view.height, cues, scaled)
}

impl Style {
    fn second_copy(
        &self,
        look: Look,
        aspect: f64,
        cues: &[(u64, u64, &str)],
        scaled: bool,
    ) -> String {
        let font = font_for_system(&self.second_font);
        let unit = if scaled { SECOND_EM } else { look.em };
        let size = unit * self.second_scale * line_ems(&font);
        let opacity = self.second_opacity;
        let edge = ass_color(0, if self.background { 0.67 } else { 1.0 } * opacity);
        let width = if self.background {
            unit * 0.12
        } else {
            look.border / look.em.max(1.0) * unit
        };
        let across = (CANVAS * aspect.clamp(0.3, 4.0)).round();
        let room = ((across - 2.0 * SIDE) / (look.em * self.second_scale).max(1.0)).floor();
        let mut out = format!(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: {across}\nPlayResY: 720\nScaledBorderAndShadow: yes\nWrapStyle: 0\n\n[V4+ Styles]\n{STYLE_FORMAT}\nStyle: Default,{},{size:.2},{},&H000000FF,{edge},{edge},{},0,0,0,100,100,0,0,{},{width:.2},0,2,25,25,0,1\n\n[Events]\n{EVENT_FORMAT}\n",
            font.replace(',', " "),
            ass_color(self.second_color, opacity),
            if self.bold { -1 } else { 0 },
            if self.background { 3 } else { 1 },
        );
        for (start, end, text) in cues {
            out.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                ass_stamp(*start),
                ass_stamp(*end),
                ass_text(text, room)
            ));
        }
        out
    }
}

const STYLE_FORMAT: &str = "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding";
const EVENT_FORMAT: &str =
    "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";

/// [rgb] at [opacity] as ASS's `&HAABBGGRR`.
fn ass_color(rgb: u32, opacity: f64) -> String {
    let alpha = (255.0 * (1.0 - opacity.clamp(0.0, 1.0))).round() as u32;
    format!(
        "&H{alpha:02X}{:02X}{:02X}{:02X}",
        rgb & 0xff,
        (rgb >> 8) & 0xff,
        (rgb >> 16) & 0xff
    )
}

fn ass_stamp(ms: u64) -> String {
    let cs = (ms as f64 / 10.0).round() as u64;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360_000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}

/// [line] broken to [room] ems, with ASS's own line breaks; braces would
/// open override tags.
fn ass_text(line: &str, room: f64) -> String {
    wrap(line, room)
        .replace('{', "(")
        .replace('}', ")")
        .replace("\r\n", "\\N")
        .replace('\n', "\\N")
}

/// [ass] with each Dialogue line's times (ms) mapped by [shift]; a line
/// left with no time at all is dropped (`shiftAss`).
pub(crate) fn shift_ass(ass: &str, shift: impl Fn(i64) -> i64) -> String {
    let parse = |t: &str| -> Option<i64> {
        let (h, rest) = t.trim().split_once(':')?;
        let (m, rest) = rest.split_once(':')?;
        let (s, cs) = rest.split_once('.')?;
        Some(
            ((h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?) * 60
                + s.parse::<i64>().ok()?)
                * 1000
                + cs.parse::<i64>().ok()? * 10,
        )
    };
    let stamp = |ms: i64| {
        let cs = (ms as f64 / 10.0).round() as i64;
        format!(
            "{}:{:02}:{:02}.{:02}",
            cs / 360_000,
            cs / 6000 % 60,
            cs / 100 % 60,
            cs % 100
        )
    };
    let mut out = Vec::new();
    for line in ass.split('\n') {
        if let Some(rest) = line.strip_prefix("Dialogue:") {
            let mut fields: Vec<String> = rest.split(',').map(str::to_owned).collect();
            if fields.len() > 9
                && let (Some(start), Some(end)) = (parse(&fields[1]), parse(&fields[2]))
            {
                let (from, to) = (shift(start), shift(end));
                if to <= from {
                    continue;
                }
                fields[1] = stamp(from);
                fields[2] = stamp(to);
                out.push(format!("Dialogue:{}", fields.join(",")));
                continue;
            }
        }
        out.push(line.to_owned());
    }
    out.join("\n")
}

fn view() -> &'static RwLock<View> {
    static VIEW: OnceLock<RwLock<View>> = OnceLock::new();
    VIEW.get_or_init(RwLock::default)
}

/// The player is laid out as [to] now; false when that looks as before.
pub(crate) fn set_view(to: View) -> bool {
    let mut view = view().write().expect("lock poisoned by a panic");
    let changed = !view.near(&to);
    if changed {
        *view = to;
    }
    changed
}

fn kept() -> &'static RwLock<Style> {
    static KEPT: OnceLock<RwLock<Style>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Style::default()))
}

/// The style now.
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
            second_font: std::mem::take(&mut kept.second_font),
            second_color: kept.second_color,
            second_opacity: kept.second_opacity,
            ..style
        };
        true
    }

    /// Draws the second subtitle in [font] (empty for the default), colour
    /// [color] (0xRRGGBB) at [opacity]; false, and nothing changed, when one
    /// is not offered.
    pub fn set_second_look(font: String, color: f64, opacity: f64) -> bool {
        let Some(font) = clean_font(&font) else {
            return false;
        };
        if color.fract() != 0.0
            || !(0.0..=f64::from(0xff_ffffu32)).contains(&color)
            || !(0.0..=1.0).contains(&opacity)
        {
            return false;
        }
        let mut kept = kept().write().expect("lock poisoned by a panic");
        kept.second_font = font;
        kept.second_color = color as u32;
        kept.second_opacity = opacity;
        true
    }

    /// [font] as a family name mpv may take, empty when it is none
    /// (`PlayerSettings.cleanFont`).
    pub fn clean_font(font: String) -> String {
        clean_font(&font).unwrap_or_default()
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
    fn styled_ass_breaks_long_chinese_lines_and_keeps_both_styles() {
        let long = "这是一句很长很长的中文字幕，没有空格，libass自己不会在这里换行，所以要先替它断好行再写进文件里面去";
        let long = long.repeat(2);
        let ass = styled_ass(&[(1000, 2500, long.as_str(), "Second line {x}")]);
        assert!(ass.contains("Style: Default,") && ass.contains("Style: Second,"));
        let dialogue = ass.lines().find(|l| l.starts_with("Dialogue:")).unwrap();
        assert!(dialogue.starts_with("Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,"));
        assert!(dialogue.matches("\\N").count() >= 2, "{dialogue}");
        assert!(dialogue.ends_with("{\\rSecond}Second line (x)"));
    }

    #[test]
    fn ass_times_move_and_cut_lines_go() {
        let ass = "[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,a, b\nDialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,c";
        let shifted = shift_ass(ass, |at| {
            if at >= 5000 {
                at - 3000
            } else if at > 1000 {
                1000
            } else {
                at
            }
        });
        assert_eq!(
            shifted,
            "[Events]\nDialogue: 0,0:00:02.00,0:00:03.00,Default,,0,0,0,,c"
        );
    }

    #[test]
    fn the_second_subtitle_s_copy_has_its_own_colour_and_size() {
        let style = Style::default();
        let view = View::default();
        let look = style.look(view, false, 1.0);
        let ass = style.second_copy(look, 16.0 / 9.0, &[(1000, 2500, "a {b}\nc")], true);
        // 0xFFE7A8 at 0.95, BGR in ASS.
        assert!(ass.contains("PlayResX: 1280"), "{ass}");
        assert!(ass.contains(",&H0DA8E7FF,"), "{ass}");
        assert!(ass.contains("Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,a (b)\\Nc"));
        let size = 20.0 * 0.9 * line_ems(&font_for_system(DEFAULT_FONT));
        assert!(ass.contains(&format!(",{size:.2},")), "{ass}");
        let options = style.options();
        assert!(options.contains(&("secondary-sub-ass-override", "scale".to_string())));
    }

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
        let look = style.look(View::default(), false, 1.0);
        let one = style.second_above(look, "Hello there", 16.0 / 9.0);
        let two = style.second_above(look, "Hello there\nand again", 16.0 / 9.0);
        assert!(one > two && two > 0.0, "{one} {two}");
        let long = "字".repeat(90);
        assert!(style.second_above(look, &long, 16.0 / 9.0) < one);
    }

    #[test]
    fn a_phone_sizes_subtitles_as_the_flutter_app_does() {
        // An upright iPhone's 16:9 player, 430 points wide.
        let view = View::new(430.0, 241.875, 16.0 / 9.0, false).expect("a view");
        let look = Style::default().look(view, true, 1.0);
        // 5.33% of the player's height, in units of a 720-tall picture.
        assert!((look.em - 0.0533 * 720.0).abs() < 0.01, "{look:?}");
        assert_eq!(look.margin, 71);
        assert!((look.border - 2.1 * 720.0 / 241.875).abs() < 0.01);
    }

    #[test]
    fn letters_follow_the_picture_not_a_taller_view() {
        let style = Style::default();
        let small = View::new(430.0, 241.875, 16.0 / 9.0, false).expect("a view");
        let tall = View::new(430.0, 932.0, 16.0 / 9.0, false).expect("a view");
        let (small, tall) = (style.look(small, true, 1.0), style.look(tall, true, 1.0));
        // In points: em units times the picture's height over 720. The bars
        // above and below do not make the letters larger than the picture's
        // width allows.
        let points = |look: Look| look.em * 241.875 / 720.0;
        assert!(points(tall) < points(small) * 1.4, "{small:?} {tall:?}");
        assert_eq!(tall.margin, 0);
        assert!(View::new(0.0, 10.0, 1.0, false).is_none());
    }

    #[test]
    fn the_mini_bar_draws_no_subtitles() {
        assert!(too_small(110.0, 62.0, true));
        assert!(!too_small(320.0, 180.0, true));
        assert!(!too_small(110.0, 62.0, false));
        assert_eq!(visible(0b111), (false, false));
        assert_eq!(visible(0b010), (false, true));
    }

    #[test]
    fn subtitles_clear_the_bars() {
        let view = View::new(400.0, 225.0, 16.0 / 9.0, false).expect("a view");
        assert_eq!(view.lift(0.0), 0);
        assert_eq!(view.lift(92.0), 41);
        // A bar only over the black band below the picture covers nothing.
        let tall = View::new(400.0, 800.0, 16.0 / 9.0, false).expect("a view");
        assert_eq!(tall.lift(60.0), 0);
        assert_eq!(tall.lift(400.0), 50);
    }
}
