//! The module TSX calls for YouTube (`YouTube.search`, `YouTube.resolve`):
//! requests go through the core's HTTP client (`lumtub_net::http`), so
//! they keep the app's proxy, DNS, certificate and pinning rules, its
//! time limits and its body size cap; answers are parsed on the core's
//! runtime, off the engine thread.

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumtub_discover::search_words;
use lumtub_extractor::{posts, quick};
use lumtub_net::http;
use lumtub_settings::synced_storage::MAX_FOLLOWS;
use nsh_core::prelude::*;
use serde_json::Value;
use tokio::sync::{OnceCell, Semaphore};
use tokio::task::AbortHandle;

use crate::channel::{self, ChannelPage};
use crate::channel_order;
use crate::comments::{self, CommentPage};
use crate::details::{self, WatchDetails};
use crate::explore;
use crate::explore_listening::{self, Listening, Turn};
use crate::faith;
use crate::home;
use crate::local_video::{self, Found};
use crate::reconnect::Ask;
use crate::search::{self, MAX_QUERY, SearchPage, VideoSummary};
use crate::stream::{self, Playable};
use crate::{explore_kept, filters, portrait, proxy, relay};

/// Aborts the core's task when the call that waits for it goes away (a
/// newer search replaced it, or its page closed), so nothing keeps running
/// for a screen that is gone (REQUIREMENTS.md section 1).
struct Abort(AbortHandle);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What resolving says of a stream or premiere that has not started
/// (`FailureKind.upcoming`'s message); the watch page then waits for it.
const NOT_STARTED: &str = "This stream hasn't started yet. It will play as soon as it begins";

/// The most videos a playlist read whole takes in (`loadWholeYoutubePlaylist`).
const WHOLE_PLAYLIST: usize = 5000;
/// The videos read so far by the reading under way, and its number.
static PLAYLIST_READ: AtomicU64 = AtomicU64::new(0);
static PLAYLIST_RUN: AtomicU64 = AtomicU64::new(0);

/// Adds a page's videos not yet in `all`, up to [WHOLE_PLAYLIST]; whether
/// reading on can add more.
fn append_page(
    all: &mut Vec<VideoSummary>,
    seen: &mut HashSet<String>,
    page: Vec<VideoSummary>,
) -> bool {
    let before = all.len();
    let room = WHOLE_PLAYLIST - before;
    all.extend(
        page.into_iter()
            .filter(|v| seen.insert(v.id.clone()))
            .take(room),
    );
    all.len() > before && all.len() < WHOLE_PLAYLIST
}

/// How long a channel whose feed answered 404 is not asked again: some have
/// none at all, and asking on every reading only delays the fallback.
const FEED_MISSING: Duration = Duration::from_secs(24 * 3600);

/// Those channels and when they answered so, [MAX_FOLLOWS] at most.
static MISSING_FEEDS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

fn feed_missing(id: &str, now: Instant) -> bool {
    MISSING_FEEDS
        .lock()
        .expect("lock poisoned by a panic")
        .get(id)
        .is_some_and(|since| now.duration_since(*since) < FEED_MISSING)
}

fn note_feed_missing(id: &str, now: Instant) {
    let mut missing = MISSING_FEEDS.lock().expect("lock poisoned by a panic");
    if missing.len() >= MAX_FOLLOWS {
        missing.retain(|_, since| now.duration_since(*since) < FEED_MISSING);
        if missing.len() >= MAX_FOLLOWS {
            missing.clear();
        }
    }
    missing.insert(id.to_owned(), now);
}

/// How many channel feeds are read at once.
const FEEDS_AT_ONCE: usize = 8;
/// The most channels without a feed whose page is read instead, and how
/// many pages at once.
const MAX_PAGES: usize = 12;
const PAGES_AT_ONCE: usize = 2;
/// The most channels asked for their picture in one go, and at once.
const MAX_PICTURES: usize = 60;
const PICTURES_AT_ONCE: usize = 3;
/// The most channels whose picture is remembered once looked up by itself,
/// and how many are looked up at once.
const MAX_LOOKED_UP: usize = 2000;
const LOOKUPS_AT_ONCE: usize = 2;

/// A picture looked up, or being looked up; empty for a channel without one.
type Avatar = Arc<OnceCell<String>>;

/// Those pictures by channel id, and the ids in the order they were asked.
type Avatars = (HashMap<String, Avatar>, VecDeque<String>);

static AVATARS: LazyLock<Mutex<Avatars>> = LazyLock::new(Mutex::default);
static LOOKING: Semaphore = Semaphore::const_new(LOOKUPS_AT_ONCE);

/// The place of channel [id]'s picture; the oldest leaves for a new one.
fn avatar_of(id: &str) -> Avatar {
    let mut kept = AVATARS.lock().expect("lock poisoned by a panic");
    let (avatars, order) = &mut *kept;
    if let Some(avatar) = avatars.get(id) {
        return avatar.clone();
    }
    if order.len() >= MAX_LOOKED_UP
        && let Some(old) = order.pop_front()
    {
        avatars.remove(&old);
    }
    order.push_back(id.to_owned());
    avatars.entry(id.to_owned()).or_default().clone()
}

/// Channel [id]'s picture as its page names it.
async fn look_up_avatar(id: &str) -> Result<String, String> {
    // The semaphore is never closed.
    let _turn = LOOKING.acquire().await;
    let body = channel::request(id, "videos", "", None);
    let answer = innertube("browse", &web_headers(), &body).await?;
    Ok(channel::page(&answer, id, "videos", "en").channel.avatar)
}

/// The most videos a search on a video's title lists as up next, and the
/// most characters of the title searched: long titles make poor queries.
const BY_TITLE: usize = 12;
const BY_TITLE_QUERY: usize = 60;

/// What a search on [title] finds beside video [id] (`videosOr`).
async fn by_title(id: &str, title: &str, language: &str) -> Result<Vec<VideoSummary>, String> {
    let query: String = title.chars().take(BY_TITLE_QUERY).collect();
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let body = search::request_in(&query, None, None, language, None);
    let answer = innertube("search", &web_headers(), &body).await?;
    let mut videos = search::filtered(search::page(&answer, language)).videos;
    videos.retain(|v| v.kind == "video" && v.id != id);
    videos.truncate(BY_TITLE);
    Ok(videos)
}

/// How many zones the mixed "All" searches at once (`exploreMixQueries`).
const MAX_MIX: usize = 6;
/// Wider searches a zone goes on with at most, one after another.
const MAX_WIDER: usize = 32;
/// The most pages a channel tab is read on for something to show: a
/// channel search answers first with only the featured video, a filtered
/// tab can have no match on a page.
const MAX_EMPTY_PAGES: usize = 5;
/// The same for a search in a channel's posts, few of which have the words
/// (`app/posts_loader.dart`).
const MAX_EMPTY_POST_PAGES: usize = 25;
/// The most entries asked of yt-dlp at once when it lists instead.
const YTDLP_ROWS: usize = 60;
/// What a continuation yt-dlp's listing goes on with starts with.
const YTDLP_MARK: &str = "ytdlp:";
/// The most yt-dlp lists at once, asked for a tab to be ordered here.
const YTDLP_MOST: usize = 200;

/// What a playlist's page gave, and why the `first` one is empty.
fn log_listing(what: &str, answer: &Value, page: &SearchPage, first: bool) {
    crate::app_info!(
        "YouTube {what}: {} entries{}",
        page.videos.len(),
        if page.continuation.is_some() {
            ", more to read"
        } else {
            ""
        }
    );
    if first && page.videos.is_empty() {
        log_empty(what, answer);
    }
}

/// Says what an answer without entries held instead, so a list that comes up
/// empty on one network but not another can be told apart: YouTube's notice
/// ("This playlist does not exist"), or no list at all.
fn log_empty(what: &str, answer: &Value) {
    let notice = crate::account_web::find(answer, "alertRenderer")
        .or_else(|| crate::account_web::find(answer, "alertWithButtonRenderer"))
        .map(|alert| crate::account_web::text_of(alert.get("text")))
        .unwrap_or_default();
    let list = [
        "twoColumnBrowseResultsRenderer",
        "twoColumnSearchResultsRenderer",
    ]
    .iter()
    .any(|key| crate::account_web::find(answer, key).is_some());
    crate::app_info!(
        "YouTube {what}: the first page has no entries, {} a list; {}",
        if list { "with" } else { "without" },
        notice.chars().take(200).collect::<String>()
    );
}

/// `first`, or what yt-dlp lists at `url` when YouTube's own listing failed
/// or gave no rows (`YoutubeListing.orElse`). Without a yt-dlp that works,
/// `first` stays.
async fn or_ytdlp(
    first: Result<SearchPage, String>,
    url: &str,
    language: &str,
    rows: usize,
) -> Result<SearchPage, String> {
    if first.as_ref().is_ok_and(|page| !page.videos.is_empty()) {
        return first;
    }
    let route = proxy::route().await;
    match crate::ytdlp::listing(url, 0, rows, route.ytdlp.as_deref()).await {
        Ok(entries) => {
            let videos = search::rows(&entries, language);
            if videos.is_empty() {
                first
            } else {
                Ok(SearchPage {
                    videos,
                    continuation: ytdlp_after(url, 0, rows, entries.len()),
                })
            }
        }
        Err(error) => {
            crate::app_warn!("yt-dlp listing failed: {error}");
            first
        }
    }
}

/// The continuation of yt-dlp's listing of `url` after `rows` entries from
/// `from` gave `found`; none when it ended, or the list is as long as a
/// playlist read whole.
fn ytdlp_after(url: &str, from: usize, rows: usize, found: usize) -> Option<String> {
    let next = from + rows;
    (found >= rows && next < WHOLE_PLAYLIST).then(|| format!("{YTDLP_MARK}{next}\n{url}"))
}

/// Where `continuation` goes on, if it is one of yt-dlp's listing.
fn ytdlp_place(continuation: &str) -> Option<(usize, &str)> {
    let (from, url) = continuation.strip_prefix(YTDLP_MARK)?.split_once('\n')?;
    let from = from.parse().ok().filter(|from| *from < WHOLE_PLAYLIST)?;
    let listed = url.starts_with("https://www.youtube.com/") || url.starts_with("ytsearch");
    listed.then_some((from, url))
}

/// The entries of yt-dlp's listing of `url` after the first `from`.
async fn ytdlp_page(from: usize, url: &str, language: &str) -> Result<SearchPage, String> {
    // A search names in its address how many it finds.
    let asked = match url.strip_prefix("ytsearch").and_then(|u| u.split_once(':')) {
        Some((_, query)) => format!("ytsearch{}:{query}", from + YTDLP_ROWS),
        None => url.to_owned(),
    };
    let route = proxy::route().await;
    let entries = crate::ytdlp::listing(&asked, from, YTDLP_ROWS, route.ytdlp.as_deref()).await?;
    Ok(SearchPage {
        videos: search::rows(&entries, language),
        continuation: ytdlp_after(url, from, YTDLP_ROWS, entries.len()),
    })
}

/// The page of a search for `query` narrowed by `params` that
/// `continuation` names.
async fn search_next(
    query: &str,
    params: Option<&str>,
    continuation: &str,
    language: &str,
) -> Result<SearchPage, String> {
    if let Some((from, url)) = ytdlp_place(continuation) {
        return ytdlp_page(from, url, language).await;
    }
    let body = search::request_with(query, Some(continuation), params);
    let answer = innertube("search", &web_headers(), &body).await?;
    Ok(search::page(&answer, language))
}

/// `page` of a search without what the rules hide. One they hide whole but
/// that goes on is read further, [MAX_EMPTY_PAGES] pages at most.
async fn searched_on(
    page: SearchPage,
    query: &str,
    params: Option<&str>,
    language: &str,
) -> Result<SearchPage, String> {
    let mut page = search::searched(page, query);
    for _ in 1..MAX_EMPTY_PAGES {
        let Some(next) = page
            .continuation
            .as_deref()
            .filter(|_| page.videos.is_empty())
        else {
            break;
        };
        let read = search_next(query, params, next, language).await?;
        page = search::searched(read, query);
    }
    Ok(page)
}

