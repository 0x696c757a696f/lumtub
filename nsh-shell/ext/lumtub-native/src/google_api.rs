//! The parts of the YouTube Data API that Lumtub uses for a signed-in
//! Google account (lib/youtube_account.dart `YouTubeAccountApi`). A read
//! costs one unit of the client's daily quota, a change about 50.

use std::time::Duration;

use lumtub_net::http;
use nsh_core::prelude::*;
use reqwest::{Method, Url};
use serde_json::{Value, json};

use crate::channel::{self, ChannelSummary};
use crate::search::{self, VideoSummary};
use crate::youtube::message;

/// Playlists larger than this are cut, to keep syncing quick and cheap.
pub(crate) const MAX_PLAYLIST_ITEMS: usize = 500;
/// The most pages one list is read over.
const MAX_PAGES: usize = 100;
const BASE: &str = "https://www.googleapis.com/youtube/v3/";

/// A playlist of the signed-in account.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RemotePlaylist {
    pub id: String,
    pub title: String,
    /// Videos in it; 0 when not said.
    pub count: f64,
    /// An https address of its picture; empty without one.
    pub thumbnail: String,
}

/// How the account rated a video: `like`, `dislike` or `none`.
pub(crate) const RATINGS: [&str; 3] = ["like", "dislike", "none"];

/// The Data API refused a request.
#[derive(Debug, PartialEq)]
pub(crate) struct ApiError {
    pub status: u16,
    pub reason: Option<String>,
}

impl ApiError {
    /// The sentence to show (`YouTubeApiException.toString`).
    pub fn message(&self) -> String {
        let reason = self.reason.as_deref();
        match reason {
            Some("quotaExceeded" | "dailyLimitExceeded") => message(
                "Today's YouTube API quota is used up. Please sync again tomorrow.",
                &[],
            ),
            Some("accessNotConfigured") => message(API_NOT_ENABLED, &[]),
            Some("youtubeSignupRequired") => message(
                "This Google account doesn't have a YouTube channel yet",
                &[],
            ),
            Some("insufficientPermissions" | "ACCESS_TOKEN_SCOPE_INSUFFICIENT") => message(
                "Edit permission wasn't granted during sign-in. Please sign in to your Google account again",
                &[],
            ),
            Some("commentsDisabled") => message("Comments are turned off for this video", &[]),
            Some("videoRatingDisabled") => message(
                "The uploader turned off likes and dislikes for this video",
                &[],
            ),
            Some("forbidden") if self.status == 403 => message("YouTube rejected this action", &[]),
            Some("subscriptionForbidden") => message("Can't subscribe to this channel", &[]),
            Some("videoNotFound") => message("Video not found", &[]),
            _ if self.status == 401 => message("Sign-in expired. Please sign in again", &[]),
            _ if self.status == 0 => message("Couldn't connect. Check your network or proxy.", &[]),
            _ => message(
                "YouTube API request failed (HTTP {0}{1})",
                &[
                    &self.status.to_string(),
                    &reason.map(|r| format!(" · {r}")).unwrap_or_default(),
                ],
            ),
        }
    }
}

/// What the message says when the client's project has not turned the API on,
/// so the settings page can offer a way there.
pub(crate) const API_NOT_ENABLED: &str = "The Google Cloud project of this client has not enabled YouTube Data API v3. Click \"Enable it\", check that the project that owns this client is selected at the top, click \"Enable\", then wait a few minutes and sign in again.";

/// The `reason` of an error answer's first error.
pub(crate) fn error_reason(body: &str) -> Option<String> {
    let data: Value = serde_json::from_str(body).ok()?;
    data.pointer("/error/errors/0/reason")?
        .as_str()
        .map(str::to_owned)
}

fn text(node: &Value, key: &str) -> String {
    node.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect()
}

/// An https picture address, none for anything else.
fn avatar(thumbnails: Option<&Value>) -> Option<String> {
    let picture = thumbnails.and_then(|t| t.get("medium").or_else(|| t.get("default")))?;
    let url = picture.get("url")?.as_str()?;
    url.starts_with("https://")
        .then(|| url.chars().take(300).collect())
}

/// The account's channel name, its picture and its "liked videos" playlist.
pub(crate) struct Me {
    pub name: String,
    pub avatar: Option<String>,
    pub likes: Option<String>,
}

