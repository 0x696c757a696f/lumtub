//! Hides AI-made videos from lists (lib/ai_filter.dart). YouTube's
//! listings do not say which videos it labels as made with AI; each
//! video's `/next` answer does (`innertube::ai_label` in the core), so
//! videos are asked about once as they show and the answers are kept in
//! the cache folder, in the same file the Flutter app keeps them. The AI
//! channel lists of KillSlop (https://killslop.app, CC BY-SA 4.0) and
//! AiSList (CC BY-NC 4.0, as channel ids from
//! https://github.com/theSiegs/aislist-channel-ids) are downloaded once
//! a day when asked for and never shipped with Lumtub. Followed channels
//! are the viewer's own choice and never hidden.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use lumtub_extractor::innertube;
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::search::VideoSummary;
use crate::youtube::{innertube as ask_innertube, on_core, web_headers};

/// Where each AI channel list comes from, by the name it is kept under.
const LISTS: [(&str, &str); 3] = [
    (
        "killslop",
        "https://api.killslop.app/api/v1/export/youtube-channels.json",
    ),
    (
        "aislist",
        "https://raw.githubusercontent.com/theSiegs/aislist-channel-ids/main/lists/aislist_blocklist_ids.txt",
    ),
    (
        "aislist-warn",
        "https://raw.githubusercontent.com/theSiegs/aislist-channel-ids/main/lists/aislist_warnlist_ids.txt",
    ),
];
/// The fields of `/next` that tell the label.
const FIELDS: &str =
    "contents.twoColumnWatchNextResults.results.results.contents.videoPrimaryInfoRenderer.badges";
/// How many videos are asked about at once.
const AT_ONCE: usize = 4;
/// The most labels kept, the oldest dropped first.
const KEEP: usize = 20_000;
/// The most videos asked about in one call.
const MAX_ASKED: usize = 200;
/// How old the kept channel lists may grow before they are downloaded again.
const LISTS_FOR: Duration = Duration::from_secs(24 * 60 * 60);

const OFF: u8 = 0;
const LABELED: u8 = 1;
const LABELED_AND_LIST: u8 = 2;

static MODE: AtomicU8 = AtomicU8::new(OFF);
/// Whether a masked answer still tells the label; when one never does,
/// YouTube's answer shape moved and whole answers are asked for.
static MASK_WORKS: AtomicBool = AtomicBool::new(true);
static FOLLOWED: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);

#[derive(Default)]
struct Known {
    loaded: bool,
    labels: HashMap<String, bool>,
    order: VecDeque<String>,
    /// Channel ids and lower-case names or @handles of every list.
    channels: HashSet<String>,
    listed: Map<String, Value>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn cache_file(name: &str) -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("cache").join(name))
}

pub(crate) fn read_json(name: &str) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(cache_file(name)?).ok()?).ok()
}

pub(crate) fn write_json(name: &str, data: Value) {
    let Some(file) = cache_file(name) else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let next = file.with_extension("tmp");
    let written = std::fs::write(&next, data.to_string());
    if let Err(e) = written.and_then(|()| std::fs::rename(&next, &file)) {
        crate::app_warn!("could not save {name}: {e}");
    }
}

/// Runs [save] off the async threads [wait] from now, unless one is
/// [pending] already, so that what is learned meanwhile goes with it.
pub(crate) fn save_after(pending: &'static AtomicBool, wait: Duration, save: fn()) {
    if pending.swap(true, Ordering::SeqCst) {
        return;
    }
    http::runtime().spawn(async move {
        tokio::time::sleep(wait).await;
        pending.store(false, Ordering::SeqCst);
        let _ = tokio::task::spawn_blocking(save).await;
    });
}

/// How long new labels wait to be saved together.
const SAVE_WAIT: Duration = Duration::from_secs(10);
static SAVING: AtomicBool = AtomicBool::new(false);

fn save_labels_soon() {
    save_after(&SAVING, SAVE_WAIT, save_labels);
}

fn set_listed(known: &mut Known, listed: Map<String, Value>) {
    known.channels = listed
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    known.listed = listed;
}

fn with<T>(f: impl FnOnce(&mut Known) -> T) -> T {
    let mut known = KNOWN.lock().expect("lock poisoned by a panic");
    if !known.loaded {
        known.loaded = true;
        if let Some(Value::Object(labels)) = read_json("ai_labels.json") {
            for (id, ai) in labels {
                known.order.push_back(id.clone());
                known.labels.insert(id, ai == Value::Bool(true));
            }
        }
        // The first Flutter builds kept KillSlop's list alone, as an array.
        let listed = match read_json("ai_channels.json") {
            Some(Value::Object(listed)) => listed,
            Some(list @ Value::Array(_)) => Map::from_iter([("killslop".to_owned(), list)]),
            _ => Map::new(),
        };
        set_listed(&mut known, listed);
    }
    f(&mut known)
}

