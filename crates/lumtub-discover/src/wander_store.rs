//! What Wander keeps between runs, and the choices a pick is made under.
//!
//! `wander.json` in the data folder holds the collections the user added,
//! the updates of the built-in ones the user fetched, the built-in ones
//! turned off and the rule picks follow. The core owns the file: the app
//! asks for a change, the core checks it, writes the file atomically and
//! loads the collections again.
//!
//! `wander_shown.json` beside it holds the ids of the last [MAX_SHOWN]
//! videos Wander showed, only so the next wanders leave them out for a
//! while. It never weighs a pick and nothing else about what was watched
//! is kept.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::ffi::c_char;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::wander::{
    self, Collection, Filters, Followed, HeatWeights, Mode, Related, Source, SystemRandom,
};
use crate::wander_fetch::{self, Fetched};
use crate::wander_found::{FOUND, Found, FoundVideo};
use lumtub_extractor::feed::FeedVideo;
use lumtub_ffi::{give_json, text};
use lumtub_platform::atomic::write_atomic;

/// The collections built into Lumtub, under `wander/` in the repository.
pub const BUILT_IN: [&str; 8] = [
    "daily-life",
    "windows",
    "radio",
    "poems",
    "curiosities",
    "cinema",
    "archive",
    "bottles",
];
/// Where the built-in collections are published, to update them when the
/// user asks.
pub const BUILT_IN_BASE: &str =
    "https://raw.githubusercontent.com/0x696c757a696f/lumtub/main/wander/";
/// The most collections the user may add.
pub const MAX_SOURCES: usize = 32;
/// How long a followed channel's feed is trusted before it is read again.
const FOLLOW_EVERY: i64 = 12 * 60 * 60;
/// How long to wait before asking again a feed that did not answer.
const FOLLOW_RETRY: i64 = 60 * 60;
/// The most feeds read in one go, and at the same time.
const MAX_FOLLOWING: usize = 256;
const FOLLOWING_AT_ONCE: usize = 6;
/// The address of a channel's public feed of uploads.
const FEED: &str = "https://www.youtube.com/feeds/videos.xml?channel_id=";
/// How many of the videos shown last are left out of the next wanders.
pub const MAX_SHOWN: usize = 5000;
/// The largest `wander_shown.json` read: [MAX_SHOWN] ids with room.
const MAX_SHOWN_FILE: u64 = (MAX_SHOWN * 32 + 1024) as u64;

/// The largest `wander.json` read: every collection at its largest, with
/// room for JSON escaping.
const MAX_FILE: u64 = ((MAX_SOURCES + BUILT_IN.len()) * wander::MAX_BYTES * 2 + 64 * 1024) as u64;

/// A collection kept as text, with where it came from.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Kept {
    id: String,
    /// The collection as the core last accepted it.
    text: String,
    /// The address it is subscribed at; empty for one imported from a file.
    #[serde(default)]
    url: String,
    /// The file name it was imported from.
    #[serde(default)]
    origin: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    etag: String,
    #[serde(default)]
    last_modified: String,
    /// When its server was last asked (ISO 8601).
    #[serde(default)]
    checked: String,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct Saved {
    version: u32,
    sources: Vec<Kept>,
    official_updates: Vec<Kept>,
    disabled: BTreeSet<String>,
    mode: Mode,
    /// How likely picks come from the most watched, the little-known and
    /// the rest.
    heat: HeatWeights,
    /// Only videos published before [BEFORE_AI], save for 世界之窗.
    before_ai: bool,
    /// What each followed channel's feed last gave, by channel id.
    follows: BTreeMap<String, Follow>,
    /// What Wander's own searches found.
    found: Found,
}

/// A followed channel's videos, newest first, and when its feed was read.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct Follow {
    /// Seconds since 1970 of the last read, or of the next allowed one
    /// less [FOLLOW_EVERY] after a failure.
    checked: i64,
    videos: Vec<Followed>,
}

/// A collection as the pages show it, without its entries.
#[derive(Clone, Debug, Serialize)]
struct Summary {
    title: String,
    author: String,
    description: String,
    videos: usize,
    /// How many channels it follows.
    channels: usize,
    related: Vec<Related>,
}

impl Summary {
    fn of(collection: &Collection) -> Summary {
        Summary {
            title: collection.title.clone(),
            author: collection.author.clone(),
            description: collection.description.clone(),
            videos: collection.entries.len(),
            channels: collection.channels.len(),
            related: collection.related.clone(),
        }
    }
}

/// A collection the user added, as the pages show it.
#[derive(Debug, Serialize)]
struct SourceView {
    id: String,
    url: String,
    origin: String,
    enabled: bool,
    checked: String,
    /// None when its text no longer reads.
    collection: Option<Summary>,
}

/// A built-in collection, as the pages show it.
#[derive(Debug, Serialize)]
struct BuiltInView {
    id: String,
    enabled: bool,
    /// Whether a newer copy fetched from GitHub is in use.
    updated: bool,
    collection: Option<Summary>,
}

/// Everything the pages show about the collections.
#[derive(Debug, Serialize)]
struct View {
    sources: Vec<SourceView>,
    built_in: Vec<BuiltInView>,
    mode: Mode,
    heat: HeatWeights,
    max_weight: u32,
    before_ai: bool,
    problems: Vec<String>,
    /// The topics of the enabled collections, sorted.
    topics: Vec<String>,
    /// The primary languages of the enabled collections, sorted.
    languages: Vec<String>,
    max_sources: usize,
}

struct Store {
    file: PathBuf,
    /// The built-in collections as the app shipped them.
    shipped: BTreeMap<String, String>,
    saved: Saved,
    problems: Vec<String>,
    summaries: BTreeMap<String, Summary>,
    topics: Vec<String>,
    languages: Vec<String>,
    /// The channels the enabled collections follow.
    following: BTreeSet<String>,
    shown_file: PathBuf,
    /// The videos shown last, oldest first, at most [MAX_SHOWN].
    shown: VecDeque<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

/// Now, in seconds since 1970.
fn seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Now, as ISO 8601.
fn now() -> String {
    wander::format_time(seconds())
}

/// A fresh id for a collection the user adds.
fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| format!("no random numbers: {e}"))?;
    let mut id = String::from("user-");
    for byte in bytes {
        id.push_str(&format!("{byte:02x}"));
    }
    Ok(id)
}

