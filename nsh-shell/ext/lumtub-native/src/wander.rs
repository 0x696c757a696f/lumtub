//! Wander, as the Flutter app's (lib/wander/wander_controller.dart): the
//! core's store (lumtub_discover::wander_store) opened on the same data folder,
//! with the built-in collections shipped in the binary, and sessions that
//! pick one video at a time by the kept rule. What the list filters hide
//! is left out of every pick.

use lumtub_discover::{wander, wander_store};
use lumtub_ffi::lumtub_string_free;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::sync::Mutex;

use crate::search::VideoSummary;
use crate::wander_pages::{
    self, WanderCard, WanderCollections, WanderPool, WanderPreview, WanderRefreshed, WanderRule,
};

/// The collections built into Lumtub, under `wander/` in the repository.
pub(crate) const BUILT_IN: [(&str, &str); 8] = [
    (
        "daily-life",
        include_str!("../../../../wander/daily-life.json"),
    ),
    ("windows", include_str!("../../../../wander/windows.json")),
    ("radio", include_str!("../../../../wander/radio.json")),
    ("poems", include_str!("../../../../wander/poems.json")),
    (
        "curiosities",
        include_str!("../../../../wander/curiosities.json"),
    ),
    ("cinema", include_str!("../../../../wander/cinema.json")),
    ("archive", include_str!("../../../../wander/archive.json")),
    ("bottles", include_str!("../../../../wander/bottles.json")),
];
/// The ways to set out (wander_store `Way`).
pub(crate) const WAYS: [&str; 7] = [
    "surprise",
    "daily",
    "time_capsule",
    "window",
    "radio",
    "cinema",
    "bottles",
];
/// The picks of the day (wander_store `today_source`).
const TODAY_KINDS: [&str; 4] = ["poem", "music", "curiosity", "cinema"];
/// The longest topic, language or collection id taken from the page.
const MAX_CHOICE: usize = 64;

pub(crate) type CoreCall = unsafe extern "C" fn(*const u8, usize) -> *mut c_char;

/// Calls the core's JSON function [call] with [ask] and reads its answer;
/// Null when it gave none or it does not parse.
pub(crate) fn core(call: CoreCall, ask: &Value) -> Value {
    let text = ask.to_string();
    // SAFETY: `text` is UTF-8 and outlives the call, which reads exactly
    // `text.len()` bytes from its start, as every core JSON function's
    // `# Safety` asks.
    let answer = unsafe { call(text.as_ptr(), text.len()) };
    if answer.is_null() {
        return Value::Null;
    }
    // SAFETY: A non-null answer is a NUL-terminated string the core made
    // with `CString::into_raw`; it stays valid until freed below.
    let read = serde_json::from_slice(unsafe { CStr::from_ptr(answer) }.to_bytes());
    // SAFETY: `answer` came from the core and is freed once, here.
    unsafe { lumtub_string_free(answer) };
    read.unwrap_or(Value::Null)
}

/// Whether the store was opened, so it is read from disk once.
static OPENED: Mutex<bool> = Mutex::new(false);

pub(crate) fn open() -> Value {
    let mut opened = OPENED.lock().expect("lock poisoned by a panic");
    if *opened {
        return core(wander_store::lumtub_wander_view, &Value::Null);
    }
    let Some(root) = crate::ytdlp::app_root() else {
        return Value::Null;
    };
    let folder = root.join("data");
    let _ = std::fs::create_dir_all(&folder);
    let built_in: BTreeMap<&str, &str> = BUILT_IN.into_iter().collect();
    let view = core(
        wander_store::lumtub_wander_open,
        &json!({ "folder": folder.to_string_lossy(), "built_in": built_in }),
    );
    if let Some(e) = view["error"].as_str() {
        crate::app_warn!("Wander: the collections were not read: {e}");
    }
    for problem in strings(view.get("problems")) {
        crate::app_warn!("Wander: {problem}");
    }
    *opened = view.get("error").is_none() && !view.is_null();
    view
}

