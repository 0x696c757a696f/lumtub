//! What a sync folder keeps of the NSH app's storage: the followed channels
//! and their groups, favorites, 稍后观看 and the user's own playlists, and
//! the settings every device shares, in the form the Flutter app gave them
//! there (lib/library_sync.dart, lib/app/learning_sync_actions.dart), so
//! devices with either app sync with each other.
//!
//! The way out makes the plain lists and values shared_sync.rs stamps; the
//! way back takes a merged document in by its differences, so the order
//! arranged here and what only this app keeps of an entry stay. What this
//! app does not know, a setting of a newer version or a list past the most
//! it keeps, is never sent as removed. Linear in the size of the storage and
//! the document, but for the sort of the entries that are new.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::flutter_settings::{
    ACCENT, CHANNEL_SORTS, DEFAULT_SKIN, EXPLORE_FILTERS, EXPLORE_ZONES, Explore, FILTER_KEYS,
    FILTERS, FLUTTER_FONT, LANGUAGE, LANGUAGES, LOOKS, PREFERENCES, SKIN, SORTS, THEME_MODE,
    THUMBNAILS, WARM,
};
use crate::learning_sync::{iso_ms, iso_of};

/// The storage entries by key, each as its stored text.
pub type Stored = BTreeMap<String, String>;

const FOLLOWS: &str = "follows";
const PLAYLISTS: &str = "playlists";
const GROUPS: &str = "groups";
/// The entries that are the library.
pub const LIBRARY_KEYS: [&str; 3] = [FOLLOWS, PLAYLISTS, GROUPS];
/// The entries with settings every device shares.
pub const SETTINGS_KEYS: [&str; 11] = [
    PREFERENCES,
    FILTERS,
    LOOKS,
    SKIN,
    WARM,
    THEME_MODE,
    ACCENT,
    LANGUAGE,
    EXPLORE_ZONES,
    EXPLORE_FILTERS,
    CHANNEL_SORTS,
];

/// The most followed channels, videos of a list, lists of the user's own and
/// groups the app keeps.
pub const MAX_FOLLOWS: usize = 5000;
pub const MAX_VIDEOS: usize = 5000;
pub const MAX_LISTS: usize = 200;
pub const MAX_GROUPS: usize = 200;

/// The lists every device has, and what the library calls them.
const FIXED: [(&str, &str); 2] = [("favorites", "favorites"), ("watch-later", "watchLater")];
/// What the ids of the copies of the account's playlists start with; they
/// stay on their device.
const REMOTE: &str = "yt:";

fn entries(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn id_of(entry: &Value) -> Option<&str> {
    entry.get("id")?.as_str().filter(|id| !id.is_empty())
}

fn text<'a>(entry: &'a Value, key: &str) -> &'a str {
    entry[key].as_str().unwrap_or_default()
}

fn list(stored: &Stored, key: &str) -> Vec<Value> {
    let kept = stored.get(key).map(|text| serde_json::from_str(text));
    kept.and_then(Result::ok).unwrap_or_default()
}

/// A followed channel as the Flutter app has it (`ChannelRef.toJson`).
fn channel_out(channel: &Value) -> Option<Value> {
    let mut out = json!({"id": id_of(channel)?, "name": text(channel, "name")});
    if !text(channel, "avatar").is_empty() {
        out["avatar"] = channel["avatar"].clone();
    }
    Some(out)
}

/// The channel [v] of the Flutter app's as a followed one here.
pub fn channel_in(v: &Value) -> Option<Value> {
    Some(json!({
        "id": id_of(v)?,
        "name": text(v, "name"),
        "avatar": text(v, "avatar"),
        "subscribers": "",
    }))
}

/// A video as the Flutter app has it (`VideoItem.toJson`).
fn video_out(video: &Value) -> Option<Value> {
    let id = id_of(video)?;
    let mut out = json!({
        "id": id,
        "title": text(video, "title"),
        "channel": text(video, "channel"),
        "duration": video["seconds"],
        "url": format!("https://www.youtube.com/watch?v={id}"),
    });
    if video["views"].is_number() {
        out["view_count"] = video["views"].clone();
    }
    if !text(video, "channelId").is_empty() {
        out["channel_id"] = video["channelId"].clone();
    }
    for (ours, theirs) in [("published", "published"), ("starts", "scheduled_start")] {
        if let Some(seconds) = video[ours].as_f64() {
            out[theirs] = iso_of((seconds * 1000.0) as i64).into();
        }
    }
    if video["live"] == true {
        out["live_status"] = "is_live".into();
    } else if video["starts"].is_number() {
        out["live_status"] = "is_upcoming".into();
    }
    if text(video, "kind") == "short" {
        out["is_short"] = true.into();
    }
    if video["members"] == true {
        out["availability"] = "subscriber_only".into();
    }
    Some(out)
}

/// What a video's entry says of its length and views: the clock and the
/// short count, from the seconds and the views.
pub type Labels<'a> = &'a dyn Fn(Option<f64>, Option<f64>) -> (String, String);

/// The video [v] of the Flutter app's as one is kept here.
pub fn video_in(v: &Value, labels: Labels) -> Option<Value> {
    let id = id_of(v)?;
    let live = v["live_status"] == "is_live";
    let seconds = v["duration"].as_f64().filter(|_| !live);
    let (length, count) = labels(seconds, v["view_count"].as_f64());
    let mut video = json!({
        "id": id,
        "kind": if v["is_short"] == true { "short" } else { "video" },
        "title": text(v, "title"),
        "channel": text(v, "channel"),
        "channelId": text(v, "channel_id"),
        "live": live,
        "members": v["availability"] == "subscriber_only",
        "length": length,
        "count": count,
        "thumbnail": format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    });
    for (theirs, ours) in [("duration", "seconds"), ("view_count", "views")] {
        if v[theirs].is_number() {
            video[ours] = v[theirs].clone();
        }
    }
    for (theirs, ours) in [("published", "published"), ("scheduled_start", "starts")] {
        if let Some(ms) = v[theirs].as_str().and_then(iso_ms) {
            video[ours] = (ms / 1000).into();
        }
    }
    Some(video)
}