impl Store {
    /// Reads `wander.json` in [folder]. A file that does not read is set
    /// aside, so the user's collections are not overwritten by an empty
    /// list, and Wander starts afresh.
    fn open(folder: &Path, shipped: BTreeMap<String, String>) -> Store {
        let file = folder.join("wander.json");
        let mut problems = Vec::new();
        let mut saved = match fs::metadata(&file) {
            Err(_) => Saved::default(),
            Ok(meta) if meta.len() > MAX_FILE => {
                problems.push(set_aside(&file, "it is too large"));
                Saved::default()
            }
            Ok(_) => match fs::read(&file)
                .map_err(|e| e.to_string())
                .and_then(|bytes| read_saved(&bytes))
            {
                Ok(saved) => saved,
                Err(e) => {
                    problems.push(set_aside(&file, &e));
                    Saved::default()
                }
            },
        };
        saved.found.renew();
        if saved.heat.checked().is_err() {
            saved.heat = HeatWeights::default();
        }
        let shown_file = folder.join("wander_shown.json");
        let mut store = Store {
            shown: read_shown(&shown_file),
            shown_file,
            file,
            shipped,
            saved,
            problems: Vec::new(),
            summaries: BTreeMap::new(),
            topics: Vec::new(),
            languages: Vec::new(),
            following: BTreeSet::new(),
        };
        store.load();
        problems.append(&mut store.problems);
        store.problems = problems;
        store
    }

    fn save(&self) -> Result<(), String> {
        let mut saved = serde_json::to_vec(&self.saved).map_err(|e| e.to_string())?;
        saved.push(b'\n');
        write_atomic(&self.file, &saved, None)
            .map_err(|e| format!("wander.json was not written: {e}"))
    }

    /// The text a built-in collection is read from: the update the user
    /// fetched when it still reads, else the one shipped.
    fn built_in_text(&self, id: &str) -> Option<(&str, bool)> {
        let update = self.saved.official_updates.iter().find(|k| k.id == id);
        if let Some(update) = update
            && wander::parse(update.text.as_bytes()).is_ok()
        {
            return Some((&update.text, true));
        }
        self.shipped.get(id).map(|t| (t.as_str(), false))
    }

    /// Hands every enabled collection to the sampler; open sessions end.
    /// Linear in the collections' size.
    fn load(&mut self) {
        let mut sources = Vec::new();
        let mut problems = Vec::new();
        let mut summaries = BTreeMap::new();
        let mut entries = 0usize;
        let followed: BTreeMap<String, Vec<Followed>> = self
            .saved
            .follows
            .iter()
            .map(|(id, f)| (id.clone(), f.videos.clone()))
            .collect();
        let mut all_channels = BTreeSet::new();
        let mut following = BTreeSet::new();
        let mut wanted: Vec<(String, bool, bool, String)> = Vec::new();
        for id in BUILT_IN {
            if let Some((text, _)) = self.built_in_text(id) {
                let enabled = !self.saved.disabled.contains(id);
                wanted.push((id.to_string(), true, enabled, text.to_string()));
            }
        }
        for kept in &self.saved.sources {
            wanted.push((kept.id.clone(), false, kept.enabled, kept.text.clone()));
        }
        // Found videos come last, so chosen ones are loaded first.
        wanted.push((
            FOUND.to_string(),
            false,
            !self.saved.disabled.contains(FOUND),
            String::new(),
        ));
        for (id, official, enabled, text) in wanted {
            let parsed = if id == FOUND && !official {
                Ok(self.saved.found.collection())
            } else {
                wander::parse(text.as_bytes())
            };
            let collection = match parsed {
                Ok(c) => c,
                Err(e) => {
                    problems.push(format!("{id}: {e}"));
                    continue;
                }
            };
            let ids = collection.channels.iter().map(|c| c.channel_id.clone());
            all_channels.extend(ids.clone());
            let own = collection.entries.len();
            let room = if enabled {
                wander::MAX_LOADED.saturating_sub(entries.saturating_add(own))
            } else {
                wander::MAX_LOADED
            };
            let collection = wander::with_followed(&collection, &followed, room);
            summaries.insert(id.clone(), Summary::of(&collection));
            if !enabled {
                continue;
            }
            following.extend(ids);
            if entries + own > wander::MAX_LOADED {
                problems.push(format!(
                    "{id}: more than {} videos are loaded",
                    wander::MAX_LOADED
                ));
                continue;
            }
            entries += collection.entries.len();
            sources.push(Source {
                id,
                official,
                collection,
            });
        }
        let mut topics = BTreeSet::new();
        let mut languages = BTreeSet::new();
        for source in &sources {
            for entry in &source.collection.entries {
                topics.extend(entry.topics.iter().cloned());
                for language in &entry.languages {
                    languages.insert(primary(language));
                }
            }
        }
        // A channel no collection follows any more is forgotten.
        self.saved.follows.retain(|id, _| all_channels.contains(id));
        self.following = following;
        self.topics = topics.into_iter().collect();
        self.languages = languages.into_iter().collect();
        self.summaries = summaries;
        self.problems = problems;
        wander::set_sources(sources);
    }

    fn view(&self) -> View {
        View {
            sources: self
                .saved
                .sources
                .iter()
                .map(|k| SourceView {
                    id: k.id.clone(),
                    url: k.url.clone(),
                    origin: k.origin.clone(),
                    enabled: k.enabled,
                    checked: k.checked.clone(),
                    collection: self.summaries.get(&k.id).cloned(),
                })
                .collect(),
            built_in: BUILT_IN
                .iter()
                .filter_map(|&id| {
                    let (_, updated) = self.built_in_text(id)?;
                    Some(BuiltInView {
                        id: id.to_string(),
                        enabled: !self.saved.disabled.contains(id),
                        updated,
                        collection: self.summaries.get(id).cloned(),
                    })
                })
                .chain(std::iter::once(BuiltInView {
                    id: FOUND.to_string(),
                    enabled: !self.saved.disabled.contains(FOUND),
                    updated: false,
                    collection: self.summaries.get(FOUND).cloned(),
                }))
                .collect(),
            mode: self.saved.mode.clone(),
            heat: self.saved.heat,
            max_weight: wander::MAX_WEIGHT,
            before_ai: self.saved.before_ai,
            problems: self.problems.clone(),
            topics: self.topics.clone(),
            languages: self.languages.clone(),
            max_sources: MAX_SOURCES,
        }
    }

