//! The entries of the SQLite dictionaries (lib/learning/english_dictionary.dart,
//! wiktionary_dictionary.dart): an ECDICT line for English, a Wiktionary
//! pack's line for Spanish, French, German, Italian, Russian, Portuguese,
//! Polish and Korean; how a word is looked up in them through the core's lexicon
//! (`find`), the levels of English words, and how a line of those languages
//! is cut into words when the core's cutting is not there.

use std::collections::HashSet;

use crate::learning_text::{Token, is_hangul};

/// A line a dictionary has for a key, and whether the key is only a form
/// of the entry's word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub line: String,
    pub form: bool,
}

/// The English levels the learner may name, easiest first
/// (`EnglishLevel`): the exam tags each covers, its label and CEFR.
pub(crate) const ENGLISH_LEVELS: [(&[&str], &str, &str); 8] = [
    (&["zk"], "Middle school", "A2"),
    (&["gk"], "High school", "B1"),
    (&["cet4"], "CET-4", "B1+"),
    (&["cet6"], "CET-6", "B2"),
    (&["ky"], "Postgraduate exam", "B2+"),
    (&["toefl", "ielts"], "TOEFL / IELTS", "C1"),
    (&["gre"], "GRE", "C2"),
    (&[], "Rare", "Rare"),
];

/// The index of the last English level, "Rare" (`EnglishLevel.beyond`).
pub(crate) const BEYOND: usize = 7;

fn level_of_tag(tag: &str) -> Option<usize> {
    ENGLISH_LEVELS.iter().position(|l| l.0.contains(&tag))
}

/// One ECDICT entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct EnglishEntry {
    pub word: String,
    pub phonetic: String,
    pub meanings: Vec<String>,
    pub forms: String,
    pub tags: Vec<usize>,
    pub collins: u32,
    pub rank: u32,
    pub english: Vec<String>,
    pub cefr: String,
    /// The Chinese is a reference translation matched by spelling.
    pub chinese_reference: bool,
}

