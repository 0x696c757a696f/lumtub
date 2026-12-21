//! The playlists on this device (lib/library_store.dart): Favorites, Watch
//! later and the user's own lists, each video once per list, newest first,
//! kept as `[{id, name, items}]`. The page keeps the lists and stores the
//! text; a change to a list comes back as the places in the old one its new
//! entries came from.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;
use serde_json::Value;

use crate::search::VideoSummary;

const FIXED: [&str; 2] = ["favorites", "watch-later"];
/// What the ids of the copies of the account's playlists start with
/// (`remotePlaylistPrefix`).
const REMOTE: &str = "yt:";
/// The most videos one list keeps, and the most lists of the user's own.
const MAX_ITEMS: usize = 5000;
const MAX_LISTS: usize = 200;
/// The longest name kept, in characters.
const MAX_NAME: usize = 100;

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub items: Vec<VideoSummary>,
}

/// The id and name of a new list.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NewList {
    pub id: String,
    pub name: String,
}

fn clipped(name: &str) -> String {
    name.chars().take(MAX_NAME).collect()
}

/// A kept video; none without an id and a title. Videos kept before they had
/// a kind were all videos.
fn video(value: &Value) -> Option<VideoSummary> {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
    value["id"].as_str()?;
    value["title"].as_str()?;
    let kind = text("kind");
    Some(VideoSummary {
        id: text("id"),
        kind: if kind.is_empty() {
            "video".into()
        } else {
            kind
        },
        title: text("title"),
        channel: text("channel"),
        channel_id: text("channelId"),
        seconds: value["seconds"].as_f64(),
        views: value["views"].as_f64(),
        live: value["live"].as_bool().unwrap_or_default(),
        starts: value["starts"].as_f64(),
        published: value["published"].as_f64(),
        members: value["members"] == true,
        length: text("length"),
        count: text("count"),
        thumbnail: text("thumbnail"),
    })
}

fn kept(value: &Value) -> Option<Playlist> {
    Some(Playlist {
        id: value["id"].as_str()?.to_owned(),
        name: clipped(value["name"].as_str()?),
        items: value["items"]
            .as_array()?
            .iter()
            .filter_map(video)
            .take(MAX_ITEMS)
            .collect(),
    })
}

fn read(text: &str) -> Vec<Playlist> {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    let mut own: Vec<Playlist> = value
        .as_array()
        .map(|all| all.iter().filter_map(kept).collect())
        .unwrap_or_default();
    let mut lists: Vec<Playlist> = FIXED
        .iter()
        .map(|&id| {
            own.iter()
                .position(|l| l.id == id)
                .map(|at| own.remove(at))
                .unwrap_or_else(|| Playlist {
                    id: id.into(),
                    name: String::new(),
                    items: Vec::new(),
                })
        })
        .collect();
    own.retain(|l| !FIXED.contains(&l.id.as_str()));
    own.truncate(MAX_LISTS);
    lists.append(&mut own);
    lists
}

fn base36(mut number: u128) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((number % 36) as u32, 36).unwrap_or('0'));
        number /= 36;
        if number == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

fn places(count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(|at| at as f64)
}

/// The places of `ids` with those `order` names put in its order, after the
/// first `fixed`; one `order` misses stays at the end, one gone is dropped.
pub(crate) fn arranged(ids: &[String], order: &[String], fixed: usize) -> Vec<f64> {
    let fixed = fixed.min(ids.len());
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (place, id) in ids.iter().enumerate().skip(fixed) {
        at.entry(id).or_insert(place);
    }
    let named: HashSet<&str> = order.iter().map(String::as_str).collect();
    let mut arranged: Vec<f64> = places(fixed).collect();
    arranged.extend(
        order
            .iter()
            .filter_map(|id| at.remove(id.as_str()))
            .map(|place| place as f64),
    );
    arranged.extend(
        (fixed..ids.len())
            .filter(|&place| !named.contains(ids[place].as_str()))
            .map(|place| place as f64),
    );
    arranged
}

/// The playlists on this device.
#[module]
pub struct Playlists;

#[module]
impl Playlists {
    /// The lists kept as `text`, Favorites and Watch later first; entries of
    /// the wrong shape are dropped.
    pub fn parse(text: String) -> Vec<Playlist> {
        read(&text)
    }

    /// The list `ids` with the video `id` put first, or last with `last`,
    /// once: the place after the old list's last is the video.
    pub fn put(ids: Vec<String>, id: String, last: bool) -> Vec<f64> {
        let rest = (0..ids.len())
            .filter(|&at| ids[at] != id)
            .map(|at| at as f64);
        let new = std::iter::once(ids.len() as f64);
        if last {
            rest.chain(new).take(MAX_ITEMS).collect()
        } else {
            new.chain(rest).take(MAX_ITEMS).collect()
        }
    }