    /// Adds a collection the user looked at first; one already subscribed
    /// at the same address is updated instead.
    fn add(&mut self, asked: Added) -> Result<(), String> {
        wander::parse(asked.text.as_bytes()).map_err(|e| e.to_string())?;
        if !asked.url.is_empty() {
            wander::check_url(&asked.url).map_err(|e| e.to_string())?;
        }
        let same = self
            .saved
            .sources
            .iter_mut()
            .find(|k| !asked.url.is_empty() && k.url == asked.url);
        if let Some(kept) = same {
            kept.text = asked.text;
            kept.etag = asked.etag;
            kept.last_modified = asked.last_modified;
            kept.checked = now();
        } else {
            if self.saved.sources.len() >= MAX_SOURCES {
                return Err(format!(
                    "You can add up to {MAX_SOURCES} collections; remove one first."
                ));
            }
            self.saved.sources.push(Kept {
                id: new_id()?,
                text: asked.text,
                url: asked.url,
                origin: plain_name(&asked.origin),
                enabled: true,
                etag: asked.etag,
                last_modified: asked.last_modified,
                checked: now(),
            });
        }
        self.changed()
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        self.saved.sources.retain(|k| k.id != id);
        self.changed()
    }

    fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        if BUILT_IN.contains(&id) || id == FOUND {
            if enabled {
                self.saved.disabled.remove(id);
            } else {
                self.saved.disabled.insert(id.to_string());
            }
        } else if let Some(kept) = self.saved.sources.iter_mut().find(|k| k.id == id) {
            kept.enabled = enabled;
        } else {
            return Err("there is no such collection".into());
        }
        self.changed()
    }

    fn set_mode(&mut self, mode: Mode) -> Result<(), String> {
        self.saved.mode = mode;
        self.save()
    }

    fn set_picking(&mut self, heat: HeatWeights, before_ai: bool) -> Result<(), String> {
        self.saved.heat = heat.checked().map_err(|e| e.to_string())?;
        self.saved.before_ai = before_ai;
        self.save()
    }

    /// Notes that [video_id] was shown, so the next wanders leave it out
    /// for a while; the oldest of more than [MAX_SHOWN] is forgotten.
    fn note_shown(&mut self, video_id: &str) -> Result<(), String> {
        if !wander::is_video_id(video_id) {
            return Err("that is not a video id".into());
        }
        self.shown.retain(|id| id != video_id);
        self.shown.push_back(video_id.to_string());
        while self.shown.len() > MAX_SHOWN {
            self.shown.pop_front();
        }
        let mut bytes = serde_json::to_vec(&self.shown).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        write_atomic(&self.shown_file, &bytes, None)
            .map_err(|e| format!("wander_shown.json was not written: {e}"))
    }

    /// Forgets every video shown.
    fn forget_shown(&mut self) -> Result<(), String> {
        self.shown.clear();
        match fs::remove_file(&self.shown_file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("wander_shown.json was not removed: {e}")),
        }
    }

    /// Takes in what a server answered for [id]: a new version, or none.
    /// Kept collections are only replaced by text that reads (W-N02).
    fn take_fetched(&mut self, id: &str, url: &str, fetched: Fetched) -> Result<(), String> {
        let built_in = BUILT_IN.contains(&id);
        let list = if built_in {
            &mut self.saved.official_updates
        } else {
            &mut self.saved.sources
        };
        let at = list.iter().position(|k| k.id == id);
        match (fetched, at) {
            (Fetched::NotModified, Some(at)) => list[at].checked = now(),
            (Fetched::NotModified, None) => {}
            (
                Fetched::Ok {
                    text,
                    etag,
                    last_modified,
                    ..
                },
                at,
            ) => {
                wander::parse(text.as_bytes()).map_err(|e| e.to_string())?;
                let kept = Kept {
                    id: id.to_string(),
                    text,
                    url: url.to_string(),
                    origin: String::new(),
                    enabled: true,
                    etag,
                    last_modified,
                    checked: now(),
                };
                match at {
                    Some(at) => {
                        let old = &mut list[at];
                        old.text = kept.text;
                        old.etag = kept.etag;
                        old.last_modified = kept.last_modified;
                        old.checked = kept.checked;
                    }
                    None if built_in => list.push(kept),
                    None => return Err("there is no such collection".into()),
                }
            }
        }
        self.changed()
    }

    /// The followed channels whose feed is due to be read at [now].
    fn due(&self, now: i64) -> Vec<String> {
        self.following
            .iter()
            .filter(|id| {
                self.saved
                    .follows
                    .get(*id)
                    .is_none_or(|f| now.saturating_sub(f.checked) >= FOLLOW_EVERY)
            })
            .take(MAX_FOLLOWING)
            .cloned()
            .collect()
    }

    /// Takes in what [channel]'s feed gave at [now]: its newest videos
    /// first, then those kept from before, at most [wander::MAX_FOLLOWED].
    /// Shorts are left out. A feed that did not answer is asked again
    /// after [FOLLOW_RETRY], keeping what was read before.
    fn take_feed(&mut self, channel: &str, read: Option<Vec<FeedVideo>>, now: i64) {
        if !self.following.contains(channel) {
            return;
        }
        let follow = self.saved.follows.entry(channel.to_string()).or_default();
        let Some(videos) = read else {
            follow.checked = now.saturating_sub(FOLLOW_EVERY - FOLLOW_RETRY);
            return;
        };
        let mut seen = BTreeSet::new();
        let mut merged = Vec::new();
        for video in videos {
            if video.short || !wander::is_video_id(&video.id) || !seen.insert(video.id.clone()) {
                continue;
            }
            let title = plain_title(&video.title);
            if title.is_empty() {
                continue;
            }
            merged.push(Followed {
                video_id: video.id,
                title,
                published_at: video
                    .published
                    .as_deref()
                    .and_then(wander::parse_time)
                    .map(wander::format_time),
            });
        }
        for old in std::mem::take(&mut follow.videos) {
            if seen.insert(old.video_id.clone()) {
                merged.push(old);
            }
        }
        merged.truncate(wander::MAX_FOLLOWED);
        follow.videos = merged;
        follow.checked = now;
    }

    fn changed(&mut self) -> Result<(), String> {
        self.load();
        self.save()
    }

    /// The address and validators to ask [id]'s server with.
    fn asking(&self, id: &str) -> Option<(String, String, String)> {
        if BUILT_IN.contains(&id) {
            let kept = self.saved.official_updates.iter().find(|k| k.id == id);
            return Some((
                format!("{BUILT_IN_BASE}{id}.json"),
                kept.map(|k| k.etag.clone()).unwrap_or_default(),
                kept.map(|k| k.last_modified.clone()).unwrap_or_default(),
            ));
        }
        let kept = self.saved.sources.iter().find(|k| k.id == id)?;
        (!kept.url.is_empty()).then(|| {
            (
                kept.url.clone(),
                kept.etag.clone(),
                kept.last_modified.clone(),
            )
        })
    }
}

