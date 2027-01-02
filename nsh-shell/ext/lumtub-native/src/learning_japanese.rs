//! The Japanese dictionary (lib/learning/japanese_dictionary.dart): JMdict
//! entries found by any way of writing a word, verbs and adjectives taken
//! back to their dictionary form, and the dictionary's own cutting of a
//! line when the segmenter is not there.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::learning_text::{IndexBytes, TextIndex, Token};

const LONGEST: usize = 12;
const PARTICLES: &str = "はがをにでともへのやかねよ";

/// How a word was found: the form it was taken back to, what kind of word
/// that is and the steps back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Match {
    pub base: String,
    pub kind: Option<&'static str>,
    pub steps: Vec<&'static str>,
}

/// One JMdict entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub kanji: Vec<String>,
    pub kana: Vec<String>,
    pub pos: Vec<String>,
    pub senses: Vec<String>,
    pub common: bool,
    pub chinese: Vec<String>,
}

impl Entry {
    pub fn parse(line: &str) -> Entry {
        let parts: Vec<&str> = line.split('\t').collect();
        let at = |i: usize| parts.get(i).copied().unwrap_or("");
        let list = |s: &str, by: &str| -> Vec<String> {
            if s.is_empty() {
                Vec::new()
            } else {
                s.split(by).map(str::to_owned).collect()
            }
        };
        Entry {
            kanji: list(at(0), "|"),
            kana: list(at(1), "|"),
            pos: list(at(2), ","),
            senses: list(at(3), "\\n"),
            common: at(4) == "1",
            chinese: list(at(5), "\\n"),
        }
    }

    pub fn headword(&self) -> &str {
        self.kanji
            .first()
            .or(self.kana.first())
            .map_or("", String::as_str)
    }

    fn reading_for<'a>(&'a self, written: &'a str) -> Option<&'a str> {
        if self.kana.iter().any(|k| k == written) {
            Some(written)
        } else {
            self.kana.first().map(String::as_str)
        }
    }

    fn takes(&self, kind: &str) -> bool {
        let has = |f: &dyn Fn(&str) -> bool| self.pos.iter().any(|p| f(p));
        match kind {
            "v1" => has(&|p| matches!(p, "v1" | "v1-s" | "vk")),
            "v5" => has(&|p| p.starts_with("v5")),
            "adj-i" => has(&|p| matches!(p, "adj-i" | "adj-ix")),
            "vs-i" => has(&|p| matches!(p, "vs-i" | "vs-s")),
            "vs" => has(&|p| p.starts_with("vs")),
            "vk" => has(&|p| p == "vk"),
            _ => false,
        }
    }
}

