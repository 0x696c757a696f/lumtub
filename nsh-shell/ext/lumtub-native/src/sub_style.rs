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
use lumtub_subtitle::libass_layout::{self, DEFAULT_FONT};
use lumtub_subtitle::subtitle_fonts::{self, Cover, Fonts, Stretch};
use nsh_core::prelude::*;
use skrifa::MetadataProvider;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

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
/// The largest letters a small window (picture in picture, the mini
/// player) gets to stay readable, in points at size 1; past it they follow
/// the window's area as in any player.
const SMALL_MOST: f64 = 18.0;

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

/// [font] as libmpv is asked for it here for a subtitle in [language].
fn font_for_system(font: &str, language: &str) -> String {
    // None is kept off Windows, where it stands for the default.
    let font = if font.is_empty() && !cfg!(windows) {
        DEFAULT_FONT
    } else {
        font
    };
    if (cfg!(target_os = "ios") || font == DEFAULT_FONT)
        && let Some(family) = crate::font_packs::cjk_family(language)
    {
        return family.to_owned();
    }
    libass_layout::system_font(std::env::consts::OS, font, language)
}

/// The track the first subtitle shows: its language, and on phones the
/// family that draws its text.
static MAIN_TRACK: RwLock<(String, Option<String>)> = RwLock::new((String::new(), None));

/// Whether libmpv draws the subtitles (Settings' libass).
static LIBASS: AtomicBool = AtomicBool::new(true);

/// Whether the second subtitle mpv draws is blurred (blurred translation in
/// picture in picture and the mini player).
static BLURRED: AtomicBool = AtomicBool::new(false);

/// How far the blur reaches, in ems (`blurEms`).
const BLUR_EMS: f64 = 0.25;

/// Blurs the second subtitle, or not; whether that changed.
pub(crate) fn set_blurred(on: bool) -> bool {
    BLURRED.swap(on, Ordering::Relaxed) != on
}

/// The family on a phone that draws [text], a subtitle in [language]: libass
/// there has no font fallback. None on desktops, or when no one font does.
fn phone_family(text: &str, language: &str) -> Option<String> {
    if !cfg!(any(target_os = "android", target_os = "ios")) {
        return None;
    }
    phone_fonts().family_for(text, language)
}

/// Whether no subtitle font draws [line], so the app has to: Android, whose
/// libass would show boxes (`libassCantDraw`). The first subtitle's line is
/// in its track's language, a second one shown as it is in none.
pub(crate) fn cant_draw(line: &str, second: bool) -> bool {
    if !cfg!(target_os = "android") || line.trim().is_empty() {
        return false;
    }
    let language = if second {
        String::new()
    } else {
        MAIN_TRACK
            .read()
            .expect("lock poisoned by a panic")
            .0
            .clone()
    };
    !phone_fonts()
        .for_lines(&[line.to_owned()], &language, false)
        .0
}

/// The font of the bullet chat (lib/danmaku.dart).
pub(crate) fn bullet_font() -> String {
    font_for_system(DEFAULT_FONT, "")
}

/// The fonts to choose from for what one font lacks, on phones, whose libass
/// falls back on none by itself.
pub(crate) fn fallbacks() -> Option<Arc<Fonts>> {
    cfg!(any(target_os = "android", target_os = "ios")).then(phone_fonts)
}

/// What gives a text in [language] in stretches, each with the family that
/// draws it, when [font] (its style's) does not draw it all: on phones, whose
/// libass has no font fallback, and on Linux for the scripts whose font was
/// downloaded.
fn runs_of(language: &str, font: Option<String>) -> impl Fn(&str) -> Option<Vec<Stretch>> {
    let phone = fallbacks();
    let families = crate::font_packs::script_families();
    move |text| match &phone {
        Some(fonts) => fonts.runs_against(text, language, font.as_deref()),
        None => subtitle_fonts::stretches_named(text, &families),
    }
}

/// The fonts a phone's libass has, read once and again after
/// [forget_fonts].
static PHONE_FONTS: Mutex<Option<Arc<Fonts>>> = Mutex::new(None);

/// The fonts libass has changed: a pack came.
#[cfg(any(target_os = "linux", target_os = "ios"))]
pub(crate) fn forget_fonts() {
    *PHONE_FONTS.lock().expect("lock poisoned by a panic") = None;
}

fn phone_fonts() -> Arc<Fonts> {
    #[cfg(target_os = "android")]
    let folder = crate::system_fonts::subtitle_folder;
    #[cfg(target_os = "ios")]
    let folder = crate::font_packs::subtitle_folder;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let folder = || None::<PathBuf>;
    let mut fonts = PHONE_FONTS.lock().expect("lock poisoned by a panic");
    let fonts = fonts.get_or_insert_with(|| {
        let files: Vec<PathBuf> = folder()
            .and_then(|f| std::fs::read_dir(f).ok())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        Arc::new(fonts_in(&files, cfg!(target_os = "ios")))
    });
    Arc::clone(fonts)
}

