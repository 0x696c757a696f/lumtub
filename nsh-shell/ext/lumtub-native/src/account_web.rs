//! What the account does for the user with the cookie sign-in, as the
//! website does it (lib/youtube_web_account.dart `WebAccountApi`, and
//! lib/youtube_account_feed.dart for the account's own pages): no Google
//! Cloud client, no daily quota. Writes are made for something the user did,
//! so the system's prompt to open the cookies may come up.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use lumtub_extractor::listing;
use lumtub_extractor::playlist_sync::{Entry, requests};

use crate::account::HistoryPage;
use crate::channel::ChannelSummary;
use crate::google_api::RemotePlaylist;
use crate::search::{self, VideoSummary};
use crate::web_session::{Answer, Unsent, post};
use crate::youtube::message;

/// What the website sends to subscribe and to unsubscribe.
const SUBSCRIBE_PARAMS: &str = "EgIIAhgA";
const UNSUBSCRIBE_PARAMS: &str = "CgIIAhgA";
/// The ids of Watch Later and Liked videos.
pub(crate) const LIKED: &str = "LL";
/// The account's pages.
pub(crate) const HOME: &str = "FEwhat_to_watch";
const HISTORY: &str = "FEhistory";
const PLAYLISTS: &str = "FEplaylist_aggregation";
/// The "You" page, which lists the playlists too: read when YouTube
/// refuses [PLAYLISTS] (it answers 401 to some accounts).
const LIBRARY: &str = "FElibrary";
const CHANNELS: &str = "FEchannels";

/// The most videos and pages an account playlist's own page is read for.
const MAX_ITEMS: usize = 5000;
const ITEM_PAGES: usize = 50;
/// The same for its copy in the library, as the Data API's limit.
const COPY_ITEMS: usize = crate::google_api::MAX_PLAYLIST_ITEMS;
const COPY_PAGES: usize = 10;

fn signed_out() -> String {
    message(
        "Sign in with a browser (cookies) in Settings › YouTube account first",
        &[],
    )
}

/// A change made for something the user did: the answer's JSON.
async fn send(endpoint: &str, body: Value) -> Result<Value, String> {
    let answer = match post(endpoint, body, "en", true).await {
        Ok(answer) => answer,
        Err(Unsent::SignedOut | Unsent::Declined) => return Err(signed_out()),
        Err(Unsent::Broken(why)) => return Err(why),
    };
    if answer.status != 200 {
        crate::app_info!(
            "YouTube answered {} to {endpoint}: {}",
            answer.status,
            said(&answer.json())
        );
        return Err(if (400..500).contains(&answer.status) {
            message(
                "YouTube does not accept this action from the current sign-in",
                &[],
            )
        } else {
            message("YouTube returned {0}", &[&answer.status.to_string()])
        });
    }
    Ok(answer.json())
}

/// What a refusal's [answer] says of itself, cut short for the log (which
/// redacts it); nothing else of the body, which may name the account.
fn said(answer: &Value) -> String {
    let error = &answer["error"];
    let words = error["message"].as_str().or(error["status"].as_str());
    words.unwrap_or_default().chars().take(200).collect()
}

/// The first value under [key] anywhere in [node], depth first.
pub(crate) fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    match node {
        Value::Object(map) => map
            .get(key)
            .or_else(|| map.values().find_map(|value| find(value, key))),
        Value::Array(list) => list.iter().find_map(|value| find(value, key)),
        _ => None,
    }
}

