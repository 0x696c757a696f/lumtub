//! Ranking a word's senses by the line it was clicked in.
//!
//! The words of the line, of the lines either side of it and of its
//! translation are the context. Each sense of the dictionary entry scores
//! the words it shares with that context (each counted once), a word and a
//! form of it being the same word: the dictionary's own form rows say what
//! a word is a form of. The clicked word, and its forms, say nothing about
//! a sense and do not count. The best sense moves first only when it beats
//! the next by at least one; otherwise the order is the dictionary's. No
//! sense is ever dropped.

use std::collections::{HashMap, HashSet};
use std::os::raw::c_char;

use serde::{Deserialize, Serialize};

use crate::lexicon::{Lexicon, open_lexicons};
use crate::taste::{give_json, text};

/// Most context texts read.
const MOST_TEXTS: usize = 16;
/// Most lists of senses ranked in one call.
const MOST_LISTS: usize = 8;
/// Most senses in a list.
const MOST_SENSES: usize = 256;
/// The dictionary whose forms say what an English word is a form of.
const LEMMA_LANGUAGE: &str = "en";

/// English words that tie a sentence together and tell nothing of a
/// sense, and the same little words of other languages, so a line in
/// Latin letters is not matched by them. Longer than the three letters
/// the cut-off drops.
const LITTLE: &[&str] = &[
    "the",
    "and",
    "that",
    "this",
    "with",
    "for",
    "from",
    "was",
    "were",
    "are",
    "been",
    "being",
    "have",
    "has",
    "had",
    "not",
    "but",
    "you",
    "your",
    "his",
    "her",
    "its",
    "our",
    "their",
    "they",
    "them",
    "who",
    "whom",
    "whose",
    "which",
    "what",
    "when",
    "where",
    "why",
    "how",
    "will",
    "would",
    "can",
    "could",
    "shall",
    "should",
    "may",
    "might",
    "must",
    "does",
    "did",
    "done",
    "into",
    "onto",
    "over",
    "under",
    "than",
    "then",
    "there",
    "here",
    "these",
    "those",
    "some",
    "any",
    "each",
    "every",
    "such",
    "other",
    "another",
    "also",
    "very",
    "too",
    "just",
    "about",
    "out",
    "off",
    "one",
    "ones",
    "all",
    "more",
    "most",
    "less",
    "person",
    "thing",
    "something",
    "someone",
    "etc",
    "usually",
    "especially",
    "often",
    "used",
    "use",
    "make",
    "made",
    "way",
    "having",
    "doing",
    "it's",
    "don't",
    "that's",
    "i'm",
    "you're",
    "der",
    "die",
    "das",
    "und",
    "nicht",
    "ein",
    "eine",
    "ich",
    "sie",
    "wir",
    "ihr",
    "mit",
    "von",
    "les",
    "des",
    "une",
    "est",
    "pas",
    "que",
    "qui",
    "dans",
    "pour",
    "sur",
    "vous",
    "nous",
    "los",
    "las",
    "del",
    "por",
    "con",
    "una",
    "para",
    "como",
    "che",
    "non",
    "per",
];

