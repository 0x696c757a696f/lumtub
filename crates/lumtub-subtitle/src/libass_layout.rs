//! How Lumtub lays subtitle text out for libass (lib/libass_layout.dart):
//! the lines a track is broken into, and the font asked for per system and
//! language (lib/player_settings.dart `fontForThisSystem`,
//! lib/android_subtitle_fonts.dart). Every function is linear in the text,
//! but [wrap], which tries ten widths to balance its lines.

use crate::caption_lines::hangul;
use crate::line_breaks::place;
use crate::subtitle_fonts::{Fonts, Stretch};

/// mpv lays text subtitles out on a canvas this many units tall.
const CANVAS: f64 = 720.0;

/// The room libass leaves at each side of a line, in canvas units.
const SIDE: f64 = 25.0;

/// The most characters of a cue measured or broken.
const MAX_CUE: usize = 2000;

/// The font a fresh install asks for, the same name on every system.
pub const DEFAULT_FONT: &str = "Microsoft YaHei";

/// How many lines libass draws [text] on with letters [em] units wide in a
/// picture [aspect] wide, wrapping at spaces as it does
/// (`LibassLayout.lineCount`).
pub fn line_count(text: &str, em: f64, aspect: f64) -> usize {
    let room = room_ems(em, aspect);
    cut(text)
        .split('\n')
        .map(|line| ems(line.trim()))
        .filter(|width| *width > 0.0)
        .map(|width| ((width / room).ceil() as usize).max(1))
        .sum()
}

/// The room of a line, in ems of letters [em] units wide, on a canvas
/// [aspect] wide for its height (`LibassLayout.roomEms`).
pub fn room_ems(em: f64, aspect: f64) -> f64 {
    (CANVAS * aspect.max(0.2) - 2.0 * SIDE) / em.max(1.0)
}

fn cut(text: &str) -> &str {
    text.char_indices()
        .nth(MAX_CUE)
        .map_or(text, |(end, _)| &text[..end])
}

/// The width of [line] in ems: a CJK letter is one, Latin ones less.
pub fn ems(line: &str) -> f64 {
    line.chars()
        .filter(|c| !no_room(*c))
        .map(|c| if wide(c) { 1.0 } else { latin(c) })
        .sum()
}

/// Zero-width and direction marks and combining marks, which take no room.
fn no_room(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
        || combining(c)
}

/// Marks drawn above, below or around the letter before them.
fn combining(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{0900}'..='\u{0903}' | '\u{093A}'..='\u{094F}'
        | '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}'
        | '\u{0EB1}' | '\u{0EB4}'..='\u{0EBC}' | '\u{0EC8}'..='\u{0ECD}'
        | '\u{102B}'..='\u{103E}' | '\u{17B4}'..='\u{17D3}' | '\u{3099}' | '\u{309A}')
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

/// Thai, Lao, Burmese and Khmer, written without spaces between words.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}')
}

/// Punctuation no line begins with.
const NOT_FIRST: &str =
    "、。，．・：；？！）］｝〉》」』】〕…‥ー々ぁぃぅぇぉっゃゅょァィゥェォッャュョ”’%,.!?:;)]}";
/// Punctuation no line ends with.
const NOT_LAST: &str = "（［｛〈《「『【〔“‘([{";

/// Whether a line may end between [before] and [after], neither a space:
/// around a wide letter, and between the letters of a script written
/// without spaces (Flutter breaks those between words, which needs a
/// dictionary; between letters with their marks here).
fn breaks(before: char, after: char) -> bool {
    if NOT_LAST.contains(before) || NOT_FIRST.contains(after) || combining(after) {
        return false;
    }
    // Korean has spaces between its words.
    if hangul(before) && hangul(after) {
        return false;
    }
    if wide(before) || wide(after) {
        return true;
    }
    // Thai and Lao vowels written before their consonant stay with it.
    unspaced(before)
        && unspaced(after)
        && !matches!(before, '\u{0E40}'..='\u{0E44}' | '\u{0EC0}'..='\u{0EC4}' | '\u{17D2}' | '\u{1039}')
}

