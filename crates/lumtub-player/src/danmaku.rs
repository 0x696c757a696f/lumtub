//! Chat messages flying across the picture (bullet chat), laid out here. The app
//! moves them at every frame of the display ([Danmaku::visible]);
//! [Danmaku::frame] writes them as ASS for libass.
//!
//! Each message gets a lane when it is added, the way niconico and
//! Bilibili lay theirs out: a lane takes a new message only once the one
//! before it has fully come in and cannot be caught up before it leaves.
//! A message no lane can take is dropped rather than drawn over another.
//! [Danmaku::frame] then writes the messages on screen at a moment as ASS
//! events with absolute positions, for an overlay [WIDTH] × [HEIGHT].
//!
//! A message with emoji is drawn by the app as a picture instead, since
//! libass draws neither pictures nor colour glyphs: it comes with its
//! measured width and a picture id, and the frame names where that picture
//! goes on a line of its own, `!id x y`, which no ASS event starts with.

use std::ffi::c_char;
use std::sync::Arc;

use serde::Deserialize;

use lumtub_ffi::{give, text};
use lumtub_subtitle::subtitle_fonts::Fonts;

pub const WIDTH: f64 = 1920.0;
pub const HEIGHT: f64 = 1080.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Text height at [HEIGHT].
    pub font_size: f64,
    /// How long a message takes to cross the picture.
    pub duration_ms: f64,
    /// The share of the picture's height lanes may use, from the top.
    pub area: f64,
    /// 0 (invisible) to 1.
    pub opacity: f64,
    /// The font family, bold.
    pub font: String,
    /// A message said again while it crosses is counted on the first one
    /// ("text ×3") instead of crossing beside it.
    pub merge: bool,
}

/// The largest count a message shows; lanes keep room for it.
const MOST_COUNTED: u32 = 999;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            font_size: 44.0,
            duration_ms: 12000.0,
            area: 0.5,
            opacity: 0.85,
            font: "Microsoft YaHei".into(),
            merge: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Message {
    pub start_ms: f64,
    pub text: String,
    /// Paid messages and stickers stand out in gold.
    #[serde(default)]
    pub paid: bool,
    /// Drawn by the app as this picture, [width] wide at [HEIGHT].
    #[serde(default)]
    pub picture: Option<u32>,
    #[serde(default)]
    pub width: Option<f64>,
}

#[derive(Debug, Clone)]
struct Placed {
    start: f64,
    width: f64,
    lane: usize,
    text: String,
    /// [text] with the font of each stretch ([Danmaku::in_fonts]).
    drawn: String,
    paid: bool,
    picture: Option<u32>,
    /// What a message said again shares with this one; empty for one that
    /// takes none (paid, a picture, or merging off).
    key: String,
    /// How many times it was said.
    count: u32,
}

impl Placed {
    /// What follows the text: its count when it was said more than once.
    fn counted(&self) -> String {
        if self.count < 2 {
            return String::new();
        }
        format!(" ×{}", self.count.min(MOST_COUNTED))
    }
}

/// What two messages saying the same share: the text without case, without
/// spaces and with a character said more than twice in a row said twice
/// ("哈哈哈哈哈", "666666" and "!!!!" as "哈哈", "66" and "!!"). One pass.
fn merge_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let (mut last, mut run) = ('\0', 0);
    let letters = text.chars().filter(|c| !c.is_whitespace());
    for c in letters.flat_map(char::to_lowercase) {
        run = if c == last { run + 1 } else { 1 };
        last = c;
        if run <= 2 {
            key.push(c);
        }
    }
    key
}

pub struct Danmaku {
    settings: Settings,
    /// By start time.
    placed: Vec<Placed>,
    /// The last message placed in each lane.
    lanes: Vec<Option<(f64, f64)>>,
    /// The fonts there are where libass has no other to fall back on
    /// (phones).
    fonts: Option<Arc<Fonts>>,
}

