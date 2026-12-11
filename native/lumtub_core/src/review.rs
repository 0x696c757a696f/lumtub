//! Learning words: when each vocabulary word comes back for review (FSRS-7
//! from the fsrs crate, its default parameters), and what a video's
//! subtitles hold for a learner given the words they know.
//!
//! The memory model here only ever hears review grades. Looking a word up
//! or hearing it in a video goes to the learner model, never to FSRS.

use fsrs::{FSRS, MemoryState};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::c_char;
use std::sync::OnceLock;

use crate::key_lines::{Line, key_lines};
use crate::taste::{give, text};

/// The algorithm each review log row names.
pub const VERSION: &str = "fsrs7";
const RETENTION: f32 = 0.9;
const MAX_DAYS: f64 = 36500.0;
const DAY_MS: f64 = 86_400_000.0;

/// No video has more lines than this; anything past it is ignored.
const MAX_LINES: usize = 100_000;

/// No word comes back sooner than this, so a review is never asked again
/// while its answer is still on the screen.
pub const MIN_GAP_MS: i64 = 10 * 60 * 1000;

/// No word has more reviews replayed than this.
const MAX_REPLAY: usize = 10_000;

fn model() -> &'static FSRS {
    static MODEL: OnceLock<FSRS> = OnceLock::new();
    MODEL.get_or_init(FSRS::default)
}

/// Where a word stands: its two stability traces in days, how hard it is
/// (1 to 10), and when it was last reviewed and comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub stability: f64,
    pub stability_fast: f64,
    pub difficulty: f64,
    pub reps: u32,
    pub lapses: u32,
    pub last_ms: i64,
    pub due_ms: i64,
}

impl State {
    fn memory(&self) -> MemoryState {
        MemoryState {
            stability: self.stability as f32,
            difficulty: self.difficulty as f32,
            stability_fast: self.stability_fast as f32,
        }
    }
}

fn days_between(from_ms: i64, to_ms: i64) -> f64 {
    (to_ms.saturating_sub(from_ms)).max(0) as f64 / DAY_MS
}

