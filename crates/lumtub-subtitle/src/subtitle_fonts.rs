//! Which font draws each subtitle line where libass has no font fallback
//! (Android, iOS) or only some scripts were added beside fontconfig
//! (Linux). See lib/android_subtitle_fonts.dart for the side that gathers
//! the fonts and hands libmpv the result.
//!
//! The fonts found are the app's ([Fonts]); they come with every request,
//! so the core keeps no copy that could fall out of step. Every function is
//! one pass over the line: linear in its length.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::c_char;
use std::sync::LazyLock;

use lumtub_ffi::{give_json, outside};

/// The scripts outside Noto Sans CJK that have a font of their own, with
/// their characters, in the order they are looked for.
const SCRIPTS: &[(&str, &[(u32, u32)])] = &[
    (
        "Arabic",
        &[
            (0x0600, 0x06ff),
            (0x0750, 0x077f),
            (0x08a0, 0x08ff),
            (0xfb50, 0xfdff),
            (0xfe70, 0xfeff),
        ],
    ),
    ("Hebrew", &[(0x0590, 0x05ff), (0xfb1d, 0xfb4f)]),
    ("Thai", &[(0x0e00, 0x0e7f)]),
    ("Lao", &[(0x0e80, 0x0eff)]),
    ("Khmer", &[(0x1780, 0x17ff)]),
    ("Myanmar", &[(0x1000, 0x109f)]),
    ("Devanagari", &[(0x0900, 0x097f)]),
    ("Bengali", &[(0x0980, 0x09ff)]),
    ("Gujarati", &[(0x0a80, 0x0aff)]),
    ("Gurmukhi", &[(0x0a00, 0x0a7f)]),
    ("Tamil", &[(0x0b80, 0x0bff)]),
    ("Telugu", &[(0x0c00, 0x0c7f)]),
    ("Kannada", &[(0x0c80, 0x0cff)]),
    ("Malayalam", &[(0x0d00, 0x0d7f)]),
    ("Sinhala", &[(0x0d80, 0x0dff)]),
    ("Oriya", &[(0x0b00, 0x0b7f)]),
    ("Ethiopic", &[(0x1200, 0x139f)]),
    ("Georgian", &[(0x10a0, 0x10ff)]),
    ("Armenian", &[(0x0530, 0x058f)]),
    ("Tibetan", &[(0x0f00, 0x0fff)]),
    ("Mongolian", &[(0x1800, 0x18af)]),
    ("Syriac", &[(0x0700, 0x074f), (0x0860, 0x086f)]),
    ("Thaana", &[(0x0780, 0x07bf)]),
    ("NKo", &[(0x07c0, 0x07ff)]),
    ("Tifinagh", &[(0x2d30, 0x2d7f)]),
    ("Cherokee", &[(0x13a0, 0x13ff), (0xab70, 0xabbf)]),
    ("CanadianAboriginal", &[(0x1400, 0x167f), (0x18b0, 0x18ff)]),
    ("Yi", &[(0xa000, 0xa4cf)]),
    ("Lisu", &[(0xa4d0, 0xa4ff)]),
    ("Vai", &[(0xa500, 0xa63f)]),
    ("Bamum", &[(0xa6a0, 0xa6ff)]),
    ("SylotiNagri", &[(0xa800, 0xa82f)]),
    ("Saurashtra", &[(0xa880, 0xa8df)]),
    ("KayahLi", &[(0xa900, 0xa92f)]),
    ("Javanese", &[(0xa980, 0xa9df)]),
    ("Cham", &[(0xaa00, 0xaa5f)]),
    ("TaiViet", &[(0xaa80, 0xaadf)]),
    ("MeeteiMayek", &[(0xaae0, 0xaaff), (0xabc0, 0xabff)]),
    ("Limbu", &[(0x1900, 0x194f)]),
    ("TaiLe", &[(0x1950, 0x197f)]),
    ("NewTaiLue", &[(0x1980, 0x19df)]),
    ("Buginese", &[(0x1a00, 0x1a1f)]),
    ("TaiTham", &[(0x1a20, 0x1aaf)]),
    ("Balinese", &[(0x1b00, 0x1b7f)]),
    ("Sundanese", &[(0x1b80, 0x1bbf), (0x1cc0, 0x1ccf)]),
    ("Batak", &[(0x1bc0, 0x1bff)]),
    ("Lepcha", &[(0x1c00, 0x1c4f)]),
    ("OlChiki", &[(0x1c50, 0x1c7f)]),
    ("Osage", &[(0x104b0, 0x104ff)]),
    ("HanifiRohingya", &[(0x10d00, 0x10d3f)]),
    ("Chakma", &[(0x11100, 0x1114f)]),
    ("Adlam", &[(0x1e900, 0x1e95f)]),
];