/// yt-dlp's address of a channel's `tab`, none for a tab it does not list.
fn tab_address(id: &str, tab: &str) -> Option<String> {
    let path = match tab {
        "videos" | "shorts" | "releases" | "playlists" => tab,
        "live" => "streams",
        _ => return None,
    };
    Some(format!("https://www.youtube.com/channel/{id}/{path}"))
}

/// The most rows of a channel's Playlists tab read whole, and the most
/// pages of each.
const MAX_SHELVES: usize = 8;
const SHELF_PAGES: usize = 5;

/// What a search adds to its words to be answered only with videos
/// published before generative AI (`beforeAiOperator`).
const BEFORE_AI: &str = "before:2022-11-30";
/// The separator between a message and what fills its `{0}`, `{1}`.
const ARGUMENT: char = '\u{1f}';

/// A message to show, as the TSX side reads a rejection (`trMessage` in
/// src/app/l10n.ts): the English text, which is its key in assets/l10n,
/// then the values of its `{0}`, `{1}`, each after [ARGUMENT].
pub(crate) fn message(text: &str, args: &[&str]) -> String {
    let mut out = text.to_owned();
    for arg in args {
        out.push(ARGUMENT);
        out.extend(arg.chars().filter(|c| *c != ARGUMENT));
    }
    out
}

/// A [message] in English with its `{0}`, `{1}` filled, for text kept
/// where the Flutter app reads it too.
pub(crate) fn plain(message: &str) -> String {
    let mut parts = message.split(ARGUMENT);
    let mut text = parts.next().unwrap_or_default().to_owned();
    for (i, arg) in parts.enumerate() {
        text = text.replace(&format!("{{{i}}}"), arg);
    }
    text
}

/// Runs [work] on the core's runtime (its HTTP client needs it) and waits
/// for it.
pub(crate) async fn on_core<T: Send + 'static>(
    work: impl Future<Output = Result<T, String>> + Send + 'static,
) -> Result<T, String> {
    let handle = http::runtime().spawn(async {
        crate::published::load();
        work.await
    });
    let _abort = Abort(handle.abort_handle());
    handle.await.map_err(|_| "Canceled".to_owned())?
}

/// The Subscriptions feed, and the channels it could not be read from.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct SubscriptionFeed {
    pub videos: Vec<VideoSummary>,
    pub failed: Vec<String>,
}

/// The feeds read, each with its channel, and the channels that gave none.
fn split_feeds(answers: Vec<(String, Option<String>)>) -> (Vec<(String, String)>, Vec<String>) {
    let mut feeds = Vec::new();
    let mut failed = Vec::new();
    for (id, feed) in answers {
        match feed {
            Some(feed) => feeds.push((id, feed)),
            None => failed.push(id),
        }
    }
    (feeds, failed)
}

/// The Videos tabs of the channels [ids], read at once; those that cannot
/// be read or are gone are left out.
async fn channel_pages(ids: &[String], language: &str) -> Vec<ChannelPage> {
    let asks: Vec<_> = ids
        .iter()
        .map(|id| {
            let (id, language) = (id.clone(), language.to_owned());
            tokio::spawn(async move {
                let body = channel::request(&id, "videos", "", None);
                let answer = innertube("browse", &web_headers(), &body).await.ok()?;
                let page = channel::page(&answer, &id, "videos", &language);
                (!page.channel.name.is_empty()).then_some(page)
            })
        })
        .collect();
    let mut pages = Vec::new();
    for ask in asks {
        pages.extend(ask.await.ok().flatten());
    }
    pages
}

/// A search to ask YouTube: its words with their filters, or the
/// continuation that reads it on.
#[derive(Clone)]
enum Searched {
    Words(String, Option<String>),
    On(String),
}

/// The videos of each of `asks` that answered, asked at once, with what
/// reads each on. Fails when none answered. `keep` picks the videos.
async fn search_all(
    asks: Vec<Searched>,
    language: &str,
    ask: (&str, Option<&str>),
    keep: &(dyn Fn(&Value, &VideoSummary) -> bool + Sync),
) -> Result<Vec<SearchPage>, String> {
    let (hl, gl) = ask;
    let asks: Vec<_> = asks
        .into_iter()
        .map(|ask| {
            let (query, params, on) = match &ask {
                Searched::Words(query, params) => (query.as_str(), params.as_deref(), None),
                Searched::On(token) => ("", None, Some(token.as_str())),
            };
            let body = search::request_in(query, on, params, hl, gl);
            tokio::spawn(async move { innertube("search", &web_headers(), &body).await })
        })
        .collect();
    let mut pages = Vec::new();
    let mut failure = None;
    for ask in asks {
        match ask.await {
            Ok(Ok(answer)) => {
                let mut page = search::filtered(search::page_where(&answer, language, keep));
                page.videos.retain(|v| v.kind == "video");
                pages.push(page);
            }
            Ok(Err(e)) => failure = Some(e),
            Err(_) => {}
        }
    }
    if pages.is_empty() {
        return Err(failure.unwrap_or_else(|| "No answer".to_owned()));
    }
    Ok(pages)
}

/// About how many videos a page of the account's home feed holds.
const ACCOUNT_PAGE: usize = 25;

/// The videos one "For you" source gives, counts written for [language];
/// searches use [weekly].
pub(crate) async fn read_source(
    fetch: &home::Fetch,
    weekly: Option<&str>,
    language: &str,
) -> Result<Vec<VideoSummary>, String> {
    let headers = web_headers();
    Ok(match fetch {
        home::Fetch::Related(id) => {
            let answer = innertube("next", &headers, &details::request(id, language)).await?;
            details::read(&answer, id, language, now()).related
        }
        home::Fetch::Uploads(id) => {
            let answer = innertube(
                "browse",
                &headers,
                &channel::request(id, "videos", "", None),
            )
            .await?;
            channel::page(&answer, id, "videos", language)
                .named(id, "")
                .videos
        }
        home::Fetch::Search(query) => {
            let key = format!("{query}\0{}\0{language}", weekly.unwrap_or_default());
            if let Some(kept) = home_searches().get(&key, std::time::Instant::now()) {
                return Ok(kept);
            }
            let body = search::request_with(query, None, weekly);
            let videos =
                search::page(&innertube("search", &headers, &body).await?, language).videos;
            home_searches().keep(key, videos.clone(), std::time::Instant::now());
            videos
        }
        home::Fetch::Account(limit) => {
            let pages = limit.div_ceil(ACCOUNT_PAGE);
            crate::account_web::feed(crate::account_web::HOME, pages, *limit, language).await?
        }
    })
}

/// The home feed's searches of the last [HOME_SEARCH_LIFE], empty ones too,
/// the oldest first and at most [HOME_SEARCHES]: the feed gathers again when
/// the account's feed arrives and on refresh.
#[derive(Default)]
struct HomeSearches(Vec<(String, std::time::Instant, Vec<VideoSummary>)>);

const HOME_SEARCH_LIFE: Duration = Duration::from_secs(30 * 60);
const HOME_SEARCHES: usize = 16;

impl HomeSearches {
    fn get(&mut self, key: &str, now: std::time::Instant) -> Option<Vec<VideoSummary>> {
        self.0
            .retain(|(_, at, _)| now.duration_since(*at) < HOME_SEARCH_LIFE);
        let found = self.0.iter().find(|(kept, _, _)| kept == key);
        found.map(|(_, _, videos)| videos.clone())
    }

    fn keep(&mut self, key: String, videos: Vec<VideoSummary>, now: std::time::Instant) {
        self.0.retain(|(kept, _, _)| *kept != key);
        if self.0.len() >= HOME_SEARCHES {
            self.0.remove(0);
        }
        self.0.push((key, now, videos));
    }
}

fn home_searches() -> std::sync::MutexGuard<'static, HomeSearches> {
    static KEPT: std::sync::Mutex<HomeSearches> = std::sync::Mutex::new(HomeSearches(Vec::new()));
    KEPT.lock().expect("lock poisoned by a panic")
}

/// Seconds since 1970, which "3 hours ago" is counted back from.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// POSTs [body] to InnerTube's [name] endpoint with [headers] and reads the
/// answer as JSON, within the core's size cap.
pub(crate) async fn innertube(
    name: &str,
    headers: &[(String, String)],
    body: &Value,
) -> Result<Value, String> {
    post_innertube(name, headers, body)
        .await
        .inspect_err(|e| crate::app_warn!("YouTube {name} failed: {}", plain(e)))
}

/// How long YouTube may take for a whole answer, as signed in
/// (web_account.rs): a connection that died in the background would
/// otherwise hold a page for minutes.
pub(crate) const ANSWER_LIMIT: Duration = Duration::from_secs(20);

/// As [innertube], without a line in the log when it fails: for lookups
/// that fail one after another while offline.
pub(crate) async fn post_innertube(
    name: &str,
    headers: &[(String, String)],
    body: &Value,
) -> Result<Value, String> {
    read_innertube(send_innertube(name, headers, body).await?).await
}

/// [body] posted to [name], answered with any status.
async fn send_innertube(
    name: &str,
    headers: &[(String, String)],
    body: &Value,
) -> Result<reqwest::Response, String> {
    let mut request = http::client()
        .post(format!(
            "https://www.youtube.com/youtubei/v1/{name}?prettyPrint=false"
        ))
        .header("Content-Type", "application/json")
        .timeout(ANSWER_LIMIT)
        .body(body.to_string());
    for (key, value) in headers {
        request = request.header(key.as_str(), value.as_str());
    }
    request
        .send()
        .await
        .map_err(|_| message("Couldn't connect. Check your network or proxy.", &[]))
}

/// The JSON of an answer of InnerTube, at most [http::read_capped] of it.
async fn read_innertube(response: reqwest::Response) -> Result<Value, String> {
    let status = response.status().as_u16();
    if status == 429 {
        return Err(message(
            "Too many requests; YouTube is limiting access for now, try again later",
            &[],
        ));
    }
    if !(200..300).contains(&status) {
        return Err(message(
            "YouTube API request failed (HTTP {0}{1})",
            &[&status.to_string(), ""],
        ));
    }
    let bytes = http::read_capped(response)
        .await
        .ok_or_else(|| "YouTube's answer was cut off or too large.".to_owned())?;
    serde_json::from_slice(&bytes).map_err(|_| "No answer".to_owned())
}

/// [body] posted to [name] for comments and posts: with the cookie sign-in
/// when there is one, which brings the comment box, the reply boxes, the like
/// buttons and polls that can be voted in, else signed out.
async fn comments_answer(name: &str, body: &Value, language: &str) -> Result<Value, String> {
    if crate::web_session::status().signed_in
        && let Ok(answer) = crate::web_session::post(name, body.clone(), language, false).await
        && answer.status == 200
    {
        // Signed in, YouTube can answer with nothing: then it is asked
        // signed out.
        let answer = answer.json();
        if has_comments(&answer) {
            return Ok(answer);
        }
        crate::app_warn!("Signed in, YouTube answered no comments; trying signed out");
    }
    innertube(name, &web_headers(), body).await
}

/// Whether [answer] has comments, posts or a way to them.
fn has_comments(answer: &Value) -> bool {
    let read = comments::read(answer, "");
    let (top, count, _) = comments::sorted(answer, false);
    !read.comments.is_empty()
        || read.continuation.is_some()
        || top.is_some()
        || !count.is_empty()
        || !lumtub_extractor::posts::page(answer).posts.is_empty()
}

pub(crate) fn web_headers() -> Vec<(String, String)> {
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

/// Explore's search phrases with their translations
/// (.github/scripts/search_phrases.py writes the file).
pub(crate) const SEARCH_PHRASES: &str = include_str!("../../../../assets/search_phrases.json");

/// The cold-start topics of the Flutter app's home feed (lib/app/home_feed.dart
/// reads the same file before there is any history to learn from).
static PHRASES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
    let file: Value = serde_json::from_str(SEARCH_PHRASES).unwrap_or_default();
    file.get("phrases")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
});

/// How many topics one page of the home feed mixes.
const HOME_TOPICS: usize = 4;

/// The topics of home page [page] in a run started with [seed]: spread
/// over the list, none twice on one page.
fn home_topics(seed: u64, page: u64) -> Vec<String> {
    let count = PHRASES.len() as u64;
    if count == 0 {
        return Vec::new();
    }
    let step = (count / HOME_TOPICS as u64).max(1);
    (0..HOME_TOPICS as u64)
        .map(|i| {
            let at = seed
                .wrapping_mul(2_654_435_761)
                .wrapping_add(page * 7 + i * step)
                % count;
            PHRASES[at as usize].clone()
        })
        .collect()
}