/// Whether [c] is a letter or a mark (`\p{L}` and `\p{M}`).
fn is_word_char(c: char) -> bool {
    c.is_alphabetic()
        || matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

fn is_han(c: char) -> bool {
    ('\u{3400}'..='\u{9FFF}').contains(&c)
}

/// Words of three letters and more but the common little ones, and for
/// Chinese each pair of neighbouring characters, all in lower case.
pub fn content_words(source: &str) -> HashSet<String> {
    let lower: Vec<char> = source.to_lowercase().chars().collect();
    let mut out = HashSet::new();
    let mut i = 0;
    while i < lower.len() {
        if !is_word_char(lower[i]) {
            i += 1;
            continue;
        }
        // A run of letters, joined by apostrophes between letters.
        let mut run = String::new();
        let mut han = Vec::new();
        while i < lower.len() {
            let c = lower[i];
            if is_word_char(c) {
                run.push(c);
                i += 1;
            } else if matches!(c, '\'' | '’') && lower.get(i + 1).copied().is_some_and(is_word_char)
            {
                run.push('\'');
                i += 1;
            } else {
                break;
            }
        }
        if run.chars().any(is_han) {
            for c in run.chars() {
                if is_han(c) {
                    han.push(c);
                } else {
                    bigrams(&mut han, &mut out);
                }
            }
            bigrams(&mut han, &mut out);
        } else if run.encode_utf16().count() > 2 && !LITTLE.contains(&run.as_str()) {
            out.insert(run);
        }
    }
    out
}

/// Adds each pair of neighbouring characters of [chars] to [out], and
/// empties [chars].
fn bigrams(chars: &mut Vec<char>, out: &mut HashSet<String>) {
    for pair in chars.windows(2) {
        out.insert(pair.iter().collect());
    }
    chars.clear();
}

/// Whether [word] is made of Latin letters only, so it may have lemmas.
fn is_latin(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || ('\u{e0}'..='\u{24f}').contains(&c))
}

/// [sense] without its leading parts of speech (`n. `, `vt. `).
fn without_tags(sense: &str) -> &str {
    let mut rest = sense.trim_start();
    loop {
        let letters = rest.chars().take_while(char::is_ascii_alphabetic).count();
        if (1..=5).contains(&letters) && rest[letters..].starts_with('.') {
            rest = rest[letters + 1..].trim_start();
        } else {
            return rest;
        }
    }
}

impl Lexicon {
    /// The words [word] is a form of, in lower case, as the dictionary's
    /// rows say; for a word the dictionary lacks with an apostrophe, those
    /// of the part before it.
    pub fn lemmas(&self, word: &str) -> Vec<String> {
        let mut found = self.find(word);
        if found.is_empty()
            && let Some(at) = word.find('\'')
        {
            found = self.find(&word[..at]);
        }
        let mut out: Vec<String> = Vec::new();
        for entry in found {
            let head = entry.line.split('\t').next().unwrap_or("").to_lowercase();
            if !head.is_empty() && head != word && !out.contains(&head) {
                out.push(head);
            }
        }
        out
    }
}

/// The lemmas of [word], asked of [lexicon] once.
fn lemmas_cached<'c>(
    cache: &'c mut HashMap<String, Vec<String>>,
    lexicon: Option<&Lexicon>,
    word: &str,
) -> &'c [String] {
    cache
        .entry(word.to_string())
        .or_insert_with(|| lexicon.map_or_else(Vec::new, |l| l.lemmas(word)))
}

/// What a context says about senses: its words, the forms they stand
/// for, and the words that say nothing.
pub struct Context<'a> {
    words: HashSet<String>,
    skip: HashSet<&'a str>,
    lexicon: Option<&'a Lexicon>,
    cache: HashMap<String, Vec<String>>,
}

impl<'a> Context<'a> {
    /// The context of [texts], without the words of [skip]; [lexicon] gives
    /// lemmas.
    pub fn new(texts: &[String], skip: &'a [String], lexicon: Option<&'a Lexicon>) -> Self {
        let mut context = Context {
            words: HashSet::new(),
            skip: skip.iter().map(String::as_str).collect(),
            lexicon,
            cache: HashMap::new(),
        };
        for text in texts {
            for word in content_words(text) {
                if word.encode_utf16().count() > 2 && is_latin(&word) {
                    let lemmas = context.lemmas(&word).to_vec();
                    context.words.extend(lemmas);
                }
                context.words.insert(word);
            }
        }
        context
    }

    fn lemmas(&mut self, word: &str) -> &[String] {
        lemmas_cached(&mut self.cache, self.lexicon, word)
    }

    /// How many words of [sense] the context has, once each.
    fn overlap(&mut self, sense: &str) -> usize {
        let mut count = 0;
        for word in content_words(without_tags(sense)) {
            if self.skip.contains(word.as_str()) {
                continue;
            }
            let latin = word.encode_utf16().count() > 2 && is_latin(&word);
            if self.words.contains(&word)
                || (latin && {
                    let words = &self.words;
                    lemmas_cached(&mut self.cache, self.lexicon, &word)
                        .iter()
                        .any(|l| words.contains(l))
                })
            {
                count += 1;
            }
        }
        count
    }

