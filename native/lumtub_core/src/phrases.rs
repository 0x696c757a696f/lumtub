//! Multi-word expressions in a subtitle line: English phrasal verbs and
//! idioms (`give up`, `in spite of`), German separable verbs (`Ich rufe
//! dich morgen an` is `anrufen`), and the multi-word entries of the other
//! languages.
//!
//! The dictionaries list such expressions in two ways: as a headword with
//! spaces (the English pack, and the Wiktionary packs since they keep short
//! phrases), and for German as one word the clause splits (`anrufen`). The
//! first kind is read once when the dictionary opens into an index from
//! the first word of each phrase to its candidates, so a click only tries
//! the phrases that start with a word near it. Words match by lemma: the
//! dictionary's own forms (`gave` is a form of `give`) say what a word is a
//! form of.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::os::raw::c_char;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::lexicon::{Lexicon, open_lexicons};
use crate::taste::{give_json, text};

/// Most words a phrase may have to be indexed.
const MOST_WORDS: usize = 6;
/// Most words that may stand between a verb and its particle.
const MOST_GAP: usize = 4;
/// How far before the clicked word a phrase may start.
const REACH: usize = 12;
/// Most words of a line looked at.
const MOST_TOKENS: usize = 200;
/// Most matches answered.
const MOST_MATCHES: usize = 3;

/// A phrase of the dictionary: its words in lower case and its entry.
struct Phrase {
    words: Vec<String>,
    entry: i64,
}

/// The dictionary's phrases by their first word.
#[derive(Default)]
pub struct PhraseIndex {
    by_first: HashMap<String, Vec<Phrase>>,
}

impl PhraseIndex {
    /// Reads every headword with a space from [db]'s term table.
    pub fn load(db: &Connection) -> PhraseIndex {
        let mut index = PhraseIndex::default();
        let Ok(mut query) =
            db.prepare("SELECT key, entry FROM term WHERE form = 0 AND instr(key, ' ') > 0")
        else {
            return index;
        };
        let Ok(rows) = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        }) else {
            return index;
        };
        // A headword is stored as written, in lower case and folded: once.
        let mut seen = HashSet::new();
        for (key, entry) in rows.flatten() {
            let lower = key.to_lowercase();
            let words: Vec<String> = lower.split(' ').map(str::to_string).collect();
            if words.len() < 2
                || words.len() > MOST_WORDS
                || words.iter().any(|w| w.is_empty())
                || wildcard(&words[0]).is_some()
                || !seen.insert((lower, entry))
            {
                continue;
            }
            index
                .by_first
                .entry(words[0].clone())
                .or_default()
                .push(Phrase { words, entry });
        }
        index
    }

    pub fn is_empty(&self) -> bool {
        self.by_first.is_empty()
    }
}

/// A word of the line and whether punctuation (a comma, a full stop)
/// stands between it and the word before.
#[derive(Debug, Deserialize)]
pub struct Token {
    #[serde(rename = "k")]
    pub text: String,
    #[serde(rename = "b", default)]
    pub brk: bool,
}

/// An expression found: its headword, the dictionary line, the words of the
/// line it is made of (their places, in order) and whether other words
/// stand between them.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PhraseMatch {
    pub head: String,
    pub line: String,
    pub at: Vec<usize>,
    pub gap: bool,
}

/// What stands for a person or thing in a headword (`give sb a hand`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wild {
    /// Up to three words.
    Some,
    /// Exactly one word.
    One,
}

fn wildcard(word: &str) -> Option<Wild> {
    match word {
        "sb" | "sb." | "sth" | "sth." | "someone" | "somebody" | "something" => Some(Wild::Some),
        "one's" | "oneself" | "one" => Some(Wild::One),
        _ => None,
    }
}

/// Second words of English phrasal verbs, which may come after the verb's
/// object (`turn the light off`).
const PARTICLES: &[&str] = &[
    "up", "down", "out", "off", "on", "in", "over", "away", "back", "around", "round", "about",
    "along", "apart", "aside", "through", "together", "across", "forward", "behind", "by", "under",
    "ahead",
];

/// Words that end a phrasal verb's object: the particle after one of them
/// belongs to something else (`go to the shop on Monday`).
const BARRIERS: &[&str] = &[
    "to", "on", "in", "at", "of", "for", "with", "from", "by", "and", "or", "but", "that", "which",
    "who", "whom", "whose", "because", "if", "when", "while", "as", "than", "so", "into", "onto",
    "over", "under", "up", "down", "out", "off", "away", "back", "about", "around", "through",
    "after", "before", "is", "are", "was", "were", "be", "been", "am", "do", "does", "did", "not",
    "will", "would", "can", "could", "should", "must", "may", "might", "has", "have", "had",
];

