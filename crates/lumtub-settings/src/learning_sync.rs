//! Merging a learner's data from two devices, so a backup can be brought
//! in and a sync folder shared without either side losing anything.
//!
//! Every store merges the same way whichever side comes first, and merging
//! the result again changes nothing (each rule is a CRDT: a grow-only set,
//! a last-writer-wins register or a grow-only counter). So two devices can
//! merge in any order, any number of times, and end up with the same data.
//!
//! - `vocabulary`: words by key, the one edited last wins; a word removed
//!   after its last edit stays removed (tombstones in `removed`).
//! - `review`: each word's state by the time it was last reviewed; the
//!   review log is the union of both; days reviewed count per device.
//! - `known`: marks by key with the time they were made or taken back.
//! - `log`, `learner`: unions of events, deduplicated.
//! - `settings`, `study`: the newer value wins, per document or per video.
//!
//! Each merge is linear in the size of the two documents, plus a sort.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::c_char;

use lumtub_ffi::{give, text};

/// The most a document from outside may hold before it is refused.
pub(crate) const MAX_DOCUMENT: usize = 64 << 20;

/// Tombstones kept, newest first; one is a key and a time.
const MAX_TOMBSTONES: usize = 50_000;

/// Entries the import and export log keeps (learning_log.dart).
const LOG_KEEP: usize = 20;

/// Videos the study store keeps (study_flow.dart).
const STUDY_KEEP: usize = 300;

/// Learner-model events kept, newest first.
const LEARNER_KEEP: usize = 200_000;

/// What a merge gives: the merged document and the keys whose data
/// differs from the first side's, for the caller to recompute.
pub struct Merged {
    pub doc: Value,
    pub changed: Vec<String>,
}

/// The stores that merge, by the name the Dart side and the backup use.
pub const KINDS: [&str; 7] = [
    "vocabulary",
    "review",
    "known",
    "log",
    "learner",
    "settings",
    "study",
];

/// The stores a sync folder holds: the learning stores, the library and
/// the shared settings (shared_sync.rs). Backups carry the library and
/// settings their own way, so they stay out of [KINDS].
pub const SYNC_KINDS: [&str; 9] = [
    "vocabulary",
    "review",
    "known",
    "log",
    "learner",
    "settings",
    "study",
    "library",
    "prefs",
];

/// Merges [b] into [a] by the rules of [kind]; None for a kind not known.
pub fn merge(kind: &str, a: &Value, b: &Value) -> Option<Merged> {
    Some(match kind {
        "vocabulary" => vocabulary(a, b),
        "review" => review(a, b),
        "known" => known(a, b),
        "log" => log(a, b),
        "learner" => learner(a, b),
        "settings" => settings(a, b),
        "study" => study(a, b),
        "library" => crate::shared_sync::library(a, b),
        "prefs" => crate::shared_sync::prefs(a, b),
        _ => return None,
    })
}