/// A language tag as the app passes it, cut to a tag's longest.
pub(crate) fn short_tag(language: String) -> String {
    language.chars().take(35).collect()
}

/// YouTube: search and resolve videos.
#[module]
pub struct YouTube;

#[module]
impl YouTube {
    /// The most channels that can be followed on this device.
    pub fn most_follows() -> u32 {
        MAX_FOLLOWS as u32
    }

    /// The channels in follow list export [file] (NewPipe, FreeTube,
    /// Google Takeout, OPML), at most as many as can be followed; parsed
    /// off the UI thread.
    pub async fn import_follows(file: Vec<u8>) -> Result<channel::FollowImport, String> {
        on_core(async move {
            tokio::task::spawn_blocking(move || channel::import(&file, MAX_FOLLOWS))
                .await
                .map_err(|e| e.to_string())
        })
        .await
    }

    /// Saves the followed channels ([ids] with their [names]) as a NewPipe
    /// file in the download folder, off the UI thread; the file's path, or
    /// rejects with why it could not be written.
    pub async fn export_follows(ids: Vec<String>, names: Vec<String>) -> Result<String, String> {
        let work = move || -> Result<String, String> {
            let channels: Vec<(String, String)> =
                ids.into_iter().zip(names).take(MAX_FOLLOWS).collect();
            let text = channel::newpipe_export(&channels);
            let day = crate::downloads::today();
            let name = format!("Lumtub_subscriptions_{day}.json");
            let path = crate::local_files::export_staging(&name)?;
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok(path.to_string_lossy().into_owned())
        };
        http::runtime()
            .spawn_blocking(work)
            .await
            .map_err(|_| "The export was stopped.".to_owned())?
    }

    /// The first page of results for `query`, or the page after
    /// `continuation`, its counts written for `language` (the interface
    /// language's tag). Rejects with a sentence to show when YouTube cannot
    /// be reached or answers with an error.
    pub async fn search(
        query: String,
        continuation: Option<String>,
        language: String,
    ) -> Result<SearchPage, String> {
        let language = short_tag(language);
        let query: String = query.trim().chars().take(MAX_QUERY).collect();
        if query.is_empty() && continuation.is_none() {
            return Ok(SearchPage {
                videos: Vec::new(),
                continuation: None,
            });
        }
        on_core(async move {
            let page = match continuation.as_deref() {
                Some(next) => search_next(&query, None, next, &language).await,
                None => {
                    let body = search::request(&query, None);
                    let first = innertube("search", &web_headers(), &body)
                        .await
                        .map(|answer| search::page(&answer, &language));
                    let url = format!("ytsearch{YTDLP_ROWS}:{query}");
                    or_ytdlp(first, &url, &language, YTDLP_ROWS).await
                }
            };
            searched_on(page?, &query, None, &language).await
        })
        .await
    }

    /// YouTube's suggestions for the text `query` typed so far, written for
    /// interface language `language`; none when the service does not answer.
    pub async fn suggest(query: String, language: String) -> Vec<String> {
        let query: String = query.trim().chars().take(MAX_QUERY).collect();
        let language = short_tag(language);
        on_core(async move { Ok(crate::suggest::for_query(&query, &language).await) })
            .await
            .unwrap_or_default()
    }

    /// Results for `query` narrowed to `kind` (`videos`, `live`, `shorts`, `channels`, `playlists`, else all)
    /// from `date` (`hour`, `today`, `week`, `month`, `year`, else any
    /// time), `duration` (`short`, `medium`, `long`, else any) and ordered
    /// by `sort` (`date`, `views`, `rating`, else relevance), or the page
    /// after `continuation`, counts written for `language`.
    pub async fn search_filtered(
        query: String,
        kind: String,
        sort: String,
        date: String,
        duration: String,
        continuation: Option<String>,
        language: String,
    ) -> Result<SearchPage, String> {
        let language = short_tag(language);
        let query: String = query.trim().chars().take(MAX_QUERY).collect();
        if query.is_empty() && continuation.is_none() {
            return Ok(SearchPage {
                videos: Vec::new(),
                continuation: None,
            });
        }
        let filters = search::Filters {
            kind: match kind.as_str() {
                "videos" => 1,
                "live" => 2,
                "shorts" => 3,
                "channels" => 4,
                "playlists" => 5,
                _ => 0,
            },
            sort: match sort.as_str() {
                "rating" => 1,
                "date" => 2,
                "views" => 3,
                _ => 0,
            },
            date: search::period_code(&date),
            duration: match duration.as_str() {
                "short" => 1,
                "long" => 2,
                "medium" => 3,
                _ => 0,
            },
            ..search::Filters::default()
        };
        let params = filters.params();
        on_core(async move {
            let page = match continuation.as_deref() {
                Some(next) => search_next(&query, params.as_deref(), next, &language).await,
                None => {
                    let body = search::request_with(&query, None, params.as_deref());
                    let mut first = innertube("search", &web_headers(), &body)
                        .await
                        .map(|answer| search::page(&answer, &language));
                    let mut with = vec![("search_query", query.as_str())];
                    with.extend(params.as_deref().map(|sp| ("sp", sp)));
                    if let Ok(url) =
                        reqwest::Url::parse_with_params("https://www.youtube.com/results", with)
                    {
                        first = or_ytdlp(first, url.as_str(), &language, YTDLP_ROWS).await;
                    }
                    first
                }
            };
            searched_on(page?, &query, params.as_deref(), &language).await
        })
        .await
    }