fn lines_of(text: &str) -> Vec<String> {
    text.split("\\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

impl EnglishEntry {
    pub fn parse(line: &str) -> EnglishEntry {
        let parts: Vec<&str> = line.split('\t').collect();
        let at = |i: usize| parts.get(i).copied().unwrap_or("");
        let mut tags: Vec<usize> = at(4).split(' ').filter_map(level_of_tag).collect();
        tags.sort_unstable();
        tags.dedup();
        EnglishEntry {
            word: at(0).to_owned(),
            phonetic: at(1).to_owned(),
            meanings: lines_of(at(2)),
            forms: at(3).to_owned(),
            tags,
            collins: at(5).parse().unwrap_or(0),
            rank: at(6).parse().unwrap_or(0),
            english: lines_of(at(7)),
            cefr: at(8).to_owned(),
            chinese_reference: at(9) == "d",
        }
    }

    /// Its level as an index into [ENGLISH_LEVELS]; none when no list and
    /// no frequency rank places it. `prefer_cefr` for learners outside
    /// China, who know CEFR levels rather than Chinese exam lists.
    pub fn level(&self, prefer_cefr: bool) -> Option<usize> {
        if prefer_cefr && !self.cefr.is_empty() {
            return Some(match self.cefr.as_str() {
                "A1" | "A2" => 0,
                "B1" => 1,
                "B2" => 3,
                "C1" => 5,
                _ => 6,
            });
        }
        if let Some(first) = self.tags.first() {
            return Some(*first);
        }
        match self.rank {
            0 => None,
            1..=4999 => Some(2),
            5000..=9999 => Some(4),
            10_000..=19_999 => Some(6),
            _ => Some(BEYOND),
        }
    }

    /// The word's forms with their names (`namedForms`).
    pub fn named_forms(&self) -> Vec<(&'static str, String)> {
        self.forms
            .split('/')
            .filter_map(|part| {
                let mut chars = part.chars();
                let (kind, colon) = (chars.next()?, chars.next()?);
                if colon != ':' || part.len() <= 2 {
                    return None;
                }
                let name = match kind {
                    'p' => "Past",
                    'd' => "Past participle",
                    'i' => "Present participle",
                    '3' => "Third person",
                    'r' => "Comparative",
                    't' => "Superlative",
                    's' => "Plural",
                    _ => return None,
                };
                Some((name, part[2..].to_owned()))
            })
            .collect()
    }
}

/// The entries for `word`; a possessive or a contraction the list lacks
/// gives the word before the apostrophe.
pub(crate) fn english_lookup(find: &dyn Fn(&str) -> Vec<Found>, word: &str) -> Vec<EnglishEntry> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |w: &str, found: &mut Vec<EnglishEntry>| {
        for row in find(w) {
            if seen.insert(row.line.clone()) {
                found.push(EnglishEntry::parse(&row.line));
            }
        }
    };
    add(word, &mut found);
    if found.is_empty()
        && let Some(at) = word.find('\'')
    {
        add(&word[..at], &mut found);
    }
    found
}

const CLIPPINGS: &[(&str, &str)] = &[
    ("vocab", "vocabulary"),
    ("info", "information"),
    ("app", "application"),
    ("apps", "application"),
    ("ad", "advertisement"),
    ("ads", "advertisement"),
    ("photo", "photograph"),
    ("photos", "photograph"),
    ("exam", "examination"),
    ("exams", "examination"),
    ("lab", "laboratory"),
    ("labs", "laboratory"),
    ("gym", "gymnasium"),
    ("math", "mathematics"),
    ("maths", "mathematics"),
    ("phone", "telephone"),
    ("fridge", "refrigerator"),
    ("bike", "bicycle"),
    ("flu", "influenza"),
    ("memo", "memorandum"),
    ("demo", "demonstration"),
    ("intro", "introduction"),
    ("promo", "promotion"),
    ("specs", "specification"),
    ("stats", "statistics"),
    ("pic", "picture"),
    ("pics", "picture"),
    ("vet", "veterinary"),
    ("uni", "university"),
    ("admin", "administration"),
    ("convo", "conversation"),
    ("congrats", "congratulation"),
    ("fave", "favourite"),
    ("fav", "favourite"),
    ("prof", "professor"),
    ("bro", "brother"),
    ("sis", "sister"),
    ("mic", "microphone"),
    ("doc", "doctor"),
    ("docs", "document"),
    ("rep", "representative"),
    ("reps", "repetition"),
    ("ref", "referee"),
    ("temp", "temperature"),
    ("max", "maximum"),
    ("min", "minimum"),
    ("approx", "approximately"),
    ("etc", "etcetera"),
    ("tech", "technology"),
];

/// How hard an English word is, as an index into [ENGLISH_LEVELS]: the
/// easiest of its entries (`EnglishDictionary.levelOf`). With a capital, a
/// word no exam lists is likely a name, so only the lists count; with
/// none, a clipped form (vocab) or a word made of two listed ones
/// (skincare) is as hard as its full form or harder part.
pub(crate) fn english_level(
    find: &dyn Fn(&str) -> Vec<Found>,
    word: &str,
    prefer_cefr: bool,
) -> Option<usize> {
    let entries = english_lookup(find, word);
    let capital = word != word.to_lowercase();
    let listed = |e: &EnglishEntry| !e.tags.is_empty() || !e.cefr.is_empty();
    let mut best: Option<usize> = None;
    for entry in &entries {
        let level = if capital && !listed(entry) {
            None
        } else {
            entry.level(prefer_cefr)
        };
        best = match (best, level) {
            (Some(b), Some(l)) => Some(b.min(l)),
            (b, l) => b.or(l),
        };
    }
    if !capital && best.is_some() && entries.iter().all(|e| !listed(e)) {
        let lower = word.to_lowercase();
        let clipped = CLIPPINGS
            .iter()
            .find(|(c, _)| *c == lower)
            .and_then(|(_, full)| listed_level(find, full, prefer_cefr));
        let easier = clipped.or_else(|| compound_level(find, &lower, prefer_cefr));
        if let (Some(easier), Some(b)) = (easier, best)
            && easier < b
        {
            best = Some(easier);
        }
    }
    best
}

fn listed_level(find: &dyn Fn(&str) -> Vec<Found>, word: &str, prefer_cefr: bool) -> Option<usize> {
    english_lookup(find, word)
        .iter()
        .filter(|e| !e.tags.is_empty() || !e.cefr.is_empty())
        .filter_map(|e| e.level(prefer_cefr))
        .min()
}

fn compound_level(
    find: &dyn Fn(&str) -> Vec<Found>,
    word: &str,
    prefer_cefr: bool,
) -> Option<usize> {
    if word.len() < 6 || !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    (3..=word.len() - 3)
        .filter_map(|i| {
            let first = listed_level(find, &word[..i], prefer_cefr)?;
            let second = listed_level(find, &word[i..], prefer_cefr)?;
            Some(first.max(second))
        })
        .min()
}

/// A line of English cut into words and what lies between.
pub(crate) fn english_segment(text: &str) -> Vec<Token> {
    cut_words(
        text,
        "",
        false,
        |c| c.is_ascii_alphabetic(),
        |c| c.is_ascii_alphabetic(),
        "",
    )
}

/// `text` cut into runs of `inside` characters, joined by an apostrophe
/// (and a hyphen when `hyphen`) between `inside` characters.
fn cut_words(
    text: &str,
    language: &str,
    hyphen: bool,
    start_of: impl Fn(char) -> bool,
    inside: impl Fn(char) -> bool,
    reading_language: &str,
) -> Vec<Token> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut tokens = Vec::new();
    let (mut last, mut i) = (0, 0);
    while i < chars.len() {
        if !start_of(chars[i].1) {
            i += 1;
            continue;
        }
        let begin = i;
        loop {
            while i < chars.len() && inside(chars[i].1) {
                i += 1;
            }
            let joiner = i + 1 < chars.len()
                && matches!(chars[i].1, '\'' | '’' | '-')
                && (hyphen || chars[i].1 != '-')
                && inside(chars[i + 1].1);
            if !joiner {
                break;
            }
            i += 1;
        }
        let (from, to) = (chars[begin].0, chars.get(i).map_or(text.len(), |c| c.0));
        if from > last {
            tokens.push(Token::between(&text[last..from], language));
        }
        let word = &text[from..to];
        let reading = if reading_language == "ko" {
            romanize_korean(word)
        } else {
            None
        };
        tokens.push(Token::word(
            word,
            reading,
            Some(word.replace('’', "'")),
            language,
        ));
        last = to;
    }
    if last < text.len() {
        tokens.push(Token::between(&text[last..], language));
    }
    tokens
}