/// The library as the Flutter app's backups hold it
/// (`LibraryBackup.toJson`).
pub fn library(stored: &Stored) -> Value {
    let lists = list(stored, PLAYLISTS);
    let videos = |l: &Value| {
        entries(&l["items"])
            .filter_map(video_out)
            .collect::<Vec<_>>()
    };
    let own = lists.iter().filter_map(|l| {
        let id = id_of(l).filter(|id| !id.starts_with(REMOTE))?;
        let own = !FIXED.iter().any(|(fixed, _)| *fixed == id);
        own.then(|| json!({"id": id, "name": text(l, "name"), "items": videos(l)}))
    });
    let mut library = json!({
        "channels": list(stored, FOLLOWS).iter().filter_map(channel_out).collect::<Vec<_>>(),
        "groups": list(stored, GROUPS),
        "playlists": own.collect::<Vec<_>>(),
    });
    for (id, name) in FIXED {
        let fixed = lists.iter().find(|l| id_of(l) == Some(id));
        library[name] = fixed.map(videos).unwrap_or_default().into();
    }
    library
}

/// Each of [list] that the merged [set] holds too, as it is there.
fn as_there(list: &mut Value, set: &Value) {
    for entry in list.as_array_mut().into_iter().flatten() {
        let there = id_of(entry).and_then(|id| set["items"].get(id)?.get("v"));
        if let Some(there) = there {
            *entry = there.clone();
        }
    }
}

fn ids(channels: &Value) -> HashSet<&str> {
    entries(channels).filter_map(Value::as_str).collect()
}

/// The library for a sync that last took [base] in: what [base] holds too
/// goes as it is there, for the other devices may know more of it.
pub fn library_since(stored: &Stored, base: &Value) -> Value {
    let mut now = library(stored);
    for name in ["channels", "favorites", "watchLater"] {
        as_there(&mut now[name], &base[name]);
    }
    for list in now["playlists"].as_array_mut().into_iter().flatten() {
        let there = id_of(list).map(|id| &base["playlists"]["items"][id]["items"]);
        as_there(&mut list["items"], there.unwrap_or(&Value::Null));
    }
    for group in now["groups"].as_array_mut().into_iter().flatten() {
        let there = &base["groups"]["items"][text(group, "name")]["v"];
        // The order of a group's channels means nothing.
        if there.is_array() && ids(there) == ids(&group["channels"]) {
            group["channels"] = there.clone();
        }
    }
    now
}

/// How the entries of one set are kept here.
struct Kept<'a> {
    /// What tells them apart.
    key: &'a str,
    most: usize,
    /// New ones come first, the newest on top, or else last.
    first: bool,
    /// The entry with this id and content, as it is kept here.
    make: &'a dyn Fn(&str, &Value) -> Option<Value>,
}

/// [mine] with what the merged [set] holds: what is gone from it leaves,
/// the others keep their place, what is new joins them. What cannot join
/// (no room, not readable) is taken out of [set], so that the next sync does
/// not take it for removed here.
fn joined(mine: Vec<Value>, set: Option<&mut Value>, kept: &Kept) -> Vec<Value> {
    let mut none = Map::new();
    let set = set
        .and_then(|set| set.get_mut("items")?.as_object_mut())
        .unwrap_or(&mut none);
    let mut all = mine;
    all.retain(|e| set.contains_key(text(e, kept.key)));
    let here: HashSet<String> = all.iter().map(|e| text(e, kept.key).to_owned()).collect();
    let mut new: Vec<(i64, &String, &Value)> = set
        .iter()
        .filter(|(id, _)| !here.contains(*id))
        .map(|(id, entry)| (entry["at"].as_i64().unwrap_or(0), id, entry))
        .collect();
    new.sort_unstable_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    let mut left = Vec::new();
    let mut joining = Vec::new();
    for (_, id, entry) in new {
        let room = all.len() + joining.len() < kept.most;
        match (kept.make)(id, entry).filter(|_| room) {
            Some(made) => joining.push(made),
            None => left.push(id.clone()),
        }
    }
    set.retain(|id, _| !left.contains(id));
    if kept.first {
        joining.append(&mut all);
        joining
    } else {
        joining.reverse();
        all.append(&mut joining);
        all
    }
}

/// A merged library taken in.
pub struct TakenLibrary {
    /// The entries that change, with their new text.
    pub writes: Vec<(String, String)>,
    /// The document as this device holds it, for the next sync to start
    /// from.
    pub base: Value,
}