/// The ISO 8601 UTC time of [millis] since 1970, as Dart writes
/// `toUtc().toIso8601String()`; [iso_ms] reads it back.
pub fn iso_of(millis: i64) -> String {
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

/// Milliseconds since 1970 of an ISO 8601 time such as Dart's
/// `toIso8601String` (`2026-11-28T21:13:57.123456Z`, or with an offset);
/// a time without a zone is taken as UTC. None when it does not parse.
pub fn iso_ms(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let number = |from: usize, len: usize| -> Option<i64> {
        let part = b.get(from..from + len)?;
        part.iter().try_fold(0i64, |n, &c| {
            c.is_ascii_digit().then(|| n * 10 + i64::from(c - b'0'))
        })
    };
    let year = number(0, 4)?;
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return None;
    }
    let month = number(5, 2)?;
    let day = number(8, 2)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hour, mut minute, mut second, mut millis) = (0, 0, 0, 0);
    let mut at = 10;
    if matches!(b.get(10), Some(b'T' | b' ')) {
        hour = number(11, 2)?;
        if b.get(13) != Some(&b':') {
            return None;
        }
        minute = number(14, 2)?;
        at = 16;
        if b.get(16) == Some(&b':') {
            second = number(17, 2)?;
            at = 19;
            if matches!(b.get(19), Some(b'.' | b',')) {
                let digits = b[20..].iter().take_while(|c| c.is_ascii_digit()).count();
                if digits == 0 {
                    return None;
                }
                let first = digits.min(3);
                millis = number(20, first)? * 10i64.pow(3 - first as u32);
                at = 20 + digits;
            }
        }
        if hour > 23 || minute > 59 || second > 60 {
            return None;
        }
    }
    let offset = match b.get(at) {
        None => 0,
        Some(b'Z' | b'z') if at + 1 == b.len() => 0,
        Some(&sign @ (b'+' | b'-')) => {
            let hours = number(at + 1, 2)?;
            let colon = usize::from(b.get(at + 3) == Some(&b':'));
            let minutes = number(at + 3 + colon, 2)?;
            if at + 5 + colon != b.len() {
                return None;
            }
            let total = (hours * 60 + minutes) * 60_000;
            if sign == b'+' { total } else { -total }
        }
        _ => return None,
    };
    // Days from civil, Howard Hinnant's algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis - offset)
}

/// A time a document holds: epoch milliseconds or ISO text.
fn time_of(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => iso_ms(s),
        _ => None,
    }
}

fn object<'a>(value: &'a Value, name: &str) -> Option<&'a Map<String, Value>> {
    value.get(name)?.as_object()
}

fn array<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Key to time, the later of both sides per key.
fn times(a: &Value, b: &Value, name: &str) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for side in [a, b] {
        for (key, at) in object(side, name).into_iter().flatten() {
            if let Some(at) = time_of(Some(at)) {
                let slot = out.entry(key.clone()).or_insert(at);
                *slot = (*slot).max(at);
            }
        }
    }
    out
}

/// [map] as an object, newest first and at most [keep] keys, sorted by key
/// for equal times so both sides write the same document.
fn newest(map: HashMap<String, i64>, keep: usize) -> Map<String, Value> {
    let mut rows = map.into_iter().collect::<Vec<_>>();
    rows.sort_unstable_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    rows.truncate(keep);
    rows.into_iter().map(|(k, t)| (k, Value::from(t))).collect()
}

/// The key a vocabulary entry is kept under: its own `key` (sentence
/// cards), else `language:word` as vocabulary.dart forms it.
pub fn vocabulary_key(entry: &Value) -> Option<String> {
    if let Some(key) = entry
        .get("key")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
    {
        return Some(key.to_string());
    }
    let word = entry.get("word")?.as_str().filter(|w| !w.is_empty())?;
    let language = entry
        .get("language")
        .and_then(Value::as_str)
        .filter(|l| !l.is_empty())
        .unwrap_or("zh");
    Some(format!("{language}:{word}"))
}

/// When an entry was last changed: `edited`, else `added`.
fn edited(entry: &Value) -> i64 {
    time_of(entry.get("edited"))
        .or_else(|| time_of(entry.get("added")))
        .unwrap_or(0)
}

