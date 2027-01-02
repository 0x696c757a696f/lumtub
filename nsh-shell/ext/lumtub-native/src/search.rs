//! YouTube search for the NSH shell: the InnerTube request the website
//! sends (as `YoutubeListing.search` in lib/youtube_listing.dart does), and
//! the core's listing parser (`lumtub_extractor::listing::page`) turned into the
//! rows the search page shows.

use std::collections::HashSet;

use lumtub_extractor::listing;
use nsh_core::prelude::*;
use serde_json::{Value, json};

/// The website's InnerTube client version, as `YoutubeWeb.clientVersion`.
pub(crate) const CLIENT_VERSION: &str = "2.20260708.00.00";

/// The User-Agent the website's requests go with (`YoutubeWeb.userAgent`).
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

/// The longest query sent; YouTube's own box stops at about this length.
pub(crate) const MAX_QUERY: usize = 500;

/// The most rows one page keeps: a search sends about 20, a playlist 100.
const MAX_ROWS: usize = 200;

/// The longest title or channel name kept, in characters.
const MAX_TEXT: usize = 300;

/// The longest age kept as YouTube wrote it, in characters.
const MAX_AGE: usize = 60;

/// A video, or a playlist, in a list of results.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VideoSummary {
    /// YouTube's 11-character id, or a playlist's id.
    pub id: String,
    /// `video`; `playlist` for a YouTube playlist or album, which opens
    /// its own page instead of playing; `channel` for a channel, its name
    /// the title, its handle the channel, its picture the thumbnail and its
    /// subscribers the count.
    pub kind: String,
    /// The title as YouTube shows it.
    pub title: String,
    /// The channel's name; empty when the result names none.
    pub channel: String,
    /// The channel's id (`UC…`); empty when the result names none.
    pub channel_id: String,
    /// The length in seconds; none for a live stream or when not given.
    pub seconds: Option<f64>,
    /// Views, or people watching now for a live stream.
    pub views: Option<f64>,
    /// Live now.
    pub live: bool,
    /// Seconds since 1970 a live stream or premiere that has not started is
    /// scheduled to; none otherwise.
    pub starts: Option<f64>,
    /// Seconds since 1970 it was published, about so where the list says
    /// only how long ago; none when unsaid, as for a live stream.
    pub published: Option<f64>,
    /// How long ago it was published as YouTube wrote it in the interface
    /// language ("2年前"), where the list says it in words [published]
    /// could not be read from; a channel's description; none otherwise.
    pub age: Option<String>,
    /// Only the channel's members can watch it.
    pub members: bool,
    /// The length as a clock ("4:05"); empty for a live stream or when not
    /// given.
    pub length: String,
    /// Views, or people watching a live stream, in short in the interface
    /// language ("1.2K", "1.2万"), for `{0} views` and `{0} watching`; a
    /// playlist's videos, for `{0} videos`; empty when not given.
    pub count: String,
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

/// How an Explore zone is searched (lib/explore_topics.dart
/// `exploreParams`): the most viewed of a period, the newest, the most
/// viewed long videos, or live streams by viewers or newest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    Curated,
    ForYou,
    Popular,
    Latest,
    Gems,
    Fresh,
    Long,
    LiveViewers,
    LiveLatest,
    LiveUpcoming,
    LiveReplay,
}

impl Mode {
    pub(crate) fn is_live(self) -> bool {
        matches!(
            self,
            Mode::LiveViewers | Mode::LiveLatest | Mode::LiveUpcoming | Mode::LiveReplay
        )
    }

    pub(crate) fn named(name: &str) -> Option<Mode> {
        Some(match name {
            "curated" => Mode::Curated,
            "forYou" => Mode::ForYou,
            "popular" => Mode::Popular,
            "latest" => Mode::Latest,
            "gems" => Mode::Gems,
            "fresh" => Mode::Fresh,
            "long" => Mode::Long,
            "liveViewers" => Mode::LiveViewers,
            "liveLatest" => Mode::LiveLatest,
            "liveUpcoming" => Mode::LiveUpcoming,
            "liveReplay" => Mode::LiveReplay,
            _ => return None,
        })
    }
}

