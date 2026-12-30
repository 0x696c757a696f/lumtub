//! What a video holds for this learner (lib/learning/video_words.dart,
//! video_difficulty.dart, learning_log.dart): the share of what is said
//! that they know, kept per video so every list's card can say how hard
//! it is; the videos each word being learnt was heard in; the log of what
//! the learner brought in or sent out; and where the last study stopped
//! (`config/study.json`, read only).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::learning::state;
use crate::learning_card::{
    chances, counts, is_hard, is_learning, known_key, knows, looks_like_name, words_of,
};
use crate::learning_level::KNOWN_CHANCE;
use crate::learning_store::{now_ms, read_object, write_atomic, write_synced};
use crate::learning_text::{Token, is_han};
use crate::wander::core;

/// Videos whose difficulty is kept; the oldest go first.
const VIDEOS_KEPT: usize = 3000;
/// Words kept with the videos they were heard in.
const WORDS_KEPT: usize = 5000;
/// Videos kept for each word.
const VIDEOS_PER_WORD: usize = 30;
/// Different words a video needs before its difficulty counts.
const LEAST_WORDS: i64 = 20;
/// How many key lines a video gets.
const KEY_LINES: usize = 6;
/// The most entries the log keeps.
const LOG_KEPT: usize = 20;

fn is_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// How hard a video is from the share known: easy, just right,
/// challenging, difficult, too hard (0 to 4).
pub(crate) fn band(known: f64) -> f64 {
    match known {
        k if k >= 0.98 => 0.0,
        k if k >= 0.95 => 1.0,
        k if k >= 0.90 => 2.0,
        k if k >= 0.80 => 3.0,
        _ => 4.0,
    }
}

/// `video-difficulty.json`: the share of each video known, and the
/// videos each word was heard in, both oldest first.
#[derive(Default)]
struct Difficulty {
    opened: bool,
    known: Vec<(String, f64)>,
    /// `known` by video: a card asks in one look, however many are kept.
    shares: HashMap<String, f64>,
    seen: Vec<(String, Vec<String>)>,
}

static DIFFICULTY: LazyLock<Mutex<Difficulty>> = LazyLock::new(Mutex::default);

fn difficulty() -> std::sync::MutexGuard<'static, Difficulty> {
    let mut d = DIFFICULTY.lock().expect("lock poisoned by a panic");
    if !d.opened {
        d.opened = true;
        let json = read_object(&file("video-difficulty.json"));
        if let Some(Value::Object(videos)) = json.get("videos") {
            for (id, v) in videos {
                if let Some(v) = v.as_f64().filter(|v| (0.0..=1.0).contains(v))
                    && is_id(id)
                {
                    d.known.push((id.clone(), v));
                    d.shares.insert(id.clone(), v);
                }
            }
        }
        if let Some(Value::Object(seen)) = json.get("seen") {
            for (key, ids) in seen {
                let ids = ids
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str);
                let ids: Vec<String> = ids
                    .filter(|id| is_id(id))
                    .take(VIDEOS_PER_WORD)
                    .map(str::to_owned)
                    .collect();
                d.seen.push((key.clone(), ids));
            }
        }
    }
    d
}

fn file(name: &str) -> std::path::PathBuf {
    state().root.join("data").join(name)
}

