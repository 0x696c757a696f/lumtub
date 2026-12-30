//! What the learning page keeps of videos measured against what the learner
//! knows (lib/learning/level_videos.dart): each video's subtitles cut into
//! words once (`data/learn/level-videos/<id>.json.gz`) and what they told
//! (`data/level-videos.json`), the share of each channel's videos a learner
//! could follow, the learner's answers "too hard" and "too easy", and the
//! videos shown free. The counting is the core's (`lumtub_learning::level`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use lumtub_learning::level::{self, Candidate, Derived, Measure};
use serde_json::{Map, Value, json};

use crate::learning::{State, state};
use crate::learning_card::{
    chances, counts, is_learning, known_key, knows, looks_like_name, words_of,
};
use crate::learning_store::{read_object, write_atomic};
use crate::learning_text::Token;

/// Videos whose features are kept; the oldest go first.
pub(crate) const LIMIT: usize = 1500;
/// How long features hold, in seconds: YouTube may correct subtitles meanwhile.
pub(crate) const KEPT_FOR: i64 = 30 * 86_400;
/// How long "no subtitles" holds, in seconds.
pub(crate) const NO_SUBTITLES_FOR: i64 = 7 * 86_400;
/// The most bytes of a subtitle file, and of the features kept for a video.
pub(crate) const SUBTITLE_LIMIT: u64 = 4 << 20;
/// Videos shown free to a learner without the pack: the first time, then
/// new ones each day.
const FREE_FIRST: usize = 8;
const FREE_DAILY: i64 = 3;
/// What the answers "too hard" and "too easy" move the aim by, at most.
const FELT_MOST: f64 = 0.025;
const FELT_LEAST: f64 = -0.03;
const FELT_KEPT: usize = 500;
const GRANTED_KEPT: usize = 500;
const CHANNELS_KEPT: usize = 3000;
/// The chance of being known at which a word counts as known when read.
pub(crate) const KNOWN_CHANCE: f64 = 0.5;
/// The most lines of one video's subtitles read.
const MAX_LINES: usize = 100_000;
/// How often changes are written to disk at most.
const SAVE_AFTER: Duration = Duration::from_secs(2);

/// Whether `id` has the shape of a YouTube video id.
pub(crate) fn is_id(id: &str) -> bool {
    crate::search::is_video_id(id)
}

/// A video's subtitles cut into words (`LevelFeatures`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Features {
    pub language: String,
    /// From YouTube's automatic captions rather than the uploader's.
    pub automatic: bool,
    /// Each different word once.
    pub words: Vec<Token>,
    /// Each line's words as indexes into `words`; a word that may be a name
    /// is written as `-(index + 1)`.
    pub lines: Vec<Vec<i64>>,
    /// When each line starts, in milliseconds.
    pub starts: Vec<i64>,
    /// How long lines are on screen, overlaps counted once, in milliseconds.
    pub speech: i64,
    /// What is said, in the language's unit of speech.
    pub units: i64,
    /// The share of lines that repeat the one before, and of ten-second
    /// stretches faster than a rush.
    pub repeated: f64,
    pub rushed: f64,
}

const FEATURES_VERSION: i64 = 2;