/// About how wide [text] is drawn at [size]: full width for CJK, kana,
/// hangul and emoji, a little over half for the rest.
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| {
            let code = c as u32;
            let wide = (0x1100..=0x115f).contains(&code)
                || (0x2e80..=0xa4cf).contains(&code)
                || (0xac00..=0xd7a3).contains(&code)
                || (0xf900..=0xfaff).contains(&code)
                || (0xfe30..=0xfe4f).contains(&code)
                || (0xff00..=0xff60).contains(&code)
                || (0xffe0..=0xffe6).contains(&code)
                || code >= 0x1f300;
            if wide {
                size
            } else if c == ' ' {
                size * 0.3
            } else {
                size * 0.6
            }
        })
        .sum()
}

/// [text] as ASS shows it literally: braces would start override tags and
/// a backslash an escape, so both are swapped for look-alikes.
pub fn literal(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '{' => '｛',
            '}' => '｝',
            '\\' => '＼',
            '\n' | '\r' => ' ',
            c => c,
        })
        .collect()
}

impl Danmaku {
    pub fn new(mut settings: Settings) -> Self {
        settings.font_size = settings.font_size.max(1.0);
        settings.duration_ms = settings.duration_ms.max(1.0);
        let line = settings.font_size * 1.25;
        let count = ((HEIGHT * settings.area.clamp(0.1, 1.0)) / line)
            .floor()
            .max(1.0) as usize;
        Danmaku {
            settings,
            placed: Vec::new(),
            lanes: vec![None; count],
            fonts: None,
        }
    }

    /// The same, where libass has [fonts] only.
    #[must_use]
    pub fn with_fonts(mut self, fonts: Option<Arc<Fonts>>) -> Self {
        self.fonts = fonts;
        self
    }

    /// [text] ([literal]) for [Danmaku::event], with the font named of each
    /// stretch the settings' one does not draw.
    pub fn in_fonts(&self, text: &str) -> String {
        let font = Some(self.settings.font.as_str());
        let runs = self
            .fonts
            .as_ref()
            .and_then(|fonts| fonts.runs_against(text, "", font));
        let Some(runs) = runs else {
            return text.to_owned();
        };
        runs.iter()
            .map(|(part, family)| match family {
                Some(family) => format!("{{\\fn{family}}}{part}"),
                None => part.clone(),
            })
            .collect()
    }

    fn speed(&self, width: f64) -> f64 {
        (WIDTH + width) / self.settings.duration_ms
    }

    /// Whether a message [width] wide starting at [start] may follow the one
    /// last placed in a lane, which started at [before] and is [before_width]
    /// wide: that one has fully come in, and leaves before this one, faster
    /// when longer, reaches the left edge.
    fn fits(&self, before: (f64, f64), start: f64, width: f64) -> bool {
        let (before_start, before_width) = before;
        let behind = self.count_room() / self.speed(before_width);
        let came_in = before_start
            + (before_width + self.settings.font_size * 0.5) / self.speed(before_width)
            + behind;
        let leaves = before_start + self.settings.duration_ms + behind;
        let reaches_left = start + WIDTH / self.speed(width);
        start >= came_in && reaches_left >= leaves
    }

    /// The room kept behind a message for the count it may come to show,
    /// which is drawn past its own width so that its pace stays the same.
    fn count_room(&self) -> f64 {
        if !self.settings.merge {
            return 0.0;
        }
        text_width(&format!(" ×{MOST_COUNTED}"), self.settings.font_size)
    }

    /// Lays [message] out. False when every lane is busy and it is dropped.
    /// With merging on, one that says what another crossing the picture
    /// says is counted on that one: looked for among the messages on
    /// screen then, never more than the lanes hold.
    pub fn add(&mut self, message: Message) -> bool {
        let text = literal(message.text.trim());
        if text.is_empty() {
            return false;
        }
        let start = message.start_ms;
        let at = self.placed.partition_point(|p| p.start <= start);
        let merges = self.settings.merge && !message.paid && message.picture.is_none();
        let key = if merges {
            merge_key(&text)
        } else {
            String::new()
        };
        if !key.is_empty() {
            let duration = self.settings.duration_ms;
            let first = self.placed[..at].partition_point(|p| p.start + duration <= start);
            if let Some(same) = self.placed[first..at].iter_mut().rfind(|p| p.key == key) {
                same.count = same.count.saturating_add(1);
                return true;
            }
        }
        let width = match (message.picture, message.width) {
            (Some(_), Some(width)) if width.is_finite() && width > 0.0 => width,
            _ => text_width(&text, self.settings.font_size),
        };
        let lane = (0..self.lanes.len())
            .find(|&i| self.lanes[i].is_none_or(|before| self.fits(before, start, width)));
        let Some(lane) = lane else { return false };
        self.lanes[lane] = Some((start, width));
        self.placed.insert(
            at,
            Placed {
                start,
                width,
                lane,
                drawn: self.in_fonts(&text),
                text,
                paid: message.paid,
                picture: message.picture,
                key,
                count: 1,
            },
        );
        true
    }

