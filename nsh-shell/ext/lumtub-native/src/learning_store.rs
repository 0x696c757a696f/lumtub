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
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use lumtub_settings::learning_sync::iso_ms;
pub(crate) use lumtub_settings::learning_sync::iso_of;
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};

use crate::learning_license::hex;

/// Writes `text` to `path` through a temporary file, so the file is
/// never half written. A path without a name (a book not opened yet) is
/// refused, before a stray file lands in the working folder.
pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
    lumtub_platform::atomic::write_atomic(path, text.as_bytes(), None)
}

/// [write_atomic] of a file the other devices share: the sync is told.
pub(crate) fn write_synced(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic(path, text)?;
    crate::learning_sync::touched();
    Ok(())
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

/// [read_object] of what the user made: a file that cannot be read as one is
/// kept beside as `.broken` before the next save writes over it.
fn read_kept(path: &Path) -> Map<String, Value> {
    let json = read_object(path);
    if json.is_empty()
        && std::fs::read(path)
            .is_ok_and(|bytes| serde_json::from_slice::<Map<String, Value>>(&bytes).is_err())
    {
        crate::downloads::set_aside(path);
    }
    json
}

/// Now as an ISO 8601 UTC time, as Dart writes `toUtc().toIso8601String()`.
pub(crate) fn iso_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    iso_of(now.as_millis() as i64)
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
    let digest = Sha1::digest(text("word").trim().as_bytes());
    format!("{language}:s:{}", &hex(&digest)[..16])
}

