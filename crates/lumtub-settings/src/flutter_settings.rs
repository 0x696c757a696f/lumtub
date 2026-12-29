//! Carries the Flutter app's settings over into the NSH app's storage, from
//! its files (`config/preferences.json`, `player_settings.json` and
//! `appearance.json`, only read) or from a backup it wrote. Each storage
//! entry is made whole from them, in the form NSH keeps it; NSH's own
//! reading checks every value, so one it does not offer falls to its
//! default there. Linear in the keys of the three objects.

use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

// The NSH storage keys.
pub(crate) const PREFERENCES: &str = "preferences";
pub(crate) const FILTERS: &str = "filters";
pub(crate) const LOOKS: &str = "looks";
pub(crate) const SKIN: &str = "skin";
const FONT: &str = "font";
pub(crate) const WARM: &str = "warmLight";
pub(crate) const THEME_MODE: &str = "themeMode";
pub(crate) const ACCENT: &str = "accent";
const GLASS: &str = "glass";
pub(crate) const LANGUAGE: &str = "language";
const APP_ICON: &str = "appIcon";
pub(crate) const EXPLORE_ZONES: &str = "exploreZones";
pub(crate) const EXPLORE_FILTERS: &str = "exploreFilters";
pub(crate) const CHANNEL_SORTS: &str = "channelSorts";
const BATTERY_ASKED: &str = "batteryAsked";
/// The storage keys [import] may give.
pub const KEYS: [&str; 15] = [
    PREFERENCES,
    FILTERS,
    LOOKS,
    SKIN,
    FONT,
    WARM,
    THEME_MODE,
    ACCENT,
    GLASS,
    LANGUAGE,
    APP_ICON,
    EXPLORE_ZONES,
    EXPLORE_FILTERS,
    CHANNEL_SORTS,
    BATTERY_ASKED,
];

/// The largest settings file read, in bytes.
const MAX_FILE: u64 = 4 << 20;
/// The most channel orders carried, the newest picked kept.
const MAX_SORTS: usize = 500;
/// The longest skin id, font name or language tag carried.
const MAX_NAME: usize = 200;

/// The keys of `preferences.json` that are the `filters` entry.
pub(crate) const FILTER_KEYS: [&str; 16] = [
    "blockedChannels",
    "unrecommendedChannels",
    "blockedKeywords",
    "hideShorts",
    "minDurationMinutes",
    "hideWatched",
    "filterSubscriptions",
    "hideMembersOnly",
    "blockGroups",
    "blockStateMedia",
    "blockOtherLists",
    "enabledGroups",
    "allowedGroups",
    "allowedMedia",
    "allowedEntries",
    "updateBlockLists",
];
/// The keys of `appearance.json` kept under the same name in `looks`.
const LOOK_KEYS: [&str; 18] = [
    "railIconsOnly",
    "watchHidesRail",
    "cardWidth",
    "systemTitleBar",
    "hideTitleBar",
    "hideMenuBar",
    "showStatusBar",
    "lowResource",
    "motion",
    "skinBackground",
    "glassOpacity",
    "layout",
    "pureBlack",
    "darkWatchPage",
    "compact",
    "textScale",
    "transition",
    "navigation",
];
/// What is not carried into `preferences`: what another entry keeps, what
/// belongs to the Flutter build on this device (its decoder checks, its
/// cache folder, which of the two subtitle renderers it starts with), the
/// marks of a file's form, and the keys the marks replaced.
const NOT_PREFERENCES: [&str; 27] = [
    "exploreCustomTopics",
    "exploreOrder",
    "exploreHidden",
    "exploreRegion",
    "exploreLanguage",
    "exploreRailWidth",
    "channelSorts",
    "batteryAsked",
    "startPage",
    "blockedChannelNames",
    "gpuPreference",
    "softwareQualityTold",
    "decoderAdapter",
    "decoderResults",
    "cachePath",
    "cacheLimitGb",
    "libassSubtitles",
    "bufferDefaults",
    "subtitleStyleVersion",
    "playOrderDefault",
    "certificateRootsVersion",
    "subtitleLanguage",
    "subtitleLanguageV2",
    "secondarySubtitleLanguage",
    "codec",
    "autoSelectCodec",
    "customOptions",
];
/// The keys NSH keeps under another name.
const RENAMED: [(&str, &str); 3] = [
    ("maxHeight", "defaultQuality"),
    ("homeContinue", "homeShowContinue"),
    ("homeRecent", "homeShowRecent"),
];
/// The subtitle languages NSH keeps under another code.
pub(crate) const LANGUAGES: [(&str, &str); 3] =
    [("auto", "interface"), ("zh", "zh-CN"), ("zhHant", "zh-TW")];
