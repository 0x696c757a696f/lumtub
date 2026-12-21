//! What a backup's settings document adds to this device's followed
//! channels, playlists and groups (lib/library_store.dart
//! `LibraryBackup.parse`, `mergeBackup`). Nothing here is removed.
//!
//! The document is this shell's `storage` (the kept keys, as stored) or the
//! Flutter app's `library`. Only std and serde_json, so the fuzz target
//! (native/lumtub_core/fuzz) builds this file by itself.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

/// The largest settings document read, in bytes.
pub const MAX_JSON: usize = 64 << 20;

const FOLLOWS: &str = "follows";
const PLAYLISTS: &str = "playlists";
const GROUPS: &str = "groups";

/// The storage to write and what that adds.
#[derive(Debug, Default)]
pub struct Merged {
    pub writes: Vec<(String, String)>,
    pub channels: usize,
    pub videos: usize,
    pub playlists: usize,
}

/// [value] when it is a settings document of Lumtub's.
pub fn document(value: Value) -> Option<Map<String, Value>> {
    let Value::Object(document) = value else {
        return None;
    };
    matches!(document.get("app")?.as_str()?, "Lumtub" | "YTPlus").then_some(document)
}

/// The settings document a JSON backup file holds.
pub fn parse(file: &[u8]) -> Option<Map<String, Value>> {
    if file.len() > MAX_JSON {
        return None;
    }
    let file = file.strip_prefix(b"\xef\xbb\xbf").unwrap_or(file);
    document(serde_json::from_str(&String::from_utf8_lossy(file)).ok()?)
}

/// Merges [document] into [here], the lists as stored on this device (JSON
/// text by key). Of the other keys, those in [kept] are taken whole. A new
/// playlist without a name is called [untitled].
pub fn merge(
    mut document: Map<String, Value>,
    here: &Map<String, Value>,
    kept: &[String],
    untitled: &str,
) -> Merged {
    let mut merged = Merged::default();
    let (follows, playlists, groups) = match document.remove("storage") {
        Some(Value::Object(storage)) => {
            for key in kept {
                if let Some(value) = storage.get(key).and_then(Value::as_str) {
                    merged.writes.push((key.clone(), value.to_owned()));
                }
            }
            let theirs = |key| storage.get(key).and_then(Value::as_str).map(array);
            (theirs(FOLLOWS), theirs(PLAYLISTS), theirs(GROUPS))
        }
        Some(Value::Array(_)) => (None, None, None),
        _ => match document.get("library") {
            Some(library @ (Value::Object(_) | Value::Array(_))) => (
                Some(channels_of(&library["channels"])),
                Some(playlists_of(library)),
                library["groups"].as_array().cloned(),
            ),
            _ => (None, None, None),
        },
    };
    let mine = |key| {
        here.get(key)
            .and_then(Value::as_str)
            .map(array)
            .unwrap_or_default()
    };

    let mut all = mine(FOLLOWS);
    all.retain(|c| id_of(c).is_some());
    let mut followed: HashSet<String> = all.iter().filter_map(id_of).map(str::to_owned).collect();
    if let Some(theirs) = follows {
        for channel in theirs {
            if id_of(&channel).is_some_and(|id| followed.insert(id.to_owned())) {
                all.push(channel);
                merged.channels += 1;
            }
        }
        merged.write(FOLLOWS, all);
    }
    if let Some(theirs) = playlists {
        merge_playlists(&mut merged, mine(PLAYLISTS), theirs, untitled);
    }
    if let Some(theirs) = groups {
        merge_groups(&mut merged, mine(GROUPS), theirs, &followed);
    }
    merged
}

impl Merged {
    fn write(&mut self, key: &str, list: Vec<Value>) {
        self.writes
            .push((key.to_owned(), Value::Array(list).to_string()));
    }
}

fn array(text: &str) -> Vec<Value> {
    serde_json::from_str(text).unwrap_or_default()
}

fn id_of(entry: &Value) -> Option<&str> {
    entry.get("id")?.as_str()
}

