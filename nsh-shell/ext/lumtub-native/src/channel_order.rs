//! Orders YouTube does not offer for a channel tab (lib/channel_lengths.dart,
//! lib/channel_sort.dart): Longest and Shortest, and Popular or Oldest on a
//! tab that comes without their sort chips. The tab is read newest first
//! and ordered by the core (lumtub_extractor::channel_lengths), which keeps what
//! was read in the cache folder the Flutter app uses, so the next time only
//! the uploads since then are read. Also the length filter of a channel tab
//! (`SearchDuration.admits`).

use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::search::{VideoSummary, clock, format_count};
use crate::wander::core;
use lumtub_extractor::channel_lengths::lumtub_channel_lengths;

/// How many videos one reading of the tab takes in (`ChannelSort.wholeTab`).
pub(crate) const WHOLE_TAB: usize = 2000;
/// After this many known videos in a row the rest is known too
/// (`ChannelLengths.knownRun`).
pub(crate) const KNOWN_RUN: usize = 3;
/// How old a saved tab may be, in seconds, before it is read again whole.
const FRESH: u64 = 7 * 24 * 3600;
/// The videos the page gets at once from an ordered tab.
pub(crate) const PAGE: usize = 60;

/// Entries read so far by the reading under way, for the page to show.
static READ: AtomicU64 = AtomicU64::new(0);
/// The last tab ordered, by its key, so the page reads it on in parts.
static LAST: Mutex<Option<(String, Vec<VideoSummary>)>> = Mutex::new(None);

/// The orders made here, as the core names them.
pub(crate) fn core_order(sort: &str) -> Option<&'static str> {
    match sort {
        "Longest" => Some("longest"),
        "Shortest" => Some("shortest"),
        "Popular" => Some("popular"),
        "Oldest" => Some("oldest"),
        _ => None,
    }
}

/// Whether a video of [seconds] fits the length filter [length]: `short`
/// under 4 minutes, `medium` 4 to 20, `long` over 20; any other passes
/// everything. A video of unknown length passes only `any`.
pub(crate) fn admits(length: &str, seconds: Option<f64>) -> bool {
    let range = match length {
        "short" => 0.0..240.0,
        "medium" => 240.0..1200.0,
        "long" => 1200.0..f64::INFINITY,
        _ => return true,
    };
    seconds.is_some_and(|s| range.contains(&s))
}

pub(crate) fn reset_read() {
    READ.store(0, Ordering::Relaxed);
}

pub(crate) fn add_read(count: usize) {
    READ.fetch_add(count as u64, Ordering::Relaxed);
}