/// Reads `wander_shown.json`: at most [MAX_SHOWN_FILE] bytes, keeping only
/// valid ids, the last [MAX_SHOWN]. A file that does not read counts as
/// none shown.
fn read_shown(file: &Path) -> VecDeque<String> {
    let fits = fs::metadata(file).is_ok_and(|m| m.len() <= MAX_SHOWN_FILE);
    if !fits {
        return VecDeque::new();
    }
    let ids: Vec<String> = fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let skip = ids.len().saturating_sub(MAX_SHOWN);
    ids.into_iter()
        .skip(skip)
        .filter(|id| wander::is_video_id(id))
        .collect()
}

/// Reads a `wander.json`: at most [MAX_FILE] bytes and nested at most
/// [wander::MAX_DEPTH] deep; the collections in it are checked when they
/// are loaded. Linear.
fn read_saved(bytes: &[u8]) -> Result<Saved, String> {
    if bytes.len() as u64 > MAX_FILE {
        return Err("it is too large".into());
    }
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for &byte in bytes {
        if quoted {
            match (escaped, byte) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => quoted = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > wander::MAX_DEPTH {
                    return Err("it is nested too deep".into());
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

/// Whether [bytes] read as a `wander.json`, for the fuzzer.
pub fn reads_as_saved(bytes: &[u8]) -> bool {
    read_saved(bytes).is_ok()
}

/// Renames a `wander.json` that does not read beside itself; answers the
/// problem to show.
fn set_aside(file: &Path, why: &str) -> String {
    let mut aside = file.as_os_str().to_owned();
    aside.push(format!(".broken-{}", now().replace(':', "")));
    let moved = fs::rename(file, PathBuf::from(aside)).is_ok();
    format!(
        "wander.json did not read ({why}){}",
        if moved { "; it was set aside" } else { "" }
    )
}

/// [title] as one line of plain text of at most [wander::MAX_NAME]
/// characters.
fn plain_title(title: &str) -> String {
    title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .take(wander::MAX_NAME)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Reads [channel]'s public feed. None when it did not answer or does not
/// read.
async fn read_feed(channel: String) -> (String, Option<Vec<FeedVideo>>) {
    let url = format!("{FEED}{channel}");
    let read = match wander_fetch::fetch(&url, "", "").await {
        Ok(Fetched::Ok { text, .. }) => Some(lumtub_extractor::feed::parse(&text)),
        _ => None,
    };
    (channel, read)
}

/// The part of [name] after the last path separator, as plain text.
fn plain_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    base.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .take(wander::MAX_NAME)
        .collect()
}

fn primary(tag: &str) -> String {
    tag.split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// A collection to add, as checked by the user.
#[derive(Deserialize)]
struct Added {
    text: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    origin: String,
    #[serde(default)]
    etag: String,
    #[serde(default)]
    last_modified: String,
}

/// The day ChatGPT came out, as generated videos began to spread: with
/// [Saved::before_ai], only videos published before it come.
pub const BEFORE_AI: &str = "2022-11-30";

/// What 世界电台 plays when no topic is chosen.
const RADIO_TOPICS: [&str; 5] = ["music", "jazz", "audiobook", "radio", "podcast"];

/// The ways to set out, each a fixed rule over the collections.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// 偶遇: one video from every collection turned on.
    #[default]
    Surprise,
    /// 每日一遇: the day's poem, music and curiosity.
    Daily,
    /// 时光胶囊: published more than ten years before today.
    TimeCapsule,
    /// 世界之窗: live streams, from every collection turned on.
    Window,
    /// 世界电台: music, readings and radio, from every collection turned on.
    Radio,
    /// 星期日电影院: the week's film.
    Cinema,
    /// 漂流瓶: what strangers sent in.
    Bottles,
}

/// What the user chose on the page, and what the app hides.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub way: Way,
    pub topic: Option<String>,
    pub language: Option<String>,
    pub source: Option<String>,
    /// The user's local date, YYYY-MM-DD.
    pub today: String,
    /// Videos the app's block rules and filters hide.
    pub exclude: Vec<String>,
    /// Only videos published before [BEFORE_AI]; set from the kept
    /// setting, not by the page. 世界之窗 ignores it: a camera is live now.
    #[serde(skip)]
    pub before_ai: bool,
}

/// The local date [today] as days since 1970-01-01.
fn day_number(today: &str) -> Result<i64, String> {
    if today.len() != 10 {
        return Err("the date is not YYYY-MM-DD".into());
    }
    wander::parse_time(today)
        .map(|seconds| seconds.div_euclid(86_400))
        .ok_or_else(|| "the date is not YYYY-MM-DD".into())
}

/// The date [years] before [today]; 29 February becomes the 28th in a
/// year without it.
fn years_before(today: &str, years: i64) -> Result<String, String> {
    let (year, month, day) = wander::civil_from_days(day_number(today)?);
    let year = year - years;
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let day = if month == 2 && day == 29 && !leap {
        28
    } else {
        day
    };
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

/// The Sunday on or before [today].
fn sunday_of(today: &str) -> Result<String, String> {
    let days = day_number(today)?;
    // 1970-01-01 was a Thursday: day 0 is weekday 4 counting from Sunday.
    let sunday = days - (days + 4).rem_euclid(7);
    let (year, month, day) = wander::civil_from_days(sunday);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

impl Choices {
    /// The filters [Choices::way] and the user's choices make.
    pub fn filters(&self) -> Result<Filters, String> {
        let mut filters = Filters {
            topics: self.topic.iter().cloned().collect(),
            languages: self.language.iter().cloned().collect(),
            exclude: self.exclude.clone(),
            ..Filters::default()
        };
        // 世界之窗 and 世界电台 draw on every collection turned on, the
        // videos Wander found among them: what makes a video theirs is
        // that it is live, or what it is about.
        filters.sources = match self.way {
            Way::Bottles => vec!["bottles".into()],
            Way::Cinema => vec!["cinema".into()],
            Way::Window | Way::Radio | Way::Surprise | Way::Daily | Way::TimeCapsule => {
                self.source.iter().cloned().collect()
            }
        };
        match self.way {
            Way::Window => filters.live = Some(true),
            Way::Radio if filters.topics.is_empty() => {
                filters.topics = RADIO_TOPICS.iter().map(|t| t.to_string()).collect();
            }
            Way::TimeCapsule => filters.published_before = Some(years_before(&self.today, 10)?),
            _ => {}
        }
        if self.before_ai && self.way != Way::Window {
            // Both are YYYY-MM-DD, so the earlier one sorts first.
            filters.published_before = Some(match filters.published_before.take() {
                Some(day) if day.as_str() < BEFORE_AI => day,
                _ => BEFORE_AI.to_string(),
            });
        }
        Ok(filters)
    }
}

/// Which collection and which date the day's pick of [kind] is drawn
/// from: the week's Sunday for the cinema.
fn today_source(kind: &str, today: &str) -> Result<(&'static str, String), String> {
    let source = match kind {
        "poem" => "poems",
        "music" => "radio",
        "curiosity" => "curiosities",
        "cinema" => return Ok(("cinema", sunday_of(today)?)),
        _ => return Err(format!("there is no pick of the day called {kind}")),
    };
    day_number(today)?;
    Ok((source, today.to_string()))
}

fn fail(error: impl std::fmt::Display) -> *mut c_char {
    give_json(&serde_json::json!({ "error": error.to_string() }))
}

/// Reads [json] passed from Dart.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
unsafe fn ask<'a, T: Deserialize<'a>>(json: *const u8, length: usize) -> Result<T, String> {
    // SAFETY: Upheld by the caller, per this function's `# Safety`.
    serde_json::from_str(unsafe { text(json, length) }).map_err(|e| e.to_string())
}

/// Runs [change] on the open store and answers the [View], or `{error}`
/// with nothing changed on disk when the change was refused.
fn with_store(change: impl FnOnce(&mut Store) -> Result<(), String>) -> *mut c_char {
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_mut() else {
        return fail("Wander is not open");
    };
    match change(store) {
        Ok(()) => give_json(&store.view()),
        Err(e) => fail(e),
    }
}

/// Opens Wander's store, `{"folder", "built_in": {id: text}}`, and loads
/// the collections. Answers the [View].
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_open(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        folder: String,
        #[serde(default)]
        built_in: BTreeMap<String, String>,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let shipped = asked
        .built_in
        .into_iter()
        .filter(|(id, _)| BUILT_IN.contains(&id.as_str()))
        .collect();
    let store = Store::open(Path::new(&asked.folder), shipped);
    let view = store.view();
    *STORE.lock().expect("lock poisoned by a panic") = Some(store);
    give_json(&view)
}

/// The [View] of the open store.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8 (it is not read).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_view(_json: *const u8, _length: usize) -> *mut c_char {
    with_store(|_| Ok(()))
}

/// Every video of the enabled collections once, for the app's block rules.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8 (it is not read).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_videos(_json: *const u8, _length: usize) -> *mut c_char {
    give_json(&serde_json::json!({ "videos": wander::videos() }))
}

/// Adds a collection, [json] being `{"text", "url"?, "origin"?, "etag"?,
/// "last_modified"?}`. Answers the [View] or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_add(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match unsafe { ask::<Added>(json, length) } {
        Ok(asked) => with_store(|store| store.add(asked)),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
struct ById {
    id: String,
    #[serde(default)]
    enabled: bool,
}

/// Removes the collection `{"id"}` the user added. Answers the [View].
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_remove(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match unsafe { ask::<ById>(json, length) } {
        Ok(asked) => with_store(|store| store.remove(&asked.id)),
        Err(e) => fail(e),
    }
}

/// Turns the collection `{"id", "enabled"}` on or off, built-in or added.
/// Answers the [View] or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_enable(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match unsafe { ask::<ById>(json, length) } {
        Ok(asked) => with_store(|store| store.set_enabled(&asked.id, asked.enabled)),
        Err(e) => fail(e),
    }
}

/// Sets the rule picks follow, `{"mode": {"kind", …}}`. Answers the [View].
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_set_mode(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        mode: Mode,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match unsafe { ask::<Ask>(json, length) } {
        Ok(asked) => with_store(|store| store.set_mode(asked.mode)),
        Err(e) => fail(e),
    }
}

/// Sets what picks are made from, `{"heat": {"hot", "cold", "other"},
/// "before_ai": bool}`: how likely each heat is, each 0 to
/// [wander::MAX_WEIGHT] and not all 0, and whether only videos from before
/// [BEFORE_AI] come. Answers the [View] or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_set_picking(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        heat: HeatWeights,
        #[serde(default)]
        before_ai: bool,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match unsafe { ask::<Ask>(json, length) } {
        Ok(asked) => with_store(|store| store.set_picking(asked.heat, asked.before_ai)),
        Err(e) => fail(e),
    }
}