/// Little words that make no phrase alone (`be on`, `in on`).
const LITTLE: &[&str] = &[
    "a", "an", "the", "be", "am", "is", "are", "was", "were", "been", "do", "does", "did", "have",
    "has", "had", "will", "would", "can", "could", "shall", "should", "may", "might", "must", "to",
    "of", "in", "on", "at", "by", "for", "with", "from", "up", "down", "out", "off", "over", "it",
    "i", "you", "he", "she", "we", "they", "me", "him", "her", "us", "them", "my", "your", "his",
    "its", "our", "their", "this", "that", "and", "or", "but", "if", "so", "as", "not", "no",
];

/// German particles that leave their verb and end the clause.
const SEPARABLE: &[&str] = &[
    "ab", "an", "auf", "aus", "bei", "ein", "fest", "fort", "her", "hin", "los", "mit", "nach",
    "vor", "weg", "weiter", "zu", "zurück", "zusammen", "um", "hoch", "herum", "heraus", "hinaus",
    "herein", "hinein", "heim", "vorbei", "dazu", "dabei", "davon", "nieder", "wieder", "durch",
    "hervor", "voran", "vorab", "empor", "entgegen", "umher", "runter", "rauf", "rein", "raus",
    "rüber", "rum",
];

impl Lexicon {
    /// The words [word] may stand for in a phrase: itself in lower case and
    /// the words the dictionary says it is a form of.
    fn stands_for(&self, word: &str) -> Vec<String> {
        let mut out = vec![word.to_lowercase()];
        for found in self.find(word) {
            if !found.form {
                continue;
            }
            let head = found.line.split('\t').next().unwrap_or("").to_lowercase();
            if !head.is_empty() && !out.contains(&head) {
                out.push(head);
            }
        }
        out
    }

    /// The expressions of the dictionary that the word at [at] of [tokens]
    /// belongs to, the longest first. English verbs and their particles may
    /// stand apart (`give it up`); other expressions are side by side, and
    /// none reaches across a break. In German a verb and the particle that
    /// ends its clause are joined (`rufe … an` is `anrufen`).
    pub fn phrases(&self, language: &str, tokens: &[Token], at: usize) -> Vec<PhraseMatch> {
        if at >= tokens.len() {
            return Vec::new();
        }
        let search = Search {
            lexicon: self,
            tokens,
            english: language == "en",
            stands: RefCell::new(vec![None; tokens.len()]),
        };
        let mut found = search.indexed(at);
        if language == "de" {
            found.extend(search.separable(at));
        }
        // The most words first, then side by side before apart, then the
        // shortest stretch.
        found.sort_by_key(|m| {
            (
                std::cmp::Reverse(m.at.len()),
                m.gap,
                m.at.last().unwrap_or(&0) - m.at.first().unwrap_or(&0),
            )
        });
        let mut seen = HashSet::new();
        found.retain(|m| seen.insert(m.head.to_lowercase()));
        found.truncate(MOST_MATCHES);
        found
    }
}

struct Search<'a> {
    lexicon: &'a Lexicon,
    tokens: &'a [Token],
    english: bool,
    /// What each word may stand for, asked once.
    stands: RefCell<Vec<Option<Vec<String>>>>,
}

