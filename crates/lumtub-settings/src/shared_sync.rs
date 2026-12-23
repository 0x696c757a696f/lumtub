//! The library and the settings in a sync folder: followed channels and
//! their groups, favorites, 稍后观看 and the learner's own playlists, and
//! the settings every device shares.
//!
//! The app keeps plain lists, not the times things were added or taken
//! out, so each device stamps them itself: it sends what it has now with
//! the document it last took in (`{base, current, now}`), and what is new
//! since then is stamped `now`, what is gone is removed at `now`. The
//! stamped documents then merge like the learning stores (a CRDT):
//!
//! - a set (`channels`, `favorites`, `watchLater`, `playlists`, `groups`)
//!   holds entries by id with the time each was added, and the times ids
//!   were removed; an entry stays when it was added after its removal;
//! - a playlist merges its name (the later rename wins) and its items (a
//!   set of their own);
//! - `prefs` is one value per setting, the one changed last wins.
//!
//! Merging is linear in the size of both documents.

use serde_json::{Map, Value, json};
use std::collections::HashMap;

use crate::learning_sync::Merged;

/// Removal times kept per set, newest first.
const MAX_REMOVED: usize = 20_000;

/// The sets of the library, by the name the app uses.
const SETS: [&str; 5] = ["channels", "favorites", "watchLater", "playlists", "groups"];

fn int(value: Option<&Value>) -> i64 {
    value.and_then(Value::as_i64).unwrap_or(0)
}

fn canonical(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn entries<'a>(set: &'a Value, name: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    set.get(name)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}

/// The newest [MAX_REMOVED] removal times, by id.
fn trimmed(removed: HashMap<String, i64>) -> Map<String, Value> {
    let mut rows = removed.into_iter().collect::<Vec<_>>();
    rows.sort_unstable_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    rows.truncate(MAX_REMOVED);
    rows.into_iter().map(|(k, t)| (k, Value::from(t))).collect()
}

/// Two versions of one playlist: kept since the earlier add, named by the
/// later rename, with both sides' items.
fn playlist(x: &Value, y: &Value) -> Value {
    let (named, name) = [x, y]
        .into_iter()
        .map(|p| {
            (
                int(p.get("named")),
                p.get("name").cloned().unwrap_or(Value::Null),
            )
        })
        .max_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| canonical(&a.1).cmp(&canonical(&b.1)))
        })
        .unwrap_or((0, Value::Null));
    let null = Value::Null;
    let items = set(
        x.get("items").unwrap_or(&null),
        y.get("items").unwrap_or(&null),
        false,
    );
    json!({
        "at": int(x.get("at")).max(int(y.get("at"))),
        "name": name,
        "named": named,
        "items": items,
    })
}

/// Merges two sets. [lists] marks the playlists, whose entries merge
/// rather than one replacing the other.
fn set(a: &Value, b: &Value, lists: bool) -> Value {
    let mut removed = HashMap::<String, i64>::new();
    for side in [a, b] {
        for (id, at) in entries(side, "removed") {
            if let Some(at) = at.as_i64() {
                let slot = removed.entry(id.clone()).or_insert(at);
                *slot = (*slot).max(at);
            }
        }
    }
    let mut items = HashMap::<String, Value>::new();
    for side in [a, b] {
        for (id, entry) in entries(side, "items") {
            if !entry.is_object() {
                continue;
            }
            let next = match items.get(id) {
                None => entry.clone(),
                Some(kept) if lists => playlist(kept, entry),
                Some(kept) => {
                    let (x, y) = (int(kept.get("at")), int(entry.get("at")));
                    if y > x || (y == x && canonical(entry) > canonical(kept)) {
                        entry.clone()
                    } else {
                        continue;
                    }
                }
            };
            items.insert(id.clone(), next);
        }
    }
    // An entry added again after it was removed stays; removed at the
    // same moment, it is gone.
    items.retain(|id, entry| removed.get(id).is_none_or(|&r| int(entry.get("at")) > r));
    let mut ids = items.into_iter().collect::<Vec<_>>();
    ids.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    json!({
        "items": ids.into_iter().collect::<Map<_, _>>(),
        "removed": trimmed(removed),
    })
}

/// The ids alive in [set], with the time each was added.
fn alive(set: &Value) -> HashMap<&str, &Value> {
    entries(set, "items")
        .map(|(k, v)| (k.as_str(), v))
        .collect()
}

