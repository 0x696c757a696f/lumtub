//! The Anki note type words become (lib/learning/anki_card.dart): the same
//! whether sent through AnkiConnect or saved as a package. The front shows
//! the word in its line; the back adds the frame it was seen in, the
//! reading, the meaning, the line's translation and sound, and the moment
//! of the video it came from.

pub(crate) const MODEL_NAME: &str = "Lumtub";
pub(crate) const DECK_NAME: &str = "Lumtub";
/// Fixed ids, so a package imported twice updates the same note type and
/// deck instead of adding copies.
pub(crate) const MODEL_ID: i64 = 1_763_900_000_101;
pub(crate) const DECK_ID: i64 = 1_763_900_000_102;
pub(crate) const CARD_NAME: &str = "Recognition";
pub(crate) const FIELDS: [&str; 12] = [
    "Word",
    "Reading",
    "Meaning",
    "Sentence",
    "Translation",
    "Audio",
    "Picture",
    "Video",
    "Time",
    "Link",
    "Language",
    "Notes",
];

pub(crate) const FRONT: &str = r#"
<div class="lt lt-front" lang="{{Language}}">
  <div class="lt-head">
    <div class="lt-word">{{Word}}</div>
    <div class="lt-reading">{{Reading}}</div>
  </div>
  {{#Sentence}}<div class="lt-line">{{Sentence}}</div>{{/Sentence}}
</div>"#;

pub(crate) const BACK: &str = r#"
<div class="lt lt-back" lang="{{Language}}">
  <div class="lt-head">
    <div class="lt-word">{{Word}}</div>
    <div class="lt-reading">{{Reading}}</div>
  </div>
  {{#Picture}}<div class="lt-scene">{{Picture}}</div>{{/Picture}}
  {{#Sentence}}<div class="lt-line">{{Sentence}}{{#Audio}}<span class="lt-play">{{Audio}}</span>{{/Audio}}</div>{{/Sentence}}
  {{^Sentence}}{{#Audio}}<div class="lt-line"><span class="lt-play">{{Audio}}</span></div>{{/Audio}}{{/Sentence}}
  {{#Translation}}<div class="lt-translation">{{Translation}}</div>{{/Translation}}
  <div id="answer" class="lt-answer">{{#Meaning}}<div class="lt-meaning">{{Meaning}}</div>{{/Meaning}}{{#Notes}}<div class="lt-notes">{{Notes}}</div>{{/Notes}}</div>
  {{#Link}}<a class="lt-source" href="{{Link}}"><span class="lt-video"><span class="lt-title">{{Video}}</span><span class="lt-time">▶&#xFE0E; {{Time}}</span></span></a>{{/Link}}
</div>"#;

/// The first line of [CSS]. While a note type's style starts with this
/// line, Lumtub may bring it up to date; anyone who changes the style
/// deletes the line and keeps their own.
pub(crate) const STYLE_MARKER: &str = "/* Lumtub card style 2. Lumtub updates this style and the card templates while this line is here; delete it to keep your own changes. */";

/// The note type's style: [STYLE_MARKER], a line break, then the rules.
pub(crate) fn css() -> String {
    format!("{STYLE_MARKER}\n{CSS_RULES}")
}

const CSS_RULES: &str = r#"
.card {
  --lt-page: #f6f6f4;
  --lt-panel: #ffffff;
  --lt-text: #1c1c1f;
  --lt-muted: #6b6b73;
  --lt-faint: #a3a3ab;
  --lt-line: #e3e3e0;
  --lt-accent: #4a47d6;
  --lt-mark: rgba(74, 71, 214, 0.16);
  margin: 0;
  padding: 0;
  background: var(--lt-page);
  color: var(--lt-text);
  font-family: system-ui, -apple-system, "Segoe UI", "Helvetica Neue", Arial, "PingFang SC", "Microsoft YaHei UI", sans-serif;
  font-size: 18px;
  line-height: 1.55;
  text-align: left;
}
.card.nightMode, .card.night_mode, .nightMode .card, .night_mode .card {
  --lt-page: #17171a;
  --lt-panel: #212125;
  --lt-text: #ececef;
  --lt-muted: #a2a2ab;
  --lt-faint: #6e6e77;
  --lt-line: #323238;
  --lt-accent: #a5a6ff;
  --lt-mark: rgba(165, 166, 255, 0.22);
  background: var(--lt-page);
  color: var(--lt-text);
}
.lt { max-width: 34rem; margin: 0 auto; padding: 36px 20px 28px; }
.lt:lang(ja) { font-family: "Hiragino Sans", "Hiragino Kaku Gothic ProN", "Yu Gothic UI", "Yu Gothic", Meiryo, "Noto Sans CJK JP", "Noto Sans JP", sans-serif; }
.lt:lang(zh) { font-family: "PingFang SC", "Microsoft YaHei UI", "Microsoft YaHei", "Noto Sans CJK SC", "Noto Sans SC", "Source Han Sans SC", sans-serif; }
.lt:lang(ko) { font-family: "Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR", "Noto Sans KR", sans-serif; }
.lt-head { text-align: center; }
.lt-word { font-size: 2.4em; font-weight: 600; line-height: 1.2; letter-spacing: 0.01em; overflow-wrap: anywhere; }
.lt-reading { min-height: 1.5em; margin-top: 6px; color: var(--lt-accent); font-size: 1em; letter-spacing: 0.04em; }
.lt-front .lt-reading { visibility: hidden; }
.lt-line { margin: 26px auto 0; text-align: center; font-size: 1.12em; line-height: 1.7; }
.lt-line b { font-weight: 600; color: var(--lt-accent); background: linear-gradient(transparent 62%, var(--lt-mark) 62%); }
.lt-translation { margin-top: 6px; text-align: center; color: var(--lt-muted); font-size: 0.92em; }
.lt-play { display: inline-block; margin-left: 8px; vertical-align: -0.35em; }
.lt-play .replay-button svg, .lt-play .soundLink svg { width: 28px; height: 28px; }
.lt-play .replay-button svg circle { fill: var(--lt-accent); stroke: none; }
.lt-play .replay-button svg path { fill: var(--lt-panel); stroke: none; }
.lt-answer:empty { display: none; }
.lt-answer { margin-top: 26px; padding: 16px 18px; background: var(--lt-panel); border: 1px solid var(--lt-line); border-radius: 12px; }
.lt-meaning { white-space: normal; }
.lt-notes { margin-top: 12px; padding-left: 12px; border-left: 3px solid var(--lt-accent); color: var(--lt-muted); font-size: 0.92em; }
.lt-meaning + .lt-notes { margin-top: 14px; }
.lt-source { display: flex; align-items: center; gap: 12px; margin-top: 14px; padding: 8px 10px; border: 1px solid var(--lt-line); border-radius: 12px; color: inherit; text-decoration: none; }
.lt-source:hover { border-color: var(--lt-faint); }
.lt-scene { margin: 24px auto 0; }
.lt-scene img { display: block; width: 100%; max-width: 100%; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 12px; background: #000; }
.lt-scene + .lt-line { margin-top: 14px; }
.lt-video { display: flex; flex-direction: column; min-width: 0; gap: 2px; padding: 2px 6px; }
.lt-title { font-size: 0.86em; line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
.lt-time { color: var(--lt-muted); font-size: 0.8em; font-variant-numeric: tabular-nums; }
.mobile .lt, .lt.mobile { padding: 24px 14px 20px; }
.mobile .lt-word { font-size: 2.1em; }
"#;

use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::learning_store::{Word, word_key};

/// A word of the book as the notes and exports read it.
pub(crate) struct Entry<'a>(pub &'a Word);

impl Entry<'_> {
    fn text(&self, name: &str) -> &str {
        self.0.get(name).and_then(Value::as_str).unwrap_or_default()
    }

    pub fn word(&self) -> &str {
        self.text("word")
    }

    pub fn key(&self) -> String {
        word_key(self.0)
    }

    pub fn language(&self) -> &str {
        match self.text("language") {
            "" => "zh",
            language => language,
        }
    }

    pub fn is_sentence(&self) -> bool {
        self.text("kind") == "sentence"
    }

    pub fn video(&self) -> &str {
        self.text("video")
    }

    pub fn title(&self) -> &str {
        self.text("title")
    }

    pub fn reading(&self) -> &str {
        match self.text("reading") {
            "" => self.word(),
            reading => reading,
        }
    }

    pub fn meaning(&self) -> &str {
        self.text("meaning")
    }

    pub fn sentence(&self) -> &str {
        self.text("sentence")
    }

    pub fn translation(&self) -> &str {
        self.text("translation")
    }

    /// Seconds into the video the word was heard at.
    fn seconds(&self) -> i64 {
        self.0.get("ms").and_then(Value::as_f64).unwrap_or(0.0) as i64 / 1000
    }

    /// The moment as a clock, `m:ss` or `h:mm:ss` (`clockOf`).
    pub fn clock(&self) -> String {
        let s = self.seconds();
        let clock = format!("{}:{:02}", s / 60 % 60, s % 60);
        if s >= 3600 {
            format!("{}:{clock:0>5}", s / 3600)
        } else {
            clock
        }
    }

    /// The link to that moment of the video, a second before it.
    pub fn link(&self) -> String {
        if self.video().is_empty() {
            return String::new();
        }
        let s = self.seconds();
        format!(
            "https://www.youtube.com/watch?v={}&t={}s",
            self.video(),
            if s > 1 { s - 1 } else { 0 }
        )
    }

    /// When the word was added, in seconds since 1970.
    pub fn added(&self) -> i64 {
        crate::learning_license::parse_time(self.text("added")).unwrap_or(0)
    }
}

fn sha1_hex(text: &str) -> String {
    crate::learning_license::hex(&Sha1::digest(text.as_bytes()))
}

/// Stable for a word, so a word exported twice is the same note.
pub(crate) fn guid(entry: &Entry) -> String {
    format!("lumtub-{}", &sha1_hex(&entry.key())[..20])
}

/// The name of a media file kept beside the book for `key`.
pub(crate) fn media_name(key: &str) -> String {
    sha1_hex(key)[..16].to_owned()
}

pub(crate) fn sound_name(entry: &Entry) -> String {
    format!("{}.wav", guid(entry))
}

pub(crate) fn frame_name(entry: &Entry) -> String {
    format!("{}.jpg", guid(entry))
}

pub(crate) fn picture_name(video: &str, webp: bool) -> String {
    format!("lumtub-{video}.{}", if webp { "webp" } else { "jpg" })
}

/// `&`, `<` and `>` as HTML text.
pub(crate) fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

/// The same for an attribute, with its quotes too.
fn attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Languages written with spaces between words, where a word is marked
/// only where it stands alone ("run", not the start of "running").
const SPACED: [&str; 23] = [
    "en", "fr", "de", "es", "it", "pt", "nl", "ru", "uk", "pl", "sv", "da", "no", "nb", "fi", "cs",
    "tr", "id", "vi", "la", "el", "ro", "hu",
];

fn lower(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase()
}

/// `sentence` as HTML with each `word` in it bold.
pub(crate) fn marked_line(sentence: &str, word: &str, language: &str) -> String {
    if word.trim().is_empty() {
        return html(sentence);
    }
    let spaced = SPACED.contains(&language);
    let letters = |c: char| c.is_alphabetic() || is_mark(c);
    // The sentence lowered, each lowered letter with the character it came from.
    let chars: Vec<(usize, char)> = sentence.char_indices().collect();
    let lowered: Vec<(usize, char)> = chars
        .iter()
        .enumerate()
        .flat_map(|(i, (_, c))| lower(*c).map(move |l| (i, l)))
        .collect();
    let wanted: Vec<char> = word.chars().flat_map(lower).collect();
    let mut out = String::new();
    let mut at = 0;
    let mut next = 0;
    while next + wanted.len() <= lowered.len() {
        let hit = lowered[next..next + wanted.len()]
            .iter()
            .zip(&wanted)
            .all(|((_, l), w)| l == w);
        let (first, last) = (lowered[next].0, lowered[next + wanted.len() - 1].0);
        let whole = hit
            && (next == 0 || lowered[next - 1].0 != first)
            && (!spaced
                || ((first == 0 || !letters(chars[first - 1].1))
                    && (last + 1 == chars.len() || !letters(chars[last + 1].1))));
        if !whole {
            next += 1;
            continue;
        }
        let start = chars[first].0;
        let end = chars.get(last + 1).map_or(sentence.len(), |c| c.0);
        out.push_str(&html(&sentence[at..start]));
        out.push_str(&format!("<b>{}</b>", html(&sentence[start..end])));
        at = end;
        next = lowered.partition_point(|(i, _)| *i <= last);
    }
    out.push_str(&html(&sentence[at..]));
    out
}

/// A combining mark (`\p{M}`), as far as the scripts the pack teaches use.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{483}'..='\u{489}' | '\u{591}'..='\u{5BD}' | '\u{64B}'..='\u{65F}' | '\u{E31}'..='\u{E3A}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{3099}'..='\u{309A}')
}

/// The note's fields for `entry`, in [FIELDS]' order; `audio` and
/// `picture` are the media file names the note uses, when it has them.
pub(crate) fn note_fields(entry: &Entry, audio: &str, picture: &str) -> Vec<String> {
    let video = entry.video();
    vec![
        html(entry.word()),
        if entry.reading() == entry.word() {
            String::new()
        } else {
            html(entry.reading())
        },
        html(entry.meaning()),
        // A sentence card's line is its front already.
        if entry.sentence().is_empty() || entry.is_sentence() {
            String::new()
        } else {
            marked_line(entry.sentence(), entry.word(), entry.language())
        },
        html(entry.translation()),
        if audio.is_empty() {
            String::new()
        } else {
            format!("[sound:{audio}]")
        },
        if picture.is_empty() {
            String::new()
        } else {
            format!("<img src=\"{}\">", attribute(picture))
        },
        if video.is_empty() {
            String::new()
        } else {
            html(if entry.title().is_empty() {
                "YouTube"
            } else {
                entry.title()
            })
        },
        if video.is_empty() {
            String::new()
        } else {
            entry.clock()
        },
        attribute(&entry.link()),
        attribute(entry.language()),
        String::new(),
    ]
}

pub(crate) fn tags(entry: &Entry) -> Vec<String> {
    let mut tags = vec!["lumtub".to_owned()];
    tags.push(format!("lumtub::{}", entry.language()));
    if entry.is_sentence() {
        tags.push("lumtub::sentence".into());
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn word(value: Value) -> Word {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn a_word_is_marked_where_it_stands_alone() {
        assert_eq!(
            marked_line("Run, running <Run>", "run", "en"),
            "<b>Run</b>, running &lt;<b>Run</b>&gt;"
        );
        assert_eq!(marked_line("我喜欢苹果", "苹果", "zh"), "我喜欢<b>苹果</b>");
        assert_eq!(marked_line("a\nb", "", "en"), "a<br>b");
    }

    #[test]
    fn notes_carry_the_moment_and_a_link_a_second_before_it() {
        let w = word(
            json!({"word": "engine", "language": "en", "video": "abcdefghijk", "title": "T & T", "ms": 3_725_000, "sentence": "An engine"}),
        );
        let e = Entry(&w);
        assert_eq!(e.clock(), "1:02:05");
        assert_eq!(
            e.link(),
            "https://www.youtube.com/watch?v=abcdefghijk&t=3724s"
        );
        let fields = note_fields(&e, "x.wav", "");
        assert_eq!(fields[3], "An <b>engine</b>");
        assert_eq!(fields[5], "[sound:x.wav]");
        assert_eq!(fields[7], "T &amp; T");
        assert_eq!(tags(&e), ["lumtub", "lumtub::en"]);
        assert_eq!(guid(&e).len(), 27);
    }
}
