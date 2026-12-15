//! Channels: a channel's page (its name, picture, subscribers and uploads,
//! from InnerTube's `/browse` as `YoutubeListing.channelTab` asks for the
//! Videos tab in lib/youtube_listing.dart), the channel of a video on the
//! watch page (from `/next`), and the Subscriptions feed of followed
//! channels (their public Atom feeds, read by the core's `feed::parse`, as
//! lib/channel_feed.dart does).

use lumtub_core::{feed, listing};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::search::{self, CLIENT_VERSION, VideoSummary, format_count};

/// The Videos tab's `params` (lib/youtube_listing.dart).
const VIDEOS_TAB: &str = "EgZ2aWRlb3PyBgQKAjoA";

/// The longest channel name or picture address kept.
const MAX_TEXT: usize = 300;

/// The most nodes looked at for the subscriber count in a channel header.
const MAX_NODES: usize = 4_000;

/// The most videos the Subscriptions feed shows.
const MAX_FEED: usize = 300;

/// A channel as pages show it.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ChannelSummary {
    /// Its id, `UC` and 22 more characters.
    pub id: String,
    pub name: String,
    /// Its picture's address; empty when the answer has none.
    pub avatar: String,
    /// Subscribers in short in the interface language ("1.2M", "120万"),
    /// for `{0} subscribers`; empty when hidden.
    pub subscribers: String,
}

/// The channels found in a follow list exported by another app.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct FollowImport {
    /// Each once, in the file's order, without pictures.
    pub channels: Vec<ChannelSummary>,
    /// Entries that named no channel.
    pub skipped: f64,
}

/// [channels] (id and name) as a NewPipe subscription export
/// (lib/subscription_import.dart `newPipeSubscriptions`), which NewPipe,
/// FreeTube and Lumtub import; channels whose id is not one are left out.
pub(crate) fn newpipe_export(channels: &[(String, String)]) -> String {
    let subscriptions: Vec<serde_json::Value> = channels
        .iter()
        .filter(|(id, _)| is_channel_id(id))
        .map(|(id, name)| {
            serde_json::json!({
                "service_id": 0,
                "url": format!("https://www.youtube.com/channel/{id}"),
                "name": name,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "app_version": "0.27.6",
        "app_version_int": 1004,
        "subscriptions": subscriptions,
    }))
    .unwrap_or_default()
}

/// The channels in a NewPipe, FreeTube, Google Takeout, OPML or Lumtub
/// export [file], at most [max] of them (the core's
/// `subscription_import::parse`, linear in the file).
pub(crate) fn import(file: &[u8], max: usize) -> FollowImport {
    let read = lumtub_core::subscription_import::parse(file);
    let over = read.channels.len().saturating_sub(max);
    FollowImport {
        channels: read
            .channels
            .into_iter()
            .take(max)
            .map(|(id, name)| ChannelSummary {
                id,
                name: cut(&name),
                ..ChannelSummary::default()
            })
            .collect(),
        skipped: (read.skipped + over) as f64,
    }
}

/// A page of a channel's uploads.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ChannelPage {
    pub channel: ChannelSummary,
    pub videos: Vec<VideoSummary>,
    /// The token for the next page; none on the last.
    pub continuation: Option<String>,
}

