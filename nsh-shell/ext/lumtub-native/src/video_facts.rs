//! Fills in what a card's listing left out of a video: its length, views
//! and the day it came out (lib/video_facts_lookup.dart). Who is asked and
//! when is `lumtub_discover::facts_book`'s; here YouTube is asked, the way
//! a quick start asks and, when that client is refused, the way the
//! signed-out TV client asks. Where YouTube wants both signed in (it takes
//! some addresses for bots), the watch page and a search for the id tell
//! instead, and `/player` is left alone for a while.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_discover::facts_book::{Book, Kept, Lacks};
use lumtub_discover::live_looks::{self, LOOKS_AT_MOST};
use lumtub_discover::wander::parse_time;
use lumtub_extractor::video_facts::{Facts, player_why};
use lumtub_extractor::{innertube, quick, tv_history};
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::Value;
use tokio::sync::oneshot;

use crate::channel::ChannelSummary;
use crate::learning_store::write_atomic;
use crate::search::{self, VideoSummary};
use crate::youtube::{Unanswered, on_core, player_in_turn, post_innertube, short_tag, web_headers};

/// The book is written this long after the first new answer.
const SAVE_AFTER: Duration = Duration::from_secs(2);
/// How long `/player` is left alone once it wants sign-in.
const PLAYER_REST: Duration = Duration::from_secs(30 * 60);
/// Cards of one video that wait for its answer; more read what is known.
const WAITERS_A_VIDEO: usize = 8;
/// Videos of the Subscriptions feed asked at once whether they are live.
const LOOKS_AT_ONCE: usize = 6;
/// A search finds the video, when it does, among its first results.
const SEARCH_FIRST: usize = 5;

#[derive(Default)]
struct State {
    book: Option<Book>,
    /// The cards waiting for a video that is waiting or being asked about;
    /// dropping them wakes the cards.
    waiters: HashMap<String, Vec<oneshot::Sender<()>>>,
    /// The waiting videos a card of which lacks its day; no more than wait.
    dayless: HashSet<String>,
    player_refused: Option<Instant>,
    told_why: bool,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
static SAVING: AtomicBool = AtomicBool::new(false);

fn file() -> Option<std::path::PathBuf> {
    crate::ytdlp::app_root().map(|root| root.join("cache").join("video_facts.json"))
}

/// The state with the book read from its file; off the UI thread.
fn state() -> MutexGuard<'static, State> {
    let mut state = STATE.lock().expect("lock poisoned by a panic");
    if state.book.is_none() {
        let text = file()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        state.book = Some(Book::from_json(&text));
    }
    state
}

impl State {
    fn book(&mut self) -> &mut Book {
        self.book.get_or_insert_with(Book::default)
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Writes the book a moment after the first new answer, once for all that
/// come meanwhile.
fn save_later() {
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(SAVE_AFTER);
        SAVING.store(false, Ordering::Release);
        let text = state().book().to_json();
        if let Some(path) = file()
            && let Err(e) = write_atomic(&path, &text)
        {
            crate::app_warn!("Could not save video facts: {}", e.kind());
        }
    });
}

/// What `video` lacks that a lookup may fill in; none for a live or an
/// upcoming one, a playlist or a channel, and one that lacks nothing.
fn lacks(video: &VideoSummary) -> Option<Lacks> {
    let lacks = Lacks {
        length: video.seconds.is_none(),
        views: video.views.is_none(),
        // An age in the interface language's words is shown as written.
        published: video.published.is_none() && video.age.is_none(),
    };
    (video.kind == "video"
        && !video.live
        && video.starts.is_none()
        && lacks.any()
        && search::is_video_id(&video.id))
    .then_some(lacks)
}