/// The fonts in [files], with what the Chinese, Japanese and Korean ones
/// have on [ios], where each is cut down to its language.
fn fonts_in(files: &[PathBuf], ios: bool) -> Fonts {
    let name = |file: &Path| Some(file.file_name()?.to_str()?.to_owned());
    let names: Vec<String> = files.iter().filter_map(|f| name(f)).collect();
    let mut fonts = libass_layout::phone_fonts(&names, ios);
    if !ios {
        return fonts;
    }
    for family in fonts.cjk_families.values() {
        let start = family.replace(' ', "") + "-";
        let file = files
            .iter()
            .find(|f| name(f).is_some_and(|n| n.starts_with(&start)));
        if let Some(cover) = file.and_then(|f| cover_of(f)) {
            fonts.covers.insert(family.clone(), cover);
        }
    }
    fonts
}

/// The characters the font in [file] has; none when it cannot be read, and
/// is then taken to have them all.
fn cover_of(file: &Path) -> Option<Cover> {
    let bytes = std::fs::read(file).ok()?;
    let font = skrifa::FontRef::new(&bytes).ok()?;
    Some(font.charmap().mappings().map(|(c, _)| c).collect())
}

/// The first subtitle shows a track in [language] holding [sample]: the
/// options' font follows it.
pub(crate) fn set_main_track(language: &str, sample: &str) {
    let fonts = fallbacks();
    let language = fonts
        .as_ref()
        .map_or(language, |fonts| fonts.drawn_as(sample, language));
    *MAIN_TRACK.write().expect("lock poisoned by a panic") =
        (language.to_owned(), phone_family(sample, language));
}

/// The copy of the first subtitle's [cues] (start and end in ms, text) with
/// its lines broken where they fit the player now; with libass off, as the
/// track has them, for the app to lay out.
pub(crate) fn main_copy(cues: &[(u64, u64, &str)]) -> String {
    let view = shown_view();
    let style = style();
    if !LIBASS.load(Ordering::Relaxed) {
        return libass_layout::wrapped_srt(cues, 0.0, |_| None);
    }
    let em = style.look_now().em * style.scale;
    let room = libass_layout::room_ems(em, view.canvas().lines()).floor();
    let (language, font) = MAIN_TRACK.read().expect("lock poisoned by a panic").clone();
    libass_layout::wrapped_srt(cues, room, runs_of(&language, font))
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

    /// How much of the usual room round the lines a small window has.
    fn padding(&self) -> f64 {
        if self.small {
            (self.width.min(self.height) / 720.0).clamp(0.3, 1.0)
        } else {
            1.0
        }
    }

    /// The height of the picture fitted into the view.
    fn picture(&self) -> f64 {
        self.height.min(self.width / self.aspect)
    }

    /// The canvas mpv draws subtitles on, the whole view.
    fn canvas(&self) -> Canvas {
        Canvas::of(self.width, self.height, self.aspect)
    }

    /// How far, in percent of the canvas, subtitles go up to clear a bottom
    /// bar [bar] points tall (lib/ui/player_controls.dart `_updateLift`).
    fn lift(&self, bar: f64) -> u32 {
        (bar.max(0.0) / self.height * 100.0).ceil().min(100.0) as u32
    }

    /// Whether [other] looks the same: within 2 points.
    fn near(&self, other: &View) -> bool {
        (self.width - other.width).abs() < 2.0
            && (self.height - other.height).abs() < 2.0
            && (self.aspect - other.aspect).abs() < 0.01
            && self.small == other.small
    }
}

/// What mpv draws subtitles on, bars round the picture included: its width
/// and its height for each unit of the picture's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Canvas {
    wide: f64,
    tall: f64,
    picture: f64,
}

impl Canvas {
    /// A canvas [width] by [height] with a picture [aspect] wide for its
    /// height fitted into it.
    pub(crate) fn of(width: f64, height: f64, aspect: f64) -> Self {
        let shape = width / height;
        Self {
            wide: shape.max(aspect),
            tall: (aspect / shape).max(1.0),
            picture: aspect,
        }
    }

    /// How wide the lines may be: as the picture, not the bars beside it;
    /// beside a portrait picture as in a 4:3 one, or they would break every
    /// few words.
    fn lines(&self) -> f64 {
        self.picture.max(4.0 / 3.0).min(self.wide)
    }

    /// The room left at each side of the lines, in mpv's units.
    fn side(&self) -> f64 {
        SIDE + CANVAS * (self.wide - self.lines()) / 2.0
    }
}