/// Takes the merged library [doc] into the lists in [stored].
pub fn take_library(stored: &Stored, mut doc: Value, labels: Labels) -> TakenLibrary {
    let follows = joined(
        list(stored, FOLLOWS),
        doc.get_mut("channels"),
        &Kept {
            key: "id",
            most: MAX_FOLLOWS,
            first: true,
            make: &|_, entry| channel_in(&entry["v"]),
        },
    );
    let videos = Kept {
        key: "id",
        most: MAX_VIDEOS,
        first: true,
        make: &|id, entry| video_in(&entry["v"], labels).filter(|v| id_of(v) == Some(id)),
    };
    let taken_items = |list: &mut Value, set: Option<&mut Value>| {
        let mine = match list["items"].take() {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        list["items"] = joined(mine, set, &videos).into();
    };

    let was = list(stored, PLAYLISTS);
    let is_fixed = |l: &Value| FIXED.iter().any(|(id, _)| id_of(l) == Some(id));
    let is_remote = |l: &Value| id_of(l).is_some_and(|id| id.starts_with(REMOTE));
    let mut lists = Vec::with_capacity(was.len());
    for (id, name) in FIXED {
        let kept = was.iter().find(|l| id_of(l) == Some(id)).cloned();
        let mut list = kept.unwrap_or_else(|| json!({"id": id, "name": ""}));
        taken_items(&mut list, doc.get_mut(name));
        lists.push(list);
    }
    let own = was.iter().filter(|l| !is_fixed(l) && !is_remote(l));
    let mut own = joined(
        own.cloned().collect(),
        doc.get_mut("playlists"),
        &Kept {
            key: "id",
            most: MAX_LISTS,
            first: false,
            make: &|id, _| {
                let list = json!({"id": id, "name": "", "items": []});
                (!is_fixed(&list) && !is_remote(&list)).then_some(list)
            },
        },
    );
    for list in &mut own {
        let id = text(list, "id").to_owned();
        let there = doc["playlists"]["items"].get_mut(&id);
        let Some(there) = there.and_then(Value::as_object_mut) else {
            continue;
        };
        if let Some(name @ Value::String(_)) = there.get("name") {
            list["name"] = name.clone();
        }
        taken_items(list, there.get_mut("items"));
    }
    // The account's copies keep their place among the user's own.
    let mut own = own.into_iter().peekable();
    for list in was.into_iter().filter(|l| !is_fixed(l)) {
        if is_remote(&list) {
            lists.push(list);
        } else if own.peek().is_some_and(|next| id_of(next) == id_of(&list)) {
            lists.extend(own.next());
        }
    }
    lists.extend(own);

    let mut groups = joined(
        list(stored, GROUPS),
        doc.get_mut("groups"),
        &Kept {
            key: "name",
            most: MAX_GROUPS,
            first: false,
            make: &|name, _| Some(json!({"name": name, "channels": []})),
        },
    );
    for group in &mut groups {
        let there = &doc["groups"]["items"][text(group, "name")]["v"];
        let (now, was) = (ids(there), ids(&group["channels"]));
        let stay =
            entries(&group["channels"]).filter(|c| c.as_str().is_some_and(|c| now.contains(c)));
        let new = entries(there).filter(|c| c.as_str().is_some_and(|c| !was.contains(c)));
        let channels: Vec<Value> = stay.chain(new).cloned().collect();
        group["channels"] = channels.into();
    }

    let next = [(FOLLOWS, follows), (PLAYLISTS, lists), (GROUPS, groups)];
    let changed = next.into_iter().filter(|(key, now)| {
        let was = list(stored, key);
        // Favorites and Watch later are always there once read.
        *now != was
            && !(was.is_empty() && now.iter().all(|l| is_fixed(l) && l["items"] == json!([])))
    });
    TakenLibrary {
        writes: changed
            .map(|(key, now)| (key.to_owned(), Value::Array(now).to_string()))
            .collect(),
        base: doc,
    }
}

/// How the app reads what it keeps.
pub struct Shell<'a> {
    pub explore: Explore<'a>,
    /// The entry with this key and stored text (empty when there is none)
    /// as the app takes it: checked, with every value it knows.
    pub read: &'a dyn Fn(&str, &str) -> String,
}