/// Whether [id] has the shape of a channel id, so it can go into a
/// request and an address unchanged.
pub(crate) fn is_channel_id(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// The `/browse` request for channel [id]'s Videos tab, or for the page
/// after [continuation].
pub(crate) fn request(id: &str, continuation: Option<&str>) -> Value {
    let client = json!({
        "clientName": "WEB",
        "clientVersion": CLIENT_VERSION,
        "hl": "en",
        "timeZone": "UTC",
        "utcOffsetMinutes": 0
    });
    match continuation {
        Some(token) => json!({"context": {"client": client}, "continuation": token}),
        None => json!({"context": {"client": client}, "browseId": id, "params": VIDEOS_TAB}),
    }
}

/// The last (largest) picture of a `thumbnails` list, as an https address.
fn picture(thumbnails: Option<&Value>) -> String {
    let url = thumbnails
        .and_then(Value::as_array)
        .and_then(|list| list.last())
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let url = url
        .strip_prefix("//")
        .map_or(url.to_owned(), |rest| format!("https://{rest}"));
    if url.starts_with("https://") {
        cut(&url)
    } else {
        String::new()
    }
}

/// The first text under [node] that counts subscribers ("1.2M
/// subscribers"), looking at no more than [MAX_NODES] nodes.
fn subscriber_text(node: &Value) -> Option<String> {
    let mut stack = vec![node];
    let mut seen = 0;
    while let Some(value) = stack.pop() {
        seen += 1;
        if seen > MAX_NODES {
            return None;
        }
        match value {
            Value::String(text) if text.contains("subscriber") => return Some(text.clone()),
            Value::Array(items) => stack.extend(items.iter().rev()),
            Value::Object(map) => stack.extend(map.values()),
            _ => {}
        }
    }
    None
}

/// Subscribers in [text] in short for [language]; empty when none.
fn subscribers(text: Option<String>, language: &str) -> String {
    text.and_then(|t| listing::count(&t))
        .map(|n| format_count(n as f64, language))
        .unwrap_or_default()
}

/// Channel [id] and its uploads in `/browse` answer [answer], counts
/// written for [language].
pub(crate) fn page(answer: &Value, id: &str, language: &str) -> ChannelPage {
    let meta = answer.pointer("/metadata/channelMetadataRenderer");
    let name = meta
        .and_then(|m| m.get("title"))
        .and_then(Value::as_str)
        .map(cut)
        .unwrap_or_default();
    let avatar = picture(meta.and_then(|m| m.pointer("/avatar/thumbnails")));
    let followers = answer.get("header").and_then(subscriber_text);
    let read = search::page(answer, language);
    ChannelPage {
        channel: ChannelSummary {
            id: id.to_owned(),
            name,
            avatar,
            subscribers: subscribers(followers, language),
        },
        videos: read.videos,
        continuation: read.continuation,
    }
}

/// The channel of the video in `/next` answer [answer], none when the
/// answer names none.
pub(crate) fn owner(answer: &Value, language: &str) -> Option<ChannelSummary> {
    let contents = answer
        .pointer("/contents/twoColumnWatchNextResults/results/results/contents")?
        .as_array()?;
    let renderer = contents
        .iter()
        .find_map(|c| c.pointer("/videoSecondaryInfoRenderer/owner/videoOwnerRenderer"))?;
    let id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| is_channel_id(id))?;
    let name: String = renderer
        .pointer("/title/runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .collect();
    let followers = renderer
        .pointer("/subscriberCountText/simpleText")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some(ChannelSummary {
        id: id.to_owned(),
        name: cut(&name),
        avatar: picture(renderer.pointer("/thumbnail/thumbnails")),
        subscribers: subscribers(followers, language),
    })
}

/// The Subscriptions feed: the videos of the Atom feeds [feeds] (each a
/// channel's id and the feed's text), newest first, Shorts left out, at
/// most [MAX_FEED], each once. O(n log n) in the videos read.
pub(crate) fn merge(feeds: &[(String, String)], language: &str) -> Vec<VideoSummary> {
    let mut found: Vec<(String, VideoSummary)> = Vec::new();
    for (channel_id, xml) in feeds {
        for video in feed::parse(xml) {
            if video.short || !search::is_video_id(&video.id) {
                continue;
            }
            let views = video.views.map(|v| v as f64);
            let summary = VideoSummary {
                id: video.id.clone(),
                title: cut(&video.title),
                channel: cut(&video.author),
                channel_id: channel_id.clone(),
                seconds: None,
                views,
                live: false,
                length: String::new(),
                count: views.map(|v| format_count(v, language)).unwrap_or_default(),
                thumbnail: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", video.id),
            };
            if crate::filters::keep_followed(&summary) {
                found.push((video.published.unwrap_or_default(), summary));
            }
        }
    }
    // RFC 3339 times of one feed format sort as text.
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<VideoSummary> = Vec::new();
    for (_, video) in found {
        if out.len() >= MAX_FEED {
            break;
        }
        if out.iter().all(|v| v.id != video.id) {
            out.push(video);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opml_export_gives_its_channels_up_to_the_most() {
        let opml = r#"<opml><body><outline text="YouTube">
            <outline text="One" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=UCaaaaaaaaaaaaaaaaaaaaaa"/>
            <outline text="Two" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=UCbbbbbbbbbbbbbbbbbbbbbb"/>
        </outline></body></opml>"#;
        let all = import(opml.as_bytes(), 10);
        assert_eq!(all.channels.len(), 2);
        assert_eq!(all.channels[0].name, "One");
        let one = import(opml.as_bytes(), 1);
        assert_eq!(one.channels.len(), 1);
        assert_eq!(one.skipped, 1.0);
    }

    const ID: &str = "UCuAXFkgsw1L7xaCfnd5JJOw";

    #[test]
    fn exports_read_back_as_the_same_channels() {
        let channels = vec![
            (
                "UCuAXFkgsw1L7xaCfnd5JJOw".to_owned(),
                "A \"quoted\" name".to_owned(),
            ),
            ("not a channel".to_owned(), "Nobody".to_owned()),
        ];
        let text = newpipe_export(&channels);
        let read = import(text.as_bytes(), 10);
        assert_eq!(read.channels.len(), 1);
        assert_eq!(read.channels[0].id, "UCuAXFkgsw1L7xaCfnd5JJOw");
        assert_eq!(read.channels[0].name, "A \"quoted\" name");
    }

    #[test]
    fn channel_ids_are_checked() {
        assert!(is_channel_id(ID));
        assert!(!is_channel_id("UCshort"));
        assert!(!is_channel_id("UCuAXFkgsw1L7xaCfnd5JJO/"));
        assert!(!is_channel_id("xxuAXFkgsw1L7xaCfnd5JJOw"));
    }

    #[test]
    fn a_channel_answer_names_the_channel() {
        let answer = json!({
            "metadata": {"channelMetadataRenderer": {"title": "Rick", "avatar": {"thumbnails": [{"url": "https://yt3.example/s88"}, {"url": "https://yt3.example/s900"}]}}},
            "header": {"pageHeaderRenderer": {"content": {"rows": [{"parts": [{"text": {"content": "@rick"}}, {"text": {"content": "4.2M subscribers"}}]}]}}}
        });
        let read = page(&answer, ID, "en");
        assert_eq!(read.channel.name, "Rick");
        assert_eq!(read.channel.avatar, "https://yt3.example/s900");
        assert_eq!(read.channel.subscribers, "4.2M");
        assert!(read.videos.is_empty());
    }

    #[test]
    fn the_watch_page_names_the_videos_channel() {
        let answer = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
            {"videoPrimaryInfoRenderer": {}},
            {"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {
                "title": {"runs": [{"text": "Rick Astley"}]},
                "navigationEndpoint": {"browseEndpoint": {"browseId": ID}},
                "thumbnail": {"thumbnails": [{"url": "//yt3.example/a"}]},
                "subscriberCountText": {"simpleText": "4.2M subscribers"}
            }}}}
        ]}}}}});
        let channel = owner(&answer, "en").expect("an owner");
        assert_eq!(channel.id, ID);
        assert_eq!(channel.name, "Rick Astley");
        assert_eq!(channel.avatar, "https://yt3.example/a");
        assert_eq!(channel.subscribers, "4.2M");
        assert!(owner(&json!({}), "en").is_none());
    }

    #[test]
    fn feeds_merge_newest_first_without_shorts() {
        let entry = |id: &str, title: &str, at: &str, link: &str| {
            format!(
                "<entry><yt:videoId>{id}</yt:videoId><title>{title}</title><link rel=\"alternate\" href=\"{link}\"/><author><name>A</name></author><published>{at}</published></entry>"
            )
        };
        let one = format!(
            "<feed>{}{}</feed>",
            entry(
                "aaaaaaaaaaa",
                "Old",
                "2026-01-01T00:00:00+00:00",
                "https://www.youtube.com/watch?v=aaaaaaaaaaa"
            ),
            entry(
                "bbbbbbbbbbb",
                "Short",
                "2026-03-01T00:00:00+00:00",
                "https://www.youtube.com/shorts/bbbbbbbbbbb"
            )
        );
        let two = format!(
            "<feed>{}</feed>",
            entry(
                "ccccccccccc",
                "New",
                "2026-02-01T00:00:00+00:00",
                "https://www.youtube.com/watch?v=ccccccccccc"
            )
        );
        let videos = merge(&[(ID.into(), one), (ID.into(), two)], "en");
        let titles: Vec<&str> = videos.iter().map(|v| v.title.as_str()).collect();
        assert_eq!(titles, vec!["New", "Old"]);
        assert_eq!(videos[0].channel_id, ID);
    }
}