/// [paragraph] in the pieces a line may end after: a word with its space,
/// or one wide letter with the punctuation that stays with it.
fn pieces(paragraph: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut before: Option<char> = None;
    for (at, c) in paragraph.char_indices() {
        if let Some(before) = before
            && c != ' '
            && (before == ' ' || breaks(before, c))
        {
            out.push(&paragraph[start..at]);
            start = at;
        }
        before = Some(c);
    }
    if start < paragraph.len() {
        out.push(&paragraph[start..]);
    }
    out
}

/// [text]'s lines broken where they fit [room] ems, as libass cannot break
/// text written without spaces; balanced, so the lines come out about as
/// long as each other (`LibassLayout.wrap`), two of them broken between
/// phrases. Lines that fit with room to
/// spare are left as they are.
pub fn wrap(text: &str, room: f64) -> String {
    let text = cut(text);
    if room <= 2.0 || text.split('\n').all(|line| ems(line) <= room * 0.9) {
        return text.to_owned();
    }
    let paragraphs: Vec<Vec<(&str, f64, f64)>> = text
        .split('\n')
        .map(|p| {
            pieces(p)
                .into_iter()
                .map(|piece| (piece, ems(piece), ems(piece.trim_end())))
                .collect()
        })
        .collect();
    let lines_at = |width: f64| -> Vec<String> {
        let mut out = Vec::new();
        for paragraph in &paragraphs {
            let (mut line, mut used) = (String::new(), 0.0);
            for &(piece, full, trimmed) in paragraph {
                if !line.is_empty() && used + trimmed > width {
                    out.push(line.trim_end().to_owned());
                    line.clear();
                    used = 0.0;
                }
                line.push_str(piece);
                used += full;
            }
            out.push(line.trim_end().to_owned());
        }
        out
    };
    // A little spare: libass draws in the system's font, never quite as
    // wide as measured here.
    let width = room * 0.92;
    let lines = lines_at(width);
    if lines.len() < 2 {
        return lines.join("\n");
    }
    if let [paragraph] = &paragraphs[..]
        && lines.len() == 2
        && let Some((first, second)) = halves(text, paragraph, width)
    {
        return format!("{first}\n{second}");
    }
    let (mut narrow, mut enough) = (width / lines.len() as f64, width);
    for _ in 0..10 {
        let middle = (narrow + enough) / 2.0;
        if lines_at(middle).len() <= lines.len() {
            enough = middle;
        } else {
            narrow = middle;
        }
    }
    lines_at(enough).join("\n")
}

/// [text], one paragraph in [pieces] with their widths, in two lines of at
/// most [width] ems: about as long as each other, and broken where a reader
/// pauses ([place]), which makes up for a third more on one of them.
fn halves<'a>(
    text: &'a str,
    pieces: &[(&str, f64, f64)],
    width: f64,
) -> Option<(&'a str, &'a str)> {
    let whole: f64 = pieces.iter().map(|piece| piece.1).sum();
    let (mut at, mut used) = (0, 0.0);
    let mut best = None;
    let mut most = f64::NEG_INFINITY;
    for &(piece, full, trimmed) in &pieces[..pieces.len().saturating_sub(1)] {
        let line = used + trimmed;
        at += piece.len();
        used += full;
        if line > width {
            break;
        }
        if whole - used > width {
            continue;
        }
        let (before, after) = text.split_at(at);
        let last = before.trim_end();
        let word = last.rsplit(' ').next().unwrap_or(last);
        let next = after.split(' ').next().unwrap_or(after);
        let good = place(word, next, last.len() < at) - 6.0 * (whole - 2.0 * used).abs() / whole;
        if good > most {
            (best, most) = (Some((last, after)), good);
        }
    }
    best
}

/// [cues] (start and end in ms, text) as an SRT file with the lines broken
/// at [room] ems, and the stretches [runs] gives for a text each in its font
/// family. Blank lines would end an SRT cue.
pub fn wrapped_srt(
    cues: &[(u64, u64, &str)],
    room: f64,
    runs: impl Fn(&str) -> Option<Vec<Stretch>>,
) -> String {
    let stamp = |ms: u64| {
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    };
    let mut out = String::new();
    for (i, (start, end, text)) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n",
            i + 1,
            stamp(*start),
            stamp(*end)
        ));
        let mut text = wrap(text, room);
        if let Some(runs) = runs(&text) {
            text = runs
                .iter()
                .map(|(part, family)| match family {
                    Some(family) => format!("<font face=\"{family}\">{part}</font>"),
                    None => part.clone(),
                })
                .collect();
        }
        for line in text.split('\n') {
            if !line.trim().is_empty() {
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push('\n');
    }
    out
}

