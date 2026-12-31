//! Channels: a channel's page (its name, picture, subscribers and the
//! videos, Shorts, live streams, releases, playlists or posts of one tab,
//! from InnerTube's `/browse` as `YoutubeListing.channelTab` and
//! `CommunityPosts` ask in lib/youtube_listing.dart and
//! lib/community_posts.dart), the channel of a video on the
//! watch page (from `/next`), and the Subscriptions feed of followed
//! channels (their public Atom feeds, read by the core's `feed::parse`, as
//! lib/channel_feed.dart does).

use lumtub_extractor::filter::fold_name;
use std::collections::HashSet;

use lumtub_extractor::{counts, feed, listing, posts};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::comments::{CommentRating, PollChoice};
use crate::search::{self, CLIENT_VERSION, VideoSummary, format_count};
use crate::web_session::youtube_hl;

/// The tabs a channel page offers, in the Flutter app's order
/// (`ChannelTab`), each with its `/browse` `params`
/// (lib/youtube_listing.dart, lib/community_posts.dart); `search` is the
/// channel's own search.
const TABS: [(&str, &str); 8] = [
    ("videos", "EgZ2aWRlb3PyBgQKAjoA"),
    ("shorts", "EgZzaG9ydHPyBgUKA5oBAA=="),
    ("live", "EgdzdHJlYW1z8gYECgJ6AA=="),
    ("releases", "EghyZWxlYXNlc_IGBQoDsgEA"),
    ("playlists", "EglwbGF5bGlzdHPyBgQKAkIA"),
    ("podcasts", "Eghwb2RjYXN0c_IGBQoDugEA"),
    ("posts", "EgVwb3N0c_IGBAoCSgA="),
    ("search", "EgZzZWFyY2jyBgQKAloA"),
];

/// The orders a tab can be asked in, by YouTube's English names
/// (lib/channel_sort.dart `ChannelSort.youtubeName`).
const SORTS: [&str; 4] = ["Latest", "Popular", "Oldest", "Last video added"];

/// The most posts one page keeps (YouTube sends about 10).
const MAX_POSTS: usize = 40;

/// The longest channel name or picture address kept.
const MAX_TEXT: usize = 300;

/// The most nodes looked at for the subscriber count in a channel header.
const MAX_NODES: usize = 4_000;

/// The most videos the Subscriptions feed shows.
const MAX_FEED: usize = 1500;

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
    let read = lumtub_extractor::subscription_import::parse(file);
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

/// A community post (lib/community_posts.dart `CommunityPost`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PostSummary {
    pub id: String,
    pub text: String,
    /// When, as YouTube writes it ("2 days ago").
    pub published: String,
    pub likes: String,
    pub comments: String,
    /// The pictures' addresses.
    pub images: Vec<String>,
    /// The video the post shares.
    pub video: Option<VideoSummary>,
    /// A poll's choices.
    pub poll: Vec<String>,
    /// The poll's choices to vote for, in pages loaded signed in.
    pub choices: Vec<PollChoice>,
    /// How many voted, as YouTube wrote it; empty when unsaid.
    pub votes: String,
    /// Its like and dislike buttons; none signed out.
    pub rating: Option<CommentRating>,
}

/// A page of one of a channel's tabs.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ChannelPage {
    pub channel: ChannelSummary,
    /// The videos, Shorts, live streams, or the playlists and albums.
    pub videos: Vec<VideoSummary>,
    /// The posts of the posts tab.
    pub posts: Vec<PostSummary>,
    /// The token for the next page; none on the last.
    pub continuation: Option<String>,
    /// The tabs the channel has, named as [TABS]; empty when the answer
    /// does not say.
    pub tabs: Vec<String>,
    /// The orders YouTube offers for the tab, named as [SORTS].
    pub sorts: Vec<String>,
    /// The channel has no such tab, so nothing is listed.
    pub missing: bool,
}