/// The settings under one name in both apps: the section of the Flutter
/// app's settings they are in, the entry here and their names.
const SAME: [(&str, &str, &[&str]); 7] = [
    (
        "player",
        PREFERENCES,
        &[
            "subtitleScale",
            "subtitlePosition",
            "subtitleColor",
            "subtitleOpacity",
            "subtitleBorder",
            "subtitleBackground",
            "subtitleBold",
            "secondaryScale",
            "secondaryColor",
            "secondaryOpacity",
            "batteryStrategy",
            "audioQuality",
            "dubbedAudio",
            "playOrder",
            "defaultSpeed",
            "speeds",
            "defaultVolume",
            "volumeMax",
            "subtitleMode",
            "subtitleOriginal",
            "secondarySubtitleLanguageV2",
            "knownLanguages",
            "pauseEachLine",
            "blurSecondary",
            "pipSubtitles",
            "miniPlayerSubtitles",
            "sponsorBlock",
            "returnDislike",
            "deArrowTitles",
            "deArrowThumbnails",
            "sponsorCategories",
            "sponsorNotice",
            "sponsorCut",
            "skipSilence",
            "pipedServer",
            "invidiousServer",
            "audioFilter",
        ],
    ),
    (
        "preferences",
        PREFERENCES,
        &[
            "recordHistory",
            "recordProgress",
            "aiFilter",
            "reversedPlaylists",
            "groupOrder",
            "channelOrder",
            "playlistOrder",
            "videoOrders",
            "feedLength",
            "castMaxHeight",
            "castAudioOnly",
            "castFormats",
            "homeShowRecommended",
            "feedSource",
            "homeAutoRefresh",
            "feedShorts",
            "feedVertical",
            "syncFollowToYoutube",
            "syncHistoryToYoutube",
            "bellCount",
            "feedAutoRefresh",
            "feedRefreshMinutes",
            "autoPlay",
            "resumePlayback",
            "watchLaterAutoRemove",
            "autoLightsOff",
            "rememberChannelPlayback",
            "focusHideHome",
            "focusHideComments",
            "lightsOffDim",
            "exitFullscreenOnEnd",
            "learningLegend",
            "speakSubtitles",
            "audioDescription",
            "keyboardShortcuts",
            "seekSeconds",
            "longSeekSeconds",
            "volumeStep",
            "shortcutKeys",
            "rightClick",
            "middleClick",
            "wheelGesture",
            "smallPlayerSwipe",
            "controlsHideSeconds",
            "showHeatmap",
            "progressLine",
            "showRelated",
            "expandDescription",
            "searchSuggestions",
            "translateLanguageV2",
            "translation",
            "subtitlesByService",
            "bilingualTranslation",
            "immersiveTranslation",
            "titleTranslation",
            "superChatHighlights",
            "chatView",
            "danmaku",
            "immersiveLanguage",
            "translationStyle",
            "translationFirst",
            "subtitleListMode",
            "skipSameLanguage",
            "chineseAsOne",
            "neverTranslate",
        ],
    ),
    ("preferences", FILTERS, &FILTER_KEYS),
    ("preferences", LOOKS, &["startPage"]),
    (
        "appearance",
        LOOKS,
        &[
            "transition",
            "motion",
            "pureBlack",
            "darkWatchPage",
            "showStatusBar",
        ],
    ),
    (
        "appearance",
        WARM,
        &["eyeCare", "warmth", "eyeCareStart", "eyeCareEnd"],
    ),
    ("appearance", THEME_MODE, &["darkStart", "darkEnd"]),
];
/// The settings kept under another name here: the Flutter app's, the entry
/// and the name in it.
const RENAMED: [(&str, &str, &str); 9] = [
    ("preferences.homeContinue", PREFERENCES, "homeShowContinue"),
    ("preferences.homeRecent", PREFERENCES, "homeShowRecent"),
    ("preferences.exploreOrder", EXPLORE_ZONES, "order"),
    ("preferences.exploreHidden", EXPLORE_ZONES, "hidden"),
    ("preferences.exploreCustomTopics", EXPLORE_ZONES, "custom"),
    ("preferences.exploreCustomSubs", EXPLORE_ZONES, "customSubs"),
    ("appearance.accentIndex", ACCENT, "index"),
    ("appearance.schemeVariant", ACCENT, "variant"),
    ("appearance.systemAccent", ACCENT, "system"),
];
/// The settings with a form of their own here.
const SUBTITLE_FONT: &str = "player.subtitleFont";
const SECOND_FONT: &str = "player.secondaryFont";
const SUBTITLE_LANGUAGE: &str = "player.subtitleLanguageV2";
const CUSTOM_ACCENT: &str = "appearance.customAccent";
const THUMBNAIL: &str = "appearance.thumbnailQuality";
const SKIN_SETTING: &str = "appearance.skin";
const LANGUAGE_SETTING: &str = "appearance.language";
const MODE: &str = "appearance.themeMode";
const SCHEDULE: &str = "appearance.darkSchedule";
const REGION: &str = "preferences.exploreRegion";
const SPOKEN: &str = "preferences.exploreLanguage";
const CHANNEL_ORDERS: &str = "preferences.channelSorts";

/// Where the settings under a name are kept: the Flutter app's name, the
/// entry and the name in it.
fn places() -> impl Iterator<Item = (String, &'static str, &'static str)> {
    let same = SAME.iter().flat_map(|(section, entry, names)| {
        let each = names.iter();
        each.map(move |name| (format!("{section}.{name}"), *entry, *name))
    });
    let renamed = RENAMED.iter();
    same.chain(renamed.map(|(theirs, entry, ours)| ((*theirs).to_owned(), *entry, *ours)))
}

/// The other name of [name] in [pairs], the first of each pair the Flutter
/// app's.
fn ours_of(pairs: &[(&'static str, &'static str)], name: &str) -> Option<&'static str> {
    let found = pairs.iter().find(|(theirs, _)| *theirs == name);
    found.map(|(_, ours)| *ours)
}

fn theirs_of(pairs: &[(&'static str, &'static str)], name: &str) -> Option<&'static str> {
    let found = pairs.iter().find(|(_, ours)| *ours == name);
    found.map(|(theirs, _)| *theirs)
}