/// The subtitles' sizes in mpv's units of a 720-tall picture, so they look
/// as the Flutter subtitle view draws them in the same player.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// The first subtitle's letter (an em) at subtitle size 1.
    em: f64,
    /// The second subtitle's at its size 1: as large, but in a small window,
    /// which keeps each of the two readable by itself.
    second_em: f64,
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
        let by_area = (view.width * view.height / (1920.0 * 1080.0))
            .clamp(0.0, 1.0)
            .sqrt();
        // The two lines' letters at size 1, in 32 points.
        let (scale, second) = if by_height {
            let tall = view.height.min(view.width * 0.75);
            let share = (tall * 0.0533 * caption).max(if view.small { 6.0 } else { 12.0 }) / 32.0;
            (share, share)
        } else if view.small {
            // A size above 1 counts before the least one does: a line kept
            // readable in a small window need not grow over its picture, nor
            // one line over the other. Pulled large, the window shows them
            // as any player that size.
            let at = |size: f64| {
                let readable = (short * 0.055 * size.min(1.0)).clamp(13.0, SMALL_MOST);
                by_area.max(readable / 32.0 / size)
            };
            (at(self.scale), at(self.second_scale))
        } else {
            (by_area, by_area)
        };
        let padding = view.padding();
        let below = (24.0 + f64::from(100 - self.position.min(100)) * 4.0) * padding;
        Look {
            em: 32.0 * scale * unit,
            second_em: 32.0 * second * unit,
            margin: (below * unit).round() as u32,
            border: self.outline(view, scale) * unit,
            gap: 6.0 * scale * unit,
        }
    }

    /// The outline in points, of letters [scale] times 32: a small window's
    /// is thinner with them.
    fn outline(&self, view: View, scale: f64) -> f64 {
        let thin = if view.small {
            (scale * self.scale).clamp(0.4, 1.0)
        } else {
            1.0
        };
        0.7 * self.border * thin
    }

    /// [SubtitleStyle::drawn]; [by_height] and [caption] as for
    /// [Style::look].
    fn drawn_in(&self, height: f64, small: bool, by_height: bool, caption: f64) -> Vec<f64> {
        let height = height.clamp(1.0, 100_000.0);
        let Some(view) = View::new(height * 16.0 / 9.0, height, 16.0 / 9.0, small) else {
            return Vec::new();
        };
        let look = self.look(view, by_height, caption);
        let points = height / CANVAS;
        vec![
            look.em * points * self.scale,
            (24.0 + f64::from(100 - self.position.min(100)) * 4.0) * view.padding(),
            look.border * points,
            8.0 * look.em * points / 32.0,
            look.second_em * points * self.second_scale,
        ]
    }

    /// [Style::look] for the player now.
    fn look_now(&self) -> Look {
        self.look(
            shown_view(),
            cfg!(any(target_os = "android", target_os = "ios")),
            SystemSettings::access().caption_scale.clamp(0.25, 4.0),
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

    /// The family the first subtitle is drawn in now: on phones the one
    /// that draws its track's text.
    fn main_font(&self) -> String {
        let track = MAIN_TRACK.read().expect("lock poisoned by a panic");
        track
            .1
            .clone()
            .unwrap_or_else(|| font_for_system(&self.font, &track.0))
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
        let font = self.main_font();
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
            // As the Flutter app: over the whole player, the bars round the
            // picture included. Sized by the picture alone, or a player
            // taller than it would make them that much too large.
            ("sub-use-margins", "yes".into()),
            ("sub-ass-force-margins", "yes".into()),
            ("sub-scale-with-window", "no".into()),
            ("sub-ass-scale-with-window", "no".into()),
            ("sub-border-size", format!("{:.1}", look.border)),
            ("sub-margin-y", look.margin.to_string()),
            // For lines of tracks that have no copy broken to fit. 300 is
            // the most mpv takes.
            (
                "sub-margin-x",
                format!("{:.0}", shown_view().canvas().side().min(300.0)),
            ),
            // The second one's copy carries its own style, which mpv's
            // default (`strip`) would take away.
            ("secondary-sub-ass-override", "scale".into()),
            (
                "secondary-sub-scale",
                format!("{:.3}", look.second_em / SECOND_EM),
            ),
            (
                "secondary-sub-pos",
                format!("{:.1}", self.second_position("", shown_view().canvas())),
            ),
        ]
    }

    /// `secondary-sub-pos` while the first subtitle shows [main] on
    /// [canvas]: the second one's bottom just above the first one's top.
    /// mpv places the first one, a text subtitle, in the room above the
    /// margin, and the second one's ASS copy, which has no margin of its
    /// own, in the whole height (lib/libass_layout.dart
    /// `secondaryPosition`).
    pub(crate) fn second_position(&self, main: &str, canvas: Canvas) -> f64 {
        self.second_above(self.look_now(), main, canvas)
    }

    /// `secondary-sub-pos` for a copy that holds the first subtitle too,
    /// drawn invisible under its own lines: the two share one bottom edge
    /// (`secondaryPosition` with `whole`).
    pub(crate) fn under_position(&self, canvas: Canvas) -> f64 {
        let whole = (CANVAS * canvas.tall).max(1.0);
        let room = (whole - f64::from(self.look_now().margin)).max(1.0);
        let lifted = room * f64::from(100 - lift_now()) / 100.0;
        ((lifted / whole * 1000.0).floor().clamp(0.0, 1000.0)) / 10.0
    }

    /// [Style::second_position] with the sizes [look].
    fn second_above(&self, look: Look, main: &str, canvas: Canvas) -> f64 {
        let whole = (CANVAS * canvas.tall).max(1.0);
        let room = (whole - f64::from(look.margin)).max(1.0);
        let lines =
            libass_layout::line_count(main, look.em * self.scale, canvas.lines()).max(1) as f64;
        // A line is as tall as `sub-font-size` makes it.
        let height = look.em * line_ems(&self.main_font()) * self.scale;
        let lifted = room * f64::from(100 - lift_now()) / 100.0;
        let bottom = lifted - lines * height - look.gap;
        ((bottom / whole * 1000.0).floor().clamp(0.0, 1000.0)) / 10.0
    }
}

