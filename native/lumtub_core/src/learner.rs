//! What the learner's own signs say about each word: lookups, 认识 /
//! 不认识 and test answers, replayed into a shift of the word's chance of
//! being known, reading and listening apart.
//!
//! `learner.json` keeps the signs as `{k, t, kind, skill}` rows. Replaying
//! them sorts them by time, keeps the newest `keep` and moves each word's
//! (read, listen) shift by the sign's log odds, within ±`maxShift`. The
//! table of log odds lives here only; Dart asks for it.

use std::collections::HashMap;
use std::os::raw::c_char;

use serde::Serialize;
use serde_json::Value;

use crate::taste::{give_json, text};

/// Most rows kept in one call, whatever the caller's `keep`.
const MOST_EVENTS: usize = 1_000_000;
/// Longest key kept, in UTF-16 units as Dart counts them.
const LONGEST_KEY: usize = 200;

/// Signs and how far each moves a word's chance of being known, in log odds.
const LOGITS: &[(&str, f64)] = &[
    ("lookup", -0.15),
    ("unknown", -1.0),
    ("known", 1.0),
    ("testYes", 1.2),
    ("testNo", -1.2),
];

fn logit_of(kind: &str) -> Option<f64> {
    LOGITS.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v)
}

/// One valid sign: its key, time (ms since the epoch), kind and skill
/// (`read`, `listen` or `both`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    pub k: String,
    pub t: i64,
    pub kind: String,
    pub skill: String,
}

impl Event {
    /// The event a row says, or none when it is not a valid one.
    fn parse(row: &Value) -> Option<Event> {
        let k = row.get("k")?.as_str()?;
        let t = row.get("t")?.as_i64()?;
        let kind = row.get("kind")?.as_str()?;
        logit_of(kind)?;
        if k.is_empty() || k.encode_utf16().count() > LONGEST_KEY {
            return None;
        }
        let skill = row
            .get("skill")
            .and_then(Value::as_str)
            .filter(|s| matches!(*s, "read" | "listen"))
            .unwrap_or("both");
        Some(Event {
            k: k.to_string(),
            t,
            kind: kind.to_string(),
            skill: skill.to_string(),
        })
    }
}

/// The result of a replay.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Replay {
    pub events: Vec<Event>,
    pub shift: HashMap<String, [f64; 2]>,
    #[serde(rename = "lastLookup")]
    pub last_lookup: HashMap<String, i64>,
}

/// Replays [rows]: drops the invalid, sorts by time (equal times keep
/// their order), keeps the newest [keep], and sums the shifts within
/// ±[max_shift].
pub fn replay(rows: &[Value], keep: usize, max_shift: f64) -> Replay {
    let mut events: Vec<Event> = rows.iter().filter_map(Event::parse).collect();
    events.sort_by_key(|e| e.t);
    if events.len() > keep {
        events.drain(..events.len() - keep);
    }
    let mut shift: HashMap<String, [f64; 2]> = HashMap::new();
    let mut last_lookup = HashMap::new();
    for e in &events {
        let logit = logit_of(&e.kind).unwrap_or(0.0);
        let now = shift.entry(e.k.clone()).or_insert([0.0, 0.0]);
        for (i, skill) in ["read", "listen"].into_iter().enumerate() {
            if e.skill == "both" || e.skill == skill {
                now[i] = (now[i] + logit).clamp(-max_shift, max_shift);
            }
        }
        if e.kind == "lookup" {
            last_lookup.insert(e.k.clone(), e.t);
        }
    }
    Replay {
        events,
        shift,
        last_lookup,
    }
}