    /// Forgets messages that left the picture before [now], for a chat that
    /// keeps growing.
    pub fn forget_before(&mut self, now: f64) {
        let gone = self
            .placed
            .partition_point(|p| p.start + self.settings.duration_ms < now);
        self.placed.drain(..gone);
    }

    /// The ASS event of a message whose text is [text], its lane's top at
    /// [top] and its left edge at [x], at [HEIGHT]: the one [Danmaku::frame]
    /// writes for a message of its own, for an app that draws a message
    /// with a picture as text here and the picture beside it.
    pub fn event(&self, x: f64, top: f64, paid: bool, text: &str) -> String {
        let size = self.settings.font_size;
        let y = top + (size * 1.25 - size) / 2.0;
        let opacity = self.settings.opacity.clamp(0.0, 1.0);
        let alpha = ((1.0 - opacity) * 255.0).round() as u8;
        // A thin, lighter outline like Bilibili's, so the text reads on a
        // bright picture without a heavy dark edge around it.
        let edge = ((1.0 - opacity * 0.6) * 255.0).round() as u8;
        let border = (size / 30.0).max(1.0);
        // An override tag ends at '}' and '\\' starts the next one.
        let font: String = self
            .settings
            .font
            .chars()
            .filter(|c| !matches!(c, '{' | '}' | '\\' | '\n' | '\r'))
            .collect();
        let colour = if paid { "&H38C8FF&" } else { "&HFFFFFF&" };
        format!(
            "{{\\an7\\pos({x:.1},{y:.1})\\fn{font}\\b1\\fs{size:.0}\\bord{border:.1}\\shad0\\blur0.6\\1c{colour}\\3c&H000000&\\1a&H{alpha:02X}&\\3a&H{edge:02X}&\\4a&HFF&\\q2}}{text}\n"
        )
    }

    /// The messages on screen at [now], one ASS event or picture per line;
    /// a picture's line is `!id x y`, its top left corner at [HEIGHT], the
    /// top of its lane.
    pub fn frame(&self, now: f64) -> String {
        let duration = self.settings.duration_ms;
        let first = self.placed.partition_point(|p| p.start + duration <= now);
        let line = self.settings.font_size * 1.25;
        let mut out = String::new();
        for p in &self.placed[first..] {
            if p.start > now {
                break;
            }
            let x = WIDTH - (now - p.start) * self.speed(p.width);
            if let Some(id) = p.picture {
                out.push_str(&format!("!{id} {x:.1} {:.1}\n", p.lane as f64 * line));
                continue;
            }
            let mut text = p.drawn.clone();
            if p.count > 1 {
                // The last stretch's font may have no "×".
                if p.drawn != p.text {
                    text.push_str(&format!("{{\\fn{}}}", self.settings.font));
                }
                text.push_str(&p.counted());
            }
            out.push_str(&self.event(x, p.lane as f64 * line, p.paid, &text));
        }
        out
    }
}

impl Danmaku {
    /// The messages on screen at some moment from [from] to [to], for the
    /// app to move at every frame of the display:
    /// `[[start, width, lane, text, paid, picture], …]`, by start. One that
    /// starts at `start` is at `x = WIDTH - (now - start) * (WIDTH + width)
    /// / duration`, the top of its lane `lane * line`.
    pub fn visible(&self, from: f64, to: f64) -> String {
        let duration = self.settings.duration_ms;
        let first = self.placed.partition_point(|p| p.start + duration <= from);
        let mut out = Vec::new();
        for p in &self.placed[first..] {
            if p.start > to {
                break;
            }
            out.push(serde_json::json!([
                p.start,
                p.width,
                p.lane,
                p.text.clone() + &p.counted(),
                p.paid,
                p.picture
            ]));
        }
        serde_json::Value::Array(out).to_string()
    }
}