struct Rule {
    from: String,
    to: String,
    in_kind: Option<&'static str>,
    out_kind: &'static str,
    name: &'static str,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(make_rules);

fn make_rules() -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut add = |from: &str, to: &str, in_kind: Option<&'static str>, out_kind, name| {
        rules.push(Rule {
            from: from.to_owned(),
            to: to.to_owned(),
            in_kind,
            out_kind,
            name,
        });
    };
    // Ichidan verbs: 食べ + ending.
    for (from, name) in [
        ("た", "past"),
        ("て", "te"),
        ("ない", "negative"),
        ("ます", "polite"),
        ("ません", "polite negative"),
        ("ました", "polite past"),
        ("ませんでした", "polite past negative"),
        ("ましょう", "polite volitional"),
        ("よう", "volitional"),
        ("れば", "conditional"),
        ("たら", "conditional"),
        ("られる", "passive"),
        ("させる", "causative"),
        ("たい", "want"),
        ("ろ", "imperative"),
        ("ず", "negative"),
        ("ながら", "while"),
        ("なさい", "imperative"),
        ("たり", "tari"),
        ("ちゃう", "chau"),
        ("れる", "potential"),
    ] {
        add(from, "る", None, "v1", name);
    }
    // Godan verbs by their last kana: a, i, e, o rows, past and te.
    const GODAN: [(&str, [&str; 6]); 9] = [
        ("う", ["わ", "い", "え", "お", "った", "って"]),
        ("く", ["か", "き", "け", "こ", "いた", "いて"]),
        ("ぐ", ["が", "ぎ", "げ", "ご", "いだ", "いで"]),
        ("す", ["さ", "し", "せ", "そ", "した", "して"]),
        ("つ", ["た", "ち", "て", "と", "った", "って"]),
        ("ぬ", ["な", "に", "ね", "の", "んだ", "んで"]),
        ("ぶ", ["ば", "び", "べ", "ぼ", "んだ", "んで"]),
        ("む", ["ま", "み", "め", "も", "んだ", "んで"]),
        ("る", ["ら", "り", "れ", "ろ", "った", "って"]),
    ];
    for (u, [a, i, e, o, ta, te]) in GODAN {
        add(ta, u, None, "v5", "past");
        add(te, u, None, "v5", "te");
        let stem = &ta[..ta.len() - 3];
        let voiced = ta.ends_with('だ');
        add(
            &format!("{stem}{}", if voiced { "だら" } else { "たら" }),
            u,
            None,
            "v5",
            "conditional",
        );
        add(
            &format!("{stem}{}", if voiced { "だり" } else { "たり" }),
            u,
            None,
            "v5",
            "tari",
        );
        for (end, name) in [
            ("ない", "negative"),
            ("ず", "negative"),
            ("れる", "passive"),
            ("せる", "causative"),
        ] {
            add(&format!("{a}{end}"), u, None, "v5", name);
        }
        for (end, name) in [
            ("ます", "polite"),
            ("ません", "polite negative"),
            ("ました", "polite past"),
            ("ませんでした", "polite past negative"),
            ("ましょう", "polite volitional"),
            ("たい", "want"),
            ("ながら", "while"),
            ("なさい", "imperative"),
        ] {
            add(&format!("{i}{end}"), u, None, "v5", name);
        }
        add(&format!("{e}ば"), u, None, "v5", "conditional");
        add(&format!("{e}る"), u, None, "v5", "potential");
        add(e, u, None, "v5", "imperative");
        add(&format!("{o}う"), u, None, "v5", "volitional");
    }
    // 行く: 行った, 行って.
    add("った", "く", None, "v5", "past");
    add("って", "く", None, "v5", "te");
    // i-adjectives.
    for (from, name) in [
        ("かった", "past"),
        ("くない", "negative"),
        ("くなかった", "past negative"),
        ("くて", "te"),
        ("く", "adverb"),
        ("ければ", "conditional"),
        ("さ", "noun"),
        ("そう", "seems"),
        ("かったら", "conditional"),
        ("すぎる", "too"),
    ] {
        add(from, "い", None, "adj-i", name);
    }
    // ない, たい and the like inflect as adjectives: 食べなかった → 食べない.
    for (from, name) in [
        ("かった", "past"),
        ("くて", "te"),
        ("ければ", "conditional"),
        ("く", "adverb"),
    ] {
        add(&format!("な{from}"), "ない", None, "adj-i", name);
        add(&format!("た{from}"), "たい", None, "adj-i", name);
    }
    // Helpers after the te form: 食べている → 食べて.
    for (from, name) in [
        ("いる", "progressive"),
        ("る", "progressive"),
        ("いた", "progressive"),
        ("た", "progressive"),
        ("います", "progressive"),
        ("しまう", "completed"),
        ("しまった", "completed"),
        ("ください", "request"),
        ("おく", "in advance"),
        ("ある", "resultative"),
        ("みる", "try"),
    ] {
        add(&format!("て{from}"), "て", None, "te", name);
        add(&format!("で{from}"), "で", None, "te", name);
    }
    add("て", "る", Some("te"), "v1", "te");
    for (u, rows) in GODAN {
        add(rows[5], u, Some("te"), "v5", "te");
    }
    // Polite and passive forms are ichidan verbs themselves; chains such
    // as 食べられなかった take them back step by step.
    add("られる", "る", Some("v1"), "v1", "passive");
    add("させる", "る", Some("v1"), "v1", "causative");
    // する and 来る.
    for (from, name) in [
        ("した", "past"),
        ("して", "te"),
        ("しない", "negative"),
        ("します", "polite"),
        ("しました", "polite past"),
        ("しません", "polite negative"),
        ("しよう", "volitional"),
        ("すれば", "conditional"),
        ("される", "passive"),
        ("させる", "causative"),
        ("しろ", "imperative"),
        ("したい", "want"),
        ("しなかった", "past negative"),
        ("しましょう", "polite volitional"),
        ("したら", "conditional"),
        ("できる", "potential"),
    ] {
        add(from, "する", None, "vs-i", name);
    }
    add("する", "", Some("vs-i"), "vs", "suru");
    add("する", "", None, "vs", "suru");
    for (from, name) in [
        ("きた", "past"),
        ("きて", "te"),
        ("こない", "negative"),
        ("きます", "polite"),
        ("きました", "polite past"),
        ("こよう", "volitional"),
        ("くれば", "conditional"),
        ("こい", "imperative"),
        ("られる", "potential"),
    ] {
        add(from, "くる", None, "vk", name);
    }
    for (from, name) in [
        ("た", "past"),
        ("て", "te"),
        ("ない", "negative"),
        ("ます", "polite"),
        ("ました", "polite past"),
    ] {
        add(&format!("来{from}"), "来る", None, "vk", name);
    }
    rules
}