    /// An Explore zone: YouTube's results for `queries` searched as `mode`
    /// says (`curated`, `forYou`, `popular`, `latest`, `gems`, `fresh`,
    /// `long`, `liveViewers`, `liveLatest`, `liveUpcoming`, `liveReplay`)
    /// over `period` (`today`, `week`, `month`, `year`, else all time), or
    /// the page after `continuation`, counts written for `language`.
    /// Several queries are the mixed "All", their videos taken in turn. A
    /// channel fills neither it nor a zone of Religion & faith
    /// (`filters::FewPerChannel`). A list shown lately comes from memory
    /// unless `options` ask for it anew (`explore_kept`).
    /// A faith zone's `tradition` (`catholic`, `zen`; empty for none) keeps
    /// the videos that say it at least as much as any other, a page read
    /// after another until enough show (`ExploreController`'s `fill`), for
    /// at most 15 s once there is one, 40 s with none. `options` narrow
    /// the videos by length, region and language. Live streams, seldom titled
    /// by their church, drop only those naming another tradition. Upcoming
    /// streams are the country's, whatever the zone, as a search finds
    /// none (`explore::upcoming_request`); only Religion & faith goes on
    /// searching its zones for them. A zone that runs out goes on with
    /// `options`' wider searches, one after another.
    pub async fn explore(
        queries: Vec<String>,
        mode: String,
        period: String,
        continuation: Option<String>,
        language: String,
        tradition: String,
        options: explore::ExploreOptions,
    ) -> Result<explore::ExplorePage, String> {
        let Some(mode) = search::Mode::named(&mode) else {
            return Err(message("Nothing found", &[]));
        };
        let language = short_tag(language);
        let queries: Vec<String> = queries
            .iter()
            .take(MAX_MIX)
            .map(|q| q.trim().chars().take(MAX_QUERY).collect())
            .collect();
        let plan = explore::Plan::new(mode, &options);
        // The mode's own period where the chosen one does not count.
        let filters = search::Filters::of(mode, search::period_code(&period), plan.duration())
            .with_quality(&options.quality);
        let periods = plan.periods(filters.date);
        let words = plan.words_in(&language).filter(|_| !plan.lists_upcoming());
        let asked = periods.clone();
        let mixed = queries.len() > 1;
        // Where no period is picked ("auto"), news keeps to the last week,
        // each search of a mix by itself. Latest and live streams go by
        // periods of their own.
        let bounded = mode.is_live() || mode == search::Mode::Latest || plan.before_ai();
        let own_periods: Vec<u8> = if period == "auto" && !bounded {
            queries
                .iter()
                .map(|q| search::period_code(search_words::news_period(q).unwrap_or("any")))
                .collect()
        } else {
            Vec::new()
        };
        // A wider search goes over the first period only.
        let params_of = move |stage: usize, at: usize| {
            let date = asked.get(stage).or(asked.first()).copied().unwrap_or(0);
            let filters = search::Filters { date, ..filters };
            filters
                .within(own_periods.get(at).copied().unwrap_or(0))
                .params()
        };
        let list = (!mixed).then(|| {
            format!(
                "{queries:?} {mode:?} {period} {language} {tradition} {}",
                options.key()
            )
        });
        let turn = Turn::of(continuation.is_none());
        if let Some(list) = &list {
            if options.anew {
                explore_kept::forget(list);
            } else if let Some(page) =
                explore_kept::find(list, continuation.as_deref(), mode.is_live())
            {
                return Ok(page);
            }
        }
        let from = continuation.clone();
        let (name, continuation) = explore_listening::split(continuation);
        let kept = name.and_then(explore_listening::take);
        let tradition = faith::find(&tradition).filter(|_| !mixed);
        let strict = tradition.is_some_and(faith::is_strict) && plan.tells_traditions();
        let per_channel = match (mixed, options.faith) {
            (true, _) => Some(filters::MIX_PER_CHANNEL),
            (_, true) => Some(filters::FAITH_PER_CHANNEL),
            _ => None,
        };
        let (hl, gl) = (plan.hl(), plan.region());
        let fill = plan.fill(mixed);
        // A zone of the user's own goes on with its words as written, where
        // they were put into a language.
        let own = options.own;
        let wider: Vec<String> = if own {
            queries
                .iter()
                .filter(|_| words.is_some())
                .cloned()
                .collect()
        } else {
            let wider = options.wider.iter().take(MAX_WIDER);
            wider
                .map(|q| q.trim().chars().take(MAX_QUERY).collect())
                .collect()
        };
        let was_kept = name.is_some();
        let searches_on = continuation.is_some();
        on_core(async move {
            let read = AtomicU64::new(0);
            // What is searched for `queries`, or for their words as written.
            let searched = async |queries: Vec<String>, as_written: bool| {
                let queries = match words {
                    Some((language, traditional)) if !as_written => {
                        crate::explore_words::in_language(queries, language, traditional).await
                    }
                    _ => queries,
                };
                let queries = plan.anchored(queries);
                if let Some(spoken) = plan.spoken_name() {
                    crate::app_info!(
                        "Explore in {spoken}: searching {} (hl {hl}, gl {})",
                        queries
                            .iter()
                            .map(|q| format!("\"{q}\""))
                            .collect::<Vec<_>>()
                            .join(", "),
                        gl.as_deref().unwrap_or("-")
                    );
                }
                if plan.before_ai() {
                    queries.iter().map(|q| format!("{q} {BEFORE_AI}")).collect()
                } else {
                    queries
                }
            };
            if plan.lists_upcoming() {
                let body = explore::upcoming_request(continuation.as_deref(), &hl, gl.as_deref());
                let answer = innertube("browse", &web_headers(), &body).await?;
                let mut page = search::filtered(search::page_where(&answer, &language, |e, v| {
                    read.fetch_add(1, Ordering::Relaxed);
                    plan.admits(e, v)
                }));
                explore::soonest_first(&mut page.videos);
                let mut list = Listening::new(None);
                list.add(page.videos, 0);
                let mut videos = plan.spoken_only(&mut list, turn).await;
                while !list.done() && !list.late() && !turn.over() {
                    videos.append(&mut plan.spoken_only(&mut list, turn).await);
                }
                plan.log_heard(&list);
                crate::learning_level_language::with_facts(&mut videos, &language);
                return Ok(explore::ExplorePage {
                    videos: portrait::without_portraits(videos).await,
                    continuation: page.continuation,
                    stopped: false,
                    read: read.into_inner() as f64,
                    refused: plan.refused(),
                    partial: false,
                });
            }
            // The search in each of its periods, then the wider ones.
            let stages = periods.len() + wider.len();
            let (mut stage, on) = explore::place(continuation, stages);
            // What is asked next; none at the start of a stage.
            let mut asks: Vec<Searched> = on.map_or_else(Vec::new, |on| {
                let on = on.lines().take(MAX_MIX);
                on.map(|t| Searched::On(t.to_owned())).collect()
            });
            let mut words: Option<(usize, Vec<String>)> = None;
            let mut shown: Vec<VideoSummary> = Vec::new();
            // A list no longer kept goes on with its search; one whose
            // search had ended has nothing more.
            let mut more = !was_kept || searches_on;
            let mut heard = kept.unwrap_or_else(|| Listening::new(per_channel));
            let mut lost = false;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64());
            for _ in 0..plan.pages() {
                if heard.done() {
                    if !more {
                        break;
                    }
                    let searching = Instant::now();
                    if asks.is_empty() {
                        let search = explore::search_of(stage, periods.len());
                        let put = match words.take() {
                            Some((of, put)) if of == search => put,
                            _ if search == 0 => searched(queries.clone(), false).await,
                            _ => {
                                let asked = if own {
                                    "the words as written".to_owned()
                                } else {
                                    format!("wider search {search} of {}", wider.len())
                                };
                                crate::app_info!("Explore: ran out, searching {asked}");
                                searched(vec![wider[search - 1].clone()], own).await
                            }
                        };
                        let each = put.iter().cloned().enumerate();
                        asks = each
                            .map(|(at, q)| Searched::Words(q, params_of(stage, at)))
                            .collect();
                        words = Some((search, put));
                    }
                    let found =
                        search_all(asks.clone(), &language, (&hl, gl.as_deref()), &|e, v| {
                            read.fetch_add(1, Ordering::Relaxed);
                            plan.admits(e, v)
                                && !(stage < periods.len()
                                    && explore::in_earlier_period(
                                        &periods,
                                        stage,
                                        v.published,
                                        now,
                                    ))
                                && tradition.is_none_or(|t| {
                                    let description = e.get("description").and_then(Value::as_str);
                                    faith::admits(
                                        t,
                                        &v.title,
                                        &v.channel,
                                        description.unwrap_or(""),
                                        strict,
                                    )
                                })
                        })
                        .await;
                    let found = match found {
                        Ok(found) => found,
                        Err(e) if shown.is_empty() => {
                            if let Some(name) = name {
                                explore_listening::put_back(name, heard, turn);
                            }
                            return Err(e);
                        }
                        // What was found shows; reading on asks again.
                        Err(_) => break,
                    };
                    let (videos, on): (Vec<_>, Vec<_>) = found
                        .into_iter()
                        .map(|p| (p.videos, p.continuation))
                        .unzip();
                    let mut videos = search::interleave(videos);
                    if plan.listens() {
                        plan.likely_first(&mut videos);
                    }
                    heard.add(videos, stage);
                    heard.spend(searching.elapsed());
                    asks = on.into_iter().flatten().map(Searched::On).collect();
                    more = !asks.is_empty();
                    // A period or a search read to its end is followed by
                    // the next.
                    if !more && stage + 1 < stages {
                        stage += 1;
                        more = true;
                    }
                }
                let mut videos = plan.spoken_only(&mut heard, turn).await;
                crate::learning_level_language::with_facts(&mut videos, &language);
                let looking = Instant::now();
                let videos = portrait::without_portraits(videos).await;
                heard.spend(looking.elapsed());
                shown.append(&mut heard.few_of(videos));
                // A search that brings another language's videos is read no
                // further unasked: the next one is.
                lost = heard.done()
                    && heard.stage == stage
                    && heard.heard.gives_up(options.depth.max(0.0) as usize);
                if lost && stage + 1 < stages {
                    plan.log_heard(&heard);
                    stage += 1;
                    asks.clear();
                    more = true;
                    lost = false;
                }
                let enough = if plan.listens() {
                    !shown.is_empty()
                } else {
                    shown.len() >= fill
                };
                if enough || !more && heard.done() || heard.late() || lost || turn.over() {
                    break;
                }
            }
            plan.rank(&mut shown);
            let on: Vec<String> = asks
                .into_iter()
                .filter_map(|ask| match ask {
                    Searched::On(token) => Some(token),
                    Searched::Words(..) => None,
                })
                .collect();
            let on = Some(on.join("\n")).filter(|on| !on.is_empty());
            let on = more.then(|| explore::bookmark(stage, on, stages)).flatten();
            let goes_on = more || !heard.done();
            let ends = heard.late() || lost;
            let partial =
                plan.listens() && goes_on && !ends && heard.found < explore_listening::ROUND;
            let few = if plan.listens() {
                explore_listening::GOES_ON
            } else {
                fill
            };
            let stopped = ends && goes_on && heard.found < few;
            if !partial {
                plan.log_heard(&heard);
                heard.begin_round();
            }
            // The page says how many were asked about, not how many wait.
            let read = if plan.listens() {
                std::mem::take(&mut heard.checked)
            } else {
                read.into_inner() as usize
            };
            // A list with a few videos of each channel is kept too, for the
            // count to hold over its pages.
            let counted = per_channel.is_some() && on.is_some();
            let continuation = if plan.listens() && goes_on || counted {
                Some(explore_listening::keep(heard, on, turn))
            } else {
                on
            };
            let page = explore::ExplorePage {
                videos: shown,
                continuation,
                stopped,
                read: read as f64,
                refused: plan.refused(),
                partial,
            };
            if turn.over() {
                return Ok(page);
            }
            if let Some(list) = list {
                explore_kept::keep(list, from, &page);
            }
            Ok(page)
        })
        .await
    }

    /// Page `page` (from 0) of the home feed before there is any history:
    /// the first results of a few of the Flutter app's start topics, taken
    /// in turn, for a run that started with `seed`, its counts written for
    /// `language`.
    pub async fn home(seed: f64, page: f64, language: String) -> Result<SearchPage, String> {
        let language = short_tag(language);
        let topics = home_topics(seed.max(0.0) as u64, page.clamp(0.0, 10_000.0) as u64);
        on_core(async move {
            let topics = topics.into_iter();
            let topics = topics.map(|t| Searched::Words(t, None)).collect();
            let pages = search_all(topics, &language, ("en", None), &|_, _| true).await?;
            if pages.iter().all(|p| p.videos.is_empty()) {
                return Err("No answer".to_owned());
            }
            Ok(SearchPage {
                videos: search::interleave(pages.into_iter().map(|p| p.videos).collect()),
                continuation: None,
            })
        })
        .await
    }

    /// Channel `id`'s name (`name` until its page says it), picture and
    /// subscribers with the first page of
    /// its `tab` (`videos`, `shorts`, `live`, `releases`, `playlists`,
    /// `posts`, or `search` for YouTube's channel search for `query`) in
    /// YouTube's order `sort` ("Popular", "Oldest", "Last video added";
    /// none for the newest first), or the page after `continuation`,
    /// counts written for `language`. With `query` on another tab, only
    /// its videos or posts with every word of it are kept (as
    /// `searchChannel` filters a tab), reading on up to
    /// [MAX_EMPTY_PAGES] pages for one; so are only the videos of
    /// `length` (`short`, `medium`, `long`; `any` or none keeps all).
    /// Rejects with a sentence to show when YouTube cannot be reached or
    /// `id` is not a channel id.
    #[allow(clippy::too_many_arguments)]
    pub async fn channel(
        id: String,
        name: String,
        tab: String,
        sort: Option<String>,
        query: Option<String>,
        length: Option<String>,
        continuation: Option<String>,
        language: String,
    ) -> Result<ChannelPage, String> {
        if !channel::is_channel_id(&id) {
            return Err(message("No channel open", &[]));
        }
        let language = short_tag(language);
        let query = query.unwrap_or_default();
        let words: Vec<String> = if tab == "search" {
            Vec::new()
        } else {
            query
                .split_whitespace()
                .map(lumtub_extractor::filter::fold_name)
                .collect()
        };
        on_core(async move {
            let headers = web_headers();
            let mut body = channel::request(&id, &tab, &query, continuation.as_deref());
            let mut read = None::<ChannelPage>;
            let mut shelves = Vec::new();
            // Posts come in the interface language; the channel's header is
            // read in English.
            let hl = crate::web_session::youtube_hl(&language);
            let rounds = if tab == "posts" && !words.is_empty() {
                MAX_EMPTY_POST_PAGES
            } else {
                MAX_EMPTY_PAGES
            };
            let mut failed = None;
            for round in 0..rounds {
                if tab == "posts" && continuation.is_some() {
                    body["context"]["client"]["hl"] = hl.clone().into();
                }
                let answer = if tab == "posts" {
                    comments_answer("browse", &body, &language).await
                } else {
                    innertube("browse", &headers, &body).await
                };
                let answer = match answer {
                    Ok(answer) => answer,
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                };
                let mut page = channel::page(&answer, &id, &tab, &language);
                if tab == "playlists" && continuation.is_none() && sort.is_none() {
                    shelves = lumtub_extractor::listing::page(&answer).shelves;
                }
                if round == 0
                    && continuation.is_none()
                    && let Some(sorted) = sort.as_deref().and_then(|s| channel::sorted(&answer, s))
                {
                    let answer = match innertube("browse", &headers, &sorted).await {
                        Ok(answer) => answer,
                        Err(error) => {
                            failed = Some(error);
                            break;
                        }
                    };
                    let again = channel::page(&answer, &id, &tab, &language);
                    page.videos = again.videos;
                    page.continuation = again.continuation;
                }
                if tab == "posts" && continuation.is_none() && hl != "en" {
                    let mut said = body.clone();
                    said["context"]["client"]["hl"] = hl.clone().into();
                    if let Ok(answer) = comments_answer("browse", &said, &language).await {
                        let again = channel::page(&answer, &id, &tab, &language);
                        page.posts = again.posts;
                        page.continuation = again.continuation;
                    }
                }
                // Before the filters, which may leave a full page empty.
                if round == 0
                    && continuation.is_none()
                    && page.videos.is_empty()
                    && page.posts.is_empty()
                {
                    log_empty(&id, &answer);
                }
                page.videos.retain(|v| {
                    channel::matches(&v.title, &words)
                        && (v.kind != "video"
                            || channel_order::admits(length.as_deref().unwrap_or("any"), v.seconds))
                });
                page.posts.retain(|p| channel::matches(&p.text, &words));
                let next = page.continuation.clone();
                let page = match read.take() {
                    Some(mut first) => {
                        first.videos.extend(page.videos);
                        first.posts.extend(page.posts);
                        first.continuation = page.continuation;
                        first
                    }
                    None => page,
                };
                let found = !page.videos.is_empty() || !page.posts.is_empty();
                read = Some(page);
                match next {
                    Some(token) if !found => body = channel::request(&id, &tab, "", Some(&token)),
                    _ => break,
                }
            }
            // yt-dlp lists a tab newest first only, and only its start.
            if continuation.is_none()
                && sort.is_none()
                && read.as_ref().is_none_or(|page| page.videos.is_empty())
                && shelves.is_empty()
                && let Some(url) = tab_address(&id, &tab)
            {
                let none = Ok(SearchPage {
                    videos: Vec::new(),
                    continuation: None,
                });
                let mut listed = or_ytdlp(none, &url, &language, YTDLP_ROWS).await?.videos;
                listed.retain(|v| {
                    channel::matches(&v.title, &words)
                        && (v.kind != "video"
                            || channel_order::admits(length.as_deref().unwrap_or("any"), v.seconds))
                });
                if !listed.is_empty() {
                    let page = read.get_or_insert_default();
                    page.videos = listed;
                    page.continuation = None;
                    failed = None;
                }
            }
            if let Some(error) = failed {
                // An order made here still can be, from yt-dlp's list: a page
                // without YouTube's orders asks for that (`channel_ordered`).
                let made_here = continuation.is_none()
                    && sort
                        .as_deref()
                        .is_some_and(|s| channel_order::core_order(s).is_some())
                    && tab_address(&id, &tab).is_some()
                    && !cfg!(target_os = "ios");
                if !made_here {
                    return Err(error);
                }
                read = Some(ChannelPage::default());
            }
            // A row shows only its first items: each whole row is read
            // after the page that showed it.
            if let Some(page) = &mut read {
                let mut seen: HashSet<String> = page.videos.iter().map(|v| v.id.clone()).collect();
                for shelf in shelves.into_iter().take(MAX_SHELVES) {
                    let mut token = None::<String>;
                    for _ in 0..SHELF_PAGES {
                        let mut body = channel::request(&id, "", "", token.as_deref());
                        if token.is_none() {
                            body["browseId"] = shelf["browseId"].clone();
                            body["params"] = shelf["params"].clone();
                        }
                        // A row that cannot be read keeps what the page showed.
                        let Ok(answer) = innertube("browse", &headers, &body).await else {
                            break;
                        };
                        let row = search::page(&answer, &language);
                        page.videos.extend(row.videos.into_iter().filter(|v| {
                            channel::matches(&v.title, &words) && seen.insert(v.id.clone())
                        }));
                        token = row.continuation;
                        if token.is_none() {
                            break;
                        }
                    }
                }
            }
            read.map(|page| page.named(&id, &name))
                .ok_or_else(|| message("Nothing found in this channel", &[]))
        })
        .await
    }

    /// Channel `id`'s `tab` (`videos`, `shorts`, `live`) in an order
    /// YouTube does not offer for it (`Longest`, `Shortest`, or `Popular`
    /// and `Oldest` on a tab without their chips), only the videos of
    /// `length`: the tab is read newest first, up to 2000 videos, and kept
    /// in the cache folder shared with the Flutter app, so the next time
    /// only the uploads since are read (lib/channel_lengths.dart). The
    /// first call reads; `part`, a continuation it gave, reads the next
    /// part of the same order. [YouTube::channel_read] counts the videos
    /// read meanwhile. Rejects with a sentence to show when nothing could
    /// be read.
    pub async fn channel_ordered(
        id: String,
        name: String,
        tab: String,
        sort: String,
        length: String,
        part: Option<String>,
        language: String,
    ) -> Result<ChannelPage, String> {
        if !channel::is_channel_id(&id) {
            return Err(message("No channel open", &[]));
        }
        let Some(order) = channel_order::core_order(&sort) else {
            return Err(message("Nothing found in this channel", &[]));
        };
        let language = short_tag(language);
        let key = format!("{id}:{tab}:{order}:{length}:{language}");
        if let Some(from) = part.and_then(|p| p.parse::<usize>().ok()) {
            let (videos, continuation) = channel_order::part(&key, from).unwrap_or_default();
            return Ok(ChannelPage {
                videos,
                continuation,
                ..ChannelPage::default()
            }
            .named(&id, &name));
        }
        channel_order::reset_read();
        on_core(async move {
            let (dir_id, dir_tab) = (id.clone(), tab.clone());
            let known =
                tokio::task::spawn_blocking(move || channel_order::known(&dir_id, &dir_tab))
                    .await
                    .unwrap_or_default();
            let headers = web_headers();
            let mut first = None::<ChannelPage>;
            let mut found = Vec::new();
            let mut continuation = None::<String>;
            let mut run = 0;
            let mut whole = false;
            // Whether what was read is kept for the next time.
            let mut kept = true;
            'reading: while found.len() < channel_order::WHOLE_TAB {
                let body = channel::request(&id, &tab, "", continuation.as_deref());
                let answer = match innertube("browse", &headers, &body).await {
                    Ok(answer) => answer,
                    Err(error) if found.is_empty() && known.is_empty() => {
                        let Some(url) = tab_address(&id, &tab) else {
                            return Err(error);
                        };
                        let none = Ok(SearchPage {
                            videos: Vec::new(),
                            continuation: None,
                        });
                        found = or_ytdlp(none, &url, &language, YTDLP_MOST).await?.videos;
                        if found.is_empty() {
                            return Err(error);
                        }
                        found.retain(|v| v.kind == "video");
                        // A list cut short is not kept: the next reading
                        // would stop at it and never reach the older uploads.
                        whole = found.len() < YTDLP_MOST;
                        kept = whole;
                        break;
                    }
                    Err(_) => break,
                };
                let mut page = channel::page(&answer, &id, &tab, &language);
                channel_order::add_read(page.videos.len());
                for video in page.videos.drain(..).filter(|v| v.kind == "video") {
                    if known.contains(&video.id) {
                        run += 1;
                        if run >= channel_order::KNOWN_RUN {
                            break 'reading;
                        }
                        continue;
                    }
                    run = 0;
                    found.push(video);
                }
                continuation = page.continuation.take();
                first.get_or_insert(page);
                if continuation.is_none() {
                    whole = true;
                    break;
                }
            }
            let whole = whole && known.is_empty();
            let key_kept = key.clone();
            let of = id.clone();
            let ordered = tokio::task::spawn_blocking(move || {
                let mut ordered =
                    channel_order::order(&of, &tab, order, &found, whole, kept, &language);
                ordered.retain(|v| channel_order::admits(&length, v.seconds));
                channel_order::keep(key_kept, ordered);
            })
            .await;
            if ordered.is_err() {
                return Err(message("Nothing found in this channel", &[]));
            }
            let (videos, continuation) = channel_order::part(&key, 0).unwrap_or_default();
            let mut page = first.unwrap_or_default();
            page.videos = videos;
            page.continuation = continuation;
            Ok(page.named(&id, &name))
        })
        .await
    }

    /// How many videos [YouTube::channel_ordered] has read so far.
    pub fn channel_read() -> f64 {
        channel_order::read() as f64
    }

    /// Where `text` opens when it is a YouTube link (a video, playlist,
    /// channel, handle or post), none when it is words to search for.
    /// Rejects with a sentence to show when a handle or post leads nowhere.
    pub async fn link(
        text: String,
        language: String,
    ) -> Result<Option<crate::link::LinkTarget>, String> {
        let Some(link) = text
            .get(..text.len().min(MAX_QUERY))
            .and_then(crate::link::parse)
        else {
            return Ok(None);
        };
        let language = short_tag(language);
        on_core(async move { crate::link::open(link, &language).await })
            .await
            .map(Some)
    }

    /// The videos of YouTube playlist or album `id`, or those after
    /// `continuation`, counts written for `language`
    /// (lib/ui/pages/youtube_playlist_page.dart). Rejects with a sentence
    /// to show when YouTube cannot be reached or `id` is not a playlist id.
    pub async fn playlist(
        id: String,
        continuation: Option<String>,
        language: String,
    ) -> Result<SearchPage, String> {
        if !search::is_playlist_id(&id) {
            return Err(message("No playlist open", &[]));
        }
        let language = short_tag(language);
        on_core(async move {
            if let Some((from, url)) = continuation.as_deref().and_then(ytdlp_place) {
                return ytdlp_page(from, url, &language).await;
            }
            let body = channel::request(&format!("VL{id}"), "", "", continuation.as_deref());
            let mut page = innertube("browse", &web_headers(), &body)
                .await
                .map(|answer| {
                    let page = search::page(&answer, &language);
                    let first = continuation.is_none();
                    log_listing(&format!("VL{id}"), &answer, &page, first);
                    page
                });
            if continuation.is_none() {
                let url = format!("https://www.youtube.com/playlist?list={id}");
                page = or_ytdlp(page, &url, &language, YTDLP_ROWS).await;
            }
            page
        })
        .await
    }

    /// Every video of the playlist `id` (at most [WHOLE_PLAYLIST]) as one
    /// page, to show it last to first. [YouTube::playlist_read] counts them
    /// meanwhile; a newer call, or [YouTube::playlist_stop], ends this one.
    pub async fn playlist_whole(id: String, language: String) -> Result<SearchPage, String> {
        if !search::is_playlist_id(&id) {
            return Err(message("No playlist open", &[]));
        }
        let language = short_tag(language);
        let run = PLAYLIST_RUN.fetch_add(1, Ordering::SeqCst) + 1;
        PLAYLIST_READ.store(0, Ordering::SeqCst);
        on_core(async move {
            let mut all = Vec::new();
            let mut seen = HashSet::new();
            let mut continuation: Option<String> = None;
            while PLAYLIST_RUN.load(Ordering::SeqCst) == run {
                let body = channel::request(&format!("VL{id}"), "", "", continuation.as_deref());
                let answer = innertube("browse", &web_headers(), &body).await?;
                let page = search::page(&answer, &language);
                log_listing(&format!("VL{id}"), &answer, &page, continuation.is_none());
                continuation = page.continuation;
                let more = append_page(&mut all, &mut seen, page.videos);
                PLAYLIST_READ.store(all.len() as u64, Ordering::SeqCst);
                if !more || continuation.is_none() {
                    break;
                }
            }
            Ok(SearchPage {
                videos: all,
                continuation: None,
            })
        })
        .await
    }

    /// How many videos [YouTube::playlist_whole] has read so far.
    pub fn playlist_read() -> f64 {
        PLAYLIST_READ.load(Ordering::SeqCst) as f64
    }

    /// Ends the reading under way, its page left.
    pub fn playlist_stop() {
        PLAYLIST_RUN.fetch_add(1, Ordering::SeqCst);
    }

    /// The Subscriptions feed of the channels `ids` (at most
    /// [MAX_FOLLOWS], the rest left out): their latest videos, newest
    /// first, counts written for `language`. Where feeds fail, the pages of
    /// up to [MAX_PAGES] channels are read instead. A channel read neither
    /// way is left out and named in `failed`; rejects only when every one
    /// is.
    pub async fn subscriptions(
        ids: Vec<String>,
        language: String,
    ) -> Result<SubscriptionFeed, String> {
        let language = short_tag(language);
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|id| channel::is_channel_id(id))
            .take(MAX_FOLLOWS)
            .collect();
        if ids.is_empty() {
            return Ok(SubscriptionFeed::default());
        }
        on_core(async move {
            let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(FEEDS_AT_ONCE));
            let mut asks = Vec::new();
            for id in ids {
                let gate = std::sync::Arc::clone(&gate);
                let asked = id.clone();
                let ask = tokio::spawn(async move {
                    let _turn = gate.acquire_owned().await.ok()?;
                    if feed_missing(&id, Instant::now()) {
                        return None;
                    }
                    let response = http::client()
                        .get(format!(
                            "https://www.youtube.com/feeds/videos.xml?channel_id={id}"
                        ))
                        .header("User-Agent", search::USER_AGENT)
                        .timeout(ANSWER_LIMIT)
                        .send()
                        .await
                        .ok()?;
                    if response.status().as_u16() == 404 {
                        note_feed_missing(&id, Instant::now());
                    }
                    if !response.status().is_success() {
                        return None;
                    }
                    let bytes = http::read_capped(response).await?;
                    Some(String::from_utf8_lossy(&bytes).into_owned())
                });
                asks.push((asked, ask));
            }
            let mut answers = Vec::new();
            for (id, ask) in asks {
                answers.push((id, ask.await.ok().flatten()));
            }
            let (feeds, failed) = split_feeds(answers);
            let mut videos = Vec::new();
            let mut read = HashSet::new();
            for ids in failed[..failed.len().min(MAX_PAGES)].chunks(PAGES_AT_ONCE) {
                for page in channel_pages(ids, &language).await {
                    read.insert(page.channel.id.clone());
                    videos.extend(channel::latest(page));
                }
                // Nothing at all came: YouTube is out of reach.
                if feeds.is_empty() && read.is_empty() {
                    return Err(message(
                        "Couldn't connect. Check your network or proxy.",
                        &[],
                    ));
                }
            }
            Ok(SubscriptionFeed {
                videos: channel::merge(&feeds, videos, &language),
                failed: failed.into_iter().filter(|id| !read.contains(id)).collect(),
            })
        })
        .await
    }

    /// The channels `ids` with their pictures, for those followed without
    /// one: at most [MAX_PICTURES], a few asked at a time, those without
    /// an answer or a picture left out.
    pub async fn channel_pictures(ids: Vec<String>) -> Vec<channel::ChannelSummary> {
        on_core(async move {
            let mut found = Vec::new();
            let ids: Vec<String> = ids
                .into_iter()
                .filter(|id| channel::is_channel_id(id))
                .take(MAX_PICTURES)
                .collect();
            for ids in ids.chunks(PICTURES_AT_ONCE) {
                let pages = channel_pages(ids, "en").await;
                found.extend(
                    pages
                        .into_iter()
                        .map(|page| page.channel)
                        .filter(|channel| !channel.avatar.is_empty()),
                );
            }
            Ok(found)
        })
        .await
        .unwrap_or_default()
    }

    /// The picture of channel `id`, looked up once a run; empty for one
    /// without a picture, and for now when YouTube did not answer.
    pub async fn channel_avatar(id: String) -> String {
        if !channel::is_channel_id(&id) {
            return String::new();
        }
        let avatar = avatar_of(&id);
        on_core(async move {
            let found = avatar.get_or_try_init(|| look_up_avatar(&id)).await?;
            Ok(found.clone())
        })
        .await
        .unwrap_or_default()
    }

    /// Video `id`'s details in the interface language `language` and the
    /// videos YouTube suggests next. Rejects with a sentence to show when
    /// YouTube cannot be reached and no download has them.
    pub async fn details(id: String, language: String) -> Result<WatchDetails, String> {
        if !search::is_video_id(&id) {
            return Err(message("This video isn't available", &[]));
        }
        let language = short_tag(language);
        let (asked, tag) = (id.clone(), language.clone());
        let answer = on_core(async move {
            let answer = innertube("next", &web_headers(), &details::request(&asked, &tag)).await?;
            Ok(details::read(&answer, &asked, &tag, now()))
        })
        .await;
        let mut details = local_video::details(&id, answer, &language).await?;
        if details.related.is_empty() {
            let (title, tag) = (details.title.clone(), language);
            let found = on_core(async move { by_title(&id, &title, &tag).await });
            details.related = found.await.unwrap_or_default();
        }
        Ok(details)
    }

    /// Videos a search on [title] finds beside video [id], for up next when
    /// its details were not read.
    pub async fn related_by_title(
        id: String,
        title: String,
        language: String,
    ) -> Result<Vec<VideoSummary>, String> {
        let language = short_tag(language);
        on_core(async move { by_title(&id, &title, &language).await }).await
    }

    /// The first page of comments under video `id`, top comments first or
    /// the newest when `newest`, in the interface language `language`.
    pub async fn comments(
        id: String,
        newest: bool,
        language: String,
    ) -> Result<CommentPage, String> {
        if !search::is_video_id(&id) {
            return Err(message("This video isn't available", &[]));
        }
        let language = short_tag(language);
        on_core(async move {
            let section = comments::request(&comments::section_token(&id), &language);
            let header = comments_answer("next", &section, &language).await?;
            let (token, count, create) = comments::sorted(&header, newest);
            let Some(token) = token else {
                return Ok(comments::read(&header, &count));
            };
            let page =
                comments_answer("next", &comments::request(&token, &language), &language).await?;
            Ok(comments::with_box(comments::read(&page, &count), create))
        })
        .await
    }

    /// The first page of comments under community post `id`, top
    /// comments first or the newest when `newest`, in the interface
    /// language `language` (lib/youtube_comments.dart `post`): the post's
    /// page names its comment section. Rejects with a sentence to show
    /// when the post has none or YouTube cannot be reached.
    pub async fn post_comments(
        id: String,
        newest: bool,
        language: String,
    ) -> Result<CommentPage, String> {
        if !comments::is_post_id(&id) {
            return Err(message("No answer", &[]));
        }
        let language = short_tag(language);
        on_core(async move {
            let mut request = http::client()
                .get(format!("https://www.youtube.com/post/{id}?hl=en"))
                .timeout(ANSWER_LIMIT);
            for (key, value) in web_headers() {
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
            let section = posts::initial_data(&String::from_utf8_lossy(&html))
                .and_then(|data| posts::section_token(&data))
                .ok_or_else(|| {
                    message(
                        "This post has no comments section, or comments are turned off",
                        &[],
                    )
                })?;
            let header =
                comments_answer("browse", &comments::request(&section, &language), &language)
                    .await?;
            let (token, count, create) = comments::sorted(&header, newest);
            let Some(token) = token else {
                return Ok(comments::read(&header, &count));
            };
            let page =
                comments_answer("browse", &comments::request(&token, &language), &language).await?;
            Ok(comments::with_box(comments::read(&page, &count), create))
        })
        .await
    }

    /// The page of comments after `token`, or the replies a comment's
    /// `repliesToken` names; `post` when they are a community post's.
    pub async fn more_comments(
        token: String,
        post: bool,
        language: String,
    ) -> Result<CommentPage, String> {
        if token.is_empty() || token.len() > comments::MAX_TOKEN {
            return Err(message("No answer", &[]));
        }
        let language = short_tag(language);
        on_core(async move {
            let page = comments_answer(
                if post { "browse" } else { "next" },
                &comments::request(&token, &language),
                &language,
            )
            .await?;
            Ok(comments::read(&page, ""))
        })
        .await
    }

    /// Whether `error`, what resolving rejected with, says the stream has
    /// not started yet.
    pub fn waits_for_start(error: String) -> bool {
        error.split('\u{1f}').next() == Some(NOT_STARTED)
    }

    /// How many seconds until a stream that has not started is opened
    /// again (`_waitForStart`): when it is scheduled more than a minute
    /// ahead (`starts`, seconds since 1970; `now` is the same), at its
    /// start and 15 s; otherwise 30 s, then 60 and 120 for the `attempts`
    /// made.
    pub fn start_wait(starts: Option<f64>, attempts: f64, now: f64) -> f64 {
        let ahead = starts.map(|at| at - now);
        match ahead {
            Some(left) if left > 60.0 => left + 15.0,
            _ => 30.0 * f64::from(1u32 << attempts.clamp(0.0, 2.0) as u32),
        }
        .min(7.0 * 86_400.0)
    }

    /// Video `id` resolved for the player, its formats picked for this
    /// screen, or at most `max_height` tall when above 0 (a height the
    /// quality menu offered). With the playback source on Piped or Invidious and no
    /// `subtitles` it comes from there first; when YouTube refuses, from
    /// those not tried yet, if Settings allow. Rejects with a sentence to
    /// show when the video cannot be started this way. `audio` is the
    /// sound language chosen for this video (`Playable.audioLanguages`),
    /// none for the one Settings give. With `saved` a finished download of
    /// it plays from its file, offline too, unless the playback rules
    /// disable its codec (`Playable.note`).
    pub async fn resolve(
        id: String,
        max_height: f64,
        subtitles: bool,
        audio: Option<String>,
        saved: bool,
    ) -> Result<Playable, String> {
        if !search::is_video_id(&id) {
            return Err(message("This video isn't available", &[]));
        }
        let displays = crate::displays::sizes();
        let chosen = if max_height.is_finite() {
            max_height.clamp(0.0, 8640.0) as u32
        } else {
            0
        };
        let mut settings = stream::settings(&displays, chosen);
        if let Some(code) = audio.filter(|c| is_language(c)) {
            settings.audio_language = code;
        }
        crate::app_info!("Opening {id}");
        crate::ahead::note_network();
        crate::ahead::note_opening(false);
        let mut refused = None;
        if saved {
            match local_video::open(&id, &settings).await {
                Some(Found::Plays(ready)) => {
                    crate::ahead::note_opening(true);
                    let (mut playable, addresses) = *ready;
                    playable.source = stream::keep(addresses) as f64;
                    return Ok(playable);
                }
                Some(Found::Refused(note)) => refused = Some(note),
                None => {}
            }
        }
        *tried() = (id.clone(), Vec::new());
        let ask = crate::reconnect::ask(&id);
        let ready = if ask == Ask::Quick && relay::order(false, subtitles).is_empty() {
            crate::ahead::taken(&id, &settings).await
        } else {
            None
        };
        let (mut playable, addresses) = match ready {
            Some(ready) => ready,
            None => found(id.clone(), settings, subtitles, ask)
                .await
                .inspect_err(|e| resolve_failed(&id, e))?,
        };
        crate::reconnect::opened_with(&addresses.video);
        playable.source = stream::keep(addresses) as f64;
        if let Some(note) = refused {
            playable.note = note;
        }
        Ok(playable)
    }
}

