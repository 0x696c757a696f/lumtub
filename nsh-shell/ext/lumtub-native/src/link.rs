//! A YouTube link typed or pasted into search (lib/app/search_actions.dart
//! `search`, lib/link_video.dart, lib/channel_handle.dart): a video plays,
//! a channel, a handle or a playlist opens its page and a post opens its
//! channel's posts, instead of searching for the link's text.

use lumtub_extractor::posts;
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::channel::{self, ChannelSummary, PostSummary};
use crate::search::{self, VideoSummary};
use crate::video_facts;
use crate::youtube::{innertube, message, web_headers};

/// What a link leads to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Link {
    Video(String),
    Channel(String),
    Handle(String),
    Playlist(String),
    Post(String),
}

/// Where a link opens.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LinkTarget {
    /// `video`, `playlist`, `channel` or `post` (the channel's posts).
    pub kind: String,
    /// The video or playlist, its title and channel from YouTube when it
    /// answered.
    pub item: Option<VideoSummary>,
    /// The channel, or the post's author.
    pub channel: Option<ChannelSummary>,
    /// The post itself.
    pub post: Option<PostSummary>,
}

/// The YouTube hosts a link may name besides `youtu.be`.
const HOSTS: [&str; 4] = [
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
];

/// The link [text] is, if it is one: with or without `https://`, never
/// another scheme. Linear in its length.
pub(crate) fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    let rest = match text.find("://") {
        Some(at) if text[..at].eq_ignore_ascii_case("https") => &text[at + 3..],
        Some(_) => return None,
        None => text,
    };
    let rest = rest.split('#').next().unwrap_or_default();
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = address.split_once('/').unwrap_or((address, ""));
    let host = host.to_ascii_lowercase();
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let param = |name: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
    };
    if host == "youtu.be" {
        let id = parts.first().copied().unwrap_or_default();
        return search::is_video_id(id).then(|| Link::Video(id.to_owned()));
    }
    if !HOSTS.contains(&host.as_str()) {
        return None;
    }
    let video = match parts.as_slice() {
        ["shorts" | "live", id, ..] => id,
        _ => param("v"),
    };
    if search::is_video_id(video) {
        return Some(Link::Video(video.to_owned()));
    }
    let post = |id: &str| id.starts_with("Ug") && id.len() >= 12 && is_token(id);
    match parts.as_slice() {
        [] => None,
        ["playlist", ..] => {
            let id = param("list");
            search::is_playlist_id(id).then(|| Link::Playlist(id.to_owned()))
        }
        ["post", id, ..] if post(id) => Some(Link::Post((*id).to_owned())),
        _ if post(param("lb")) && parts.contains(&"community") => {
            Some(Link::Post(param("lb").to_owned()))
        }
        ["channel", id, ..] if channel::is_channel_id(id) => Some(Link::Channel((*id).to_owned())),
        [handle, ..] if is_handle(handle) => Some(Link::Handle((*handle).to_owned())),
        _ => None,
    }
}