impl Difficulty {
    /// Keeps `known` as the share of video `id`; false when it is kept
    /// already, which one look tells. Else one pass over the videos kept.
    fn keep(&mut self, id: &str, known: f64) -> bool {
        let value = (known.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
        if self.shares.get(id) == Some(&value) {
            return false;
        }
        if self.shares.insert(id.to_owned(), value).is_some() {
            self.known.retain(|(v, _)| v != id);
        }
        self.known.push((id.to_owned(), value));
        if self.known.len() > VIDEOS_KEPT {
            let (gone, _) = self.known.remove(0);
            self.shares.remove(&gone);
        }
        true
    }

    /// Notes that `video` says the words `keys`, which become the newest
    /// in their order; false when every one was noted. O(words kept +
    /// keys): one pass takes out the words to move, whatever their number.
    fn hear(&mut self, video: &str, keys: &[String]) -> bool {
        let mut left: HashMap<&str, Option<Vec<String>>> = keys
            .iter()
            .map(|k| (k.as_str(), Some(Vec::new())))
            .collect();
        self.seen.retain_mut(|(key, videos)| {
            let Some(slot) = left.get_mut(key.as_str()) else {
                return true;
            };
            if videos.iter().any(|v| v == video) {
                *slot = None;
                return true;
            }
            *slot = Some(std::mem::take(videos));
            false
        });
        let mut changed = false;
        for key in keys {
            let Some(Some(mut videos)) = left.remove(key.as_str()) else {
                continue;
            };
            videos.push(video.to_owned());
            if videos.len() > VIDEOS_PER_WORD {
                videos.remove(0);
            }
            self.seen.push((key.clone(), videos));
            changed = true;
        }
        let over = self.seen.len().saturating_sub(WORDS_KEPT);
        self.seen.drain(..over);
        changed
    }

    fn save(&self) {
        let videos: Map<String, Value> = self
            .known
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        let seen: Map<String, Value> = self
            .seen
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        let text = json!({"version": 1, "videos": videos, "seen": seen}).to_string();
        let path = file("video-difficulty.json");
        if let Err(e) = write_atomic(&path, &text) {
            crate::app_error!("Could not save the video difficulties: {e}");
        }
    }
}

/// A word's chance, counted from the words of `lines`, and the words
/// heard being learnt.
struct Counted {
    json: Value,
    learning: Vec<String>,
    /// The spelling of each word counted and whether it is above the
    /// learner's level, by its key.
    texts: HashMap<String, (String, bool)>,
    /// The language most said.
    language: String,
}

/// The lines cut with the learning state in hand at one go. The interface
/// asks it about the line playing meanwhile and waits for these, not for a
/// whole video.
const LINES_AT_ONCE: usize = 40;

/// Counts what `lines` hold for the learner; none while the pack's
/// features are off or no line has a word of a language with a dictionary.
/// Takes the learning state itself, a few lines at a time: not to be asked
/// with it in hand.
///
/// O(words said): each word is one look in the dictionary and in hashed
/// sets, a line cut before comes from the kept cuts, and the core counts
/// the rows in one pass.
fn count(lines: &[String], spans: Option<Vec<[i64; 2]>>) -> Option<Counted> {
    let sentence_end = |t: &str| t.contains(['.', '!', '?', '…', '。', '！', '？']);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut tokens: HashMap<String, Token> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut languages: HashMap<String, usize> = HashMap::new();
    for some in lines.chunks(LINES_AT_ONCE) {
        let mut guard = state();
        let s = &mut *guard;
        if !s.unlocked() {
            return None;
        }
        for line in some {
            let Some(words) = words_of(s, line) else {
                rows.push(Vec::new());
                continue;
            };
            let mut row = Vec::new();
            let mut start = true;
            for t in words {
                if !t.is_word {
                    if sentence_end(&t.text) {
                        start = true;
                    }
                    continue;
                }
                let first = start;
                start = false;
                if !counts(&t) {
                    continue;
                }
                if !first && looks_like_name(&t) && !knows(s, &t) {
                    continue;
                }
                let key = known_key(&t);
                row.push(key.clone());
                *languages.entry(t.language().to_owned()).or_default() += 1;
                if let std::collections::hash_map::Entry::Vacant(e) = tokens.entry(key.clone()) {
                    order.push(key);
                    e.insert(t);
                }
            }
            rows.push(row);
        }
    }
    if tokens.is_empty() {
        return None;
    }
    let distinct: Vec<Token> = order.iter().map(|k| tokens[k].clone()).collect();
    let mut guard = state();
    let s = &mut *guard;
    let chance = chances(s, &distinct, false);
    let mut characters: HashMap<&str, HashSet<char>> = ["zh", "ja"]
        .into_iter()
        .map(|l| (l, s.known.characters(l)))
        .collect();
    // Characters of words known from review count too.
    for key in s.schedule.known_keys() {
        if let Some((language, word)) = key.split_once(':')
            && let Some(set) = characters.get_mut(language)
        {
            set.extend(word.chars());
        }
    }
    let (mut known, mut learning, mut chance_of) = (Vec::new(), Vec::new(), Map::new());
    for (t, p) in distinct.iter().zip(&chance) {
        let key = known_key(t);
        // As Videos at your level counts it: the level, reviews and signs.
        let below = *p >= KNOWN_CHANCE;
        chance_of.insert(key.clone(), json!((p * 1000.0).round() / 1000.0));
        if knows(s, t) || below {
            if let Some(set) = characters.get_mut(t.language()) {
                set.extend(t.text.chars());
            }
            known.push(key);
        } else if is_learning(s, t) {
            learning.push(key);
        }
    }
    let known_set: HashSet<&String> = known.iter().collect();
    let half: Vec<&String> = order
        .iter()
        .filter(|key| {
            let t = &tokens[*key];
            !known_set.contains(key)
                && t.text.chars().count() >= 2
                && characters
                    .get(t.language())
                    .is_some_and(|set| t.text.chars().all(|c| is_han(c) && set.contains(&c)))
        })
        .collect();
    let language = languages
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map_or_else(String::new, |(l, _)| l.clone());
    let unspaced = matches!(language.as_str(), "zh" | "ja" | "th" | "lo" | "km" | "my");
    let noise: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim_start();
            t.starts_with(['[', '(', '（', '【']) || l.contains('♪')
        })
        .map(|(i, _)| i)
        .collect();
    let mut ask = json!({"lines": rows, "known": known, "half": half, "chance": chance_of, "most": 12,
        "learning": learning, "keyLines": KEY_LINES, "spaced": !unspaced, "noise": noise});
    if let Some(spans) = spans.filter(|s| s.len() == lines.len()) {
        ask["spans"] = json!(spans);
    }
    drop(guard);
    let json = core(lumtub_learning::review::lumtub_word_coverage, &ask);
    let s = state();
    let texts = tokens
        .into_iter()
        .map(|(k, t)| {
            let hard = is_hard(&s, &t);
            (k, (t.text, hard))
        })
        .collect();
    (!json.is_null()).then_some(Counted {
        json,
        learning,
        texts,
        language,
    })
}