/// [Style]'s lift for the player and its bars now.
fn lift_now() -> u32 {
    let bar = match BARS.load(Ordering::Relaxed) {
        0 => 0.0,
        1 => BAR_POINTER,
        _ => BAR_TOUCH,
    };
    shown_view().lift(bar)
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
        let face = font_for_system(font, "");
        if face.is_empty() {
            "sans-serif".to_owned()
        } else {
            face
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
    let text = |line: &str, scale: f64| {
        ass_text(
            line,
            ((ASS_WIDTH - 2.0 * SIDE) / (em * scale)).floor(),
            "",
            |_| None,
        )
    };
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

/// What the second subtitle itself says of [text], its copy's line as mpv
/// gives it: the first subtitle's unseen lines come after a blank one
/// (`secondCopyOwnText`).
pub(crate) fn own_text(text: &str) -> String {
    let lines: Vec<&str> = text
        .trim()
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .collect();
    lines.join("\n")
}

/// The second subtitle's [cues] (start and end in ms, text) as an ASS file
/// in its own look, its lines no wider than the picture. Its letters are
/// [SECOND_EM] units, which `secondary-sub-scale` sizes to the player; with
/// a libmpv that has none (`scaled` false) they are sized here.
/// [under] are the first subtitle's cues, when its lines are to make the
/// room under the second one's.
pub(crate) fn second_ass(
    cues: &[(u64, u64, &str)],
    under: &[(u64, u64, &str)],
    language: &str,
    scaled: bool,
) -> String {
    let view = shown_view();
    let style = style();
    style.second_copy(
        style.look_now(),
        view.canvas(),
        cues,
        under,
        language,
        scaled,
        BLURRED.load(Ordering::Relaxed),
    )
}

impl Style {
    #[allow(clippy::too_many_arguments)]
    fn second_copy(
        &self,
        look: Look,
        canvas: Canvas,
        cues: &[(u64, u64, &str)],
        under: &[(u64, u64, &str)],
        language: &str,
        scaled: bool,
        blurred: bool,
    ) -> String {
        let sample: String = cues.iter().take(40).flat_map(|c| [c.2, "\n"]).collect();
        let fonts = fallbacks();
        let language = fonts
            .as_ref()
            .map_or(language, |fonts| fonts.drawn_as(&sample, language));
        let font = phone_family(&sample, language)
            .unwrap_or_else(|| font_for_system(&self.second_font, language));
        // An mpv without `secondary-sub-scale` sizes the copy by the first
        // subtitle's `sub-scale`, which is taken out again here.
        let unit = if scaled {
            SECOND_EM
        } else {
            look.second_em / self.scale.max(0.01)
        };
        // Canvas units in the copy's.
        let units = unit / look.second_em.max(1.0);
        let size = unit * self.second_scale * line_ems(&font);
        let opacity = self.second_opacity;
        let edge = ass_color(0, if self.background { 0.67 } else { 1.0 } * opacity);
        let width = if self.background {
            unit * 0.12
        } else {
            look.border * units
        };
        // libass fits the copy to the picture and counts its margins from the
        // player's edges.
        let across = (CANVAS * canvas.picture).round();
        let side = canvas.side().round();
        let room = |em: f64| libass_layout::room_ems(em, canvas.lines()).floor();
        let mut out = format!(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: {across}\nPlayResY: 720\nScaledBorderAndShadow: yes\nWrapStyle: 0\n\n[V4+ Styles]\n{STYLE_FORMAT}\nStyle: Default,{},{size:.2},{},&H000000FF,{edge},{edge},{},0,0,0,100,100,0,0,{},{width:.2},0,2,{side},{side},0,1\n\n[Events]\n{EVENT_FORMAT}\n",
            font.replace(',', " "),
            ass_color(self.second_color, opacity),
            if self.bold { -1 } else { 0 },
            if self.background { 3 } else { 1 },
        );
        // libass blurs the outline alone when there is one, so the letters
        // lose it and are blurred themselves.
        let blur = if blurred {
            format!("{{\\bord0\\shad0\\blur{:.1}}}", size * BLUR_EMS)
        } else {
            String::new()
        };
        let runs = runs_of(language, Some(font.clone()));
        let mut event = |start: u64, end: u64, text: &str| {
            out.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{text}\n",
                ass_stamp(start),
                ass_stamp(end),
            ));
        };
        let second_room = room(look.second_em * self.second_scale);
        let second = |text: &str| format!("{blur}{}", ass_text(text, second_room, &font, &runs));
        if under.is_empty() {
            for (start, end, text) in cues {
                event(*start, *end, &second(text));
            }
            return out;
        }
        // libass makes the room itself, in the fonts it really draws with:
        // the first subtitle's lines go under these, invisible.
        let (main_language, phone) = MAIN_TRACK.read().expect("lock poisoned by a panic").clone();
        let main_font = self.main_font();
        let main_runs = runs_of(&main_language, phone);
        let main_room = room(look.em * self.scale);
        let main_tag = format!(
            "{{\\alpha&HFF&\\fn{}\\fs{:.2}\\b{}}}",
            main_font.replace([',', '{', '}', '\\'], " "),
            look.em * units * self.scale * line_ems(&main_font),
            u8::from(self.bold),
        );
        // The room between the two, as a line that tall.
        let gap = format!("{{\\alpha&HFF&\\fs{:.2}}}\\h", look.gap * units);
        let seconds: Vec<_> = cues.iter().map(|c| (c.0, c.1, second(c.2))).collect();
        let mains: Vec<_> = under
            .iter()
            .map(|c| (c.0, c.1, ass_text(c.2, main_room, &main_font, &main_runs)))
            .collect();
        for (start, end, above, below) in stretches(&seconds, &mains) {
            if below.is_empty() {
                event(start, end, &above);
            } else {
                event(start, end, &format!("{above}\\N{gap}\\N{main_tag}{below}"));
            }
        }
        out
    }
}