/// One entry of a Wiktionary pack.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct WiktionaryEntry {
    pub word: String,
    pub reading: String,
    pub ipa: String,
    pub pos: Vec<String>,
    pub chinese: Vec<String>,
    pub english: Vec<String>,
    /// The words this is a form of.
    pub lemmas: Vec<String>,
    pub form: bool,
    /// The Korean level, 1 to 3; 0 for none.
    pub level: u8,
    pub source: String,
}

impl WiktionaryEntry {
    pub fn parse(line: &str, form: bool) -> WiktionaryEntry {
        let parts: Vec<&str> = line.split('\t').collect();
        let at = |i: usize| parts.get(i).copied().unwrap_or("");
        let list = |s: &str| -> Vec<String> {
            s.split('|')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        WiktionaryEntry {
            word: at(0).to_owned(),
            reading: at(1).to_owned(),
            ipa: at(2).to_owned(),
            pos: list(at(3)),
            chinese: lines_of(at(4)),
            english: lines_of(at(5)),
            lemmas: list(at(6)),
            form,
            level: at(7).parse().unwrap_or(0),
            source: at(8).to_owned(),
        }
    }

    pub fn has_meanings(&self) -> bool {
        !self.chinese.is_empty() || !self.english.is_empty()
    }
}

/// The entries for `word` in `language`'s pack, those spelled as asked
/// first, with the words each is a form of looked up too.
pub(crate) fn wiktionary_lookup(
    find: &dyn Fn(&str) -> Vec<Found>,
    language: &str,
    word: &str,
) -> Vec<WiktionaryEntry> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    add_wiktionary(find, language, word, false, 0, &mut found, &mut seen);
    if found.is_empty() && language == "ko" {
        for stem in korean_stems(word) {
            add_wiktionary(find, language, &stem, false, 0, &mut found, &mut seen);
            if !found.is_empty() {
                break;
            }
        }
    }
    // French qu', j', n': the word cut short, qu' being que.
    let chars: Vec<char> = word.chars().collect();
    if found.is_empty()
        && chars.len() > 1
        && matches!(chars[chars.len() - 1], '\'' | '’')
        && chars[..chars.len() - 1].iter().all(|c| c.is_alphabetic())
    {
        let stem: String = chars[..chars.len() - 1]
            .iter()
            .collect::<String>()
            .to_lowercase();
        for vowel in ['e', 'a', 'o', 'i'] {
            add_wiktionary(
                find,
                language,
                &format!("{stem}{vowel}"),
                false,
                0,
                &mut found,
                &mut seen,
            );
            if !found.is_empty() {
                break;
            }
        }
    }
    // French l'homme, Italian dell'anno: the word after the apostrophe.
    if found.is_empty()
        && let Some(at) = word.rfind(['\'', '’'])
        && at > 0
        && at < word.len() - 1
    {
        let after = word[at..].chars().next().map_or(1, char::len_utf8);
        add_wiktionary(
            find,
            language,
            &word[at + after..],
            false,
            0,
            &mut found,
            &mut seen,
        );
    }
    found
}