/// `video` with what it lacked taken from `kept`, its counts written for
/// `language`; none when `kept` adds nothing.
fn filled(video: &VideoSummary, kept: &Kept, language: &str) -> Option<VideoSummary> {
    let mut out = video.clone();
    match kept.live.as_deref() {
        Some("is_live") => out.live = true,
        Some(_) => {}
        None => {
            if out.seconds.is_none()
                && let Some(length) = kept.length
            {
                out.seconds = Some(length as f64);
                out.length = search::clock(length as f64);
            }
        }
    }
    if out.views.is_none()
        && let Some(views) = kept.views
    {
        out.views = Some(views as f64);
        out.count = search::format_count(views as f64, language);
    }
    if out.published.is_none() {
        out.published = kept.published.map(|at| at as f64);
    }
    (out != *video).then_some(out)
}

/// How long opening a link waits to learn whether its video is live.
const AT_ONCE: Duration = Duration::from_secs(4);
/// The most videos of the history named in one go.
const NAMED_AT_MOST: usize = 50;

/// What `/player` says of `id` now; none while it is left alone or slow.
pub(crate) async fn at_once(id: &str) -> Option<Kept> {
    if resting() {
        return None;
    }
    let kept = tokio::time::timeout(AT_ONCE, by_player(id, now()))
        .await
        .ok()?
        .ok()?;
    state().book().learnt(id, kept.clone());
    Some(kept)
}

/// A linked video's card with whether it is live, else its length, and the
/// day it came out.
pub(crate) fn now_known(mut video: VideoSummary, kept: &Kept) -> VideoSummary {
    video.live = kept.live.as_deref() == Some("is_live");
    if kept.live.is_none()
        && let Some(length) = kept.length
    {
        video.seconds = Some(length as f64);
        video.length = search::clock(length as f64);
    }
    video.published = kept.published.map(|at| at as f64);
    video
}

/// Whether `video` is still the card of a link nothing was learnt about: no
/// title or channel, or the Flutter app's "YouTube video · id".
fn unnamed(video: &VideoSummary) -> bool {
    video.title.trim().is_empty() || video.channel.trim().is_empty() || placeholder(video)
}

fn placeholder(video: &VideoSummary) -> bool {
    video.channel_id.is_empty() && video.channel == "YouTube" && video.title.contains(&video.id)
}

/// `video` with what its watch page says and its card does not; none when
/// that adds nothing.
fn detailed(
    video: &VideoSummary,
    title: &str,
    channel: Option<&ChannelSummary>,
    views: &str,
    published: Option<f64>,
    seconds: Option<f64>,
) -> Option<VideoSummary> {
    let mut out = video.clone();
    let placeholder = placeholder(video);
    if (placeholder || out.title.trim().is_empty()) && !title.is_empty() {
        out.title = title.to_owned();
    }
    if let Some(channel) = channel {
        if (placeholder || out.channel.trim().is_empty() || out.channel == "YouTube")
            && !channel.name.is_empty()
        {
            out.channel = channel.name.clone();
        }
        if out.channel_id.is_empty() {
            out.channel_id = channel.id.clone();
        }
    }
    if !out.live {
        if out.seconds.is_none()
            && let Some(length) = seconds.filter(|s| *s > 0.0)
        {
            out.seconds = Some(length);
            out.length = search::clock(length);
        }
        if out.count.is_empty() {
            out.count = views.to_owned();
        }
    }
    if out.published.is_none() && out.age.is_none() {
        out.published = published;
    }
    (out != *video).then_some(out)
}

fn of_player(answer: &Value, asked: i64) -> Option<Kept> {
    let facts = Facts::from_player(&answer.to_string());
    Some(Kept {
        length: facts.length,
        views: facts.views,
        published: facts.published.as_deref().and_then(parse_time),
        live: facts.live.map(str::to_owned),
        asked,
    })
    .filter(Kept::any)
}

