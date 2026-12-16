//! What the learner keeps, in the files the Flutter app keeps it in
//! (lib/learning/vocabulary.dart, known_words.dart, learner_model.dart,
//! review.dart `ReviewState`): `vocabulary.json` (the words saved from
//! cards), `known.json` (the words marked or imported as known),
//! `learner.json` (the signs of what the learner knows: lookups, 认识 /
//! 不认识) and, read only here, `review.json` (the review schedule). The
//! files are replaced whole and atomically, so a Flutter build reads
//! what this one wrote and the other way round.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::learning_license::{hex, parse_time};

/// Writes `text` to `path` through a temporary file, so the file is
/// never half written.
pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    let part = PathBuf::from(name);
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path)
}

/// The JSON object in `path`, or an empty one.
pub(crate) fn read_object(path: &Path) -> Map<String, Value> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|v| match v {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

/// Now as an ISO 8601 UTC time, as Dart writes `toUtc().toIso8601String()`.
pub(crate) fn iso_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    iso_of(now.as_millis() as i64)
}

pub(crate) fn iso_of(millis: i64) -> String {
    let (days, ms) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    // Civil date from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The kind of a vocabulary entry that is a whole line.
const SENTENCE: &str = "sentence";

/// A word of the vocabulary book, as the file holds it.
pub(crate) type Word = Map<String, Value>;

/// The key of `word`: its language and spelling, or for a sentence its
/// own key (a hash of its text).
pub(crate) fn word_key(word: &Word) -> String {
    let text = |name: &str| word.get(name).and_then(Value::as_str).unwrap_or("");
    let language = if text("language").is_empty() {
        "zh"
    } else {
        text("language")
    };
    if text("kind") != SENTENCE {
        return format!("{language}:{}", text("word"));
    }
    if !text("key").is_empty() {
        return text("key").to_owned();
    }
    let digest = Sha256::digest(text("word").trim().as_bytes());
    format!("{language}:s:{}", &hex(&digest)[..16])
}

/// The saved words (`vocabulary.json`).
#[derive(Default)]
pub(crate) struct Book {
    pub file: PathBuf,
    words: Vec<Word>,
    removed: BTreeMap<String, i64>,
    keys: HashSet<String>,
}

impl Book {
    pub fn open(file: PathBuf) -> Book {
        let mut book = Book {
            file,
            ..Book::default()
        };
        let json = read_object(&book.file);
        if let Some(Value::Array(list)) = json.get("words") {
            for item in list {
                let Value::Object(word) = item else { continue };
                if word
                    .get("word")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    continue;
                }
                let mut word = word.clone();
                if word
                    .get("language")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    word.insert("language".into(), "zh".into());
                }
                if book.keys.insert(word_key(&word)) {
                    book.words.push(word);
                }
            }
        }
        if let Some(Value::Object(removed)) = json.get("removed") {
            for (key, value) in removed {
                if let Some(at) = value.as_i64() {
                    book.removed.insert(key.clone(), at);
                }
            }
        }
        book
    }

    pub fn contains(&self, language: &str, word: &str) -> bool {
        self.keys.contains(&format!("{language}:{word}"))
    }

    pub fn word_count(&self) -> usize {
        self.words
            .iter()
            .filter(|w| w.get("kind").and_then(Value::as_str) != Some(SENTENCE))
            .count()
    }

    /// Saves `word` at the front, in place of one with its key.
    pub fn add(&mut self, mut word: Word) {
        let key = word_key(&word);
        if !self.keys.insert(key.clone()) {
            self.words.retain(|w| word_key(w) != key);
        }
        word.insert("edited".into(), iso_now().into());
        self.words.insert(0, word);
    }

    pub fn save(&self) -> std::io::Result<()> {
        let mut doc = json!({"version": 2, "words": self.words});
        if !self.removed.is_empty() {
            doc["removed"] = json!(self.removed);
        }
        write_atomic(&self.file, &doc.to_string())
    }
}

/// The words known (`known.json`), by `language:word` in lower case, with
/// when each was marked.
#[derive(Default)]
pub(crate) struct Known {
    pub file: PathBuf,
    keys: BTreeMap<String, i64>,
    imported: BTreeMap<String, i64>,
    removed: BTreeMap<String, i64>,
    imported_cleared: i64,
}