impl Features {
    /// How far the subtitles can be trusted, from 0 to 100.
    pub fn confidence(&self) -> i64 {
        let mut c = 100;
        if self.automatic {
            c -= 10;
        }
        if self.repeated > 0.25 {
            c -= 35;
        } else if self.repeated > 0.10 {
            c -= 15;
        }
        if self.rushed > 0.30 {
            c -= 30;
        } else if self.rushed > 0.15 {
            c -= 15;
        }
        c.clamp(0, 100)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "v": FEATURES_VERSION,
            "l": self.language,
            "a": self.automatic,
            "w": self.words.iter().map(|t| json!([t.text, t.lookup, t.language])).collect::<Vec<_>>(),
            "x": self.lines,
            "s": self.starts,
            "d": self.speech,
            "u": self.units,
            "r": self.repeated,
            "f": self.rushed,
        })
    }

    /// The features in `raw`, none when it is not what [Features::to_json]
    /// writes. Linear in its size, which the caller has capped.
    pub fn from_json(raw: &Value) -> Option<Features> {
        if raw.get("v")?.as_i64()? != FEATURES_VERSION {
            return None;
        }
        let language = raw.get("l")?.as_str()?.to_owned();
        let words = raw.get("w")?.as_array()?;
        let lines = raw.get("x")?.as_array()?;
        let starts = raw.get("s")?.as_array()?;
        let speech = raw.get("d")?.as_i64().filter(|v| *v >= 0)?;
        let units = raw.get("u")?.as_i64().filter(|v| *v >= 0)?;
        if lines.len() != starts.len() || words.len() > 100_000 || lines.len() > MAX_LINES {
            return None;
        }
        let mut tokens = Vec::with_capacity(words.len());
        for w in words {
            let [text, lookup, language] = w.as_array()?.as_slice() else {
                return None;
            };
            let optional = |v: &Value| match v {
                Value::Null => Some(None),
                Value::String(s) => Some(Some(s.clone())),
                _ => None,
            };
            let mut token = Token::word(text.as_str()?, None, optional(lookup)?, "");
            token.language = optional(language)?;
            tokens.push(token);
        }
        let mut rows = Vec::with_capacity(lines.len());
        for line in lines {
            let mut row = Vec::new();
            for i in line.as_array()? {
                let i = i.as_i64()?;
                let at = if i >= 0 { i } else { -i - 1 };
                if usize::try_from(at).ok()? >= tokens.len() {
                    return None;
                }
                row.push(i);
            }
            rows.push(row);
        }
        let share = |key: &str| {
            raw.get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .map_or(0.0, |v| v.clamp(0.0, 1.0))
        };
        Some(Features {
            language,
            automatic: raw.get("a")?.as_bool()?,
            words: tokens,
            lines: rows,
            starts: starts.iter().map(|s| s.as_i64().unwrap_or(0)).collect(),
            speech,
            units,
            repeated: share("r"),
            rushed: share("f"),
        })
    }
}

/// Whether a token ends a sentence, so the word after it starts one.
fn ends_sentence(text: &str) -> bool {
    text.contains(['.', '!', '?', '…', '。', '！', '？'])
}

/// `cues` (start and end in milliseconds, text) cut into words with the
/// dictionaries, a few lines at a time so the pack is never held long;
/// none when nothing in them is a word of a dictionary. Linear in the
/// text.
pub(crate) fn features_of(
    language: &str,
    cues: &[(i64, i64, String)],
    automatic: bool,
) -> Option<Features> {
    let cues = &cues[..cues.len().min(MAX_LINES)];
    let mut words: Vec<Token> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut lines = Vec::with_capacity(cues.len());
    let mut starts = Vec::with_capacity(cues.len());
    let mut said: Vec<Vec<(String, Option<String>)>> = Vec::with_capacity(cues.len());
    for chunk in cues.chunks(40) {
        let mut s = state();
        for (start, _, text) in chunk {
            let mut row = Vec::new();
            let mut spoken = Vec::new();
            let mut first = true;
            for t in words_of(&mut s, text).unwrap_or_default() {
                if !t.is_word {
                    if ends_sentence(&t.text) {
                        first = true;
                    }
                    continue;
                }
                let sentence_start = first;
                first = false;
                if !counts(&t) {
                    continue;
                }
                spoken.push((t.text.clone(), t.reading.clone()));
                let name = !sentence_start && looks_like_name(&t);
                let at = *index.entry(known_key(&t)).or_insert_with(|| {
                    words.push(Token::word(&t.text, None, t.lookup.clone(), ""));
                    if let Some(word) = words.last_mut() {
                        word.language = t.language.clone();
                    }
                    words.len() - 1
                });
                row.push(if name { -(at as i64) - 1 } else { at as i64 });
            }
            said.push(spoken);
            lines.push(row);
            starts.push(*start);
        }
    }
    if words.is_empty() {
        return None;
    }
    let units: Vec<u64> = said
        .iter()
        .map(|line| {
            line.iter()
                .map(|(text, reading)| level::speech_units(language, text, reading.as_deref()))
                .sum()
        })
        .collect();
    let spans: Vec<(i64, i64)> = cues.iter().map(|(s, e, _)| (*s, *e)).collect();
    let texts: Vec<&str> = cues.iter().map(|(_, _, t)| t.as_str()).collect();
    Some(Features {
        language: language.to_owned(),
        automatic,
        words,
        lines,
        starts,
        speech: level::speech_span(&spans),
        units: i64::try_from(units.iter().sum::<u64>()).unwrap_or(i64::MAX),
        repeated: level::repeated_share(&texts),
        rushed: level::rushed_share(language, &cues_starts(cues), &units),
    })
}