/// Japanese (`ja`), Korean (`ko`) or traditional Chinese (`zh-Hant`) for a
/// language tag in one of them (as YouTube or mpv write it), whose Han
/// characters are drawn differently from simplified Chinese; none for any
/// other language (lib/appearance_settings.dart `cjkFormOf`).
pub fn cjk_form_of(language: &str) -> Option<&'static str> {
    let tag = language.to_ascii_lowercase().replace('_', "-");
    let is = |prefix: &str| {
        tag.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    };
    if is("ja") || tag == "jpn" {
        Some("ja")
    } else if is("ko") || tag == "kor" {
        Some("ko")
    } else if ["zh-hant", "zh-tw", "zh-hk", "zh-mo", "yue"]
        .iter()
        .any(|p| is(p))
    {
        Some("zh-Hant")
    } else {
        None
    }
}

/// [font] as libass is asked for it on [os] (`std::env::consts::OS`) for a
/// subtitle in [language] (empty when unknown): phones have the one face,
/// and the default font becomes one the system has with the language's
/// character forms, a Latin one for other languages.
pub fn system_font(os: &str, font: &str, language: &str) -> String {
    if font.is_empty() {
        return "sans-serif".into();
    }
    match os {
        "ios" => return "Noto Sans SC".into(),
        "android" => return "Noto Sans CJK SC".into(),
        _ if font != DEFAULT_FONT => return font.into(),
        _ => {}
    }
    let form = cjk_form_of(language);
    let chinese = language.is_empty()
        || language.to_ascii_lowercase().starts_with("zh")
        || language.eq_ignore_ascii_case("chi");
    let family = if form.is_none() && !chinese {
        match os {
            "windows" => "Segoe UI",
            "macos" => "Helvetica Neue",
            _ => "Noto Sans",
        }
    } else {
        match (os, form) {
            ("windows", Some("ja")) => "Yu Gothic UI",
            ("windows", Some("ko")) => "Malgun Gothic",
            ("windows", Some(_)) => "Microsoft JhengHei",
            ("windows", None) => DEFAULT_FONT,
            ("macos", Some("ja")) => "Hiragino Sans",
            ("macos", Some("ko")) => "Apple SD Gothic Neo",
            ("macos", Some(_)) => "PingFang TC",
            ("macos", None) => "PingFang SC",
            (_, Some("ja")) => "Noto Sans CJK JP",
            (_, Some("ko")) => "Noto Sans CJK KR",
            (_, Some(_)) => "Noto Sans CJK TC",
            (_, None) => "Noto Sans CJK SC",
        }
    };
    family.into()
}

/// The scripts whose system or bundled font has a file of its own, by
/// the script's name in [crate::subtitle_fonts].
const SCRIPT_FILES: &[&str] = &[
    "Arabic",
    "Hebrew",
    "Thai",
    "Lao",
    "Khmer",
    "Myanmar",
    "Devanagari",
    "Bengali",
    "Gujarati",
    "Gurmukhi",
    "Tamil",
    "Telugu",
    "Kannada",
    "Malayalam",
    "Sinhala",
    "Oriya",
    "Ethiopic",
    "Georgian",
    "Armenian",
    "Tibetan",
    "Mongolian",
    "Syriac",
    "Thaana",
    "NKo",
    "Tifinagh",
    "Cherokee",
    "CanadianAboriginal",
    "Yi",
    "Lisu",
    "Vai",
    "Bamum",
    "SylotiNagri",
    "Saurashtra",
    "KayahLi",
    "Javanese",
    "Cham",
    "TaiViet",
    "MeeteiMayek",
    "Limbu",
    "TaiLe",
    "NewTaiLue",
    "Buginese",
    "TaiTham",
    "Balinese",
    "Sundanese",
    "Batak",
    "Lepcha",
    "OlChiki",
    "Osage",
    "HanifiRohingya",
    "Chakma",
    "Adlam",
];