/// The Flutter app's subtitle font on every system; NSH's own default, the
/// system's font outside Windows, stands for it.
pub(crate) const FLUTTER_FONT: &str = "Microsoft YaHei";
/// `ThumbnailQuality`'s names and the pictures they are.
pub(crate) const THUMBNAILS: [(&str, &str); 4] = [
    ("medium", "mqdefault"),
    ("high", "hqdefault"),
    ("standard", "sddefault"),
    ("max", "maxresdefault"),
];
/// `ChannelSort`'s names and what NSH keeps for them; the latest first is
/// the default and is not kept.
pub(crate) const SORTS: [(&str, &str); 5] = [
    ("popular", "Popular"),
    ("oldest", "Oldest"),
    ("longest", "Longest"),
    ("shortest", "Shortest"),
    ("lastVideoAdded", "Last video added"),
];
/// The skin a new install starts with (`defaultSkin`).
pub(crate) const DEFAULT_SKIN: &str = "mint";

/// What NSH's Explore page calls the Flutter app's region and language.
pub struct Explore<'a> {
    /// The region's `gl` by `ExploreRegion`'s name.
    pub region: &'a dyn Fn(&str) -> Option<&'static str>,
    /// The language's place in the list by `ExploreLanguage`'s name.
    pub language: &'a dyn Fn(&str) -> Option<usize>,
    /// `ExploreRegion`'s name of a `gl`.
    pub region_name: &'a dyn Fn(&str) -> String,
    /// `ExploreLanguage`'s name of the language at a place in the list.
    pub language_name: &'a dyn Fn(usize) -> Option<String>,
}