fn within(c: char, ranges: &[(u32, u32)]) -> bool {
    let c = c as u32;
    ranges.iter().any(|&(from, to)| (from..=to).contains(&c))
}

/// The script of [SCRIPTS] [c] belongs to.
fn script_of(c: char) -> Option<&'static str> {
    SCRIPTS
        .iter()
        .find(|(_, ranges)| within(c, ranges))
        .map(|(name, _)| *name)
}

fn is_letter(c: char) -> bool {
    static LETTER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\p{L}").expect("a constant pattern compiles"));
    let mut buffer = [0; 4];
    LETTER.is_match(c.encode_utf8(&mut buffer))
}

fn is_kana(c: char) -> bool {
    within(c, &[(0x3040, 0x30ff)])
}

fn is_hangul(c: char) -> bool {
    within(c, &[(0xac00, 0xd7af), (0x1100, 0x11ff), (0x3130, 0x318f)])
}

/// Chinese, Japanese or Korean characters, which the Latin font lacks.
fn is_cjk_text(c: char) -> bool {
    within(
        c,
        &[
            (0x1100, 0x11ff),
            (0x2e80, 0x9fff),
            (0xac00, 0xd7af),
            (0xf900, 0xfaff),
            (0xff00, 0xffef),
            (0x20000, 0x3ffff),
        ],
    )
}

/// Letters Noto Sans CJK or the Latin font has: Latin, Greek, Cyrillic,
/// Chinese, Japanese and Korean.
fn is_drawn_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || within(
            c,
            &[
                (0x00aa, 0x052f),
                (0x1d00, 0x1fff),
                (0x1100, 0x11ff),
                (0x2e80, 0x9fff),
                (0xa960, 0xa97f),
                (0xac00, 0xd7ff),
                (0xf900, 0xfaff),
                (0xff00, 0xffef),
                (0x20000, 0x3ffff),
            ],
        )
}

/// A letter or mark the bundled Noto Sans SC has no glyph for: shaping
/// would draw ś there as s plus a lone accent, and ł as a box.
fn is_beyond_cjk(c: char) -> bool {
    const IN_CJK: &[(u32, u32)] = &[
        (0x00a0, 0x0103),
        (0x0110, 0x0113),
        (0x011a, 0x011b),
        (0x0128, 0x012b),
        (0x0143, 0x0144),
        (0x0147, 0x0148),
        (0x014c, 0x014f),
        (0x0152, 0x0153),
        (0x0168, 0x016d),
        (0x0192, 0x0192),
        (0x01a0, 0x01a1),
        (0x01af, 0x01b0),
        (0x01cd, 0x01dc),
        (0x01f8, 0x01f9),
        (0x0251, 0x0251),
        (0x0261, 0x0261),
        (0x02bb, 0x02bb),
        (0x02c7, 0x02c7),
        (0x02c9, 0x02cb),
        (0x02d9, 0x02d9),
        (0x02ea, 0x02eb),
        (0x0391, 0x03a1),
        (0x03a3, 0x03a9),
        (0x03b1, 0x03c9),
        (0x0401, 0x0401),
        (0x0410, 0x044f),
        (0x0451, 0x0451),
        (0x1e3e, 0x1e3f),
        (0x1ea0, 0x1ef9),
    ];
    within(c, &[(0x00a0, 0x052f), (0x1d00, 0x1fff)]) && !within(c, IN_CJK)
}