fn cues_starts(cues: &[(i64, i64, String)]) -> Vec<i64> {
    cues.iter().map(|(s, _, _)| *s).collect()
}

/// What the learner knows of `language` now, in a few characters: the
/// levels, how many words were marked, how many reviewed until known, and
/// how many signs the learner model has, in fifties.
pub(crate) fn stamp(s: &State) -> String {
    let own: Vec<&String> = s.own_levels.keys().collect();
    let mut levels: Vec<&String> = s.levels.keys().collect();
    levels.sort();
    format!(
        "{:?}|{:?}|{levels:?}|{own:?}|{}|{}|{}",
        s.english_level,
        s.my_levels,
        s.known.marked(),
        s.schedule.known_keys().count(),
        s.learner.signs() / 50
    )
}

/// How much of `features` the learner knows: a word not known counts by its
/// chance of being known, a new Chinese or Japanese word made of known
/// characters as half known; none when the core refuses the numbers.
pub(crate) fn measure(features: &Features) -> Option<Measure> {
    let (known, chance, learning, characters) = {
        let mut s = state();
        let chances = chances(&mut s, &features.words, false);
        let mut known = Vec::with_capacity(chances.len());
        let mut chance = Vec::with_capacity(chances.len());
        let mut learning = Vec::with_capacity(chances.len());
        for (t, p) in features.words.iter().zip(&chances) {
            let yes = knows(&mut s, t) || *p >= KNOWN_CHANCE;
            known.push(yes);
            chance.push(if yes { 1.0 } else { *p });
            learning.push(!yes && is_learning(&mut s, t));
        }
        let prefix = format!("{}:", features.language);
        let mut characters: HashSet<char> = s.known.characters(&features.language);
        for key in s.schedule.known_keys() {
            if let Some(word) = key.strip_prefix(&prefix) {
                characters.extend(word.chars());
            }
        }
        (known, chance, learning, characters)
    };
    level::measure(
        &level::Features {
            language: features.language.clone(),
            words: features.words.iter().map(|t| t.text.clone()).collect(),
            lines: features.lines.clone(),
            starts: features.starts.clone(),
            speech: features.speech,
            units: features.units,
        },
        &level::Learner {
            known,
            chance: Some(chance),
            learning: Some(learning),
            characters: characters.into_iter().map(u32::from).collect(),
        },
    )
}

/// What a video was found to be for the learner (`LevelReading`), kept so a
/// list shown again needs nothing worked out or fetched.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reading {
    pub language: String,
    /// The share of what is said the learner knows; none when the video had
    /// no subtitles in `language` that could be read.
    pub known: Option<f64>,
    pub automatic: bool,
    pub new_words: i64,
    pub per_minute: f64,
    pub new_per_minute: f64,
    pub hardest_minute: Option<f64>,
    pub confidence: i64,
    pub learning: i64,
    /// When the subtitles were fetched, in seconds since 1970.
    pub at: i64,
    /// What the learner knew when it was worked out ([stamp]).
    pub stamp: String,
}

impl Reading {
    pub fn none(language: &str, at: i64) -> Reading {
        Reading {
            language: language.to_owned(),
            known: None,
            automatic: false,
            new_words: 0,
            per_minute: 0.0,
            new_per_minute: 0.0,
            hardest_minute: None,
            confidence: 100,
            learning: 0,
            at,
            stamp: String::new(),
        }
    }

    pub fn of(features: &Features, measure: &Measure, at: i64, stamp: &str) -> Reading {
        Reading {
            language: features.language.clone(),
            known: Some(measure.known),
            automatic: features.automatic,
            new_words: i64::try_from(measure.new_words).unwrap_or(0),
            per_minute: measure.per_minute,
            new_per_minute: measure.new_per_minute,
            hardest_minute: measure.hardest_minute,
            confidence: features.confidence(),
            learning: i64::try_from(measure.learning).unwrap_or(0),
            at,
            stamp: stamp.to_owned(),
        }
    }