/// The settings entries, opened: an object each, the skin and the language
/// their text.
#[derive(Clone, PartialEq)]
struct Parts(BTreeMap<&'static str, Value>);

impl Parts {
    fn open(stored: &Stored) -> Parts {
        let part = |key: &'static str| {
            let kept = stored.get(key);
            let value = match key {
                SKIN | LANGUAGE => kept.map_or(Value::Null, |text| text.as_str().into()),
                _ => kept
                    .and_then(|text| serde_json::from_str(text).ok())
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({})),
            };
            (key, value)
        };
        Parts(SETTINGS_KEYS.into_iter().map(part).collect())
    }

    fn at(&self, entry: &str, name: &str) -> Option<&Value> {
        self.0[entry].get(name).filter(|v| !v.is_null())
    }

    fn text(&self, entry: &str, name: &str) -> Option<&str> {
        self.at(entry, name)?.as_str()
    }

    /// The settings every device shares, by the Flutter app's names.
    fn shared(&self, explore: &Explore) -> Map<String, Value> {
        let font = |name| {
            let font = self.text(PREFERENCES, name)?;
            Some(if font.is_empty() { FLUTTER_FONT } else { font }.into())
        };
        let language = self.text(PREFERENCES, "subtitleLanguage");
        let custom = self.at(ACCENT, "custom").and_then(Value::as_i64);
        let thumbnail = self.text(LOOKS, "thumbnailQuality");
        // The Legacy look is made by the accent.
        let skin = match self.at(ACCENT, "on") {
            Some(Value::Bool(true)) => "",
            _ => self.0[SKIN].as_str().unwrap_or(DEFAULT_SKIN),
        };
        let mode = self.text(THEME_MODE, "mode");
        let schedule = mode.filter(|mode| matches!(*mode, "sun" | "hours"));
        let region = self.text(EXPLORE_FILTERS, "region");
        let spoken = self.at(EXPLORE_FILTERS, "language").and_then(Value::as_f64);
        let orders = self.0[CHANNEL_SORTS].as_object().into_iter().flatten();
        let orders = orders.filter_map(|(channel, order)| {
            Some((channel.clone(), theirs_of(&SORTS, order.as_str()?)?.into()))
        });
        let own: [(&str, Option<Value>); 12] = [
            (SUBTITLE_FONT, font("subtitleFont")),
            (SECOND_FONT, font("secondaryFont")),
            (
                SUBTITLE_LANGUAGE,
                language.map(|l| theirs_of(&LANGUAGES, l).unwrap_or(l).into()),
            ),
            (CUSTOM_ACCENT, custom.map(|c| (0xff00_0000 | c).into())),
            (
                THUMBNAIL,
                thumbnail
                    .and_then(|file| theirs_of(&THUMBNAILS, file))
                    .map(Value::from),
            ),
            (SKIN_SETTING, Some(skin.into())),
            (
                LANGUAGE_SETTING,
                Some(self.0[LANGUAGE].as_str().unwrap_or("system").into()),
            ),
            (MODE, mode.filter(|_| schedule.is_none()).map(Value::from)),
            (SCHEDULE, Some(schedule.unwrap_or("off").into())),
            (REGION, region.map(|gl| (explore.region_name)(gl).into())),
            (
                SPOKEN,
                spoken.and_then(|at| Some((explore.language_name)(at as usize)?.into())),
            ),
            (CHANNEL_ORDERS, Some(Value::Object(orders.collect()))),
        ];
        let own = own.into_iter();
        let own = own.filter_map(|(theirs, value)| Some((theirs.to_owned(), value?)));
        places()
            .filter_map(|(theirs, entry, ours)| Some((theirs, self.at(entry, ours)?.clone())))
            .chain(own)
            .collect()
    }

    /// Keeps [value] as [name] of [entry]; none is its default.
    fn set(&mut self, entry: &str, name: &str, value: Option<Value>) {
        let Some(Value::Object(part)) = self.0.get_mut(entry) else {
            return;
        };
        match value.filter(|v| !v.is_null()) {
            Some(value) => part.insert(name.to_owned(), value),
            None => part.remove(name),
        };
    }

    /// Takes the Flutter app's [value] of a setting with a form of its own
    /// here; null is its default. The theme mode is not one: [with] reads
    /// it with its schedule.
    fn put(&mut self, theirs: &str, value: &Value, explore: &Explore) {
        let word = value.as_str();
        let font = || word.filter(|font| *font != FLUTTER_FONT).map(Value::from);
        match theirs {
            SUBTITLE_FONT => self.set(PREFERENCES, "subtitleFont", font()),
            SECOND_FONT => self.set(PREFERENCES, "secondaryFont", font()),
            SUBTITLE_LANGUAGE => {
                let ours = word.map(|l| ours_of(&LANGUAGES, l).unwrap_or(l).into());
                self.set(PREFERENCES, "subtitleLanguage", ours);
            }
            CUSTOM_ACCENT => {
                let rgb = value.as_i64().map(|argb| (argb & 0xff_ffff).into());
                self.set(ACCENT, "custom", rgb);
            }
            THUMBNAIL => {
                let file = word.and_then(|name| ours_of(&THUMBNAILS, name));
                self.set(LOOKS, "thumbnailQuality", file.map(Value::from));
            }
            SKIN_SETTING => {
                let skin = word.unwrap_or(DEFAULT_SKIN);
                self.set(ACCENT, "on", Some(skin.is_empty().into()));
                self.0.insert(SKIN, skin.into());
            }
            LANGUAGE_SETTING => {
                self.0.insert(LANGUAGE, word.unwrap_or("system").into());
            }
            REGION => {
                let gl = word.and_then(explore.region);
                self.set(EXPLORE_FILTERS, "region", gl.map(Value::from));
            }
            SPOKEN => {
                let at = word.and_then(explore.language);
                self.set(EXPLORE_FILTERS, "language", at.map(Value::from));
            }
            CHANNEL_ORDERS => {
                let orders = value.as_object().into_iter().flatten();
                let orders = orders.filter_map(|(channel, order)| {
                    Some((channel.clone(), ours_of(&SORTS, order.as_str()?)?.into()))
                });
                let orders = Value::Object(orders.collect());
                self.0.insert(CHANNEL_SORTS, orders);
            }
            _ => {}
        }
    }
}

/// [stored]'s settings as the app reads them. An entry kept empty is not
/// one that is missing: the skin's is the Legacy look.
fn checked(stored: &Stored, shell: &Shell) -> Stored {
    SETTINGS_KEYS
        .into_iter()
        .filter_map(|key| {
            let kept = stored.get(key);
            let text = (shell.read)(key, kept.map_or("", String::as_str));
            (kept.is_some() || !text.is_empty()).then(|| (key.to_owned(), text))
        })
        .collect()
}

/// The settings of [stored] every device shares, by the Flutter app's names.
fn shared(stored: &Stored, shell: &Shell) -> Map<String, Value> {
    Parts::open(&checked(stored, shell)).shared(&shell.explore)
}