/// Latin, Greek and Cyrillic letters, digits, the usual punctuation and
/// currency signs, all of which the Latin font has.
fn is_latin_only(c: char) -> bool {
    // As JavaScript's `\s`, which the Dart side used.
    let space = matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    );
    space
        || within(
            c,
            &[
                (0x20, 0x7e),
                (0x00a0, 0x024f),
                (0x0370, 0x0377),
                (0x037a, 0x037f),
                (0x0384, 0x038a),
                (0x038c, 0x038c),
                (0x038e, 0x03a1),
                (0x03a3, 0x03e1),
                (0x03f0, 0x052f),
                (0x1e00, 0x1eff),
                (0x2010, 0x2027),
                (0x2030, 0x203a),
                (0x20a0, 0x20bf),
            ],
        )
}

/// The Chinese, Japanese and Korean characters one font has: a bit for each
/// code point up to the last Han one, 32 KB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover(Vec<u64>);

impl Cover {
    /// Where [is_cjk_text]'s characters end.
    const END: u32 = 0x40000;

    fn place(c: u32) -> (usize, u64) {
        ((c / 64) as usize, 1 << (c % 64))
    }

    fn has(&self, c: char) -> bool {
        let (word, bit) = Self::place(c as u32);
        self.0.get(word).is_some_and(|bits| bits & bit != 0)
    }
}

impl FromIterator<u32> for Cover {
    /// Those of a font with these code points.
    fn from_iter<I: IntoIterator<Item = u32>>(points: I) -> Self {
        let mut bits = vec![0; (Self::END / 64) as usize];
        for point in points.into_iter().filter(|p| *p < Self::END) {
            let (word, bit) = Self::place(point);
            bits[word] |= bit;
        }
        Self(bits)
    }
}

/// The fonts the app found, as lib/android_subtitle_fonts.dart keeps them.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Fonts {
    /// The family for each script of [SCRIPTS] whose font was found.
    pub families: HashMap<String, String>,
    /// Whether Noto Sans CJK (or the app's Noto Sans SC) was found.
    pub cjk: bool,
    /// The family for the Latin, Greek and Cyrillic letters the CJK font
    /// lacks.
    pub latin: Option<String>,
    /// The family drawing Chinese, Japanese and Korean as each language
    /// writes it: `ja`, `ko`, `zh-Hant` and `zh`.
    pub cjk_families: HashMap<String, String>,
    /// What each of [Fonts::cjk_families] has, where they differ: on iOS each
    /// is a font cut down to its own language. One not in here has them all.
    #[serde(skip)]
    pub covers: HashMap<String, Cover>,
}

/// What kind a character is for the font choice: a script of [SCRIPTS],
/// Chinese, Japanese or Korean, any other letter, or none (spaces, digits,
/// punctuation), which goes with its neighbours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Script(&'static str),
    Cjk,
    Letter,
}

fn kind_of(c: char) -> Option<Kind> {
    if let Some(script) = script_of(c) {
        return Some(Kind::Script(script));
    }
    if is_cjk_text(c) || is_kana(c) {
        return Some(Kind::Cjk);
    }
    is_letter(c).then_some(Kind::Letter)
}

/// [text] in pieces of one kind each; what has no kind joins the piece
/// before it, or the first one.
fn pieces(text: &str) -> Vec<(String, Option<Kind>)> {
    let mut pieces: Vec<(String, Option<Kind>)> = Vec::new();
    for c in text.chars() {
        let kind = kind_of(c);
        match pieces.last_mut() {
            Some(last) if kind.is_none() || last.1.is_none() || last.1 == kind => {
                // Leading spaces or punctuation take the first letters' kind.
                if last.1.is_none() {
                    last.1 = kind;
                }
                last.0.push(c);
            }
            _ => pieces.push((c.to_string(), kind)),
        }
    }
    pieces
}

/// Adds [part], drawn by [family], to the stretches in [out].
fn push_run(out: &mut Vec<(String, String)>, part: &str, family: String) {
    match out.last_mut() {
        Some(last) if last.1 == family => last.0.push_str(part),
        _ => out.push((part.to_owned(), family)),
    }
}

/// The forms Chinese, Japanese and Korean are drawn in, the font with the
/// most characters first.
const FORMS: [&str; 4] = ["zh", "zh-Hant", "ja", "ko"];