/// The object [name] in [config] holds; none when it is missing, too large
/// or not an object.
fn object(config: &Path, name: &str) -> Option<Map<String, Value>> {
    let file = std::fs::File::open(config.join(name)).ok()?;
    let mut text = String::new();
    file.take(MAX_FILE + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > MAX_FILE {
        return None;
    }
    match serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

fn name(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| text.len() <= MAX_NAME)
}

/// `preferences` from the two files' keys: those NSH keeps as they are, the
/// renamed ones, and what an older file's values mean now
/// (`PlayerSettings.fromJson`).
fn preferences(app: Map<String, Value>, player: Map<String, Value>) -> Map<String, Value> {
    let mark = |key: &str| player.get(key).and_then(Value::as_i64);
    // A buffer size that was the default of its day, 自动连播 saved as the
    // default, the system's certificates before they were a choice and the
    // second subtitle's first size were not chosen.
    let buffer = mark("bufferDefaults").unwrap_or(1);
    let old_order = mark("playOrderDefault") != Some(2);
    let old_roots = mark("certificateRootsVersion") != Some(2);
    let old_style = mark("subtitleStyleVersion") != Some(2);
    // Before the V2 keys, 简体中文 and no second subtitle were the defaults.
    let saved = player.get("subtitleLanguageV2").and_then(name).or_else(|| {
        let old = player.get("subtitleLanguage").and_then(name);
        old.filter(|l| *l != "zh")
    });
    let language = saved.map(|l| {
        let ours = LANGUAGES.iter().find(|(theirs, _)| *theirs == l);
        ours.map_or(l, |(_, ours)| ours).to_owned()
    });
    let older = older_player(&player);
    let mut out = Map::new();
    for (key, value) in app.into_iter().chain(player) {
        let key = key.as_str();
        let left = NOT_PREFERENCES.contains(&key)
            || FILTER_KEYS.contains(&key)
            || match key {
                "cacheSeconds" => buffer < 2 && value == 30,
                "cacheMemoryMb" => (buffer < 2 && value == 64) || (buffer < 3 && value == 150),
                "playOrder" => old_order && value == "autoPlayRelated",
                "certificateRoots" => old_roots && value == "system",
                "secondaryScale" => old_style && value.as_f64() == Some(0.8),
                "subtitleFont" | "secondaryFont" => value == FLUTTER_FONT,
                _ => false,
            };
        if left {
            continue;
        }
        let stored = RENAMED.iter().find(|(theirs, _)| *theirs == key);
        let value = match (key, value.as_str()) {
            ("proxyMode", Some("off")) => "none".into(),
            ("proxyMode", Some("custom")) => "manual".into(),
            ("videoSync", Some(sync)) => kebab(sync).into(),
            ("hwdec", Some(list)) => without_retired(list).into(),
            _ => value,
        };
        out.insert(stored.map_or(key, |(_, ours)| ours).to_owned(), value);
    }
    out.extend(older);
    if let Some(language) = language {
        out.insert("subtitleLanguage".to_owned(), language.into());
    }
    out
}

/// What earlier builds saved under other keys (`PlayerSettings.fromJson`).
fn older_player(player: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let text = |key: &str| player.get(key).and_then(Value::as_str);
    if text("mpvConf").is_none_or(str::is_empty) {
        if let Some(options) = player.get("customOptions").and_then(Value::as_object) {
            let lines: Vec<String> = options
                .iter()
                .map(|(key, value)| match value.as_str() {
                    Some(text) => format!("{key}={text}"),
                    None => format!("{key}={value}"),
                })
                .collect();
            let conf = lines.join("\n");
            if !conf.is_empty() && conf.len() <= 200_000 {
                out.insert("mpvConf".to_owned(), conf.into());
            }
        }
    }
    // A preferred `codec` of "any", or no codec selection, meant best quality.
    let any_codec =
        text("codec") == Some("any") || player.get("autoSelectCodec") == Some(&Value::Bool(false));
    if any_codec && !player.contains_key("strategy") {
        out.insert("strategy".to_owned(), "quality".into());
    }
    if !player.contains_key("secondarySubtitleLanguageV2") {
        if let Some(language) = text("secondarySubtitleLanguage").filter(|l| !l.is_empty()) {
            out.insert("secondarySubtitleLanguageV2".to_owned(), language.into());
        }
    }
    out
}

/// `displayResample` as mpv names it, `display-resample`.
fn kebab(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    for letter in camel.chars().take(MAX_NAME) {
        if letter.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

/// A saved decoder list without those earlier builds offered that mpv cannot
/// use here (`_retiredHwdec`); the rest stay in order.
fn without_retired(list: &str) -> String {
    let retired: &[&str] = if cfg!(windows) {
        &[
            "d3d12va",
            "nvdec",
            "cuda",
            "cuda-copy",
            "vulkan",
            "amf",
            "qsv",
        ]
    } else if cfg!(target_os = "linux") {
        &["cuda", "cuda-copy", "vulkan"]
    } else {
        &[]
    };
    let kept: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|id| !retired.contains(id))
        .collect();
    kept.join(",")
}

/// The entries of [from] named in [keys].
fn part(from: &Map<String, Value>, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| Some(((*key).to_owned(), from.get(*key)?.clone())))
        .collect()
}

/// Older names of block lists, of their entries and of Explore's zones, a
/// line each of the kind, the old name and the new one (lib/block_list_renames.dart,
/// `legacyTopicKeys`).
const RENAMES: &str = include_str!("flutter_renames.tsv");

/// `names`, a list of strings, with those of `kind` under their names now,
/// each once. Anything else is as it was.
fn renamed(kind: &str, names: &Value) -> Value {
    let Some(names) = names.as_array() else {
        return names.clone();
    };
    let now: HashMap<&str, &str> = RENAMES
        .lines()
        .filter_map(|line| {
            line.strip_prefix(kind)?
                .strip_prefix('\t')?
                .split_once('\t')
        })
        .collect();
    let mut seen = HashSet::new();
    let kept = names.iter().filter_map(|name| {
        let name = name.as_str()?;
        let name = now.get(name).copied().unwrap_or(name);
        seen.insert(name).then(|| Value::from(name))
    });
    Value::Array(kept.collect())
}

/// Explore's `zones` by half, each list of keys under the keys they have now.
fn renamed_zones(zones: Option<&Value>) -> Option<Value> {
    let zones = zones?;
    let Some(halves) = zones.as_object() else {
        return Some(zones.clone());
    };
    let halves = halves
        .iter()
        .map(|(half, keys)| (half.clone(), renamed("topic", keys)));
    Some(Value::Object(halves.collect()))
}

/// The `filters` entry. Channels blocked by name alone were a list of their
/// own; they are blocked channels without an id.
fn filters(app: &Map<String, Value>) -> Map<String, Value> {
    let mut kept = part(app, &FILTER_KEYS);
    for (key, kind) in [
        ("enabledGroups", "list"),
        ("allowedGroups", "list"),
        ("allowedMedia", "list"),
        ("allowedEntries", "entry"),
    ] {
        if let Some(names) = kept.get_mut(key) {
            *names = renamed(kind, names);
        }
    }
    let names = app.get("blockedChannelNames").and_then(Value::as_array);
    let named: Vec<Value> = names
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|name| json!({"id": "", "name": name}))
        .collect();
    if !named.is_empty() {
        let channels = kept.entry("blockedChannels").or_insert_with(|| json!([]));
        if let Some(channels) = channels.as_array_mut() {
            channels.extend(named);
        }
    }
    kept
}