pub(crate) fn read_me(data: &Value) -> Me {
    let Some(channel) = data.pointer("/items/0").filter(|c| c.is_object()) else {
        return Me {
            name: String::new(),
            avatar: None,
            likes: None,
        };
    };
    let likes = channel
        .pointer("/contentDetails/relatedPlaylists/likes")
        .and_then(Value::as_str)
        .filter(|l| !l.is_empty());
    let snippet = channel.get("snippet");
    Me {
        name: snippet.map(|s| text(s, "title")).unwrap_or_default(),
        avatar: avatar(snippet.and_then(|s| s.get("thumbnails"))),
        likes: likes.map(str::to_owned),
    }
}

pub(crate) fn read_subscription(item: &Value) -> Option<ChannelSummary> {
    let snippet = item.get("snippet")?;
    let id = snippet.pointer("/resourceId/channelId")?.as_str()?;
    channel::is_channel_id(id).then(|| ChannelSummary {
        id: id.to_owned(),
        name: text(snippet, "title"),
        avatar: avatar(snippet.get("thumbnails")).unwrap_or_default(),
        subscribers: String::new(),
    })
}

pub(crate) fn read_playlist(item: &Value) -> Option<RemotePlaylist> {
    let id = item.get("id")?.as_str().filter(|id| !id.is_empty())?;
    Some(RemotePlaylist {
        id: id.to_owned(),
        title: item
            .get("snippet")
            .map(|s| text(s, "title"))
            .unwrap_or_default(),
        count: item
            .pointer("/contentDetails/itemCount")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        thumbnail: avatar(item.pointer("/snippet/thumbnails")).unwrap_or_default(),
    })
}

/// A row for a video of a playlist; none for a deleted or private video,
/// which has no owner and cannot be played.
pub(crate) fn read_playlist_item(item: &Value) -> Option<VideoSummary> {
    let snippet = item.get("snippet")?;
    let id = item
        .pointer("/contentDetails/videoId")
        .or_else(|| snippet.pointer("/resourceId/videoId"))?
        .as_str()
        .filter(|id| search::is_video_id(id))?;
    let owner = snippet.get("videoOwnerChannelId")?.as_str()?;
    Some(VideoSummary {
        age: None,
        members: false,
        starts: None,
        published: item
            .pointer("/contentDetails/videoPublishedAt")
            .and_then(Value::as_str)
            .and_then(lumtub_discover::wander::parse_time)
            .map(|at| at as f64),
        id: id.to_owned(),
        kind: "video".to_owned(),
        title: text(snippet, "title"),
        channel: text(snippet, "videoOwnerChannelTitle"),
        channel_id: if channel::is_channel_id(owner) {
            owner.to_owned()
        } else {
            String::new()
        },
        seconds: None,
        views: None,
        live: false,
        length: String::new(),
        count: String::new(),
        thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    })
}

/// The Data API as the signed-in Google account, with the access token [token].
pub(crate) struct Api<'a> {
    pub token: &'a str,
}