/// The upload date filter's code for [period] (`SearchUploadDate`); 0 for
/// all time.
pub(crate) fn period_code(period: &str) -> u8 {
    match period {
        "hour" => 1,
        "today" => 2,
        "week" => 3,
        "month" => 4,
        "year" => 5,
        _ => 0,
    }
}

/// What a search is narrowed to and ordered by (lib/search_options.dart):
/// [kind] 0 all, 1 videos, 2 live, 3 Shorts, 4 channels, 5 playlists;
/// [sort] 0 relevance, 1 rating, 2 upload
/// date, 3 views; [date] a [period_code]; [duration] 0 any, 1 under 4
/// minutes, 2 over 20, 3 4–20; [quality] 0 any, 1 HD, 2 4K, 3 HDR.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Filters {
    pub(crate) kind: u8,
    pub(crate) sort: u8,
    pub(crate) date: u8,
    pub(crate) duration: u8,
    pub(crate) quality: u8,
}

impl Filters {
    /// The filters of an Explore zone shown as [mode] over the period of
    /// [date] (lib/explore_topics.dart `exploreParams`).
    /// [duration] is the length filter's code; Long videos and streams
    /// keep their own.
    pub(crate) fn of(mode: Mode, date: u8, duration: u8) -> Filters {
        let (kind, sort, date, duration) = match mode {
            // A date only for Frontier's Selected.
            Mode::Curated => (1, 0, if date == 5 { 5 } else { 0 }, duration),
            Mode::ForYou => (1, 0, 4, duration),
            Mode::Popular => (1, 3, date, duration),
            Mode::Latest => (1, 2, 0, duration),
            Mode::Gems => (1, 0, 5, duration),
            Mode::Fresh => (1, 0, 3, duration),
            Mode::Long => (1, 3, date, 2),
            Mode::LiveViewers => (2, 3, 0, 0),
            Mode::LiveLatest => (2, 2, 0, 0),
            Mode::LiveUpcoming | Mode::LiveReplay => (1, 2, 0, 0),
        };
        Filters {
            kind,
            sort,
            date,
            duration,
            quality: 0,
        }
    }

    /// These filters narrowed to videos of [quality] (`SearchQuality`).
    pub(crate) fn with_quality(self, quality: &str) -> Filters {
        let quality = match quality {
            "hd" => 1,
            "uhd" => 2,
            "hdr" => 3,
            _ => 0,
        };
        Filters { quality, ..self }
    }

    /// These filters with videos no older than the period `code` holds; 0
    /// leaves them as they are.
    pub(crate) fn within(self, code: u8) -> Filters {
        let date = match (self.date, code) {
            (date, 0) => date,
            (0, code) => code,
            (date, code) => date.min(code),
        };
        Filters { date, ..self }
    }