/// When the stream or premiere `id` is scheduled to start, in seconds
/// since 1970, when YouTube says.
pub(crate) async fn scheduled_start(id: &str) -> Option<u64> {
    let mut headers = pairs(&quick::headers());
    let mut body = quick::request(id);
    if let Some(visitor) = crate::visitor::for_start().await {
        visitor.add(&mut headers, &mut body);
    }
    let answer = post_innertube("player", &headers, &body).await.ok()?;
    answer
        .pointer("/playabilityStatus/liveStreamability/liveStreamabilityRenderer/offlineSlate/liveStreamOfflineSlateRenderer/scheduledStartTime")?
        .as_str()?
        .parse()
        .ok()
}

fn pairs(headers: &Value) -> Vec<(String, String)> {
    headers
        .as_object()
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

/// The facts of `id` without `/player`, which YouTube may keep for
/// signed-in viewers: the views and the day from the watch page's `/next`,
/// and the length from a search for the id.
async fn without_player(id: &str, asked: i64) -> Option<Kept> {
    let next = post_innertube("next", &web_headers(), &crate::details::request(id, "en"))
        .await
        .ok()
        .map(|answer| innertube::next(&answer, asked.max(0) as u64, "en").facts);
    let searched = post_innertube("search", &web_headers(), &search::request(id, None))
        .await
        .ok()
        .and_then(|answer| {
            search::page(&answer, "en")
                .videos
                .into_iter()
                .take(SEARCH_FIRST)
                .find(|v| v.id == id && v.kind == "video")
        });
    let whole = |v: f64| v as i64;
    Some(Kept {
        length: searched
            .as_ref()
            .filter(|v| !v.live)
            .and_then(|v| v.seconds)
            .map(whole),
        views: next
            .as_ref()
            .and_then(|n| n.views)
            .map(|v| v as i64)
            .or(searched.as_ref().and_then(|v| v.views).map(whole)),
        published: next
            .as_ref()
            .and_then(|n| n.published)
            .map(|at| at as i64)
            .or(searched.as_ref().and_then(|v| v.published).map(whole)),
        live: searched.as_ref().and_then(|v| {
            if v.live {
                Some("is_live".to_owned())
            } else {
                v.starts.map(|_| "is_upcoming".to_owned())
            }
        }),
        asked,
    })
    .filter(Kept::any)
}

/// The day `id` came out, from its watch page read in English: the quick
/// start client's `/player` says none.
async fn day(id: &str, asked: i64) -> Option<i64> {
    let answer = post_innertube("next", &web_headers(), &crate::details::request(id, "en"))
        .await
        .ok()?;
    let facts = innertube::next(&answer, asked.max(0) as u64, "en").facts;
    facts.published.map(|at| at as i64)
}

/// Whether `/player` is left alone for now.
fn resting() -> bool {
    state()
        .player_refused
        .is_some_and(|at| at.elapsed() < PLAYER_REST)
}

/// The facts `/player` gives for `id`; else what its two clients answered.
async fn by_player(id: &str, asked: i64) -> Result<Kept, Box<[Option<Value>; 2]>> {
    let mut headers = pairs(&quick::headers());
    let mut body = quick::request(id);
    if let Some(visitor) = crate::visitor::for_start().await {
        visitor.add(&mut headers, &mut body);
    }
    let first = match player_in_turn(&headers, &body).await {
        Ok(answer) => Some(answer),
        Err(Unanswered::Failed) => None,
        // No lookup is to be asked for now.
        Err(Unanswered::Refused) => return Err(Box::new([None, None])),
    };
    if let Some(kept) = first.as_ref().and_then(|answer| of_player(answer, asked)) {
        return Ok(kept);
    }
    // Taken for a bot's, the lookup is not asked again as another app.
    if first.as_ref().is_some_and(crate::visitor::bot_check) {
        state().player_refused = Some(Instant::now());
        return Err(Box::new([first, None]));
    }
    let tv = tv_history::anonymous_player(id);
    let second = player_in_turn(&pairs(&tv["headers"]), &tv["body"])
        .await
        .ok();
    if let Some(kept) = second.as_ref().and_then(|answer| of_player(answer, asked)) {
        return Ok(kept);
    }
    if second
        .as_ref()
        .is_some_and(|answer| answer["playabilityStatus"]["status"] == "LOGIN_REQUIRED")
    {
        state().player_refused = Some(Instant::now());
    }
    Err(Box::new([first, second]))
}

/// The facts YouTube gives for `id`, its day looked for on the watch page
/// too where a card lacks it (`dayless`); none when it cannot be reached
/// or says nothing.
async fn ask(id: &str, dayless: bool) -> Option<Kept> {
    let asked = now();
    if resting() {
        return without_player(id, asked).await;
    }
    let [first, second] = match by_player(id, asked).await {
        Ok(mut kept) => {
            if dayless && kept.published.is_none() && kept.live.is_none() {
                kept.published = day(id, asked).await;
            }
            return Some(kept);
        }
        Err(answers) => *answers,
    };
    let found = without_player(id, asked).await;
    let mut state = state();
    if !std::mem::replace(&mut state.told_why, true) {
        let why = |answer: Option<&Value>| {
            answer.map_or_else(|| "no answer".to_owned(), |a| player_why(&a.to_string()))
        };
        crate::app_info!(
            "Video facts of {id}: quick start client gave none ({}), TV client neither ({}), watch page and search {}",
            why(first.as_ref()),
            why(second.as_ref()),
            if found.is_some() { "did" } else { "neither" }
        );
    }
    found
}

/// Asks about the videos waiting, as many at once as the book lets.
fn pump() {
    loop {
        let (id, dayless) = {
            let mut state = state();
            let Some(id) = state.book().start_next() else {
                return;
            };
            let dayless = state.dayless.remove(&id);
            (id, dayless)
        };
        http::runtime().spawn(async move {
            let facts = ask(&id, dayless).await;
            let (changed, woken) = {
                let mut state = state();
                state.book().done(&id, facts);
                (state.book().take_changed(), state.waiters.remove(&id))
            };
            drop(woken);
            if changed {
                save_later();
            }
            pump();
        });
    }
}

/// What a look at some videos said: those that are live now, and those
/// that neither are nor will be; one in neither gave no such answer.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct LiveLook {
    pub live: Vec<String>,
    pub over: Vec<String>,
    /// The streams and premieres not yet started whose time YouTube says.
    pub upcoming: Vec<Upcoming>,
}