    /// Whether it was read in `language` with subtitles, within the time
    /// features hold, at `now` seconds.
    pub fn fresh(&self, language: &str, now: i64) -> bool {
        self.language == language && self.known.is_some() && now - self.at < KEPT_FOR
    }

    /// What the core works out from it: the share heard, its band, pace and
    /// how far its subtitles can be trusted.
    pub fn derived(&self) -> Derived {
        level::derive(&self.core())
    }

    pub fn core(&self) -> level::Reading {
        level::Reading {
            language: self.language.clone(),
            known: self.known,
            automatic: self.automatic,
            per_minute: self.per_minute,
            hardest_minute: self.hardest_minute,
            confidence: self.confidence,
            learning: self.learning,
        }
    }

    fn to_json(&self) -> Value {
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let mut out = Map::new();
        out.insert("l".into(), json!(self.language));
        if let Some(k) = self.known {
            out.insert("k".into(), json!(round(k)));
        }
        if self.automatic {
            out.insert("a".into(), json!(true));
        }
        out.insert("n".into(), json!(self.new_words));
        out.insert("p".into(), json!(round(self.per_minute)));
        out.insert("q".into(), json!(round(self.new_per_minute)));
        if let Some(h) = self.hardest_minute {
            out.insert("h".into(), json!(round(h)));
        }
        out.insert("c".into(), json!(self.confidence));
        if self.learning > 0 {
            out.insert("g".into(), json!(self.learning));
        }
        out.insert("t".into(), json!(self.at));
        out.insert("v".into(), json!(self.stamp));
        Value::Object(out)
    }

    fn from_json(raw: &Value) -> Option<Reading> {
        let language = raw.get("l")?.as_str().filter(|l| l.len() <= 8)?;
        let stamp = raw.get("v")?.as_str().filter(|s| s.len() <= 400)?;
        let share = |v: Option<&Value>| match v {
            None | Some(Value::Null) => Some(None),
            Some(v) => v
                .as_f64()
                .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
                .map(Some),
        };
        let rate = |key: &str| {
            raw.get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && (0.0..100_000.0).contains(v))
        };
        let confidence = raw.get("c").map_or(Some(100), Value::as_i64)?;
        if !(0..=100).contains(&confidence) {
            return None;
        }
        Some(Reading {
            language: language.to_owned(),
            known: share(raw.get("k"))?,
            automatic: raw.get("a") == Some(&json!(true)),
            new_words: raw.get("n")?.as_i64()?,
            per_minute: rate("p")?,
            new_per_minute: rate("q")?,
            hardest_minute: share(raw.get("h"))?,
            confidence,
            learning: raw
                .get("g")
                .and_then(Value::as_i64)
                .map_or(0, |g| g.clamp(0, 100_000)),
            at: raw.get("t")?.as_i64()?,
            stamp: stamp.to_owned(),
        })
    }
}

/// Everything the page keeps between runs (`level-videos.json`).
#[derive(Default)]
pub(crate) struct Store {
    opened: bool,
    /// The language looked for last, and the lessons' language.
    pub language: Option<String>,
    pub explained_in: Option<String>,
    /// Per video, oldest first.
    readings: Vec<(String, Reading)>,
    /// Per `language|channel id`: videos read and how many of them a learner
    /// could follow (known 90 % or more) when read.
    channels: Vec<(String, (i64, i64))>,
    /// Per `language|video id`: too hard (1) or too easy (-1), newest last.
    felt: Vec<(String, i64)>,
    /// Per language: how far the answers move what counts as right, and how
    /// many answers there were.
    felt_shift: BTreeMap<String, f64>,
    felt_count: BTreeMap<String, i64>,
    /// Languages whose learners were asked their level on first coming to
    /// the picks.
    level_asked: BTreeSet<String>,
    /// Native videos shown free, and the day and count of the newest ones.
    granted: Vec<String>,
    grant_day: String,
    granted_on_day: i64,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);
static SAVING: AtomicBool = AtomicBool::new(false);