fn add_wiktionary(
    find: &dyn Fn(&str) -> Vec<Found>,
    language: &str,
    key: &str,
    form: bool,
    depth: usize,
    found: &mut Vec<WiktionaryEntry>,
    seen: &mut HashSet<String>,
) {
    let rows = find(key);
    // Spelled as asked first: ce before the acronym CE. A capital that may
    // only start the sentence (Я, Qué) prefers the lower-case word, except
    // German, where nouns keep theirs.
    let lower = key.to_lowercase();
    let rest = key.chars().skip(1).collect::<String>();
    let first = if key != lower
        && key.chars().count() > 1
        && rest == rest.to_lowercase()
        && language != "de"
    {
        &lower
    } else {
        key
    };
    let single = if key.chars().count() == 1 && language != "de" {
        &lower
    } else {
        first
    };
    let rank = |line: &str| {
        let word = line.split('\t').next().unwrap_or("");
        if word == single {
            0
        } else if word == key {
            1
        } else if word.to_lowercase() == lower {
            2
        } else {
            3
        }
    };
    let mut order: Vec<(usize, usize, &Found)> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| (rank(&row.line), i, row))
        .collect();
    order.sort_by_key(|a| (a.0, a.1));
    for (_, _, row) in order {
        if !seen.insert(row.line.clone()) {
            continue;
        }
        let entry = WiktionaryEntry::parse(&row.line, form || row.form);
        let lemmas = entry.lemmas.clone();
        found.push(entry);
        if depth < 1 {
            for lemma in lemmas {
                add_wiktionary(find, language, &lemma, true, depth + 1, found, seen);
            }
        }
    }
}

/// The stems a Korean word may be an inflection of, longest first.
pub(crate) fn korean_stems(word: &str) -> Vec<String> {
    let syllables: Vec<char> = word.chars().collect();
    let mut stems = Vec::new();
    for n in (1..=syllables.len()).rev() {
        let start: String = syllables[..n].iter().collect();
        if n < syllables.len() {
            stems.push(start.clone());
        }
        stems.push(format!("{start}다"));
        // A contracted past or polite form: 갔 → 가, 했 → 하, 봤 → 보.
        let last = syllables[n - 1];
        if is_hangul(last) && (last as u32 - 0xac00) % 28 == 20 {
            let open = char::from_u32(last as u32 - 20).unwrap_or(last);
            let head: String = syllables[..n - 1].iter().collect();
            stems.push(format!("{head}{open}다"));
            let plain = match open {
                '와' => Some('오'),
                '워' => Some('우'),
                '해' => Some('하'),
                '봐' => Some('보'),
                '줘' => Some('주'),
                '돼' => Some('되'),
                '셔' => Some('시'),
                '써' => Some('쓰'),
                '져' => Some('지'),
                '쳐' => Some('치'),
                _ => None,
            };
            if let Some(plain) = plain {
                stems.push(format!("{head}{plain}다"));
            }
        }
    }
    stems
}

/// A line of a Wiktionary language cut into words, with Korean words
/// romanized above.
pub(crate) fn wiktionary_segment(language: &str, text: &str) -> Vec<Token> {
    let mark = |c: char| c.is_alphabetic() || is_mark(c);
    cut_words(text, language, true, mark, mark, language)
}

fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036f | 0x1ab0..=0x1aff | 0x20d0..=0x20ff | 0x0483..=0x0489
        | 0x064b..=0x065f | 0x0900..=0x0903 | 0x093a..=0x094f | 0x3099..=0x309a)
}

const INITIALS: [&str; 19] = [
    "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p",
    "h",
];
const VOWELS: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we",
    "wi", "yu", "eu", "ui", "i",
];
const FINALS: [&str; 28] = [
    "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p",
    "t", "t", "ng", "t", "t", "k", "t", "p", "t",
];