impl Known {
    pub fn open(file: PathBuf) -> Known {
        let mut known = Known {
            file,
            ..Known::default()
        };
        let json = read_object(&known.file);
        let into = |map: &mut BTreeMap<String, i64>, value: Option<&Value>| match value {
            // Version 1 kept plain lists, without times.
            Some(Value::Array(list)) => {
                for key in list.iter().filter_map(Value::as_str) {
                    map.insert(key.to_owned(), 0);
                }
            }
            Some(Value::Object(object)) => {
                for (key, value) in object {
                    if let Some(at) = value.as_i64() {
                        map.insert(key.clone(), at);
                    }
                }
            }
            _ => {}
        };
        into(&mut known.keys, json.get("words"));
        into(&mut known.imported, json.get("imported"));
        into(&mut known.removed, json.get("removed"));
        known.imported_cleared = json
            .get("importedCleared")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        known
    }

    pub fn key_of(language: &str, word: &str) -> String {
        format!("{language}:{}", word.to_lowercase())
    }

    pub fn has(&self, language: &str, word: &str) -> bool {
        let key = Known::key_of(language, word);
        self.keys.contains_key(&key) || self.imported.contains_key(&key)
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.keys.contains_key(key) || self.imported.contains_key(key)
    }

    /// Marks `key` known or not; whether anything changed.
    pub fn mark(&mut self, key: &str, known: bool) -> bool {
        let now = now_ms();
        if known {
            if self.keys.contains_key(key) {
                return false;
            }
            self.keys.insert(key.to_owned(), now);
        } else {
            // Unmarking an imported word takes it out of the import too.
            let was = self.keys.remove(key).is_some();
            if self.imported.remove(key).is_none() && !was {
                return false;
            }
            self.removed.insert(key.to_owned(), now);
        }
        true
    }

    pub fn save(&self) -> std::io::Result<()> {
        let mut doc = json!({"version": 2, "words": self.keys});
        if !self.imported.is_empty() {
            doc["imported"] = json!(self.imported);
        }
        if !self.removed.is_empty() {
            doc["removed"] = json!(self.removed);
        }
        if self.imported_cleared > 0 {
            doc["importedCleared"] = json!(self.imported_cleared);
        }
        write_atomic(&self.file, &doc.to_string())
    }
}

/// A word's schedule in `review.json`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Review {
    pub stability: f64,
    pub stability_fast: f64,
    pub difficulty: f64,
    pub due: i64,
    pub last: i64,
    pub reps: i64,
    pub lapses: i64,
}

impl Review {
    /// Remembered well enough to count as known.
    pub fn known(&self) -> bool {
        self.stability >= 21.0
    }

    /// The facts the core's chance of knowing asks for.
    pub fn to_core(self) -> Value {
        json!({"s": self.stability, "sf": self.stability_fast, "d": self.difficulty,
            "reps": self.reps, "lapses": self.lapses, "last": self.last, "due": self.due})
    }

    fn parse(json: &Value) -> Option<Review> {
        let number = |name: &str| json.get(name).and_then(Value::as_f64);
        let (s, sf, d) = (number("s")?, number("sf")?, number("d")?);
        let time = |name: &str| parse_time(json.get(name)?.as_str()?).map(|s| s * 1000);
        if !s.is_finite() || s <= 0.0 || !sf.is_finite() || sf <= 0.0 || !d.is_finite() {
            return None;
        }
        Some(Review {
            stability: s,
            stability_fast: sf,
            difficulty: d.clamp(1.0, 10.0),
            due: time("due")?,
            last: time("last")?,
            reps: json.get("reps").and_then(Value::as_i64).unwrap_or(0),
            lapses: json.get("lapses").and_then(Value::as_i64).unwrap_or(0),
        })
    }
}

/// The review schedule, read only (`review.json`).
#[derive(Default)]
pub(crate) struct Schedule {
    states: HashMap<String, Review>,
}

impl Schedule {
    pub fn open(file: &Path) -> Schedule {
        let json = read_object(file);
        let mut states = HashMap::new();
        if let Some(Value::Object(words)) = json.get("words") {
            for (key, value) in words {
                if let Some(state) = Review::parse(value) {
                    states.insert(key.clone(), state);
                }
            }
        }
        Schedule { states }
    }

    pub fn of(&self, key: &str) -> Option<Review> {
        self.states.get(key).copied()
    }

