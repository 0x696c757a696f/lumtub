//! What Wander's collections page and pool page show and change, as the
//! Flutter app's (lib/ui/wander/wander_collections_page.dart): the
//! collections turned on or off, added, updated and removed through the
//! core's store, a collection looked at before it is added, the favourites
//! written out as one to share, and how the pool is spread.

use lumtub_discover::{wander, wander_store};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::search::{self, VideoSummary};
use crate::wander::{BUILT_IN, WAYS, blocking, choices, core, open, strings};

/// Most groups of one dimension the pool page lists.
const MOST_SHARES: usize = 30;
/// Most videos written into a shared collection.
const MOST_SHARED: usize = 500;
/// The dimensions the pool page lists, in its order.
const GROUPS: [&str; 6] = [
    "languages",
    "topics",
    "regions",
    "decades",
    "sources",
    "heats",
];

/// A collection built into Lumtub.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderBuiltIn {
    pub id: String,
    pub title: String,
    pub author: String,
    pub videos: f64,
    pub enabled: bool,
}

/// A collection the user added: from a file, or subscribed to at an address.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderAdded {
    pub id: String,
    pub title: String,
    pub author: String,
    pub videos: f64,
    /// The host it is subscribed at; the file name it was imported from
    /// when it has no address.
    pub place: String,
    /// The address it is subscribed at; empty for one imported from a file.
    pub url: String,
    pub enabled: bool,
    pub related: Vec<WanderRelated>,
}

/// Another collection a curator recommends.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderRelated {
    pub url: String,
    pub title: String,
    /// Its host and the curator's note.
    pub detail: String,
}

/// The collections as the page lists them.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderCollections {
    pub built_in: Vec<WanderBuiltIn>,
    pub sources: Vec<WanderAdded>,
    /// The most collections the user may add.
    pub max_sources: f64,
    /// Why a collection was not read; empty when all were.
    pub problems: Vec<String>,
    /// The rule picks follow: `pure`, `diverse` or `free`.
    pub mode: String,
}

/// A collection checked and waiting to be added, or why it cannot be.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderPreview {
    pub error: String,
    pub text: String,
    pub url: String,
    pub origin: String,
    pub etag: String,
    pub last_modified: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub videos: f64,
    pub host: String,
}

/// The collections after asking the servers for newer versions.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderRefreshed {
    pub collections: WanderCollections,
    /// What went wrong, one line for each; empty when all went well.
    pub failed: Vec<String>,
}

/// How many of the pool's videos are in a group, and the chance the next
/// pick lands in it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderShare {
    pub key: String,
    pub chance: f64,
    pub count: f64,
}

/// One dimension's groups, the likeliest first.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderGroup {
    /// `languages`, `topics`, `regions`, `decades`, `sources` or `heats`.
    pub kind: String,
    pub shares: Vec<WanderShare>,
}

/// What the pool holds and the chance of each group at the next pick.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderPool {
    pub videos: f64,
    pub languages: f64,
    pub channels: f64,
    pub collections: f64,
    pub groups: Vec<WanderGroup>,
}

/// The rule picks follow and what they are made from, as the Flutter
/// app's "How the next video is picked" panel shows it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderRule {
    /// `pure`, `diverse` or `free`.
    pub mode: String,
    /// What Free wander balances, in order; Language and Topic until a
    /// Free wander is saved.
    pub balance: Vec<String>,
    /// How likely the most watched videos, the little-known ones and
    /// everything else are, each 0 to `max_weight`.
    pub hot: f64,
    pub cold: f64,
    pub other: f64,
    pub max_weight: f64,
    /// Whether only videos from before generative AI come.
    pub before_ai: bool,
}