/// [stored] with the merged settings [doc] put in, unchecked.
fn with(stored: &Stored, doc: &Value, shell: &Shell) -> Stored {
    let values = doc["values"].as_object();
    let value = |name: &str| values?.get(name)?.get("v");
    let was = Parts::open(stored);
    let mut now = was.clone();
    let here = shared(stored, shell);
    let named: HashMap<String, (&str, &str)> = places()
        .map(|(theirs, entry, ours)| (theirs, (entry, ours)))
        .collect();
    for theirs in values.into_iter().flatten().map(|(theirs, _)| theirs) {
        let Some(v) = value(theirs).filter(|v| here.get(theirs) != Some(v)) else {
            continue;
        };
        match named.get(theirs) {
            Some((entry, ours)) => now.set(entry, ours, Some(v.clone())),
            None => now.put(theirs, v, &shell.explore),
        }
    }
    if let Some(schedule) = value(SCHEDULE) {
        let mode = match schedule.as_str() {
            Some("sun" | "hours") => Some(schedule),
            _ => value(MODE),
        };
        now.set(THEME_MODE, "mode", mode.cloned());
    }
    let mut next = stored.clone();
    for (key, part) in now.0 {
        if was.0[key] != part {
            let text = part
                .as_str()
                .map_or_else(|| part.to_string(), str::to_owned);
            next.insert(key.to_owned(), text);
        }
    }
    next
}

/// The shared settings for a sync that last took [base] in, by the Flutter
/// app's names. What stands here for the value [base] has goes as it is
/// there, as does what this app does not know: only what was changed here
/// counts as changed.
pub fn settings_since(stored: &Stored, base: &Value, shell: &Shell) -> Map<String, Value> {
    let there = base["values"].as_object();
    let taken = shared(&with(stored, base, shell), shell);
    let mut out: Map<String, Value> = there
        .into_iter()
        .flatten()
        .filter_map(|(name, entry)| Some((name.clone(), entry.get("v")?.clone())))
        .filter(|(_, v)| !v.is_null())
        .collect();
    for (name, value) in shared(stored, shell) {
        let known = there.is_some_and(|t| t.contains_key(&name));
        if !known || taken.get(&name) != Some(&value) {
            out.insert(name, value);
        }
    }
    out
}