fn merge_playlists(merged: &mut Merged, mine: Vec<Value>, theirs: Vec<Value>, untitled: &str) {
    let mut all = mine;
    all.retain(|l| id_of(l).is_some());
    let mut at = HashMap::new();
    for (index, list) in all.iter().enumerate() {
        if let Some(id) = id_of(list) {
            at.entry(id.to_owned()).or_insert(index);
        }
    }
    // The video ids of each list, gathered when a list is first added to.
    let mut known: Vec<Option<HashSet<String>>> = vec![None; all.len()];
    for list in theirs {
        let Value::Object(mut list) = list else {
            continue;
        };
        let Some(id) = list.get("id").and_then(Value::as_str).map(str::to_owned) else {
            continue;
        };
        // Copies of the account's playlists belong to their own device.
        if id.starts_with("yt:") {
            continue;
        }
        let items = list.remove("items");
        let fixed = id == "favorites" || id == "watch-later";
        let existing = at.get(&id).copied();
        let index = existing.unwrap_or_else(|| {
            let name = list.get("name").and_then(Value::as_str).unwrap_or("");
            if !fixed && name.trim().is_empty() {
                list.insert("name".to_owned(), untitled.into());
            }
            list.insert("items".to_owned(), json!([]));
            at.insert(id, all.len());
            all.push(Value::Object(list));
            known.push(None);
            all.len() - 1
        });
        let added = match items {
            Some(Value::Array(items)) => add_videos(&mut all[index], &mut known[index], items),
            _ => 0,
        };
        if existing.is_some() || fixed {
            merged.videos += added;
        } else {
            merged.playlists += 1;
        }
    }
    merged.write(PLAYLISTS, all);
}

/// Appends the videos [list] lacks; how many.
fn add_videos(list: &mut Value, known: &mut Option<HashSet<String>>, videos: Vec<Value>) -> usize {
    if !list["items"].is_array() {
        list["items"] = json!([]);
    }
    let Some(items) = list["items"].as_array_mut() else {
        return 0;
    };
    let known =
        known.get_or_insert_with(|| items.iter().filter_map(id_of).map(str::to_owned).collect());
    let before = items.len();
    items.extend(
        videos
            .into_iter()
            .filter(|v| id_of(v).is_some_and(|id| known.insert(id.to_owned()))),
    );
    items.len() - before
}