impl Search<'_> {
    fn stands_for(&self, at: usize) -> Vec<String> {
        if let Some(known) = &self.stands.borrow()[at] {
            return known.clone();
        }
        let words = self.lexicon.stands_for(&self.tokens[at].text);
        self.stands.borrow_mut()[at] = Some(words.clone());
        words
    }

    fn is(&self, at: usize, word: &str) -> bool {
        self.stands_for(at).iter().any(|w| w == word)
    }

    /// The phrases of the index that include the word at [at].
    fn indexed(&self, at: usize) -> Vec<PhraseMatch> {
        let mut found = Vec::new();
        for start in at.saturating_sub(REACH)..=at {
            for first in self.stands_for(start) {
                for phrase in self
                    .lexicon
                    .phrase_index
                    .by_first
                    .get(&first)
                    .into_iter()
                    .flatten()
                {
                    // `be on` is not worth a card.
                    if self.english
                        && phrase
                            .words
                            .iter()
                            .all(|w| wildcard(w).is_some() || LITTLE.contains(&w.as_str()))
                    {
                        continue;
                    }
                    let mut used = Vec::new();
                    let mut gap = false;
                    if self.walk(phrase, 0, start, &mut used, &mut gap)
                        && used.contains(&at)
                        && let Some((head, line)) = self.lexicon.entry_of(phrase.entry)
                    {
                        found.push(PhraseMatch {
                            head,
                            line,
                            at: used,
                            gap,
                        });
                    }
                }
            }
        }
        found
    }

    /// Whether the phrase's words from [k] on match the line from [pos],
    /// the places of the matched words going to [used].
    fn walk(
        &self,
        phrase: &Phrase,
        k: usize,
        pos: usize,
        used: &mut Vec<usize>,
        gap: &mut bool,
    ) -> bool {
        let words = &phrase.words;
        if k == words.len() {
            return true;
        }
        let word = &words[k];
        if let Some(kind) = wildcard(word) {
            if k + 1 == words.len() {
                return true;
            }
            let most = if kind == Wild::Some { 3 } else { 1 };
            for count in 1..=most {
                let end = pos + count;
                if end > self.tokens.len() || (pos..end).any(|i| self.tokens[i].brk) {
                    break;
                }
                if self.walk(phrase, k + 1, end, used, gap) {
                    return true;
                }
            }
            return false;
        }
        if pos < self.tokens.len() && (k == 0 || !self.tokens[pos].brk) && self.is(pos, word) {
            used.push(pos);
            if self.walk(phrase, k + 1, pos + 1, used, gap) {
                return true;
            }
            used.pop();
        }
        // A phrasal verb's object may come between the verb and its
        // particle: take the light, turn it off.
        if k == 1
            && self.english
            && PARTICLES.contains(&word.as_str())
            && !BARRIERS.contains(&words[0].as_str())
        {
            for gap_len in 1..=MOST_GAP {
                let at = pos + gap_len;
                if at >= self.tokens.len() {
                    break;
                }
                let between = pos..at;
                if between.clone().any(|i| {
                    self.tokens[i].brk
                        || BARRIERS.contains(&self.tokens[i].text.to_lowercase().as_str())
                }) || self.tokens[at].brk
                {
                    break;
                }
                if self.is(at, word) {
                    used.push(at);
                    *gap = true;
                    if self.walk(phrase, k + 1, at + 1, used, gap) {
                        return true;
                    }
                    *gap = false;
                    used.pop();
                }
            }
        }
        false
    }

    /// German verbs whose particle ends the clause: the verb and the
    /// particle at [at] (or the particle after the verb at [at]) joined are
    /// a verb of the dictionary.
    fn separable(&self, at: usize) -> Vec<PhraseMatch> {
        let tokens = self.tokens;
        let ends_clause = |j: usize| j + 1 == tokens.len() || tokens[j + 1].brk;
        let particle = |j: usize| {
            ends_clause(j) && SEPARABLE.contains(&tokens[j].text.to_lowercase().as_str())
        };
        let mut pairs = Vec::new();
        if particle(at) {
            for i in (at.saturating_sub(MOST_GAP + 1)..at).rev() {
                if (i + 1..=at).any(|m| tokens[m].brk) {
                    break;
                }
                pairs.push((i, at));
            }
        }
        for (j, token) in tokens
            .iter()
            .enumerate()
            .take(at + MOST_GAP + 2)
            .skip(at + 1)
        {
            if token.brk {
                break;
            }
            if particle(j) {
                pairs.push((at, j));
            }
        }
        let mut found = Vec::new();
        for (i, j) in pairs {
            let part = tokens[j].text.to_lowercase();
            for lemma in self.stands_for(i) {
                if lemma == part {
                    continue;
                }
                if let Some((head, line)) = self.lexicon.verb_named(&format!("{part}{lemma}")) {
                    found.push(PhraseMatch {
                        head,
                        line,
                        at: vec![i, j],
                        gap: j > i + 1,
                    });
                    break;
                }
            }
        }
        found
    }
}

impl Lexicon {
    /// The headword and line of entry [id].
    fn entry_of(&self, id: i64) -> Option<(String, String)> {
        let line: String = self
            .db
            .prepare_cached("SELECT line FROM entry WHERE id = ?1")
            .ok()?
            .query_row([id], |row| row.get(0))
            .ok()?;
        let head = line.split('\t').next()?.to_string();
        Some((head, line))
    }

    /// The headword and line of the verb [word], when the dictionary has
    /// it with meanings of its own.
    fn verb_named(&self, word: &str) -> Option<(String, String)> {
        self.find_exact(word).into_iter().find_map(|found| {
            let columns: Vec<&str> = found.line.split('\t').collect();
            let pos = columns.get(3).copied().unwrap_or("");
            let meanings = columns.get(4).is_some_and(|c| !c.is_empty())
                || columns.get(5).is_some_and(|c| !c.is_empty());
            (!found.form && meanings && (pos.is_empty() || pos.split('|').any(|p| p == "v.")))
                .then(|| (columns[0].to_string(), found.line.clone()))
        })
    }
}

