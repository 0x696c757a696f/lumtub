//! What the review page works out of a card's text (lib/ui/review_page.dart
//! `_Ask`, `_litAt`, `_wordClass`): what the front asks, where the word
//! stands in its line, and the word class of a dictionary meaning.

use nsh_core::prelude::*;

use crate::learning_media::WordMedia;
use crate::learning_review::{BookCard, Reviews};

/// Stability, in days, from which a word is asked by ear in its line.
const LISTEN_DAYS: f64 = 7.0;
/// Stability, in days, from which a word is asked as a gap in its line.
const CLOZE_DAYS: f64 = 21.0;
/// The longest word class, in letters ("adj.", "conj.").
const MOST_CLASS_LETTERS: usize = 5;

/// Where a word stands in its line, in UTF-16 units of the line (what
/// `String.slice` counts), from `start` up to but not including `end`.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Lit {
    pub start: f64,
    pub end: f64,
}

/// A dictionary meaning split at its word class.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WordClass {
    /// "n.", "vt." or "adj. n."; empty when the meaning names none.
    pub pos: String,
    pub rest: String,
}

/// The review page's text work.
#[module]
pub struct ReviewText;

#[module]
impl ReviewText {
    /// What the front of `card` asks: `meaning` while the word is new, then
    /// `listen` to catch it by ear in its line, when that was kept, then
    /// `cloze` to fill it into its line.
    pub fn ask(card: BookCard) -> String {
        let stability = Reviews::memory(card.key.clone()).get(1).copied();
        let sounded = WordMedia::sounded(card.key.clone());
        ask_at(&card, stability.unwrap_or(0.0), sounded).to_owned()
    }

    /// Where the word of `card` stands in its line, found without regard to
    /// case; none in a line card or when the line lacks the word.
    pub fn lit(card: BookCard) -> Option<Lit> {
        if card.line {
            return None;
        }
        find(&card.sentence, &card.word).map(|(start, end)| Lit {
            start: start as f64,
            end: end as f64,
        })
    }

    /// The part of `meaning` that names the word class, and the rest.
    pub fn word_class(meaning: String) -> WordClass {
        let start = meaning.trim_start();
        let mut rest = start;
        loop {
            let letters = rest.bytes().take_while(u8::is_ascii_lowercase).count();
            if !(1..=MOST_CLASS_LETTERS).contains(&letters)
                || rest.as_bytes().get(letters) != Some(&b'.')
            {
                break;
            }
            rest = rest[letters + 1..].trim_start();
        }
        if rest.len() == start.len() {
            return WordClass {
                pos: String::new(),
                rest: meaning,
            };
        }
        WordClass {
            pos: start[..start.len() - rest.len()].trim().to_owned(),
            rest: rest.trim().to_owned(),
        }
    }
}

fn ask_at(card: &BookCard, stability: f64, sounded: bool) -> &'static str {
    if card.line {
        return "meaning";
    }
    if stability >= CLOZE_DAYS
        && !card.sentence.is_empty()
        && find(&card.sentence, &card.word).is_some()
    {
        return "cloze";
    }
    if stability >= LISTEN_DAYS && sounded {
        return "listen";
    }
    "meaning"
}

/// The first place [word] stands in [text], compared in lower case, as the
/// UTF-16 units of [text] it spans: lower-casing can change a letter's
/// length ("İ"), so offsets are taken on [text] itself, and a match must
/// start and end between letters of [text].
fn find(text: &str, word: &str) -> Option<(usize, usize)> {
    let want: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    if want.is_empty() {
        return None;
    }
    let mut at = Vec::with_capacity(text.len());
    let mut units = 0;
    for c in text.chars() {
        at.push((units, c));
        units += c.len_utf16();
    }
    at.push((units, '\0'));
    let letters = at.len() - 1;
    (0..letters).find_map(|first| {
        let mut next = 0;
        for (i, &(_, c)) in at[first..letters].iter().enumerate() {
            for lower in c.to_lowercase() {
                if want.get(next) != Some(&lower) {
                    return None;
                }
                next += 1;
            }
            if next == want.len() {
                return Some((at[first].0, at[first + i + 1].0));
            }
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(word: &str, sentence: &str, line: bool) -> BookCard {
        BookCard {
            key: "k".into(),
            word: word.into(),
            language: "en".into(),
            reading: String::new(),
            meaning: String::new(),
            sentence: sentence.into(),
            translation: String::new(),
            video: String::new(),
            title: String::new(),
            at_ms: 0.0,
            line,
            review_off: false,
        }
    }

    fn lit(word: &str, sentence: &str) -> Option<(f64, f64)> {
        ReviewText::lit(card(word, sentence, false)).map(|l| (l.start, l.end))
    }

    #[test]
    fn the_word_is_found_without_regard_to_case() {
        assert_eq!(lit("quick", "The Quick fox"), Some((4.0, 9.0)));
        assert_eq!(lit("QUICK", "The quick fox"), Some((4.0, 9.0)));
        assert_eq!(lit("cat", "The quick fox"), None);
        assert_eq!(lit("", "The quick fox"), None);
        assert_eq!(ReviewText::lit(card("quick", "The quick fox", true)), None);
    }

    #[test]
    fn offsets_count_the_original_line_not_its_lower_case() {
        // "İ" lower-cases to two letters, which moved the offsets after it.
        assert_eq!(lit("fox", "İİ fox"), Some((3.0, 6.0)));
        assert_eq!(lit("i\u{307}", "xİ"), Some((1.0, 2.0)));
        // A match may not stop inside a letter's lower case.
        assert_eq!(lit("i", "İ"), None);
        // Letters outside the BMP take two UTF-16 units.
        assert_eq!(lit("ab", "😀 AB"), Some((3.0, 5.0)));
    }

    #[test]
    fn a_word_is_asked_harder_as_it_stays() {
        let c = card("fox", "The fox runs", false);
        assert_eq!(ask_at(&c, 0.0, true), "meaning");
        assert_eq!(ask_at(&c, 7.0, true), "listen");
        assert_eq!(ask_at(&c, 7.0, false), "meaning");
        assert_eq!(ask_at(&c, 21.0, true), "cloze");
        let absent = card("cat", "The fox runs", false);
        assert_eq!(ask_at(&absent, 21.0, true), "listen");
        assert_eq!(ask_at(&card("fox", "", false), 30.0, false), "meaning");
        assert_eq!(ask_at(&card("fox", "The fox", true), 30.0, true), "meaning");
    }

    #[test]
    fn the_word_class_is_split_off() {
        let split = |m: &str| {
            let c = ReviewText::word_class(m.into());
            (c.pos, c.rest)
        };
        assert_eq!(split("n. a fox"), ("n.".into(), "a fox".into()));
        assert_eq!(
            split("  vt. adj. to run"),
            ("vt. adj.".into(), "to run".into())
        );
        assert_eq!(split("adj."), ("adj.".into(), String::new()));
        assert_eq!(split("a fox"), (String::new(), "a fox".into()));
        assert_eq!(split("abcdef. x"), (String::new(), "abcdef. x".into()));
        assert_eq!(split(" N. x"), (String::new(), " N. x".into()));
    }
}