    /// Whether the schedule says `language:word` is known.
    pub fn knows(&self, language: &str, word: &str) -> bool {
        self.of(&format!("{language}:{word}"))
            .or_else(|| self.of(&Known::key_of(language, word)))
            .is_some_and(|s| s.known())
    }
}

/// The signs of what the learner knows (`LearnerSign`) and the log odds
/// each moves a word by.
pub(crate) const SIGNS: [(&str, f64); 5] = [
    ("lookup", -0.15),
    ("unknown", -1.0),
    ("known", 1.0),
    ("testYes", 1.2),
    ("testNo", -1.2),
];

/// How near together two lookups of a word count as one, in seconds.
const LOOKUP_GAP: i64 = 600;
/// The most a word's shift goes either way.
const MAX_SHIFT: f64 = 4.0;
/// The most signs kept.
const KEEP: usize = 200_000;

/// One sign.
#[derive(Debug, Clone)]
pub(crate) struct Event {
    pub key: String,
    pub time: i64,
    pub sign: &'static str,
    pub skill: Option<&'static str>,
}

/// What the learner's signs say about each word (`learner.json`).
#[derive(Default)]
pub(crate) struct Learner {
    pub file: PathBuf,
    events: Vec<Event>,
    shift: HashMap<String, (f64, f64)>,
    last_lookup: HashMap<String, i64>,
}

impl Learner {
    pub fn open(file: PathBuf) -> Learner {
        let json = read_object(&file);
        let mut learner = Learner {
            file,
            ..Learner::default()
        };
        let mut events: Vec<Event> = match json.get("events") {
            Some(Value::Array(rows)) => rows.iter().filter_map(Learner::parse).collect(),
            _ => Vec::new(),
        };
        events.sort_by_key(|e| e.time);
        if events.len() > KEEP {
            events.drain(..events.len() - KEEP);
        }
        for event in events {
            learner.apply(&event);
            learner.events.push(event);
        }
        learner
    }

    fn parse(row: &Value) -> Option<Event> {
        let key = row
            .get("k")?
            .as_str()
            .filter(|k| !k.is_empty() && k.len() <= 200)?;
        let time = row.get("t")?.as_i64()?;
        let kind = row.get("kind")?.as_str()?;
        let sign = SIGNS.iter().find(|s| s.0 == kind)?.0;
        let skill = match row.get("skill").and_then(Value::as_str) {
            Some("read") => Some("read"),
            Some("listen") => Some("listen"),
            _ => None,
        };
        Some(Event {
            key: key.to_owned(),
            time,
            sign,
            skill,
        })
    }

    fn apply(&mut self, e: &Event) {
        let logit = SIGNS.iter().find(|s| s.0 == e.sign).map_or(0.0, |s| s.1);
        let (read, listen) = self.shift.get(&e.key).copied().unwrap_or((0.0, 0.0));
        let moved = |now: f64, skill: &str| {
            if e.skill.is_none_or(|s| s == skill) {
                (now + logit).clamp(-MAX_SHIFT, MAX_SHIFT)
            } else {
                now
            }
        };
        self.shift.insert(
            e.key.clone(),
            (moved(read, "read"), moved(listen, "listen")),
        );
        if e.sign == "lookup" {
            self.last_lookup.insert(e.key.clone(), e.time);
        }
    }

    /// How far the learner's signs moved `key`'s chance of being known.
    pub fn shift(&self, key: &str, listen: bool) -> f64 {
        self.shift
            .get(key)
            .map_or(0.0, |s| if listen { s.1 } else { s.0 })
    }

    /// Notes a sign; false when it is a lookup of a word looked up a
    /// moment ago.
    pub fn note(&mut self, key: &str, sign: &'static str, skill: Option<&'static str>) -> bool {
        let time = now_ms();
        if sign == "lookup"
            && self
                .last_lookup
                .get(key)
                .is_some_and(|last| (time - last).abs() < LOOKUP_GAP * 1000)
        {
            return false;
        }
        let event = Event {
            key: key.to_owned(),
            time,
            sign,
            skill,
        };
        self.apply(&event);
        self.events.push(event);
        if self.events.len() > KEEP {
            self.events.remove(0);
        }
        true
    }