/// [current] (`[{id, ...}]`, or for groups `[{name, channels}]`) stamped
/// against [base]: what [base] has keeps its time, what is new is added
/// at [now], what is gone is removed at [now].
fn stamp_set(base: &Value, current: &[Value], now: i64, kind: &str) -> Value {
    let was = alive(base);
    let mut removed = entries(base, "removed")
        .filter_map(|(id, at)| Some((id.clone(), at.as_i64()?)))
        .collect::<HashMap<_, _>>();
    let mut items = Map::new();
    for value in current {
        let id = match kind {
            "groups" => value.get("name"),
            _ => value.get("id"),
        };
        let Some(id) = id.and_then(Value::as_str).filter(|id| !id.is_empty()) else {
            continue;
        };
        if items.contains_key(id) {
            continue;
        }
        // Added here after a removal elsewhere: later than that removal,
        // even on a clock that runs behind.
        let fresh = now.max(removed.get(id).map_or(0, |r| r + 1));
        let before = was.get(id).copied();
        let entry = match kind {
            "playlists" => {
                let name = value.get("name").cloned().unwrap_or(Value::Null);
                let null = Value::Null;
                let base_items = before.and_then(|b| b.get("items")).unwrap_or(&null);
                let list = value
                    .get("items")
                    .and_then(Value::as_array)
                    .map_or(&[][..], Vec::as_slice);
                let named = match before {
                    Some(b) if b.get("name") == Some(&name) => int(b.get("named")),
                    _ => now,
                };
                json!({
                    "at": before.map_or(fresh, |b| int(b.get("at"))),
                    "name": name,
                    "named": named,
                    "items": stamp_set(base_items, list, now, "items"),
                })
            }
            "groups" => {
                let channels = value.get("channels").cloned().unwrap_or(json!([]));
                let at = match before {
                    Some(b) if b.get("v") == Some(&channels) => int(b.get("at")),
                    _ => fresh,
                };
                json!({ "at": at, "v": channels })
            }
            _ => json!({
                "at": before.map_or(fresh, |b| int(b.get("at"))),
                "v": value,
            }),
        };
        items.insert(id.to_string(), entry);
    }
    for (id, entry) in &was {
        if !items.contains_key(*id) {
            let at = now.max(int(entry.get("at")) + 1);
            let slot = removed.entry((*id).to_string()).or_insert(at);
            *slot = (*slot).max(at);
        }
    }
    json!({ "items": items, "removed": trimmed(removed) })
}

/// A library document as the app sends it, stamped; one already stamped
/// is kept as it is.
fn prepared_library(value: &Value) -> Value {
    let Some(current) = value.get("current") else {
        return value.clone();
    };
    let null = Value::Null;
    let base = value.get("base").unwrap_or(&null);
    let now = int(value.get("now"));
    let mut doc = Map::new();
    doc.insert("version".into(), Value::from(1));
    for name in SETS {
        let list = current
            .get(name)
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        doc.insert(
            name.into(),
            stamp_set(base.get(name).unwrap_or(&null), list, now, name),
        );
    }
    Value::Object(doc)
}

/// The ids whose entry differs between [before] and [after], as
/// `set:id`, nested playlist items included.
fn differences(before: &Value, after: &Value, prefix: &str, out: &mut Vec<String>) {
    let (x, y) = (alive(before), alive(after));
    for (id, entry) in &y {
        match x.get(id) {
            Some(old) if old == entry => {}
            Some(old) if prefix == "playlists" => {
                let null = Value::Null;
                if old.get("name") != entry.get("name") {
                    out.push(format!("{prefix}:{id}"));
                }
                differences(
                    old.get("items").unwrap_or(&null),
                    entry.get("items").unwrap_or(&null),
                    &format!("playlists:{id}"),
                    out,
                );
            }
            _ => out.push(format!("{prefix}:{id}")),
        }
    }
    out.extend(
        x.keys()
            .filter(|id| !y.contains_key(*id))
            .map(|id| format!("{prefix}:{id}")),
    );
}

