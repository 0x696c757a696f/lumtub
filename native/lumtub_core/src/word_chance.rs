//! The chance a learner knows a word, for many words in one call: from
//! what they marked, the review schedule's recall, or the word's level
//! against theirs, moved by their own signs (the learner model's shift).
//! See `Learning.chancesKnown` in lib/learning/learning.dart, which
//! gathers each word's facts and asks once for a line, a video or a list.

use serde_json::{Value, json};
use std::ffi::c_char;

use crate::review::{retrievability, state_of};
use crate::taste::{give_json, outside};

/// The most words one request may hold.
const MAX_WORDS: usize = 1_000_000;

/// Hearing a word is harder than reading it: the same knowledge gives a
/// lower chance when it has to be caught by ear.
pub const LISTENING_GAP: f64 = 0.5;

/// The chance a word is known, from its log odds.
pub fn chance_of(logit: f64) -> f64 {
    1.0 / (1.0 + (-logit).exp())
}

/// The log odds of a chance [p], kept off 0 and 1.
pub fn logit_of(p: f64) -> f64 {
    let q = if p.is_nan() {
        0.02
    } else {
        p.clamp(0.02, 0.98)
    };
    (q / (1.0 - q)).ln()
}

/// Where a word's chance starts before the learner's own signs: from what
/// they marked, the review schedule's chance of recall now, or the word's
/// level against theirs ([mine] and [word] on one scale).
pub fn prior_logit(marked: bool, recall: Option<f64>, mine: Option<i64>, word: Option<i64>) -> f64 {
    if marked {
        return 3.5;
    }
    if let Some(recall) = recall {
        return logit_of(recall);
    }
    if let (Some(mine), Some(word)) = (mine, word) {
        // Levels are small whole numbers; the difference is exact.
        #[allow(clippy::cast_precision_loss)]
        let apart = mine.saturating_sub(word) as f64;
        return (1.6 * apart + 1.0).clamp(-4.0, 4.0);
    }
    // A word no list has a level for: rare more often than not.
    -1.0
}

/// One word's facts: `[marked, review state or null, the learner's
/// level or null, the word's level or null, shift]`.
fn chance(word: &Value, now_ms: i64, listen: bool) -> f64 {
    let marked = word.get(0).and_then(Value::as_bool).unwrap_or(false);
    // A state that cannot be read has no recall left: as the review
    // scheduler answers for it.
    let recall = word
        .get(1)
        .filter(|s| !s.is_null())
        .map(|s| state_of(s).map_or(0.0, |s| retrievability(&s, now_ms)));
    let mine = word.get(2).and_then(Value::as_i64);
    let level = word.get(3).and_then(Value::as_i64);
    let shift = word
        .get(4)
        .and_then(Value::as_f64)
        .filter(|s| s.is_finite())
        .unwrap_or(0.0);
    let gap = if listen { LISTENING_GAP } else { 0.0 };
    chance_of(prior_logit(marked, recall, mine, level) - gap + shift)
}

/// The answer to `{now, listen, words: [facts, …]}` (now in ms since the
/// epoch): `{chances: [p, …]}` in the order of the words; `{}` for
/// anything else or more than [MAX_WORDS] words.
pub fn answer(request: &str) -> Value {
    let Ok(input) = serde_json::from_str::<Value>(request) else {
        return json!({});
    };
    let Some(words) = input.get("words").and_then(Value::as_array) else {
        return json!({});
    };
    if words.len() > MAX_WORDS {
        return json!({});
    }
    let now = input.get("now").and_then(Value::as_i64).unwrap_or(0);
    let listen = input
        .get("listen")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let chances: Vec<f64> = words.iter().map(|w| chance(w, now, listen)).collect();
    json!({ "chances": chances })
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_word_chances(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances_follow_marks_recall_and_levels() {
        let answer = answer(
            r#"{"now": 0, "listen": false, "words": [
                [true, null, null, null, 0],
                [false, null, 3, 1, 0],
                [false, null, 1, 3, 0],
                [false, null, null, null, 0],
                [false, {"s": "bad"}, null, null, 0],
                [false, null, null, null, 1.0]
            ]}"#,
        );
        let chances: Vec<f64> = answer["chances"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        assert_eq!(chances.len(), 6);
        assert!((chances[0] - chance_of(3.5)).abs() < 1e-12);
        assert!((chances[1] - chance_of(4.0)).abs() < 1e-12);
        assert!((chances[2] - chance_of(-2.2)).abs() < 1e-12);
        assert!((chances[3] - chance_of(-1.0)).abs() < 1e-12);
        assert!((chances[4] - chance_of(logit_of(0.0))).abs() < 1e-12);
        assert!((chances[5] - 0.5).abs() < 1e-12);
    }

    #[test]
    fn hearing_is_harder() {
        let read = answer(r#"{"now":0,"words":[[false,null,2,2,0]]}"#);
        let heard = answer(r#"{"now":0,"listen":true,"words":[[false,null,2,2,0]]}"#);
        assert!(heard["chances"][0].as_f64() < read["chances"][0].as_f64());
    }
}