/// What a video's subtitles hold for this learner.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VideoWordsView {
    /// The share of what is said known, 0 to 1.
    pub known: f64,
    pub words: f64,
    pub new_words: f64,
    pub learning_words: f64,
    /// 0 easy, 1 just right, 2 challenging, 3 difficult, 4 too hard.
    pub level: f64,
}

/// A new word of a video, said [count] times.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct OftenWord {
    pub text: String,
    pub count: f64,
    /// Being learnt already.
    pub learning: bool,
    /// Above the learner's level.
    pub hard: bool,
}

/// What a video's subtitles hold for the learner, in detail
/// (`VideoWords`): how hard it is with its speech counted in, the new words
/// said most, and the lines worth studying closely.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VideoDetail {
    pub known: f64,
    pub words: f64,
    pub new_words: f64,
    pub learning_words: f64,
    /// 0 easy, 1 just right, 2 challenging, 3 difficult, 4 too hard; fast
    /// speech and heaps of new words count against it.
    pub level: f64,
    /// The language most said, as a tag.
    pub language: String,
    pub often: Vec<OftenWord>,
    /// Lines with just one new word.
    pub one_new: f64,
    /// The lines (places in the list) worth studying closely.
    pub key_lines: Vec<f64>,
    /// New words a minute of speech; -1 without the lines' times.
    pub per_minute: f64,
    /// Speech well above the usual pace.
    pub fast: bool,
    /// Where the hardest minute starts, in seconds; -1 for none.
    pub hardest: f64,
}

/// Ordinary speech in words per second: written without spaces, a
/// language's words are shorter and come faster.
fn usual_rate(language: &str) -> f64 {
    if matches!(language, "zh" | "ja" | "th" | "lo" | "km" | "my") {
        3.2
    } else {
        2.6
    }
}