/// A stream or premiere and when it is scheduled to start, in seconds
/// since 1970.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Upcoming {
    pub id: String,
    pub starts: f64,
}

/// What listings leave out of their videos.
#[module]
pub struct VideoFacts;

#[module]
impl VideoFacts {
    /// `video`, as kept in the history, completed from its watch page's
    /// `title`, `channel`, `views` (in short), day and length in `seconds`;
    /// none when that adds nothing.
    pub fn from_details(
        video: VideoSummary,
        title: String,
        channel: Option<ChannelSummary>,
        views: String,
        published: Option<f64>,
        seconds: Option<f64>,
    ) -> Option<VideoSummary> {
        detailed(&video, &title, channel.as_ref(), &views, published, seconds)
    }

    /// Those of `videos` kept without a title or channel that YouTube could
    /// name now, at most 50, asked one at a time.
    pub async fn name_linked(videos: Vec<VideoSummary>) -> Vec<VideoSummary> {
        on_core(async move {
            let mut named = Vec::new();
            for mut video in videos.into_iter().filter(unnamed).take(NAMED_AT_MOST) {
                if !search::is_video_id(&video.id) {
                    continue;
                }
                let Some((title, channel)) = crate::link::names(&video.id).await else {
                    continue;
                };
                let placeholder = placeholder(&video);
                if placeholder || video.title.trim().is_empty() {
                    video.title = title;
                }
                if placeholder || video.channel.trim().is_empty() {
                    video.channel = channel;
                }
                named.push(video);
            }
            Ok(named)
        })
        .await
        .unwrap_or_default()
    }