/// The text of a `simpleText` or `runs` node.
pub(crate) fn text_of(node: Option<&Value>) -> String {
    let Some(node) = node else {
        return String::new();
    };
    match node["simpleText"].as_str() {
        Some(text) => text.to_owned(),
        None => node["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|run| run["text"].as_str())
            .collect(),
    }
}

/// The account's name and picture in an `account/accounts_list` answer.
pub(crate) fn read_me(answer: &Value) -> (Option<String>, Option<String>) {
    let account =
        find(answer, "accountItem").or_else(|| find(answer, "activeAccountHeaderRenderer"));
    let name = account
        .map(|a| text_of(a.get("accountName")))
        .filter(|name| !name.is_empty());
    let photo = account
        .and_then(|a| a.pointer("/accountPhoto/thumbnails"))
        .and_then(Value::as_array)
        .and_then(|list| list.last())
        .and_then(|picture| picture["url"].as_str())
        .filter(|url| url.starts_with("https://"))
        .map(|url| url.chars().take(300).collect());
    (name, photo)
}

/// The account's name and picture; none when it cannot be read.
pub(crate) async fn me() -> (Option<String>, Option<String>) {
    match post("account/accounts_list", json!({}), "en", false).await {
        Ok(Answer { status: 200, body }) => {
            read_me(&serde_json::from_slice(&body).unwrap_or_default())
        }
        _ => (None, None),
    }
}

/// One page of the account's own, asked in English, which the core reads
/// counts and dates in; none when signed out.
async fn browse(body: Value) -> Result<Option<Value>, String> {
    let answer = match post("browse", body, "en", false).await {
        Ok(answer) => answer,
        Err(Unsent::SignedOut | Unsent::Declined) => return Ok(None),
        Err(Unsent::Broken(why)) => return Err(why),
    };
    if answer.status != 200 {
        return Err(message(
            "YouTube returned {0}",
            &[&answer.status.to_string()],
        ));
    }
    Ok(Some(answer.json()))
}

/// A page of the account's watch history, the first or the one [more]
/// names; Shorts are left out. [today] is the day it is here, in days since
/// 1970, and counts are written for [language].
pub(crate) async fn history(
    more: Option<String>,
    today: i64,
    language: &str,
) -> Result<HistoryPage, String> {
    let body = match more {
        Some(token) => json!({"continuation": token}),
        None => json!({"browseId": HISTORY}),
    };
    let answer = browse(body).await?.ok_or_else(signed_out)?;
    Ok(read_history(&answer, today, language))
}

/// Whether the listing [entry] is a Short, by its address.
fn is_short_address(entry: &Value) -> bool {
    entry["url"]
        .as_str()
        .is_some_and(|u| u.contains("/shorts/"))
}

fn read_history(answer: &Value, today: i64, language: &str) -> HistoryPage {
    let watched = RefCell::new(HashMap::new());
    let page = search::page_where(answer, language, |entry, video| {
        if is_short_address(entry) {
            return false;
        }
        if let Some(days) = entry["shelf"]
            .as_str()
            .and_then(|day| listing::days_ago(day, today))
        {
            watched.borrow_mut().entry(video.id.clone()).or_insert(days);
        }
        true
    });
    let watched = watched.into_inner();
    HistoryPage {
        days: page
            .videos
            .iter()
            .map(|v| watched.get(&v.id).copied().map(f64::from))
            .collect(),
        videos: page.videos,
        continuation: page.continuation,
    }
}

/// The rows of the account's page [browse_id], page after page, at most
/// [pages] pages and [limit] rows, each once, counts written for [language].
/// Shorts are left out; [reorder_playlist] reads its entries by itself and
/// keeps them.
pub(crate) async fn feed(
    browse_id: &str,
    pages: usize,
    limit: usize,
    language: &str,
) -> Result<Vec<VideoSummary>, String> {
    let mut body = json!({"browseId": browse_id});
    let (mut seen, mut tokens) = (HashSet::new(), HashSet::new());
    let mut found = Vec::new();
    // A playlist says what each page it reads gave.
    let traced = browse_id.starts_with("VL");
    for number in 1..=pages {
        let asked = std::time::Instant::now();
        let Some(answer) = browse(body).await? else {
            return Ok(found);
        };
        let page = search::page_where(&answer, language, |entry, _| !is_short_address(entry));
        if traced {
            crate::app_info!(
                "Signed-in {browse_id} page {number}: {} entries in {} ms{}",
                page.videos.len(),
                asked.elapsed().as_millis(),
                if page.continuation.is_some() {
                    ", more to read"
                } else {
                    ""
                }
            );
        }
        found.extend(
            page.videos
                .into_iter()
                .filter(|v| seen.insert(v.id.clone())),
        );
        found.truncate(limit);
        match page.continuation {
            Some(next) if found.len() < limit && tokens.insert(next.clone()) => {
                body = json!({"continuation": next});
            }
            _ => break,
        }
    }
    Ok(found)
}

/// The channels the account is subscribed to.
pub(crate) async fn subscriptions() -> Result<Vec<ChannelSummary>, String> {
    Ok(feed(CHANNELS, 50, usize::MAX, "en")
        .await?
        .into_iter()
        .filter(|row| row.kind == "channel")
        .map(|row| ChannelSummary {
            id: row.id,
            name: row.title,
            avatar: row.thumbnail,
            subscribers: String::new(),
        })
        .collect())
}

/// The most pages the account's playlists are read over: an account can
/// have hundreds (185 in discussion #465), more than 5 pages hold.
const PLAYLIST_PAGES: usize = 20;

/// The account's own playlists; Watch Later and Liked videos, whose ids are
/// too short, are left out.
pub(crate) async fn playlists() -> Result<Vec<RemotePlaylist>, String> {
    let rows = match feed(PLAYLISTS, PLAYLIST_PAGES, usize::MAX, "en").await {
        Ok(rows) => rows,
        Err(e) => {
            crate::app_info!("{e}; reading the playlists from the You page");
            feed(LIBRARY, PLAYLIST_PAGES, usize::MAX, "en").await?
        }
    };
    Ok(rows
        .into_iter()
        .filter(|row| row.kind == "playlist")
        .map(|row| RemotePlaylist {
            id: row.id,
            title: row.title,
            count: row.count.parse().unwrap_or(0.0),
            thumbnail: Some(row.thumbnail)
                .filter(|url| url.starts_with("https://"))
                .unwrap_or_default(),
        })
        .collect())
}

/// The videos of the account's playlist [id], counts written for [language].
pub(crate) async fn playlist_items(id: &str, language: &str) -> Result<Vec<VideoSummary>, String> {
    videos_of(id, ITEM_PAGES, MAX_ITEMS, language).await
}

/// The videos of playlist [id] the library keeps a copy of.
pub(crate) async fn playlist_copy(id: &str, language: &str) -> Result<Vec<VideoSummary>, String> {
    videos_of(id, COPY_PAGES, COPY_ITEMS, language).await
}

async fn videos_of(
    id: &str,
    pages: usize,
    limit: usize,
    language: &str,
) -> Result<Vec<VideoSummary>, String> {
    let rows = feed(&format!("VL{id}"), pages, limit, language).await?;
    Ok(rows.into_iter().filter(|row| row.kind == "video").collect())
}

/// How the account rated [video]: `like`, `dislike` or `none`.
pub(crate) async fn rating(video: &str) -> &'static str {
    match post("next", json!({"videoId": video}), "en", false).await {
        Ok(answer) if answer.status == 200 => {
            lumtub_extractor::innertube::next(&answer.json(), 0, "en")
                .facts
                .rating
                .unwrap_or("none")
        }
        _ => "none",
    }
}