impl Api<'_> {
    async fn call(
        &self,
        method: Method,
        resource: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let broken = || ApiError {
            status: 0,
            reason: None,
        };
        let url =
            Url::parse_with_params(&format!("{BASE}{resource}"), query).map_err(|_| broken())?;
        let mut request = http::client()
            .request(method, url)
            .header("Authorization", format!("Bearer {}", self.token))
            .timeout(Duration::from_secs(20));
        if let Some(body) = body {
            request = request
                .header("Content-Type", "application/json; charset=utf-8")
                .body(body.to_string());
        }
        let response = request.send().await.map_err(|_| broken())?;
        let status = response.status().as_u16();
        let bytes = http::read_capped(response).await.ok_or_else(broken)?;
        let text = String::from_utf8_lossy(&bytes);
        if !(200..300).contains(&status) {
            return Err(ApiError {
                status,
                reason: error_reason(&text),
            });
        }
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }

    async fn get(&self, resource: &str, query: &[(&str, &str)]) -> Result<Value, ApiError> {
        self.call(Method::GET, resource, query, None).await
    }

    /// Every item of a list, page after page, at most [limit] of them.
    async fn pages<T>(
        &self,
        resource: &str,
        query: &[(&str, &str)],
        read: fn(&Value) -> Option<T>,
        limit: usize,
    ) -> Result<Vec<T>, ApiError> {
        let mut found = Vec::new();
        let mut page_token = String::new();
        for _ in 0..MAX_PAGES {
            let mut asked = query.to_vec();
            asked.push(("maxResults", "50"));
            if !page_token.is_empty() {
                asked.push(("pageToken", &page_token));
            }
            let data = self.get(resource, &asked).await?;
            for item in data["items"].as_array().into_iter().flatten() {
                found.extend(read(item));
                if found.len() >= limit {
                    return Ok(found);
                }
            }
            match data["nextPageToken"].as_str() {
                Some(next) => page_token = next.to_owned(),
                None => break,
            }
        }
        Ok(found)
    }

    pub async fn me(&self) -> Result<Me, ApiError> {
        let data = self
            .get(
                "channels",
                &[("part", "snippet,contentDetails"), ("mine", "true")],
            )
            .await?;
        Ok(read_me(&data))
    }

    pub async fn subscriptions(&self) -> Result<Vec<ChannelSummary>, ApiError> {
        let query = [
            ("part", "snippet"),
            ("mine", "true"),
            ("order", "alphabetical"),
        ];
        self.pages("subscriptions", &query, read_subscription, usize::MAX)
            .await
    }

    pub async fn playlists(&self) -> Result<Vec<RemotePlaylist>, ApiError> {
        let query = [("part", "snippet,contentDetails"), ("mine", "true")];
        self.pages("playlists", &query, read_playlist, usize::MAX)
            .await
    }

    pub async fn playlist_items(&self, id: &str) -> Result<Vec<VideoSummary>, ApiError> {
        let query = [("part", "snippet,contentDetails"), ("playlistId", id)];
        self.pages(
            "playlistItems",
            &query,
            read_playlist_item,
            MAX_PLAYLIST_ITEMS,
        )
        .await
    }

    /// `like`, `dislike` or `none`.
    pub async fn rating(&self, video: &str) -> Result<&'static str, ApiError> {
        let data = self.get("videos/getRating", &[("id", video)]).await?;
        let rating = data.pointer("/items/0/rating").and_then(Value::as_str);
        Ok(RATINGS
            .into_iter()
            .find(|r| Some(*r) == rating)
            .unwrap_or("none"))
    }

    pub async fn rate(&self, video: &str, rating: &str) -> Result<(), ApiError> {
        self.call(
            Method::POST,
            "videos/rate",
            &[("id", video), ("rating", rating)],
            None,
        )
        .await
        .map(drop)
    }

    /// Posts a top-level comment under [video].
    pub async fn comment(&self, video: &str, text: &str) -> Result<(), ApiError> {
        let body = json!({"snippet": {"videoId": video, "topLevelComment": {"snippet": {"textOriginal": text}}}});
        self.call(
            Method::POST,
            "commentThreads",
            &[("part", "snippet")],
            Some(body),
        )
        .await
        .map(drop)
    }

    /// Replies to comment [parent].
    pub async fn reply(&self, parent: &str, text: &str) -> Result<(), ApiError> {
        let body = json!({"snippet": {"parentId": parent, "textOriginal": text}});
        self.call(Method::POST, "comments", &[("part", "snippet")], Some(body))
            .await
            .map(drop)
    }

    pub async fn add_to_playlist(&self, playlist: &str, video: &str) -> Result<(), ApiError> {
        let body = json!({"snippet": {"playlistId": playlist, "resourceId": {"kind": "youtube#video", "videoId": video}}});
        self.call(
            Method::POST,
            "playlistItems",
            &[("part", "snippet")],
            Some(body),
        )
        .await
        .map(drop)
    }

    /// Creates a private playlist; its id.
    pub async fn create_playlist(&self, title: &str) -> Result<String, ApiError> {
        let body = json!({"snippet": {"title": title}, "status": {"privacyStatus": "private"}});
        let data = self
            .call(
                Method::POST,
                "playlists",
                &[("part", "snippet,status")],
                Some(body),
            )
            .await?;
        match data["id"].as_str().filter(|id| !id.is_empty()) {
            Some(id) => Ok(id.to_owned()),
            None => Err(ApiError {
                status: 200,
                reason: Some("noPlaylistId".to_owned()),
            }),
        }
    }

    pub async fn subscribe(&self, channel: &str) -> Result<(), ApiError> {
        let body =
            json!({"snippet": {"resourceId": {"kind": "youtube#channel", "channelId": channel}}});
        match self
            .call(
                Method::POST,
                "subscriptions",
                &[("part", "snippet")],
                Some(body),
            )
            .await
        {
            Err(e) if e.reason.as_deref() == Some("subscriptionDuplicate") => Ok(()),
            other => other.map(drop),
        }
    }

    pub async fn unsubscribe(&self, channel: &str) -> Result<(), ApiError> {
        let query = [("part", "id"), ("mine", "true"), ("forChannelId", channel)];
        let data = self.get("subscriptions", &query).await?;
        if let Some(id) = data.pointer("/items/0/id").and_then(Value::as_str) {
            self.call(Method::DELETE, "subscriptions", &[("id", id)], None)
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_account_is_read_from_its_channel() {
        let me = read_me(&json!({"items": [{
            "snippet": {"title": "Ann", "thumbnails": {"default": {"url": "https://a/d"}, "medium": {"url": "https://a/m"}}},
            "contentDetails": {"relatedPlaylists": {"likes": "LL123"}}
        }]}));
        assert_eq!(
            (me.name.as_str(), me.avatar.as_deref(), me.likes.as_deref()),
            ("Ann", Some("https://a/m"), Some("LL123"))
        );
        let none = read_me(&json!({"items": []}));
        assert!(none.name.is_empty() && none.avatar.is_none() && none.likes.is_none());
        assert!(
            read_me(
                &json!({"items": [{"snippet": {"thumbnails": {"medium": {"url": "http://a/m"}}}}]})
            )
            .avatar
            .is_none()
        );
    }

    #[test]
    fn subscriptions_need_a_channel_id() {
        let item = |id: &str| json!({"snippet": {"title": "T", "resourceId": {"channelId": id}, "thumbnails": {"default": {"url": "https://p"}}}});
        let id = format!("UC{}", "a".repeat(22));
        let channel = read_subscription(&item(&id)).unwrap();
        assert_eq!(
            (
                channel.id.as_str(),
                channel.name.as_str(),
                channel.avatar.as_str()
            ),
            (id.as_str(), "T", "https://p")
        );
        assert!(read_subscription(&item("nope")).is_none());
        assert!(read_subscription(&json!({})).is_none());
    }

    #[test]
    fn playlists_and_their_counts_are_read() {
        let list = read_playlist(
            &json!({"id": "PL1", "snippet": {"title": "Mix"}, "contentDetails": {"itemCount": 7}}),
        )
        .unwrap();
        assert_eq!(
            (list.id.as_str(), list.title.as_str(), list.count),
            ("PL1", "Mix", 7.0)
        );
        assert_eq!(list.thumbnail, "");
        let pictured = read_playlist(
            &json!({"id": "PL2", "snippet": {"thumbnails": {"medium": {"url": "https://p/m"}}}}),
        )
        .unwrap();
        assert_eq!(pictured.thumbnail, "https://p/m");
        assert!(read_playlist(&json!({"id": ""})).is_none());
    }

    #[test]
    fn deleted_and_private_videos_are_left_out_of_a_playlist() {
        let item = |id: &str, owner: Option<&str>| {
            let mut snippet =
                json!({"title": "V", "videoOwnerChannelTitle": "C", "resourceId": {"videoId": id}});
            if let Some(owner) = owner {
                snippet["videoOwnerChannelId"] = json!(owner);
            }
            json!({"snippet": snippet, "contentDetails": {"videoId": id}})
        };
        let owner = format!("UC{}", "b".repeat(22));
        let row = read_playlist_item(&item("dQw4w9WgXcQ", Some(&owner))).unwrap();
        assert_eq!(
            (
                row.id.as_str(),
                row.channel_id.as_str(),
                row.thumbnail.as_str()
            ),
            (
                "dQw4w9WgXcQ",
                owner.as_str(),
                "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
            )
        );
        assert!(read_playlist_item(&item("dQw4w9WgXcQ", None)).is_none());
        assert!(read_playlist_item(&item("short", Some(&owner))).is_none());
    }

    #[test]
    fn an_error_answers_with_its_reason() {
        let body = r#"{"error": {"errors": [{"reason": "quotaExceeded"}]}}"#;
        assert_eq!(error_reason(body).as_deref(), Some("quotaExceeded"));
        assert_eq!(error_reason("<html>"), None);
        let error = |status, reason: Option<&str>| {
            ApiError {
                status,
                reason: reason.map(str::to_owned),
            }
            .message()
        };
        assert!(error(403, Some("quotaExceeded")).starts_with("Today's YouTube API quota"));
        assert!(error(403, Some("forbidden")).starts_with("YouTube rejected"));
        assert!(error(401, None).starts_with("Sign-in expired"));
        assert_eq!(
            error(500, Some("backendError")),
            "YouTube API request failed (HTTP {0}{1})\u{1f}500\u{1f} · backendError"
        );
        assert_eq!(
            error(500, None),
            "YouTube API request failed (HTTP {0}{1})\u{1f}500\u{1f}"
        );
    }
}