/// A [Danmaku] for Dart, from [Settings] as JSON. Free it with
/// `lumtub_danmaku_free`.
///
/// # Safety
/// [settings] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_danmaku_new(settings: *const u8, length: usize) -> *mut Danmaku {
    // SAFETY: `settings` points to `length` readable bytes, per this function's `# Safety`.
    let settings = serde_json::from_str(unsafe { text(settings, length) }).unwrap_or_default();
    Box::into_raw(Box::new(Danmaku::new(settings)))
}

/// Adds messages, `[{"start_ms": 0, "text": "…", "paid": false}, …]` in the
/// order they were sent, a picture's with `"picture": id, "width": w`, and
/// returns how many found a lane.
///
/// # Safety
/// [danmaku] must come from `lumtub_danmaku_new`; [messages] must point to
/// [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_danmaku_add(
    danmaku: *mut Danmaku,
    messages: *const u8,
    length: usize,
) -> u32 {
    // SAFETY: `danmaku` is null (handled below) or came from `lumtub_danmaku_new` and is not freed
    // yet, per this function's `# Safety`.
    let Some(danmaku) = (unsafe { danmaku.as_mut() }) else {
        return 0;
    };
    let messages: Vec<Message> =
        // SAFETY: `messages` points to `length` readable bytes, per this function's `# Safety`.
        serde_json::from_str(unsafe { text(messages, length) }).unwrap_or_default();
    messages.into_iter().map(|m| danmaku.add(m) as u32).sum()
}

/// The ASS events and pictures on screen at [now_ms]; forgets the ones gone when
/// [forget] is true. Free the text with `lumtub_string_free`.
///
/// # Safety
/// [danmaku] must come from `lumtub_danmaku_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_danmaku_frame(
    danmaku: *mut Danmaku,
    now_ms: f64,
    forget: bool,
) -> *mut c_char {
    // SAFETY: `danmaku` is null (handled below) or came from `lumtub_danmaku_new` and is not freed
    // yet, per this function's `# Safety`.
    let Some(danmaku) = (unsafe { danmaku.as_mut() }) else {
        return give(String::new());
    };
    if forget {
        danmaku.forget_before(now_ms);
    }
    give(danmaku.frame(now_ms))
}

/// The messages on screen at some moment from [from_ms] to [to_ms], as
/// [Danmaku::visible] lists them; forgets the ones gone before [from_ms]
/// when [forget] is true. Free the text with `lumtub_string_free`.
///
/// # Safety
/// [danmaku] must come from `lumtub_danmaku_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_danmaku_visible(
    danmaku: *mut Danmaku,
    from_ms: f64,
    to_ms: f64,
    forget: bool,
) -> *mut c_char {
    // SAFETY: `danmaku` is null (handled below) or came from `lumtub_danmaku_new` and is not freed
    // yet, per this function's `# Safety`.
    let Some(danmaku) = (unsafe { danmaku.as_mut() }) else {
        return give("[]".into());
    };
    if forget {
        danmaku.forget_before(from_ms);
    }
    give(danmaku.visible(from_ms, to_ms))
}