/// The endpoint that puts [rating] on a video.
pub(crate) fn rate_endpoint(rating: &str) -> &'static str {
    match rating {
        "like" => "like/like",
        "dislike" => "like/dislike",
        _ => "like/removelike",
    }
}

pub(crate) async fn rate(video: &str, rating: &str) -> Result<(), String> {
    send(rate_endpoint(rating), json!({"target": {"videoId": video}}))
        .await
        .map(drop)
}

/// How many videos one playlist request adds.
const PER_REQUEST: usize = 100;

/// Adds [videos] to [playlist] in this order, [PER_REQUEST] to a request.
pub(crate) async fn add_all_to_playlist(playlist: &str, videos: &[String]) -> Result<(), String> {
    for chunk in videos.chunks(PER_REQUEST) {
        let actions: Vec<Value> = chunk
            .iter()
            .map(|id| json!({"action": "ACTION_ADD_VIDEO", "addedVideoId": id}))
            .collect();
        let body = json!({"playlistId": playlist, "actions": actions});
        send("browse/edit_playlist", body).await?;
    }
    Ok(())
}

/// How many pages of a playlist are read to find its entries.
const ENTRY_PAGES: usize = 100;

/// Puts the account's playlist [id] on YouTube in the order of [wanted]
/// (video ids), moving only the entries out of place
/// (`WebAccountApi.reorderPlaylist`); how many entries moved.
pub(crate) async fn reorder_playlist(id: &str, wanted: &[String]) -> Result<usize, String> {
    let mut current = Vec::new();
    let mut body = json!({"browseId": format!("VL{id}")});
    let mut tokens = HashSet::new();
    for _ in 0..ENTRY_PAGES {
        let answer = match post("browse", body, "en", false).await {
            Ok(answer) => answer,
            Err(Unsent::SignedOut | Unsent::Declined) => return Err(signed_out()),
            Err(Unsent::Broken(why)) => return Err(why),
        };
        if answer.status != 200 {
            return Err(message(
                "YouTube returned {0}",
                &[&answer.status.to_string()],
            ));
        }
        let page = lumtub_extractor::listing::page(&answer.json());
        for entry in &page.entries {
            if let (Some(video), Some(set)) =
                (entry["id"].as_str(), entry["playlist_set_id"].as_str())
            {
                current.push(Entry {
                    video: video.to_owned(),
                    set: set.to_owned(),
                });
            }
        }
        match page.continuation {
            Some(next) if tokens.insert(next.clone()) => body = json!({"continuation": next}),
            _ => break,
        }
    }
    if current.is_empty() {
        return Err(message("YouTube did not list this playlist", &[]));
    }
    let mut moved = 0;
    for actions in requests(&current, wanted, PER_REQUEST) {
        moved += actions.as_array().map_or(0, Vec::len);
        send(
            "browse/edit_playlist",
            json!({"playlistId": id, "actions": actions}),
        )
        .await?;
    }
    Ok(moved)
}