/// The most cues of one list shown at once.
const AT_ONCE: usize = 8;

/// Each stretch of time in which the same lines of [above] show, with them
/// and those of [below] then, so that libass never stacks two events of one
/// file on each other. A later cue goes on top.
fn stretches(
    above: &[(u64, u64, String)],
    below: &[(u64, u64, String)],
) -> Vec<(u64, u64, String, String)> {
    let mut times: Vec<u64> = above.iter().chain(below).flat_map(|c| [c.0, c.1]).collect();
    times.sort_unstable();
    times.dedup();
    let showing = |cues: &[(u64, u64, String)]| {
        let mut order: Vec<usize> = (0..cues.len()).collect();
        order.sort_by_key(|&i| cues[i].0);
        order
    };
    let (orders, lists) = ([showing(above), showing(below)], [above, below]);
    let mut next = [0, 0];
    let mut on: [Vec<usize>; 2] = Default::default();
    let mut out: Vec<(u64, u64, String, String)> = Vec::new();
    for pair in times.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let texts = [0, 1].map(|side| {
            let (list, order) = (lists[side], &orders[side]);
            on[side].retain(|&i| list[i].1 > from);
            while let Some(&i) = order.get(next[side]).filter(|&&i| list[i].0 <= from) {
                next[side] += 1;
                if list[i].1 > from && on[side].len() < AT_ONCE {
                    on[side].push(i);
                }
            }
            let lines: Vec<&str> = on[side].iter().rev().map(|&i| list[i].2.as_str()).collect();
            lines.join("\\N")
        });
        let [top, bottom] = texts;
        if top.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 == from && last.2 == top && last.3 == bottom => last.1 = to,
            _ => out.push((from, to, top, bottom)),
        }
    }
    out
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