fn merge_groups(
    merged: &mut Merged,
    mine: Vec<Value>,
    theirs: Vec<Value>,
    followed: &HashSet<String>,
) {
    fn parts(group: Value) -> Option<(String, Vec<Value>)> {
        let name = group.get("name")?.as_str()?.trim().to_owned();
        let channels = match group {
            Value::Object(mut group) => match group.remove("channels") {
                Some(Value::Array(channels)) => channels,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        (!name.is_empty()).then_some((name, channels))
    }
    let mut all: Vec<(String, Vec<Value>, HashSet<String>)> = Vec::new();
    let mut at = HashMap::new();
    let ours = mine.into_iter().filter_map(parts).map(|g| (g, false));
    let other = theirs.into_iter().filter_map(parts).map(|g| (g, true));
    for ((name, channels), imported) in ours.chain(other) {
        let index = *at.entry(name.clone()).or_insert_with(|| {
            all.push((name, Vec::new(), HashSet::new()));
            all.len() - 1
        });
        let (_, members, known) = &mut all[index];
        for channel in channels {
            if channel
                .as_str()
                .is_some_and(|id| (!imported || followed.contains(id)) && known.insert(id.into()))
            {
                members.push(channel);
            }
        }
    }
    let all = all
        .into_iter()
        .map(|(name, channels, _)| json!({"name": name, "channels": channels}))
        .collect();
    merged.write(GROUPS, all);
}

fn entries(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The `library`'s channels as this shell stores followed ones.
fn channels_of(channels: &Value) -> Vec<Value> {
    entries(channels)
        .filter_map(|c| {
            Some(json!({
                "id": id_of(c)?,
                "name": text(&c["name"]),
                "avatar": text(&c["avatar"]),
                "subscribers": "",
            }))
        })
        .collect()
}

/// The `library`'s favorites, Watch later and playlists as stored here.
fn playlists_of(library: &Value) -> Vec<Value> {
    let videos = |from: &Value| entries(from).filter_map(video).collect::<Vec<_>>();
    let named =
        |id: &str, name: String, from| json!({"id": id, "name": name, "items": videos(from)});
    let mut lists = vec![
        named("favorites", String::new(), &library["favorites"]),
        named("watch-later", String::new(), &library["watchLater"]),
    ];
    lists.extend(
        entries(&library["playlists"])
            .filter_map(|l| Some(named(id_of(l)?, text(&l["name"]), &l["items"]))),
    );
    lists
}

/// A video of the Flutter app's (`VideoItem.toJson`) as stored here.
fn video(v: &Value) -> Option<Value> {
    let id = id_of(v)?;
    let mut video = json!({
        "id": id,
        "kind": "video",
        "title": text(&v["title"]),
        "channel": text(&v["channel"]),
        "channelId": text(&v["channel_id"]),
        "live": false,
        "members": false,
        "length": "",
        "count": "",
        "thumbnail": format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    });
    for (from, to) in [("duration", "seconds"), ("view_count", "views")] {
        if v[from].is_number() {
            video[to] = v[from].clone();
        }
    }
    Some(video)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    fn written(merged: &Merged, key: &str) -> Value {
        let (_, value) = merged.writes.iter().find(|(k, _)| k == key).unwrap();
        serde_json::from_str(value).unwrap()
    }

    fn ids(list: &Value) -> Vec<&str> {
        entries(list).filter_map(id_of).collect()
    }

    #[test]
    fn malformed_documents_are_refused_or_add_nothing() {
        for bad in [
            &b""[..],
            b"not json",
            b"null",
            b"[1]",
            b"{}",
            br#"{"app":"Other"}"#,
            br#"{"app":"Lumtub""#,
        ] {
            assert!(parse(bad).is_none(), "{bad:?}");
        }
        assert!(parse(&[b'['; 100_000]).is_none());
        assert!(parse(b"\xef\xbb\xbf{\"app\":\"YTPlus\"}").is_some());
        let odd = json!({"app": "Lumtub", "library": {
            "channels": [1, {"id": 2}],
            "favorites": "no",
            "playlists": [null, {"id": "p", "items": [{}, 3]}],
            "groups": [{"name": " "}, 7],
        }});
        let merged = merge(map(odd), &Map::new(), &[], "Playlist");
        assert_eq!(
            (merged.channels, merged.videos, merged.playlists),
            (0, 0, 1)
        );
        let damaged = json!({"app": "Lumtub", "storage": {"follows": "{", "preferences": 1}});
        let here = map(json!({"follows": "[{\"id\":\"a\"}]"}));
        let merged = merge(map(damaged), &here, &["preferences".into()], "");
        assert_eq!(merged.writes.len(), 1);
        assert_eq!(ids(&written(&merged, "follows")), ["a"]);
    }

    #[test]
    fn oversize_documents_are_refused() {
        let mut file = br#"{"app":"Lumtub"}"#.to_vec();
        file.resize(MAX_JSON + 1, b' ');
        assert!(parse(&file).is_none());
    }

    #[test]
    fn the_library_is_merged_as_the_flutter_app_does() {
        let here = map(json!({
            "follows": json!([{"id": "a", "name": "Mine"}]).to_string(),
            "playlists": json!([
                {"id": "favorites", "name": "", "items": [{"id": "1", "title": "kept"}]},
            ]).to_string(),
            "groups": json!([{"name": "News", "channels": ["a"]}]).to_string(),
        }));
        let backup = json!({"app": "Lumtub", "library": {
            "channels": [{"id": "a", "name": "Theirs"}, {"id": "b"}, {"id": "b"}],
            "favorites": [{"id": "1"}, {"id": "2", "duration": 3}, {"id": "2"}],
            "watchLater": [{"id": "3"}],
            "playlists": [
                {"id": "p", "name": " ", "items": [{"id": "4"}]},
                {"id": "p", "items": [{"id": "4"}, {"id": "5"}]},
                {"id": "yt:x", "name": "Account", "items": [{"id": "6"}]},
            ],
            "groups": [{"name": "News", "channels": ["b", "gone"]}],
        }});
        let merged = merge(map(backup), &here, &[], "Playlist");
        assert_eq!(
            (merged.channels, merged.videos, merged.playlists),
            (1, 3, 1)
        );
        assert_eq!(written(&merged, "follows")[0]["name"], "Mine");
        let lists = written(&merged, "playlists");
        assert_eq!(ids(&lists), ["favorites", "watch-later", "p"]);
        assert_eq!(ids(&lists[0]["items"]), ["1", "2"]);
        assert_eq!(lists[0]["items"][0]["title"], "kept");
        assert_eq!(lists[0]["items"][1]["seconds"], 3);
        assert_eq!(lists[2]["name"], "Playlist");
        assert_eq!(ids(&lists[2]["items"]), ["4", "5"]);
        assert_eq!(
            written(&merged, "groups"),
            json!([{"name": "News", "channels": ["a", "b"]}])
        );
    }

    #[test]
    fn stored_lists_and_kept_settings_are_taken() {
        let backup = json!({"app": "Lumtub", "storage": {
            "preferences": "{}",
            "other": "x",
            "playlists": json!([{"id": "p", "name": "Mix", "items": [{"id": "2"}]}]).to_string(),
        }});
        let here = map(json!({
            "playlists": json!([{"id": "p", "name": "Mix", "items": [{"id": "1"}]}]).to_string(),
        }));
        let merged = merge(map(backup), &here, &["preferences".into()], "");
        assert_eq!((merged.videos, merged.playlists), (1, 0));
        assert_eq!(merged.writes[0], ("preferences".into(), "{}".into()));
        assert_eq!(merged.writes.len(), 2);
        assert_eq!(ids(&written(&merged, "playlists")[0]["items"]), ["1", "2"]);
    }
}