/// Notes that the video `{"video_id"}` was shown, so the next wanders leave
/// it out for a while. Answers `{}` or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_shown(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        video_id: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_mut() else {
        return fail("Wander is not open");
    };
    match store.note_shown(&asked.video_id) {
        Ok(()) => give_json(&serde_json::json!({})),
        Err(e) => fail(e),
    }
}

/// Forgets every video shown, so any may come again. Answers `{}` or
/// `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8 (it is not read).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_forget_shown(
    _json: *const u8,
    _length: usize,
) -> *mut c_char {
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_mut() else {
        return fail("Wander is not open");
    };
    match store.forget_shown() {
        Ok(()) => give_json(&serde_json::json!({})),
        Err(e) => fail(e),
    }
}

/// Asks the servers of the collections `{"ids"}` once for newer versions,
/// with the validators kept (W-F05); a built-in id asks GitHub. A failed
/// or refused update keeps the last good version (W-N02). Blocks for the
/// network: call it off the UI thread. Answers `{view, failed: [text]}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_refresh(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        ids: Vec<String>,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut failed = Vec::new();
    for id in asked.ids.iter().take(MAX_SOURCES + BUILT_IN.len()) {
        // The store is not held while the network answers.
        let asking = {
            let store = STORE.lock().expect("lock poisoned by a panic");
            store.as_ref().and_then(|s| s.asking(id))
        };
        let Some((url, etag, last_modified)) = asking else {
            failed.push(format!("{id}: there is no address to ask"));
            continue;
        };
        let fetched =
            lumtub_net::http::runtime().block_on(wander_fetch::fetch(&url, &etag, &last_modified));
        let taken = match fetched {
            Ok(fetched) => {
                let mut store = STORE.lock().expect("lock poisoned by a panic");
                match store.as_mut() {
                    Some(store) => store.take_fetched(id, &url, fetched),
                    None => Err("Wander is not open".into()),
                }
            }
            Err(e) => Err(e),
        };
        if let Err(e) = taken {
            failed.push(format!("{id}: {e}"));
        }
    }
    let store = STORE.lock().expect("lock poisoned by a panic");
    match store.as_ref() {
        Some(store) => give_json(&serde_json::json!({ "view": store.view(), "failed": failed })),
        None => fail("Wander is not open"),
    }
}