/// The fonts libass has on a phone, from the names of the files in its font
/// folder: the app's on [ios], else links to Android's
/// (`AndroidSubtitleFonts.prepareIos`, `prepare`).
pub fn phone_fonts(files: &[String], ios: bool) -> Fonts {
    let mut fonts = Fonts::default();
    let has = |prefix: &str| files.iter().any(|f| f.starts_with(prefix));
    fonts.cjk = has(if ios { "NotoSansSC-" } else { "NotoSansCJK-" });
    let latin = if ios {
        ("NotoSans-", "Noto Sans")
    } else {
        ("Roboto-", "Roboto")
    };
    fonts.latin = has(latin.0).then(|| latin.1.to_owned());
    let own = |prefix: &str, family: &'static str| {
        if has(prefix) { family } else { "Noto Sans SC" }
    };
    let cjk = if ios {
        [
            ("ja", own("NotoSansJP-", "Noto Sans JP")),
            ("ko", own("NotoSansKR-", "Noto Sans KR")),
            ("zh-Hant", own("NotoSansTC-", "Noto Sans TC")),
            ("zh", "Noto Sans SC"),
        ]
    } else {
        [
            ("ja", "Noto Sans CJK JP"),
            ("ko", "Noto Sans CJK KR"),
            ("zh-Hant", "Noto Sans CJK TC"),
            ("zh", "Noto Sans CJK SC"),
        ]
    };
    fonts.cjk_families = cjk
        .into_iter()
        .map(|(form, family)| (form.to_owned(), family.to_owned()))
        .collect();
    for script in SCRIPT_FILES {
        if let Some(file) = files.iter().find(|f| draws(f, script)) {
            fonts.families.insert((*script).to_owned(), family_of(file));
        }
    }
    fonts
}

/// Whether [file] is the plain Noto face of [script], by its name.
fn draws(file: &str, script: &str) -> bool {
    file.strip_prefix("NotoSans")
        .or_else(|| {
            file.strip_prefix("NotoSerif")
                .filter(|_| script == "Tibetan")
        })
        .or_else(|| {
            file.strip_prefix("NotoNaskh")
                .filter(|_| script == "Arabic")
        })
        .and_then(|rest| rest.strip_prefix(script))
        .is_some_and(|rest| rest.starts_with('-'))
}

/// The font for [script] among [files], and its family.
pub fn script_font<'a>(files: &'a [String], script: &str) -> Option<(&'a str, String)> {
    let file = files.iter().find(|f| draws(f, script))?;
    Some((file, family_of(file)))
}