/// Replays the learner's signs, [json] being `{events: [{k, t, kind,
/// skill}, …], keep, maxShift}`. Answers `{events, shift: {key: [read,
/// listen]}, lastLookup: {key: ms}, logits: {kind: log odds}}`: the kept
/// valid rows in time order, each word's shifts, when each was last looked
/// up, and the table of log odds each kind of sign moves a word by.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_learner_shifts(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let input: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or(Value::Null);
    let rows = input
        .get("events")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let keep = input
        .get("keep")
        .and_then(Value::as_u64)
        .map_or(MOST_EVENTS, |k| (k as usize).min(MOST_EVENTS));
    let max_shift = input
        .get("maxShift")
        .and_then(Value::as_f64)
        .filter(|m| m.is_finite() && *m >= 0.0)
        .unwrap_or(4.0);
    let done = replay(rows, keep, max_shift);
    let logits: HashMap<&str, f64> = LOGITS.iter().copied().collect();
    give_json(&serde_json::json!({
        "events": done.events,
        "shift": done.shift,
        "lastLookup": done.last_lookup,
        "logits": logits,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(k: &str, t: i64, kind: &str, skill: &str) -> Value {
        json!({"k": k, "t": t, "kind": kind, "skill": skill})
    }

    #[test]
    fn signs_move_a_word_reading_and_listening_apart() {
        let done = replay(
            &[
                row("en:dog", 1, "known", "both"),
                row("en:dog", 2, "testNo", "read"),
            ],
            100,
            4.0,
        );
        let [read, listen] = done.shift["en:dog"];
        assert!((read + 0.2).abs() < 1e-9);
        assert!((listen - 1.0).abs() < 1e-9);
        assert!(!done.shift.contains_key("en:bird"));
    }

    #[test]
    fn shifts_stay_within_bounds() {
        let rows: Vec<Value> = (0..10)
            .map(|i| row("en:cat", i, "unknown", "both"))
            .collect();
        assert_eq!(replay(&rows, 100, 4.0).shift["en:cat"], [-4.0, -4.0]);
    }

    #[test]
    fn sorts_trims_and_drops_invalid_rows() {
        let rows = [
            row("a", 30, "known", "both"),
            row("b", 10, "lookup", "listen"),
            row("c", 20, "nonsense", "both"),
            json!({"k": "d", "t": "bad", "kind": "lookup"}),
            json!({"k": "", "t": 5, "kind": "lookup"}),
            json!({"k": "e", "t": 1.5, "kind": "lookup"}),
            json!({"k": "f", "t": 40, "kind": "testYes", "skill": "other"}),
            json!("junk"),
        ];
        let done = replay(&rows, 100, 4.0);
        let times: Vec<i64> = done.events.iter().map(|e| e.t).collect();
        assert_eq!(times, [10, 30, 40]);
        assert_eq!(done.events[2].skill, "both");
        assert_eq!(done.last_lookup["b"], 10);
        assert_eq!(done.shift["b"], [0.0, -0.15]);
        let kept = replay(&rows, 2, 4.0);
        let times: Vec<i64> = kept.events.iter().map(|e| e.t).collect();
        assert_eq!(times, [30, 40]);
        assert!(!kept.shift.contains_key("b"));
    }

    #[test]
    fn long_keys_are_dropped() {
        let rows = [
            row(&"x".repeat(201), 1, "known", "both"),
            row(&"y".repeat(200), 2, "known", "both"),
        ];
        assert_eq!(replay(&rows, 10, 4.0).events.len(), 1);
    }

    #[test]
    fn answers_through_the_c_interface() {
        let ask = json!({"events": [row("w", 1, "testYes", "read")], "keep": 10, "maxShift": 4.0})
            .to_string();
        // SAFETY: `ask` outlives the call, and the pointer and length describe it.
        let out = unsafe { lumtub_learner_shifts(ask.as_ptr(), ask.len()) };
        // SAFETY: The answer is a NUL-terminated string this library allocated with CString.
        let answer = unsafe { std::ffi::CString::from_raw(out) };
        let answer: Value = serde_json::from_str(answer.to_str().unwrap_or("")).unwrap_or_default();
        assert_eq!(answer["shift"]["w"], json!([1.2, 0.0]));
        assert_eq!(answer["lastLookup"], json!({}));
        assert_eq!(answer["logits"]["lookup"], json!(-0.15));
        assert_eq!(answer["events"].as_array().map(Vec::len), Some(1));
    }
}
