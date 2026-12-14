//! The module TSX calls for YouTube (`YouTube.search`, `YouTube.resolve`):
//! requests go through the core's HTTP client (`lumtub_core::http`), so
//! they keep the app's proxy, DNS, certificate and pinning rules, its
//! time limits and its body size cap; answers are parsed on the core's
//! runtime, off the engine thread.

use std::future::Future;

use lumtub_core::{http, quick};
use nsh_core::prelude::*;
use serde_json::Value;
use tokio::task::AbortHandle;

use crate::search::{self, MAX_QUERY, SearchPage};
use crate::stream::{self, Playable};

/// Aborts the core's task when the call that waits for it goes away (a
/// newer search replaced it, or its page closed), so nothing keeps running
/// for a screen that is gone (REQUIREMENTS.md section 1).
struct Abort(AbortHandle);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Runs [work] on the core's runtime (its HTTP client needs it) and waits
/// for it.
async fn on_core<T: Send + 'static>(
    work: impl Future<Output = Result<T, String>> + Send + 'static,
) -> Result<T, String> {
    let handle = http::runtime().spawn(work);
    let _abort = Abort(handle.abort_handle());
    handle
        .await
        .map_err(|_| "The request was stopped.".to_owned())?
}

/// POSTs [body] to InnerTube's [name] endpoint with [headers] and reads the
/// answer as JSON, within the core's size cap.
async fn innertube(
    name: &str,
    headers: &[(String, String)],
    body: &Value,
) -> Result<Value, String> {
    let mut request = http::client()
        .post(format!(
            "https://www.youtube.com/youtubei/v1/{name}?prettyPrint=false"
        ))
        .header("Content-Type", "application/json")
        .body(body.to_string());
    for (key, value) in headers {
        request = request.header(key.as_str(), value.as_str());
    }
    let response = request.send().await.map_err(|_| {
        "YouTube could not be reached. Check the connection and try again.".to_owned()
    })?;
    let status = response.status().as_u16();
    if status == 429 {
        return Err("YouTube asked to slow down. Wait a minute and try again.".to_owned());
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "YouTube answered with an error ({status}). Try again later."
        ));
    }
    let bytes = http::read_capped(response)
        .await
        .ok_or_else(|| "YouTube's answer was cut off or too large.".to_owned())?;
    serde_json::from_slice(&bytes).map_err(|_| "YouTube's answer could not be read.".to_owned())
}

fn web_headers() -> Vec<(String, String)> {
    [
        ("User-Agent", search::USER_AGENT),
        ("Accept-Language", "en"),
        ("Origin", "https://www.youtube.com"),
        ("X-YouTube-Client-Name", "1"),
        ("X-YouTube-Client-Version", search::CLIENT_VERSION),
        ("Cookie", "CONSENT=YES+cb; SOCS=CAI"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

/// YouTube: search and resolve videos.
#[module]
pub struct YouTube;

#[module]
impl YouTube {
    /// The first page of results for `query`, or the page after
    /// `continuation`. Rejects with a sentence to show when YouTube cannot
    /// be reached or answers with an error.
    pub async fn search(query: String, continuation: Option<String>) -> Result<SearchPage, String> {
        let query: String = query.trim().chars().take(MAX_QUERY).collect();
        if query.is_empty() && continuation.is_none() {
            return Ok(SearchPage {
                videos: Vec::new(),
                continuation: None,
            });
        }
        on_core(async move {
            let body = search::request(&query, continuation.as_deref());
            let answer = innertube("search", &web_headers(), &body).await?;
            Ok(search::page(&answer))
        })
        .await
    }

    /// Video `id` resolved for the player, its formats picked for this
    /// screen. Rejects with a sentence to show when the video cannot be
    /// started this way.
    pub async fn resolve(id: String) -> Result<Playable, String> {
        if !search::is_video_id(&id) {
            return Err("That is not a YouTube video.".to_owned());
        }
        let (width, height) = stream::screen();
        let settings = stream::settings(width, height);
        let (mut playable, addresses) = on_core(async move {
            let headers: Vec<(String, String)> = quick::headers()
                .as_object()
                .map(|h| {
                    h.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                        .collect()
                })
                .unwrap_or_default();
            let player = innertube("player", &headers, &quick::request(&id)).await?;
            stream::from_player(&player, &settings).ok_or_else(|| {
                "This video cannot be played here yet: the test shell has no yt-dlp fallback."
                    .to_owned()
            })
        })
        .await?;
        playable.source = stream::keep(addresses) as f64;
        Ok(playable)
    }
}