/// How many videos the word `key` was heard in. Not to be asked with the
/// learning state in hand, as the first to ask reads the file.
pub(crate) fn heard_in(key: &str) -> usize {
    difficulty()
        .seen
        .iter()
        .find(|(k, _)| k == key)
        .map_or(0, |(_, v)| v.len())
}

/// Keeps the share `known` of video `id`'s words that the learner knows,
/// for its card in every list.
pub(crate) fn remember(id: &str, known: f64) {
    if !is_id(id) || !known.is_finite() {
        return;
    }
    let mut d = difficulty();
    if d.keep(id, known) {
        d.save();
    }
}

/// What a video holds for the learner, and its difficulty.
#[module]
pub struct VideoWords;

#[module]
impl VideoWords {
    /// Counts what `lines` (a video's subtitle lines) hold for the learner,
    /// keeps the video's difficulty for its card in every list and the
    /// words being learnt it says, for "heard in N videos"; none without a
    /// dictionary for its language or the pack's features.
    ///
    /// Counted off the interface's thread, and kept only when it differs
    /// from what is kept: the learning state is not touched, so nothing
    /// that follows it asks again.
    pub async fn read(video: String, lines: Vec<String>) -> Option<VideoWordsView> {
        lumtub_net::http::runtime()
            .spawn_blocking(move || Self::read_now(&video, &lines))
            .await
            .ok()?
    }

    fn read_now(video: &str, lines: &[String]) -> Option<VideoWordsView> {
        let counted = count(lines, None)?;
        let known = counted.json["known"].as_f64().unwrap_or(0.0);
        let words = counted.json["words"].as_i64().unwrap_or(0);
        let mut d = difficulty();
        let mut changed = false;
        if is_id(video) {
            changed = words >= LEAST_WORDS && known.is_finite() && d.keep(video, known);
            changed |= d.hear(video, &counted.learning);
        }
        if changed {
            d.save();
        }
        drop(d);
        Some(VideoWordsView {
            known,
            words: words as f64,
            new_words: counted.json["unknownWords"].as_f64().unwrap_or(0.0),
            learning_words: counted.json["learningWords"].as_f64().unwrap_or(0.0),
            level: band(known),
        })
    }

    /// What `lines` (a video's subtitle lines, at `starts` to `ends` seconds)
    /// hold for the learner in detail; none without a dictionary for their
    /// language or the pack's features.
    pub async fn detail(
        lines: Vec<String>,
        starts: Vec<f64>,
        ends: Vec<f64>,
    ) -> Option<VideoDetail> {
        lumtub_net::http::runtime()
            .spawn_blocking(move || Self::detail_now(lines, starts, ends))
            .await
            .ok()?
    }