fn folder() -> Option<PathBuf> {
    crate::ytdlp::app_root().map(|root| root.join("data"))
}

fn file() -> Option<PathBuf> {
    folder().map(|d| d.join("level-videos.json"))
}

/// Where the features of video `id` are kept.
pub(crate) fn features_file(id: &str) -> Option<PathBuf> {
    folder().map(|d| {
        d.join("learn")
            .join("level-videos")
            .join(format!("{id}.json.gz"))
    })
}

/// The kept store, read from disk the first time.
pub(crate) fn store() -> MutexGuard<'static, Store> {
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    if !store.opened {
        store.opened = true;
        if let Some(path) = file() {
            store.read(&read_object(&path));
        }
    }
    store
}

/// Writes the store a moment after the first change, so a pass that changes
/// it a video at a time writes once.
pub(crate) fn changed() {
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(SAVE_AFTER);
        SAVING.store(false, Ordering::Release);
        let text = store().text();
        if let Some(path) = file()
            && let Err(e) = write_atomic(&path, &text)
        {
            crate::app_error!("Could not save the level videos: {e}");
        }
    });
}

fn bounded(key: &str, most: usize) -> Option<&str> {
    (key.len() <= most).then_some(key)
}

impl Store {
    fn read(&mut self, json: &Map<String, Value>) {
        let text = |key: &str, most: usize| {
            json.get(key)
                .and_then(Value::as_str)
                .filter(|s| s.len() <= most)
                .map(str::to_owned)
        };
        self.language = text("language", 8);
        self.explained_in = text("explainedIn", 12);
        if let Some(Value::Object(videos)) = json.get("videos") {
            for (id, value) in videos {
                if let Some(reading) = is_id(id).then(|| Reading::from_json(value)).flatten() {
                    self.readings.push((id.clone(), reading));
                }
            }
        }
        if let Some(Value::Object(channels)) = json.get("channels") {
            for (key, value) in channels.iter().take(CHANNELS_KEPT) {
                if let (Some(_), Some([read, fit])) =
                    (bounded(key, 80), value.as_array().map(Vec::as_slice))
                    && let (Some(read), Some(fit)) = (read.as_i64(), fit.as_i64())
                    && read >= 0
                    && (0..=read).contains(&fit)
                {
                    self.channels.push((key.clone(), (read, fit)));
                }
            }
        }
        if let Some(Value::Object(felt)) = json.get("felt") {
            for (key, value) in felt.iter().take(FELT_KEPT) {
                if bounded(key, 40).is_some()
                    && let Some(v) = value.as_i64().filter(|v| v.abs() == 1)
                {
                    self.felt.push((key.clone(), v));
                }
            }
        }
        if let Some(Value::Object(shifts)) = json.get("feltShift") {
            for (key, value) in shifts {
                if let (Some(_), Some(v)) =
                    (bounded(key, 12), value.as_f64().filter(|v| v.is_finite()))
                {
                    self.felt_shift
                        .insert(key.clone(), v.clamp(FELT_LEAST, FELT_MOST));
                }
            }
        }
        if let Some(Value::Array(asked)) = json.get("levelAsked") {
            self.level_asked.extend(
                asked
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|l| l.len() <= 12)
                    .map(str::to_owned),
            );
        }
        if let Some(Value::Object(counts)) = json.get("feltCount") {
            for (key, value) in counts {
                if let (Some(_), Some(v)) = (bounded(key, 12), value.as_i64().filter(|v| *v >= 0)) {
                    self.felt_count.insert(key.clone(), v);
                }
            }
        }
        if let Some(Value::Array(granted)) = json.get("granted") {
            self.granted = granted
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| is_id(id))
                .take(GRANTED_KEPT)
                .map(str::to_owned)
                .collect();
        }
        if let Some(day) = text("grantDay", 10).filter(|d| d.len() == 10) {
            self.grant_day = day;
        }
        if let Some(count) = json
            .get("grantedOnDay")
            .and_then(Value::as_i64)
            .filter(|c| *c >= 0)
        {
            self.granted_on_day = count;
        }
    }

    fn text(&self) -> String {
        let mut out = Map::new();
        out.insert("version".into(), json!(1));
        if let Some(l) = &self.language {
            out.insert("language".into(), json!(l));
        }
        if let Some(l) = &self.explained_in {
            out.insert("explainedIn".into(), json!(l));
        }
        let videos: Map<String, Value> = self
            .readings
            .iter()
            .map(|(id, r)| (id.clone(), r.to_json()))
            .collect();
        let channels: Map<String, Value> = self
            .channels
            .iter()
            .map(|(k, (read, fit))| (k.clone(), json!([read, fit])))
            .collect();
        let felt: Map<String, Value> = self
            .felt
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        out.insert("videos".into(), Value::Object(videos));
        out.insert("channels".into(), Value::Object(channels));
        out.insert("felt".into(), Value::Object(felt));
        out.insert("feltShift".into(), json!(self.felt_shift));
        out.insert("feltCount".into(), json!(self.felt_count));
        out.insert("levelAsked".into(), json!(self.level_asked));
        out.insert("granted".into(), json!(self.granted));
        out.insert("grantDay".into(), json!(self.grant_day));
        out.insert("grantedOnDay".into(), json!(self.granted_on_day));
        Value::Object(out).to_string()
    }

    pub fn reading(&self, id: &str) -> Option<&Reading> {
        self.readings.iter().find(|(v, _)| v == id).map(|(_, r)| r)
    }

    /// Keeps `reading` of `id` as the newest, and the ids of features to
    /// delete when more than [LIMIT] are kept.
    pub fn keep(&mut self, id: &str, reading: Reading) -> Vec<String> {
        self.readings.retain(|(v, _)| v != id);
        self.readings.push((id.to_owned(), reading));
        let over = self.readings.len().saturating_sub(LIMIT);
        self.readings.drain(..over).map(|(id, _)| id).collect()
    }

    pub fn mark_level_asked(&mut self, language: &str) {
        if language.len() <= 12 {
            self.level_asked.insert(language.to_owned());
        }
    }

    pub fn levels_asked(&self) -> Vec<String> {
        self.level_asked.iter().cloned().collect()
    }

    /// The share of a channel's videos read in `language` that a learner
    /// could follow, from 0 to 1; none before any was read.
    pub fn channel_fit(&self, language: &str, channel: &str) -> Option<f64> {
        let key = format!("{language}|{channel}");
        let (_, (read, fit)) = self.channels.iter().find(|(k, _)| *k == key)?;
        (*read > 0).then_some(*fit as f64 / *read as f64)
    }

    /// Whether a channel has this many of its videos read, none of them
    /// easy enough to follow: it is left out without reading more.
    pub fn channel_given_up(&self, language: &str, channel: &str) -> bool {
        let key = format!("{language}|{channel}");
        self.channels
            .iter()
            .any(|(k, (read, fit))| *k == key && *read >= 6 && *fit == 0)
    }

    pub fn count_channel(&mut self, language: &str, channel: &str, known: f64) {
        if channel.is_empty() || channel.len() > 64 {
            return;
        }
        let key = format!("{language}|{channel}");
        let (read, fit) = match self.channels.iter().position(|(k, _)| *k == key) {
            Some(at) => self.channels.remove(at).1,
            None => (0, 0),
        };
        self.channels
            .push((key, (read + 1, fit + i64::from(known >= 0.90))));
        let over = self.channels.len().saturating_sub(CHANNELS_KEPT);
        self.channels.drain(..over);
    }

    /// Whether the learner said video `id` was too hard (1) or too easy
    /// (-1) in `language`.
    pub fn felt_of(&self, language: &str, id: &str) -> Option<i64> {
        let key = format!("{language}|{id}");
        self.felt.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    pub fn felt_shift(&self, language: &str) -> f64 {
        self.felt_shift.get(language).copied().unwrap_or(0.0)
    }

    /// The learner found video `id` too hard or too easy: later picks in
    /// `language` lean the other way, and a channel found too hard counts
    /// as one a learner could not follow. A changed answer on the same
    /// video takes its first one back.
    pub fn feel(&mut self, language: &str, id: &str, channel: &str, too_hard: bool) {
        let key = format!("{language}|{id}");
        let before = self
            .felt
            .iter()
            .position(|(k, _)| *k == key)
            .map(|at| self.felt.remove(at).1);
        let now = if too_hard { 1 } else { -1 };
        self.felt.push((key, now));
        let over = self.felt.len().saturating_sub(FELT_KEPT);
        self.felt.drain(..over);
        let count = self.felt_count.get(language).copied().unwrap_or(0);
        let mut shift = self.felt_shift(language);
        if let Some(before) = before {
            shift -= before as f64 * level::felt_step(before == 1, count);
        }
        shift += now as f64 * level::felt_step(too_hard, count);
        if before.is_none() {
            self.felt_count.insert(language.to_owned(), count + 1);
        }
        self.felt_shift
            .insert(language.to_owned(), shift.clamp(FELT_LEAST, FELT_MOST));
        if too_hard && before != Some(1) {
            self.count_channel(language, channel, 0.0);
        }
    }

    /// New native videos a learner without the pack may still be shown on
    /// `day`.
    pub fn free_left(&self, day: &str) -> i64 {
        if self.granted.len() < FREE_FIRST {
            return (FREE_FIRST - self.granted.len()) as i64;
        }
        if self.grant_day == day {
            (FREE_DAILY - self.granted_on_day).clamp(0, FREE_DAILY)
        } else {
            FREE_DAILY
        }
    }

    /// Whether native video `id` may be shown measured to a learner without
    /// the pack: one shown before always, a new one while [Store::free_left]
    /// allows, which it then takes.
    pub fn show_free(&mut self, id: &str, day: &str) -> bool {
        if self.granted.iter().any(|g| g == id) {
            return true;
        }
        if self.free_left(day) <= 0 {
            return false;
        }
        let first = self.granted.len() < FREE_FIRST;
        self.granted.push(id.to_owned());
        let over = self.granted.len().saturating_sub(GRANTED_KEPT);
        self.granted.drain(..over);
        if !first {
            if self.grant_day != day {
                self.grant_day = day.to_owned();
                self.granted_on_day = 0;
            }
            self.granted_on_day += 1;
        }
        true
    }
}