    pub fn save_text(&self) -> String {
        let rows: Vec<Value> = self
            .events
            .iter()
            .map(|e| json!({"k": e.key, "t": e.time, "kind": e.sign, "skill": e.skill.unwrap_or("both")}))
            .collect();
        json!({"version": 1, "events": rows}).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("lumtub-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn times_are_written_as_dart_writes_them() {
        assert_eq!(iso_of(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_of(1_796_464_800_123), "2026-12-05T10:00:00.123Z");
        assert_eq!(parse_time(&iso_of(1_796_464_800_000)), Some(1_796_464_800));
    }

    #[test]
    fn the_vocabulary_book_keeps_what_it_does_not_know_and_replaces_by_key() {
        let dir = folder("book");
        let file = dir.join("vocabulary.json");
        std::fs::write(
            &file,
            r#"{"version":2,"words":[{"word":"run","language":"en","ms":5,"added":"2026-01-01T00:00:00.000Z","tag":"mine"},{"word":"","language":"en"},{"word":"看"}],"removed":{"en:old":3}}"#,
        )
        .unwrap();
        let mut book = Book::open(file.clone());
        assert!(book.contains("en", "run"));
        assert!(book.contains("zh", "看"));
        assert_eq!(book.word_count(), 2);
        let mut again = Map::new();
        again.insert("word".into(), "run".into());
        again.insert("language".into(), "en".into());
        again.insert("meaning".into(), "to move fast".into());
        book.add(again);
        assert_eq!(book.word_count(), 2);
        book.save().unwrap();
        let saved = read_object(&file);
        let words = saved["words"].as_array().unwrap();
        assert_eq!(words[0]["meaning"], "to move fast");
        assert!(words[0]["edited"].as_str().unwrap().ends_with('Z'));
        assert_eq!(saved["removed"]["en:old"], 3);
        let sentence: Word =
            serde_json::from_str(r#"{"word":" Hello there ","language":"en","kind":"sentence"}"#)
                .unwrap();
        assert!(word_key(&sentence).starts_with("en:s:"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn known_words_are_marked_and_unmarked_with_their_times() {
        let dir = folder("known");
        let file = dir.join("known.json");
        std::fs::write(
            &file,
            r#"{"version":1,"words":["en:run"],"imported":{"en:walk":4}}"#,
        )
        .unwrap();
        let mut known = Known::open(file.clone());
        assert!(known.has("en", "Run") && known.has("en", "walk"));
        assert!(!known.mark("en:run", true));
        assert!(known.mark("en:jump", true));
        assert!(known.mark("en:walk", false));
        assert!(!known.mark("en:walk", false));
        known.save().unwrap();
        let again = Known::open(file);
        assert!(again.has("en", "jump") && !again.has("en", "walk"));
        assert!(again.removed.contains_key("en:walk"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_learner_moves_a_word_by_its_signs_and_counts_one_lookup_in_ten_minutes() {
        let dir = folder("learner");
        let mut learner = Learner::open(dir.join("learner.json"));
        assert!(learner.note("en:run", "lookup", None));
        assert!(!learner.note("en:run", "lookup", None));
        assert!(learner.note("en:run", "unknown", Some("listen")));
        assert!((learner.shift("en:run", false) + 0.15).abs() < 1e-9);
        assert!((learner.shift("en:run", true) + 1.15).abs() < 1e-9);
        for _ in 0..10 {
            learner.note("en:run", "known", None);
        }
        assert_eq!(learner.shift("en:run", false), MAX_SHIFT);
        let text = learner.save_text();
        let file = dir.join("learner.json");
        std::fs::write(&file, text).unwrap();
        let back = Learner::open(file);
        assert_eq!(back.shift("en:run", true), MAX_SHIFT);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_review_is_known_when_stable_and_read_from_its_times() {
        let dir = folder("review");
        let file = dir.join("review.json");
        std::fs::write(
            &file,
            r#"{"words":{"en:run":{"s":30.5,"sf":4,"d":5,"due":"2026-12-05T00:00:00.000Z","last":"2026-11-01T00:00:00Z","reps":3},"en:bad":{"s":-1,"sf":1,"d":1,"due":"2026-12-05","last":"2026-12-05"}}}"#,
        )
        .unwrap();
        let schedule = Schedule::open(&file);
        assert!(schedule.knows("en", "run"));
        assert!(schedule.of("en:bad").is_none());
        assert_eq!(schedule.of("en:run").unwrap().reps, 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