/// Creates a private playlist; its id.
pub(crate) async fn create_playlist(title: &str) -> Result<String, String> {
    let answer = send(
        "playlist/create",
        json!({"title": title, "privacyStatus": "PRIVATE"}),
    )
    .await?;
    match answer["playlistId"].as_str().filter(|id| !id.is_empty()) {
        Some(id) => Ok(id.to_owned()),
        None => Err(message("YouTube did not make the playlist", &[])),
    }
}

pub(crate) async fn subscribe(channel: &str, on: bool) -> Result<(), String> {
    let (endpoint, body) = subscribe_request(channel, on);
    send(endpoint, body).await.map(drop)
}

/// Writes [text] in the comment box [params] names: a video's, from its
/// comments page, or a comment's reply box. Both endpoints take the text as
/// `commentText`, as the website sends it; YouTube answers 400 to any other
/// field name.
pub(crate) async fn comment(params: &str, text: &str, reply: bool) -> Result<(), String> {
    let (endpoint, body) = comment_request(params, text, reply);
    send(endpoint, body).await.map(drop)
}

/// Sends the [action] a comment's or a post's button brought.
pub(crate) async fn comment_action(action: &str) -> Result<(), String> {
    let body = json!({"actions": [action]});
    send("comment/perform_comment_action", body).await.map(drop)
}

/// The endpoint and body that post [text] in the box [params] names.
fn comment_request(params: &str, text: &str, reply: bool) -> (&'static str, Value) {
    let (endpoint, field) = if reply {
        ("comment/create_comment_reply", "createReplyParams")
    } else {
        ("comment/create_comment", "createCommentParams")
    };
    (endpoint, json!({"commentText": text, field: params}))
}