/// How well each of `videos` fits `band` (none: graded listening),
/// `(reading, seconds, channel fit)` each, in one go.
pub(crate) fn scores(
    band: Option<u8>,
    videos: &[(Reading, Option<i64>, Option<f64>)],
    tier: i64,
    shift: f64,
    near_cost: bool,
) -> Vec<f64> {
    videos
        .iter()
        .map(|(reading, seconds, channel_fit)| {
            level::score(
                band,
                &Candidate {
                    reading: reading.core(),
                    seconds: *seconds,
                    channel_fit: *channel_fit,
                },
                tier,
                shift,
                near_cost,
            )
        })
        .collect()
}

/// The features kept for video `id`, none when absent or not readable.
pub(crate) fn load_features(id: &str) -> Option<Features> {
    let path = features_file(id)?;
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(file.take(SUBTITLE_LIMIT))
        .take(4 * SUBTITLE_LIMIT)
        .read_to_string(&mut text)
        .ok()?;
    Features::from_json(&serde_json::from_str(&text).ok()?)
}

/// Keeps the features of video `id`.
pub(crate) fn save_features(id: &str, features: &Features) {
    use std::io::Write;
    let Some(path) = features_file(id) else {
        return;
    };
    let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let written = packer
        .write_all(features.to_json().to_string().as_bytes())
        .and_then(|()| packer.finish());
    let result = written.and_then(|bytes| {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&path, bytes)
    });
    if let Err(e) = result {
        crate::app_debug!("Level videos: could not keep the words of {id}: {e}");
    }
}