/// The form [text] is drawn in, for subtitles in [language]: Han characters
/// have the shapes of the language read.
fn form_of(text: &str, language: &str) -> &'static str {
    const TRADITIONAL: [&str; 4] = ["zh-Hant", "zh-TW", "zh-HK", "zh-MO"];
    if text.chars().any(is_kana) || language.starts_with("ja") {
        "ja"
    } else if text.chars().any(is_hangul) || language.starts_with("ko") {
        "ko"
    } else if TRADITIONAL.iter().any(|t| language.starts_with(t)) {
        "zh-Hant"
    } else {
        "zh"
    }
}

impl Fonts {
    /// How many of the Chinese, Japanese and Korean characters of [text]
    /// [family] has not got.
    fn lacking(&self, family: &str, text: &str) -> usize {
        self.covers.get(family).map_or(0, |cover| {
            text.chars()
                .filter(|c| is_cjk_text(*c) && !cover.has(*c))
                .count()
        })
    }

    /// The family of [form], or of another one when that one lacks some of
    /// [text]; none when each lacks some.
    fn cjk_family(&self, text: &str, form: &str) -> Option<String> {
        std::iter::once(form)
            .chain(FORMS)
            .filter_map(|form| self.cjk_families.get(form))
            .find(|family| self.lacking(family, text) == 0)
            .cloned()
    }