    /// YouTube's search `params` (`searchParams`): a protobuf message, the
    /// sort order in field 1 and the filters in message field 2 (upload
    /// date 1, type 2, duration 3, live 8), base64-encoded; none when
    /// nothing is set, which YouTube reads as relevance without filters.
    pub(crate) fn params(self) -> Option<String> {
        let mut filters = Vec::new();
        if self.date != 0 {
            filters.extend([0x08, self.date]);
        }
        match self.kind {
            1 => filters.extend([0x10, 1]),
            2 => filters.extend([0x40, 1]),
            3 => filters.extend([0x10, 9]),
            4 => filters.extend([0x10, 2]),
            5 => filters.extend([0x10, 3]),
            _ => {}
        }
        if self.duration != 0 {
            filters.extend([0x18, self.duration]);
        }
        match self.quality {
            1 => filters.extend([0x20, 1]),
            2 => filters.extend([0x70, 1]),
            3 => filters.extend([0xc8, 0x01, 1]),
            _ => {}
        }
        let mut bytes = Vec::new();
        if self.sort != 0 {
            bytes.extend([0x08, self.sort]);
        }
        if !filters.is_empty() {
            bytes.extend([0x12, filters.len() as u8]);
            bytes.extend(filters);
        }
        (!bytes.is_empty()).then(|| base64(&bytes))
    }
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The `/search` request body for [query] with [params] (filters and
/// order), or for the page after [continuation] when there is one.
pub(crate) fn request(query: &str, continuation: Option<&str>) -> Value {
    request_with(query, continuation, None)
}

pub(crate) fn request_with(query: &str, continuation: Option<&str>, params: Option<&str>) -> Value {
    request_in(query, continuation, params, "en", None)
}

/// [request_with] for YouTube's interface language [hl] and country [gl].
pub(crate) fn request_in(
    query: &str,
    continuation: Option<&str>,
    params: Option<&str>,
    hl: &str,
    gl: Option<&str>,
) -> Value {
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": CLIENT_VERSION,
        "hl": hl,
        "timeZone": "UTC",
        "utcOffsetMinutes": 0
    });
    if let Some(gl) = gl {
        client["gl"] = json!(gl);
    }
    match continuation {
        Some(token) => json!({"context": {"client": client}, "continuation": token}),
        None => match params {
            Some(params) => {
                json!({"context": {"client": client}, "query": query, "params": params})
            }
            None => json!({"context": {"client": client}, "query": query}),
        },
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

/// What a kept video says of its length and views in [language], from the
/// seconds and the views.
pub(crate) fn labels(language: &str) -> impl Fn(Option<f64>, Option<f64>) -> (String, String) {
    move |seconds, views| {
        (
            seconds.map(clock).unwrap_or_default(),
            views.map(|v| format_count(v, language)).unwrap_or_default(),
        )
    }
}

/// [value] in short as the interface language writes it
/// (lib/models.dart `formatCount`): "999", "1.2K", "34M", "2B"; in
/// Chinese, Japanese and Korean by ten thousands: "1.2万", "3億".
pub(crate) fn format_count(value: f64, language: &str) -> String {
    let value = value.max(0.0).floor();
    let (ten_thousand, hundred_million) = match language {
        "zh-Hans" => ("万", "亿"),
        "zh-Hant" | "zh-HK" => ("萬", "億"),
        "ja" => ("万", "億"),
        "ko" => ("만", "억"),
        _ => ("", ""),
    };
    if !ten_thousand.is_empty() {
        return if value < 1e4 {
            format!("{value}")
        } else if value < 1e8 {
            format!("{}{ten_thousand}", trim(value / 1e4))
        } else {
            format!("{}{hundred_million}", trim(value / 1e8))
        };
    }
    if value < 1e3 {
        format!("{value}")
    } else if value < 1e6 {
        format!("{}K", trim(value / 1e3))
    } else if value < 1e9 {
        format!("{}M", trim(value / 1e6))
    } else {
        format!("{}B", trim(value / 1e9))
    }
}

/// Whole from 100 up, else one decimal without a trailing ".0".
fn trim(value: f64) -> String {
    if value >= 100.0 {
        format!("{value:.0}")
    } else {
        let text = format!("{value:.1}");
        text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
    }
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// Whether [id] has the shape of a YouTube playlist or album id
/// (`PL…`, `OLAK5uy_…`), so it can go into a request unchanged.
pub(crate) fn is_playlist_id(id: &str) -> bool {
    (10..=64).contains(&id.len())
        && !id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The row for one entry of the core's listing, none for what is not a
/// playable video, a playlist or a channel (an entry without a valid id).
fn summary(entry: &Value, language: &str) -> Option<VideoSummary> {
    let id = entry.get("id")?.as_str()?;
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .map(cut)
            .unwrap_or_default()
    };
    match entry.get("ie_key").and_then(Value::as_str) {
        Some("Youtube") if is_video_id(id) => {}
        Some("YoutubeTab") if crate::channel::is_channel_id(id) => {
            let followers = entry.get("channel_follower_count").and_then(Value::as_f64);
            return Some(VideoSummary {
                age: Some(text("description")).filter(|d| !d.is_empty()),
                members: false,
                starts: None,
                published: None,
                id: id.to_owned(),
                kind: "channel".to_owned(),
                title: text("title"),
                channel: text("uploader_id"),
                channel_id: id.to_owned(),
                seconds: None,
                views: followers,
                live: false,
                length: String::new(),
                count: followers
                    .map(|n| format_count(n, language))
                    .unwrap_or_default(),
                thumbnail: crate::channel::picture(entry.get("thumbnails")),
            });
        }
        Some("YoutubeTab") if is_playlist_id(id) => {
            return Some(VideoSummary {
                age: None,
                members: false,
                starts: None,
                published: None,
                id: id.to_owned(),
                kind: "playlist".to_owned(),
                title: text("title"),
                channel: text("channel"),
                channel_id: String::new(),
                seconds: None,
                views: None,
                live: false,
                length: String::new(),
                count: entry
                    .get("playlist_count")
                    .and_then(Value::as_u64)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                thumbnail: crate::channel::picture(entry.get("thumbnails")),
            });
        }
        _ => return None,
    }
    crate::church::note_description(id, &text("description"));
    let live = entry.get("live_status").and_then(Value::as_str) == Some("is_live");
    let views = entry
        .get("view_count")
        .or_else(|| entry.get("concurrent_view_count"))
        .and_then(Value::as_f64);
    let seconds = entry
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|_| !live);
    let short = lumtub_extractor::filter::ShortInfo {
        url: text("url"),
        text: format!("{} {}", text("title"), text("description")),
        duration: seconds.map(|s| s as i64),
        listed: false,
    };
    if lumtub_extractor::filter::is_short(&short) {
        crate::filters::note_short(id);
    }
    let members = entry.get("availability").and_then(Value::as_str) == Some("subscriber_only");
    if members {
        crate::account::note_members(id);
    }
    Some(VideoSummary {
        age: entry
            .get("age")
            .and_then(Value::as_str)
            .map(|age| age.chars().take(MAX_AGE).collect()),
        members,
        starts: (entry.get("live_status").and_then(Value::as_str) == Some("is_upcoming"))
            .then(|| entry.get("release_timestamp").and_then(Value::as_f64))
            .flatten(),
        published: entry.get("timestamp").and_then(Value::as_f64),
        id: id.to_owned(),
        kind: "video".to_owned(),
        title: text("title"),
        channel: text("channel"),
        channel_id: entry
            .get("channel_id")
            .and_then(Value::as_str)
            .filter(|id| crate::channel::is_channel_id(id))
            .unwrap_or_default()
            .to_owned(),
        seconds,
        views,
        live,
        length: seconds.map(clock).unwrap_or_default(),
        count: views.map(|v| format_count(v, language)).unwrap_or_default(),
        thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    })
}

/// The page of results in YouTube's answer [answer]. Linear in the answer
/// (the core's parser walks it once with its own limits); keeps at most
/// [MAX_ROWS] rows, each id once; counts are written for `language`.
pub(crate) fn page(answer: &Value, language: &str) -> SearchPage {
    page_where(answer, language, |_, _| true)
}

/// [page] keeping only the rows `keep` takes, given each result's entry
/// (which has the description the rows leave out) and its row.
pub(crate) fn page_where(
    answer: &Value,
    language: &str,
    keep: impl Fn(&Value, &VideoSummary) -> bool,
) -> SearchPage {
    let read = listing::page(answer);
    let mut videos: Vec<VideoSummary> = Vec::new();
    for entry in &read.entries {
        if videos.len() >= MAX_ROWS {
            break;
        }
        let Some(video) = summary(entry, language).filter(|v| keep(entry, v)) else {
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

/// The rows of the entries yt-dlp listed, at most [MAX_ROWS], each id once.
pub(crate) fn rows(entries: &[Value], language: &str) -> Vec<VideoSummary> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .filter_map(|entry| summary(entry, language))
        .filter(|v| seen.insert(v.id.clone()))
        .take(MAX_ROWS)
        .collect()
}

/// [page] with the videos Settings' filters hide left out
/// ([crate::filters]), for lists that were not opened for one channel.
pub(crate) fn filtered(mut page: SearchPage) -> SearchPage {
    page.videos.retain(crate::filters::keep);
    page
}

/// [filtered] for a search for [query] (`filters::keep_searched`).
pub(crate) fn searched(mut page: SearchPage, query: &str) -> SearchPage {
    page.videos
        .retain(|v| crate::filters::keep_searched(v, query));
    page
}

/// How many videos of one list are taken before the next one's turn.
const RUN: usize = 3;

/// [lists] taken in turn, [RUN] from each, each video once.
pub(crate) fn interleave(lists: Vec<Vec<VideoSummary>>) -> Vec<VideoSummary> {
    let mut out: Vec<VideoSummary> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut lists: Vec<std::vec::IntoIter<VideoSummary>> =
        lists.into_iter().map(Vec::into_iter).collect();
    loop {
        let mut any = false;
        for list in &mut lists {
            for video in list.by_ref().take(RUN) {
                any = true;
                if seen.insert(video.id.clone()) {
                    out.push(video);
                }
            }
        }
        if !any {
            return out;
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_search_keeps_to_the_shorter_of_two_periods() {
        let date = |own, code| Filters::of(Mode::Popular, own, 0).within(code).date;
        assert_eq!(date(0, 3), 3);
        assert_eq!(date(5, 3), 3);
        assert_eq!(date(2, 3), 2);
        assert_eq!(date(4, 0), 4);
    }

    #[test]
    fn explore_params_match_the_flutter_app() {
        // searchParams(type: videos, sort: views, date: month) and
        // searchParams(type: live, sort: views).
        let params = |mode, date| Filters::of(mode, date, 0).params().unwrap_or_default();
        assert_eq!(params(Mode::Popular, period_code("month")), "CAMSBAgEEAE=");
        assert_eq!(params(Mode::LiveViewers, 0), "CAMSAkAB");
        assert_eq!(params(Mode::Latest, 0), "CAISAhAB");
        // SearchFilter.videos's own sp, and nothing for no filters.
        let videos = Filters {
            kind: 1,
            ..Filters::default()
        };
        assert_eq!(videos.params().as_deref(), Some("EgIQAQ=="));
        assert_eq!(Filters::default().params(), None);
        // HD adds field 4 (0x20) to the filters, 4K field 14 (0x70).
        assert_eq!(
            videos.with_quality("hd").params().as_deref(),
            Some("EgQQASAB")
        );
        assert_eq!(videos.with_quality("any"), videos);
    }

    use super::*;

    #[test]
    fn lengths_and_counts_read_short() {
        assert_eq!(clock(245.0), "4:05");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(format_count(999.0, "en"), "999");
        assert_eq!(format_count(1234.0, "en"), "1.2K");
        assert_eq!(format_count(1960.0, "de"), "2K");
        assert_eq!(format_count(123_456.0, "en"), "123K");
        assert_eq!(format_count(34_500_000.0, "en"), "34.5M");
        assert_eq!(format_count(2_100_000_000.0, "en"), "2.1B");
        assert_eq!(format_count(9999.0, "zh-Hans"), "9999");
        assert_eq!(format_count(12_000.0, "zh-Hans"), "1.2万");
        assert_eq!(format_count(350_000_000.0, "ja"), "3.5億");
        assert_eq!(format_count(15_000.0, "ko"), "1.5만");
        assert_eq!(format_count(20_000.0, "zh-Hant"), "2萬");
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
        let read = page(&answer(vec![renderer("dQw4w9WgXcQ", "First")]), "en");
        assert_eq!(read.videos.len(), 1);
        let video = &read.videos[0];
        assert_eq!(video.id, "dQw4w9WgXcQ");
        assert_eq!(video.title, "First");
        assert_eq!(video.channel, "A channel");
        assert_eq!(video.seconds, Some(245.0));
        assert_eq!(video.views, Some(1234.0));
        assert!(!video.live);
        assert_eq!(video.length, "4:05");
        assert_eq!(video.count, "1.2K");
        assert_eq!(video.published, None);
        assert_eq!(
            video.thumbnail,
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
        );
        assert_eq!(read.continuation.as_deref(), Some("next-page"));
    }

    #[test]
    fn a_row_says_when_it_was_published() {
        let mut row = renderer("dQw4w9WgXcQ", "Old");
        row["videoRenderer"]["publishedTimeText"] = json!({"simpleText": "3 days ago"});
        let read = page(&answer(vec![row]), "en");
        assert!(read.videos[0].published.is_some());
    }

    #[test]
    fn repeated_and_malformed_entries_are_dropped() {
        let read = page(
            &answer(vec![
                renderer("dQw4w9WgXcQ", "First"),
                renderer("dQw4w9WgXcQ", "Again"),
                renderer("not-an-id", "Broken"),
                json!({"videoRenderer": {"title": "no id"}}),
                json!("not an object"),
            ]),
            "en",
        );
        assert_eq!(read.videos.len(), 1);
        assert_eq!(read.videos[0].title, "First");
    }

    #[test]
    fn rows_are_capped() {
        let ids: Vec<String> = (0..250).map(|n| format!("abcdefgh{n:03}")).collect();
        let items = ids.iter().map(|id| renderer(id, "t")).collect();
        assert_eq!(page(&answer(items), "en").videos.len(), MAX_ROWS);
    }

    #[test]
    fn lists_are_taken_in_turn_each_video_once() {
        let row = |id: &str| page(&answer(vec![renderer(id, id)]), "en").videos.remove(0);
        let mixed = interleave(vec![
            vec![row("aaaaaaaaaaa"), row("bbbbbbbbbbb")],
            vec![row("ccccccccccc"), row("aaaaaaaaaaa"), row("ddddddddddd")],
        ]);
        let ids: Vec<&str> = mixed.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd"]
        );
    }

    #[test]
    fn playlists_and_channels_are_rows_that_open_their_page() {
        let entry = json!({"_type": "url", "ie_key": "YoutubeTab", "id": "PLrowrowrow1", "title": "Genesis",
            "channel": "Bible", "playlist_count": 12, "thumbnails": [{"url": "https://i.ytimg.com/vi/x/hq.jpg"}]});
        let row = summary(&entry, "en").expect("a playlist row");
        assert_eq!(row.kind, "playlist");
        assert_eq!(row.count, "12");
        assert_eq!(row.thumbnail, "https://i.ytimg.com/vi/x/hq.jpg");
        let channel = json!({"_type": "url", "ie_key": "YoutubeTab", "id": "UCuAXFkgsw1L7xaCfnd5JJOw",
            "title": "Rick", "uploader_id": "@rick", "channel_follower_count": 4_200_000});
        let row = summary(&channel, "en").expect("a channel row");
        assert_eq!(
            (row.kind.as_str(), row.channel.as_str(), row.count.as_str()),
            ("channel", "@rick", "4.2M")
        );
        assert!(!is_playlist_id("PL/../x"));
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

    #[test]
    fn yt_dlp_entries_become_rows_once() {
        let video = serde_json::json!({"ie_key": "Youtube", "id": "dQw4w9WgXcQ", "title": "A", "duration": 61});
        let other = serde_json::json!({"ie_key": "Other", "id": "x"});
        let rows = super::rows(&[video.clone(), video, other], "en");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].length, "1:01");
    }
}