/// Whether [video] is hidden now: labeled as AI, or with lists on, by a
/// listed channel. Never one of a followed channel.
pub(crate) fn hides(video: &VideoSummary) -> bool {
    let mode = MODE.load(Ordering::Relaxed);
    if mode == OFF
        || FOLLOWED
            .read()
            .expect("lock poisoned by a panic")
            .contains(&video.channel_id)
    {
        return false;
    }
    with(|k| {
        k.labels.get(&video.id) == Some(&true)
            || (mode == LABELED_AND_LIST
                && ((!video.channel_id.is_empty() && k.channels.contains(&video.channel_id))
                    || k.channels.contains(&video.channel.to_lowercase())))
    })
}

/// How long a pick waits for a video's label.
const ASK_WAIT: Duration = Duration::from_secs(5);

/// The label of video [id], asked of YouTube; None when it cannot tell.
async fn ask(id: &str) -> Option<bool> {
    let body = crate::details::request(id, "en");
    let masked = MASK_WORKS.load(Ordering::Relaxed);
    let mut headers = web_headers();
    if masked {
        headers.push(("X-Goog-FieldMask".to_owned(), FIELDS.to_owned()));
    }
    let answer = ask_innertube("next", &headers, &body).await.ok()?;
    if let Some(ai) = innertube::ai_label(&answer) {
        return Some(ai);
    }
    if !masked {
        return None;
    }
    let whole = ask_innertube("next", &web_headers(), &body).await.ok()?;
    let ai = innertube::ai_label(&whole)?;
    MASK_WORKS.store(false, Ordering::Relaxed);
    crate::app_warn!("the /next field mask left out the AI label; asking for whole answers");
    Some(ai)
}

fn remember(id: String, ai: bool) {
    with(|k| {
        if k.labels.insert(id.clone(), ai).is_none() {
            k.order.push_back(id);
        }
        while k.order.len() > KEEP {
            if let Some(old) = k.order.pop_front() {
                k.labels.remove(&old);
            }
        }
    });
}

fn save_labels() {
    let data: Map<String, Value> = with(|k| {
        k.order
            .iter()
            .filter_map(|id| Some((id.clone(), Value::Bool(*k.labels.get(id)?))))
            .collect()
    });
    write_json("ai_labels.json", Value::Object(data));
}

/// Downloads the AI channel lists when the copies kept are a day old. A
/// list that cannot be downloaded keeps its last copy.
async fn refresh_lists() {
    let fresh = cache_file("ai_channels.json")
        .and_then(|f| std::fs::metadata(f).ok()?.modified().ok())
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < LISTS_FOR);
    let mut listed = with(|k| k.listed.clone());
    if fresh && !listed.is_empty() {
        return;
    }
    let mut changed = false;
    for (name, url) in LISTS {
        let got = async {
            let response = http::client().get(url).send().await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            http::read_capped(response).await
        };
        let Ok(Some(body)) = tokio::time::timeout(Duration::from_secs(30), got).await else {
            crate::app_warn!("could not download the AI channel list {name}");
            continue;
        };
        let text = String::from_utf8_lossy(&body);
        let channels = match serde_json::from_str::<Value>(&text) {
            Ok(data) => innertube::ai_channels(&data),
            Err(_) => innertube::listed_channel_ids(&text),
        };
        if channels.is_empty() {
            crate::app_warn!("the AI channel list {name} is empty");
            continue;
        }
        crate::app_debug!("AI channel list {name}: {} channels", channels.len());
        listed.insert(name.to_owned(), channels.into());
        changed = true;
    }
    if changed {
        write_json("ai_channels.json", Value::Object(listed.clone()));
        with(|k| set_listed(k, listed));
    }
}

/// Whether [video] is hidden once its label is known, asking YouTube first
/// when it is not (`AiFilter.hidesOnceAsked`); followed channels are not.
pub(crate) async fn hides_once_asked(video: &VideoSummary) -> bool {
    if MODE.load(Ordering::Relaxed) == OFF
        || FOLLOWED
            .read()
            .expect("lock poisoned by a panic")
            .contains(&video.channel_id)
    {
        return false;
    }
    // A slow network holds no list back: the video shows.
    if !with(|k| k.labels.contains_key(&video.id))
        && let Ok(Some(ai)) = tokio::time::timeout(ASK_WAIT, ask(&video.id)).await
    {
        remember(video.id.clone(), ai);
        save_labels_soon();
    }
    hides(video)
}

/// The AI filter.
#[module]
pub struct AiFilter;