/// Whether `code` can go into yt-dlp's format expression as a language.
fn is_language(code: &str) -> bool {
    code.len() <= 16 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The video being opened and the servers that could not give it either.
static TRIED: Mutex<(String, Vec<&'static str>)> = Mutex::new((String::new(), Vec::new()));

fn tried() -> std::sync::MutexGuard<'static, (String, Vec<&'static str>)> {
    TRIED.lock().expect("lock poisoned by a panic")
}

/// The servers also asked for the video opened last, for its failure text.
pub(crate) fn servers_tried() -> Vec<String> {
    tried().1.iter().map(|&s| s.to_owned()).collect()
}

/// Why video [id] did not resolve, in the log.
fn resolve_failed(id: &str, error: &str) {
    if YouTube::waits_for_start(error.to_owned()) {
        crate::app_info!("{id} has not started");
        return;
    }
    let detail = plain(error);
    let kind = lumtub_extractor::failure::classify(&[detail.as_str()]).kind;
    crate::app_error!("Playback failed {id} ({kind:?}): {detail}");
}

/// The addresses of video [id] under [settings], from the relay or YouTube
/// as Settings allow, with the subtitles tried first when [subtitles].
pub(crate) async fn found(
    id: String,
    settings: lumtub_player::format_policy::Settings,
    subtitles: bool,
    ask: Ask,
) -> Result<(Playable, stream::Addresses), String> {
    on_core(async move {
        let route = proxy::route().await;
        let mut first = relay::order(false, subtitles);
        if let Some((playable, mut addresses)) = relay::resolve(first.clone(), &id, &settings).await
        {
            addresses.proxy = route.mpv;
            return Ok((playable, addresses));
        }
        // YouTube's addresses were refused each way: the others' go first.
        if ask == Ask::Servers {
            let rest: Vec<_> = relay::order(true, subtitles)
                .into_iter()
                .filter(|k| !first.contains(k))
                .collect();
            first.extend(rest.iter().copied());
            if let Some((playable, mut addresses)) = relay_in_time(rest, &id, &settings).await {
                addresses.proxy = route.mpv;
                return Ok((playable, addresses));
            }
        }
        let found = match from_youtube(&id, &settings, route.ytdlp.as_deref(), ask).await {
            Ok(found) => {
                crate::ahead::answers_again();
                found
            }
            Err(e) => {
                use lumtub_extractor::failure::{FailureKind::*, classify};
                let kind = classify(&[e.as_str()]).kind;
                // As after the quick start's refusal: nothing more is asked
                // for ahead for a while.
                if matches!(kind, RateLimited | BotCheck) {
                    crate::ahead::pause();
                }
                if kind == Upcoming {
                    let start = crate::video_facts::scheduled_start(&id).await;
                    return Err(match start {
                        Some(at) => message(NOT_STARTED, &[&at.to_string()]),
                        None => message(NOT_STARTED, &[]),
                    });
                }
                if !matches!(
                    kind,
                    RateLimited | BotCheck | Challenge | Forbidden | Unknown
                ) {
                    return Err(e);
                }
                let rest: Vec<_> = relay::order(true, subtitles)
                    .into_iter()
                    .filter(|k| !first.contains(k))
                    .collect();
                crate::app_warn!(
                    "YouTube would not play {id} ({kind:?}); trying Piped and Invidious"
                );
                let asked: Vec<_> = first.iter().chain(&rest).copied().collect();
                match relay_in_time(rest, &id, &settings).await {
                    Some(found) => found,
                    // What a yt-dlp behind YouTube's latest change looks
                    // like: the video is tried again with a newer one.
                    None if matches!(kind, Challenge | Forbidden | Unknown)
                        && crate::published::newer().await =>
                    {
                        let ytdlp = route.ytdlp.as_deref();
                        from_youtube(&id, &settings, ytdlp, ask).await?
                    }
                    None => {
                        let mut tried = tried();
                        if tried.0 == id {
                            tried.1 = asked
                                .iter()
                                .map(|k| match k {
                                    relay::Kind::Piped => "Piped",
                                    relay::Kind::Invidious => "Invidious",
                                })
                                .collect();
                        }
                        return Err(e);
                    }
                }
            }
        };
        let (playable, mut addresses) = found;
        addresses.loudness = addresses.loudness.or_else(|| learned_loudness(&id));
        addresses.proxy = route.mpv;
        Ok((playable, addresses))
    })
    .await
}

/// [relay::resolve], given up on after [RELAY_WAIT].
async fn relay_in_time(
    kinds: Vec<relay::Kind>,
    id: &str,
    settings: &lumtub_player::format_policy::Settings,
) -> Option<(Playable, stream::Addresses)> {
    let (id, settings) = (id.to_owned(), settings.clone());
    let asked = tokio::spawn(async move { relay::resolve(kinds, &id, &settings).await });
    match tokio::time::timeout(RELAY_WAIT, asked).await {
        Ok(found) => found.ok()?,
        Err(_) => {
            crate::app_info!("Piped and Invidious took too long; not waiting for them");
            None
        }
    }
}

/// YouTube's `/player` answer for [id] as the core's quick start asks it,
/// as the visitor YouTube's page names (crate::visitor); a refusal that
/// takes it for a bot is asked again at once as the visitor it names.
pub(crate) async fn player(id: &str) -> Result<Value, String> {
    let _starting = crate::list_lookups::starting();
    let asked_as = crate::visitor::for_start().await;
    player_as(id, asked_as, true).await
}

/// Which of YouTube's apps a lookup for a list asks as: the one a quick
/// start asks as, whose answers YouTube refuses least, the TV app or the
/// website. One may tell what another leaves out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum App {
    #[default]
    Quick,
    Tv,
    Web,
}