/// Reads the public feeds of the channels the enabled collections follow
/// that are due, at most [FOLLOWING_AT_ONCE] at a time, and loads the
/// collections again with their new videos. Uses the network: call it off
/// the UI thread. Takes `{}`; answers `{view, read, failed}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_follow(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {}
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    if let Err(e) = unsafe { ask::<Ask>(json, length) } {
        return fail(e);
    }
    let due = {
        let store = STORE.lock().expect("lock poisoned by a panic");
        match store.as_ref() {
            Some(store) => store.due(seconds()),
            None => return fail("Wander is not open"),
        }
    };
    // The store is not held while the network answers.
    let answers = lumtub_net::http::runtime().block_on(async move {
        let mut asking = tokio::task::JoinSet::new();
        let mut answers = Vec::with_capacity(due.len());
        for channel in due {
            if asking.len() >= FOLLOWING_AT_ONCE
                && let Some(Ok(answer)) = asking.join_next().await
            {
                answers.push(answer);
            }
            asking.spawn(read_feed(channel));
        }
        while let Some(answer) = asking.join_next().await {
            if let Ok(answer) = answer {
                answers.push(answer);
            }
        }
        answers
    });
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_mut() else {
        return fail("Wander is not open");
    };
    let now = seconds();
    let read = answers.iter().filter(|(_, r)| r.is_some()).count();
    let failed: Vec<String> = answers
        .iter()
        .filter(|(_, r)| r.is_none())
        .map(|(c, _)| c.clone())
        .collect();
    let any = !answers.is_empty();
    for (channel, videos) in answers {
        store.take_feed(&channel, videos, now);
    }
    if any && let Err(e) = store.changed() {
        return fail(e);
    }
    give_json(&serde_json::json!({ "view": store.view(), "read": read, "failed": failed }))
}

/// The searches Wander's next round makes, when one is due and finding is
/// on; otherwise none. Answers `{searches: [{query, topic, language}]}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_search_plan(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {}
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    if let Err(e) = unsafe { ask::<Ask>(json, length) } {
        return fail(e);
    }
    let store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_ref() else {
        return fail("Wander is not open");
    };
    let searches = if store.saved.disabled.contains(FOUND) || !store.saved.found.due(seconds()) {
        Vec::new()
    } else {
        match crate::wander_found::plan(store.saved.found.videos.len(), &mut SystemRandom) {
            Ok(searches) => searches,
            Err(e) => return fail(e),
        }
    };
    give_json(&serde_json::json!({ "searches": searches }))
}

/// Keeps what a round of searches found, `{videos: [FoundVideo], asked}`,
/// and loads the collections again. Answers `{view}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_found(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        videos: Vec<FoundVideo>,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let Some(store) = store.as_mut() else {
        return fail("Wander is not open");
    };
    let videos = asked
        .videos
        .into_iter()
        .take(crate::wander_found::MOST_PER_ROUND * crate::wander_found::PER_SEARCH)
        .collect();
    store.saved.found.take(videos, seconds());
    if let Err(e) = store.changed() {
        return fail(e);
    }
    give_json(&serde_json::json!({ "view": store.view() }))
}

/// The kept settings a wander is made under, read from the open store; the
/// defaults when it is not open.
struct Picking {
    mode: Mode,
    heat: HeatWeights,
    before_ai: bool,
    shown: HashSet<String>,
}

impl Picking {
    fn now() -> Picking {
        let store = STORE.lock().expect("lock poisoned by a panic");
        store.as_ref().map_or_else(
            || Picking {
                mode: Mode::default(),
                heat: HeatWeights::default(),
                before_ai: false,
                shown: HashSet::new(),
            },
            |s| Picking {
                mode: s.saved.mode.clone(),
                heat: s.saved.heat,
                before_ai: s.saved.before_ai,
                shown: s.shown.iter().cloned().collect(),
            },
        )
    }
}

/// Opens a session under [Choices] `{"choices"}` with the kept rule.
/// Answers `{session, videos}` or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_begin(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        choices: Choices,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut choices = asked.choices;
    let kept = Picking::now();
    choices.before_ai = kept.before_ai;
    let filters = match choices.filters() {
        Ok(f) => f,
        Err(e) => return fail(e),
    };
    let (session, videos) = wander::open_session(&filters, kept.mode, kept.heat, &kept.shown);
    give_json(&serde_json::json!({ "session": session, "videos": videos }))
}

/// How the pool under `{"choices"}` is spread, and each group's exact
/// chance at the next pick under the kept rule.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_spread(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        choices: Choices,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut choices = asked.choices;
    let kept = Picking::now();
    choices.before_ai = kept.before_ai;
    let filters = match choices.filters() {
        Ok(f) => f,
        Err(e) => return fail(e),
    };
    give_json(&wander::spread_under(&filters, &kept.mode, kept.heat))
}