pub fn library(a: &Value, b: &Value) -> Merged {
    let (a, b) = (prepared_library(a), prepared_library(b));
    let null = Value::Null;
    let mut doc = Map::new();
    doc.insert("version".into(), Value::from(1));
    let mut changed = Vec::new();
    for name in SETS {
        let (x, y) = (a.get(name).unwrap_or(&null), b.get(name).unwrap_or(&null));
        let merged = set(x, y, name == "playlists");
        differences(x, &merged, name, &mut changed);
        doc.insert(name.into(), merged);
    }
    changed.sort_unstable();
    Merged {
        doc: Value::Object(doc),
        changed,
    }
}

/// A settings document as the app sends it (`{base, current, now}`,
/// [current] a flat map of setting to value), stamped. With `joining`, the
/// device is new here: [prefs] leaves it only what the others lack.
fn prepared_prefs(value: &Value) -> Value {
    let Some(current) = value.get("current").and_then(Value::as_object) else {
        return value.clone();
    };
    let now = int(value.get("now"));
    let null = Value::Null;
    let was = value
        .get("base")
        .and_then(|b| b.get("values"))
        .and_then(Value::as_object);
    let mut values = was.cloned().unwrap_or_default();
    for (key, v) in current {
        let same = was
            .and_then(|w| w.get(key))
            .is_some_and(|old| old.get("v") == Some(v));
        if !same {
            values.insert(key.clone(), json!({ "at": now, "v": v }));
        }
    }
    // A setting the app no longer writes is back to its default.
    for (key, old) in was.into_iter().flatten() {
        if !current.contains_key(key) && old.get("v").unwrap_or(&null) != &null {
            values.insert(key.clone(), json!({ "at": now, "v": null }));
        }
    }
    json!({ "values": values })
}

