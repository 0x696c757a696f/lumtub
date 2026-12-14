//! YouTube search for the NSH shell: the InnerTube request the website
//! sends (as `YoutubeListing.search` in lib/youtube_listing.dart does), and
//! the core's listing parser (`lumtub_core::listing::page`) turned into the
//! rows the search page shows.

use lumtub_core::listing;
use nsh_core::prelude::*;
use serde_json::{Value, json};

/// The website's InnerTube client version, as `YoutubeWeb.clientVersion`.
pub(crate) const CLIENT_VERSION: &str = "2.20260708.00.00";

/// The User-Agent the website's requests go with (`YoutubeWeb.userAgent`).
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

/// The longest query sent; YouTube's own box stops at about this length.
pub(crate) const MAX_QUERY: usize = 500;

/// The most rows one page keeps (YouTube sends about 20).
const MAX_ROWS: usize = 60;

/// The longest title or channel name kept, in characters.
const MAX_TEXT: usize = 300;

/// A video in a list of results.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VideoSummary {
    /// YouTube's 11-character id.
    pub id: String,
    /// The title as YouTube shows it.
    pub title: String,
    /// The channel's name; empty when the result names none.
    pub channel: String,
    /// The length in seconds; none for a live stream or when not given.
    pub seconds: Option<f64>,
    /// Views, or people watching now for a live stream.
    pub views: Option<f64>,
    /// Live now.
    pub live: bool,
    /// The line under the title: length and views ("4:05 · 1.2K views"),
    /// or "Live · 532 watching".
    pub details: String,
    /// The picture to show for it (320x180).
    pub thumbnail: String,
}

/// One page of results.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SearchPage {
    /// The videos, in YouTube's order, each once.
    pub videos: Vec<VideoSummary>,
    /// The token that asks for the next page; none on the last.
    pub continuation: Option<String>,
}

/// The `/search` request body for [query], or for the page after
/// [continuation] when there is one.
pub(crate) fn request(query: &str, continuation: Option<&str>) -> Value {
    let client = json!({
        "clientName": "WEB",
        "clientVersion": CLIENT_VERSION,
        "hl": "en",
        "timeZone": "UTC",
        "utcOffsetMinutes": 0
    });
    match continuation {
        Some(token) => json!({"context": {"client": client}, "continuation": token}),
        None => json!({"context": {"client": client}, "query": query}),
    }
}

/// Whether [id] has the shape of a YouTube video id, so it can go into an
/// address unchanged.
pub(crate) fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// [seconds] as a clock: "4:05", "1:02:03".
pub(crate) fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// [count] in at most four characters and a unit: "999", "1.2K", "34M".
pub(crate) fn short_count(count: f64) -> String {
    let count = count.max(0.0);
    for (unit, size) in [("B", 1e9), ("M", 1e6), ("K", 1e3)] {
        if count >= size {
            let value = count / size;
            let text = if value < 10.0 {
                format!("{:.1}", (value * 10.0).floor() / 10.0)
            } else {
                format!("{}", value.floor())
            };
            return format!("{}{unit}", text.trim_end_matches(".0"));
        }
    }
    format!("{}", count.floor())
}

fn details(seconds: Option<f64>, views: Option<f64>, live: bool) -> String {
    let mut parts = Vec::new();
    if live {
        parts.push("Live".to_owned());
    } else if let Some(seconds) = seconds {
        parts.push(clock(seconds));
    }
    if let Some(views) = views {
        parts.push(format!(
            "{} {}",
            short_count(views),
            if live { "watching" } else { "views" }
        ));
    }
    parts.join(" · ")
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// The row for one entry of the core's listing, none for what is not a
/// playable video (a channel, a playlist, an entry without a valid id).
fn summary(entry: &Value) -> Option<VideoSummary> {
    let id = entry.get("id")?.as_str()?;
    if !is_video_id(id) || entry.get("ie_key").and_then(Value::as_str) != Some("Youtube") {
        return None;
    }
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .map(cut)
            .unwrap_or_default()
    };
    let live = entry.get("live_status").and_then(Value::as_str) == Some("is_live");
    let views = entry
        .get("view_count")
        .or_else(|| entry.get("concurrent_view_count"))
        .and_then(Value::as_f64);
    let seconds = entry
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|_| !live);
    Some(VideoSummary {
        id: id.to_owned(),
        title: text("title"),
        channel: text("channel"),
        seconds,
        views,
        live,
        details: details(seconds, views, live),
        thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    })
}