pub(crate) fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The videos of the enabled collections the list filters hide.
pub(crate) fn hidden() -> Vec<String> {
    let answer = core(wander_store::lumtub_wander_videos, &Value::Null);
    let Some(videos) = answer.get("videos").and_then(Value::as_array) else {
        return Vec::new();
    };
    videos
        .iter()
        .map(summary)
        .filter(|video| !video.id.is_empty() && !crate::filters::keep(video))
        .map(|video| video.id)
        .collect()
}

/// A collection entry as a list's video, for the list filters.
pub(crate) fn summary(entry: &Value) -> VideoSummary {
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    VideoSummary {
        age: None,
        members: false,
        starts: None,
        published: None,
        id: text("video_id"),
        kind: "video".to_owned(),
        title: text("title"),
        channel: text("channel"),
        channel_id: text("channel_id"),
        seconds: None,
        views: None,
        live: entry.get("live").and_then(Value::as_bool).unwrap_or(false),
        length: String::new(),
        count: String::new(),
        thumbnail: String::new(),
    }
}

/// A choice from the page: none when empty, cut to [MAX_CHOICE].
pub(crate) fn choice(text: String) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(MAX_CHOICE).collect())
}

/// The choices of the page as the core reads them, with what the list
/// filters hide left out.
pub(crate) fn choices(
    way: &str,
    topic: String,
    language: String,
    source: String,
    today: &str,
) -> Value {
    json!({
        "way": way,
        "topic": choice(topic),
        "language": choice(language),
        "source": choice(source),
        "today": today,
        "exclude": hidden(),
    })
}

/// What the Wander page shows about the collections.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderView {
    /// The topics of the enabled collections, sorted.
    pub topics: Vec<String>,
    /// The primary languages of the enabled collections, sorted.
    pub languages: Vec<String>,
    /// The collections turned on, built-in ones first.
    pub sources: Vec<WanderSource>,
    /// Why a collection was not read; empty when all were.
    pub problems: Vec<String>,
}

/// A collection turned on.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderSource {
    pub id: String,
    pub title: String,
}

/// A session opened: its id and how many videos its pool has; 0 and the
/// reason when none could be opened.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderStart {
    pub session: f64,
    pub videos: f64,
    pub error: String,
}

/// One curator's word on a video, for the line saying where it came from.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderReference {
    pub source_title: String,
    pub author: String,
    /// Built into Lumtub and reviewed in its repository.
    pub official: bool,
    /// Found by Lumtub's own search, not chosen by a person.
    pub found: bool,
}

/// How many references a pick lists; the rest are counted.
const LISTED_REFERENCES: usize = 3;

/// A video picked, with the first curator's word on it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderPick {
    /// `candidate`, or `exhausted` when every video has come once.
    pub kind: String,
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: String,
    pub note: String,
    /// The collection it came from, and who put it together.
    pub source_title: String,
    pub author: String,
    /// Built into Lumtub and reviewed in its repository.
    pub official: bool,
    /// `YYYY-MM-DD`; empty when not known.
    pub published: String,
    pub live: bool,
    pub languages: Vec<String>,
    /// The curator's topic slugs.
    pub topics: Vec<String>,
    pub thumbnail: String,
    /// Videos not yet picked in the session.
    pub left: f64,
    /// The first three collections that chose it.
    pub references: Vec<WanderReference>,
    /// How many more collections chose it too.
    pub more: f64,
}

fn view(answer: &Value) -> WanderView {
    let sources = ["built_in", "sources"]
        .into_iter()
        .filter_map(|key| answer.get(key).and_then(Value::as_array))
        .flatten()
        .filter(|s| s.get("enabled").and_then(Value::as_bool).unwrap_or(false))
        // What Wander found itself is no collection to choose.
        .filter(|s| s.get("id").and_then(Value::as_str) != Some("found"))
        .filter_map(|s| {
            let id = s.get("id")?.as_str()?.to_owned();
            let title = s
                .pointer("/collection/title")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned();
            Some(WanderSource { id, title })
        })
        .collect();
    WanderView {
        topics: strings(answer.get("topics")),
        languages: strings(answer.get("languages")),
        sources,
        problems: strings(answer.get("problems")),
    }
}