/// Takes away the features kept for video `id`.
pub(crate) fn forget_features(id: &str) {
    if let Some(path) = features_file(id) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features() -> Features {
        Features {
            language: "en".to_owned(),
            automatic: true,
            words: vec![
                Token::word("hello", None, None, "en"),
                Token::word("Paris", None, Some("paris".to_owned()), "en"),
            ],
            lines: vec![vec![0, -2], vec![0]],
            starts: vec![0, 1500],
            speech: 3000,
            units: 3,
            repeated: 0.3,
            rushed: 0.2,
        }
    }

    #[test]
    fn features_survive_a_round_trip_and_reject_a_broken_one() {
        let kept = features();
        assert_eq!(Features::from_json(&kept.to_json()), Some(kept.clone()));
        let mut broken = kept.to_json();
        broken["x"] = json!([[5]]);
        assert_eq!(Features::from_json(&broken), None);
        broken = kept.to_json();
        broken["v"] = json!(1);
        assert_eq!(Features::from_json(&broken), None);
        assert_eq!(kept.confidence(), 100 - 10 - 35 - 15);
    }

    #[test]
    fn a_reading_keeps_what_it_read() {
        let features = features();
        let measure = Measure {
            known: 0.9615,
            said: 120,
            new_words: 4,
            per_minute: 150.0,
            new_per_minute: 5.5,
            hardest_minute: Some(0.9),
            learning: 2,
        };
        let reading = Reading::of(&features, &measure, 1000, "x");
        let back = Reading::from_json(&reading.to_json()).expect("a reading reads back");
        assert_eq!(back.known, Some(0.962));
        assert_eq!(back.learning, 2);
        assert!(back.automatic);
        assert_eq!(back.hardest_minute, Some(0.9));
        assert_eq!(Reading::from_json(&json!({"l": "en", "n": 1})), None);
        assert!(reading.fresh("en", 1000 + KEPT_FOR - 1));
        assert!(!reading.fresh("en", 1000 + KEPT_FOR));
        assert!(!reading.fresh("de", 1000));
        assert!(!Reading::none("en", 1000).fresh("en", 1000));
    }

    #[test]
    fn answers_move_the_aim_and_a_changed_answer_takes_its_first_back() {
        let mut store = Store::default();
        store.feel("en", "aaaaaaaaaaa", "UCx", true);
        let hard = store.felt_shift("en");
        assert!((hard - 0.008).abs() < 1e-12);
        assert_eq!(store.felt_of("en", "aaaaaaaaaaa"), Some(1));
        store.feel("en", "aaaaaaaaaaa", "UCx", false);
        assert!((store.felt_shift("en") + 0.006).abs() < 1e-12);
        for i in 0..40 {
            store.feel("en", &format!("v{i:010}"), "UCy", true);
        }
        assert_eq!(store.felt_shift("en"), FELT_MOST);
    }

    #[test]
    fn a_channel_with_six_videos_none_followable_is_given_up() {
        let mut store = Store::default();
        for _ in 0..5 {
            store.count_channel("en", "UCx", 0.5);
        }
        assert!(!store.channel_given_up("en", "UCx"));
        store.count_channel("en", "UCx", 0.5);
        assert!(store.channel_given_up("en", "UCx"));
        assert_eq!(store.channel_fit("en", "UCx"), Some(0.0));
        store.count_channel("en", "UCz", 0.95);
        assert_eq!(store.channel_fit("en", "UCz"), Some(1.0));
        assert_eq!(store.channel_fit("en", "UCnone"), None);
    }

    #[test]
    fn the_store_is_written_and_read_as_the_flutter_app_does() {
        let mut store = Store {
            language: Some("ja".to_owned()),
            ..Store::default()
        };
        store.mark_level_asked("ja");
        store.feel("ja", "bbbbbbbbbbb", "UCq", true);
        let reading = Reading::of(
            &features(),
            &Measure {
                known: 0.5,
                said: 50,
                new_words: 1,
                per_minute: 1.0,
                new_per_minute: 1.0,
                hardest_minute: None,
                learning: 0,
            },
            7,
            "s",
        );
        assert!(store.keep("bbbbbbbbbbb", reading.clone()).is_empty());
        store.show_free("ccccccccccc", "2026-12-16");
        let Value::Object(text) = serde_json::from_str(&store.text()).expect("the text is JSON")
        else {
            panic!("an object");
        };
        let mut again = Store::default();
        again.read(&text);
        assert_eq!(again.language.as_deref(), Some("ja"));
        assert_eq!(again.reading("bbbbbbbbbbb"), Some(&reading));
        assert_eq!(again.felt_of("ja", "bbbbbbbbbbb"), Some(1));
        assert_eq!(again.channel_fit("ja", "UCq"), Some(0.0));
        assert_eq!(again.levels_asked(), vec!["ja".to_owned()]);
        assert_eq!(again.free_left("2026-12-16"), 7);
    }
}