impl App {
    /// Every app, `first` first.
    pub(crate) fn from_first(first: App) -> impl Iterator<Item = App> {
        let others = [App::Quick, App::Tv, App::Web];
        std::iter::once(first).chain(others.into_iter().filter(move |app| *app != first))
    }
}

/// Why a lookup for a list brought nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unanswered {
    /// YouTube refuses, or none is to be asked for now: the video is not
    /// to be asked about again, as another app either, which would only
    /// keep YouTube refusing, playback included.
    Refused,
    Failed,
}

/// The fields of a `/player` answer that lookups for lists read, a few
/// kilobytes of its few hundred (`VideoLanguages._fields`).
const LIST_FIELDS: &str = "videoDetails.title,videoDetails.shortDescription,videoDetails.viewCount,\
captions.playerCaptionsTracklistRenderer.captionTracks.baseUrl,\
captions.playerCaptionsTracklistRenderer.captionTracks.languageCode,\
captions.playerCaptionsTracklistRenderer.captionTracks.kind,\
captions.playerCaptionsTracklistRenderer.captionTracks.name,\
streamingData.adaptiveFormats.audioTrack,streamingData.adaptiveFormats.xtags,\
microformat.playerMicroformatRenderer.publishDate,\
playabilityStatus.status,playabilityStatus.reason";