/// # Safety
/// [danmaku] must come from `lumtub_danmaku_new` and not be used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_danmaku_free(danmaku: *mut Danmaku) {
    if !danmaku.is_null() {
        // SAFETY: `danmaku` was just checked non-null and came from `lumtub_danmaku_new`
        // (`Box::into_raw`); the caller frees it once and does not use it after.
        drop(unsafe { Box::from_raw(danmaku) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumtub_subtitle::libass_layout::phone_fonts;

    #[test]
    fn takes_zero_sizes_and_durations() {
        let danmaku = Danmaku::new(Settings {
            font_size: 0.0,
            duration_ms: 0.0,
            ..Settings::default()
        });
        assert!(danmaku.lanes.len() < 1000);
        assert!(danmaku.speed(100.0).is_finite());
    }

    fn message(start_ms: f64, text: &str) -> Message {
        Message {
            start_ms,
            text: text.into(),
            paid: false,
            picture: None,
            width: None,
        }
    }

    #[test]
    fn a_stretch_the_font_lacks_names_one_that_has_it() {
        let files = [
            "NotoSansSC-Regular.ttf",
            "NotoSans-Regular.ttf",
            "NotoSansThai-Regular.ttf",
        ];
        let fonts = phone_fonts(&files.map(str::to_owned), true);
        let settings = Settings {
            font: "Noto Sans SC".into(),
            merge: true,
            ..Settings::default()
        };
        let mut d = Danmaku::new(settings).with_fonts(Some(Arc::new(fonts)));
        d.add(message(0.0, "你好"));
        d.add(message(0.0, "你好ไทย"));
        d.add(message(1.0, "你好ไทย"));
        let frame = d.frame(1000.0);
        assert!(frame.contains("&\\q2}你好\n"), "{frame}");
        let mixed = "{\\fnNoto Sans SC}你好{\\fnNoto Sans Thai}ไทย{\\fnNoto Sans SC} ×2\n";
        assert!(frame.contains(mixed), "{frame}");
        // Without fonts to choose from, as on a desktop, nothing is named.
        let plain = Danmaku::new(Settings::default());
        assert_eq!(plain.in_fonts("你好ไทย"), "你好ไทย");
    }

    #[test]
    fn a_message_crosses_from_the_right_edge_to_past_the_left() {
        let mut d = Danmaku::new(Settings::default());
        assert!(d.add(message(1000.0, "hello")));
        assert_eq!(d.frame(999.0), "");
        assert!(d.frame(1000.0).contains("\\pos(1920.0,"));
        let width = text_width("hello", 44.0);
        let end = d.frame(12999.0);
        let x: f64 = end
            .split("\\pos(")
            .nth(1)
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(x < -width + 1.0, "{x}");
        assert_eq!(d.frame(13000.0), "");
    }

    #[test]
    fn messages_at_once_take_lanes_down_the_picture() {
        let mut d = Danmaku::new(Settings::default());
        for i in 0..3 {
            assert!(d.add(message(0.0, &format!("m{i}"))));
        }
        let frame = d.frame(10.0);
        let ys: Vec<f64> = frame
            .lines()
            .map(|l| {
                l.split(',')
                    .nth(1)
                    .unwrap()
                    .split(')')
                    .next()
                    .unwrap()
                    .parse()
                    .unwrap()
            })
            .collect();
        assert_eq!(ys.len(), 3);
        assert!(ys[0] < ys[1] && ys[1] < ys[2]);
    }

    #[test]
    fn a_lane_is_reused_once_the_message_before_has_come_in() {
        let mut d = Danmaku::new(Settings {
            area: 0.05,
            ..Settings::default()
        });
        assert!(d.add(message(0.0, "first")));
        assert!(!d.add(message(10.0, "too soon")));
        assert!(d.add(message(3000.0, "later")));
    }

    #[test]
    fn a_message_said_again_while_it_crosses_is_counted_on_the_first() {
        let settings = Settings {
            merge: true,
            ..Settings::default()
        };
        let mut d = Danmaku::new(settings);
        assert!(d.add(message(0.0, "Hello  World")));
        assert!(d.add(message(500.0, "other")));
        assert!(d.add(message(1000.0, "hello world")));
        assert!(d.add(message(2000.0, "哈哈哈哈哈")));
        assert!(d.add(message(3000.0, "哈哈哈")));
        assert!(d.add(message(4000.0, "HELLO WORLD")));
        // A paid one and a picture always cross on their own.
        let paid = Message {
            paid: true,
            ..message(5000.0, "hello world")
        };
        assert!(d.add(paid));
        let picture = Message {
            picture: Some(1),
            width: Some(60.0),
            ..message(5000.0, "hello world")
        };
        assert!(d.add(picture));
        assert_eq!(d.placed.len(), 5);
        let frame = d.frame(6000.0);
        assert_eq!(frame.matches("Hello  World ×3\n").count(), 1);
        assert_eq!(frame.matches("哈哈哈哈哈 ×2\n").count(), 1);
        assert_eq!(frame.matches("other\n").count(), 1);
        assert_eq!(frame.matches("hello world\n").count(), 1);
        assert!(d.visible(0.0, 6000.0).contains("Hello  World ×3"));
        // The first has left: it is said anew.
        assert!(d.add(message(12500.0, "hello world")));
        assert_eq!(d.placed.len(), 6);
        assert_eq!(d.placed[5].count, 1);
    }

    #[test]
    fn merging_keeps_the_pace_and_room_for_the_count_behind_a_message() {
        let plain = Danmaku::new(Settings::default());
        let merging = Danmaku::new(Settings {
            merge: true,
            ..Settings::default()
        });
        assert_eq!(plain.count_room(), 0.0);
        let room = merging.count_room();
        assert!(room > Settings::default().font_size);
        // The one behind comes in later by the time the count's room takes.
        let width = 400.0;
        let came_in = |d: &Danmaku| {
            (0..20_000)
                .map(f64::from)
                .find(|&t| d.fits((0.0, width), t, width))
                .unwrap()
        };
        let later = came_in(&merging) - came_in(&plain);
        let expected = room / merging.speed(width);
        assert!((later - expected).abs() <= 1.0, "{later} {expected}");
        // A counted message moves as before.
        let mut d = merging;
        d.add(message(0.0, "same"));
        let before = d.placed[0].width;
        d.add(message(100.0, "same"));
        assert_eq!(d.placed[0].width, before);
    }

    #[test]
    fn without_merging_every_message_crosses() {
        let mut d = Danmaku::new(Settings::default());
        assert!(d.add(message(0.0, "same")));
        assert!(d.add(message(100.0, "same")));
        assert_eq!(d.placed.len(), 2);
        assert_eq!(d.frame(1000.0).matches("same\n").count(), 2);
    }

    #[test]
    fn a_full_picture_drops_messages_instead_of_overlapping() {
        let mut d = Danmaku::new(Settings::default());
        let lanes = d.lanes.len();
        let placed = (0..lanes + 5)
            .filter(|i| d.add(message(0.0, &format!("m{i}"))))
            .count();
        assert_eq!(placed, lanes);
    }

    #[test]
    fn override_characters_are_shown_as_text() {
        let mut d = Danmaku::new(Settings::default());
        d.add(message(0.0, "{\\b1}hi\\N"));
        let frame = d.frame(0.0);
        assert!(frame.ends_with("｛＼b1｝hi＼N\n"), "{frame}");
    }

    #[test]
    fn forgetting_keeps_what_is_still_on_screen() {
        let mut d = Danmaku::new(Settings::default());
        d.add(message(0.0, "old"));
        d.add(message(5000.0, "new"));
        d.forget_before(13000.0);
        assert_eq!(d.placed.len(), 1);
        assert!(d.frame(13000.0).contains("new"));
    }

    #[test]
    fn a_picture_is_placed_with_its_own_width_and_named_on_its_own_line() {
        let mut d = Danmaku::new(Settings::default());
        assert!(d.add(Message {
            start_ms: 0.0,
            text: ":wave: hi".into(),
            paid: false,
            picture: Some(7),
            width: Some(300.0)
        }));
        assert!(d.add(message(0.0, "plain")));
        assert_eq!(d.placed[0].width, 300.0);
        let frame = d.frame(1200.0);
        let mut lines = frame.lines();
        let x = WIDTH - 1200.0 * (WIDTH + 300.0) / 12000.0;
        assert_eq!(lines.next().unwrap(), format!("!7 {x:.1} 0.0"));
        assert!(lines.next().unwrap().starts_with("{\\an7"));
    }

    #[test]
    fn visible_lists_the_messages_on_screen_in_a_window() {
        let mut d = Danmaku::new(Settings::default());
        d.add(message(0.0, "gone"));
        d.add(message(5000.0, "on"));
        d.add(message(20000.0, "later"));
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&d.visible(13000.0, 14000.0)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], 5000.0);
        assert_eq!(rows[0][3], "on");
        assert_eq!(rows[0][4], false);
        assert!(rows[0][5].is_null());
        assert!((rows[0][1].as_f64().unwrap() - text_width("on", 44.0)).abs() < 1e-9);
        // A window reaching ahead lists what is about to come in.
        let ahead: Vec<serde_json::Value> =
            serde_json::from_str(&d.visible(13000.0, 20000.0)).unwrap();
        assert_eq!(ahead.len(), 2);
        assert_eq!(d.visible(40000.0, 41000.0), "[]");
    }
}