/// The key of the whole line [text] kept as a card in [language].
pub(crate) fn line_key(language: &str, text: &str) -> String {
    let mut word = Word::new();
    word.insert("word".into(), text.trim().into());
    word.insert("language".into(), language.into());
    word.insert("kind".into(), SENTENCE.into());
    word_key(&word)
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
        let json = read_kept(&book.file);
        let mut keyed = false;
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
                // The merge of the devices reads a line's key from its entry.
                if word.get("kind").and_then(Value::as_str) == Some(SENTENCE)
                    && word.get("key").is_none()
                {
                    let key = word_key(&word);
                    word.insert("key".into(), key.into());
                    keyed = true;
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
        if keyed && let Err(e) = book.save() {
            crate::app_error!("Could not save the vocabulary book: {e}");
        }
        book
    }

    pub fn contains(&self, language: &str, word: &str) -> bool {
        self.keys.contains(&format!("{language}:{word}"))
    }

    /// Whether a card with [key] is kept.
    pub fn has_key(&self, key: &str) -> bool {
        self.keys.contains(key)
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

    /// The saved cards, newest first.
    pub fn words(&self) -> &[Word] {
        &self.words
    }

    /// Takes the card with `key` out of the book; whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.words.len();
        self.words.retain(|w| word_key(w) != key);
        self.keys.remove(key);
        self.removed.insert(key.to_owned(), now_ms());
        self.words.len() != before
    }

    /// Switches the review of the card with `key` off or on.
    pub fn set_review_off(&mut self, key: &str, off: bool) {
        for word in self.words.iter_mut().filter(|w| word_key(w) == key) {
            if off {
                word.insert("reviewOff".into(), true.into());
            } else {
                word.remove("reviewOff");
            }
            word.insert("edited".into(), iso_now().into());
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let mut doc = json!({"version": 2, "words": self.words});
        if !self.removed.is_empty() {
            doc["removed"] = json!(self.removed);
        }
        write_synced(&self.file, &doc.to_string())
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
        let json = read_kept(&known.file);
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

    /// The characters of the words known in `language`.
    pub fn characters(&self, language: &str) -> std::collections::HashSet<char> {
        let prefix = format!("{language}:");
        self.keys
            .keys()
            .chain(self.imported.keys())
            .filter_map(|k| k.strip_prefix(&prefix))
            .flat_map(str::chars)
            .collect()
    }

    /// How many words were marked or brought in.
    pub fn marked(&self) -> usize {
        self.keys.len()
            + self
                .imported
                .keys()
                .filter(|k| !self.keys.contains_key(*k))
                .count()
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

    /// Brings `words` in as known, apart from the ones marked by hand;
    /// how many were new (`importWords`).
    pub fn import_words(&mut self, language: &str, words: &[String]) -> usize {
        let now = now_ms();
        let mut added = 0;
        for word in words {
            let key = Known::key_of(language, word);
            if self.keys.contains_key(&key) || self.imported.contains_key(&key) {
                continue;
            }
            self.imported.insert(key, now);
            added += 1;
        }
        added
    }

    /// How many words were brought in.
    pub fn imported_len(&self) -> usize {
        self.imported.len()
    }

    /// Takes out every imported word, leaving those marked by hand.
    pub fn forget_imported(&mut self) -> bool {
        if self.imported.is_empty() {
            return false;
        }
        self.imported.clear();
        self.imported_cleared = now_ms();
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
        write_synced(&self.file, &doc.to_string())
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

    pub fn to_fsrs(self) -> lumtub_learning::review::State {
        lumtub_learning::review::State {
            stability: self.stability,
            stability_fast: self.stability_fast,
            difficulty: self.difficulty,
            reps: self.reps as u32,
            lapses: self.lapses as u32,
            last_ms: self.last,
            due_ms: self.due,
        }
    }

    pub fn from_fsrs(s: lumtub_learning::review::State) -> Review {
        Review {
            stability: s.stability,
            stability_fast: s.stability_fast,
            difficulty: s.difficulty,
            due: s.due_ms,
            last: s.last_ms,
            reps: i64::from(s.reps),
            lapses: i64::from(s.lapses),
        }
    }

    /// The state as `review.json` keeps it.
    fn json(&self) -> Value {
        let round = |x: f64| (x * 10_000.0).round() / 10_000.0;
        json!({"s": round(self.stability), "sf": round(self.stability_fast),
            "d": round(self.difficulty), "due": iso_of(self.due), "last": iso_of(self.last),
            "reps": self.reps, "lapses": self.lapses, "v": lumtub_learning::review::VERSION})
    }

    /// The facts the core's chance of knowing asks for.
    pub fn to_core(self) -> Value {
        json!({"s": self.stability, "sf": self.stability_fast, "d": self.difficulty,
            "reps": self.reps, "lapses": self.lapses, "last": self.last, "due": self.due})
    }

    fn parse(json: &Value) -> Option<Review> {
        let number = |name: &str| json.get(name).and_then(Value::as_f64);
        let (s, sf, d) = (number("s")?, number("sf")?, number("d")?);
        let time = |name: &str| iso_ms(json.get(name)?.as_str()?);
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

/// The fields of `review.json` this version reads; others are kept as they came.
const REVIEW_FIELDS: [&str; 8] = [
    "version",
    "words",
    "days",
    "dayCounts",
    "revlog",
    "pace",
    "focus",
    "autoplay",
];

/// How long a word takes in review at first, in seconds.
pub(crate) const DEFAULT_PACE: f64 = 12.0;

/// Numbers the versions of a schedule to be written, the later the higher.
static VERSIONS: AtomicU64 = AtomicU64::new(0);
/// The version each schedule file holds, held while one is written, so that
/// an older one never goes over a newer one.
static WRITTEN: Mutex<BTreeMap<PathBuf, u64>> = Mutex::new(BTreeMap::new());

fn next_version() -> u64 {
    VERSIONS.fetch_add(1, Ordering::Relaxed) + 1
}

/// A schedule as it is to be written, taken from it so that the file is
/// written without holding it.
pub(crate) struct Unwritten {
    version: u64,
    file: PathBuf,
    text: String,
}

impl Unwritten {
    /// Writes it, unless the file holds this version or a later one.
    pub fn write(self) -> std::io::Result<()> {
        let mut written = WRITTEN.lock().expect("lock poisoned by a panic");
        if written.get(&self.file).is_some_and(|v| *v >= self.version) {
            return Ok(());
        }
        write_synced(&self.file, &self.text)?;
        written.insert(self.file, self.version);
        Ok(())
    }
}

/// The review schedule (`review.json`): each word's state, the reviews
/// per day and device, the log of every review and the review's choices.
pub(crate) struct Schedule {
    pub file: PathBuf,
    states: HashMap<String, Review>,
    /// Reviews per day, per device, so two devices' counts merge.
    day_counts: BTreeMap<String, BTreeMap<String, i64>>,
    /// The log's rows, each kept as its JSON text so a save joins texts
    /// instead of encoding every old row again (`EncodedRows`).
    revlog: Vec<String>,
    extra: Map<String, Value>,
    device: String,
    pub pace: f64,
    pub focus: bool,
    pub autoplay: bool,
    /// The version of what [Self::changed] last marked to be written; 0 for
    /// nothing.
    pending: u64,
}

impl Default for Schedule {
    fn default() -> Self {
        Schedule {
            file: PathBuf::new(),
            states: HashMap::new(),
            day_counts: BTreeMap::new(),
            revlog: Vec::new(),
            extra: Map::new(),
            device: "here".into(),
            pace: DEFAULT_PACE,
            focus: false,
            autoplay: true,
            pending: 0,
        }
    }
}

impl Schedule {
    pub fn open(file: &Path, device: &str) -> Schedule {
        let json = read_kept(file);
        let mut schedule = Schedule {
            file: file.to_path_buf(),
            device: device.chars().take(12).collect(),
            ..Schedule::default()
        };
        if let Some(Value::Object(words)) = json.get("words") {
            for (key, value) in words {
                if let Some(state) = Review::parse(value) {
                    schedule.states.insert(key.clone(), state);
                }
            }
        }
        if let Some(Value::Array(rows)) = json.get("revlog") {
            let mut rows: Vec<&Value> = rows
                .iter()
                .filter(|r| {
                    r["k"].is_string()
                        && r["t"].is_i64()
                        && (1..=4).contains(&r["g"].as_i64().unwrap_or(0))
                })
                .collect();
            rows.sort_by_key(|r| r["t"].as_i64());
            schedule.revlog = rows.into_iter().map(Value::to_string).collect();
        }
        if let Some(pace) = json.get("pace").and_then(Value::as_f64)
            && pace.is_finite()
            && pace > 0.0
        {
            schedule.pace = pace.clamp(3.0, 60.0);
        }
        schedule.focus = json.get("focus") == Some(&Value::Bool(true));
        schedule.autoplay = json.get("autoplay") != Some(&Value::Bool(false));
        if let Some(Value::Object(devices)) = json.get("dayCounts") {
            for (device, days) in devices {
                if let Value::Object(days) = days {
                    let days = days
                        .iter()
                        .filter_map(|(d, n)| Some((d.clone(), n.as_i64()?)))
                        .collect();
                    schedule.day_counts.insert(device.clone(), days);
                }
            }
        }
        // Before counts were kept per device, they were this device's.
        if let Some(Value::Object(days)) = json.get("days") {
            let own = schedule
                .day_counts
                .entry(schedule.device.clone())
                .or_default();
            for (day, n) in days {
                if let Some(n) = n.as_i64() {
                    let at = own.entry(day.clone()).or_insert(0);
                    *at = (*at).max(n);
                }
            }
        }
        for (key, value) in &json {
            if !REVIEW_FIELDS.contains(&key.as_str()) {
                schedule.extra.insert(key.clone(), value.clone());
            }
        }
        schedule
    }

    /// Gives the words whose newest logged review is newer than their state
    /// (one taken in from another device) the state their whole log leads
    /// to (`ReviewStore._replay`).
    pub fn replay(&mut self) {
        use lumtub_learning::review as fsrs;
        let mut logged: HashMap<String, Vec<(i64, u8)>> = HashMap::new();
        for row in &self.revlog {
            let row: Value = serde_json::from_str(row).unwrap_or_default();
            if row["type"] == "review"
                && row["v"] == fsrs::VERSION
                && let (Some(key), Some(at), Some(grade)) =
                    (row["k"].as_str(), row["t"].as_i64(), row["g"].as_u64())
            {
                let rows = logged.entry(key.to_owned()).or_default();
                rows.push((at, grade as u8));
            }
        }
        for (key, rows) in logged {
            let newest = rows.iter().map(|(at, _)| *at).max();
            if self.states.get(&key).map(|s| s.last) < newest
                && let Some(state) = fsrs::replay(&rows)
            {
                self.states.insert(key, Review::from_fsrs(state));
            }
        }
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

    /// How many reviews were done on `day` (`YYYY-MM-DD`, local), on all devices.
    pub fn reviewed_on(&self, day: &str) -> i64 {
        self.day_counts.values().filter_map(|d| d.get(day)).sum()
    }

    /// The keys of the words reviewed until they stay.
    pub fn known_keys(&self) -> impl Iterator<Item = &str> {
        self.states
            .iter()
            .filter(|(_, s)| s.known())
            .map(|(k, _)| k.as_str())
    }

    /// Words reviewed until they stay, among `keys`.
    pub fn known_count<'a>(&self, keys: impl Iterator<Item = &'a str>) -> usize {
        keys.filter(|k| self.states.get(*k).is_some_and(Review::known))
            .count()
    }

    /// New words first reviewed today (their only review).
    pub fn new_today(&self, today: &str, local_day: impl Fn(i64) -> String) -> usize {
        self.states
            .values()
            .filter(|s| s.reps == 1 && local_day(s.last) == today)
            .count()
    }

    /// Keeps `key`'s new state after a review with `grade` at `now` (ms),
    /// `seconds` on screen teaching the pace, `today` the local day.
    pub fn grade(&mut self, key: &str, grade: u8, now: i64, seconds: Option<f64>, today: &str) {
        use lumtub_learning::review as fsrs;
        let before = self.of(key);
        let next = fsrs::next(before.map(Review::to_fsrs), grade, now);
        self.states.insert(key.to_owned(), Review::from_fsrs(next));
        let mut row = json!({"k": key, "t": now, "g": grade, "v": fsrs::VERSION, "type": "review"});
        if let Some(before) = before {
            let days = (now - before.last).max(0) as f64 / 1000.0 / 86_400.0;
            row["elapsed"] = json!((days * 10_000.0).round() / 10_000.0);
        }
        self.revlog.push(row.to_string());
        if let Some(seconds) = seconds.filter(|s| *s > 0.0) {
            self.pace = (self.pace * 0.9 + seconds.clamp(2.0, 60.0) * 0.1).clamp(3.0, 60.0);
        }
        *self
            .day_counts
            .entry(self.device.clone())
            .or_default()
            .entry(today.to_owned())
            .or_insert(0) += 1;
    }

    /// What `grade` would give `key` at `now`, without keeping it.
    pub fn preview(&self, key: &str, grade: u8, now: i64) -> Review {
        use lumtub_learning::review as fsrs;
        Review::from_fsrs(fsrs::next(self.of(key).map(Review::to_fsrs), grade, now))
    }

    /// `key` was looked up again while watching: it comes back today when
    /// the schedule thought it remembered; whether anything changed.
    pub fn looked_up_again(&mut self, key: &str, now: i64) -> bool {
        let Some(state) = self.states.get_mut(key) else {
            return false;
        };
        if state.reps == 0 || state.due <= now || now - state.last < 3_600_000 {
            return false;
        }
        state.due = now;
        true
    }

    /// The days in a row with a review up to `today`, which counts once
    /// reviewed and otherwise leaves a streak from yesterday alive.
    pub fn streak(&self, today: &str, day_before: impl Fn(&str) -> String) -> i64 {
        let mut day = today.to_owned();
        if self.reviewed_on(&day) == 0 {
            day = day_before(&day);
        }
        let mut count = 0;
        while self.reviewed_on(&day) > 0 {
            count += 1;
            day = day_before(&day);
        }
        count
    }

    /// Marks that the file no longer holds what this does.
    pub fn changed(&mut self) {
        self.pending = next_version();
    }

    /// What [Self::changed] marked and the file does not hold yet. While
    /// another is being written this does not wait to know: the version
    /// tells later.
    pub fn unwritten(&self) -> Option<Unwritten> {
        let held = WRITTEN
            .try_lock()
            .ok()
            .and_then(|written| written.get(&self.file).copied())
            .unwrap_or(0);
        (self.pending > held).then(|| self.versioned(self.pending))
    }

    /// Writes the schedule now.
    pub fn save(&self) -> std::io::Result<()> {
        self.versioned(next_version()).write()
    }

    fn versioned(&self, version: u64) -> Unwritten {
        let words: Map<String, Value> = self
            .states
            .iter()
            .map(|(k, s)| (k.clone(), s.json()))
            .collect();
        let mut doc = self.extra.clone();
        doc.insert("version".into(), 2.into());
        doc.insert("words".into(), Value::Object(words));
        doc.insert("dayCounts".into(), json!(self.day_counts));
        doc.insert("pace".into(), json!((self.pace * 100.0).round() / 100.0));
        if self.focus {
            doc.insert("focus".into(), true.into());
        }
        if !self.autoplay {
            doc.insert("autoplay".into(), false.into());
        }
        let head = Value::Object(doc).to_string();
        let open = if head.len() > 2 { "," } else { "" };
        let text = format!(
            "{}{open}\"revlog\":[{}]}}",
            &head[..head.len() - 1],
            self.revlog.join(",")
        );
        Unwritten {
            version,
            file: self.file.clone(),
            text,
        }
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
    /// The event as its file holds it, encoded once.
    row: String,
}

impl Event {
    fn new(key: &str, time: i64, sign: &'static str, skill: Option<&'static str>) -> Event {
        let row = json!({"k": key, "t": time, "kind": sign, "skill": skill.unwrap_or("both")});
        Event {
            key: key.to_owned(),
            time,
            sign,
            skill,
            row: row.to_string(),
        }
    }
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
        Some(Event::new(key, time, sign, skill))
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

    /// How many signs are kept.
    pub fn signs(&self) -> usize {
        self.events.len()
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
        let event = Event::new(key, time, sign, skill);
        self.apply(&event);
        self.events.push(event);
        if self.events.len() > KEEP {
            self.events.remove(0);
        }
        true
    }

    pub fn save_text(&self) -> String {
        let rows: Vec<&str> = self.events.iter().map(|e| e.row.as_str()).collect();
        format!(r#"{{"events":[{}],"version":1}}"#, rows.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning_license::parse_time;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("lumtub-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_file_without_a_name_is_not_written() {
        assert!(write_atomic(Path::new(""), "{}").is_err());
        assert!(!Path::new(".tmp").exists());
    }

    #[test]
    fn a_damaged_schedule_is_kept_beside_the_new_one() {
        let dir = folder("broken");
        let file = dir.join("review.json");
        std::fs::write(&file, "{\"cards\": {").unwrap();
        let _ = Schedule::open(&file, "abcdef0123456789");
        assert!(!file.exists());
        assert!(dir.join("review.json.broken").exists());
        std::fs::write(&file, "{}").unwrap();
        let _ = Schedule::open(&file, "abcdef0123456789");
        assert!(file.exists());
        std::fs::remove_dir_all(dir).unwrap();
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
    fn an_older_schedule_never_goes_over_a_newer_one() {
        let dir = folder("unwritten");
        let file = dir.join("review.json");
        let mut schedule = Schedule::open(&file, "dev");
        assert!(schedule.unwritten().is_none());
        schedule.grade("en:cat", 3, 1_800_000_000_000, None, "2026-12-16");
        schedule.changed();
        let older = schedule.unwritten().expect("to be written");
        schedule.grade("en:dog", 3, 1_800_000_000_000, None, "2026-12-16");
        schedule.changed();
        schedule
            .unwritten()
            .expect("to be written")
            .write()
            .unwrap();
        older.write().unwrap();
        assert!(Schedule::open(&file, "dev").of("en:dog").is_some());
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
        let schedule = Schedule::open(&file, "dev");
        assert!(schedule.knows("en", "run"));
        assert!(schedule.of("en:bad").is_none());
        assert_eq!(schedule.of("en:run").unwrap().reps, 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