    /// A list of the user's own called `name`, `own` being how many there
    /// are; none when the name is empty or there are too many.
    pub fn create(name: String, own: f64) -> Option<NewList> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let name = Self::name(name)?;
        if own >= MAX_LISTS as f64 {
            return None;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let salt = u64::from(now.subsec_nanos()) + MADE.fetch_add(1, Ordering::Relaxed);
        Some(NewList {
            id: format!(
                "list-{}-{}",
                base36(now.as_millis()),
                base36(u128::from(salt % 1_000_000))
            ),
            name,
        })
    }

    /// `name` as kept: trimmed and cut; none when nothing is left.
    pub fn name(name: String) -> Option<String> {
        let name = clipped(name.trim());
        (!name.is_empty()).then_some(name)
    }

    /// Whether list `id` may be renamed or deleted.
    pub fn is_own(id: String) -> bool {
        !FIXED.contains(&id.as_str())
    }

    /// The names, cut, the copies of the account's playlists go by.
    pub fn copy_names(names: Vec<String>) -> Vec<String> {
        names.iter().map(|n| clipped(n)).collect()
    }

    /// The lists after the account's copies `copies` (their ids) replace
    /// those in `current`, as places in `current` followed by `copies`. A
    /// copy missing from `copies` goes, unless `keep_others`; a new one comes
    /// last (`mirrorRemotePlaylists`).
    pub fn mirror(current: Vec<String>, copies: Vec<String>, keep_others: bool) -> Vec<f64> {
        let mut new: HashMap<&str, usize> = HashMap::new();
        for (at, id) in copies.iter().enumerate() {
            new.entry(id).or_insert(current.len() + at);
        }
        let held: HashSet<&str> = current.iter().map(String::as_str).collect();
        let mut order: Vec<f64> = current
            .iter()
            .enumerate()
            .filter_map(|(at, id)| match new.get(id.as_str()) {
                Some(&copy) => Some(copy as f64),
                None => (keep_others || !id.starts_with(REMOTE)).then_some(at as f64),
            })
            .collect();
        order.extend(
            (0..copies.len())
                .filter(|&at| !held.contains(copies[at].as_str()))
                .map(|at| (current.len() + at) as f64),
        );
        order
    }

    /// The places of `ids` in `order`'s order, after the first `fixed`.
    pub fn arranged(ids: Vec<String>, order: Vec<String>, fixed: f64) -> Vec<f64> {
        arranged(&ids, &order, fixed as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &str) -> Vec<String> {
        list.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn kept_lists_are_read_and_bad_entries_dropped() {
        let lists = read(
            r#"[{"id":"mine","name":"Mine","items":[
                {"id":"a","title":"A","channelId":"UC","seconds":3,"members":1},
                {"id":"b"},null]},
              {"id":"watch-later","name":"","items":[]},
              {"id":5,"name":"x","items":[]}]"#,
        );
        let names: Vec<_> = lists.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(names, ["favorites", "watch-later", "mine"]);
        let kept = &lists[2].items;
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].kind.as_str(), kept[0].channel_id.as_str()),
            ("video", "UC")
        );
        assert_eq!((kept[0].seconds, kept[0].members), (Some(3.0), false));
        assert_eq!(read("{").len(), 2);
    }

    #[test]
    fn a_video_is_in_a_list_once_and_the_list_is_capped() {
        assert_eq!(
            Playlists::put(ids("a b c"), "b".into(), false),
            [3.0, 0.0, 2.0]
        );
        assert_eq!(
            Playlists::put(ids("a b c"), "a".into(), true),
            [1.0, 2.0, 3.0]
        );
        let full: Vec<String> = (0..MAX_ITEMS).map(|n| n.to_string()).collect();
        let put = Playlists::put(full, "new".into(), false);
        assert_eq!((put.len(), put[0]), (MAX_ITEMS, MAX_ITEMS as f64));
    }

    #[test]
    fn new_lists_need_a_name_and_room() {
        assert!(Playlists::create("  ".into(), 0.0).is_none());
        assert!(Playlists::create("a".into(), MAX_LISTS as f64).is_none());
        let long = "x".repeat(MAX_NAME + 5);
        let list = Playlists::create(long, 0.0).unwrap();
        assert!(list.id.starts_with("list-"));
        assert_eq!(list.name.len(), MAX_NAME);
        assert!(!Playlists::is_own("favorites".into()));
    }

    #[test]
    fn the_account_s_copies_replace_the_old_ones() {
        let current = ids("favorites yt:a mine yt:b");
        let copies = ids("yt:b yt:c");
        assert_eq!(
            Playlists::mirror(current.clone(), copies.clone(), false),
            [0.0, 2.0, 4.0, 5.0]
        );
        assert_eq!(
            Playlists::mirror(current, copies, true),
            [0.0, 1.0, 2.0, 4.0, 5.0]
        );
    }

    #[test]
    fn arranging_keeps_what_is_not_named_at_the_end() {
        assert_eq!(
            arranged(&ids("f w a b c"), &ids("c gone a"), 2),
            [0.0, 1.0, 4.0, 2.0, 3.0]
        );
        assert_eq!(arranged(&ids("a b"), &ids("b b"), 0), [1.0, 0.0]);
    }
}