    fn detail_now(lines: Vec<String>, starts: Vec<f64>, ends: Vec<f64>) -> Option<VideoDetail> {
        let spans = starts
            .iter()
            .zip(&ends)
            .map(|(a, b)| [(a * 1000.0).round() as i64, (b * 1000.0).round() as i64])
            .collect();
        let counted = count(&lines, Some(spans))?;
        let j = &counted.json;
        let language = counted.language.clone();
        let number = |v: &Value, key: &str| v[key].as_f64().unwrap_or(0.0);
        let pace = &j["pace"];
        let rate = number(pace, "rate");
        let usual = usual_rate(&language);
        let crowded = number(pace, "crowded");
        let over = rate / usual - 1.15;
        let speed = if over <= 0.0 {
            0.0
        } else {
            (over * 0.1).clamp(0.0, 0.03)
        };
        let heaps = if crowded <= 0.1 {
            0.0
        } else {
            ((crowded - 0.1) * 0.1).clamp(0.0, 0.02)
        };
        let known = number(j, "known");
        let has_pace = pace.is_object() && rate > 0.0;
        Some(VideoDetail {
            known,
            words: number(j, "words"),
            new_words: number(j, "unknownWords"),
            learning_words: number(j, "learningWords"),
            level: band(known - if has_pace { speed + heaps } else { 0.0 }),
            language,
            often: j["often"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|pair| {
                    let key = pair[0].as_str()?;
                    let (text, hard) = counted.texts.get(key)?;
                    Some(OftenWord {
                        text: text.clone(),
                        count: pair[1].as_f64()?,
                        learning: counted.learning.iter().any(|k| k == key),
                        hard: *hard,
                    })
                })
                .collect(),
            one_new: j["oneNew"].as_array().map_or(0.0, |a| a.len() as f64),
            key_lines: j["keyLines"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .filter(|i| *i >= 0.0 && (*i as usize) < lines.len())
                .collect(),
            per_minute: if has_pace {
                number(pace, "newPerMinute")
            } else {
                -1.0
            },
            fast: has_pace && rate > usual * 1.15,
            hardest: pace["hardest"]["at"]
                .as_f64()
                .map_or(-1.0, |ms| ms / 1000.0),
        })
    }

    /// The share of video `id`'s words known when its subtitles were last
    /// read; none when never read.
    pub fn known_of(id: String) -> Option<f64> {
        difficulty().shares.get(&id).copied()
    }

    /// How many videos the word `key` (`language:word`, lower case) was
    /// heard in.
    pub fn videos_with(key: String) -> f64 {
        heard_in(&key) as f64
    }

    /// How hard a video of `known` share is, 0 to 4.
    pub fn band(known: f64) -> f64 {
        band(known)
    }
}

/// One thing the learner brought in or sent out.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LogEntry {
    /// `knownWords`, `levelList`, `ankiFile`, `csv` or `ankiSend`.
    pub kind: String,
    pub count: f64,
    /// When, in ms since 1970.
    pub at: f64,
    /// A deck or a file's language.
    pub detail: String,
}

const LOG_KINDS: [&str; 5] = ["knownWords", "levelList", "ankiFile", "csv", "ankiSend"];

fn log_entries() -> Vec<LogEntry> {
    let path = file("learning-log.json");
    let rows = std::fs::read(&path)
        .ok()
        .filter(|b| b.len() <= 64 * 1024)
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    rows.as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let kind = row["kind"].as_str().filter(|k| LOG_KINDS.contains(k))?;
            Some(LogEntry {
                kind: kind.to_owned(),
                count: row["count"].as_i64()?.clamp(0, 10_000_000) as f64,
                at: row["at"].as_i64()? as f64,
                detail: row["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect(),
            })
        })
        .take(LOG_KEPT)
        .collect()
}

/// Where the last study stopped, for 继续精学.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct StudyResume {
    pub video: String,
    pub title: String,
    /// 0 to 3: listen blind, with subtitles, shadow, listen again.
    pub step: f64,
    pub at: f64,
}

/// The recent imports and exports, and where studying stopped.
#[module]
pub struct LearningLog;

#[module]
impl LearningLog {
    /// The last imports and exports, newest first.
    pub fn entries() -> Vec<LogEntry> {
        log_entries()
    }

    /// Notes something brought in or sent out.
    pub fn add(kind: String, count: f64, detail: String) {
        if !LOG_KINDS.contains(&kind.as_str()) {
            return;
        }
        let mut rows = log_entries();
        rows.insert(
            0,
            LogEntry {
                kind,
                count: count.max(0.0),
                at: now_ms() as f64,
                detail,
            },
        );
        rows.truncate(LOG_KEPT);
        let json: Vec<Value> = rows
            .iter()
            .map(|e| {
                let mut row = json!({"kind": e.kind, "count": e.count as i64, "at": e.at as i64});
                if !e.detail.is_empty() {
                    row["detail"] = json!(e.detail);
                }
                row
            })
            .collect();
        if let Err(e) = write_synced(&file("learning-log.json"), &Value::Array(json).to_string()) {
            crate::app_warn!("Could not save the learning log: {e}");
        }
        state().changed();
    }