/// [line] broken to [room] ems, with ASS's own line breaks, and the
/// stretches [runs] gives for it each in its font family, else in [font],
/// its style's; braces would open override tags.
fn ass_text(
    line: &str,
    room: f64,
    font: &str,
    runs: impl Fn(&str) -> Option<Vec<Stretch>>,
) -> String {
    let escaped = |text: &str| {
        text.replace('{', "(")
            .replace('}', ")")
            .replace("\r\n", "\\N")
            .replace('\n', "\\N")
    };
    let line = libass_layout::wrap(line, room);
    match runs(&line) {
        Some(runs) => runs
            .iter()
            .map(|(part, family)| {
                let family = family.as_deref().unwrap_or(font);
                format!("{{\\fn{family}}}{}", escaped(part))
            })
            .collect(),
        None => escaped(&line),
    }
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

/// How the player is laid out now.
fn shown_view() -> View {
    *view().read().expect("lock poisoned by a panic")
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

    /// The lines the app draws itself in a 16:9 picture [height] points
    /// tall, or a [small] window's: the first one's letter size, the room
    /// below, the outline, the room between the two and the second one's
    /// letter size, all in points (the Flutter subtitle view's numbers).
    pub fn drawn(height: f64, small: bool) -> Vec<f64> {
        style().drawn_in(
            height,
            small,
            cfg!(any(target_os = "android", target_os = "ios")),
            SystemSettings::access().caption_scale.clamp(0.25, 4.0),
        )
    }

    /// How much of the width of a player [width] by [height] points the lines
    /// the app draws itself take at most, in percent: 88 of the picture, not
    /// of the bars beside it (the Flutter subtitle view's `lineWidthFactor`).
    /// [aspect] is the video's shape, 16:9 when unknown.
    pub fn line_share(width: f64, height: f64, aspect: f64) -> f64 {
        let canvas = View::new(width, height, aspect, false)
            .unwrap_or_default()
            .canvas();
        88.0 * canvas.lines() / canvas.wide
    }

    /// The font a line in [language] the app draws itself takes for [font]:
    /// the same family libmpv would, on a phone the system's own choice.
    pub fn face(font: String, language: String) -> String {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            return font;
        }
        // No font asked for, in a CJK language: that language's own face.
        let cjk = ["ja", "ko", "zh"].iter().any(|l| language.starts_with(l));
        let font = if font.is_empty() && cjk {
            DEFAULT_FONT
        } else {
            &font
        };
        font_for_system(font, &language)
    }

    /// Libmpv draws the subtitles ([on]) or the app does.
    pub fn set_libass(on: bool) {
        LIBASS.store(on, Ordering::Relaxed);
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
    fn an_iphones_fonts_say_what_they_lack() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let files = [
            root.join("assets/fonts/NotoSansSC-Regular.ttf"),
            root.join("ios/packaging/subtitle-fonts/NotoSansKR-Regular.otf"),
        ];
        let fonts = fonts_in(&files, true);
        let family = |text: &str, language: &str| fonts.family_for(text, language);
        assert_eq!(family("안녕하세요", "ko").as_deref(), Some("Noto Sans KR"));
        // Simplified Chinese in a Korean track, and both on two lines.
        assert_eq!(family("组织", "ko").as_deref(), Some("Noto Sans SC"));
        let runs = fonts
            .runs("안녕하세요\n组织", "ko")
            .expect("both are drawn");
        let families: Vec<&str> = runs.iter().map(|(_, family)| family.as_str()).collect();
        assert_eq!(families, ["Noto Sans KR", "Noto Sans SC"]);
        // A phone whose fonts all have everything is not read.
        assert!(fonts_in(&files, false).covers.is_empty());
    }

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

    #[cfg(target_os = "linux")]
    #[test]
    fn no_font_in_japanese_takes_a_japanese_face() {
        let face = SubtitleStyle::face(String::new(), "ja".into());
        assert_ne!(face, "sans-serif");
    }

    #[test]
    fn the_second_subtitle_s_copy_has_its_own_colour_and_size() {
        let style = Style::default();
        let view = View::default();
        let look = style.look(view, false, 1.0);
        let ass = style.second_copy(
            look,
            View::default().canvas(),
            &[(1000, 2500, "a {b}\nc")],
            &[],
            "",
            true,
            false,
        );
        // 0xFFE7A8 at 0.95, BGR in ASS.
        assert!(ass.contains("PlayResX: 1280"), "{ass}");
        assert!(ass.contains(",&H0DA8E7FF,"), "{ass}");
        assert!(ass.contains("Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,a (b)\\Nc"));
        let size = 20.0 * 0.9 * line_ems(&font_for_system(DEFAULT_FONT, ""));
        assert!(ass.contains(&format!(",{size:.2},")), "{ass}");
        let options = style.options();
        assert!(options.contains(&("secondary-sub-ass-override", "scale".to_string())));
        let blurred = style.second_copy(
            look,
            View::default().canvas(),
            &[(0, 1, "a")],
            &[],
            "",
            true,
            true,
        );
        assert!(blurred.contains(&format!(",,{{\\bord0\\shad0\\blur{:.1}}}a\n", size * 0.25)));
    }

    #[test]
    fn a_stretch_of_another_script_names_its_font() {
        let runs = |_: &str| {
            Some(vec![
                ("مرحبا ".to_owned(), Some("Noto Naskh Arabic".to_owned())),
                ("{你好}\n".to_owned(), None),
            ])
        };
        assert_eq!(
            ass_text("مرحبا {你好}", 0.0, "Noto Sans SC", runs),
            "{\\fnNoto Naskh Arabic}مرحبا {\\fnNoto Sans SC}(你好)\\N"
        );
    }

    #[test]
    fn the_app_s_own_lines_are_sized_as_the_flutter_view_s() {
        let style = Style::default();
        // A desktop's 1080-tall picture: 32 logical pixels, 24 below.
        let drawn = style.drawn_in(1080.0, false, false, 1.0);
        assert!((drawn[0] - 32.0).abs() < 0.01, "{drawn:?}");
        assert_eq!(drawn[1], 24.0);
        assert!((drawn[2] - 2.1).abs() < 0.01);
        // A phone's: 5.33% of the height.
        let drawn = style.drawn_in(242.0, false, true, 1.0);
        assert!((drawn[0] - 242.0 * 0.0533).abs() < 0.01, "{drawn:?}");
    }

    #[test]
    fn large_subtitles_stay_small_in_the_mini_player() {
        let style = Style {
            scale: 1.5,
            ..Style::default()
        };
        // The card's 180: no larger than a readable line, and the outline
        // is as thin as the letters.
        let drawn = style.drawn_in(180.0, true, false, 1.0);
        assert!((drawn[0] - 13.0).abs() < 0.01, "{drawn:?}");
        assert!(drawn[2] < 1.0, "{drawn:?}");
        let plain = Style::default().drawn_in(180.0, true, false, 1.0);
        assert!((plain[0] - 13.0).abs() < 0.01, "{plain:?}");
        let least = Style {
            scale: 0.5,
            second_scale: 0.5,
            ..Style::default()
        };
        let drawn = least.drawn_in(180.0, true, false, 1.0);
        assert!((drawn[0] - 13.0).abs() < 0.01, "{drawn:?}");
    }

    #[test]
    fn a_small_window_keeps_both_lines_readable_and_neither_over_the_other() {
        let style = Style {
            scale: 1.5,
            second_scale: 1.0,
            ..Style::default()
        };
        // In the page each has its own size, as set.
        let page = style.drawn_in(667.0, false, false, 1.0);
        assert!((page[0] / page[4] - 1.5).abs() < 0.01, "{page:?}");
        // Picture in picture as it opens: both just readable.
        let pip = style.drawn_in(280.0, true, false, 1.0);
        assert!((pip[0] - 280.0 * 0.055).abs() < 0.01, "{pip:?}");
        assert!((pip[4] - pip[0]).abs() < 0.01, "{pip:?}");
        // Pulled large they are the page's again, without a jump.
        let mut last = pip[0];
        for height in 281..=1080 {
            let now = style.drawn_in(f64::from(height), true, false, 1.0)[0];
            assert!(
                now > last - 0.001 && now < last + 0.1,
                "{height} {last} {now}"
            );
            last = now;
        }
        let large = style.drawn_in(900.0, true, false, 1.0);
        let any = style.drawn_in(900.0, false, false, 1.0);
        assert!((large[0] - any[0]).abs() < 0.01 && (large[4] - any[4]).abs() < 0.01);
        // mpv's copy of the second line holds the first one's, unseen, as
        // large as mpv draws it.
        let view = View::new(498.0, 280.0, 16.0 / 9.0, true).expect("a view");
        let look = style.look(view, false, 1.0);
        let cue = [(0, 1, "a")];
        let ass = style.second_copy(look, View::default().canvas(), &cue, &cue, "", true, false);
        let shown = look.second_em / SECOND_EM;
        let under = look.em * style.scale * line_ems(&style.main_font()) / shown;
        assert!(ass.contains(&format!("\\fs{under:.2}\\b")), "{ass}");
    }

    #[test]
    fn a_small_window_pulled_large_shows_letters_as_any_player_that_size() {
        let style = Style::default();
        let letters = |height: f64, small: bool| style.drawn_in(height, small, false, 1.0)[0];
        // Picture in picture as it opens: larger than its area gives.
        assert!((letters(280.0, true) - 280.0 * 0.055).abs() < 0.01);
        assert!(letters(280.0, true) > letters(280.0, false) * 1.5);
        // Larger, the letters stop growing, then follow the area.
        assert!((letters(562.0, true) - SMALL_MOST).abs() < 0.01);
        assert!((letters(900.0, true) - letters(900.0, false)).abs() < 0.01);
        for height in [100.0, 300.0, 500.0, 700.0, 1080.0] {
            assert!(letters(height, true) >= letters(height, false));
        }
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
        assert!(
            options
                .iter()
                .any(|(name, font)| *name == "sub-font" && !font.is_empty())
        );
        assert!(options.contains(&("sub-border-style", "background-box".to_string())));
    }

    #[test]
    fn the_second_subtitle_sits_above_the_first() {
        let style = Style::default();
        let look = style.look(View::default(), false, 1.0);
        let canvas = View::default().canvas();
        let one = style.second_above(look, "Hello there", canvas);
        let two = style.second_above(look, "Hello there\nand again", canvas);
        assert!(one > two && two > 0.0, "{one} {two}");
        let long = "字".repeat(90);
        assert!(style.second_above(look, &long, canvas) < one);
        // mpv puts the copy's bottom at that share of the whole height, the
        // first subtitle's above the margin: the copy ends the gap above
        // the first one's lines, each as tall as `sub-font-size`.
        let line = look.em * line_ems(&style.main_font()) * style.scale;
        let top = |lines: f64| CANVAS - f64::from(look.margin) - lines * line;
        for (share, lines) in [(one, 1.0), (two, 2.0)] {
            let bottom = CANVAS * share / 100.0;
            let apart = top(lines) - bottom;
            assert!((look.gap..look.gap + 1.0).contains(&apart), "{apart}");
        }
        // The same on a phone, whose margin is three times a desktop's in
        // these units, and under a video with bars above and below it.
        let phone = View::new(430.0, 242.0, 2.0, false).expect("a view");
        let look = style.look(phone, true, 1.0);
        let whole = CANVAS * phone.canvas().tall;
        let share = style.second_above(look, "Hello there", phone.canvas());
        let line = look.em * line_ems(&style.main_font()) * style.scale;
        let apart = whole - f64::from(look.margin) - line - whole * share / 100.0;
        assert!((look.gap..look.gap + 1.0).contains(&apart), "{apart}");
        // As many points above it in a player twice as tall, which is half
        // the share.
        let tall = Canvas::of(1280.0, 1440.0, 16.0 / 9.0);
        let look = style.look(View::default(), false, 1.0);
        let above = |canvas: Canvas| {
            let share = style.second_above(look, "Hello there", canvas) / 100.0;
            CANVAS * canvas.tall * (1.0 - share)
        };
        assert!((above(tall) - above(canvas)).abs() < 2.0);
    }

    #[test]
    fn a_copy_without_a_scale_of_its_own_takes_the_first_one_s_out() {
        // mpv before 0.42 sizes the second subtitle's copy by `sub-scale`.
        let style = Style {
            scale: 1.6,
            ..Style::default()
        };
        let look = style.look(View::default(), false, 1.0);
        let ass = style.second_copy(
            look,
            View::default().canvas(),
            &[(0, 1, "a")],
            &[],
            "",
            false,
            false,
        );
        let size = look.em / 1.6 * 0.9 * line_ems(&font_for_system(DEFAULT_FONT, ""));
        assert!(ass.contains(&format!(",{size:.2},")), "{ass}");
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
        // The room below is the same, under the bar below the picture.
        assert_eq!(tall.margin, small.margin);
        assert!(View::new(0.0, 10.0, 1.0, false).is_none());
    }

    #[test]
    fn lines_stay_on_the_picture_beside_black_bars() {
        // A 16:9 video on an iPhone held sideways: 764 of its 932 points.
        let wide = Canvas::of(932.0, 430.0, 16.0 / 9.0);
        assert!((wide.lines() - 16.0 / 9.0).abs() < 0.001);
        assert!((wide.side() - 165.0).abs() < 1.0, "{}", wide.side());
        let share = SubtitleStyle::line_share(932.0, 430.0, 16.0 / 9.0);
        assert!((share - 72.2).abs() < 0.1, "{share}");
        // A portrait one's lines run on into its bars, as in a 4:3 picture.
        let portrait = Canvas::of(932.0, 430.0, 9.0 / 16.0);
        assert!((portrait.lines() - 4.0 / 3.0).abs() < 0.001);
        // No bars beside the picture: the whole width.
        for (width, height, aspect) in [
            (430.0, 242.0, 16.0 / 9.0),
            (430.0, 932.0, 16.0 / 9.0),
            (932.0, 430.0, 2.39),
            (430.0, 932.0, 9.0 / 19.5),
        ] {
            let canvas = Canvas::of(width, height, aspect);
            assert!(canvas.side() < SIDE + 1.0, "{width} {height} {aspect}");
        }
        assert!((SubtitleStyle::line_share(0.0, 0.0, 0.0) - 88.0).abs() < 0.1);

        // The second subtitle's copy: a line that fits the screen but not
        // the picture is broken, with the same room at its sides.
        let view = View::new(932.0, 430.0, 16.0 / 9.0, false).expect("a view");
        let style = Style::default();
        let look = style.look(view, true, 1.0);
        let text =
            "che viveva in un piccolo paese e che un giorno ha commesso un errore molto grave";
        let ass = style.second_copy(look, wide, &[(0, 1, text)], &[], "it", true, false);
        assert!(
            ass.contains("PlayResX: 1280\n") && ass.contains(",2,165,165,0,1\n"),
            "{ass}"
        );
        assert!(ass.contains("paese\\Ne che un giorno"), "{ass}");
    }

    #[test]
    fn the_second_subtitle_says_its_own_words_only() {
        // As mpv tells a copy with the first subtitle's unseen lines.
        assert_eq!(own_text("一行\n两行\n\u{a0}\nOne line\nTwo"), "一行\n两行");
        assert_eq!(own_text("一行\n \nOne line"), "一行");
        assert_eq!(own_text("Alone"), "Alone");
        assert_eq!(own_text(""), "");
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
        let tall = View::new(400.0, 800.0, 16.0 / 9.0, false).expect("a view");
        assert_eq!(tall.lift(60.0), 8);
        assert_eq!(tall.lift(400.0), 50);
    }

    #[test]
    fn the_first_subtitle_makes_room_under_the_second() {
        let style = Style::default();
        let look = style.look(View::default(), false, 1.0);
        let ass = style.second_copy(
            look,
            View::default().canvas(),
            &[(1000, 3000, "second")],
            &[(2000, 4000, "first")],
            "",
            true,
            false,
        );
        // Alone while the first says nothing, then above its unseen line;
        // nothing of the first's shows by itself.
        assert!(
            ass.contains("0:00:01.00,0:00:02.00,Default,,0,0,0,,second\n"),
            "{ass}"
        );
        assert!(ass.contains("0:00:02.00,0:00:03.00,Default,,0,0,0,,second\\N{\\alpha&HFF&"));
        assert!(ass.contains("first\n"), "{ass}");
        assert!(!ass.contains("0:00:03.00,0:00:04.00"), "{ass}");
    }
}