/// Korean written in Latin letters (revised romanization with the final
/// consonant linked to a following vowel); none for words without Hangul.
pub(crate) fn romanize_korean(word: &str) -> Option<String> {
    let runes: Vec<char> = word.chars().collect();
    if !runes.iter().any(|&c| is_hangul(c)) {
        return None;
    }
    let mut out = String::new();
    for (i, &r) in runes.iter().enumerate() {
        if !is_hangul(r) {
            continue;
        }
        let index = r as usize - 0xac00;
        let (initial, vowel, last) = (index / 588, (index % 588) / 28, index % 28);
        out.push_str(INITIALS[initial]);
        out.push_str(VOWELS[vowel]);
        let next = runes
            .get(i + 1)
            .filter(|&&c| is_hangul(c))
            .map(|&c| c as usize - 0xac00);
        if last != 0 && last != 21 && next.is_some_and(|n| n / 588 == 11) {
            // Linked to the next vowel: the final's sound as an initial.
            out.push_str(match last {
                1 => "g",
                2 => "kk",
                4 => "n",
                7 => "d",
                8 => "r",
                16 => "m",
                17 => "b",
                19 => "s",
                20 => "ss",
                22 => "j",
                23 => "ch",
                24 => "k",
                25 => "t",
                26 => "p",
                27 => "h",
                _ => FINALS[last],
            });
        } else {
            out.push_str(FINALS[last]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(rows: &'static [(&'static str, &'static str, bool)]) -> impl Fn(&str) -> Vec<Found> {
        move |key| {
            rows.iter()
                .filter(|(k, _, _)| *k == key)
                .map(|(_, line, form)| Found {
                    line: (*line).to_owned(),
                    form: *form,
                })
                .collect()
        }
    }

    const RUN: &str = "run\tr\u{28c}n\tn. 跑步\\nv. 跑\tp:ran/d:run/i:running/3:runs\tgk cet4\t4\t900\tto move fast\tA1\t";

    #[test]
    fn an_english_entry_is_read_with_its_levels_and_forms() {
        let entry = EnglishEntry::parse(RUN);
        assert_eq!(entry.word, "run");
        assert_eq!(entry.meanings, ["n. 跑步", "v. 跑"]);
        assert_eq!(entry.tags, [1, 2]);
        assert_eq!(entry.collins, 4);
        assert_eq!(entry.level(false), Some(1));
        assert_eq!(entry.level(true), Some(0));
        assert_eq!(entry.named_forms()[0], ("Past", "ran".to_owned()));
        assert_eq!(entry.named_forms().len(), 4);
        let ranked = EnglishEntry::parse("odd\t\t\t\t\t0\t7000");
        assert_eq!(ranked.level(false), Some(4));
        assert_eq!(EnglishEntry::parse("none").level(false), None);
    }

    #[test]
    fn english_words_are_found_with_a_possessive_cut_off_and_levelled() {
        let find = lines(&[
            ("run", RUN, false),
            ("info", "info\t\tn. 信息\t\t\t0\t3000", false),
            ("information", "information\t\tn. 信息\t\tcet4\t0\t0", false),
        ]);
        assert_eq!(english_lookup(&find, "run's").len(), 1);
        assert_eq!(english_level(&find, "run", false), Some(1));
        // A clipping is as hard as its full form when nothing lists it.
        assert_eq!(english_level(&find, "info", false), Some(2));
        assert_eq!(english_level(&find, "nothing", false), None);
        assert_eq!(english_segment("It's a run.").len(), 6);
    }

    #[test]
    fn a_wiktionary_word_is_found_through_its_lemma_and_korean_by_its_stem() {
        let find = lines(&[
            ("hablo", "hablo\t\t\tv\t\t\thablar\t\t", true),
            ("hablar", "hablar\t\t\u{2c8}a\tv\t说\tto speak\t\t\t", false),
            ("가다", "가다\tgada\t\tv\t去\tto go\t\t1\tkrdict", false),
        ]);
        let es = wiktionary_lookup(&find, "es", "hablo");
        assert_eq!(es.len(), 2);
        assert!(!es[0].has_meanings());
        assert!(es[1].form && es[1].has_meanings());
        let ko = wiktionary_lookup(&find, "ko", "갔");
        assert_eq!(ko[0].word, "가다");
        assert_eq!(ko[0].level, 1);
        assert!(wiktionary_lookup(&find, "es", "zzz").is_empty());
    }

    #[test]
    fn korean_is_romanized_with_linking() {
        assert_eq!(romanize_korean("한국어").as_deref(), Some("hangugeo"));
        assert_eq!(romanize_korean("abc"), None);
        assert!(korean_stems("했").contains(&"하다".to_owned()));
    }

    #[test]
    fn lines_are_cut_at_apostrophes_and_hyphens() {
        let tokens = wiktionary_segment("fr", "L’ami, c'est-à-dire");
        let words: Vec<_> = tokens
            .iter()
            .filter(|t| t.is_word)
            .map(|t| t.key())
            .collect();
        assert_eq!(words, ["L'ami", "c'est-à-dire"]);
        assert_eq!(
            wiktionary_segment("ko", "한국어")[0].reading.as_deref(),
            Some("hangugeo")
        );
    }
}