/// The pick in core answer [answer], a `Candidate` or a `Next`.
fn pick(answer: &Value) -> WanderPick {
    let left = answer.get("left").and_then(Value::as_f64).unwrap_or(0.0);
    let Some(first) = answer.pointer("/references/0") else {
        return WanderPick {
            kind: "exhausted".into(),
            left,
            ..WanderPick::default()
        };
    };
    let text = |pointer: &str| {
        first
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let listed = answer
        .get("references")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let id = answer
        .get("video_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let note = answer
        .get("references")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.pointer("/entry/note").and_then(Value::as_str))
        .find(|n| !n.trim().is_empty())
        .unwrap_or_default()
        .to_owned();
    WanderPick {
        kind: "candidate".into(),
        thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
        id,
        title: text("/entry/title"),
        channel: text("/entry/channel"),
        channel_id: text("/entry/channel_id"),
        note,
        source_title: text("/source_title"),
        author: text("/author"),
        official: first
            .get("official")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        published: text("/entry/published_at").chars().take(10).collect(),
        live: first
            .pointer("/entry/live")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        languages: strings(first.pointer("/entry/languages")),
        topics: strings(first.pointer("/entry/topics")),
        left,
        references: listed
            .iter()
            .take(LISTED_REFERENCES)
            .map(|r| WanderReference {
                source_title: r["source_title"].as_str().unwrap_or_default().to_owned(),
                author: r["author"].as_str().unwrap_or_default().to_owned(),
                official: r["official"].as_bool().unwrap_or(false),
                found: r["source"].as_str() == Some("found"),
            })
            .collect(),
        more: listed.len().saturating_sub(LISTED_REFERENCES) as f64,
    }
}

/// The most hidden picks passed over in a row.
const PASSES: usize = 50;

/// Whether [picked] must not be shown: the block rules and filters as they
/// are now, then its AI label, asked for when not known.
async fn passed_over(picked: &WanderPick) -> bool {
    let video = VideoSummary {
        id: picked.id.clone(),
        title: picked.title.clone(),
        channel: picked.channel.clone(),
        channel_id: picked.channel_id.clone(),
        live: picked.live,
        ..summary(&Value::Null)
    };
    !crate::filters::keep(&video) || crate::ai_filter::hides_once_asked(&video).await
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    lumtub_net::http::runtime().spawn_blocking(work).await.ok()
}

/// Wander's collections and sessions.
#[module]
pub struct Wander;

#[module]
impl Wander {
    /// Opens the collections, read from disk the first time.
    pub async fn open() -> WanderView {
        blocking(|| view(&open())).await.unwrap_or_default()
    }

    /// Opens a session of [way] narrowed to [topic], [language] and
    /// [source] (empty for any), [today] being the user's local date
    /// `YYYY-MM-DD`.
    pub async fn begin(
        way: String,
        topic: String,
        language: String,
        source: String,
        today: String,
    ) -> WanderStart {
        if !WAYS.contains(&way.as_str()) {
            return WanderStart {
                error: format!("there is no way called {way}"),
                ..WanderStart::default()
            };
        }
        let work = move || {
            if open().is_null() {
                return WanderStart {
                    error: "Wander is not open".into(),
                    ..WanderStart::default()
                };
            }
            let choices = choices(&way, topic, language, source, &today);
            let answer = core(
                wander_store::lumtub_wander_begin,
                &json!({ "choices": choices }),
            );
            WanderStart {
                session: answer.get("session").and_then(Value::as_f64).unwrap_or(0.0),
                videos: answer.get("videos").and_then(Value::as_f64).unwrap_or(0.0),
                error: answer
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            }
        };
        blocking(work).await.unwrap_or_default()
    }

    /// The next pick of [session], marked shown. One the block rules or the
    /// AI filter hide by now leaves the wander and the next is taken; the
    /// kind is `empty` when [PASSES] in a row were hidden.
    pub async fn next(session: f64) -> Result<WanderPick, String> {
        crate::youtube::on_core(async move {
            let session = session as u64;
            for _ in 0..PASSES {
                let answer = core(wander::lumtub_wander_next, &json!({ "session": session }));
                let picked = pick(&answer);
                if picked.kind != "candidate" {
                    return Ok(picked);
                }
                if passed_over(&picked).await {
                    core(
                        wander::lumtub_wander_drop,
                        &json!({ "session": session, "video_id": picked.id }),
                    );
                    continue;
                }
                core(
                    wander_store::lumtub_wander_shown,
                    &json!({ "video_id": picked.id }),
                );
                return Ok(picked);
            }
            Ok(WanderPick {
                kind: "empty".into(),
                ..WanderPick::default()
            })
        })
        .await
    }

    /// The collections, for the collections page.
    pub async fn collections() -> Result<WanderCollections, String> {
        wander_pages::list().await
    }

    /// Fetches the collection at [url] to look at before it is added.
    pub async fn look(url: String) -> WanderPreview {
        wander_pages::look(url).await
    }

    /// Checks [text], a collection's file named [origin], to look at before
    /// it is added.
    pub async fn check(text: String, origin: String) -> WanderPreview {
        wander_pages::check(text, origin).await
    }

    /// Adds [preview], a collection looked at; an address already
    /// subscribed is updated instead.
    pub async fn add(
        text: String,
        url: String,
        origin: String,
        etag: String,
        last_modified: String,
    ) -> Result<WanderCollections, String> {
        wander_pages::add(WanderPreview {
            text,
            url,
            origin,
            etag,
            last_modified,
            ..WanderPreview::default()
        })
        .await
    }

    /// Removes the collection [id] the user added.
    pub async fn remove(id: String) -> Result<WanderCollections, String> {
        wander_pages::change(wander_store::lumtub_wander_remove, json!({ "id": id })).await
    }

    /// Turns the collection [id], built-in or added, on or off.
    pub async fn enable(id: String, enabled: bool) -> Result<WanderCollections, String> {
        wander_pages::change(
            wander_store::lumtub_wander_enable,
            json!({ "id": id, "enabled": enabled }),
        )
        .await
    }

    /// Asks the servers of the collections [ids] once for newer versions; a
    /// failed update keeps the last good one.
    pub async fn refresh(ids: Vec<String>) -> Result<WanderRefreshed, String> {
        wander_pages::refresh(ids).await
    }

    /// Reads the public feeds of the channels the collections follow, when
    /// they are due; how many were read.
    pub async fn follow() -> f64 {
        wander_pages::follow().await
    }

    /// Writes [videos], a JSON list of `{id, title, channel, channelId}`, as
    /// a collection to share into the download folder; its path. [today] is
    /// `YYYYMMDD`.
    pub async fn export(
        title: String,
        author: String,
        description: String,
        videos: String,
        today: String,
    ) -> Result<String, String> {
        wander_pages::export(title, author, description, videos, today).await
    }

    /// What the pool under the choices of the Wander page holds, and the
    /// chance of each group at the next pick.
    pub async fn pool(
        way: String,
        topic: String,
        language: String,
        source: String,
        today: String,
    ) -> Result<WanderPool, String> {
        wander_pages::spread(way, topic, language, source, today).await
    }

    /// The rule picks follow, how likely each popularity is and whether
    /// only videos from before generative AI come.
    pub async fn rule() -> WanderRule {
        wander_pages::rule_now().await
    }

    /// Keeps [rule] as the one picks follow; what the page picked ends.
    pub async fn set_rule(rule: WanderRule) {
        wander_pages::set_rule(rule).await;
    }

    /// Lets every video come again, also those shown lately.
    pub async fn forget_shown() {
        wander_pages::forget_shown().await;
    }

    /// The postcard in [link], a whole link or the part after `#`, or why
    /// it does not read.
    pub async fn postcard(link: String) -> Result<WanderCard, String> {
        blocking(move || wander_pages::read_card(link))
            .await
            .unwrap_or_else(|| Err("The postcard does not read.".to_owned()))
    }

    /// A postcard link for video [id] titled [title], from the moment [at]
    /// as the user wrote it (`1:23`; empty for the start), with [message]
    /// and an optional signature [from]; or why it could not be made. Nothing
    /// is sent anywhere: the words are in the link.
    pub fn make_postcard(
        id: String,
        title: String,
        at: String,
        message: String,
        from: String,
    ) -> Result<String, String> {
        wander_pages::make_card(&id, &title, &at, &message, &from)
    }

    /// A moment of [seconds] as `m:ss` or `h:mm:ss`.
    pub fn moment(seconds: f64) -> String {
        wander_pages::moment(seconds)
    }

    /// Ends [session].
    pub fn close(session: f64) {
        core(
            wander::lumtub_wander_close,
            &json!({ "session": session as u64 }),
        );
    }

    /// The pick of the day of [kind] on [today]: the same for everyone.
    pub async fn today(kind: String, today: String) -> Option<WanderPick> {
        if !TODAY_KINDS.contains(&kind.as_str()) {
            return None;
        }
        crate::youtube::on_core(async move {
            let mut exclude = blocking(|| (!open().is_null()).then(hidden))
                .await
                .flatten()
                .ok_or_else(|| "Wander is not open".to_owned())?;
            for _ in 0..PASSES {
                let answer = core(
                    wander_store::lumtub_wander_today,
                    &json!({ "kind": kind, "today": today, "exclude": exclude }),
                );
                if answer.get("references").is_none() {
                    break;
                }
                let picked = pick(&answer);
                if !passed_over(&picked).await {
                    return Ok(Some(picked));
                }
                exclude.push(picked.id);
            }
            Ok(None)
        })
        .await
        .ok()
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_collections_parse() {
        for (id, text) in BUILT_IN {
            assert!(wander::parse(text.as_bytes()).is_ok(), "{id}");
        }
    }

    #[test]
    fn a_candidate_reads_its_first_curator() {
        let answer = json!({
            "kind": "candidate",
            "video_id": "dQw4w9WgXcQ",
            "references": [
                {"source": "poems", "source_title": "Poems", "author": "Lumtub", "official": true,
                 "entry": {"video_id": "dQw4w9WgXcQ", "title": "A poem", "note": "",
                           "languages": ["en"], "topics": [], "regions": [],
                           "published_at": "2020-01-02T00:00:00Z", "live": false,
                           "channel": "Reader", "channel_id": "UCx"}},
                {"source": "mine", "source_title": "Mine", "author": "Me", "official": false,
                 "entry": {"video_id": "dQw4w9WgXcQ", "title": "", "note": "Read slowly",
                           "languages": [], "topics": [], "regions": [], "live": false,
                           "channel": "", "channel_id": ""}}
            ],
            "left": 3,
        });
        let picked = pick(&answer);
        assert_eq!(picked.kind, "candidate");
        assert_eq!(picked.title, "A poem");
        assert_eq!(picked.source_title, "Poems");
        assert!(picked.official);
        assert_eq!(picked.note, "Read slowly");
        assert_eq!(picked.published, "2020-01-02");
        assert_eq!(picked.left, 3.0);
    }

    #[test]
    fn an_exhausted_session_says_so() {
        let picked = pick(&json!({ "kind": "exhausted", "left": 0 }));
        assert_eq!(picked.kind, "exhausted");
    }

    #[test]
    fn a_session_picks_from_the_built_in_collections() {
        let folder = std::env::temp_dir().join(format!("lumtub-wander-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let built_in: BTreeMap<&str, &str> = BUILT_IN.into_iter().collect();
        let opened = core(
            wander_store::lumtub_wander_open,
            &json!({ "folder": folder.to_string_lossy(), "built_in": built_in }),
        );
        assert!(!opened["topics"].as_array().unwrap().is_empty());
        let begun = core(
            wander_store::lumtub_wander_begin,
            &json!({ "choices": { "way": "surprise", "today": "2026-12-15" } }),
        );
        let session = begun["session"].as_u64().unwrap();
        assert!(begun["videos"].as_u64().unwrap() > 0);
        let picked = pick(&core(
            wander::lumtub_wander_next,
            &json!({ "session": session }),
        ));
        assert_eq!(picked.kind, "candidate");
        assert_eq!(picked.id.len(), 11);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