/// The entries the merged settings [doc] change, with their new text.
pub fn take_settings(stored: &Stored, doc: &Value, shell: &Shell) -> Vec<(String, String)> {
    let next = with(stored, doc, shell);
    let (was, now) = (checked(stored, shell), checked(&next, shell));
    next.into_iter()
        .filter(|(key, _)| was.get(key) != now.get(key))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning_sync::merge;

    fn stored(of: Value) -> Stored {
        let entries = of.as_object().unwrap().iter();
        entries
            .map(|(key, value)| {
                let text = value.as_str().map(str::to_owned);
                (key.clone(), text.unwrap_or_else(|| value.to_string()))
            })
            .collect()
    }

    /// [stored] with [writes] kept.
    fn after(mut stored: Stored, writes: Vec<(String, String)>) -> Stored {
        stored.extend(writes);
        stored
    }

    fn at(stored: &Stored, key: &str) -> Value {
        serde_json::from_str(&stored[key]).unwrap()
    }

    fn ids_of(list: &Value) -> Vec<&str> {
        entries(list).filter_map(id_of).collect()
    }

    /// One device with the document it took in last.
    struct Device {
        stored: Stored,
        library: Value,
        prefs: Value,
    }

    impl Device {
        fn new(of: Value) -> Device {
            Device {
                stored: stored(of),
                library: Value::Null,
                prefs: Value::Null,
            }
        }

        /// Syncs with [folder] at [now].
        fn sync(&mut self, folder: &mut (Value, Value), now: i64) {
            let mine = json!({"base": self.library, "now": now,
                "current": library_since(&self.stored, &self.library)});
            folder.0 = merge("library", &mine, &folder.0).unwrap().doc;
            let taken = take_library(&self.stored, folder.0.clone(), &label);
            self.library = taken.base;
            let mine = json!({"base": self.prefs, "now": now, "joining": self.prefs.is_null(),
                "current": settings_since(&self.stored, &self.prefs, &SHELL)});
            folder.1 = merge("prefs", &mine, &folder.1).unwrap().doc;
            self.prefs = folder.1.clone();
            let mut writes = taken.writes;
            writes.extend(take_settings(&self.stored, &self.prefs, &SHELL));
            self.stored = after(std::mem::take(&mut self.stored), writes);
        }
    }

    fn label(seconds: Option<f64>, views: Option<f64>) -> (String, String) {
        (
            seconds.map(|s| format!("{s} s")).unwrap_or_default(),
            views.map(|v| v.to_string()).unwrap_or_default(),
        )
    }

    /// A reader that knows two preferences, one a decimal, one a switch.
    fn read(key: &str, text: &str) -> String {
        let kept: Value = serde_json::from_str(text).unwrap_or_default();
        match key {
            PREFERENCES => json!({
                "subtitleFont": kept["subtitleFont"].as_str().unwrap_or(""),
                "subtitleLanguage": kept["subtitleLanguage"].as_str().unwrap_or("interface"),
                "defaultSpeed": kept["defaultSpeed"].as_f64().unwrap_or(1.0),
                "autoPlay": kept["autoPlay"].as_bool().unwrap_or(true),
                "homeShowRecent": kept["homeShowRecent"] == true,
            })
            .to_string(),
            THEME_MODE => json!({
                "mode": kept["mode"].as_str().unwrap_or("system"),
                "darkStart": kept["darkStart"].as_f64().unwrap_or(19.0),
            })
            .to_string(),
            _ => text.to_owned(),
        }
    }

    const SHELL: Shell = Shell {
        explore: Explore {
            region: &|name| (name == "jp").then_some("JP"),
            language: &|name| (name == "ja").then_some(2),
            region_name: &|gl| {
                if gl.is_empty() {
                    "any".into()
                } else {
                    gl.to_lowercase()
                }
            },
            language_name: &|at| (at == 2).then(|| "ja".to_owned()),
        },
        read: &read,
    };

    #[test]
    fn a_video_keeps_what_the_other_app_reads() {
        let kept = json!({"id": "a", "kind": "short", "title": "T", "channel": "C",
            "channelId": "UCa", "seconds": 60.5, "views": 12, "live": false, "members": true,
            "published": 1_796_464_800, "length": "60.5 s", "count": "12",
            "thumbnail": "https://i.ytimg.com/vi/a/mqdefault.jpg"});
        let out = video_out(&kept).unwrap();
        assert_eq!(out["published"], "2026-12-05T10:00:00.000Z");
        assert_eq!(out["url"], "https://www.youtube.com/watch?v=a");
        assert_eq!(video_in(&out, &label).unwrap(), kept);
        assert!(video_out(&json!({"title": "no id"})).is_none());
        assert!(video_in(&json!([1]), &label).is_none());
    }

    #[test]
    fn the_library_goes_out_as_a_backup_holds_it() {
        let library = library(&stored(json!({
            "follows": [{"id": "UCa", "name": "A", "avatar": "", "subscribers": "1"}],
            "playlists": [
                {"id": "favorites", "name": "", "items": [{"id": "1", "title": "x"}]},
                {"id": "yt:PL", "name": "Account", "items": [{"id": "2"}]},
                {"id": "p", "name": "Mix", "items": [{"id": "3"}]},
            ],
            "groups": "not json",
        })));
        assert_eq!(library["channels"], json!([{"id": "UCa", "name": "A"}]));
        assert_eq!(ids_of(&library["favorites"]), ["1"]);
        assert_eq!(library["watchLater"], json!([]));
        assert_eq!(ids_of(&library["playlists"]), ["p"]);
        assert_eq!(library["groups"], json!([]));
    }

    #[test]
    fn two_devices_share_additions_removals_and_names() {
        let mut folder = (Value::Null, Value::Null);
        let mut a = Device::new(json!({
            "follows": [{"id": "UCa", "name": "A"}, {"id": "UCb", "name": "B"}],
            "playlists": [
                {"id": "favorites", "name": "", "items": [{"id": "1"}, {"id": "2"}]},
                {"id": "yt:PL", "name": "Account", "items": []},
                {"id": "p", "name": "Mix", "items": [{"id": "3"}]},
            ],
            "groups": [{"name": "News", "channels": ["UCb", "UCa"]}],
        }));
        let mut b = Device::new(json!({"follows": [{"id": "UCc", "name": "C"}]}));
        a.sync(&mut folder, 10);
        b.sync(&mut folder, 20);
        a.sync(&mut folder, 30);
        assert_eq!(ids_of(&at(&a.stored, FOLLOWS)), ["UCc", "UCa", "UCb"]);
        assert_eq!(
            ids_of(&at(&b.stored, FOLLOWS)),
            ["UCb", "UCa", "UCc"],
            "new ones on top"
        );
        let lists = at(&b.stored, PLAYLISTS);
        assert_eq!(ids_of(&lists), ["favorites", "watch-later", "p"]);
        assert_eq!(ids_of(&lists[0]["items"]).len(), 2);
        assert_eq!(lists[2]["name"], "Mix");

        // Another order of a group, a video out, a new name; a rename there.
        b.stored.insert(
            GROUPS.into(),
            json!([{"name": "News", "channels": ["UCa", "UCb"]}]).to_string(),
        );
        let mut lists = at(&b.stored, PLAYLISTS);
        lists[0]["items"]
            .as_array_mut()
            .unwrap()
            .retain(|v| v["id"] != "1");
        lists[2]["name"] = "Evening".into();
        b.stored.insert(PLAYLISTS.into(), lists.to_string());
        b.sync(&mut folder, 40);
        assert_eq!(folder.0["groups"]["items"]["News"]["at"], 10);
        a.sync(&mut folder, 50);
        let lists = at(&a.stored, PLAYLISTS);
        assert_eq!(ids_of(&lists), ["favorites", "watch-later", "yt:PL", "p"]);
        assert_eq!(ids_of(&lists[0]["items"]), ["2"]);
        assert_eq!(lists[3]["name"], "Evening");
        let still = a.stored.clone();
        let doc = folder.0.clone();
        a.sync(&mut folder, 60);
        assert_eq!((a.stored, &folder.0), (still, &doc), "nothing moved since");
    }

    #[test]
    fn what_another_device_knows_of_an_entry_stays() {
        let v = json!({"id": "1", "title": "x", "description": "long"});
        let doc = json!({"favorites": {"items": {"1": {"at": 5, "v": v}}, "removed": {}}});
        let taken = take_library(&Stored::new(), doc, &label);
        let here = after(Stored::new(), taken.writes);
        assert_eq!(library_since(&here, &taken.base)["favorites"][0], v);
    }

    #[test]
    fn what_does_not_fit_is_not_removed_elsewhere() {
        let items: Map<String, Value> = (0..=MAX_FOLLOWS)
            .map(|n| {
                (
                    format!("UC{n}"),
                    json!({"at": n, "v": {"id": format!("UC{n}"), "name": "x"}}),
                )
            })
            .collect();
        let doc = json!({"channels": {"items": items, "removed": {}},
            "favorites": {"items": {"1": {"at": 1, "v": "damaged"}}, "removed": {}}});
        let taken = take_library(&Stored::new(), doc.clone(), &label);
        let here = after(Stored::new(), taken.writes);
        assert_eq!(at(&here, FOLLOWS).as_array().unwrap().len(), MAX_FOLLOWS);
        let mine = json!({"base": taken.base, "now": 9_999,
            "current": library_since(&here, &taken.base)});
        let merged = merge("library", &mine, &doc).unwrap().doc;
        assert!(merged["channels"]["items"].get("UC0").is_some());
        assert!(merged["favorites"]["items"].get("1").is_some());
    }

    #[test]
    fn a_damaged_document_takes_nothing_in() {
        let here = stored(json!({"follows": [{"id": "UCa", "name": "A"}]}));
        for doc in [
            json!(null),
            json!([1]),
            json!({"channels": 1, "playlists": {"items": {"p": 2}}, "groups": {"items": []}}),
        ] {
            let _ = take_library(&here, doc.clone(), &label);
            assert!(take_settings(&here, &doc, &SHELL).is_empty());
        }
    }

    #[test]
    fn settings_come_from_the_folder_first_and_then_from_the_last_change() {
        let mut folder = (
            Value::Null,
            json!({"values": {
                "player.defaultSpeed": {"at": 100, "v": 2},
                "player.subtitleFont": {"at": 100, "v": "Microsoft YaHei"},
                "preferences.somethingNew": {"at": 100, "v": [1]},
                "appearance.palette": {"at": 100, "v": ""},
            }}),
        );
        let mut a = Device::new(json!({"preferences": {"defaultSpeed": 1.5, "hwdec": "no"},
            "skin": "aero"}));
        a.sync(&mut folder, 1);
        assert_eq!(
            at(&a.stored, PREFERENCES),
            json!({"defaultSpeed": 2, "hwdec": "no"})
        );
        assert_eq!(
            folder.1["values"]["player.defaultSpeed"],
            json!({"at": 100, "v": 2})
        );
        assert_eq!(
            folder.1["values"]["appearance.skin"],
            json!({"at": 1, "v": "aero"})
        );

        // The app writes the entry whole; only the switch was changed.
        let whole = json!({"subtitleFont": "", "subtitleLanguage": "interface",
            "defaultSpeed": 2.0, "autoPlay": false, "homeShowRecent": false, "hwdec": "no"});
        a.stored.insert(PREFERENCES.into(), whole.to_string());
        a.sync(&mut folder, 200);
        let values = &folder.1["values"];
        assert_eq!(
            values["preferences.autoPlay"],
            json!({"at": 200, "v": false})
        );
        assert_eq!(values["player.defaultSpeed"]["at"], 100);
        assert_eq!(values["player.subtitleFont"]["v"], "Microsoft YaHei");
        assert_eq!(
            values["preferences.somethingNew"],
            json!({"at": 100, "v": [1]})
        );
        assert!(values.get("player.hwdec").is_none(), "the device's own");
    }

    #[test]
    fn settings_with_a_form_of_their_own_go_both_ways() {
        let here = stored(json!({
            "preferences": {"subtitleLanguage": "zh-TW", "homeShowRecent": true},
            "looks": {"thumbnailQuality": "sddefault", "startPage": "history"},
            "skin": "aero",
            "language": "it",
            "accent": {"on": true, "index": -1, "custom": 0x12_3456},
            "themeMode": {"mode": "sun"},
            "exploreFilters": {"region": "JP", "language": 2},
            "exploreZones": {"hidden": {"popular": ["music"]}, "railWidth": 300},
            "channelSorts": {"UCa": "Popular", "UCb": "?"},
        }));
        let out = settings_since(&here, &Value::Null, &SHELL);
        for (name, value) in [
            ("player.subtitleLanguageV2", json!("zhHant")),
            ("preferences.homeRecent", json!(true)),
            ("preferences.startPage", json!("history")),
            ("appearance.thumbnailQuality", json!("standard")),
            ("appearance.skin", json!("")),
            ("appearance.language", json!("it")),
            ("appearance.customAccent", json!(0xff12_3456_u32)),
            ("appearance.darkSchedule", json!("sun")),
            ("preferences.exploreRegion", json!("jp")),
            ("preferences.exploreLanguage", json!("ja")),
            ("preferences.exploreHidden", json!({"popular": ["music"]})),
            ("preferences.channelSorts", json!({"UCa": "popular"})),
        ] {
            assert_eq!(out[name], value, "{name}");
        }
        assert!(!out.contains_key("appearance.themeMode"));

        let values: Map<String, Value> = out
            .into_iter()
            .map(|(name, v)| (name, json!({"at": 5, "v": v})))
            .collect();
        let doc = json!({"values": values});
        let there = after(Stored::new(), take_settings(&Stored::new(), &doc, &SHELL));
        assert_eq!(there[LANGUAGE], "it");
        assert_eq!(there[SKIN], "");
        assert_eq!(at(&there, ACCENT)["on"], true);
        assert_eq!(at(&there, THEME_MODE), json!({"mode": "sun"}));
        assert_eq!(
            at(&there, EXPLORE_FILTERS),
            json!({"region": "JP", "language": 2})
        );
        assert_eq!(at(&there, LOOKS)["thumbnailQuality"], "sddefault");
        assert!(take_settings(&there, &doc, &SHELL).is_empty());

        // Back to a plain mode and a skin of its own.
        let doc = json!({"values": {
            "appearance.darkSchedule": {"at": 6, "v": "off"},
            "appearance.themeMode": {"at": 6, "v": "dark"},
            "appearance.skin": {"at": 6, "v": "ocean"},
            "preferences.homeRecent": {"at": 6, "v": null},
        }});
        let there = after(there.clone(), take_settings(&there, &doc, &SHELL));
        assert_eq!(at(&there, THEME_MODE)["mode"], "dark");
        assert_eq!(
            (there[SKIN].as_str(), &at(&there, ACCENT)["on"]),
            ("ocean", &json!(false))
        );
        assert!(at(&there, PREFERENCES).get("homeShowRecent").is_none());
    }
}