/// The chance of still knowing the word of [state] at [now_ms].
pub fn retrievability(state: &State, now_ms: i64) -> f64 {
    let r =
        model().current_retrievability(state.memory(), days_between(state.last_ms, now_ms) as f32);
    if r.is_finite() {
        f64::from(r).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The state after reviewing [state] (None for a word never reviewed)
/// with [grade] (1 forgot, 2 hard, 3 remembered, 4 easy) at [now_ms]. The
/// time since the last review counts in fractions of a day, so two
/// reviews on one day are not the same as one.
pub fn next(state: Option<State>, grade: u8, now_ms: i64) -> State {
    let grade = grade.clamp(1, 4);
    let elapsed = state.map_or(0.0, |s| days_between(s.last_ms, now_ms));
    let answer = model()
        .next_states_with_elapsed_days(state.map(|s| s.memory()), RETENTION, elapsed as f32)
        .or_else(|_| model().next_states_with_elapsed_days(None, RETENTION, 0.0));
    let (memory, interval) = match answer {
        Ok(states) => {
            let item = match grade {
                1 => states.again,
                2 => states.hard,
                3 => states.good,
                _ => states.easy,
            };
            (item.memory, f64::from(item.interval))
        }
        // Never happens with the default parameters; the word comes back
        // tomorrow rather than never.
        Err(_) => (
            MemoryState {
                stability: 1.0,
                difficulty: 5.0,
                stability_fast: 1.0,
            },
            1.0,
        ),
    };
    let finite = |x: f32, fallback: f64| {
        if x.is_finite() && x > 0.0 {
            f64::from(x)
        } else {
            fallback
        }
    };
    let interval = if interval.is_finite() {
        interval.clamp(0.0, MAX_DAYS)
    } else {
        1.0
    };
    let gap = ((interval * DAY_MS) as i64).max(MIN_GAP_MS);
    State {
        stability: finite(memory.stability, 1.0).min(MAX_DAYS * 10.0),
        stability_fast: finite(memory.stability_fast, 1.0).min(MAX_DAYS * 10.0),
        difficulty: finite(memory.difficulty, 5.0).clamp(1.0, 10.0),
        reps: state.map_or(1, |s| s.reps.saturating_add(1)),
        lapses: state.map_or(0, |s| s.lapses) + u32::from(grade == 1),
        last_ms: now_ms,
        due_ms: now_ms.saturating_add(gap),
    }
}

/// The state a word's reviews lead to, replayed from the first: `(time
/// in ms, grade)` in any order. For a word whose reviews were merged from
/// another device.
pub fn replay(rows: &[(i64, u8)]) -> Option<State> {
    let mut rows = rows
        .iter()
        .copied()
        .filter(|(_, g)| (1..=4).contains(g))
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows.dedup();
    let mut state = None;
    for (t, g) in rows.into_iter().take(MAX_REPLAY) {
        state = Some(next(state, g, t));
    }
    state
}

/// A state read back from a file: anything out of range is no state, so
/// a damaged file never divides by zero. A state kept before FSRS-7 (no
/// fast trace) is no state either: its word starts again.
pub(crate) fn state_of(value: &Value) -> Option<State> {
    let positive = |key: &str| {
        value
            .get(key)?
            .as_f64()
            .filter(|s| s.is_finite() && *s > 0.0)
            .map(|s| s.min(MAX_DAYS * 10.0))
    };
    let stability = positive("s")?;
    let stability_fast = positive("sf")?;
    let difficulty = value
        .get("d")?
        .as_f64()
        .filter(|d| d.is_finite())?
        .clamp(1.0, 10.0);
    Some(State {
        stability,
        stability_fast,
        difficulty,
        reps: value.get("reps").and_then(Value::as_u64).unwrap_or(0) as u32,
        lapses: value.get("lapses").and_then(Value::as_u64).unwrap_or(0) as u32,
        last_ms: value.get("last").and_then(Value::as_i64)?,
        due_ms: value.get("due").and_then(Value::as_i64).unwrap_or(0),
    })
}

fn json_of(state: State) -> Value {
    let round = |x: f64| (x * 10_000.0).round() / 10_000.0;
    json!({
        "s": round(state.stability),
        "sf": round(state.stability_fast),
        "d": round(state.difficulty),
        "reps": state.reps,
        "lapses": state.lapses,
        "last": state.last_ms,
        "due": state.due_ms,
        "v": VERSION,
    })
}

/// What a video's lines hold for a learner who knows [known]: the share
/// of its words (counted each time they are said) known already, its
/// distinct words, the unknown ones said most often, and the lines with
/// exactly one unknown word among at least three. A word in [half] (a
/// Chinese or Japanese word whose every character the learner knows from
/// other words) counts as half understood: its meaning can often be
/// guessed, but not always.
pub fn coverage(
    lines: &[Vec<String>],
    known: &HashSet<&str>,
    half: &HashSet<&str>,
    most: usize,
) -> Value {
    coverage_with(lines, known, half, &HashMap::new(), most)
}

/// [coverage], with [chance] the learner's chance of knowing each word
/// when heard: what is understood is then the expected share, each word
/// counting by its chance instead of all or nothing. Words [chance] does
/// not hold count as before.
pub fn coverage_with(
    lines: &[Vec<String>],
    known: &HashSet<&str>,
    half: &HashSet<&str>,
    chance: &HashMap<&str, f64>,
    most: usize,
) -> Value {
    let mut said = 0usize;
    let mut understood = 0.0f64;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut first: HashMap<&str, usize> = HashMap::new();
    let mut one_new = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut unknown: HashSet<&str> = HashSet::new();
        for word in line {
            said += 1;
            let p = chance.get(word.as_str()).copied();
            if known.contains(word.as_str()) {
                understood += p.unwrap_or(1.0);
            } else {
                let guess = if half.contains(word.as_str()) {
                    0.5
                } else {
                    0.0
                };
                understood += p.map_or(guess, |p| p.max(guess));
                unknown.insert(word);
                *counts.entry(word).or_default() += 1;
                first.entry(word).or_insert(i);
            }
        }
        if line.len() >= 3 && unknown.len() == 1 {
            one_new.push(i);
        }
    }
    let distinct: HashSet<&str> = lines.iter().flatten().map(String::as_str).collect();
    let unknown_words = distinct.iter().filter(|w| !known.contains(**w)).count();
    // The [most] said most often, in linear time: select them, then sort
    // only those few.
    let mut often: Vec<(&str, usize, usize)> =
        counts.into_iter().map(|(w, n)| (w, n, first[w])).collect();
    let order =
        |a: &(&str, usize, usize), b: &(&str, usize, usize)| b.1.cmp(&a.1).then(a.2.cmp(&b.2));
    if often.len() > most && most > 0 {
        often.select_nth_unstable_by(most - 1, order);
        often.truncate(most);
    }
    often.sort_unstable_by(order);
    json!({
        "said": said,
        "known": if said == 0 { 0.0 } else { understood / said as f64 },
        "words": distinct.len(),
        "unknownWords": unknown_words,
        "often": often.iter().take(most).map(|(w, n, _)| json!([w, n])).collect::<Vec<_>>(),
        "oneNew": one_new,
    })
}

/// How fast a video speaks and where its new words crowd: from each
/// line's words, its span in ms, and the chance each word is known when
/// heard. Gives the words said per second of speech, new words (by
/// expected count) per minute, the start of the minute with the least
/// understood, and the share of lines with three or more likely new
/// words. Lines without a span are left out.
pub fn pace(
    lines: &[Vec<String>],
    spans: &[Option<(i64, i64)>],
    chance: &dyn Fn(&str) -> f64,
) -> Value {
    let mut spoken_ms = 0i64;
    let mut said = 0usize;
    let mut fresh = 0.0f64;
    let mut crowded = 0usize;
    let mut timed = 0usize;
    // Per minute of the video: words said and words understood.
    let mut minutes: HashMap<i64, (f64, f64)> = HashMap::new();
    for (line, span) in lines.iter().zip(spans) {
        let Some((start, end)) = *span else { continue };
        if end <= start || line.is_empty() {
            continue;
        }
        timed += 1;
        spoken_ms += (end - start).min(30_000);
        said += line.len();
        let mut line_fresh = 0.0;
        let slot = minutes.entry(start / 60_000).or_default();
        for word in line {
            let p = chance(word).clamp(0.0, 1.0);
            line_fresh += 1.0 - p;
            slot.0 += 1.0;
            slot.1 += p;
        }
        fresh += line_fresh;
        if line_fresh >= 2.5 {
            crowded += 1;
        }
    }
    let speech_minutes = spoken_ms as f64 / 60_000.0;
    // The hardest minute among those with enough said to judge.
    let hardest = minutes
        .iter()
        .filter(|(_, (n, _))| *n >= 20.0)
        .min_by(|a, b| {
            let share = |(n, k): &(f64, f64)| k / n;
            share(a.1).total_cmp(&share(b.1)).then(a.0.cmp(b.0))
        })
        .map(|(minute, (n, k))| json!({"at": minute * 60_000, "known": k / n}));
    json!({
        "rate": if spoken_ms > 0 { said as f64 / (spoken_ms as f64 / 1000.0) } else { 0.0 },
        "newPerMinute": if speech_minutes > 0.5 { fresh / speech_minutes } else { 0.0 },
        "hardest": hardest.unwrap_or(Value::Null),
        "crowded": if timed > 0 { crowded as f64 / timed as f64 } else { 0.0 },
    })
}

/// [next] for Dart, from `{state?, grade, now}` (times in ms since the
/// epoch); with `grades: true`, the state after each of the four grades;
/// with `recall: true`, `{recall}`, the chance the word is known at now;
/// with `replay: [[t, grade], …]`, the state those reviews lead to (null
/// for none).
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_review_next(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let input: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or(Value::Null);
    let state = input.get("state").and_then(state_of);
    let now = input.get("now").and_then(Value::as_i64).unwrap_or(0);
    let flag = |key: &str| input.get(key).and_then(Value::as_bool).unwrap_or(false);
    if let Some(rows) = input.get("replay").and_then(Value::as_array) {
        let rows: Vec<(i64, u8)> = rows
            .iter()
            .take(MAX_REPLAY)
            .filter_map(|r| Some((r.get(0)?.as_i64()?, r.get(1)?.as_u64()?.min(9) as u8)))
            .collect();
        return give(replay(&rows).map_or(Value::Null, json_of).to_string());
    }
    if flag("recall") {
        let recall = state.map_or(Value::Null, |s| json!(retrievability(&s, now)));
        return give(json!({ "recall": recall }).to_string());
    }
    if flag("grades") {
        return give(
            Value::Array((1..=4).map(|g| json_of(next(state, g, now))).collect()).to_string(),
        );
    }
    let grade = input
        .get("grade")
        .and_then(Value::as_u64)
        .unwrap_or(3)
        .min(9) as u8;
    give(json_of(next(state, grade, now)).to_string())
}

/// [coverage] for Dart, from `{lines: [[word key, …], …], known: [key, …], half: [key, …], most}`,
/// and with `learning: [key, …]`, `spans: [[start ms, end ms], …]`, `noise: [line index, …]`,
/// `spaced` and `keyLines: n`, the count of words being learnt and up to n [key_lines].
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_word_coverage(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let input: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or(Value::Null);
    let lines: Vec<Vec<String>> = input
        .get("lines")
        .and_then(Value::as_array)
        .map(|lines| {
            lines
                .iter()
                .take(MAX_LINES)
                .map(|line| {
                    line.as_array()
                        .map(|w| {
                            w.iter()
                                .filter_map(|w| w.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    let known: HashSet<&str> = input
        .get("known")
        .and_then(Value::as_array)
        .map(|k| k.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let half: HashSet<&str> = input
        .get("half")
        .and_then(Value::as_array)
        .map(|k| k.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let most = input
        .get("most")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .min(200) as usize;
    let chance: HashMap<&str, f64> = input
        .get("chance")
        .and_then(Value::as_object)
        .map(|c| {
            c.iter()
                .filter_map(|(k, v)| {
                    Some((
                        k.as_str(),
                        v.as_f64().filter(|p| p.is_finite())?.clamp(0.0, 1.0),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut answer = coverage_with(&lines, &known, &half, &chance, most);
    // With the words being learnt and how many key lines are wanted: how
    // many of the video's words are being learnt, and its key lines.
    let learning: HashSet<&str> = input
        .get("learning")
        .and_then(Value::as_array)
        .map(|k| k.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let distinct: HashSet<&str> = lines.iter().flatten().map(String::as_str).collect();
    answer["learningWords"] = json!(
        distinct
            .iter()
            .filter(|w| learning.contains(*w) && !known.contains(*w))
            .count()
    );
    let spans: Vec<Option<(i64, i64)>> = (0..lines.len())
        .map(|i| {
            let s = input.get("spans")?.as_array()?.get(i)?;
            Some((s.get(0)?.as_i64()?, s.get(1)?.as_i64()?))
        })
        .collect();
    if spans.iter().any(Option::is_some) {
        let of = |w: &str| {
            chance.get(w).copied().unwrap_or(if known.contains(w) {
                1.0
            } else if half.contains(w) {
                0.5
            } else {
                0.0
            })
        };
        answer["pace"] = pace(&lines, &spans, &of);
    }
    let wanted = input
        .get("keyLines")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(20) as usize;
    if wanted > 0 {
        let spans = input.get("spans").and_then(Value::as_array);
        let noise: HashSet<u64> = input
            .get("noise")
            .and_then(Value::as_array)
            .map(|n| n.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        let spaced = input.get("spaced").and_then(Value::as_bool).unwrap_or(true);
        let picked: Vec<Line> = lines
            .iter()
            .enumerate()
            .map(|(i, words)| Line {
                words,
                span: spans
                    .and_then(|s| s.get(i))
                    .and_then(|s| Some((s.get(0)?.as_i64()?, s.get(1)?.as_i64()?))),
                noise: noise.contains(&(i as u64)),
            })
            .collect();
        answer["keyLines"] = json!(key_lines(&picked, &known, &learning, spaced, wanted));
    }
    give(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_795_000_000_000;

    #[test]
    fn new_words() {
        let [again, hard, good, easy] = [1, 2, 3, 4].map(|g| next(None, g, NOW));
        assert_eq!(again.due_ms - NOW, MIN_GAP_MS);
        assert!(again.due_ms <= hard.due_ms && hard.due_ms < good.due_ms);
        assert!(good.due_ms < easy.due_ms);
        let days = |s: State| (s.due_ms - NOW) as f64 / DAY_MS;
        // FSRS-7's defaults: good about five days, easy about two months.
        assert!((3.0..8.0).contains(&days(good)), "{}", days(good));
        assert!((30.0..90.0).contains(&days(easy)), "{}", days(easy));
        assert!(again.difficulty > good.difficulty);
        assert_eq!(again.lapses, 1);
        assert_eq!(good.reps, 1);
    }

    #[test]
    fn intervals_grow_then_shrink_after_a_lapse() {
        let mut state = next(None, 3, NOW);
        let mut gap = state.due_ms - NOW;
        for _ in 0..4 {
            let at = state.due_ms;
            state = next(Some(state), 3, at);
            assert!(state.due_ms - at > gap);
            gap = state.due_ms - at;
        }
        let lapsed = next(Some(state), 1, state.due_ms);
        assert!(lapsed.stability < state.stability);
        assert_eq!(lapsed.lapses, 1);
        assert!(lapsed.due_ms - state.due_ms < gap / 4);
    }

    #[test]
    fn grades_in_order() {
        let first = next(None, 3, NOW);
        let at = first.due_ms;
        let [hard, good, easy] = [2, 3, 4].map(|g| next(Some(first), g, at).due_ms - at);
        assert!(hard < good && good < easy, "{hard} {good} {easy}");
    }

    #[test]
    fn same_day_reviews_count_in_fractions() {
        let first = next(None, 3, NOW);
        let soon = next(Some(first), 3, NOW + 20 * 60 * 1000);
        let later = next(Some(first), 3, NOW + 8 * 3_600_000);
        assert_ne!(soon.stability, later.stability);
    }

    #[test]
    fn recall_falls_with_time() {
        let state = next(None, 3, NOW);
        let at = |days: f64| retrievability(&state, NOW + (days * DAY_MS) as i64);
        assert!(at(0.0) > 0.99);
        assert!(at(1.0) > at(5.0) && at(5.0) > at(30.0));
        let due = retrievability(&state, state.due_ms);
        assert!((due - 0.9).abs() < 0.03, "{due}");
    }

    #[test]
    fn replay_gives_the_same_state_in_any_order() {
        let rows = [
            (NOW, 3),
            (NOW + 5 * DAY_MS as i64, 2),
            (NOW + 9 * DAY_MS as i64, 3),
        ];
        let forward = replay(&rows).unwrap();
        let mut shuffled = rows;
        shuffled.reverse();
        assert_eq!(replay(&shuffled), Some(forward));
        let mut stepped = None;
        for (t, g) in rows {
            stepped = Some(next(stepped, g, t));
        }
        assert_eq!(stepped, Some(forward));
        assert_eq!(replay(&[]), None);
        assert_eq!(replay(&[(NOW, 0), (NOW, 7)]), None);
    }

    #[test]
    fn states_read_back() {
        let state = next(None, 3, NOW);
        let back = state_of(&json_of(state)).unwrap();
        assert_eq!(back.reps, 1);
        assert!((back.stability - state.stability).abs() < 1e-3);
        assert!((back.stability_fast - state.stability_fast).abs() < 1e-3);
        // Kept before FSRS-7: no fast trace, so the word starts again.
        assert_eq!(state_of(&json!({"s": 3.0, "d": 5.0, "last": NOW})), None);
        assert_eq!(
            state_of(&json!({"s": 0.0, "sf": 1.0, "d": 5.0, "last": NOW})),
            None
        );
    }

    #[test]
    fn chances_make_an_expected_share() {
        let line = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let lines = vec![line(&["a", "b", "c", "d"])];
        let known: HashSet<&str> = ["a", "b"].into_iter().collect();
        let chance: HashMap<&str, f64> = [("a", 0.9), ("c", 0.4)].into_iter().collect();
        let answer = coverage_with(&lines, &known, &HashSet::new(), &chance, 5);
        // a 0.9, b known 1, c 0.4, d nothing.
        assert!((answer["known"].as_f64().unwrap() - 2.3 / 4.0).abs() < 1e-9);
    }

    #[test]
    fn pace_of_a_video() {
        let line = |n: usize| (0..n).map(|i| format!("w{i}")).collect::<Vec<_>>();
        let lines = vec![line(10), line(10), line(10), line(10)];
        // Two minutes, two lines each; 10 words in 20 s.
        let spans = vec![
            Some((0, 20_000)),
            Some((25_000, 45_000)),
            Some((60_000, 80_000)),
            Some((85_000, 105_000)),
        ];
        let easy = |w: &str| if w == "w0" { 0.0 } else { 1.0 };
        let p = pace(&lines, &spans, &easy);
        assert!((p["rate"].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(p["crowded"], 0.0);
        let hard = |w: &str| if w.len() == 2 && w < "w5" { 0.0 } else { 1.0 };
        let p = pace(&lines, &spans, &hard);
        assert_eq!(p["crowded"], 1.0);
        // 5 new words a line, 20 over 80 s of speech.
        assert!((p["newPerMinute"].as_f64().unwrap() - 15.0).abs() < 1e-6);
        assert_eq!(p["hardest"]["at"], 0);
    }

    #[test]
    fn coverage_of_lines() {
        let line = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let lines = vec![
            line(&["我", "喜欢", "学习"]),
            line(&["我", "喜欢", "吃饭"]),
            line(&["学习", "学习"]),
        ];
        let known: HashSet<&str> = ["我", "喜欢"].into_iter().collect();
        let answer = coverage(&lines, &known, &HashSet::new(), 5);
        assert_eq!(answer["said"], 8);
        assert_eq!(answer["known"], 0.5);
        // 吃饭 guessed from known characters: half of its one saying.
        let half: HashSet<&str> = ["吃饭"].into_iter().collect();
        assert_eq!(coverage(&lines, &known, &half, 5)["known"], 4.5 / 8.0);
        assert_eq!(answer["words"], 4);
        assert_eq!(answer["unknownWords"], 2);
        assert_eq!(answer["often"][0], json!(["学习", 3]));
        assert_eq!(answer["oneNew"], json!([0, 1]));
    }
}