/// Looks for the expressions the word [at] of a line belongs to, [json]
/// being `{language, tokens: [{k, b}, …], at}`: `k` a word of the line and
/// `b` true when punctuation stands before it. Answers `{"matches": [{head,
/// line, at, gap}, …]}`, or `{"error"}` when the language has no open
/// dictionary.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_lexicon_phrases(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        language: String,
        tokens: Vec<Token>,
        at: usize,
    }
    #[derive(Serialize)]
    struct Answer {
        matches: Vec<PhraseMatch>,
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
            let lexicon = open
                .get(&ask.language)
                .ok_or_else(|| format!("no dictionary for {}", ask.language))?;
            let tokens = &ask.tokens[..ask.tokens.len().min(MOST_TOKENS)];
            Ok(Answer {
                matches: lexicon.phrases(&ask.language, tokens, ask.at),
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

    /// A dictionary file with [rows] as (line, terms): terms being
    /// (key, form).
    fn dictionary(name: &str, language: &str, rows: &[(&str, &[(&str, i64)])]) -> Lexicon {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("lumtub-phrases-{name}-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("d.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE entry(id INTEGER PRIMARY KEY, line TEXT NOT NULL);
             CREATE TABLE term(key TEXT NOT NULL, entry INTEGER NOT NULL, form INTEGER NOT NULL, PRIMARY KEY(key, entry)) WITHOUT ROWID;
             INSERT INTO meta VALUES ('version', '1');",
        )
        .unwrap();
        for (id, (line, terms)) in rows.iter().enumerate() {
            db.execute(
                "INSERT INTO entry VALUES (?1, ?2)",
                rusqlite::params![id as i64 + 1, line],
            )
            .unwrap();
            for (key, form) in *terms {
                db.execute(
                    "INSERT OR IGNORE INTO term VALUES (?1, ?2, ?3)",
                    rusqlite::params![key, id as i64 + 1, form],
                )
                .unwrap();
            }
        }
        drop(db);
        Lexicon::open(language, path.to_str().unwrap()).unwrap()
    }

    /// Words with a break before the ones that follow punctuation.
    fn line(text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut brk = false;
        for piece in text.split(' ') {
            let word = piece.trim_matches(|c: char| ".,!?;:".contains(c));
            if !word.is_empty() {
                tokens.push(Token {
                    text: word.to_string(),
                    brk,
                });
            }
            brk = piece.ends_with(|c: char| ".,!?;:".contains(c));
        }
        tokens
    }

    fn english() -> Lexicon {
        dictionary(
            "en",
            "en",
            &[
                (
                    "give\tgɪv\tv. 给\tp:gave/d:given",
                    &[("give", 0), ("gave", 1), ("given", 1)],
                ),
                ("give up\t\tv. 放弃", &[("give up", 0), ("Give up", 0)]),
                ("look forward to\t\tv. 期待", &[("look forward to", 0)]),
                (
                    "look\tlʊk\tv. 看\tp:looked/i:looking",
                    &[("look", 0), ("looked", 1), ("looking", 1)],
                ),
                ("in spite of\t\tprep. 尽管", &[("in spite of", 0)]),
                ("be on\t\tv. 进行", &[("be on", 0)]),
                ("go on\t\tv. 继续", &[("go on", 0)]),
                ("give sb a hand\t\tv. 帮忙", &[("give sb a hand", 0)]),
                ("turn off\t\tv. 关掉", &[("turn off", 0)]),
                ("turn\ttɜːn\tv. 转\tp:turned", &[("turn", 0), ("turned", 1)]),
                ("go\tgoʊ\tv. 去\tp:went", &[("go", 0), ("went", 1)]),
                ("be\tbiː\tv. 是\tp:was", &[("be", 0), ("is", 1)]),
            ],
        )
    }

    fn heads(found: &[PhraseMatch]) -> Vec<&str> {
        found.iter().map(|m| m.head.as_str()).collect()
    }

    #[test]
    fn english_phrasal_verb_with_a_gap() {
        let lexicon = english();
        assert!(!lexicon.phrase_index.is_empty());
        let tokens = line("She gave the whole thing up");
        for at in [1, 5] {
            let found = lexicon.phrases("en", &tokens, at);
            assert_eq!(heads(&found), ["give up"]);
            assert_eq!(found[0].at, [1, 5]);
            assert!(found[0].gap);
        }
        // The words between are not part of it.
        assert!(lexicon.phrases("en", &tokens, 3).is_empty());
        // Five words between are too many.
        let far = line("She gave the whole big old thing up");
        assert!(lexicon.phrases("en", &far, 1).is_empty());
    }

    #[test]
    fn english_contiguous_idioms_and_forms() {
        let lexicon = english();
        let tokens = line("We were looking forward to it in spite of everything");
        assert_eq!(
            heads(&lexicon.phrases("en", &tokens, 3)),
            ["look forward to"]
        );
        assert_eq!(heads(&lexicon.phrases("en", &tokens, 1)), [] as [&str; 0]);
        let found = lexicon.phrases("en", &tokens, 7);
        assert_eq!(heads(&found), ["in spite of"]);
        assert_eq!(found[0].at, [6, 7, 8]);
        assert!(!found[0].gap);
        assert!(lexicon.phrases("en", &tokens, 5).is_empty());
        assert!(lexicon.phrases("en", &tokens, 9).is_empty());
    }

    #[test]
    fn no_match_across_sentences_or_after_a_preposition() {
        let lexicon = english();
        assert!(
            lexicon
                .phrases("en", &line("I will give. Up we go"), 2)
                .is_empty()
        );
        assert!(
            lexicon
                .phrases("en", &line("I gave, up to him"), 1)
                .is_empty()
        );
        // A different clause: `go on` is not `go to the shop on Monday`.
        assert!(
            lexicon
                .phrases("en", &line("I go to the shop on Monday"), 1)
                .is_empty()
        );
        // Contiguous, it is a phrase; `be on` alone is not worth one.
        assert_eq!(
            heads(&lexicon.phrases("en", &line("Let us go on now"), 2)),
            ["go on"]
        );
        assert!(
            lexicon
                .phrases("en", &line("It is on the table"), 2)
                .is_empty()
        );
    }

    #[test]
    fn english_placeholders_and_object_between() {
        let lexicon = english();
        let found = lexicon.phrases("en", &line("Please give my brother a hand"), 1);
        assert_eq!(heads(&found), ["give sb a hand"]);
        assert_eq!(found[0].at, [1, 4, 5]);
        let found = lexicon.phrases("en", &line("He turned the light off"), 4);
        assert_eq!(heads(&found), ["turn off"]);
    }

    #[test]
    fn german_separable_verb_at_the_end_of_the_clause() {
        let lexicon = dictionary(
            "de",
            "de",
            &[
                ("anrufen\t\t\tv.\tv. 打电话\tv. call", &[("anrufen", 0)]),
                (
                    "rufen\t\t\tv.\tv. 叫\tv. shout",
                    &[("rufen", 0), ("rufe", 1)],
                ),
                ("ankommen\t\t\tv.\tv. 到达\tv. arrive", &[("ankommen", 0)]),
                (
                    "kommen\t\t\tv.\tv. 来\tv. come",
                    &[("kommen", 0), ("kommt", 1)],
                ),
                (
                    "Haus\t\t\tn.\tn. 房子\tn. house",
                    &[("Haus", 0), ("haus", 0)],
                ),
            ],
        );
        let tokens = line("Ich rufe dich morgen an");
        for at in [1, 4] {
            let found = lexicon.phrases("de", &tokens, at);
            assert_eq!(heads(&found), ["anrufen"]);
            assert_eq!(found[0].at, [1, 4]);
        }
        assert!(lexicon.phrases("de", &tokens, 2).is_empty());
        // The particle begins the clause's last words only when it ends it.
        assert!(
            lexicon
                .phrases("de", &line("Ich rufe an dich nicht"), 1)
                .is_empty()
        );
        // Across a comma it is another clause.
        assert!(
            lexicon
                .phrases("de", &line("Ich rufe dich, morgen an"), 1)
                .is_empty()
        );
        assert_eq!(
            heads(&lexicon.phrases("de", &line("Der Zug kommt gleich an."), 2)),
            ["ankommen"]
        );
        // A noun is no verb.
        assert!(
            lexicon
                .phrases("de", &line("Das ist das Haus an"), 3)
                .is_empty()
        );
    }

    #[test]
    fn other_languages_side_by_side() {
        let lexicon = dictionary(
            "fr",
            "fr",
            &[(
                "tout à fait\t\t\tadv.\tadv. 完全\tadv. quite",
                &[("tout à fait", 0)],
            )],
        );
        let found = lexicon.phrases("fr", &line("C'est tout à fait vrai"), 2);
        assert_eq!(heads(&found), ["tout à fait"]);
        assert!(lexicon.phrases("fr", &line("tout, à fait"), 1).is_empty());
    }
}