/// "NotoNaskhArabic-Regular.ttf" is the family "Noto Naskh Arabic".
fn family_of(file: &str) -> String {
    let mut out = String::new();
    let mut lower = false;
    for c in file.split('-').next().unwrap_or(file).chars() {
        if lower && c.is_ascii_uppercase() {
            out.push(' ');
        }
        lower = c.is_ascii_lowercase();
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lines_break_between_phrases() {
        for lines in [
            "qui vivait dans un petit village\net qui un jour a commis une erreur très grave",
            "che viveva in un piccolo paese\ne che un giorno ha commesso un errore grave",
            "今天我给大家讲一个很小的村子的故事\n但是有一天村子里的人犯了一个很严重的错误",
            "그는 어느 날 아주 큰 실수를 저질렀고\n아무도 그것을 잊지 못했습니다",
            "اليوم سأحكي لكم قصة رجل كان يعيش في قرية صغيرة\nوفي يوم من الأيام ارتكب خطأ كبيرا",
        ] {
            let joined = if lines.contains("今天") { "" } else { " " };
            assert_eq!(wrap(&lines.replace('\n', joined), 31.0), lines);
        }
        // Each still fits, whatever the phrases are.
        let long =
            "a comma, then one very long rest of the line with no place to stop at all in it";
        for line in wrap(long, 24.0).split('\n') {
            assert!(ems(line) <= 24.0 * 0.92, "{line}");
        }
    }

    #[test]
    fn text_without_spaces_is_broken_into_balanced_lines() {
        let line = "这是一段没有任何空格的中文字幕文本需要换行显示。";
        let wrapped = wrap(line, 14.0);
        let lines: Vec<&str> = wrapped.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!((ems(lines[0]) - ems(lines[1])).abs() <= 1.0, "{wrapped}");
        assert_eq!(lines.concat(), line);
        assert_eq!(wrap("short line", 14.0), "short line");
    }

    #[test]
    fn punctuation_stays_with_its_letter() {
        for room in 4..12 {
            for line in wrap("他说「好的」，然后就走了。真的吗？", f64::from(room)).lines()
            {
                let first = line.chars().next().unwrap_or(' ');
                let last = line.chars().last().unwrap_or(' ');
                assert!(
                    !NOT_FIRST.contains(first) && !NOT_LAST.contains(last),
                    "{line}"
                );
            }
        }
    }

    #[test]
    fn thai_breaks_between_letters_with_their_marks() {
        let line = "สวัสดีครับยินดีต้อนรับสู่ประเทศไทย";
        let wrapped = wrap(line, 8.0);
        assert!(wrapped.lines().count() > 1);
        assert!(wrapped.lines().all(|l| !l.starts_with(combining)));
        assert_eq!(wrapped.replace('\n', ""), line);
    }

    #[test]
    fn a_track_is_written_with_its_lines_broken() {
        let cues = [(1500, 3_600_000, "one two three four\n\nfive")];
        let srt = wrapped_srt(&cues, 5.0, |_| None);
        assert!(
            srt.starts_with("1\n00:00:01,500 --> 01:00:00,000\n"),
            "{srt}"
        );
        assert!(srt.ends_with("five\n\n"), "{srt}");
        assert!(!srt.trim_end().contains("\n\n"), "{srt}");
    }

    #[test]
    fn a_line_mixing_scripts_names_the_font_of_each_stretch() {
        let files = ["NotoSansSC-Regular.otf", "NotoSans-Regular.ttf"];
        let arabic = "NotoNaskhArabic-Regular.ttf";
        let files: Vec<String> = files.iter().chain([&arabic]).map(|f| (*f).into()).collect();
        let fonts = phone_fonts(&files, true);
        let cues = [(0, 1000, "مرحبا 你好"), (1000, 2000, "مرحبا")];
        let family = Some("Noto Naskh Arabic");
        let srt = wrapped_srt(&cues, 0.0, |text| fonts.runs_against(text, "ar", family));
        assert!(
            srt.contains(
                "\n<font face=\"Noto Naskh Arabic\">مرحبا </font><font face=\"Noto Sans SC\">你好</font>\n"
            ),
            "{srt}"
        );
        assert!(srt.ends_with("\nمرحبا\n\n"), "{srt}");
    }

    #[test]
    fn the_default_font_follows_the_system_and_language() {
        let font = |os, language| system_font(os, DEFAULT_FONT, language);
        assert_eq!(font("windows", ""), "Microsoft YaHei");
        assert_eq!(font("windows", "ja"), "Yu Gothic UI");
        assert_eq!(font("macos", "zh-TW"), "PingFang TC");
        assert_eq!(font("macos", "en"), "Helvetica Neue");
        assert_eq!(font("linux", "ko"), "Noto Sans CJK KR");
        assert_eq!(font("linux", "zh-Hans"), "Noto Sans CJK SC");
        assert_eq!(font("linux", "th"), "Noto Sans");
        assert_eq!(system_font("linux", "Arial", "ja"), "Arial");
        assert_eq!(font("ios", "ja"), "Noto Sans SC");
    }

    #[test]
    fn a_phones_fonts_are_read_from_their_files() {
        let files = [
            "NotoSansSC-Regular.ttf",
            "NotoSansKR-Regular.ttf",
            "NotoSans-Regular.ttf",
            "NotoSansThai-Regular.ttf",
            "NotoNaskhArabic-Regular.ttf",
        ]
        .map(str::to_owned);
        let fonts = phone_fonts(&files, true);
        assert_eq!(
            fonts.family_for("สวัสดี", "th").as_deref(),
            Some("Noto Sans Thai")
        );
        assert_eq!(
            fonts.family_for("مرحبا", "ar").as_deref(),
            Some("Noto Naskh Arabic")
        );
        assert_eq!(
            fonts.family_for("안녕", "ko").as_deref(),
            Some("Noto Sans KR")
        );
        assert_eq!(
            fonts.family_for("Hello", "en").as_deref(),
            Some("Noto Sans")
        );
    }
}