pub fn prefs(a: &Value, b: &Value) -> Merged {
    let joining = a["joining"] == true;
    let (a, b) = (prepared_prefs(a), prepared_prefs(b));
    let mut values = Map::new();
    let mut changed = Vec::new();
    for side in [&b, &a] {
        for (key, entry) in side
            .get("values")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if !entry.is_object() {
                continue;
            }
            let wins = match values.get(key) {
                None => true,
                Some(_) if joining => false,
                Some(kept) => {
                    let (x, y) = (int(kept.get("at")), int(entry.get("at")));
                    y > x || (y == x && canonical(entry) > canonical(kept))
                }
            };
            if wins {
                values.insert(key.clone(), entry.clone());
            }
        }
    }
    let ours = a.get("values").and_then(Value::as_object);
    for (key, entry) in &values {
        if ours.and_then(|o| o.get(key)).map(|o| o.get("v")) != Some(entry.get("v")) {
            changed.push(key.clone());
        }
    }
    let mut rows = values.into_iter().collect::<Vec<_>>();
    rows.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    changed.sort_unstable();
    Merged {
        doc: json!({ "values": rows.into_iter().collect::<Map<_, _>>() }),
        changed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(id: &str) -> Value {
        json!({ "id": id, "title": format!("video {id}") })
    }

    fn library_of(base: &Value, current: Value, now: i64) -> Value {
        library(
            &json!({ "base": base, "current": current, "now": now }),
            &Value::Null,
        )
        .doc
    }

    fn ids(doc: &Value, set: &str) -> Vec<String> {
        let mut ids = alive(&doc[set])
            .keys()
            .map(|k| (*k).to_string())
            .collect::<Vec<_>>();
        ids.sort();
        ids
    }

    fn agrees(a: &Value, b: &Value) -> Value {
        let ab = library(a, b).doc;
        assert_eq!(library(b, a).doc, ab, "both orders agree");
        assert_eq!(library(&ab, b).doc, ab, "merging again changes nothing");
        ab
    }

    #[test]
    fn a_removal_on_one_device_reaches_the_other() {
        let start = library_of(
            &Value::Null,
            json!({ "favorites": [video("a"), video("b")] }),
            100,
        );
        // The phone takes "a" out and adds "c"; the PC adds "d".
        let phone = library_of(
            &start,
            json!({ "favorites": [video("b"), video("c")] }),
            200,
        );
        let pc = library_of(
            &start,
            json!({ "favorites": [video("a"), video("b"), video("d")] }),
            150,
        );
        let both = agrees(&phone, &pc);
        assert_eq!(ids(&both, "favorites"), ["b", "c", "d"]);
        // The PC takes it in and has nothing new: the same document.
        let again = library_of(
            &both,
            json!({ "favorites": [video("b"), video("c"), video("d")] }),
            300,
        );
        assert_eq!(again, both);
    }

    #[test]
    fn added_again_after_a_removal_stays() {
        let start = library_of(&Value::Null, json!({ "channels": [video("x")] }), 100);
        let gone = library_of(&start, json!({ "channels": [] }), 200);
        assert!(ids(&gone, "channels").is_empty());
        // A device whose clock runs behind follows it again.
        let back = library_of(&gone, json!({ "channels": [video("x")] }), 150);
        assert_eq!(ids(&back, "channels"), ["x"]);
        assert_eq!(ids(&agrees(&gone, &back), "channels"), ["x"]);
    }

    #[test]
    fn playlists_merge_names_and_items() {
        let list =
            |name: &str, items: Vec<Value>| json!({ "id": "p1", "name": name, "items": items });
        let start = library_of(
            &Value::Null,
            json!({ "playlists": [list("Music", vec![video("a")])] }),
            100,
        );
        let renamed = library_of(
            &start,
            json!({ "playlists": [list("Songs", vec![video("a")])] }),
            200,
        );
        let grown = library_of(
            &start,
            json!({ "playlists": [list("Music", vec![video("a"), video("b")])] }),
            300,
        );
        let both = agrees(&renamed, &grown);
        let p = &both["playlists"]["items"]["p1"];
        assert_eq!(p["name"], "Songs");
        assert_eq!(ids(&json!({ "x": p["items"] }), "x"), ["a", "b"]);
        let changed = library(&renamed, &grown).changed;
        assert_eq!(changed, ["playlists:p1:b"]);
    }

    #[test]
    fn groups_take_the_later_change() {
        let group =
            |channels: Vec<&str>| json!({ "groups": [{ "name": "News", "channels": channels }] });
        let start = library_of(&Value::Null, group(vec!["a"]), 100);
        let x = library_of(&start, group(vec!["a", "b"]), 200);
        let y = library_of(&start, group(vec!["c"]), 300);
        assert_eq!(agrees(&x, &y)["groups"]["items"]["News"]["v"], json!(["c"]));
    }

    #[test]
    fn settings_take_the_later_change_per_setting() {
        let prefs_of = |base: &Value, current: Value, now: i64| {
            prefs(
                &json!({ "base": base, "current": current, "now": now }),
                &Value::Null,
            )
            .doc
        };
        let start = prefs_of(&Value::Null, json!({ "a": 1, "b": 1 }), 100);
        let x = prefs_of(&start, json!({ "a": 2, "b": 1 }), 200);
        let y = prefs_of(&start, json!({ "a": 1, "b": 3 }), 300);
        let both = prefs(&x, &y);
        assert_eq!(both.doc["values"]["a"]["v"], 2);
        assert_eq!(both.doc["values"]["b"]["v"], 3);
        assert_eq!(both.changed, ["b"]);
        assert_eq!(prefs(&y, &x).doc, both.doc);
        assert_eq!(prefs(&both.doc, &x).doc, both.doc);
        // Nothing changed here: the stamps stay.
        assert_eq!(
            prefs_of(&both.doc, json!({ "a": 2, "b": 3 }), 900),
            both.doc
        );
        // A device new to the folder takes what is there, whatever the
        // clocks say, and adds what the folder lacks.
        let new = json!({ "joining": true, "now": 800, "current": { "a": 9, "c": 9 } });
        let joined = prefs(&new, &both.doc);
        assert_eq!(joined.doc["values"]["a"], both.doc["values"]["a"]);
        assert_eq!(joined.doc["values"]["c"], json!({ "at": 800, "v": 9 }));
        assert_eq!(joined.changed, ["a", "b"]);
        assert_eq!(prefs(&new, &Value::Null).doc["values"]["a"]["at"], 800);
        // A setting that went back to its default and left the file.
        let cleared = prefs_of(&both.doc, json!({ "a": 2 }), 900);
        assert_eq!(cleared["values"]["b"], json!({ "at": 900, "v": null }));
    }

    #[test]
    fn odd_input_does_not_panic() {
        for v in [
            json!(null),
            json!([1]),
            json!({ "current": 3 }),
            json!({ "base": [], "current": { "favorites": [1, {"id": 2}] } }),
        ] {
            let _ = library(&v, &v);
            let _ = prefs(&v, &v);
        }
    }
}