    /// The language to draw a track by that is said to be in [language] and
    /// holds [sample]: simplified Chinese when it is written in that, as a
    /// track named Chinese (Taiwan) can be, else [language]. A few characters
    /// the font of [language] lacks do not count.
    #[must_use]
    pub fn drawn_as<'a>(&self, sample: &str, language: &'a str) -> &'a str {
        let lacking = |form: &str| {
            self.cjk_families
                .get(form)
                .map_or(0, |family| self.lacking(family, sample))
        };
        let own = lacking(form_of(sample, language));
        let all = sample.chars().filter(|c| is_cjk_text(*c)).count();
        if own * 10 > all && lacking("zh") < own {
            "zh"
        } else {
            language
        }
    }

    /// [text], which no one family draws, with the family of each stretch of
    /// Chinese, Japanese and Korean: by line, as two languages on two lines
    /// are, then by character. One no font has goes with its neighbours.
    fn cjk_runs(&self, text: &str, language: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for line in text.split_inclusive('\n') {
            let form = form_of(line, language);
            if let Some(family) = self.cjk_family(line, form) {
                out.push((line.to_owned(), family));
                continue;
            }
            let mut buffer = [0; 4];
            for c in line.chars() {
                let c = c.encode_utf8(&mut buffer);
                let family = self
                    .cjk_family(c, form)
                    .or_else(|| self.cjk_families.get(form).cloned())
                    .unwrap_or_default();
                push_run(&mut out, c, family);
            }
        }
        out
    }

    /// The one family that draws all of [text], for subtitles in
    /// [language]; none when no one family can.
    pub fn family_for(&self, text: &str, language: &str) -> Option<String> {
        let mut needed: Vec<&str> = Vec::new();
        let mut other = String::with_capacity(text.len());
        for c in text.chars() {
            match script_of(c) {
                Some(script) if !needed.contains(&script) => needed.push(script),
                Some(_) => {}
                None => other.push(c),
            }
        }
        // The CJK font also has Latin, Greek and Cyrillic; a script font
        // has none of them, so a line mixing the two cannot be drawn in one.
        let rest = other.chars().any(is_letter);
        if needed.len() > 1 || (needed.len() == 1 && rest) {
            return None;
        }
        if let [script] = needed[..] {
            return self.families.get(script).cloned();
        }
        let has = |test: fn(char) -> bool| text.chars().any(test);
        // Without the CJK font only Latin, Greek and Cyrillic lines have one.
        if !self.cjk {
            return if has(is_cjk_text) || has(is_kana) || has(is_hangul) {
                None
            } else {
                self.latin.clone()
            };
        }
        // A letter of a script no font here has (Tibetan, Mongolian...).
        if other.chars().any(|c| !is_drawn_letter(c) && is_letter(c)) {
            return None;
        }
        // Polish, Czech, Vietnamese, Ukrainian and the like: the Latin font,
        // unless the text has Chinese too, which that one lacks.
        if other.chars().any(is_beyond_cjk) {
            return if has(is_cjk_text) {
                None
            } else {
                self.latin.clone()
            };
        }
        // English, French, Russian and the like: the Latin font, whose
        // quotes and dashes are as narrow as the letters.
        if self.latin.is_some() && text.chars().all(is_latin_only) && has(is_letter) {
            return self.latin.clone();
        }
        self.cjk_family(text, form_of(text, language))
    }

    /// [text] in stretches each drawn whole by one family; none when some
    /// letter has no font here. Spaces, digits and punctuation go with the
    /// stretch before them.
    pub fn runs(&self, text: &str, language: &str) -> Option<Vec<(String, String)>> {
        if let Some(whole) = self.family_for(text, language) {
            return Some(vec![(text.to_owned(), whole)]);
        }
        let mut out: Vec<(String, String)> = Vec::new();
        for (part, kind) in pieces(text) {
            match self.family_for(&part, language) {
                None if kind.is_none() => {
                    // Only spaces or punctuation: drawn in the stretch before.
                    if let Some(last) = out.last_mut() {
                        last.0.push_str(&part);
                    }
                }
                None if kind == Some(Kind::Cjk) && self.cjk && !self.cjk_families.is_empty() => {
                    for (part, family) in self.cjk_runs(&part, language) {
                        push_run(&mut out, &part, family);
                    }
                }
                None => return None,
                Some(family) => push_run(&mut out, &part, family),
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// [text] in stretches ([Fonts::runs]) when another family than [font],
    /// its style's, draws some of it; none when it is drawn as it is.
    pub fn runs_against(
        &self,
        text: &str,
        language: &str,
        font: Option<&str>,
    ) -> Option<Vec<Stretch>> {
        let runs = self.runs(text, language)?;
        runs.iter()
            .any(|(_, family)| Some(family.as_str()) != font)
            .then(|| named(runs))
    }

    /// For the lines libmpv shows (the main subtitle's first): whether
    /// libmpv can draw them, and the family of the main one. With
    /// [together] the second line is drawn in the main one's style, so one
    /// family must draw both.
    pub fn for_lines(
        &self,
        lines: &[String],
        language: &str,
        together: bool,
    ) -> (bool, Option<String>) {
        let main = lines.first().map_or("", |l| l.trim());
        let rest: Vec<&str> = lines
            .iter()
            .skip(1)
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        if together {
            let second = rest.join("\n");
            if second.is_empty() {
                return self.for_lines(&[main.to_owned()], language, false);
            }
            let both_text = if main.is_empty() {
                second.clone()
            } else {
                format!("{main}\n{second}")
            };
            if let Some(both) = self.family_for(&both_text, language) {
                return (true, Some(both));
            }
            // A main line mixing scripts is in stretches in Lumtub's copy,
            // each naming its font: the style's font is the second one's.
            let own = self.family_for(&second, language);
            let main_apart = self.family_for(main, language).is_none()
                && self.runs(main, language).is_some_and(|r| r.len() > 1);
            return match own {
                Some(own) if main_apart => (true, Some(own)),
                _ => (false, None),
            };
        }
        let family = if main.is_empty() {
            None
        } else {
            self.family_for(main, language)
        };
        let fits = |line: &str, whole: Option<&String>, language: &str| {
            whole.is_some() || self.runs(line, language).is_some()
        };
        let drawable = (main.is_empty() || fits(main, family.as_ref(), language))
            && rest
                .iter()
                .all(|l| fits(l, self.family_for(l, "").as_ref(), ""));
        (drawable, family)
    }
}

/// The scripts of [SCRIPTS] in [text], each with the first of its
/// characters.
pub fn scripts_in(text: &str) -> Vec<(&'static str, u32)> {
    let mut found: Vec<(&'static str, u32)> = Vec::new();
    for c in text.chars() {
        if let Some(script) = script_of(c)
            && !found.iter().any(|(s, _)| *s == script)
        {
            found.push((script, c as u32));
        }
    }
    found
}

/// [text] in stretches, those in a script of [families] marked with its
/// family and the rest with none: where libass finds fonts by itself
/// (fontconfig on Linux) and only [families] were added beside them.
pub fn stretches(text: &str, families: &HashMap<String, String>) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for (part, kind) in pieces(text) {
        let family = match kind {
            Some(Kind::Script(script)) => families.get(script).cloned(),
            _ => None,
        };
        match out.last_mut() {
            Some(last) if last.1 == family || kind.is_none() => last.0.push_str(&part),
            _ => out.push((part, family)),
        }
    }
    out
}

/// [stretches] of a text that has one in a script of [families].
pub fn stretches_named(text: &str, families: &HashMap<String, String>) -> Option<Vec<Stretch>> {
    if families.is_empty() {
        return None;
    }
    let runs = stretches(text, families);
    runs.iter()
        .any(|(_, family)| family.is_some())
        .then_some(runs)
}

fn named(runs: Vec<(String, String)>) -> Vec<Stretch> {
    runs.into_iter()
        .map(|(text, family)| (text, Some(family)))
        .collect()
}

/// The longest line read; a subtitle line is short.
const MAX_LINE: usize = 64 << 10;

/// The most lines one request reads; a long video's track has a few
/// thousand.
const MAX_LINES: usize = 100_000;

/// What Dart asks (see [answer]).
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    FamilyFor {
        fonts: Fonts,
        text: String,
        #[serde(default)]
        language: String,
    },
    Runs {
        fonts: Fonts,
        text: String,
        #[serde(default)]
        language: String,
    },
    ForLines {
        fonts: Fonts,
        lines: Vec<String>,
        #[serde(default)]
        language: String,
        #[serde(default)]
        together: bool,
    },
    ScriptsIn {
        text: String,
    },
    Stretches {
        text: String,
        families: HashMap<String, String>,
    },
    Lines {
        #[serde(default)]
        fonts: Fonts,
        lines: Vec<String>,
        #[serde(default)]
        language: String,
        mode: LinesMode,
        /// For [LinesMode::Against]: the family the line's style names.
        #[serde(default)]
        font: Option<String>,
        /// For [LinesMode::Stretches]: the scripts' added families.
        #[serde(default)]
        families: HashMap<String, String>,
    },
}

/// A stretch of a line with the family drawing it, if one is set.
pub type Stretch = (String, Option<String>);

/// Which stretches [lines_runs] gives for each line.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum LinesMode {
    /// A line no one family draws, in its stretches (Android, iOS).
    Mixed,
    /// A line some of which another family than the style's draws.
    Against,
    /// A line with a stretch in a script of the added families (Linux).
    Stretches,
}