pub(crate) fn read() -> u64 {
    READ.load(Ordering::Relaxed)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn folder() -> Option<String> {
    let dir = crate::local_files::cache_root()?.join("channels");
    std::fs::create_dir_all(&dir).ok()?;
    dir.to_str().map(str::to_owned)
}

/// The ids of [channel]'s [tab] read in the last week, newest first; empty
/// when it was not, so the tab is read whole.
pub(crate) fn known(channel: &str, tab: &str) -> HashSet<String> {
    let Some(dir) = folder() else {
        return HashSet::new();
    };
    let answer = core(
        lumtub_channel_lengths,
        &json!({"op": "known", "dir": dir, "channel": channel, "tab": tab}),
    );
    let saved = answer.get("saved").and_then(Value::as_u64).unwrap_or(0);
    if saved == 0 || saved > now() || now() - saved >= FRESH {
        return HashSet::new();
    }
    answer
        .get("ids")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// [video] as the Flutter app saves a listing entry (`VideoItem.toJson`).
fn entry(video: &VideoSummary) -> Value {
    let mut entry = json!({
        "id": video.id,
        "title": video.title,
        "channel": video.channel,
        "duration": video.seconds,
        "url": format!("https://www.youtube.com/watch?v={}", video.id),
    });
    if let Some(views) = video.views {
        entry["view_count"] = json!(views);
    }
    if !video.channel_id.is_empty() {
        entry["channel_id"] = json!(video.channel_id);
    }
    if video.live {
        entry["live_status"] = json!("is_live");
    }
    if let Some(published) = video.published {
        entry["timestamp"] = json!(published);
    }
    entry
}

/// A saved entry as the page's video.
fn summary(entry: &Value, language: &str) -> Option<VideoSummary> {
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let id = text("id");
    if !crate::search::is_video_id(&id) {
        return None;
    }
    let seconds = entry.get("duration").and_then(Value::as_f64);
    let live = text("live_status") == "is_live";
    let views = entry
        .get(if live {
            "concurrent_view_count"
        } else {
            "view_count"
        })
        .and_then(Value::as_f64);
    Some(VideoSummary {
        age: None,
        members: false,
        starts: None,
        published: entry.get("timestamp").and_then(Value::as_f64),
        thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
        id,
        kind: "video".to_owned(),
        title: text("title"),
        channel: text("channel"),
        channel_id: text("channel_id"),
        seconds,
        views,
        live,
        length: if live {
            String::new()
        } else {
            seconds.map(clock).unwrap_or_default()
        },
        count: views.map(|v| format_count(v, language)).unwrap_or_default(),
    })
}

/// Merges [fresh] (newest first) with what was kept of [channel]'s [tab],
/// keeps it, and gives the tab in [order]; [whole] when the reading went
/// through the whole tab with nothing known before. Without `save`, what was
/// read is only ordered, nothing kept.
pub(crate) fn order(
    channel: &str,
    tab: &str,
    order: &str,
    fresh: &[VideoSummary],
    whole: bool,
    save: bool,
    language: &str,
) -> Vec<VideoSummary> {
    let fresh: Vec<Value> = fresh.iter().map(entry).collect();
    let ask = match folder().filter(|_| save) {
        Some(dir) => json!({
            "op": "update", "dir": dir, "channel": channel, "tab": tab,
            "now": now(), "whole": whole, "fresh": fresh, "order": order,
        }),
        None => json!({"op": "order", "fresh": fresh, "order": order}),
    };
    core(lumtub_channel_lengths, &ask)
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter_map(|entry| summary(&entry, language))
                .collect()
        })
        .unwrap_or_default()
}

/// Keeps [videos] as the tab of [key] for the parts after the first.
pub(crate) fn keep(key: String, videos: Vec<VideoSummary>) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some((key, videos));
    }
}

/// The part of the ordered tab [key] from [from] on, with the token of the
/// next part; none when that tab is no longer kept.
pub(crate) fn part(key: &str, from: usize) -> Option<(Vec<VideoSummary>, Option<String>)> {
    let last = LAST.lock().ok()?;
    let (kept, videos) = last.as_ref()?;
    if kept != key {
        return None;
    }
    let end = (from + PAGE).min(videos.len());
    let shown = videos.get(from..end).unwrap_or_default().to_vec();
    Some((shown, (end < videos.len()).then(|| end.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_filter_as_the_flutter_app_does() {
        assert!(admits("any", None));
        assert!(admits("short", Some(239.0)));
        assert!(!admits("short", Some(240.0)));
        assert!(admits("medium", Some(240.0)));
        assert!(!admits("medium", Some(1200.0)));
        assert!(admits("long", Some(1200.0)));
        assert!(!admits("long", None));
    }

    #[test]
    fn a_saved_entry_comes_back_as_the_video_it_was() {
        let video = VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: "abcdefghijk".to_owned(),
            kind: "video".to_owned(),
            title: "t".to_owned(),
            channel: "c".to_owned(),
            channel_id: "UCxxxxxxxxxxxxxxxxxxxxxx".to_owned(),
            seconds: Some(245.0),
            views: Some(1200.0),
            live: false,
            length: "4:05".to_owned(),
            count: "1.2K".to_owned(),
            thumbnail: "https://i.ytimg.com/vi/abcdefghijk/mqdefault.jpg".to_owned(),
        };
        assert_eq!(summary(&entry(&video), "en"), Some(video));
    }

    #[test]
    fn longest_orders_without_a_cache_folder() {
        let video = |id: &str, seconds: f64| VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: id.to_owned(),
            kind: "video".to_owned(),
            title: String::new(),
            channel: String::new(),
            channel_id: String::new(),
            seconds: Some(seconds),
            views: None,
            live: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        };
        let fresh: Vec<Value> = [video("aaaaaaaaaaa", 5.0), video("bbbbbbbbbbb", 50.0)]
            .iter()
            .map(entry)
            .collect();
        let answer = core(
            lumtub_channel_lengths,
            &json!({"op": "order", "fresh": fresh, "order": "longest"}),
        );
        let first = answer[0].as_str().unwrap();
        assert!(first.contains("bbbbbbbbbbb"));
    }
}