fn is_token(id: &str) -> bool {
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `@` and up to 100 characters: handles may be in any script, so only
/// spaces and URL parts rule one out.
fn is_handle(text: &str) -> bool {
    text.strip_prefix('@').is_some_and(|name| {
        (1..=100).contains(&name.chars().count())
            && !name
                .chars()
                .any(|c| c.is_whitespace() || "/?#&".contains(c))
    })
}

/// Where [link] opens, asking YouTube for titles and ids; a sentence to
/// show when a handle or post leads nowhere.
pub(crate) async fn open(link: Link, language: &str) -> Result<LinkTarget, String> {
    let target = |kind: &str, item, channel| LinkTarget {
        kind: kind.to_owned(),
        item,
        channel,
        post: None,
    };
    let named = |id: String, name: String| ChannelSummary {
        id,
        name,
        avatar: String::new(),
        subscribers: String::new(),
    };
    Ok(match link {
        Link::Video(id) => {
            let address = format!("https://www.youtube.com/watch?v={id}");
            // Whether it is live has to be known before it is played.
            let (said, facts) = tokio::join!(oembed(&address), video_facts::at_once(&id));
            let card = summary(id, "video", said.as_ref());
            let card = match facts {
                Some(facts) => video_facts::now_known(card, &facts),
                None => card,
            };
            target("video", Some(card), None)
        }
        Link::Playlist(id) => {
            let said = oembed(&format!("https://www.youtube.com/playlist?list={id}")).await;
            target(
                "playlist",
                Some(summary(id, "playlist", said.as_ref())),
                None,
            )
        }
        Link::Channel(id) => target("channel", None, Some(named(id, String::new()))),
        Link::Handle(handle) => {
            let id = handle_channel(&handle)
                .await
                .ok_or_else(|| message("Could not find the channel {0}", &[&handle]))?;
            let name = handle.trim_start_matches('@').to_owned();
            target("channel", None, Some(named(id, name)))
        }
        Link::Post(id) => {
            let html = post_page(&id, language).await?;
            let facts = posts::page_facts(&html);
            let (Some(author), Some(found)) = (facts.author_id, linked_post(&html, &id)) else {
                return Err(message("No community posts found", &[]));
            };
            // A post's page names no picture of its channel.
            let picture = crate::youtube::YouTube::channel_pictures(vec![author.clone()]).await;
            let mut channel = named(author, facts.author_name);
            if let Some(found) = picture.into_iter().next() {
                channel.avatar = found.avatar;
            }
            LinkTarget {
                post: Some(channel::post(found)),
                ..target("post", None, Some(channel))
            }
        }
    })
}

/// The title and channel name of video [id], none when YouTube gives no
/// answer.
pub(crate) async fn names(id: &str) -> Option<(String, String)> {
    let said = oembed(&format!("https://www.youtube.com/watch?v={id}")).await?;
    let card = summary(id.to_owned(), "video", Some(&said));
    (!card.title.is_empty()).then_some((card.title, card.channel))
}

/// A card for [id] from YouTube's oEmbed answer [said], or with no title
/// when it gave none.
fn summary(id: String, kind: &str, said: Option<&Value>) -> VideoSummary {
    let text = |key: &str| {
        said.and_then(|s| s[key].as_str())
            .map_or(String::new(), |t| t.trim().to_owned())
    };
    let thumbnail = if kind == "video" {
        format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
    } else {
        text("thumbnail_url")
    };
    VideoSummary {
        age: None,
        kind: kind.to_owned(),
        title: text("title"),
        channel: text("author_name"),
        channel_id: String::new(),
        seconds: None,
        views: None,
        live: false,
        members: false,
        starts: None,
        published: None,
        length: String::new(),
        count: String::new(),
        thumbnail,
        id,
    }
}

/// YouTube's oEmbed answer for [address], none when it gave none.
async fn oembed(address: &str) -> Option<Value> {
    let encoded: String = address
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let response = http::client()
        .get(format!(
            "https://www.youtube.com/oembed?format=json&url={encoded}"
        ))
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    serde_json::from_slice(&http::read_capped(response).await?).ok()
}

/// The channel id of [handle], none when YouTube names none.
async fn handle_channel(handle: &str) -> Option<String> {
    let body = json!({
        "context": {"client": channel::client()},
        "url": format!("https://www.youtube.com/{handle}"),
    });
    let answer = innertube("navigation/resolve_url", &web_headers(), &body)
        .await
        .ok()?;
    let id = answer["endpoint"]["browseEndpoint"]["browseId"].as_str()?;
    channel::is_channel_id(id).then(|| id.to_owned())
}

/// Post [id] on its page [html], or the page's first (`CommunityPosts.single`).
fn linked_post(html: &str, id: &str) -> Option<posts::Post> {
    let mut found = posts::page(&posts::initial_data(html)?).posts;
    let at = found.iter().position(|p| p.id == id).unwrap_or(0);
    (at < found.len()).then(|| found.swap_remove(at))
}

/// The page of post [id].
async fn post_page(id: &str, language: &str) -> Result<String, String> {
    let hl = crate::web_session::youtube_hl(language);
    let accept = crate::web_session::accept_language(language);
    let mut request = http::client()
        .get(format!("https://www.youtube.com/post/{id}?hl={hl}"))
        .timeout(crate::youtube::ANSWER_LIMIT);
    for (key, value) in web_headers() {
        let value = if key == "Accept-Language" {
            accept.as_str()
        } else {
            value.as_str()
        };
        request = request.header(key, value);
    }
    let response = request
        .send()
        .await
        .map_err(|_| message("Couldn't connect. Check your network or proxy.", &[]))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(message("YouTube returned {0}", &[&status.to_string()]));
    }
    let html = http::read_capped(response)
        .await
        .ok_or_else(|| "YouTube's answer was cut off or too large.".to_owned())?;
    Ok(String::from_utf8_lossy(&html).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linked_post_is_read_from_its_page() {
        let post = |id: &str| json!({"backstagePostRenderer": {"postId": id}});
        let data = json!({"contents": [post("Ugfirst"), post("Ugsecond")]});
        let html = format!("<script>var ytInitialData = {data};</script>");
        let id = |asked| linked_post(&html, asked).map(|p| p.id);
        assert_eq!(id("Ugsecond").as_deref(), Some("Ugsecond"));
        assert_eq!(id("Uggone").as_deref(), Some("Ugfirst"));
        assert_eq!(linked_post("<html></html>", "Uggone"), None);
    }

    #[test]
    fn links_are_told_apart() {
        let video = Some(Link::Video("dQw4w9WgXcQ".into()));
        assert_eq!(parse("https://youtu.be/dQw4w9WgXcQ?t=3"), video);
        assert_eq!(parse("youtube.com/watch?v=dQw4w9WgXcQ&t=1"), video);
        assert_eq!(parse("https://m.youtube.com/shorts/dQw4w9WgXcQ"), video);
        assert_eq!(parse("HTTPS://WWW.YOUTUBE.COM/live/dQw4w9WgXcQ"), video);
        assert_eq!(
            parse("https://www.youtube.com/playlist?list=PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG"),
            Some(Link::Playlist("PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG".into()))
        );
        assert_eq!(
            parse("https://www.youtube.com/channel/UCuAXFkgsw1L7xaCfnd5JJOw/videos"),
            Some(Link::Channel("UCuAXFkgsw1L7xaCfnd5JJOw".into()))
        );
        assert_eq!(
            parse("youtube.com/@名字"),
            Some(Link::Handle("@名字".into()))
        );
        assert_eq!(
            parse("https://www.youtube.com/post/UgkxAbCdEfGhIjKl"),
            Some(Link::Post("UgkxAbCdEfGhIjKl".into()))
        );
        assert_eq!(
            parse("https://www.youtube.com/@x/community?lb=UgkxAbCdEfGhIjKl"),
            Some(Link::Post("UgkxAbCdEfGhIjKl".into()))
        );
    }

    #[test]
    fn other_text_is_searched() {
        for text in [
            "cats",
            "http://youtu.be/dQw4w9WgXcQ",
            "https://example.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/results?search_query=x",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