/// `text` taken back to the forms it may be an inflection of, itself first.
pub(crate) fn deinflect(text: &str) -> Vec<Match> {
    let mut out = vec![Match {
        base: text.to_owned(),
        kind: None,
        steps: Vec::new(),
    }];
    let mut seen: HashSet<String> = HashSet::from([text.to_owned()]);
    let mut k = 0;
    while k < out.len() && out.len() < 64 {
        let current = out[k].clone();
        for rule in RULES.iter() {
            let long = current.base.chars().count() <= rule.from.chars().count();
            if !current.base.ends_with(&rule.from) || (long && rule.to.is_empty()) {
                continue;
            }
            if rule.in_kind.is_some() && current.kind.is_some() && current.kind != rule.in_kind {
                continue;
            }
            if rule.in_kind.is_some() && current.kind.is_none() && k != 0 {
                continue;
            }
            let base = format!(
                "{}{}",
                &current.base[..current.base.len() - rule.from.len()],
                rule.to
            );
            if base.is_empty() || !seen.insert(format!("{base}/{}", rule.out_kind)) {
                continue;
            }
            let mut steps = current.steps.clone();
            steps.push(rule.name);
            out.push(Match {
                base,
                kind: Some(rule.out_kind),
                steps,
            });
        }
        k += 1;
    }
    out
}

pub(crate) fn is_kanji(c: char) -> bool {
    matches!(c as u32, 0x4e00..=0x9fff | 0x3400..=0x4dbf | 0x20000..=0x2ffff | 0x3005)
}

pub(crate) fn is_japanese(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30ff) || is_kanji(c)
}

const USUAL: &[(&str, &str)] = &[
    ("人", "ひと"),
    ("彼", "かれ"),
    ("日", "ひ"),
    ("何", "なに"),
    ("方", "ほう"),
    ("私", "わたし"),
    ("上", "うえ"),
    ("下", "した"),
    ("中", "なか"),
    ("間", "あいだ"),
    ("後", "あと"),
    ("前", "まえ"),
    ("時", "とき"),
    ("所", "ところ"),
    ("事", "こと"),
    ("物", "もの"),
    ("今", "いま"),
    ("目", "め"),
    ("手", "て"),
    ("気", "き"),
    ("心", "こころ"),
    ("家", "いえ"),
    ("国", "くに"),
    ("本", "ほん"),
    ("先", "さき"),
    ("外", "そと"),
    ("他", "ほか"),
    ("金", "かね"),
];

/// The Japanese dictionary (JMdict).
pub(crate) struct JapaneseDictionary {
    index: TextIndex,
}

impl JapaneseDictionary {
    #[cfg(test)]
    pub fn from_bytes(bytes: Vec<u8>) -> JapaneseDictionary {
        JapaneseDictionary::build(bytes, 0)
    }

    /// The dictionary in `bytes`, its index to be saved under `stamp`.
    pub fn build(bytes: Vec<u8>, stamp: u64) -> JapaneseDictionary {
        let keys_of = |line: &[u8]| {
            let Some(first) = line.iter().position(|&b| b == b'\t') else {
                return Vec::new();
            };
            let Some(second) = line[first + 1..].iter().position(|&b| b == b'\t') else {
                return Vec::new();
            };
            let second = first + 1 + second;
            let mut keys = Vec::new();
            for (from, to) in [(0, first), (first + 1, second)] {
                let mut at = from;
                for i in from..=to {
                    if i == to || line.get(i) == Some(&b'|') {
                        keys.push((at, i));
                        at = i + 1;
                    }
                }
            }
            keys
        };
        JapaneseDictionary {
            index: TextIndex::build(bytes, stamp, keys_of, || 0),
        }
    }