impl ChannelPage {
    /// Names the channel on the videos that leave it out, as those of its
    /// own tabs do (`withChannel`). Only the first page says its name:
    /// `known` is what the caller has it under.
    pub(crate) fn named(mut self, id: &str, known: &str) -> Self {
        let name = if self.channel.name.is_empty() {
            cut(known)
        } else {
            self.channel.name.clone()
        };
        for video in self.videos.iter_mut().filter(|v| v.kind == "video") {
            if video.channel.is_empty() {
                video.channel.clone_from(&name);
            }
            if video.channel_id.is_empty() {
                id.clone_into(&mut video.channel_id);
            }
        }
        self
    }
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

/// The `/browse` request for [tab] of channel [id] (one of [TABS], else
/// Videos), searched for [query] when the tab is `search`; for page [id]
/// itself (a playlist's `VL…`) when [tab] is empty; or for the page after
/// [continuation].
pub(crate) fn request(id: &str, tab: &str, query: &str, continuation: Option<&str>) -> Value {
    let params = TABS
        .iter()
        .find(|(name, _)| *name == tab)
        .map_or(TABS[0].1, |(_, params)| params);
    let mut body = match continuation {
        Some(token) => json!({"continuation": token}),
        None if tab.is_empty() => json!({"browseId": id}),
        None if tab == "search" => json!({"browseId": id, "params": params, "query": query}),
        None => json!({"browseId": id, "params": params}),
    };
    body["context"] = json!({"client": client()});
    body
}

/// The `/browse` request for [sort] of a tab's first page [answer]: its
/// sort chip's continuation, or a playlists tab's other browse; none when
/// the tab does not offer it.
pub(crate) fn sorted(answer: &Value, sort: &str) -> Option<Value> {
    let mut body = listing::page(answer).sorts.remove(sort)?;
    body.as_object()?;
    body["context"] = json!({"client": client()});
    Some(body)
}

pub(crate) fn client() -> Value {
    json!({
        "clientName": "WEB",
        "clientVersion": CLIENT_VERSION,
        "hl": "en",
        "timeZone": "UTC",
        "utcOffsetMinutes": 0
    })
}

/// The last (largest) picture of a `thumbnails` list, as an https address.
pub(crate) fn picture(thumbnails: Option<&Value>) -> String {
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

/// The shortest text under [node] that counts subscribers ("1.2M
/// subscribers", not the spoken "1.2 million subscribers", which reads as
/// 12), looking at no more than [MAX_NODES] nodes.
fn subscriber_text(node: &Value) -> Option<String> {
    let mut stack = vec![node];
    let mut seen = 0;
    let mut found: Option<&String> = None;
    while let Some(value) = stack.pop() {
        seen += 1;
        if seen > MAX_NODES {
            break;
        }
        match value {
            Value::String(text) if text.contains("subscriber") => {
                if found.is_none_or(|f| text.len() < f.len()) {
                    found = Some(text);
                }
            }
            Value::Array(items) => stack.extend(items.iter().rev()),
            Value::Object(map) => stack.extend(map.values()),
            _ => {}
        }
    }
    found.cloned()
}

/// Subscribers in [text], from an answer asked in [hl], in short for
/// [language]; empty when none.
fn subscribers(text: Option<String>, hl: &str, language: &str) -> String {
    // "No subscribers" has no number to read.
    text.and_then(|t| counts::count_in(&t, hl).or_else(|| listing::count(&t)))
        .map(|n| format_count(n as f64, language))
        .unwrap_or_default()
}

/// Whether [text] holds every one of [words] (as [fold_name] leaves them),
/// as `searchChannel` matches a tab's titles.
pub(crate) fn matches(text: &str, words: &[String]) -> bool {
    let text = fold_name(text);
    words.iter().all(|w| text.contains(w.as_str()))
}

pub(crate) fn post(post: posts::Post) -> PostSummary {
    PostSummary {
        id: cut(&post.id),
        text: post.text.chars().take(MAX_TEXT * 20).collect(),
        published: cut(&post.published),
        likes: cut(&post.likes),
        comments: cut(&post.comments),
        images: post.images.iter().take(10).map(|i| cut(i)).collect(),
        video: post.video.filter(|v| search::is_video_id(&v.id)).map(|v| {
            let seconds = v.duration.map(f64::from);
            VideoSummary {
                age: None,
                members: false,
                starts: None,
                published: None,
                thumbnail: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", v.id),
                id: v.id,
                kind: "video".to_owned(),
                title: cut(&v.title),
                channel: cut(&v.channel),
                channel_id: String::new(),
                seconds,
                views: None,
                live: false,
                length: seconds.map(search::clock).unwrap_or_default(),
                count: String::new(),
            }
        }),
        poll: post.poll.iter().take(10).map(|c| cut(c)).collect(),
        choices: post
            .choices
            .into_iter()
            .take(10)
            .map(PollChoice::from)
            .collect(),
        votes: cut(&post.votes),
        rating: post.rating.map(CommentRating::from),
    }
}

/// Channel [id] and the [tab] (one of [TABS]) shown in `/browse` answer
/// [answer], counts written for [language]. The tab is [ChannelPage::missing]
/// when the answer names the channel's tabs and shows another one.
pub(crate) fn page(answer: &Value, id: &str, tab: &str, language: &str) -> ChannelPage {
    let meta = answer.pointer("/metadata/channelMetadataRenderer");
    let name = meta
        .and_then(|m| m.get("title"))
        .and_then(Value::as_str)
        .map(cut)
        .unwrap_or_default();
    let avatar = picture(meta.and_then(|m| m.pointer("/avatar/thumbnails")));
    let followers = answer.get("header").and_then(subscriber_text);
    let listed = listing::page(answer);
    let name_of = |t: &listing::ChannelTab| serde_json::to_value(t).ok();
    let tabs: Vec<String> = listed
        .tabs
        .iter()
        .flatten()
        .filter_map(name_of)
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect();
    let tabs: Vec<String> = TABS
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .filter(|name| tabs.contains(name))
        .collect();
    let shown = listed.selected_tab.as_ref().and_then(name_of);
    let missing = tab != "search"
        && !tabs.is_empty()
        && (!tabs.iter().any(|t| t == tab) || shown.is_some_and(|s| s != tab));
    let channel = ChannelSummary {
        id: id.to_owned(),
        name,
        avatar,
        // [client] asks `/browse` in English.
        subscribers: subscribers(followers, "en", language),
    };
    let sorts = SORTS
        .iter()
        .filter(|s| listed.sorts.contains_key(**s))
        .map(|s| (*s).to_owned())
        .collect();
    if missing {
        return ChannelPage {
            channel,
            videos: Vec::new(),
            posts: Vec::new(),
            continuation: None,
            tabs,
            sorts,
            missing,
        };
    }
    if tab == "posts" {
        let read = posts::page(answer);
        return ChannelPage {
            channel,
            videos: Vec::new(),
            posts: read.posts.into_iter().take(MAX_POSTS).map(post).collect(),
            continuation: read.continuation,
            tabs,
            sorts,
            missing,
        };
    }
    let read = search::page(answer, language);
    ChannelPage {
        channel,
        videos: read.videos,
        posts: Vec::new(),
        continuation: read.continuation,
        tabs,
        sorts,
        missing,
    }
}

/// The most channels of one video that are read.
const MAX_OWNERS: usize = 8;

/// The channels of the video in `/next` answer [answer], the uploader
/// first: one, or those that made it together (at most [MAX_OWNERS]), which
/// the answer lists instead of linking to one. Empty when it names none.
/// The answer is one asked in [language] (`details::request`).
pub(crate) fn owners(answer: &Value, language: &str) -> Vec<ChannelSummary> {
    let hl = youtube_hl(language);
    let renderer = answer
        .pointer("/contents/twoColumnWatchNextResults/results/results/contents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|c| c.pointer("/videoSecondaryInfoRenderer/owner/videoOwnerRenderer"));
    let Some(renderer) = renderer else {
        return Vec::new();
    };
    let linked = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| is_channel_id(id));
    let Some(id) = linked else {
        return renderer
            .pointer("/navigationEndpoint/showDialogCommand")
            .into_iter()
            .flat_map(listing::collaborators)
            .take(MAX_OWNERS)
            .map(|c| ChannelSummary {
                id: c.id,
                name: cut(&c.name),
                avatar: picture(Some(&json!([{"url": c.avatar.unwrap_or_default()}]))),
                subscribers: subscribers(c.followers, &hl, language),
            })
            .collect();
    };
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
    vec![ChannelSummary {
        id: id.to_owned(),
        name: cut(&name),
        avatar: picture(renderer.pointer("/thumbnail/thumbnails")),
        subscribers: subscribers(followers, &hl, language),
    }]
}

/// The latest videos of a channel read from its page, where its feed gave
/// none, each named after the channel as in a feed.
pub(crate) fn latest(page: ChannelPage) -> Vec<VideoSummary> {
    let ChannelPage {
        channel, videos, ..
    } = page;
    videos
        .into_iter()
        .filter(|v| v.kind == "video")
        .map(|video| VideoSummary {
            channel: channel.name.clone(),
            channel_id: channel.id.clone(),
            ..video
        })
        .collect()
}

/// The Subscriptions feed: the videos of the Atom feeds [feeds] (each a
/// channel's id and the feed's text) and those [read]
/// from pages, newest first, the undated last, at most [MAX_FEED], each
/// once. O(n log n) in the videos read.
pub(crate) fn merge(
    feeds: &[(String, String)],
    read: Vec<VideoSummary>,
    language: &str,
) -> Vec<VideoSummary> {
    let mut found = read;
    for (channel_id, xml) in feeds {
        for video in feed::parse(xml) {
            if !search::is_video_id(&video.id) {
                continue;
            }
            // Kept unless Settings hide Shorts.
            if video.short {
                crate::filters::note_short(&video.id);
            }
            let views = video.views.map(|v| v as f64);
            found.push(VideoSummary {
                age: None,
                members: false,
                starts: None,
                published: video
                    .published
                    .as_deref()
                    .and_then(lumtub_discover::wander::parse_time)
                    .map(|at| at as f64),
                id: video.id.clone(),
                kind: "video".to_owned(),
                title: cut(&video.title),
                channel: cut(&video.author),
                channel_id: channel_id.clone(),
                seconds: None,
                views,
                live: false,
                length: String::new(),
                count: views.map(|v| format_count(v, language)).unwrap_or_default(),
                thumbnail: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", video.id),
            });
        }
    }
    let day = |v: &VideoSummary| v.published.unwrap_or(f64::NEG_INFINITY);
    found.sort_by(|a, b| day(b).total_cmp(&day(a)));
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(crate::filters::keep_followed)
        .filter(|video| seen.insert(video.id.clone()))
        .take(MAX_FEED)
        .collect()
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
    fn requests_ask_for_the_tab_the_search_or_the_next_page() {
        let shorts = request(ID, "shorts", "", None);
        assert_eq!(shorts["params"], "EgZzaG9ydHPyBgUKA5oBAA==");
        assert_eq!(shorts["browseId"], ID);
        assert_eq!(request(ID, "nonsense", "", None)["params"], TABS[0].1);
        let search = request(ID, "search", "cats", None);
        assert_eq!(search["query"], "cats");
        assert!(request(ID, "videos", "cats", None).get("query").is_none());
        let next = request(ID, "videos", "", Some("T"));
        assert_eq!(next["continuation"], "T");
        assert!(next.get("browseId").is_none());
        assert_eq!(request("VLPL123", "", "", None), {
            let mut v = json!({"browseId": "VLPL123"});
            v["context"] = json!({"client": client()});
            v
        });
    }

    #[test]
    fn a_tab_the_channel_lacks_is_missing() {
        let tab = |title: &str, url: &str, selected: bool| json!({"tabRenderer": {"title": title, "selected": selected, "endpoint": {"commandMetadata": {"webCommandMetadata": {"url": url}}}}});
        let answer = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            tab("Home", "/@x/featured", false),
            tab("Videos", "/@x/videos", true),
            tab("Posts", "/@x/posts", false),
        ]}}});
        let read = page(&answer, ID, "videos", "en");
        assert_eq!(read.tabs, ["videos", "posts"]);
        assert!(!read.missing);
        let read = page(&answer, ID, "live", "en");
        assert!(read.missing);
        assert!(read.continuation.is_none());
        assert!(!page(&answer, ID, "search", "en").missing);
    }

    #[test]
    fn titles_match_every_word() {
        let words = vec!["rust".to_owned(), "nsh".to_owned()];
        assert!(matches("NSH and Rust", &words));
        assert!(!matches("Rust only", &words));
        assert!(matches("anything", &[]));
    }

    #[test]
    fn a_channel_answer_names_the_channel() {
        let answer = json!({
            "metadata": {"channelMetadataRenderer": {"title": "Rick", "avatar": {"thumbnails": [{"url": "https://yt3.example/s88"}, {"url": "https://yt3.example/s900"}]}}},
            "header": {"pageHeaderRenderer": {"content": {"rows": [{"parts": [{"text": {"content": "@rick"}}, {"text": {"content": "4.2M subscribers"}}, {"accessibilityLabel": "4.2 million subscribers"}]}]}}}
        });
        let read = page(&answer, ID, "videos", "en");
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
        let channels = owners(&answer, "en");
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].id, ID);
        assert_eq!(channels[0].name, "Rick Astley");
        assert_eq!(channels[0].avatar, "https://yt3.example/a");
        assert_eq!(channels[0].subscribers, "4.2M");
        assert!(owners(&json!({}), "en").is_empty());
    }

    #[test]
    fn subscribers_are_read_in_the_language_the_answer_was_asked_in() {
        for (language, said, short) in [
            ("fr", "1,23 M d’abonnés", 1_230_000),
            ("tr", "35 B abone", 35_000),
            ("de", "1,23 Mio. Abonnenten", 1_230_000),
            ("ar", "١٫٢ مليون مشترك", 1_200_000),
            ("hi", "1.2 लाख सदस्य", 120_000),
        ] {
            let answer = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
                {"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {
                    "navigationEndpoint": {"browseEndpoint": {"browseId": ID}},
                    "subscriberCountText": {"simpleText": said}
                }}}}
            ]}}}}});
            assert_eq!(
                owners(&answer, language)[0].subscribers,
                format_count(f64::from(short), language),
                "{said}"
            );
        }
    }

    #[test]
    fn the_watch_page_names_the_channels_of_a_video_made_together() {
        let row = |name: &str, handle: &str, id: &str| {
            json!({"listItemViewModel": {
                "title": {"content": name, "commandRuns": [{"onTap": {"innertubeCommand": {
                    "browseEndpoint": {"browseId": id}}}}]},
                "subtitle": {"content": format!("\u{200e}\u{2068}{handle}\u{2069} • \u{2068}2.61K subscribers\u{2069}")},
                "leadingAccessory": {"avatarViewModel": {"image": {"sources": [
                    {"url": format!("https://yt3.example/{handle}")}]}}}
            }})
        };
        let answer = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
            {"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {
                "attributedTitle": {"content": "First 24 and Second"},
                "navigationEndpoint": {"showDialogCommand": {"panelLoadingStrategy": {"inlineContent": {
                    "dialogViewModel": {"customContent": {"listViewModel": {"listItems": [
                        row("First 24", "@first24", ID),
                        row("Second", "@second", "UCeImxGuqQATmTCdr_NwACJA")
                    ]}}}}}}}
            }}}}
        ]}}}}});
        let channels = owners(&answer, "en");
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].id, ID);
        assert_eq!(channels[0].name, "First 24");
        assert_eq!(channels[0].avatar, "https://yt3.example/@first24");
        assert_eq!(channels[0].subscribers, "2.6K");
        assert_eq!(channels[1].id, "UCeImxGuqQATmTCdr_NwACJA");
        assert_eq!(channels[1].name, "Second");
    }

    #[test]
    fn feeds_merge_newest_first_with_shorts_marked() {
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
        let feeds = [(ID.to_owned(), one), (ID.to_owned(), two)];
        let videos = merge(&feeds, Vec::new(), "en");
        let titles: Vec<&str> = videos.iter().map(|v| v.title.as_str()).collect();
        assert_eq!(titles, vec!["Short", "New", "Old"]);
        assert!(crate::filters::listed_short("bbbbbbbbbbb"));
        assert_eq!(videos[0].channel_id, ID);

        // A channel without a feed, read from its page: in its place by
        // its day, an undated video last, under the channel's name.
        let on_page = |id: &str, title: &str, published: Option<f64>| VideoSummary {
            id: id.to_owned(),
            kind: "video".to_owned(),
            title: title.to_owned(),
            published,
            ..VideoSummary::default()
        };
        let page = ChannelPage {
            channel: ChannelSummary {
                id: ID.to_owned(),
                name: "Page".to_owned(),
                ..ChannelSummary::default()
            },
            videos: vec![
                on_page("ddddddddddd", "Undated", None),
                // 2026-01-15
                on_page("eeeeeeeeeee", "Between", Some(1_768_435_200.0)),
            ],
            ..ChannelPage::default()
        };
        let videos = merge(&feeds, latest(page), "en");
        let titles: Vec<&str> = videos.iter().map(|v| v.title.as_str()).collect();
        assert_eq!(titles, vec!["Short", "New", "Between", "Old", "Undated"]);
        assert_eq!(videos[2].channel, "Page");
    }

    #[test]
    fn videos_of_a_channels_tab_get_its_name() {
        let video = VideoSummary {
            kind: "video".into(),
            ..VideoSummary::default()
        };
        let guest = VideoSummary {
            channel: "Another".into(),
            ..video.clone()
        };
        let page = ChannelPage {
            videos: vec![video, guest],
            ..ChannelPage::default()
        }
        .named("UC1", "Known");
        assert_eq!(page.videos[0].channel, "Known");
        assert_eq!(page.videos[0].channel_id, "UC1");
        assert_eq!(page.videos[1].channel, "Another");
    }
}