    /// The video studied last (`config/study.json`, kept by the Flutter
    /// app's study flow), with its title; none before any was studied.
    pub fn study() -> Option<StudyResume> {
        let json = read_object(&state().root.join("config").join("study.json"));
        let videos = json.get("videos")?.as_object()?;
        let mut best: Option<(i64, &String, &Value)> = None;
        for (id, v) in videos {
            let at = crate::learning_license::parse_time(v["at"].as_str()?)?;
            if best.is_none_or(|(b, _, _)| at >= b) {
                best = Some((at, id, v));
            }
        }
        let (at, id, v) = best?;
        let title = v["title"].as_str().filter(|t| !t.is_empty())?;
        Some(StudyResume {
            video: id.clone(),
            title: title.chars().take(300).collect(),
            step: v["step"].as_f64()?.round().clamp(0.0, 3.0),
            at: (at * 1000) as f64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_as_hard_as_the_words_it_says_are_new() {
        assert_eq!(band(0.99), 0.0);
        assert_eq!(band(0.96), 1.0);
        assert_eq!(band(0.92), 2.0);
        assert_eq!(band(0.85), 3.0);
        assert_eq!(band(0.5), 4.0);
    }

    #[test]
    fn a_video_keeps_one_share_and_the_oldest_leave_first() {
        let mut d = Difficulty::default();
        assert!(d.keep("a", 0.91234));
        assert!(!d.keep("a", 0.912));
        assert!(d.keep("b", 0.5));
        assert!(d.keep("a", 0.4));
        assert_eq!(d.known, [("b".to_owned(), 0.5), ("a".to_owned(), 0.4)]);
        for i in 0..VIDEOS_KEPT {
            d.keep(&format!("v{i}"), 0.1);
        }
        assert_eq!(d.known.len(), VIDEOS_KEPT);
        assert_eq!(d.shares.len(), VIDEOS_KEPT);
        assert!(!d.shares.contains_key("a"));
    }

    #[test]
    fn words_heard_again_become_the_newest_in_their_order() {
        let keys = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let mut d = Difficulty::default();
        assert!(d.hear("one", &keys(&["it:casa", "it:mare", "it:casa"])));
        assert!(!d.hear("one", &keys(&["it:mare"])));
        assert!(d.hear("two", &keys(&["it:sole", "it:casa"])));
        let order: Vec<&str> = d.seen.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(order, ["it:mare", "it:sole", "it:casa"]);
        assert_eq!(d.seen[2].1, ["one", "two"]);
        for i in 0..=VIDEOS_PER_WORD {
            d.hear(&format!("v{i}"), &keys(&["it:mare"]));
        }
        let mare = &d.seen.last().unwrap().1;
        assert_eq!(mare.len(), VIDEOS_PER_WORD);
        assert_eq!(mare[0], "v1");
    }

    #[test]
    fn a_full_list_of_words_is_noted_in_one_pass() {
        let keys: Vec<String> = (0..WORDS_KEPT).map(|i| format!("it:parola{i}")).collect();
        let mut d = Difficulty::default();
        d.hear("first", &keys);
        let began = std::time::Instant::now();
        assert!(d.hear("second", &keys));
        assert!(d.hear("third", &keys[..WORDS_KEPT / 2]));
        let took = began.elapsed();
        assert_eq!(d.seen.len(), WORDS_KEPT);
        assert!(took < std::time::Duration::from_millis(250), "{took:?}");
    }

    #[test]
    fn only_eleven_character_ids_count() {
        assert!(is_id("dQw4w9WgXcQ"));
        assert!(!is_id("short"));
        assert!(!is_id("dQw4w9WgXc/"));
    }

    #[test]
    fn the_log_reads_what_the_flutter_app_writes_and_drops_the_rest() {
        let dir = std::env::temp_dir().join(format!("lumtub-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::learning::state().root = dir.clone();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(
            dir.join("data").join("learning-log.json"),
            r#"[{"kind":"csv","count":3,"at":1000},{"kind":"nope","count":1,"at":1},{"kind":"ankiSend","count":2,"at":5,"detail":"Deck"}]"#,
        )
        .unwrap();
        let rows = LearningLog::entries();
        assert_eq!(rows.len(), 2);
        LearningLog::add("knownWords".into(), 40.0, String::new());
        let rows = LearningLog::entries();
        assert_eq!(rows[0].kind, "knownWords");
        assert_eq!(rows[2].detail, "Deck");
        LearningLog::add("bad".into(), 1.0, String::new());
        assert_eq!(LearningLog::entries().len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