/// A postcard someone sent, read from its link.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderCard {
    pub id: String,
    pub title: String,
    /// The moment as `m:ss` or `h:mm:ss`.
    pub moment: String,
    pub seconds: f64,
    pub message: String,
    pub from: String,
    /// Whether the block rules or filters hide the video.
    pub hidden: bool,
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn number(value: &Value, pointer: &str) -> f64 {
    value
        .pointer(pointer)
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

/// The host of address [url], empty when it has none.
fn host(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

fn related(summary: &Value) -> Vec<WanderRelated> {
    let listed = summary.get("related").and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .map(|r| {
            let url = text(r, "/url");
            let title = text(r, "/title");
            let note = text(r, "/note");
            let place = host(&url);
            let mut detail = vec![if place.is_empty() { url.clone() } else { place }];
            detail.extend(Some(note).filter(|n| !n.is_empty()));
            WanderRelated {
                title: if title.is_empty() { url.clone() } else { title },
                detail: detail.join(" · "),
                url,
            }
        })
        .collect()
}

/// The rule in the core's view.
fn rule(view: &Value) -> WanderRule {
    let mode = text(view, "/mode/kind");
    let balance = if mode == "free" {
        strings(view.pointer("/mode/balance"))
    } else {
        vec!["language".to_owned(), "topic".to_owned()]
    };
    let weight = |name: &str| number(view, &format!("/heat/{name}")).max(0.0);
    WanderRule {
        mode,
        balance,
        hot: weight("hot"),
        cold: weight("cold"),
        other: weight("other"),
        max_weight: number(view, "/max_weight"),
        before_ai: view.get("before_ai").and_then(Value::as_bool) == Some(true),
    }
}

/// The rule now.
pub(crate) async fn rule_now() -> WanderRule {
    blocking(|| rule(&open())).await.unwrap_or_default()
}

/// Keeps [wanted] as the rule: the mode, then the weights and the date
/// limit when they changed. The core's refusals are left unsaid, as the
/// Flutter app leaves them.
pub(crate) async fn set_rule(wanted: WanderRule) {
    let work = move || {
        if open().is_null() {
            return;
        }
        let mode = match wanted.mode.as_str() {
            "free" => json!({ "kind": "free", "balance": wanted.balance }),
            kind => json!({ "kind": kind }),
        };
        let view = core(
            wander_store::lumtub_wander_set_mode,
            &json!({ "mode": mode }),
        );
        let now = rule(&view);
        if (now.hot, now.cold, now.other, now.before_ai)
            != (wanted.hot, wanted.cold, wanted.other, wanted.before_ai)
        {
            core(
                wander_store::lumtub_wander_set_picking,
                &json!({
                    "heat": { "hot": wanted.hot as u32, "cold": wanted.cold as u32, "other": wanted.other as u32 },
                    "before_ai": wanted.before_ai,
                }),
            );
        }
    };
    blocking(work).await;
}

/// Lets every video come again, also those shown lately.
pub(crate) async fn forget_shown() {
    blocking(|| core(wander_store::lumtub_wander_forget_shown, &Value::Null)).await;
}

/// A postcard link for video [id] titled [title] from the moment [at] as
/// the user wrote it (`1:23`), with [message] and a signature [from]
/// (`WanderController.postcard`); the words travel inside the link. Or why
/// it cannot be made.
pub(crate) fn make_card(
    id: &str,
    title: &str,
    at: &str,
    message: &str,
    from: &str,
) -> Result<String, String> {
    let answer = core(
        lumtub_discover::postcard::lumtub_postcard_make,
        &json!({ "id": id, "at": at, "m": message, "n": title, "f": from }),
    );
    match answer.get("link").and_then(Value::as_str) {
        Some(link) => Ok(link.to_owned()),
        None => Err(text(&answer, "/error")),
    }
}

/// A moment of [seconds] as `m:ss` or `h:mm:ss`.
pub(crate) fn moment(seconds: f64) -> String {
    let answer = core(
        lumtub_discover::postcard::lumtub_postcard_moment,
        &json!({ "t": seconds.max(0.0) as u32 }),
    );
    text(&answer, "/at")
}

/// The postcard in [link], or why it does not read.
pub(crate) fn read_card(link: String) -> Result<WanderCard, String> {
    let answer = core(
        lumtub_discover::postcard::lumtub_postcard_read,
        &json!({ "link": link }),
    );
    if let Some(error) = answer.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let id = text(&answer, "/card/id");
    let title = text(&answer, "/card/n");
    let video = VideoSummary {
        id: id.clone(),
        title: if title.is_empty() {
            id.clone()
        } else {
            title.clone()
        },
        ..crate::wander::summary(&Value::Null)
    };
    Ok(WanderCard {
        hidden: !crate::filters::keep(&video),
        title,
        moment: text(&answer, "/at"),
        seconds: number(&answer, "/card/t"),
        message: text(&answer, "/card/m"),
        from: text(&answer, "/card/f"),
        id,
    })
}

/// The core's view as the page lists it.
fn collections(view: &Value) -> WanderCollections {
    let listed = |key: &str| {
        view.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let built = listed("built_in");
    WanderCollections {
        built_in: BUILT_IN
            .iter()
            .filter_map(|(id, _)| built.iter().find(|b| text(b, "/id") == *id))
            .map(|b| WanderBuiltIn {
                id: text(b, "/id"),
                title: text(b, "/collection/title"),
                author: text(b, "/collection/author"),
                videos: number(b, "/collection/videos"),
                enabled: b.get("enabled").and_then(Value::as_bool) != Some(false),
            })
            .collect(),
        sources: listed("sources")
            .iter()
            .map(|s| {
                let url = text(s, "/url");
                WanderAdded {
                    id: text(s, "/id"),
                    title: text(s, "/collection/title"),
                    author: text(s, "/collection/author"),
                    videos: number(s, "/collection/videos"),
                    place: if url.is_empty() {
                        text(s, "/origin")
                    } else {
                        host(&url)
                    },
                    url,
                    enabled: s.get("enabled").and_then(Value::as_bool) != Some(false),
                    related: s.get("collection").map(related).unwrap_or_default(),
                }
            })
            .collect(),
        max_sources: number(view, "/max_sources"),
        problems: strings(view.get("problems")),
        mode: text(view, "/mode/kind"),
    }
}

/// The view in core answer [answer], or why the core refused.
fn changed(answer: &Value) -> Result<WanderCollections, String> {
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None if answer.is_null() => Err("Wander is not open".to_owned()),
        None => Ok(collections(answer)),
    }
}

fn checked(
    text_: String,
    url: String,
    origin: String,
    etag: String,
    last_modified: String,
) -> WanderPreview {
    let answer = core(wander::lumtub_wander_check, &json!({ "text": text_ }));
    if let Some(error) = answer.get("error").and_then(Value::as_str) {
        return WanderPreview {
            error: error.to_owned(),
            ..WanderPreview::default()
        };
    }
    let collection = answer.get("collection").unwrap_or(&Value::Null);
    WanderPreview {
        title: text(collection, "/title"),
        author: text(collection, "/author"),
        description: text(collection, "/description"),
        videos: collection
            .get("entries")
            .and_then(Value::as_array)
            .map_or(0.0, |e| e.len() as f64),
        host: host(&url),
        text: text_,
        url,
        origin,
        etag,
        last_modified,
        error: String::new(),
    }
}

/// Checks [text], a collection's file, named [origin].
pub(crate) async fn check(text: String, origin: String) -> WanderPreview {
    blocking(move || checked(text, String::new(), origin, String::new(), String::new()))
        .await
        .unwrap_or_default()
}

/// Fetches the collection at [url] to look at; nothing is kept.
pub(crate) async fn look(url: String) -> WanderPreview {
    let work = move || {
        let url = url.trim().to_owned();
        let answer = core(
            lumtub_discover::wander_fetch::lumtub_wander_fetch,
            &json!({ "url": url }),
        );
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return WanderPreview {
                error: error.to_owned(),
                ..WanderPreview::default()
            };
        }
        if text(&answer, "/status") != "ok" {
            return WanderPreview {
                error: "the server sent nothing".to_owned(),
                ..WanderPreview::default()
            };
        }
        checked(
            text(&answer, "/text"),
            url,
            String::new(),
            text(&answer, "/etag"),
            text(&answer, "/last_modified"),
        )
    };
    blocking(work).await.unwrap_or_default()
}

/// The collections, for the page.
pub(crate) async fn list() -> Result<WanderCollections, String> {
    blocking(|| changed(&open()))
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Changes the store with core call [call] asking [ask]; the view after it.
pub(crate) async fn change(
    call: crate::wander::CoreCall,
    ask: Value,
) -> Result<WanderCollections, String> {
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        changed(&core(call, &ask))
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Adds a collection looked at.
pub(crate) async fn add(preview: WanderPreview) -> Result<WanderCollections, String> {
    change(
        wander_store::lumtub_wander_add,
        json!({
            "text": preview.text,
            "url": preview.url,
            "origin": preview.origin,
            "etag": preview.etag,
            "last_modified": preview.last_modified,
        }),
    )
    .await
}

/// Asks the servers of [ids] for newer versions.
pub(crate) async fn refresh(ids: Vec<String>) -> Result<WanderRefreshed, String> {
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        let answer = core(wander_store::lumtub_wander_refresh, &json!({ "ids": ids }));
        let view = answer.get("view").unwrap_or(&answer);
        Ok(WanderRefreshed {
            collections: changed(view)?,
            failed: strings(answer.get("failed")),
        })
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Reads the feeds of the channels the collections follow, when due; how
/// many were read.
pub(crate) async fn follow() -> f64 {
    let work = || {
        if open().is_null() {
            return 0.0;
        }
        let answer = core(wander_store::lumtub_wander_follow, &json!({}));
        if let Some(e) = answer["error"].as_str() {
            crate::app_warn!("Wander: the followed channels were not read: {e}");
        }
        let failed = strings(answer.get("failed")).len();
        if failed > 0 {
            crate::app_info!("Wander: {failed} channel feeds did not answer");
        }
        number(&answer, "/read")
    };
    let read = blocking(work).await.unwrap_or(0.0);
    discover().await;
    read
}

/// One of the searches of a round, as the core plans it.
#[derive(Debug, Clone, Default)]
struct Planned {
    query: String,
    topic: String,
    language: String,
    live: bool,
    older_than_years: u64,
    heat: String,
    min_views: Option<f64>,
    max_views: Option<f64>,
    min_seconds: Option<f64>,
    min_age: Option<f64>,
}

impl Planned {
    fn read(search: &Value) -> Planned {
        let number = |name: &str| search[name].as_f64();
        Planned {
            query: text(search, "/query"),
            topic: text(search, "/topic"),
            language: text(search, "/language"),
            live: search["live"].as_bool() == Some(true),
            older_than_years: search["older_than_years"].as_u64().unwrap_or(0),
            heat: text(search, "/heat"),
            min_views: number("min_views"),
            max_views: number("max_views"),
            min_seconds: number("min_seconds"),
            min_age: number("min_age"),
        }
    }

    /// Whether a find fits the search: no Short, stream not started or
    /// members' video, long and old enough, and views its heat keeps.
    fn takes(&self, v: &VideoSummary, now: f64) -> bool {
        let older = |age: f64| v.published.is_some_and(|at| now - at > age);
        v.kind == "video"
            && v.live == self.live
            && !v.members
            && v.starts.is_none()
            && (self.live || v.seconds.unwrap_or(0.0) >= 90.0)
            && (self.older_than_years == 0 || older(self.older_than_years as f64 * 365.0 * 86400.0))
            && self
                .min_views
                .is_none_or(|m| v.views.is_some_and(|n| n >= m))
            && self
                .max_views
                .is_none_or(|m| v.views.is_some_and(|n| n <= m))
            && self
                .min_seconds
                .is_none_or(|m| v.seconds.is_some_and(|n| n >= m))
            && self.min_age.is_none_or(older)
    }
}

/// The videos [planned] finds, filtered, and only those spoken in its
/// language (a camera rarely speaks, so live finds are not asked).
async fn search(planned: &Planned) -> Result<Vec<VideoSummary>, String> {
    let (language, hl) = crate::explore::wander_language(&planned.language);
    let query = match lumtub_discover::search_words::anchor(language) {
        Some(anchor) => format!("{} {anchor}", planned.query),
        None => planned.query.clone(),
    };
    let hot = planned.heat == "hot";
    let params = search::Filters {
        kind: if planned.live { 2 } else { 1 },
        sort: if hot { 3 } else { 0 },
        ..search::Filters::default()
    }
    .params();
    let wanted = if planned.live || hot { 20 } else { 40 };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    let mut found = Vec::new();
    let mut listed = 0;
    let mut continuation: Option<String> = None;
    loop {
        let body = search::request_in(
            &query,
            continuation.as_deref(),
            params.as_deref(),
            &hl,
            None,
        );
        let headers = crate::youtube::web_headers();
        let answer = crate::youtube::innertube("search", &headers, &body).await?;
        let page = search::page_where(&answer, &hl, |entry, _| {
            entry.get("is_short").and_then(Value::as_bool) != Some(true)
        });
        let count = page.videos.len();
        listed += count;
        found.extend(
            page.videos
                .into_iter()
                .filter(|v| planned.takes(v, now) && crate::filters::keep(v)),
        );
        continuation = page.continuation;
        if listed >= wanted || count == 0 || continuation.is_none() {
            break;
        }
    }
    let found = crate::portrait::without_portraits(found).await;
    if planned.live || planned.language.is_empty() {
        return Ok(found);
    }
    // -1: a language Explore does not offer, told only as another one.
    let target = if language == lumtub_extractor::filter::Language::Any {
        -1
    } else {
        language as i64
    };
    let asks: Vec<_> = found
        .into_iter()
        .map(|v| {
            tokio::spawn(async move {
                let told = crate::learning_level_language::check(&v, target).await;
                told.kept.then(|| own_title(v, told.title))
            })
        })
        .collect();
    let mut spoken = Vec::new();
    for ask in asks {
        spoken.extend(ask.await.ok().flatten());
    }
    Ok(spoken)
}

/// `video` under the uploader's own title, where it was told: a listing's
/// may be YouTube's translation.
fn own_title(mut video: VideoSummary, told: String) -> VideoSummary {
    if !told.is_empty() {
        video.title = told;
    }
    video
}

/// Seconds since 1970 as a collection writes a date.
fn stamp(at: f64) -> String {
    let at = at as i64;
    let (year, month, day) = crate::downloads::civil(at.div_euclid(86400));
    let t = at.rem_euclid(86400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        t / 3600,
        t / 60 % 60,
        t % 60
    )
}

/// A find as the core keeps it.
fn found_video(planned: &Planned, v: VideoSummary) -> Value {
    let mut out = json!({
        "video_id": v.id,
        "title": v.title,
        "channel": v.channel,
        "channel_id": v.channel_id,
        "topic": planned.topic,
        "language": if planned.live { "" } else { planned.language.as_str() },
        "live": planned.live,
        "views": v.views.map(|n| n as u64),
        "seconds": v.seconds.map(|n| n as u64),
    });
    if !planned.heat.is_empty() {
        out["heat"] = planned.heat.as_str().into();
    }
    if let Some(at) = v.published {
        out["published_at"] = stamp(at).into();
    }
    out
}

/// Wander's own round of searches, when one is due (`_discover`): fixed
/// words over topics and languages the core chooses, never anything about
/// the user. One round at a time, one search at a time.
async fn discover() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let work = crate::youtube::on_core(async {
        let plan = blocking(|| core(wander_store::lumtub_wander_search_plan, &json!({})))
            .await
            .unwrap_or_default();
        let searches: Vec<Planned> = plan["searches"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Planned::read)
            .collect();
        if searches.is_empty() {
            return Ok(());
        }
        let mut videos = Vec::new();
        let mut failed = 0;
        for planned in &searches {
            let answer = tokio::time::timeout(Duration::from_secs(40), search(planned)).await;
            match answer {
                Ok(Ok(found)) => {
                    videos.extend(found.into_iter().map(|v| found_video(planned, v)));
                }
                _ => failed += 1,
            }
        }
        if failed == searches.len() {
            crate::app_info!("Wander: none of its {failed} searches answered; trying again later");
            return Ok(());
        }
        let count = videos.len();
        let kept = blocking(move || {
            core(
                wander_store::lumtub_wander_found,
                &json!({ "videos": videos }),
            )
        })
        .await
        .unwrap_or_default();
        match kept["error"].as_str() {
            Some(e) => crate::app_warn!("Wander: what its searches found was not kept: {e}"),
            None => crate::app_info!(
                "Wander: {count} videos found by {} searches",
                searches.len()
            ),
        }
        Ok(())
    });
    let _ = work.await;
    BUSY.store(false, Ordering::Release);
}

/// Writes the videos in [videos], a JSON list of `{id, title, channel,
/// channelId, published}`, as a collection to share in the download folder; its path.
pub(crate) async fn export(
    title: String,
    author: String,
    description: String,
    videos: String,
    today: String,
) -> Result<String, String> {
    let listed: Vec<Value> = serde_json::from_str(&videos).map_err(|e| e.to_string())?;
    let entries: Vec<Value> = listed
        .iter()
        .take(MOST_SHARED)
        .map(|v| {
            let id = text(v, "/id");
            let title = text(v, "/title");
            let mut entry = json!({
                "video_id": id,
                "title": if title.is_empty() { &id } else { &title },
            });
            for (key, name) in [("channel", "/channel"), ("channel_id", "/channelId")] {
                let value = text(v, name);
                if !value.is_empty() {
                    entry[key] = value.into();
                }
            }
            if let Some(at) = v.get("published").and_then(Value::as_f64) {
                entry["published_at"] = stamp(at).into();
            }
            entry
        })
        .collect();
    let mut collection = json!({
        "schema_version": 1,
        "title": title,
        "author": author,
        "entries": entries,
    });
    if !description.is_empty() {
        collection["description"] = description.into();
    }
    crate::youtube::on_core(async move {
        let answer = core(wander::lumtub_wander_export, &collection);
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let name = format!("Lumtub_collection_{today}.json");
        let path = crate::local_files::export_staging(&name)?;
        std::fs::write(&path, text(&answer, "/text")).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await
}

/// How the pool under the page's choices is spread.
pub(crate) async fn spread(
    way: String,
    topic: String,
    language: String,
    source: String,
    today: String,
) -> Result<WanderPool, String> {
    if !WAYS.contains(&way.as_str()) {
        return Err(format!("there is no way called {way}"));
    }
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        let asked = choices(&way, topic, language, source, &today);
        let answer = core(
            wander_store::lumtub_wander_spread,
            &json!({ "choices": asked }),
        );
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let count = |name: &str| {
            answer
                .pointer(&format!("/spread/{name}"))
                .and_then(Value::as_object)
                .map_or(0.0, |m| m.len() as f64)
        };
        let groups = GROUPS
            .iter()
            .map(|kind| {
                let counts = answer.pointer(&format!("/spread/{kind}"));
                let mut shares: Vec<WanderShare> = counts
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .map(|(key, n)| WanderShare {
                        key: key.clone(),
                        count: n.as_f64().unwrap_or(0.0),
                        chance: number(&answer, &format!("/chances/{kind}/{key}")).clamp(0.0, 1.0),
                    })
                    .collect();
                shares.sort_by(|a, b| b.chance.total_cmp(&a.chance));
                shares.truncate(MOST_SHARES);
                WanderGroup {
                    kind: (*kind).to_owned(),
                    shares,
                }
            })
            .filter(|group| !group.shares.is_empty())
            .collect();
        Ok(WanderPool {
            videos: number(&answer, "/spread/videos"),
            languages: count("languages"),
            channels: number(&answer, "/spread/creators"),
            collections: count("sources"),
            groups,
        })
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collection_is_checked_before_it_is_added() {
        let good = r#"{"schema_version":1,"title":"T","author":"A","entries":[{"video_id":"dQw4w9WgXcQ","title":"X"}]}"#;
        let preview = checked(
            good.into(),
            "https://example.org/a.json".into(),
            String::new(),
            String::new(),
            String::new(),
        );
        assert_eq!(preview.error, "");
        assert_eq!(preview.videos, 1.0);
        assert_eq!(preview.host, "example.org");
        let bad = checked(
            "nope".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        );
        assert!(!bad.error.is_empty());
    }

    #[test]
    fn a_related_collection_shows_its_host_and_note() {
        let summary = json!({"related": [
            {"url": "https://example.org/b.json", "title": "", "note": "Birds"},
            {"url": "https://example.org/c.json", "title": "C", "note": ""},
        ]});
        let listed = related(&summary);
        assert_eq!(listed[0].title, "https://example.org/b.json");
        assert_eq!(listed[0].detail, "example.org · Birds");
        assert_eq!(listed[1].detail, "example.org");
    }

    #[test]
    fn the_rule_reads_the_mode_weights_and_date_limit() {
        let view = json!({
            "mode": {"kind": "free", "balance": ["region", "heat"]},
            "heat": {"hot": 3, "cold": 0, "other": 1},
            "max_weight": 10,
            "before_ai": true,
        });
        let free = rule(&view);
        assert_eq!(free.balance, ["region", "heat"]);
        assert_eq!((free.hot, free.cold, free.other), (3.0, 0.0, 1.0));
        assert!(free.before_ai);
        let diverse = rule(&json!({"mode": {"kind": "diverse"}, "max_weight": 10}));
        assert_eq!(diverse.balance, ["language", "topic"]);
        assert!(!diverse.before_ai);
    }

    #[test]
    fn a_postcard_link_is_read_with_its_moment_and_words() {
        let link = lumtub_discover::postcard::make(lumtub_discover::postcard::Postcard {
            v: 1,
            id: "dQw4w9WgXcQ".into(),
            t: 83,
            m: "Listen".into(),
            n: "A song".into(),
            f: "Me".into(),
        })
        .unwrap();
        let card = read_card(link).unwrap();
        assert_eq!(card.moment, "1:23");
        assert_eq!(card.seconds, 83.0);
        assert_eq!(
            (card.title.as_str(), card.message.as_str()),
            ("A song", "Listen")
        );
        assert_eq!(card.from, "Me");
        assert!(read_card("https://evil.example/#e30".into()).is_err());
    }

    #[test]
    fn a_written_postcard_reads_back_and_a_bad_moment_is_refused() {
        let link = make_card("dQw4w9WgXcQ", "A song", "1:23", "Listen", "Me").unwrap();
        let card = read_card(link).unwrap();
        assert_eq!((card.moment.as_str(), card.seconds), ("1:23", 83.0));
        assert_eq!(card.from, "Me");
        // No moment means the start.
        let start = read_card(make_card("dQw4w9WgXcQ", "A song", "", "", "").unwrap()).unwrap();
        assert_eq!(start.seconds, 0.0);
        let bad = make_card("dQw4w9WgXcQ", "A song", "soon", "", "");
        assert!(bad.unwrap_err().starts_with("write the moment"));
        assert_eq!(moment(3723.0), "1:02:03");
    }

    #[test]
    fn a_search_takes_what_fits_and_files_it() {
        let planned = Planned {
            heat: "cold".into(),
            language: "it".into(),
            max_views: Some(100.0),
            ..Planned::default()
        };
        let mut video = crate::wander::summary(&json!({"video_id": "aaaaaaaaaaa"}));
        video.seconds = Some(600.0);
        video.views = Some(50.0);
        video.published = Some(86400.0);
        assert!(planned.takes(&video, 1e9));
        let filed = found_video(&planned, video.clone());
        assert_eq!(filed["published_at"], "1970-01-02T00:00:00Z");
        assert_eq!(filed["language"], "it");
        video.views = Some(500.0);
        assert!(!planned.takes(&video, 1e9));
    }

    #[test]
    fn the_view_lists_the_built_in_collections_in_order() {
        let view = json!({
            "built_in": [
                {"id": "radio", "enabled": false, "collection": {"title": "R", "videos": 2}},
                {"id": "daily-life", "enabled": true, "collection": {"title": "D", "videos": 3}},
            ],
            "sources": [{"id": "mine", "url": "", "origin": "mine.json", "enabled": true,
                         "collection": {"title": "M", "author": "Me", "videos": 1}}],
            "max_sources": 32,
            "mode": {"kind": "diverse"},
        });
        let listed = collections(&view);
        assert_eq!(listed.built_in[0].id, "daily-life");
        assert!(!listed.built_in[1].enabled);
        assert_eq!(listed.sources[0].place, "mine.json");
        assert!(listed.sources[0].url.is_empty());
        assert_eq!(listed.mode, "diverse");
    }

    #[test]
    fn a_find_takes_the_uploaders_title_and_a_date_is_written_out() {
        let video = VideoSummary {
            title: "Listed".into(),
            ..VideoSummary::default()
        };
        assert_eq!(own_title(video.clone(), String::new()).title, "Listed");
        assert_eq!(own_title(video, "Own".into()).title, "Own");
        assert_eq!(stamp(86400.0), "1970-01-02T00:00:00Z");
    }
}