    /// The dictionary [Self::saved] wrote, read in place.
    pub fn view(buffer: IndexBytes, stamp: u64) -> Option<JapaneseDictionary> {
        TextIndex::view(buffer, stamp).map(|index| JapaneseDictionary { index })
    }

    pub fn saved(&self) -> &[u8] {
        self.index.saved()
    }

    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.index.size()
    }

    /// The entries `word` is written or read as: those it is the main
    /// writing of first, then common ones; otherwise JMdict's order.
    pub fn lookup(&self, word: &str) -> Vec<Entry> {
        let found: Vec<Entry> = self
            .index
            .lines_of(word)
            .iter()
            .map(|l| Entry::parse(l))
            .collect();
        let rank = |e: &Entry| {
            let main = e.kanji.first().or(e.kana.first());
            (if main.is_some_and(|m| m == word) {
                0
            } else {
                2
            }) + usize::from(!e.common)
        };
        // Written in kana only, a word may be any of several kanji words
        // read alike; the one with more senses is the one people mean.
        let kana_only = found
            .iter()
            .any(|e| !e.kanji.is_empty() && e.kana.iter().any(|k| k == word));
        let mut ranked: Vec<(usize, Entry)> = found.into_iter().enumerate().collect();
        ranked.sort_by(|a, b| {
            rank(&a.1)
                .cmp(&rank(&b.1))
                .then_with(|| {
                    if kana_only {
                        b.1.senses.len().cmp(&a.1.senses.len())
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .then(a.0.cmp(&b.0))
        });
        ranked.into_iter().map(|(_, e)| e).collect()
    }

    /// The entries of `text` and of the forms it may be an inflection of.
    pub fn look_up_inflected(&self, text: &str) -> Vec<(Match, Vec<Entry>)> {
        deinflect(text)
            .into_iter()
            .filter_map(|m| {
                let entries: Vec<Entry> = self
                    .lookup(&m.base)
                    .into_iter()
                    .filter(|e| m.kind.is_none_or(|k| e.takes(k)))
                    .collect();
                (!entries.is_empty()).then_some((m, entries))
            })
            .collect()
    }

    /// `text` cut into the longest words the dictionary knows.
    pub fn segment(&self, text: &str) -> Vec<Token> {
        let chars: Vec<char> = text.chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            if !is_japanese(chars[i]) {
                let start = i;
                while i < chars.len() && !is_japanese(chars[i]) {
                    i += 1;
                }
                tokens.push(Token::between(
                    &chars[start..i].iter().collect::<String>(),
                    "",
                ));
                continue;
            }
            let mut end = chars.len().min(i + LONGEST);
            while end > i && !is_japanese(chars[end - 1]) {
                end -= 1;
            }
            let mut n = self.longest_at(&chars, i, end);
            // A particle followed by a word reads better than a rare word
            // that swallows it: は + まだ, not はま + だ.
            if n > 1
                && PARTICLES.contains(chars[i])
                && !chars[i..i + n].iter().copied().any(is_kanji)
            {
                let next = self.longest_at(&chars, i + 1, chars.len().min(i + 1 + LONGEST));
                if 1 + next > n {
                    n = 1;
                }
            }
            if n > 0 {
                let surface: String = chars[i..i + n].iter().collect();
                let (found, entries) = self
                    .look_up_inflected(&surface)
                    .into_iter()
                    .next()
                    .expect("a surface with a longest match has an entry");
                let reading = reading_of(&surface, &found, &entries[0]);
                tokens.push(Token::word(&surface, reading, Some(surface.clone()), "ja"));
                i += n;
            } else {
                tokens.push(Token::word(&chars[i].to_string(), None, None, "ja"));
                i += 1;
            }
        }
        tokens
    }

    fn longest_at(&self, chars: &[char], start: usize, end: usize) -> usize {
        for n in (1..=end.saturating_sub(start)).rev() {
            if !is_japanese(chars[start + n - 1]) {
                continue;
            }
            let word: String = chars[start..start + n].iter().collect();
            if !self.look_up_inflected(&word).is_empty() {
                return n;
            }
        }
        0
    }
}

/// The reading shown above a word written with kanji: the dictionary's
/// reading of the form it was taken back to, with the ending as written.
fn reading_of(surface: &str, found: &Match, entry: &Entry) -> Option<String> {
    if !surface.chars().any(is_kanji) {
        return None;
    }
    if let Some((_, usual)) = USUAL.iter().find(|(w, _)| *w == surface) {
        return Some((*usual).to_owned());
    }
    let base = &found.base;
    let reading = entry.reading_for(base)?;
    let base_chars: Vec<char> = base.chars().collect();
    let surface_chars: Vec<char> = surface.chars().collect();
    // 来る is read き, こ or く by what follows it.
    if base.ends_with("来る")
        && reading.ends_with("くる")
        && surface_chars.len() > base_chars.len() - 2 + 1
    {
        let next = surface_chars[base_chars.len() - 1];
        let vowel = if "たてま".contains(next) {
            'き'
        } else if "なよいられさ".contains(next) {
            'こ'
        } else {
            'く'
        };
        let kept: String = reading.chars().take(reading.chars().count() - 2).collect();
        let tail: String = surface_chars[base_chars.len() - 1..].iter().collect();
        return Some(format!("{kept}{vowel}{tail}"));
    }
    // The part of the word that is the same kana in both: the ending.
    let common = base_chars
        .iter()
        .zip(&surface_chars)
        .take_while(|(a, b)| a == b)
        .count();
    let base_tail: String = base_chars[common..].iter().collect();
    let mut reading = reading.to_owned();
    if !base_tail.is_empty() {
        if !reading.ends_with(&base_tail) {
            return Some(reading);
        }
        reading.truncate(reading.len() - base_tail.len());
    }
    let tail: String = surface_chars[common..].iter().collect();
    Some(format!("{reading}{tail}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const JMDICT: &str = "食べる\tたべる\tv1,vt\tto eat\\nto live on\t1\t吃\n\
        見る|観る\tみる\tv1,vt\tto see\t1\t看\n\
        来る\tくる\tvk\tto come\t1\t来\n\
        する\tする\tvs-i\tto do\t1\t做\n\
        高い\tたかい\tadj-i\thigh\\nexpensive\t1\t\n\
        私\tわたし\tpn\tI\t1\t我\n\
        は\tは\tprt\t(topic marker)\t1\t\n\
        学校\tがっこう\tn\tschool\t1\t学校\n";

    fn ja() -> JapaneseDictionary {
        JapaneseDictionary::from_bytes(JMDICT.as_bytes().to_vec())
    }

    #[test]
    fn verbs_and_adjectives_are_taken_back_to_their_dictionary_form() {
        let ja = ja();
        let (found, entries) = ja.look_up_inflected("食べました").remove(0);
        assert_eq!(found.base, "食べる");
        assert_eq!(found.steps, ["polite past"]);
        assert_eq!(entries[0].senses, ["to eat", "to live on"]);
        assert_eq!(ja.look_up_inflected("見なかった")[0].0.base, "見る");
        assert_eq!(ja.look_up_inflected("高くなかった")[0].0.base, "高い");
        assert_eq!(ja.look_up_inflected("勉強した").len(), 0);
        assert_eq!(ja.look_up_inflected("来ました")[0].0.base, "来る");
    }

    #[test]
    fn an_entry_is_found_by_any_writing_and_read_in_full() {
        let ja = ja();
        assert_eq!(ja.size(), 8);
        let found = ja.lookup("観る");
        assert_eq!(found[0].headword(), "見る");
        assert_eq!(found[0].chinese, ["看"]);
        assert_eq!(ja.lookup("たべる")[0].kanji, ["食べる"]);
    }

    #[test]
    fn a_line_is_cut_with_readings_over_its_kanji() {
        let tokens = ja().segment("私は学校");
        let words: Vec<_> = tokens.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(words, ["私", "は", "学校"]);
        assert_eq!(tokens[0].reading.as_deref(), Some("わたし"));
        assert_eq!(tokens[2].reading.as_deref(), Some("がっこう"));
        let eaten = ja().segment("食べました");
        assert_eq!(eaten[0].reading.as_deref(), Some("たべました"));
    }

    #[test]
    fn deinflection_is_bounded() {
        assert!(deinflect("ませんでしたらっしゃいませ").len() <= 64);
        assert_eq!(deinflect("x")[0].base, "x");
    }
}