/// Whether YouTube still cuts answers down to [LIST_FIELDS] when asked.
static LIST_MASK_WORKS: AtomicBool = AtomicBool::new(true);

/// YouTube's `/player` answer for [id] asked for a list as `app`, a video
/// at a time (crate::list_lookups), cut down to [LIST_FIELDS]. It is asked
/// as the visitor YouTube's page names: without one, YouTube takes most
/// lookups for a bot's. Where the page names none, whole answers are asked
/// for, as the visitor a refusal names is only in those.
pub(crate) async fn player_for_list(id: &str, app: App) -> Result<Value, Unanswered> {
    let visitor = crate::visitor::for_list().await;
    let masked = visitor.is_some() && LIST_MASK_WORKS.load(Ordering::Relaxed);
    let mut answer = list_answer(id, app, visitor.as_ref(), masked).await?;
    if visitor.is_none()
        && crate::visitor::bot_check(&answer)
        && let Some(named) = crate::visitor::from_refusal(&answer, None)
    {
        answer = list_answer(id, app, Some(&named), false).await?;
    } else if masked && lacks_details(&answer) {
        answer = list_answer(id, app, visitor.as_ref(), false).await?;
        if !lacks_details(&answer) && LIST_MASK_WORKS.swap(false, Ordering::Relaxed) {
            crate::app_warn!("The /player field mask left out the video; asking for whole answers");
        }
    }
    let refused = crate::visitor::bot_check(&answer);
    crate::list_lookups::answered(refused);
    if refused {
        return Err(Unanswered::Refused);
    }
    Ok(answer)
}

/// Whether `answer` says the video plays and yet not what it is called.
fn lacks_details(answer: &Value) -> bool {
    let status = &answer["playabilityStatus"]["status"];
    (status.is_null() || status == "OK") && answer.pointer("/videoDetails/title").is_none()
}

/// One `/player` lookup made with the caller's own request, once its turn
/// comes among the lookups for lists; a bot refusal is counted and answered.
pub(crate) async fn player_in_turn(
    headers: &[(String, String)],
    body: &Value,
) -> Result<Value, Unanswered> {
    if !crate::list_lookups::turn().await {
        return Err(Unanswered::Refused);
    }
    let response = send_innertube("player", headers, body)
        .await
        .map_err(|_| Unanswered::Failed)?;
    if response.status().as_u16() == 429 {
        crate::list_lookups::answered(true);
        return Err(Unanswered::Refused);
    }
    let answer = read_innertube(response)
        .await
        .map_err(|_| Unanswered::Failed)?;
    crate::list_lookups::answered(crate::visitor::bot_check(&answer));
    Ok(answer)
}

/// One lookup for a list, once its turn comes.
async fn list_answer(
    id: &str,
    app: App,
    visitor: Option<&crate::visitor::Visitor>,
    masked: bool,
) -> Result<Value, Unanswered> {
    if !crate::list_lookups::turn().await {
        return Err(Unanswered::Refused);
    }
    let (mut headers, mut body) = list_request(id, app);
    if let Some(visitor) = visitor {
        visitor.add(&mut headers, &mut body);
    }
    if masked {
        headers.push(("X-Goog-FieldMask".to_owned(), LIST_FIELDS.to_owned()));
    }
    let failed = |e: String| {
        crate::app_warn!("YouTube player failed: {}", plain(&e));
        Unanswered::Failed
    };
    let response = send_innertube("player", &headers, &body)
        .await
        .map_err(failed)?;
    match response.status().as_u16() {
        429 => {
            crate::list_lookups::answered(true);
            Err(Unanswered::Refused)
        }
        // The mask itself is refused: the next lookups go without.
        400 if masked => {
            LIST_MASK_WORKS.store(false, Ordering::Relaxed);
            crate::app_warn!("YouTube refused the /player field mask; asking for whole answers");
            Err(Unanswered::Failed)
        }
        _ => read_innertube(response).await.map_err(failed),
    }
}

/// The request [player_for_list] makes as `app`.
fn list_request(id: &str, app: App) -> (Vec<(String, String)>, Value) {
    use lumtub_extractor::tv_account::{TV_CLIENT_VERSION, TV_USER_AGENT};
    if app == App::Quick {
        return (quick_headers(), quick::request(id));
    }
    let mut headers = web_headers();
    let mut client = serde_json::json!({
        "clientName": "WEB",
        "clientVersion": search::CLIENT_VERSION,
        "hl": "en",
        "timeZone": "UTC",
        "utcOffsetMinutes": 0,
    });
    if app == App::Tv {
        for (name, value) in &mut headers {
            match name.as_str() {
                "User-Agent" => TV_USER_AGENT.clone_into(value),
                "X-YouTube-Client-Name" => "7".clone_into(value),
                "X-YouTube-Client-Version" => TV_CLIENT_VERSION.clone_into(value),
                _ => {}
            }
        }
        client["clientName"] = "TVHTML5".into();
        client["clientVersion"] = TV_CLIENT_VERSION.into();
        client["userAgent"] = TV_USER_AGENT.into();
    }
    let body = serde_json::json!({"context": {"client": client}, "videoId": id});
    (headers, body)
}

/// The headers the app a quick start asks as sends.
fn quick_headers() -> Vec<(String, String)> {
    quick::headers()
        .as_object()
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

/// YouTube's `/player` answer for [id] to the visitor `asked_as`; with
/// `renew`, a refusal is asked again as the visitor it names.
async fn player_as(
    id: &str,
    asked_as: Option<crate::visitor::Visitor>,
    renew: bool,
) -> Result<Value, String> {
    let mut headers = quick_headers();
    let mut body = quick::request(id);
    if let Some(visitor) = &asked_as {
        visitor.add(&mut headers, &mut body);
    }
    let answer = innertube("player", &headers, &body).await?;
    if !renew || !crate::visitor::bot_check(&answer) {
        return Ok(answer);
    }
    let Some(named) = crate::visitor::from_refusal(&answer, asked_as.as_ref()) else {
        return Ok(answer);
    };
    crate::app_info!(
        "YouTube took the visitor for a bot; starts ask as the visitor its answer named"
    );
    named.add(&mut headers, &mut body);
    innertube("player", &headers, &body).await
}

/// How long a live stream's playlist, or an ended one's number of fragments,
/// is waited for before yt-dlp is asked.
const MASTER_TIMEOUT: Duration = Duration::from_secs(4);
/// How long Piped and Invidious are waited for once YouTube refused a
/// video; their servers go on being measured for the next one.
const RELAY_WAIT: Duration = Duration::from_secs(12);
/// How long quick starts stay off once two visitors in a row got addresses
/// YouTube cuts short (`StreamResolver.quickRefusedFor`): yt-dlp's own
/// clients play meanwhile.
const CUT_FOR: Duration = Duration::from_secs(60);
static CUT_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

/// [player], asked again as a new visitor when YouTube would cut its
/// streams short; none when it would again.
async fn uncut(id: &str) -> Option<Result<Value, String>> {
    let asked_as = crate::visitor::for_start().await;
    let first = player(id).await;
    if !matches!(&first, Ok(answer) if quick::cut_short(answer)) {
        return Some(first);
    }
    crate::app_info!("YouTube cuts this visitor's streams short; starts ask as a new one");
    crate::visitor::forget_only(asked_as.as_ref());
    let again = player(id).await;
    if !matches!(&again, Ok(answer) if quick::cut_short(answer)) {
        return Some(again);
    }
    *CUT_UNTIL.lock().expect("lock poisoned by a panic") = Some(Instant::now() + CUT_FOR);
    crate::ytdlp::ask_default_clients(Some(CUT_FOR));
    None
}

/// The live stream [player] is about, from the playlist it names; none when
/// it is not live or is left to yt-dlp.
async fn live_start(
    player: &Value,
    settings: &lumtub_player::format_policy::Settings,
) -> Option<(Playable, stream::Addresses)> {
    use lumtub_extractor::{live_start, stream_config};
    let address = live_start::manifest(player)?;
    let answer = async {
        let response = lumtub_net::http::client()
            .get(address)
            .header("User-Agent", stream_config::current().quick.user_agent())
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        lumtub_net::http::read_capped_to(response, live_start::MAX_BYTES).await
    };
    let master = tokio::time::timeout(MASTER_TIMEOUT, answer).await.ok()??;
    let info = live_start::info(player, &String::from_utf8_lossy(&master), settings)?;
    stream::log_range(info["id"].as_str().unwrap_or_default(), &info, settings);
    stream::pick(&info, settings)
}

/// The live stream [player] is about when it has just ended, from its
/// fragments, whose number each of its two addresses tells; none for any
/// other video or when it is left to yt-dlp, which lists every one of them.
async fn ended_start(
    player: &Value,
    settings: &lumtub_player::format_policy::Settings,
) -> Option<(Playable, stream::Addresses)> {
    let mut info = quick::ended(player, settings)?;
    let ask = |n: usize| {
        let url = info["requested_formats"][n]["url"]
            .as_str()
            .map(str::to_owned);
        async move { newest_fragment(&url?).await }
    };
    let (picture, sound) = tokio::join!(ask(0), ask(1));
    for (n, found) in [picture?, sound?].into_iter().enumerate() {
        lumtub_player::resolved::set_fragments(&mut info, n, found.0, found.1);
    }
    stream::log_range(info["id"].as_str().unwrap_or_default(), &info, settings);
    stream::from_start(player, info, settings)
}

/// The number of the newest fragment at [url], and how many seconds there
/// are up to it when the server says so. Some servers answer 500 and tell
/// it all the same.
async fn newest_fragment(url: &str) -> Option<(u64, Option<f64>)> {
    let request = lumtub_net::http::client()
        .head(url)
        .header(
            "User-Agent",
            lumtub_extractor::stream_config::current()
                .quick
                .user_agent(),
        )
        .send();
    let response = tokio::time::timeout(MASTER_TIMEOUT, request)
        .await
        .ok()?
        .ok()?;
    let number = |name: &str| {
        let value = response.headers().get(name)?.to_str().ok()?;
        value.trim().parse::<u64>().ok()
    };
    let length = number("x-head-time-millis").map(|ms| ms as f64 / 1000.0);
    Some((number("x-head-seqnum")?, length.filter(|s| *s > 0.0)))
}

/// The measured loudness of the videos asked about last: a quick start's
/// answer tells it even when the video is then left to yt-dlp, whose answer
/// does not (`onLoudness`).
static LOUDNESS: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());
const LOUDNESS_KEPT: usize = 16;