/// The pick of the day `{"kind": "poem" | "music" | "curiosity" |
/// "cinema", "today": "YYYY-MM-DD", "exclude": [id]}`: the same for
/// everyone on that date (the week's Sunday for the cinema), passing over
/// what the user hides. A [wander::Candidate], `{"none": true}` or
/// `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_today(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        kind: String,
        today: String,
        #[serde(default)]
        exclude: BTreeSet<String>,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let (source, date) = match today_source(&asked.kind, &asked.today) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    match wander::daily_from(source, &date, &asked.kind, &asked.exclude) {
        Some(candidate) => give_json(&candidate),
        None => give_json(&serde_json::json!({ "none": true })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collection(title: &str, ids: &[&str]) -> String {
        let entries: Vec<String> = ids
            .iter()
            .map(|id| {
                format!(
                    r#"{{"video_id":"{id}","title":"T","topics":["nature"],"languages":["en-GB"]}}"#
                )
            })
            .collect();
        format!(
            r#"{{"schema_version":1,"title":"{title}","author":"A","entries":[{}]}}"#,
            entries.join(",")
        )
    }

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lumtub-wander-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dates_are_worked_out_in_the_core() {
        assert_eq!(years_before("2026-11-29", 10).unwrap(), "2016-11-29");
        assert_eq!(years_before("2028-02-29", 10).unwrap(), "2018-02-28");
        assert_eq!(sunday_of("2026-11-29").unwrap(), "2026-11-29");
        assert_eq!(sunday_of("2026-12-05").unwrap(), "2026-11-29");
        assert_eq!(sunday_of("2026-11-30").unwrap(), "2026-11-29");
        assert_eq!(sunday_of("1970-01-01").unwrap(), "1969-12-28");
        assert!(sunday_of("2026-13-01").is_err());
        assert!(day_number("2026-11-29T10:00:00Z").is_err());
        assert_eq!(today_source("music", "2026-11-29").unwrap().0, "radio");
        assert!(today_source("weather", "2026-11-29").is_err());
    }

    #[test]
    fn each_way_is_a_fixed_rule() {
        let choices = |way| Choices {
            way,
            topic: Some("nature".into()),
            source: Some("mine".into()),
            today: "2026-11-29".into(),
            exclude: vec!["EXAMPLE0001".into()],
            ..Choices::default()
        };
        let surprise = choices(Way::Surprise).filters().unwrap();
        assert_eq!(surprise.sources, ["mine"]);
        assert_eq!(surprise.topics, ["nature"]);
        assert_eq!(surprise.exclude, ["EXAMPLE0001"]);
        let window = choices(Way::Window).filters().unwrap();
        assert_eq!(window.sources, ["mine"]);
        assert_eq!(window.live, Some(true));
        let radio = Choices {
            way: Way::Radio,
            today: "2026-11-29".into(),
            ..Choices::default()
        }
        .filters()
        .unwrap();
        assert!(radio.sources.is_empty(), "every collection turned on");
        assert!(radio.topics.iter().any(|t| t == "music"));
        assert_eq!(choices(Way::Radio).filters().unwrap().topics, ["nature"]);
        let capsule = choices(Way::TimeCapsule).filters().unwrap();
        assert_eq!(capsule.published_before.as_deref(), Some("2016-11-29"));
        assert!(
            Choices {
                way: Way::TimeCapsule,
                ..Choices::default()
            }
            .filters()
            .is_err()
        );
    }

    #[test]
    fn before_ai_keeps_the_earlier_date_and_spares_live_cameras() {
        let with = |way, today: &str| Choices {
            way,
            today: today.into(),
            before_ai: true,
            ..Choices::default()
        };
        assert_eq!(
            with(Way::Surprise, "2026-12-08")
                .filters()
                .unwrap()
                .published_before
                .as_deref(),
            Some(BEFORE_AI)
        );
        assert_eq!(
            with(Way::TimeCapsule, "2026-12-08")
                .filters()
                .unwrap()
                .published_before
                .as_deref(),
            Some("2016-12-08"),
            "ten years back is earlier still"
        );
        assert_eq!(
            with(Way::TimeCapsule, "2034-01-01")
                .filters()
                .unwrap()
                .published_before
                .as_deref(),
            Some(BEFORE_AI)
        );
        assert!(
            with(Way::Window, "2026-12-08")
                .filters()
                .unwrap()
                .published_before
                .is_none()
        );
    }

    #[test]
    fn picking_settings_and_shown_videos_are_kept() {
        let dir = folder("picking");
        let mut store = Store::open(&dir, BTreeMap::new());
        let weights = HeatWeights {
            hot: 2,
            cold: 5,
            other: 1,
        };
        store.set_picking(weights, true).unwrap();
        assert!(
            store
                .set_picking(
                    HeatWeights {
                        hot: 0,
                        cold: 0,
                        other: 0
                    },
                    false
                )
                .is_err()
        );
        store.note_shown("EXAMPLE0001").unwrap();
        store.note_shown("EXAMPLE0002").unwrap();
        store.note_shown("EXAMPLE0001").unwrap();
        assert!(store.note_shown("not an id").is_err());
        let again = Store::open(&dir, BTreeMap::new());
        assert_eq!(again.saved.heat, weights);
        assert!(again.saved.before_ai);
        assert_eq!(again.shown, ["EXAMPLE0002", "EXAMPLE0001"]);
        let mut again = again;
        for i in 0..MAX_SHOWN + 3 {
            again.shown.push_back(format!("SHOWN{i:06}"));
        }
        again.note_shown("EXAMPLE0003").unwrap();
        assert_eq!(read_shown(&dir.join("wander_shown.json")).len(), MAX_SHOWN);
        again.forget_shown().unwrap();
        assert!(Store::open(&dir, BTreeMap::new()).shown.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_store_keeps_collections_and_sets_a_broken_file_aside() {
        let dir = folder("keep");
        let shipped =
            BTreeMap::from([("poems".to_string(), collection("Poems", &["EXAMPLE0001"]))]);
        let mut store = Store::open(&dir, shipped.clone());
        assert!(store.problems.is_empty());
        assert_eq!(store.view().built_in.len(), 2, "poems and the found videos");
        store
            .add(Added {
                text: collection("Mine", &["EXAMPLE0002", "EXAMPLE0003"]),
                url: "https://example.com/c.json".into(),
                origin: String::new(),
                etag: "\"1\"".into(),
                last_modified: String::new(),
            })
            .unwrap();
        // The same address again updates rather than adds.
        store
            .add(Added {
                text: collection("Mine", &["EXAMPLE0002"]),
                url: "https://example.com/c.json".into(),
                origin: String::new(),
                etag: "\"2\"".into(),
                last_modified: String::new(),
            })
            .unwrap();
        assert!(
            store
                .add(Added {
                    text: "{}".into(),
                    url: String::new(),
                    origin: String::new(),
                    etag: String::new(),
                    last_modified: String::new(),
                })
                .is_err()
        );
        let id = store.view().sources[0].id.clone();
        store.set_enabled("poems", false).unwrap();
        store.set_mode(Mode::Pure).unwrap();
        assert_eq!(store.view().languages, ["en"]);
        let again = Store::open(&dir, shipped.clone());
        let view = again.view();
        assert_eq!(view.sources.len(), 1);
        assert_eq!(view.sources[0].collection.as_ref().unwrap().videos, 1);
        assert!(!view.built_in[0].enabled);
        assert_eq!(view.mode, Mode::Pure);
        let mut again = again;
        again.remove(&id).unwrap();
        assert!(again.view().sources.is_empty());

        fs::write(dir.join("wander.json"), b"{not json").unwrap();
        let broken = Store::open(&dir, shipped);
        assert_eq!(broken.problems.len(), 1);
        assert!(!dir.join("wander.json").exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_refused_update_keeps_the_last_good_version() {
        let dir = folder("update");
        let mut store = Store::open(
            &dir,
            BTreeMap::from([("radio".to_string(), collection("Radio", &["EXAMPLE0001"]))]),
        );
        let bad = Fetched::Ok {
            text: "{}".into(),
            etag: String::new(),
            last_modified: String::new(),
            final_url: String::new(),
        };
        assert!(
            store
                .take_fetched("radio", "https://example.com/r.json", bad)
                .is_err()
        );
        assert!(!store.view().built_in[0].updated);
        let good = Fetched::Ok {
            text: collection("Radio", &["EXAMPLE0001", "EXAMPLE0002"]),
            etag: "\"x\"".into(),
            last_modified: String::new(),
            final_url: String::new(),
        };
        store
            .take_fetched("radio", "https://example.com/r.json", good)
            .unwrap();
        let view = store.view();
        assert!(view.built_in[0].updated);
        assert_eq!(view.built_in[0].collection.as_ref().unwrap().videos, 2);
        assert_eq!(store.asking("radio").unwrap().1, "\"x\"");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn followed_channels_add_their_new_videos() {
        const CHANNEL: &str = "UCabcdefghijklmnopqrstuv";
        let text = format!(
            r#"{{"schema_version":1,"title":"Walks","author":"A","entries":[
                {{"video_id":"EXAMPLE0001","title":"Own","topics":["walk"]}}],
              "channels":[{{"channel_id":"{CHANNEL}","channel":"C","topics":["walk"],
                "languages":["ja"],"regions":["JP"],"note":"Walks in Tokyo."}}]}}"#
        );
        let dir = folder("follow");
        let shipped: BTreeMap<String, String> = [("daily-life".to_string(), text)].into();
        let mut store = Store::open(&dir, shipped.clone());
        assert_eq!(store.due(1_000_000), [CHANNEL]);
        let video = |id: &str, short: bool| FeedVideo {
            id: id.into(),
            title: format!("Walk\u{202E} {id}\n"),
            author: "C".into(),
            views: None,
            published: Some("2026-11-20T08:00:00+00:00".into()),
            short,
        };
        let feed = vec![
            video("EXAMPLE0002", false),
            video("EXAMPLE0001", false),
            video("EXAMPLESH01", true),
            video("bad", false),
        ];
        store.take_feed(CHANNEL, Some(feed), 1_000_000);
        store.take_feed(
            "UCzzzzzzzzzzzzzzzzzzzzzz",
            Some(vec![video("EXAMPLE0009", false)]),
            1,
        );
        store.changed().unwrap();
        assert!(store.due(1_000_000 + FOLLOW_EVERY - 1).is_empty());
        assert_eq!(store.due(1_000_000 + FOLLOW_EVERY), [CHANNEL]);
        let follow = &store.saved.follows[CHANNEL];
        let ids: Vec<&str> = follow.videos.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(ids, ["EXAMPLE0002", "EXAMPLE0001"]);
        assert_eq!(follow.videos[0].title, "Walk EXAMPLE0002");
        assert_eq!(
            follow.videos[0].published_at.as_deref(),
            Some("2026-11-20T08:00:00Z")
        );
        assert_eq!(
            store.saved.follows.len(),
            1,
            "unfollowed channels are not kept"
        );
        // The collection's own entry stays; the new video joins it.
        assert_eq!(store.summaries["daily-life"].videos, 2);
        assert_eq!(store.summaries["daily-life"].channels, 1);
        // A later read puts new videos first and keeps the older ones.
        store.take_feed(CHANNEL, Some(vec![video("EXAMPLE0003", false)]), 2_000_000);
        let ids: Vec<String> = store.saved.follows[CHANNEL]
            .videos
            .iter()
            .map(|v| v.video_id.clone())
            .collect();
        assert_eq!(ids, ["EXAMPLE0003", "EXAMPLE0002", "EXAMPLE0001"]);
        // A feed that does not answer keeps them and is asked again later.
        store.take_feed(CHANNEL, None, 3_000_000);
        assert_eq!(store.saved.follows[CHANNEL].videos.len(), 3);
        assert!(store.due(3_000_000).is_empty());
        assert_eq!(store.due(3_000_000 + FOLLOW_RETRY), [CHANNEL]);
        store.changed().unwrap();
        let again = Store::open(&dir, shipped);
        assert_eq!(again.summaries["daily-life"].videos, 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_names_are_kept_plain() {
        assert_eq!(plain_name(r"C:\Users\me\cool.json"), "cool.json");
        assert_eq!(plain_name("a\u{202e}b/c\u{0007}d.json"), "cd.json");
    }
}