/// The skin in use (`AppearanceSettings.fromJson`): the one saved, the
/// colour scheme of builds before skins, Mint where the old look was never
/// chosen, else the Legacy look.
fn skin(looks: &Map<String, Value>) -> String {
    let text = |key: &str| looks.get(key).and_then(name).filter(|t| !t.is_empty());
    if let Some(skin) = text("skin") {
        return skin.to_owned();
    }
    if let Some(palette) = text("palette") {
        let mut id = String::with_capacity(palette.len() + 2);
        for letter in palette.chars() {
            if letter.is_ascii_uppercase() {
                id.push('-');
            }
            id.push(letter.to_ascii_lowercase());
        }
        return id;
    }
    let untouched = looks.get("skinDefault").and_then(Value::as_str) != Some(DEFAULT_SKIN)
        && looks.get("systemAccent") != Some(&Value::Bool(true))
        && looks
            .get("accentIndex")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            == 0;
    if untouched { DEFAULT_SKIN } else { "" }.to_owned()
}

/// The entries `appearance.json` gives, `looks` aside.
fn appearance(looks: &Map<String, Value>, writes: &mut Vec<(&'static str, String)>) {
    let of = |key: &str| looks.get(key).cloned().unwrap_or(Value::Null);
    let skin = skin(looks);
    let accent = json!({
        "on": skin.is_empty(),
        "index": of("accentIndex"),
        "custom": of("customAccent").as_i64().map(|argb| argb & 0xff_ffff),
        "variant": of("schemeVariant"),
        "system": of("systemAccent"),
    });
    writes.push((SKIN, skin));
    writes.push((ACCENT, accent.to_string()));
    // Builds before `fontVersion` 2 wrote their bundled font as the default.
    let font = match looks.get("fontFamily").and_then(name).map(str::trim) {
        None | Some("") => "auto",
        Some("Noto Sans CJK SC") if of("fontVersion") != 2 => "auto",
        Some(font) => font,
    };
    writes.push((FONT, font.to_owned()));
    let warm = part(looks, &["eyeCare", "warmth", "eyeCareStart", "eyeCareEnd"]);
    writes.push((WARM, Value::Object(warm).to_string()));
    // Dark by the sun or by the hours set is a theme mode of its own in NSH.
    let mode = match looks.get("darkSchedule").and_then(Value::as_str) {
        Some(schedule @ ("sun" | "hours")) => schedule.into(),
        _ => of("themeMode"),
    };
    let dark = json!({"mode": mode, "darkStart": of("darkStart"), "darkEnd": of("darkEnd")});
    writes.push((THEME_MODE, dark.to_string()));
    let glass = json!({
        "on": of("windowGlass"),
        "clarity": of("windowGlassClarity"),
        "whole": of("windowGlassWhole"),
        "blur": of("windowGlassBlur"),
    });
    writes.push((GLASS, glass.to_string()));
    if let Some(tag) = looks.get("language").and_then(name) {
        writes.push((LANGUAGE, tag.to_owned()));
    }
    if let Some(icon) = looks.get("appIcon").and_then(name) {
        writes.push((APP_ICON, icon.to_owned()));
    }
}

/// The entries `preferences.json` gives, `preferences` and `looks` aside.
fn content(app: &Map<String, Value>, explore: &Explore, writes: &mut Vec<(&'static str, String)>) {
    writes.push((FILTERS, Value::Object(filters(app)).to_string()));
    let zones = json!({
        "order": renamed_zones(app.get("exploreOrder")),
        "hidden": renamed_zones(app.get("exploreHidden")),
        "custom": app.get("exploreCustomTopics"),
    });
    writes.push((EXPLORE_ZONES, zones.to_string()));
    let named = |key: &str| app.get(key).and_then(Value::as_str);
    let region = named("exploreRegion").and_then(explore.region);
    let language = named("exploreLanguage").and_then(explore.language);
    let filters = json!({"region": region.unwrap_or(""), "language": language.unwrap_or(0)});
    writes.push((EXPLORE_FILTERS, filters.to_string()));
    if let Some(Value::Object(sorts)) = app.get("channelSorts") {
        let kept = sorts.iter().filter_map(|(channel, sort)| {
            let (_, ours) = SORTS.iter().find(|(theirs, _)| sort == *theirs)?;
            Some((channel.clone(), Value::from(*ours)))
        });
        let mut kept: Vec<_> = kept.collect();
        kept.drain(..kept.len().saturating_sub(MAX_SORTS));
        let kept: Map<String, Value> = kept.into_iter().collect();
        writes.push((CHANNEL_SORTS, Value::Object(kept).to_string()));
    }
    if app.get("batteryAsked") == Some(&Value::Bool(true)) {
        writes.push((BATTERY_ASKED, "true".to_owned()));
    }
}

/// The storage entries the Flutter settings make: [app] is what
/// `preferences.json` holds, [player] `player_settings.json` and [looks]
/// `appearance.json`, none where there is no such object.
pub fn entries(
    app: Option<Map<String, Value>>,
    player: Option<Map<String, Value>>,
    looks: Option<Map<String, Value>>,
    explore: &Explore,
) -> Vec<(&'static str, String)> {
    let mut writes = Vec::new();
    if let Some(app) = &app {
        content(app, explore, &mut writes);
    }
    if let Some(looks) = &looks {
        appearance(looks, &mut writes);
    }
    if app.is_some() || looks.is_some() {
        let mut kept = looks
            .as_ref()
            .map_or_else(Map::new, |l| part(l, &LOOK_KEYS));
        let thumbnail = looks
            .as_ref()
            .and_then(|l| l.get("thumbnailQuality")?.as_str());
        if let Some((_, file)) = THUMBNAILS.iter().find(|(name, _)| Some(*name) == thumbnail) {
            kept.insert("thumbnailQuality".to_owned(), (*file).into());
        }
        if let Some(start) = app.as_ref().and_then(|a| a.get("startPage")) {
            kept.insert("startPage".to_owned(), start.clone());
        }
        writes.push((LOOKS, Value::Object(kept).to_string()));
    }
    if app.is_some() || player.is_some() {
        let kept = preferences(app.unwrap_or_default(), player.unwrap_or_default());
        writes.push((PREFERENCES, Value::Object(kept).to_string()));
    }
    writes
}

/// The storage entries the Flutter settings in [config] make, none for a
/// file that is not there or cannot be read. The caller writes those it
/// does not hold yet.
pub fn import(config: &Path, explore: &Explore) -> Vec<(&'static str, String)> {
    entries(
        object(config, "preferences.json"),
        object(config, "player_settings.json"),
        object(config, "appearance.json"),
        explore,
    )
}

/// Where the Flutter app in [config] was told to keep its cache.
pub fn cache_path(config: &Path) -> Option<PathBuf> {
    let settings = object(config, "player_settings.json")?;
    let path = PathBuf::from(settings.get("cachePath")?.as_str()?.trim());
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPLORE: Explore = Explore {
        region: &|name| (name == "jp").then_some("JP"),
        language: &|name| (name == "ja").then_some(2),
        region_name: &|gl| gl.to_lowercase(),
        language_name: &|at| (at == 2).then(|| "ja".to_owned()),
    };

    fn folder(files: &[(&str, Value)]) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("flutter-settings-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the test's folder is made");
        for (name, value) in files {
            std::fs::write(dir.join(name), value.to_string()).expect("the test's file is written");
        }
        dir
    }

    fn entry(writes: &[(&'static str, String)], key: &str) -> Option<Value> {
        let (_, text) = writes.iter().find(|(k, _)| *k == key)?;
        Some(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone())))
    }

    #[test]
    fn no_files_give_nothing_and_a_damaged_one_is_passed_over() {
        let empty = folder(&[]);
        assert!(import(&empty, &EXPLORE).is_empty());
        let damaged = folder(&[("appearance.json", json!({"skin": "aero"}))]);
        std::fs::write(damaged.join("preferences.json"), "{\"autoPlay\": fal").unwrap();
        std::fs::write(damaged.join("player_settings.json"), "[1, 2]").unwrap();
        let writes = import(&damaged, &EXPLORE);
        assert_eq!(entry(&writes, SKIN), Some(json!("aero")));
        assert!(entry(&writes, PREFERENCES).is_none());
        assert!(entry(&writes, FILTERS).is_none());
        for (key, _) in &writes {
            assert!(KEYS.contains(key));
        }
    }

    #[test]
    fn a_file_over_the_cap_is_not_read() {
        let dir = folder(&[]);
        let large = format!("{{\"mpvConf\": \"{}\"}}", "a".repeat(MAX_FILE as usize));
        std::fs::write(dir.join("player_settings.json"), large).unwrap();
        assert!(import(&dir, &EXPLORE).is_empty());
    }

    #[test]
    fn the_two_settings_files_become_preferences_and_filters() {
        let dir = folder(&[
            (
                "preferences.json",
                json!({
                    "autoPlay": false,
                    "homeContinue": true,
                    "homeRecent": true,
                    "startPage": "history",
                    "blockedKeywords": ["spoiler"],
                    "hideShorts": true,
                    "blockedChannels": [{"id": "UCa", "name": "A"}],
                    "gpuPreference": "discrete",
                    "exploreRegion": "jp",
                    "exploreLanguage": "ja",
                    "exploreOrder": {"popular": ["music"]},
                    "exploreCustomTopics": [{"label": "Chant", "query": "chant", "section": "popular"}],
                    "channelSorts": {"UCa": "popular", "UCb": "latest", "UCc": "lastVideoAdded"},
                    "batteryAsked": true,
                }),
            ),
            (
                "player_settings.json",
                json!({
                    "maxHeight": 1080,
                    "subtitleLanguageV2": "zhHant",
                    "subtitleFont": "Microsoft YaHei",
                    "secondaryFont": "Noto Serif",
                    "libassSubtitles": false,
                    "cachePath": "/somewhere",
                    "playOrder": "listCycle",
                    "playOrderDefault": 2,
                    "cacheSeconds": 120,
                    "bufferDefaults": 4,
                    "certificateRoots": "system",
                    "certificateRootsVersion": 2,
                    "secondaryScale": 0.8,
                    "subtitleStyleVersion": 2,
                }),
            ),
        ]);
        #[cfg(unix)]
        assert_eq!(cache_path(&dir), Some(PathBuf::from("/somewhere")));
        let writes = import(&dir, &EXPLORE);
        let kept = entry(&writes, PREFERENCES).unwrap();
        assert_eq!(
            kept,
            json!({
                "autoPlay": false,
                "homeShowContinue": true,
                "homeShowRecent": true,
                "defaultQuality": 1080,
                "subtitleLanguage": "zh-TW",
                "secondaryFont": "Noto Serif",
                "playOrder": "listCycle",
                "cacheSeconds": 120,
                "certificateRoots": "system",
                "secondaryScale": 0.8,
            })
        );
        assert_eq!(
            entry(&writes, FILTERS).unwrap(),
            json!({
                "blockedKeywords": ["spoiler"],
                "hideShorts": true,
                "blockedChannels": [{"id": "UCa", "name": "A"}],
            })
        );
        assert_eq!(
            entry(&writes, LOOKS).unwrap(),
            json!({"startPage": "history"})
        );
        assert_eq!(
            entry(&writes, EXPLORE_FILTERS).unwrap(),
            json!({"region": "JP", "language": 2})
        );
        let zones = entry(&writes, EXPLORE_ZONES).unwrap();
        assert_eq!(zones["order"], json!({"popular": ["music"]}));
        assert_eq!(zones["custom"][0]["label"], "Chant");
        assert_eq!(
            entry(&writes, CHANNEL_SORTS).unwrap(),
            json!({"UCa": "Popular", "UCc": "Last video added"})
        );
        assert_eq!(entry(&writes, BATTERY_ASKED), Some(json!(true)));
    }

    #[test]
    fn values_an_older_build_saved_as_its_defaults_are_left() {
        let dir = folder(&[(
            "player_settings.json",
            json!({
                "playOrder": "autoPlayRelated",
                "cacheSeconds": 30,
                "cacheMemoryMb": 64,
                "certificateRoots": "system",
                "secondaryScale": 0.8,
                "subtitleLanguage": "zh",
                "defaultSpeed": 1.5,
            }),
        )]);
        let kept = entry(&import(&dir, &EXPLORE), PREFERENCES).unwrap();
        assert_eq!(kept, json!({"defaultSpeed": 1.5}));
    }

    #[test]
    fn choices_saved_under_older_names_are_brought_over() {
        let player = json!({
            "proxyMode": "custom",
            "videoSync": "displayResampleVdrop",
            "codec": "any",
            "customOptions": {"sharpen": "1"},
            "cacheMemoryMb": 256,
            "secondarySubtitleLanguage": "ja",
        });
        let kept = preferences(Map::new(), player.as_object().unwrap().clone());
        assert_eq!(
            Value::Object(kept),
            json!({
                "proxyMode": "manual",
                "videoSync": "display-resample-vdrop",
                "mpvConf": "sharpen=1",
                "strategy": "quality",
                "cacheMemoryMb": 256,
                "secondarySubtitleLanguageV2": "ja",
            })
        );
    }

    #[test]
    fn the_appearance_file_becomes_the_look_entries() {
        let dir = folder(&[(
            "appearance.json",
            json!({
                "themeMode": "dark",
                "darkSchedule": "hours",
                "darkStart": 21,
                "darkEnd": 6,
                "accentIndex": -1,
                "customAccent": 0xff12_3456_u32,
                "systemAccent": false,
                "schemeVariant": "vibrant",
                "fontFamily": "Noto Sans CJK SC",
                "fontVersion": 1,
                "thumbnailQuality": "max",
                "cardWidth": 300.0,
                "layout": "list",
                "language": "it",
                "skin": "",
                "skinDefault": "mint",
                "windowGlass": true,
                "windowGlassClarity": 0.4,
                "eyeCare": "sun",
                "warmth": 0.6,
                "appIcon": "gold",
            }),
        )]);
        let writes = import(&dir, &EXPLORE);
        assert_eq!(entry(&writes, SKIN), Some(json!("")));
        assert_eq!(
            entry(&writes, ACCENT).unwrap(),
            json!({"on": true, "index": -1, "custom": 0x12_3456, "variant": "vibrant", "system": false})
        );
        assert_eq!(entry(&writes, FONT), Some(json!("auto")));
        assert_eq!(
            entry(&writes, THEME_MODE).unwrap(),
            json!({"mode": "hours", "darkStart": 21, "darkEnd": 6})
        );
        assert_eq!(
            entry(&writes, LOOKS).unwrap(),
            json!({"cardWidth": 300.0, "layout": "list", "thumbnailQuality": "maxresdefault"})
        );
        assert_eq!(entry(&writes, GLASS).unwrap()["clarity"], 0.4);
        assert_eq!(
            entry(&writes, WARM).unwrap(),
            json!({"eyeCare": "sun", "warmth": 0.6})
        );
        assert_eq!(entry(&writes, LANGUAGE), Some(json!("it")));
        assert_eq!(entry(&writes, APP_ICON), Some(json!("gold")));
        assert!(entry(&writes, PREFERENCES).is_none());
    }

    #[test]
    fn the_skin_is_the_one_the_flutter_app_would_show() {
        let of = |looks: Value| skin(looks.as_object().expect("an object"));
        assert_eq!(of(json!({"skin": "aero", "palette": "ricePaper"})), "aero");
        assert_eq!(of(json!({"palette": "ricePaper"})), "rice-paper");
        assert_eq!(of(json!({})), "mint");
        assert_eq!(of(json!({"accentIndex": 3})), "");
        assert_eq!(of(json!({"skin": "", "skinDefault": "mint"})), "");
    }

    #[test]
    fn channels_blocked_by_name_stay_blocked() {
        let app = json!({"blockedChannelNames": ["A"]});
        let kept = filters(app.as_object().expect("an object"));
        assert_eq!(kept["blockedChannels"], json!([{"id": "", "name": "A"}]));
    }

    #[test]
    fn old_names_and_names_blocked_alone_are_brought_over() {
        let app = json!({
            "blockedChannelNames": ["A"],
            "enabledGroups": ["NXIVM", "nxivm"],
            "allowedEntries": ["NXIVM/channel/NXIVM"],
            "exploreHidden": {"popular": ["音乐舞蹈"]},
        });
        let writes = entries(app.as_object().cloned(), None, None, &EXPLORE);
        let entry = |key: &str| -> Value {
            let found = writes.iter().find(|(name, _)| *name == key);
            found
                .and_then(|(_, text)| serde_json::from_str(text).ok())
                .unwrap_or_default()
        };
        let filters = entry(FILTERS);
        assert_eq!(filters["blockedChannels"], json!([{"id": "", "name": "A"}]));
        assert_eq!(filters["enabledGroups"], json!(["nxivm"]));
        assert_eq!(filters["allowedEntries"], json!(["nxivm/nxivm"]));
        assert_eq!(
            entry(EXPLORE_ZONES)["hidden"]["popular"],
            json!(["Music & dance"])
        );
    }
}