    /// The videos of the Subscriptions feed `videos` to ask
    /// [`VideoFacts::live`] about, in that order: `was`, those live at the
    /// last look, then the newest.
    pub fn to_look(videos: Vec<VideoSummary>, was: Vec<String>) -> Vec<String> {
        live_looks::to_look(
            videos.iter().map(|v| (v.id.as_str(), v.published)),
            &was,
            now(),
        )
    }

    /// Whether each of `ids` is live now, a few asked at a time; what else
    /// YouTube says of them is kept for their cards. Asks nothing while
    /// `/player` is left alone.
    pub async fn live(ids: Vec<String>) -> LiveLook {
        on_core(async move {
            let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(LOOKS_AT_ONCE));
            let mut asks = tokio::task::JoinSet::new();
            for id in ids
                .into_iter()
                .filter(|id| search::is_video_id(id))
                .take(LOOKS_AT_MOST)
            {
                let gate = std::sync::Arc::clone(&gate);
                asks.spawn(async move {
                    let _turn = gate.acquire_owned().await.ok()?;
                    if resting() {
                        return None;
                    }
                    Some((by_player(&id, now()).await.ok()?, id))
                });
            }
            let mut look = LiveLook::default();
            while let Some(answer) = asks.join_next().await {
                let Ok(Some((kept, id))) = answer else {
                    continue;
                };
                state().book().learnt(&id, kept.clone());
                match kept.live.as_deref() {
                    Some("is_live") => look.live.push(id),
                    None => look.over.push(id),
                    Some("is_upcoming") => {
                        if let Some(at) = scheduled_start(&id).await {
                            look.upcoming.push(Upcoming {
                                id,
                                starts: at as f64,
                            });
                        }
                    }
                    Some(_) => {}
                }
            }
            if state().book().take_changed() {
                save_later();
            }
            Ok(look)
        })
        .await
        .unwrap_or_default()
    }

    /// `video` with the length, views and day its listing left out, its
    /// counts written for `language` (the interface language's tag): at
    /// once when they are known, else once YouTube was asked (each video
    /// once, two at a time, the card asked for last first). None when it
    /// lacks nothing a lookup fills in (a live, a playlist), when nothing
    /// could be found, or when it waited behind too many others.
    pub async fn fill(video: VideoSummary, language: String) -> Option<VideoSummary> {
        let lacks = lacks(&video)?;
        let language = short_tag(language);
        on_core(async move {
            let waiter = {
                let mut state = state();
                let wanted = state.book().want(&video.id, lacks, now());
                for dropped in &wanted.dropped {
                    state.waiters.remove(dropped);
                    state.dayless.remove(dropped);
                }
                if wanted.queued && lacks.published {
                    state.dayless.insert(video.id.clone());
                }
                let waits = wanted.queued
                    || state
                        .waiters
                        .get(&video.id)
                        .is_some_and(|w| w.len() < WAITERS_A_VIDEO);
                waits.then(|| {
                    let (wake, woken) = oneshot::channel();
                    state
                        .waiters
                        .entry(video.id.clone())
                        .or_default()
                        .push(wake);
                    woken
                })
            };
            if let Some(woken) = waiter {
                pump();
                // Woken by the answer, or by being dropped from the wait.
                let _ = woken.await;
            }
            let mut state = state();
            Ok(state
                .book()
                .known(&video.id)
                .and_then(|kept| filled(&video, kept, &language)))
        })
        .await
        .ok()
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video() -> VideoSummary {
        VideoSummary {
            age: None,
            id: "abcdefghijk".into(),
            kind: "video".into(),
            title: "A video".into(),
            channel: "A channel".into(),
            channel_id: String::new(),
            seconds: None,
            views: Some(12.0),
            live: false,
            starts: None,
            published: None,
            members: false,
            length: String::new(),
            count: "12".into(),
            thumbnail: String::new(),
        }
    }

    #[test]
    fn only_a_plain_video_that_lacks_something_is_looked_up() {
        assert_eq!(
            lacks(&video()),
            Some(Lacks {
                length: true,
                views: false,
                published: true
            })
        );
        let whole = VideoSummary {
            seconds: Some(1.0),
            published: Some(1.0),
            ..video()
        };
        assert_eq!(lacks(&whole), None);
        // Its age as YouTube wrote it is shown; no day is asked for.
        let aged = VideoSummary {
            seconds: Some(1.0),
            age: Some("2年前".into()),
            ..video()
        };
        assert_eq!(lacks(&aged), None);
        for other in [
            VideoSummary {
                live: true,
                ..video()
            },
            VideoSummary {
                starts: Some(5.0),
                ..video()
            },
            VideoSummary {
                kind: "playlist".into(),
                ..video()
            },
            VideoSummary {
                id: "PL123".into(),
                ..video()
            },
        ] {
            assert_eq!(lacks(&other), None);
        }
    }

    #[test]
    fn what_is_known_fills_in_only_what_the_listing_left_out() {
        let kept = Kept {
            length: Some(245),
            views: Some(99_000),
            published: Some(1_700_000_000),
            live: None,
            asked: 0,
        };
        let out = filled(&video(), &kept, "en").unwrap();
        assert_eq!((out.seconds, out.length.as_str()), (Some(245.0), "4:05"));
        // The listing's own views stay.
        assert_eq!((out.views, out.count.as_str()), (Some(12.0), "12"));
        assert_eq!(out.published, Some(1_700_000_000.0));
        let viewless = VideoSummary {
            views: None,
            count: String::new(),
            ..video()
        };
        let out = filled(&viewless, &kept, "en").unwrap();
        assert_eq!(out.views, Some(99_000.0));
        assert!(!out.count.is_empty());
        // A video found live is shown as one, with no length.
        let live = Kept {
            live: Some("is_live".into()),
            length: Some(9),
            ..Kept::default()
        };
        let out = filled(&video(), &live, "en").unwrap();
        assert!(out.live && out.seconds.is_none());
        assert_eq!(filled(&video(), &Kept::default(), "en"), None);
    }

    #[test]
    fn a_player_answer_gives_the_length_the_views_and_the_day() {
        let answer = serde_json::json!({
            "videoDetails": {"lengthSeconds": "245", "viewCount": "1200"},
            "microformat": {"playerMicroformatRenderer": {"publishDate": "2026-12-01T08:00:00-08:00"}}
        });
        let kept = of_player(&answer, 77).unwrap();
        assert_eq!(
            (kept.length, kept.views, kept.asked),
            (Some(245), Some(1200), 77)
        );
        assert_eq!(kept.published, parse_time("2026-12-01T16:00:00Z"));
        let refused = serde_json::json!({"playabilityStatus": {"status": "LOGIN_REQUIRED"}});
        assert_eq!(of_player(&refused, 77), None);
    }

    #[test]
    fn a_linked_video_is_marked_live_and_completed_from_its_page() {
        let kept = Kept {
            length: Some(65),
            views: None,
            published: None,
            live: Some("is_live".into()),
            asked: 0,
        };
        let live = now_known(video(), &kept);
        assert!(live.live && live.seconds.is_none());

        let mut card = video();
        (card.title, card.channel, card.count) = (String::new(), String::new(), String::new());
        let channel = ChannelSummary {
            id: "UCaaaaaaaaaaaaaaaaaaaaaa".into(),
            name: "Its channel".into(),
            avatar: String::new(),
            subscribers: String::new(),
        };
        let full = detailed(&card, "Its title", Some(&channel), "3K", None, Some(65.0))
            .expect("says more");
        assert_eq!(
            (full.title.as_str(), full.channel.as_str()),
            ("Its title", "Its channel")
        );
        assert_eq!((full.channel_id, full.count.as_str()), (channel.id, "3K"));
        assert_eq!(full.length, "1:05");
        assert_eq!(detailed(&video(), "Other", None, "", None, None), None);
    }
}