/// The page of results in YouTube's answer [answer]. Linear in the answer
/// (the core's parser walks it once with its own limits); keeps at most
/// [MAX_ROWS] rows, each id once.
pub(crate) fn page(answer: &Value) -> SearchPage {
    let read = listing::page(answer);
    let mut videos: Vec<VideoSummary> = Vec::new();
    for entry in &read.entries {
        if videos.len() >= MAX_ROWS {
            break;
        }
        let Some(video) = summary(entry) else {
            continue;
        };
        if videos.iter().all(|v| v.id != video.id) {
            videos.push(video);
        }
    }
    SearchPage {
        videos,
        continuation: read.continuation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_counts_read_short() {
        assert_eq!(clock(245.0), "4:05");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(short_count(999.0), "999");
        assert_eq!(short_count(1234.0), "1.2K");
        assert_eq!(short_count(1999.0), "1.9K");
        assert_eq!(short_count(2000.0), "2K");
        assert_eq!(short_count(34_500_000.0), "34M");
        assert_eq!(
            details(Some(245.0), Some(1234.0), false),
            "4:05 · 1.2K views"
        );
        assert_eq!(details(None, Some(532.0), true), "Live · 532 watching");
        assert_eq!(details(None, None, false), "");
    }

    fn renderer(id: &str, title: &str) -> Value {
        json!({"videoRenderer": {
            "videoId": id,
            "title": {"runs": [{"text": title}]},
            "ownerText": {"runs": [{"text": "A channel"}]},
            "lengthText": {"simpleText": "4:05"},
            "viewCountText": {"simpleText": "1,234 views"}
        }})
    }

    fn answer(items: Vec<Value>) -> Value {
        json!({"contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {
        "sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": items}},
            {"continuationItemRenderer": {"continuationEndpoint": {
                "continuationCommand": {"token": "next-page"}}}}
        ]}}}}})
    }

    #[test]
    fn a_search_answer_becomes_rows() {
        let read = page(&answer(vec![renderer("dQw4w9WgXcQ", "First")]));
        assert_eq!(read.videos.len(), 1);
        let video = &read.videos[0];
        assert_eq!(video.id, "dQw4w9WgXcQ");
        assert_eq!(video.title, "First");
        assert_eq!(video.channel, "A channel");
        assert_eq!(video.seconds, Some(245.0));
        assert_eq!(video.views, Some(1234.0));
        assert!(!video.live);
        assert_eq!(
            video.thumbnail,
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
        );
        assert_eq!(read.continuation.as_deref(), Some("next-page"));
    }

    #[test]
    fn repeated_and_malformed_entries_are_dropped() {
        let read = page(&answer(vec![
            renderer("dQw4w9WgXcQ", "First"),
            renderer("dQw4w9WgXcQ", "Again"),
            renderer("not-an-id", "Broken"),
            json!({"videoRenderer": {"title": "no id"}}),
            json!("not an object"),
        ]));
        assert_eq!(read.videos.len(), 1);
        assert_eq!(read.videos[0].title, "First");
    }

    #[test]
    fn rows_are_capped() {
        let ids: Vec<String> = (0..100).map(|n| format!("abcdefgh{n:03}")).collect();
        let items = ids.iter().map(|id| renderer(id, "t")).collect();
        assert_eq!(page(&answer(items)).videos.len(), MAX_ROWS);
    }

    #[test]
    fn video_ids_are_checked() {
        assert!(is_video_id("dQw4w9WgXcQ"));
        assert!(is_video_id("a-b_c-d_e-f"));
        assert!(!is_video_id("dQw4w9WgXc"));
        assert!(!is_video_id("dQw4w9WgXc/"));
        assert!(!is_video_id("dQw4w9WgXcQQ"));
    }

    #[test]
    fn a_continuation_asks_for_the_next_page() {
        let body = request("ignored", Some("token"));
        assert_eq!(body["continuation"], "token");
        assert!(body.get("query").is_none());
        assert_eq!(request("cats", None)["query"], "cats");
    }
}