#[module]
impl AiFilter {
    /// Uses [mode] (`off`, `labeled` or `labeledAndList`) from the next
    /// list on, leaving the videos of [followed] channel ids alone; with
    /// lists on, downloads them when a day old.
    pub fn set(mode: String, followed: Vec<String>) {
        let mode = match mode.as_str() {
            "labeled" => LABELED,
            "labeledAndList" => LABELED_AND_LIST,
            _ => OFF,
        };
        MODE.store(mode, Ordering::Relaxed);
        *FOLLOWED.write().expect("lock poisoned by a panic") = followed.into_iter().collect();
        if mode == LABELED_AND_LIST {
            http::runtime().spawn(refresh_lists());
        }
    }

    /// Asks YouTube about the labels of [ids] not asked about yet, a few at
    /// a time, and gives those of [ids] hidden now.
    pub async fn check(ids: Vec<String>) -> Result<Vec<String>, String> {
        on_core(async move {
            if MODE.load(Ordering::Relaxed) == OFF {
                return Ok(Vec::new());
            }
            let unknown: Vec<String> = with(|k| {
                ids.iter()
                    .filter(|id| !k.labels.contains_key(*id))
                    .take(MAX_ASKED)
                    .cloned()
                    .collect()
            });
            let mut running = tokio::task::JoinSet::new();
            let mut waiting = unknown.into_iter();
            let mut learned = false;
            loop {
                while running.len() < AT_ONCE {
                    let Some(id) = waiting.next() else { break };
                    running.spawn(async move {
                        let ai = ask(&id).await;
                        (id, ai)
                    });
                }
                let Some(joined) = running.join_next().await else {
                    break;
                };
                if let Ok((id, Some(ai))) = joined {
                    if ai {
                        crate::app_debug!("YouTube labels {id} as made with AI; hidden");
                    }
                    remember(id, ai);
                    learned = true;
                }
            }
            if learned {
                save_labels_soon();
            }
            Ok(with(|k| {
                ids.into_iter()
                    .filter(|id| k.labels.get(id) == Some(&true))
                    .collect()
            }))
        })
        .await
    }

    /// Those of [ids] whose label is not known, so they can be asked again.
    pub fn unanswered(ids: Vec<String>) -> Vec<String> {
        with(|k| {
            ids.into_iter()
                .filter(|id| !k.labels.contains_key(id))
                .collect()
        })
    }

    /// How many channels the downloaded lists hold.
    pub fn listed() -> f64 {
        with(|k| k.channels.len() as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(id: &str, channel: &str, channel_id: &str) -> VideoSummary {
        VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: id.into(),
            kind: "video".into(),
            title: String::new(),
            channel: channel.into(),
            channel_id: channel_id.into(),
            seconds: None,
            views: None,
            live: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    #[test]
    fn hides_labeled_videos_and_listed_channels_but_not_followed_ones() {
        with(|k| {
            k.labels.insert("aiaiaiaiaia".into(), true);
            set_listed(
                k,
                Map::from_iter([(
                    "killslop".to_owned(),
                    Value::from(vec!["UCslopslopslopslopslop00", "@slopfarm"]),
                )]),
            );
        });
        let labeled = video("aiaiaiaiaia", "Someone", "UCsomeone");
        let listed = video("bbbbbbbbbbb", "Farm", "UCslopslopslopslopslop00");
        let named = video("ccccccccccc", "@SlopFarm", "");
        AiFilter::set("off".into(), vec![]);
        assert!(!hides(&labeled));
        AiFilter::set("labeled".into(), vec![]);
        assert!(hides(&labeled) && !hides(&listed));
        MODE.store(LABELED_AND_LIST, Ordering::Relaxed);
        assert!(hides(&listed) && hides(&named));
        *FOLLOWED.write().unwrap() = HashSet::from(["UCslopslopslopslopslop00".to_owned()]);
        assert!(!hides(&listed));
        MODE.store(OFF, Ordering::Relaxed);
    }

    #[test]
    fn saves_asked_for_together_are_made_once() {
        static PENDING: AtomicBool = AtomicBool::new(false);
        static SAVED: AtomicU8 = AtomicU8::new(0);
        let save = || {
            SAVED.fetch_add(1, Ordering::SeqCst);
        };
        for _ in 0..3 {
            save_after(&PENDING, Duration::from_millis(20), save);
        }
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(SAVED.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_video_without_an_answer_is_told() {
        with(|k| k.labels.insert("knownknownk".into(), false));
        let ids = vec!["knownknownk".to_owned(), "unknownunkn".to_owned()];
        assert_eq!(AiFilter::unanswered(ids), ["unknownunkn"]);
    }
}