/// [value] as text, to order two values the same way on every device.
fn canonical(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Whether [x] is the later of two versions of one entry; equal times go
/// to the larger text, so both sides choose the same one.
fn later(x: (&Value, i64), y: (&Value, i64)) -> bool {
    x.1 > y.1 || (x.1 == y.1 && canonical(x.0) > canonical(y.0))
}

fn vocabulary(a: &Value, b: &Value) -> Merged {
    let removed = times(a, b, "removed");
    let mut words: HashMap<String, (&Value, i64)> = HashMap::new();
    let mut mine: HashMap<String, &Value> = HashMap::new();
    for (side, entries) in [(0, array(a, "words")), (1, array(b, "words"))] {
        for entry in entries {
            let Some(key) = vocabulary_key(entry) else {
                continue;
            };
            let at = edited(entry);
            if side == 0 {
                mine.insert(key.clone(), entry);
            }
            match words.get(&key) {
                Some(&old) if !later((entry, at), old) => {}
                _ => {
                    words.insert(key, (entry, at));
                }
            }
        }
    }
    let mut kept = words
        .into_iter()
        .filter(|(key, (_, at))| removed.get(key).is_none_or(|gone| at > gone))
        .map(|(key, (entry, _))| {
            let added = time_of(entry.get("added")).unwrap_or(0);
            (key, entry, added)
        })
        .collect::<Vec<_>>();
    // Newest saved first, as the book keeps them.
    kept.sort_unstable_by(|x, y| y.2.cmp(&x.2).then_with(|| x.0.cmp(&y.0)));
    let changed = kept
        .iter()
        .filter(|(key, entry, _)| mine.get(key) != Some(entry))
        .map(|(key, _, _)| key.clone())
        .chain(
            mine.keys()
                .filter(|key| {
                    removed
                        .get(*key)
                        .is_some_and(|gone| edited(mine[*key]) <= *gone)
                })
                .cloned(),
        )
        .collect();
    let mut doc = a.as_object().cloned().unwrap_or_default();
    doc.insert("version".into(), Value::from(2));
    doc.insert(
        "words".into(),
        Value::Array(kept.into_iter().map(|(_, e, _)| e.clone()).collect()),
    );
    doc.insert(
        "removed".into(),
        Value::Object(newest(removed, MAX_TOMBSTONES)),
    );
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

fn review(a: &Value, b: &Value) -> Merged {
    let state_at = |s: &Value| time_of(s.get("last")).unwrap_or(0);
    let reps = |s: &Value| s.get("reps").and_then(Value::as_i64).unwrap_or(0);
    let mut words = object(a, "words").cloned().unwrap_or_default();
    let mut changed = HashSet::new();
    for (key, theirs) in object(b, "words").into_iter().flatten() {
        let take = match words.get(key) {
            None => true,
            Some(ours) => {
                let (x, y) = (
                    (state_at(theirs), reps(theirs)),
                    (state_at(ours), reps(ours)),
                );
                x > y || (x == y && canonical(theirs) > canonical(ours))
            }
        };
        if take {
            words.insert(key.clone(), theirs.clone());
            changed.insert(key.clone());
        }
    }
    let mut doc = a.as_object().cloned().unwrap_or_default();
    doc.insert("words".into(), Value::Object(words));

    // Reviews per day and device: each device only adds to its own counts.
    let mut counts: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    for side in [a, b] {
        for (device, days) in object(side, "dayCounts").into_iter().flatten() {
            let row = counts.entry(device.clone()).or_default();
            for (day, n) in days.as_object().into_iter().flatten() {
                if let Some(n) = n.as_i64() {
                    let slot = row.entry(day.clone()).or_insert(n);
                    *slot = (*slot).max(n);
                }
            }
        }
    }
    doc.insert("dayCounts".into(), json!(counts));

    if a.get("revlog").is_some() || b.get("revlog").is_some() {
        let id = |r: &Value| {
            (
                r.get("k").and_then(Value::as_str).unwrap_or("").to_string(),
                time_of(r.get("t")).unwrap_or(0),
                r.get("g").and_then(Value::as_i64).unwrap_or(0),
                r.get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            )
        };
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        for row in array(a, "revlog") {
            if seen.insert(id(row)) {
                rows.push(row.clone());
            }
        }
        for row in array(b, "revlog") {
            let key = id(row);
            if seen.insert(key.clone()) {
                changed.insert(key.0);
                rows.push(row.clone());
            }
        }
        rows.sort_by_key(|r| {
            let (k, t, g, kind) = id(r);
            (t, k, g, kind)
        });
        doc.insert("revlog".into(), Value::Array(rows));
    }
    let mut changed = changed.into_iter().collect::<Vec<_>>();
    changed.sort_unstable();
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

fn known(a: &Value, b: &Value) -> Merged {
    let words = times(a, b, "words");
    let imported = times(a, b, "imported");
    let removed = times(a, b, "removed");
    let cleared = [a, b]
        .iter()
        .filter_map(|s| time_of(s.get("importedCleared")))
        .max()
        .unwrap_or(0);
    let gone = |key: &str| removed.get(key).copied().unwrap_or(i64::MIN);
    let words = words
        .into_iter()
        .filter(|(k, t)| *t > gone(k))
        .collect::<HashMap<_, _>>();
    let imported = imported
        .into_iter()
        .filter(|(k, t)| *t > gone(k) && *t > cleared)
        .collect::<HashMap<_, _>>();
    let had = |name: &str| -> HashSet<String> {
        object(a, name)
            .map(|m| m.keys().cloned().collect())
            .or_else(|| {
                // Version 1 kept plain lists.
                a.get(name)?.as_array().map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
            })
            .unwrap_or_default()
    };
    let (had_words, had_imported) = (had("words"), had("imported"));
    let mut changed = words
        .keys()
        .filter(|k| !had_words.contains(*k))
        .chain(imported.keys().filter(|k| !had_imported.contains(*k)))
        .chain(had_words.iter().filter(|k| !words.contains_key(*k)))
        .chain(had_imported.iter().filter(|k| !imported.contains_key(*k)))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    changed.sort_unstable();
    let mut doc = Map::new();
    doc.insert("version".into(), Value::from(2));
    doc.insert("words".into(), Value::Object(newest(words, usize::MAX)));
    doc.insert(
        "imported".into(),
        Value::Object(newest(imported, usize::MAX)),
    );
    doc.insert(
        "removed".into(),
        Value::Object(newest(removed, MAX_TOMBSTONES)),
    );
    if cleared > 0 {
        doc.insert("importedCleared".into(), Value::from(cleared));
    }
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

/// The union of two lists of events, each once by [id], sorted by time
/// (newest first when [newest_first]), at most [keep].
fn events<K: std::hash::Hash + Eq>(
    a: &[Value],
    b: &[Value],
    id: impl Fn(&Value) -> K,
    at: impl Fn(&Value) -> i64,
    newest_first: bool,
    keep: usize,
) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut rows = a
        .iter()
        .chain(b)
        .filter(|row| seen.insert(id(row)))
        .map(|row| (at(row), row.to_string(), row))
        .collect::<Vec<_>>();
    rows.sort_unstable_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.cmp(&y.1)));
    if newest_first {
        rows.reverse();
        rows.truncate(keep);
    } else if rows.len() > keep {
        rows.drain(..rows.len() - keep);
    }
    rows.into_iter().map(|(_, _, row)| row.clone()).collect()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn log(a: &Value, b: &Value) -> Merged {
    let rows = events(
        list(a),
        list(b),
        Value::to_string,
        |r| time_of(r.get("at")).unwrap_or(0),
        true,
        LOG_KEEP,
    );
    let mine = list(a).iter().map(Value::to_string).collect::<HashSet<_>>();
    let changed = rows
        .iter()
        .map(Value::to_string)
        .filter(|row| !mine.contains(row))
        .collect();
    Merged {
        doc: Value::Array(rows),
        changed,
    }
}

fn learner(a: &Value, b: &Value) -> Merged {
    let id = |r: &Value| {
        let text = |name| {
            r.get(name)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        (
            text("k"),
            time_of(r.get("t")).unwrap_or(0),
            text("kind"),
            text("skill"),
        )
    };
    let mine = array(a, "events").iter().map(id).collect::<HashSet<_>>();
    let mut changed = array(b, "events")
        .iter()
        .map(id)
        .filter(|e| !mine.contains(e))
        .map(|e| e.0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    changed.sort_unstable();
    let rows = events(
        array(a, "events"),
        array(b, "events"),
        id,
        |r| time_of(r.get("t")).unwrap_or(0),
        false,
        LEARNER_KEEP,
    );
    let mut doc = a.as_object().cloned().unwrap_or_default();
    doc.insert("events".into(), Value::Array(rows));
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

fn settings(a: &Value, b: &Value) -> Merged {
    let at = |v: &Value| time_of(v.get("changed")).unwrap_or(0);
    let take = b.is_object() && later((b, at(b)), (a, at(a)));
    Merged {
        doc: if take { b.clone() } else { a.clone() },
        changed: if take {
            vec!["settings".into()]
        } else {
            Vec::new()
        },
    }
}

fn study(a: &Value, b: &Value) -> Merged {
    let at = |v: &Value| time_of(v.get("at")).unwrap_or(0);
    let mut videos: HashMap<String, (&Value, i64)> = HashMap::new();
    for side in [a, b] {
        for (id, video) in object(side, "videos").into_iter().flatten() {
            let t = at(video);
            match videos.get(id) {
                Some(&old) if !later((video, t), old) => {}
                _ => {
                    videos.insert(id.clone(), (video, t));
                }
            }
        }
    }
    let forgotten = times(a, b, "forgotten");
    let mine = object(a, "videos");
    let mut rows = videos
        .into_iter()
        .filter(|(id, (_, t))| forgotten.get(id).is_none_or(|gone| t > gone))
        .collect::<Vec<_>>();
    rows.sort_unstable_by(|x, y| y.1.1.cmp(&x.1.1).then_with(|| x.0.cmp(&y.0)));
    rows.truncate(STUDY_KEEP);
    let changed = rows
        .iter()
        .filter(|(id, (video, _))| mine.and_then(|m| m.get(id)) != Some(*video))
        .map(|(id, _)| id.clone())
        .chain(
            mine.into_iter()
                .flatten()
                .filter(|(id, video)| forgotten.get(*id).is_some_and(|gone| at(video) <= *gone))
                .map(|(id, _)| id.clone()),
        )
        .collect();
    let mut doc = a.as_object().cloned().unwrap_or_default();
    doc.insert(
        "videos".into(),
        Value::Object(
            rows.into_iter()
                .map(|(id, (v, _))| (id, v.clone()))
                .collect(),
        ),
    );
    if forgotten.is_empty() {
        doc.remove("forgotten");
    } else {
        doc.insert(
            "forgotten".into(),
            Value::Object(newest(forgotten, STUDY_KEEP)),
        );
    }
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

/// Merges `{kind, a, b}`: answers `{doc, changed}`, or `{error}`.
///
/// # Safety
/// [json] points at [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_learning_merge(json: *const u8, length: usize) -> *mut c_char {
    if length > MAX_DOCUMENT * 2 {
        return give(json!({ "error": "too big" }).to_string());
    }
    // SAFETY: the caller passes [length] readable bytes at [json].
    let request = unsafe { text(json, length) };
    let answer = match serde_json::from_str::<Value>(request) {
        Ok(request) => {
            let kind = request.get("kind").and_then(Value::as_str).unwrap_or("");
            let null = Value::Null;
            let side = |name| request.get(name).unwrap_or(&null);
            match merge(kind, side("a"), side("b")) {
                Some(m) => json!({ "doc": m.doc, "changed": m.changed }),
                None => json!({ "error": format!("no store called {kind}") }),
            }
        }
        Err(e) => json!({ "error": e.to_string() }),
    };
    give(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn twice_and_both_ways(kind: &str, a: &Value, b: &Value) -> Value {
        let ab = merge(kind, a, b).unwrap().doc;
        let ba = merge(kind, b, a).unwrap().doc;
        let again = merge(kind, &ab, b).unwrap().doc;
        assert_eq!(again, ab, "merging again changes nothing");
        assert_eq!(merge(kind, &ab, &ba).unwrap().doc, ab, "both orders agree");
        ab
    }

    #[test]
    fn reads_dart_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(
            iso_ms("2026-11-28T21:13:57.123456Z"),
            Some(1_795_900_437_123)
        );
        assert_eq!(
            iso_ms("2026-11-28T22:13:57.123+01:00"),
            Some(1_795_900_437_123)
        );
        assert_eq!(iso_ms("2026-11-28"), Some(1_795_824_000_000));
        assert_eq!(iso_ms("2026-02-30x"), None);
        assert_eq!(iso_ms("soon"), None);
        assert_eq!(iso_ms(""), None);
    }

    #[test]
    fn vocabulary_keeps_both_books_and_removals() {
        let a = json!({"version": 1, "words": [
            {"word": "猫", "language": "zh", "added": "2026-11-01T10:00:00.000Z"},
            {"word": "狗", "language": "zh", "added": "2026-11-01T09:00:00.000Z",
             "meaning": "old"}
        ]});
        let b = json!({"version": 2, "words": [
            {"word": "狗", "language": "zh", "added": "2026-11-01T09:00:00.000Z",
             "edited": "2026-11-02T09:00:00.000Z", "meaning": "dog"},
            {"word": "chat", "language": "fr", "added": "2026-11-03T09:00:00.000Z"}
        ], "removed": {"zh:猫": 1_793_530_000_000_i64}});
        let merged = twice_and_both_ways("vocabulary", &a, &b);
        let words = merged["words"].as_array().unwrap();
        let keys = words
            .iter()
            .map(|w| vocabulary_key(w).unwrap())
            .collect::<Vec<_>>();
        // 猫 was saved 2026-11-01 10:00 (1793527200000) and removed later.
        assert_eq!(keys, ["fr:chat", "zh:狗"]);
        assert_eq!(words[1]["meaning"], "dog");
        let changed = merge("vocabulary", &a, &b).unwrap().changed;
        assert!(changed.contains(&"zh:猫".to_string()));
        assert!(changed.contains(&"fr:chat".to_string()));
    }

    #[test]
    fn a_word_saved_again_after_removal_comes_back() {
        let a = json!({"words": [], "removed": {"en:run": 1000}});
        let b = json!({"words": [{"word": "run", "language": "en", "added": 2000}]});
        let merged = twice_and_both_ways("vocabulary", &a, &b);
        assert_eq!(merged["words"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn sentence_cards_merge_by_their_key() {
        let card = |edited: i64, off: bool| {
            json!({"key": "ja:s:0123456789abcdef", "kind": "sentence", "word": "いいね",
                   "language": "ja", "added": 1, "edited": edited, "reviewOff": off})
        };
        let merged = twice_and_both_ways(
            "vocabulary",
            &json!({"words": [card(5, false)]}),
            &json!({"words": [card(9, true)]}),
        );
        assert_eq!(merged["words"][0]["reviewOff"], true);
    }

    #[test]
    fn review_takes_the_latest_state_and_counts_each_device() {
        let a = json!({"words": {
            "zh:猫": {"s": 1.0, "last": "2026-11-01T00:00:00.000Z", "reps": 1},
            "zh:狗": {"s": 9.0, "last": "2026-11-05T00:00:00.000Z", "reps": 4}
        }, "dayCounts": {"pc": {"2026-11-01": 3}}, "pace": 10.0});
        let b = json!({"words": {
            "zh:猫": {"s": 4.0, "last": "2026-11-03T00:00:00.000Z", "reps": 2},
            "zh:狗": {"s": 2.0, "last": "2026-11-02T00:00:00.000Z", "reps": 2}
        }, "dayCounts": {"pc": {"2026-11-01": 2}, "phone": {"2026-11-01": 5}}, "pace": 30.0});
        let merged = twice_and_both_ways("review", &a, &b);
        assert_eq!(merged["words"]["zh:猫"]["s"], 4.0);
        assert_eq!(merged["words"]["zh:狗"]["s"], 9.0);
        assert_eq!(
            merged["dayCounts"],
            json!({"pc": {"2026-11-01": 3}, "phone": {"2026-11-01": 5}})
        );
        assert_eq!(
            merge("review", &a, &b).unwrap().doc["pace"],
            10.0,
            "pace stays this device's"
        );
        assert_eq!(merge("review", &a, &b).unwrap().changed, ["zh:猫"]);
    }

    #[test]
    fn review_log_is_the_union() {
        let row = |k: &str, t: i64| json!({"k": k, "t": t, "g": 3, "v": "fsrs7", "type": "review"});
        let a = json!({"words": {}, "revlog": [row("a", 1), row("b", 3)]});
        let b = json!({"words": {}, "revlog": [row("b", 3), row("c", 2)]});
        let merged = twice_and_both_ways("review", &a, &b);
        let ts = merged["revlog"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["t"].as_i64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(ts, [1, 2, 3]);
        assert_eq!(merge("review", &a, &b).unwrap().changed, ["c"]);
    }

    #[test]
    fn known_words_unmarked_stay_unmarked() {
        let a = json!({"version": 1, "words": ["en:cat", "en:dog"], "imported": ["en:sun"]});
        let b = json!({"version": 2, "words": {"en:cat": 10, "en:owl": 20},
                       "removed": {"en:cat": 30}, "imported": {"en:moon": 5},
                       "importedCleared": 8});
        let merged = twice_and_both_ways("known", &a, &b);
        assert_eq!(merged["words"], json!({"en:owl": 20}));
        // Version 1 lists carry no times, so they count as made at 0.
        assert_eq!(merged["imported"], json!({}));
        let c = json!({"words": {"en:cat": 40}});
        let back = twice_and_both_ways("known", &merged, &c);
        assert_eq!(
            back["words"]["en:cat"], 40,
            "marked again after it was taken back"
        );
    }

    #[test]
    fn logs_and_learner_events_are_unions() {
        let e = |t: i64| json!({"kind": "csv", "count": 1, "at": t});
        let merged = twice_and_both_ways("log", &json!([e(3), e(1)]), &json!([e(2), e(3)]));
        assert_eq!(merged, json!([e(3), e(2), e(1)]));
        let l = |t: i64| json!({"k": "en:cat", "t": t, "kind": "lookup", "skill": "read"});
        let merged = twice_and_both_ways(
            "learner",
            &json!({"events": [l(1)]}),
            &json!({"events": [l(2), l(1)]}),
        );
        assert_eq!(merged["events"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn settings_and_study_take_the_newer() {
        let merged = twice_and_both_ways(
            "settings",
            &json!({"changed": 1, "pinyin": true}),
            &json!({"changed": 2, "pinyin": false}),
        );
        assert_eq!(merged["pinyin"], false);
        let v = |at: &str, step: i64| json!({"unitStart": 0, "step": step, "at": at});
        let merged = twice_and_both_ways(
            "study",
            &json!({"unitSeconds": 120, "videos": {"x": v("2026-11-01T00:00:00Z", 1)}}),
            &json!({"unitSeconds": 180, "videos": {"x": v("2026-11-02T00:00:00Z", 2),
                                                   "y": v("2026-11-01T00:00:00Z", 0)}}),
        );
        assert_eq!(merged["videos"]["x"]["step"], 2);
        assert_eq!(merged["videos"].as_object().unwrap().len(), 2);
        let gone = json!({"videos": {}, "forgotten": {"y": 1_793_600_000_000_i64}});
        assert_eq!(merge("study", &merged, &gone).unwrap().changed, ["y"]);
        let merged = twice_and_both_ways("study", &merged, &gone);
        assert_eq!(
            merged["videos"].as_object().unwrap().len(),
            1,
            "a forgotten video stays out"
        );
    }

    #[test]
    fn rubbish_merges_into_nothing_lost() {
        for kind in SYNC_KINDS {
            let a = json!({"words": "x", "removed": [1], "videos": 3, "events": {}});
            let b = json!([null, 1, "a"]);
            let _ = merge(kind, &a, &b).unwrap();
            let _ = merge(kind, &Value::Null, &Value::Null).unwrap();
        }
    }
}