fn note_loudness(id: &str, player: &Value) {
    let Some(loudness) = crate::volume_balance::loudness_in(player) else {
        return;
    };
    let mut kept = LOUDNESS.lock().expect("lock poisoned by a panic");
    kept.retain(|(of, _)| of != id);
    if kept.len() >= LOUDNESS_KEPT {
        kept.remove(0);
    }
    kept.push((id.to_owned(), loudness));
}

fn learned_loudness(id: &str) -> Option<f64> {
    let kept = LOUDNESS.lock().expect("lock poisoned by a panic");
    kept.iter().find(|(of, _)| of == id).map(|&(_, l)| l)
}

/// Whether YouTube cuts streams short here for now, so that visionOS's
/// addresses are no way past a refusal (`visionCut`).
pub(crate) fn cut_short_now() -> bool {
    CUT_UNTIL
        .lock()
        .expect("lock poisoned by a panic")
        .is_some_and(|until| Instant::now() < until)
}

/// [id] as the core's quick start plays it; none when it is left to yt-dlp.
pub(crate) async fn quick_start(
    id: &str,
    settings: &lumtub_player::format_policy::Settings,
) -> Option<(Playable, stream::Addresses)> {
    quick_or_taller(id, settings, &mut false).await
}

/// [quick_start]; [taller] says whether [id] is live with a picture above
/// 1080p that what was found does not have.
async fn quick_or_taller(
    id: &str,
    settings: &lumtub_player::format_policy::Settings,
    taller: &mut bool,
) -> Option<(Playable, stream::Addresses)> {
    let started = Instant::now();
    let off = CUT_UNTIL
        .lock()
        .expect("lock poisoned by a panic")
        .is_some_and(|until| started < until);
    let answer = if off { None } else { uncut(id).await };
    let Some(answer) = answer else {
        crate::app_info!("quick start of {id} left to yt-dlp (its streams would be cut short)");
        return None;
    };
    match answer {
        Ok(player) => {
            note_loudness(id, &player);
            *taller = lumtub_extractor::live_start::above(&player, 1080);
            if let Some(found) = live_start(&player, settings).await {
                *taller &= found.0.height <= 1080.0;
                crate::app_info!(
                    "quick start of live {id} in {} ms",
                    started.elapsed().as_millis()
                );
                return Some(found);
            }
            if let Some(found) = ended_start(&player, settings).await {
                crate::app_info!(
                    "quick start of {id}, a live that just ended, in {} ms",
                    started.elapsed().as_millis()
                );
                return Some(found);
            }
            if let Some(found) = stream::from_player(&player, settings) {
                if let Some(info) = quick::info(&player, settings) {
                    stream::log_range(id, &info, settings);
                }
                crate::app_info!(
                    "quick start of {id} in {} ms",
                    started.elapsed().as_millis()
                );
                return Some(found);
            }
            if crate::visitor::bot_check(&player) {
                crate::ahead::pause();
            }
            let why = lumtub_extractor::video_facts::player_why(&player.to_string());
            crate::app_info!("quick start of {id} left to yt-dlp ({why})");
        }
        Err(e) => {
            use lumtub_extractor::failure::{FailureKind, classify};
            if classify(&[e.as_str()]).kind == FailureKind::RateLimited {
                crate::ahead::pause();
            }
            crate::app_info!("quick start of {id} left to yt-dlp ({})", plain(&e));
        }
    }
    None
}

/// Live `id` with picture above 1080p, which only comes as separate
/// streams that yt-dlp lists when asked for them; none when the settings
/// cap the height there or the stream has nothing taller.
async fn taller_live(
    id: &str,
    settings: &lumtub_player::format_policy::Settings,
    proxy: Option<&str>,
) -> Option<(Playable, stream::Addresses)> {
    // Nor in Low resource mode or with low resource use first: it is a
    // request of its own for more than either wants.
    if (1..=1080).contains(&settings.max_height)
        || crate::looks::low_resource()
        || crate::formats::strategy() == "lowResource"
    {
        return None;
    }
    let info = crate::ytdlp::live_info(id, settings, proxy).await.ok()?;
    lumtub_player::stream_pick::live_split(&info, settings, 1080)?;
    stream::pick(&info, settings)
}

/// [id] from YouTube: the core's quick start, else yt-dlp; after YouTube
/// refused the addresses, as [ask] says.
async fn from_youtube(
    id: &str,
    settings: &lumtub_player::format_policy::Settings,
    proxy: Option<&str>,
    ask: Ask,
) -> Result<(Playable, stream::Addresses), String> {
    match ask {
        Ask::Quick => {}
        Ask::NewVisitor => crate::visitor::forget(),
        Ask::YtDlp | Ask::Servers => {
            crate::app_info!("YouTube refused {id} again; asking yt-dlp")
        }
    }
    let ytdlp_first = matches!(ask, Ask::YtDlp | Ask::Servers);
    // yt-dlp is only waited for a second time where YouTube lists more.
    let mut more = false;
    if !ytdlp_first && let Some(found) = quick_or_taller(id, settings, &mut more).await {
        if more && let Some(taller) = taller_live(id, settings, proxy).await {
            return Ok(taller);
        }
        return Ok(found);
    }
    let (info, note) = match crate::account::info(id, settings, proxy).await {
        Ok(answer) => answer,
        // Its addresses may play this time; an error surely does not.
        Err(error) if ytdlp_first => {
            return quick_start(id, settings).await.ok_or(error);
        }
        Err(error) => return Err(error),
    };
    stream::log_range(id, &info, settings);
    if more
        && info["live_status"] == "is_live"
        && let Some(taller) = taller_live(id, settings, proxy).await
    {
        return Ok(taller);
    }
    let (mut playable, addresses) =
        stream::pick(&info, settings).ok_or_else(|| message("This video isn't available", &[]))?;
    if let Some(note) = note {
        playable.note = note;
    }
    Ok((playable, addresses))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_full_listing_of_yt_dlp_goes_on_where_it_stopped() {
        let url = "ytsearch60:cats";
        let next = ytdlp_after(url, 60, 60, 60).expect("more");
        assert_eq!(ytdlp_place(&next), Some((120, url)));
        assert_eq!(ytdlp_after(url, 0, 60, 59), None);
        assert_eq!(ytdlp_after(url, WHOLE_PLAYLIST - 60, 60, 60), None);
        assert_eq!(ytdlp_place("ytdlp:1\nfile:///etc"), None);
        assert_eq!(ytdlp_place("youtube-token"), None);
    }

    #[test]
    fn a_missing_feed_is_left_alone_for_a_day() {
        let now = Instant::now();
        note_feed_missing("UCnofeed", now);
        assert!(feed_missing("UCnofeed", now + Duration::from_secs(3600)));
        assert!(!feed_missing("UCnofeed", now + FEED_MISSING));
        assert!(!feed_missing("UCother", now));
    }

    #[test]
    fn home_searches_are_kept_half_an_hour_and_sixteen_at_most() {
        let mut kept = HomeSearches::default();
        let now = Instant::now();
        for query in 0..=HOME_SEARCHES {
            kept.keep(query.to_string(), Vec::new(), now);
        }
        assert!(kept.get("0", now).is_none());
        assert!(kept.get("1", now).is_some());
        assert!(kept.get("1", now + HOME_SEARCH_LIFE).is_none());
    }

    #[test]
    fn channels_whose_feed_failed_are_named() {
        let (feeds, failed) = super::split_feeds(vec![
            ("a".to_owned(), Some("feed".to_owned())),
            ("b".to_owned(), None),
        ]);
        assert_eq!(feeds, [("a".to_owned(), "feed".to_owned())]);
        assert_eq!(failed, ["b"]);
    }

    #[test]
    fn a_whole_playlist_keeps_each_video_once_and_stops() {
        let videos = |from: usize, to: usize| -> Vec<super::VideoSummary> {
            (from..to)
                .map(|n| super::VideoSummary {
                    id: n.to_string(),
                    ..Default::default()
                })
                .collect()
        };
        let (mut all, mut seen) = (Vec::new(), super::HashSet::new());
        assert!(super::append_page(&mut all, &mut seen, videos(0, 100)));
        // A page of videos already read ends the reading.
        assert!(!super::append_page(&mut all, &mut seen, videos(0, 100)));
        assert!(!super::append_page(&mut all, &mut seen, videos(100, 6000)));
        assert_eq!(all.len(), super::WHOLE_PLAYLIST);
    }

    use super::*;

    #[test]
    fn a_message_carries_its_arguments() {
        assert_eq!(message("Plain", &[]), "Plain");
        assert_eq!(
            message("HTTP {0}{1}", &["500", "a\u{1f}b"]),
            "HTTP {0}{1}\u{1f}500\u{1f}ab"
        );
    }

    #[test]
    fn an_ended_live_tells_its_newest_fragment_even_with_an_error() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = server.local_addr().expect("an address");
        let answers = [
            "HTTP/1.1 500 Error\r\nX-Head-Seqnum: 5399\r\nX-Head-Time-Millis: 10800500\r\n",
            "HTTP/1.1 200 OK\r\nX-Head-Seqnum: 7\r\n",
            "HTTP/1.1 403 Forbidden\r\n",
        ];
        let served = std::thread::spawn(move || {
            for answer in answers {
                let (mut from, _) = server.accept().expect("a request");
                let mut asked = [0; 2048];
                let read = from.read(&mut asked).expect("a request");
                assert!(asked[..read].starts_with(b"HEAD /videoplayback?a=1 "));
                let rest = "Content-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = from.write_all(format!("{answer}{rest}").as_bytes());
            }
        });
        let url = format!("http://{address}/videoplayback?a=1");
        let ask = || http::runtime().block_on(newest_fragment(&url));
        assert_eq!(ask(), Some((5_399, Some(10_800.5))));
        assert_eq!(ask(), Some((7, None)));
        assert_eq!(ask(), None);
        served.join().expect("the server");
    }

    #[test]
    fn a_stream_not_started_is_opened_again_at_its_start_or_after_a_wait() {
        assert!(YouTube::waits_for_start(message(NOT_STARTED, &[])));
        assert!(!YouTube::waits_for_start("Nothing found".to_owned()));
        // Scheduled two hours ahead: at its start and 15 s.
        assert_eq!(YouTube::start_wait(Some(7_200.0), 0.0, 0.0), 7_215.0);
        // Soon, past or unknown: 30 s, 60, then 120.
        assert_eq!(YouTube::start_wait(Some(30.0), 0.0, 0.0), 30.0);
        assert_eq!(YouTube::start_wait(None, 1.0, 0.0), 60.0);
        assert_eq!(YouTube::start_wait(None, 9.0, 0.0), 120.0);
    }

    #[test]
    fn the_app_that_told_last_is_asked_first() {
        use super::App;
        let order = |first| App::from_first(first).collect::<Vec<_>>();
        assert_eq!(order(App::Quick), [App::Quick, App::Tv, App::Web]);
        assert_eq!(order(App::Web), [App::Web, App::Quick, App::Tv]);
    }

    #[test]
    fn a_cut_down_answer_must_still_name_the_video() {
        use super::lacks_details;
        use serde_json::json;
        let ok = json!({"status": "OK"});
        assert!(lacks_details(&json!({})));
        assert!(lacks_details(&json!({"playabilityStatus": ok})));
        assert!(!lacks_details(
            &json!({"playabilityStatus": ok, "videoDetails": {"title": "T"}})
        ));
        assert!(!lacks_details(
            &json!({"playabilityStatus": {"status": "ERROR"}})
        ));
    }
}