    /// The order [senses] take: indexes, the best sense first when it
    /// shares at least one more word than any other, otherwise as they are.
    pub fn rank(&mut self, senses: &[String]) -> Vec<usize> {
        let same: Vec<usize> = (0..senses.len()).collect();
        if senses.len() < 2 || self.words.is_empty() {
            return same;
        }
        let scores: Vec<usize> = senses.iter().map(|s| self.overlap(s)).collect();
        let best = scores.iter().copied().max().unwrap_or(0);
        if best == 0 {
            return same;
        }
        let mut others = scores.clone();
        if let Some(at) = others.iter().position(|&s| s == best) {
            others.remove(at);
        }
        let next = others.into_iter().max().unwrap_or(0);
        if best - next < 1 {
            return same;
        }
        // Stable: the dictionary's order among equals.
        let mut order = same;
        order.sort_by(|&a, &b| scores[b].cmp(&scores[a]).then(a.cmp(&b)));
        order
    }
}

/// Ranks lists of senses by the line they were clicked in, [json] being
/// `{texts: [line, neighbouring lines, translation], skip: [word, …],
/// lists: [[sense, …], …]}`: `skip` the clicked word and its forms. Lemmas
/// come from the open English dictionary's form rows. Answers `{"order":
/// [[index, …], …]}`, one list of the senses' indexes in their new order
/// for each list, or `{"error"}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_senses_rank(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default)]
        skip: Vec<String>,
        lists: Vec<Vec<String>>,
    }
    #[derive(Serialize)]
    struct Answer {
        order: Vec<Vec<usize>>,
    }
    #[derive(Serialize)]
    struct Failed {
        error: String,
    }
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let answer = serde_json::from_str::<Ask>(unsafe { text(json, length) })
        .map_err(|e| e.to_string())
        .and_then(|ask| {
            let open = open_lexicons()
                .lock()
                .map_err(|_| "lexicons poisoned".to_string())?;
            let texts = &ask.texts[..ask.texts.len().min(MOST_TEXTS)];
            let mut context = Context::new(texts, &ask.skip, open.get(LEMMA_LANGUAGE));
            Ok(Answer {
                order: ask
                    .lists
                    .iter()
                    .take(MOST_LISTS)
                    .map(|list| context.rank(&list[..list.len().min(MOST_SENSES)]))
                    .collect(),
            })
        });
    match answer {
        Ok(found) => give_json(&found),
        Err(error) => give_json(&Failed { error }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    const BANK: [&str; 3] = [
        "n. A financial institution that accepts deposits and lends money.",
        "n. Sloping land beside a river or a lake.",
        "v. To tilt an aircraft in a turn.",
    ];

    fn senses(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn about(line: &str, around: &[&str]) -> Context<'static> {
        let mut texts = vec![line.to_string()];
        texts.extend(around.iter().map(|s| s.to_string()));
        let skip: &'static [String] = Box::leak(vec!["bank".to_string()].into_boxed_slice());
        Context::new(&texts, skip, None)
    }

    #[test]
    fn the_sense_sharing_the_most_words_goes_first() {
        let mut river = about("We sat on the bank of the river and watched the lake", &[]);
        assert_eq!(river.rank(&senses(&BANK)), [1, 0, 2]);
        let mut money = about("She deposits her money at the bank every week", &[]);
        assert_eq!(money.rank(&senses(&BANK))[0], 0);
    }

    #[test]
    fn no_clear_winner_no_change_and_nothing_dropped() {
        assert_eq!(
            about("The river and the money", &[]).rank(&senses(&BANK)),
            [0, 1, 2]
        );
        assert_eq!(
            about("Hello there my friend", &[]).rank(&senses(&BANK)),
            [0, 1, 2]
        );
        assert_eq!(about("river", &[]).rank(&senses(&BANK[1..2])), [0]);
        let mut none = Context::new(&[], &[], None);
        assert_eq!(none.rank(&senses(&BANK)), [0, 1, 2]);
        let mut order = about("a river lake", &[]).rank(&senses(&BANK));
        order.sort_unstable();
        assert_eq!(order, [0, 1, 2]);
    }

    #[test]
    fn ties_keep_the_dictionary_order_below_the_winner() {
        let list = senses(&[
            "n. first sense",
            "n. second sense",
            "n. river bank sense river",
        ]);
        assert_eq!(about("the river is wide", &[]).rank(&list), [2, 0, 1]);
    }

    #[test]
    fn the_neighbouring_line_counts_and_the_clicked_word_does_not() {
        let mut near = about("He went to the bank", &["Then he walked along the river"]);
        assert_eq!(near.rank(&senses(&BANK))[0], 1);
        let skip = senses(&["closed"]);
        let texts = senses(&["the bank closed"]);
        let mut repeats = Context::new(&texts, &skip, None);
        let list = senses(&["n. the bank itself", "n. a closed shop"]);
        assert_eq!(repeats.rank(&list)[0], 0);
    }

    #[test]
    fn chinese_lines_are_ranked_by_neighbouring_characters() {
        let texts = senses(&["他去银行取钱"]);
        let mut context = Context::new(&texts, &[], None);
        assert_eq!(context.rank(&senses(&["n. 河岸", "n. 银行；钱庄"]))[0], 1);
    }

    #[test]
    fn content_words_drop_little_words_and_pair_han_characters() {
        let words = content_words("The rivers' don't it's Zoë 银行取钱 a");
        assert!(words.contains("rivers"));
        assert!(words.contains("zoë"));
        assert!(!words.contains("the"));
        assert!(!words.contains("don't"));
        assert!(words.contains("银行") && words.contains("行取") && words.contains("取钱"));
        assert_eq!(without_tags("  n. vt. a thing"), "a thing");
        assert_eq!(without_tags("longer. words"), "longer. words");
    }

    #[test]
    fn forms_are_matched_by_their_lemma() {
        let folder = std::env::temp_dir().join(format!("lumtub-senses-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("en.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE entry(id INTEGER PRIMARY KEY, line TEXT NOT NULL);
             CREATE TABLE term(key TEXT NOT NULL, entry INTEGER NOT NULL, form INTEGER NOT NULL, PRIMARY KEY(key, entry)) WITHOUT ROWID;
             INSERT INTO meta VALUES ('version', '1');
             INSERT INTO entry VALUES (1, 'river\tn. 河'), (2, 'flood\tv. 淹');
             INSERT INTO term VALUES ('river', 1, 0), ('rivers', 1, 1), ('flood', 2, 0), ('flooded', 2, 1);",
        )
        .unwrap();
        drop(db);
        let lexicon = Lexicon::open("en", path.to_str().unwrap()).unwrap();
        assert_eq!(lexicon.lemmas("rivers"), ["river"]);
        assert!(lexicon.lemmas("river").is_empty());
        assert!(lexicon.lemmas("nothing").is_empty());
        // The line says `rivers flooded`; a sense names `river`.
        let skip: Vec<String> = Vec::new();
        let texts = senses(&["the rivers flooded"]);
        let mut context = Context::new(&texts, &skip, Some(&lexicon));
        let list = senses(&["n. a deposit", "n. beside a river"]);
        assert_eq!(context.rank(&list), [1, 0]);
        // And the other way: the line says `river`, a sense names `rivers`.
        let texts = senses(&["the river"]);
        let mut context = Context::new(&texts, &skip, Some(&lexicon));
        let list = senses(&["n. a deposit", "n. beside rivers"]);
        assert_eq!(context.rank(&list), [1, 0]);
        // Without the dictionary the forms differ.
        let mut bare = Context::new(&texts, &skip, None);
        assert_eq!(bare.rank(&list), [0, 1]);
        drop(context);
        drop(lexicon);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