/// The stretches of each of [lines] by [mode], none for a line drawn as it
/// is: one call for a whole track, linear in its length.
pub fn lines_runs(
    fonts: &Fonts,
    lines: &[String],
    language: &str,
    mode: LinesMode,
    font: Option<&str>,
    families: &HashMap<String, String>,
) -> Vec<Option<Vec<Stretch>>> {
    lines
        .iter()
        .map(|line| match mode {
            LinesMode::Mixed => {
                if fonts.family_for(line, language).is_some() {
                    return None;
                }
                fonts
                    .runs(line, language)
                    .filter(|runs| runs.len() > 1)
                    .map(named)
            }
            LinesMode::Against => fonts.runs_against(line, language, font),
            LinesMode::Stretches => stretches_named(line, families),
        })
        .collect()
}

#[derive(Serialize)]
struct Run {
    text: String,
    family: Option<String>,
}

/// The answer to [request] as JSON: `{family}` for `familyFor`, `{runs:
/// [{text, family}] | null}` for `runs` and `stretches`, `{drawable, main}`
/// for `forLines`, `{scripts: {script: code point}}` for `scriptsIn`,
/// `{lines: [[{text, family}] | null]}` for `lines`; `{}`
/// when it does not read or a line is longer than [MAX_LINE].
pub fn answer(request: &str) -> serde_json::Value {
    use serde_json::json;
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return json!({});
    };
    let too_long = |text: &str| text.len() > MAX_LINE;
    match ask {
        Ask::FamilyFor {
            fonts,
            text,
            language,
        } if !too_long(&text) => {
            json!({ "family": fonts.family_for(&text, &language) })
        }
        Ask::Runs {
            fonts,
            text,
            language,
        } if !too_long(&text) => {
            let runs = fonts.runs(&text, &language).map(|runs| {
                runs.into_iter()
                    .map(|(text, family)| Run {
                        text,
                        family: Some(family),
                    })
                    .collect::<Vec<_>>()
            });
            json!({ "runs": runs })
        }
        Ask::ForLines {
            fonts,
            lines,
            language,
            together,
        } if !lines.iter().any(|l| too_long(l)) => {
            let (drawable, main) = fonts.for_lines(&lines, &language, together);
            json!({ "drawable": drawable, "main": main })
        }
        Ask::ScriptsIn { text } if !too_long(&text) => {
            let scripts: serde_json::Map<String, serde_json::Value> = scripts_in(&text)
                .into_iter()
                .map(|(script, code)| (script.to_owned(), json!(code)))
                .collect();
            json!({ "scripts": scripts })
        }
        Ask::Stretches { text, families } if !too_long(&text) => {
            let runs: Vec<Run> = stretches(&text, &families)
                .into_iter()
                .map(|(text, family)| Run { text, family })
                .collect();
            json!({ "runs": runs })
        }
        Ask::Lines {
            fonts,
            lines,
            language,
            mode,
            font,
            families,
        } if lines.len() <= MAX_LINES && !lines.iter().any(|l| too_long(l)) => {
            let read: Vec<Option<Vec<Run>>> =
                lines_runs(&fonts, &lines, &language, mode, font.as_deref(), &families)
                    .into_iter()
                    .map(|runs| {
                        runs.map(|runs| {
                            runs.into_iter()
                                .map(|(text, family)| Run { text, family })
                                .collect()
                        })
                    })
                    .collect();
            json!({ "lines": read })
        }
        _ => json!({}),
    }
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_subtitle_fonts(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn android() -> Fonts {
        Fonts {
            families: HashMap::from([
                ("Devanagari".to_owned(), "Noto Sans Devanagari".to_owned()),
                ("Arabic".to_owned(), "Noto Naskh Arabic".to_owned()),
            ]),
            cjk: true,
            latin: Some("Roboto".to_owned()),
            cjk_families: HashMap::from([
                ("ja".to_owned(), "Noto Sans CJK JP".to_owned()),
                ("ko".to_owned(), "Noto Sans CJK KR".to_owned()),
                ("zh-Hant".to_owned(), "Noto Sans CJK TC".to_owned()),
                ("zh".to_owned(), "Noto Sans CJK SC".to_owned()),
            ]),
            covers: HashMap::new(),
        }
    }

    /// Fonts cut down to their language, as on iOS.
    fn ios() -> Fonts {
        let cover = |family: &str, text: &str| {
            (
                family.to_owned(),
                text.chars().map(u32::from).collect::<Cover>(),
            )
        };
        Fonts {
            covers: HashMap::from([
                cover("Noto Sans CJK SC", "组织的学校里有人這個組織，。"),
                cover("Noto Sans CJK TC", "織的里有人這個組學校，。龘"),
                cover("Noto Sans CJK JP", "的人組織学校はありますか，。"),
                cover("Noto Sans CJK KR", "人學校안녕은학교"),
            ]),
            ..android()
        }
    }

    #[test]
    fn a_font_that_lacks_a_character_is_not_taken_for_it() {
        let fonts = ios();
        let sc = || "Noto Sans CJK SC".to_owned();
        let tc = || "Noto Sans CJK TC".to_owned();
        let jp = || "Noto Sans CJK JP".to_owned();
        let family = |text: &str, language: &str| fonts.family_for(text, language);
        assert_eq!(family("這個組織", "zh-TW"), Some(tc()));
        // Simplified Chinese in a track named Chinese (Taiwan).
        assert_eq!(family("组织的人", "zh-TW"), Some(sc()));
        assert_eq!(fonts.drawn_as("组织的学校里有人", "zh-TW"), "zh");
        assert_eq!(fonts.drawn_as("這個組織的學校", "zh-TW"), "zh-TW");
        assert_eq!(fonts.drawn_as("学校はありますか", "ja"), "ja");
        assert_eq!(fonts.drawn_as("hello", "zh-TW"), "zh-TW");
        // Two languages on two lines, each in the font of its own.
        assert_eq!(
            fonts.runs("学校はありますか\n组织的人", "ja"),
            Some(vec![
                ("学校はありますか\n".to_owned(), jp()),
                ("组织的人".to_owned(), sc()),
            ])
        );
        // No one font has all of the line, and none has the last character.
        assert_eq!(
            fonts.runs("这龘组織丂", "zh-TW"),
            Some(vec![
                ("这龘".to_owned(), tc()),
                ("组".to_owned(), sc()),
                ("織丂".to_owned(), tc()),
            ])
        );
        // Fonts of which nothing is known draw everything.
        assert_eq!(
            android().family_for("组织", "zh-TW").as_deref(),
            Some("Noto Sans CJK TC")
        );
    }

    #[test]
    fn one_family_per_line() {
        let fonts = android();
        let family = |text: &str, language: &str| fonts.family_for(text, language);
        assert_eq!(
            family("Hello “there” — you…", "").as_deref(),
            Some("Roboto")
        );
        assert_eq!(family("Zażółć gęślą jaźń", "").as_deref(), Some("Roboto"));
        assert_eq!(family("你好", "").as_deref(), Some("Noto Sans CJK SC"));
        assert_eq!(family("你好", "zh-TW").as_deref(), Some("Noto Sans CJK TC"));
        assert_eq!(
            family("こんにちは", "").as_deref(),
            Some("Noto Sans CJK JP")
        );
        assert_eq!(family("안녕", "").as_deref(), Some("Noto Sans CJK KR"));
        assert_eq!(family("नमस्ते", "").as_deref(), Some("Noto Sans Devanagari"));
        assert_eq!(family("नमस्ते hello", ""), None);
        assert_eq!(family("ł 你", ""), None);
        assert_eq!(family("བོད", ""), None);
    }

    #[test]
    fn mixed_lines_in_runs() {
        let fonts = android();
        let runs = fonts.runs("नमस्ते, hello!", "").expect("runs");
        assert_eq!(
            runs,
            vec![
                ("नमस्ते, ".to_owned(), "Noto Sans Devanagari".to_owned()),
                ("hello!".to_owned(), "Roboto".to_owned()),
            ]
        );
        assert_eq!(fonts.runs("བོད hello", ""), None);
        assert!(
            fonts
                .for_lines(&["नमस्ते hello".into(), "你好".into()], "", false)
                .0
        );
        let together = fonts.for_lines(&["你好".into(), "hello".into()], "", true);
        assert_eq!(together, (true, Some("Noto Sans CJK SC".to_owned())));
    }

    #[test]
    fn scripts_and_stretches() {
        assert_eq!(
            scripts_in("a नम ب न"),
            vec![("Devanagari", 0x928), ("Arabic", 0x628)]
        );
        let families = HashMap::from([("Arabic".to_owned(), "Noto Naskh Arabic".to_owned())]);
        let got = stretches(" hi مرحبا 1", &families);
        assert_eq!(
            got,
            vec![
                (" hi ".to_owned(), None),
                ("مرحبا 1".to_owned(), Some("Noto Naskh Arabic".to_owned())),
            ]
        );
    }

    #[test]
    fn answers_dart() {
        let got =
            answer(r#"{"ask":"familyFor","fonts":{"cjk":false,"latin":"Noto Sans"},"text":"hi"}"#);
        assert_eq!(got["family"], "Noto Sans");
        assert_eq!(answer("[]"), serde_json::json!({}));
    }

    #[test]
    fn whole_tracks_at_once() {
        let fonts = android();
        let lines = vec!["hello".to_owned(), "नमस्ते hello".to_owned()];
        let none = HashMap::new();
        let mixed = lines_runs(&fonts, &lines, "", LinesMode::Mixed, None, &none);
        assert!(mixed[0].is_none());
        assert_eq!(mixed[1].as_ref().map(Vec::len), Some(2));
        let against = lines_runs(
            &fonts,
            &lines,
            "",
            LinesMode::Against,
            Some("Roboto"),
            &none,
        );
        assert!(against[0].is_none());
        assert!(against[1].is_some());
        let families = HashMap::from([("Devanagari".to_owned(), "D".to_owned())]);
        let linux = lines_runs(&fonts, &lines, "", LinesMode::Stretches, None, &families);
        assert!(linux[0].is_none());
        assert_eq!(
            linux[1].as_ref().map(|r| r[0].1.clone()),
            Some(Some("D".to_owned()))
        );
    }
}