/// The endpoint and body that subscribe to [channel], or unsubscribe.
fn subscribe_request(channel: &str, on: bool) -> (&'static str, Value) {
    let (endpoint, params) = if on {
        ("subscription/subscribe", SUBSCRIBE_PARAMS)
    } else {
        ("subscription/unsubscribe", UNSUBSCRIBE_PARAMS)
    };
    (endpoint, json!({"channelIds": [channel], "params": params}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_account_is_found_in_the_accounts_list() {
        let answer = json!({"actions": [{"getMultiPageMenuAction": {"menu": {"multiPageMenuRenderer": {"sections": [{"accountSectionListRenderer": {"contents": [{"accountItemSectionRenderer": {"contents": [{"accountItem": {
            "accountName": {"simpleText": "Ann"},
            "accountPhoto": {"thumbnails": [{"url": "https://p/s"}, {"url": "https://p/l"}]}
        }}]}}]}}]}}}}]});
        assert_eq!(
            read_me(&answer),
            (Some("Ann".into()), Some("https://p/l".into()))
        );
        let header = json!({"x": {"activeAccountHeaderRenderer": {"accountName": {"runs": [{"text": "A"}, {"text": "nn"}]}, "accountPhoto": {"thumbnails": [{"url": "http://p"}]}}}});
        assert_eq!(read_me(&header), (Some("Ann".into()), None));
        assert_eq!(read_me(&json!({})), (None, None));
    }

    #[test]
    fn a_history_page_says_how_long_ago_each_video_was_watched() {
        let video = |id: &str| json!({"videoRenderer": {"videoId": id, "title": {"simpleText": id}, "viewCountText": {"simpleText": "155,000 views"}}});
        let day = |name: &str, videos: Vec<Value>| {
            json!({"itemSectionRenderer": {
                "header": {"itemSectionHeaderRenderer": {"title": {"simpleText": name}}},
                "contents": videos
            }})
        };
        let mut short = video("shortvideo1");
        short["videoRenderer"]["navigationEndpoint"] =
            json!({"commandMetadata": {"webCommandMetadata": {"url": "/shorts/shortvideo1"}}});
        let answer = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            day("Today", vec![video("historyvid1"), short]),
            // Watched again on another day: the last time counts.
            day("Yesterday", vec![video("historyvid1"), video("historyvid2")]),
            day("Long ago", vec![video("historyvid3")]),
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "MORE"}}}}
        ]}}}}]}}});
        let page = read_history(&answer, 20_811, "zh-Hans");
        let ids: Vec<_> = page.videos.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["historyvid1", "historyvid2", "historyvid3"]);
        assert_eq!(page.days, [Some(0.0), Some(1.0), None]);
        assert_eq!(page.videos[0].count, "15.5万");
        assert_eq!(page.continuation.as_deref(), Some("MORE"));
    }

    #[test]
    fn a_comment_and_its_reply_both_carry_commenttext() {
        let (endpoint, body) = comment_request("P1", "hello", false);
        assert_eq!(endpoint, "comment/create_comment");
        assert_eq!(
            body,
            json!({"commentText": "hello", "createCommentParams": "P1"})
        );
        let (endpoint, body) = comment_request("P2", "thanks", true);
        assert_eq!(endpoint, "comment/create_comment_reply");
        assert_eq!(
            body,
            json!({"commentText": "thanks", "createReplyParams": "P2"})
        );
        assert!(body.get("replyText").is_none());
    }

    #[test]
    fn a_subscription_is_the_websites_request() {
        let (endpoint, body) = subscribe_request("UC1", true);
        assert_eq!(endpoint, "subscription/subscribe");
        assert_eq!(body, json!({"channelIds": ["UC1"], "params": "EgIIAhgA"}));
        let (endpoint, body) = subscribe_request("UC1", false);
        assert_eq!(endpoint, "subscription/unsubscribe");
        assert_eq!(body["params"], "CgIIAhgA");
    }

    #[test]
    fn a_rating_is_put_with_the_websites_endpoint() {
        assert_eq!(rate_endpoint("like"), "like/like");
        assert_eq!(rate_endpoint("dislike"), "like/dislike");
        assert_eq!(rate_endpoint("none"), "like/removelike");
    }
}
