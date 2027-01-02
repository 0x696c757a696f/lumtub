//! The playback, network and content settings as they are kept (the Flutter
//! app's lib/player_settings.dart and lib/app_preferences.dart): defaults,
//! what a stored value becomes, the older forms still read, and the hand-over
//! to the parts that use them. The app's form differs from the stored one in
//! a few keys (`subtitleLook`, `normalization` and `customAudioFilter`,
//! `picture` as a list, `showComments`, `shortcuts`, `codecsChosen`).

use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::account::Account;
use crate::audio_output::AudioOutput;
use crate::filters::Filters;
use crate::formats::Formats;
use crate::network::Network;
use crate::playback::{self, Playback};
use crate::relay::Relays;
use crate::settings_rules::{Rule, object, read_all};
use crate::sub_style::SubtitleStyle;
use crate::system_access::SystemSettings;
use crate::translate::Translate;
use crate::translate_config::Config;
use crate::tuning::{PICTURE, PlayerTuning};

use Rule::{Among, AtLeast, Choice, Clamp, Flag, List, Text, Whole};

/// The most speeds kept.
const MAX_SPEEDS: usize = 30;
/// The most languages kept.
const MAX_LANGUAGES: usize = 200;
/// The longest custom mpv.conf text.
const MAX_CONF: usize = 200_000;
/// The speeds offered at first (`defaultSpeeds`).
const SPEEDS: [f64; 8] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0];

const SUBTITLE_MODES: &[&str] = &["off", "manual", "always", "foreign"];
const STRATEGIES: &[&str] = &["auto", "quality", "lowResource"];
const BATTERY: &[&str] = &["same", "auto", "quality", "lowResource"];
const CODECS: &[&str] = &["av1", "vp9", "h264", "vp8"];
const SPONSORS: &[&str] = &[
    "sponsor",
    "selfpromo",
    "interaction",
    "intro",
    "outro",
    "preview",
    "music_offtopic",
    "filler",
];
const LEVELS: &[&str] = &["off", "reduce", "drop"];
const VIDEO_ORDERS: &[&str] = &["published", "duration", "title"];
const CAST_FORMATS: &[&str] = &["ts", "hls", "mp4", "mkv"];

/// The read-ahead memory in MiB (`defaultBufferMb`): less on phones, where
/// the system may close an app that holds much.
const CACHE_MIB: f64 = if cfg!(any(target_os = "android", target_os = "ios")) {
    64.0
} else {
    100.0
};

const RULES: &[(&str, Rule)] = &[
    ("defaultSpeed", Clamp(1.0, 0.1, 5.0)),
    (
        "defaultQuality",
        Among(0.0, &[0, 2160, 1440, 1080, 720, 480, 360]),
    ),
    (
        "meteredQuality",
        Among(0.0, &[0, 2160, 1440, 1080, 720, 480, 360]),
    ),
    ("libassSubtitles", Flag(true)),
    ("pipSubtitles", Flag(true)),
    ("miniPlayerSubtitles", Flag(true)),
    ("subtitleLanguage", Text("interface", 16)),
    ("subtitleOriginal", Flag(false)),
    ("secondarySubtitleLanguageV2", Text("interface", 16)),
    (
        "secondaryFont",
        Text(if cfg!(windows) { "Microsoft YaHei" } else { "" }, 64),
    ),
    ("secondaryColor", AtLeast(0xff_e7a8, 0, 0xff_ffff)),
    ("secondaryOpacity", Clamp(0.95, 0.1, 1.0)),
    ("proxyMode", Choice("system", &["system", "none", "manual"])),
    ("proxyAddress", Text("", 300)),
    (
        "dnsServer",
        Choice("", &["", "cloudflare", "google", "quad9", "custom"]),
    ),
    ("dnsCustomUrl", Text("", 300)),
    (
        "certificateRoots",
        Choice("mozilla", &["mozilla", "google", "system"]),
    ),
    (
        "postQuantum",
        Choice("prefer", &["prefer", "off", "require"]),
    ),
    ("caRestrictCustom", Text("", 2000)),
    ("strategy", Choice("auto", STRATEGIES)),
    ("batteryStrategy", Choice("same", BATTERY)),
    (
        "dubbedAudio",
        Choice("original", &["original", "myLanguage"]),
    ),
    ("audioQuality", Choice("best", &["best", "medium", "low"])),
    ("hdr", Choice("auto", &["auto", "sdr", "hdr"])),
    ("hwdec", List(playback::DECODERS[1], playback::DECODERS)),
    ("interpolation", Flag(false)),
    ("videoSync", Choice("audio", &playback::SYNCS)),
    ("volumeMax", Among(100.0, &playback::VOLUME_MAXES)),
    ("cacheSeconds", AtLeast(60, 1, 600)),
    ("cacheMemoryMb", AtLeast(CACHE_MIB as i32, 16, 1024)),
    ("scale", Choice("spline36", &playback::SCALES)),
    ("deband", Flag(false)),
    ("upscaling", Choice("off", &crate::upscale::TIERS)),
    ("autosync", AtLeast(0, 0, 100)),
    ("directRendering", Choice("auto", &["auto", "yes", "no"])),
    ("audioDelayMs", AtLeast(0, -5000, 5000)),
    ("audioDevice", Text("auto", 200)),
    ("skipSilence", Flag(false)),
    ("volumeBalance", Whole(0, 0, 100)),
    (
        "wheelGesture",
        Choice("off", &["off", "volume", "brightness", "split"]),
    ),
    ("ipVersion", Choice("auto", &["auto", "ipv4", "any"])),
    ("cacheMode", Choice("auto", &["auto", "yes", "no"])),
    (
        "playbackSourceV2",
        Choice(
            "youtube",
            &[
                "pipedAuto",
                "pipedCustom",
                "invidiousAuto",
                "invidiousCustom",
                "youtube",
            ],
        ),
    ),
    ("relayFallback", Flag(true)),
    ("signInWhenBlocked", Flag(false)),
    ("syncFollowToYoutube", Flag(true)),
    ("syncHistoryToYoutube", Flag(false)),
    ("bellCount", Flag(true)),
    (
        "rightClick",
        Choice("fillWindow", &["fillWindow", "back", "off"]),
    ),
    (
        "middleClick",
        Choice("off", &["off", "playPause", "mute", "fillWindow", "pip"]),
    ),
    (
        "smallPlayerSwipe",
        Choice("adjust", &["adjust", "screen", "off"]),
    ),
    (
        "progressLine",
        Choice("always", &["always", "fullscreen", "never"]),
    ),
    ("showHeatmap", Flag(true)),
    ("defaultVolume", AtLeast(100, 0, 100)),
    (
        "playOrder",
        Choice(
            "pause",
            &[
                "pause",
                "listOrder",
                "singleCycle",
                "listCycle",
                "autoPlayRelated",
            ],
        ),
    ),
    (
        "subtitleListMode",
        Choice("firstOver", &["firstOver", "secondOver", "first", "second"]),
    ),
    ("autoPlay", Flag(true)),
    ("autoPlayUnmeteredOnly", Flag(false)),
    ("danmakuMerge", Flag(false)),
    (
        "sidePanelWidth",
        Whole(SIDE_WIDTH as i32, SIDE_LEAST as i32, SIDE_MOST as i32),
    ),
    ("pipPlace", Text("", 64)),
    ("autoLightsOff", Flag(false)),
    ("lightsOffDim", Whole(85, 50, 98)),
    ("pauseOnMinimize", Flag(false)),
    ("audioOnlyInBackground", Flag(false)),
    ("pipOnLeave", Flag(false)),
    ("matchFrameRate", Flag(true)),
    ("mixWithOthers", Flag(false)),
    ("rememberChannelPlayback", Flag(true)),
    ("watchLaterAutoRemove", Flag(true)),
    ("deArrowTitles", Flag(false)),
    ("miniPlayer", Flag(true)),
    ("feedAutoRefresh", Flag(true)),
    ("feedRefreshMinutes", Whole(10, 1, 1440)),
    (
        "feedLength",
        Choice("any", &["any", "short", "medium", "long"]),
    ),
    ("recordHistory", Flag(true)),
    ("searchSuggestions", Flag(false)),
    ("deArrowThumbnails", Flag(false)),
    ("autoFullscreen", Flag(false)),
    ("exitFullscreenOnEnd", Flag(false)),
    ("expandDescription", Flag(false)),
    ("recordProgress", Flag(true)),
    ("resumePlayback", Flag(true)),
    ("controlsHideSeconds", Whole(3, 0, 30)),
    ("keyboardShortcuts", Flag(true)),
    ("seekSeconds", Whole(5, 1, 60)),
    ("longSeekSeconds", Whole(10, 1, 120)),
    ("volumeStep", Whole(5, 1, 25)),
    ("homeShowRecommended", Flag(true)),
    (
        "feedSource",
        Choice("mixed", &["mixed", "youtube", "local"]),
    ),
    ("feedShorts", Choice("reduce", LEVELS)),
    ("feedVertical", Choice("reduce", LEVELS)),
    (
        "aiFilter",
        Choice("off", &["off", "labeled", "labeledAndList"]),
    ),
    ("homeAutoRefresh", Flag(true)),
    ("homeShowContinue", Flag(false)),
    ("homeShowRecent", Flag(false)),
    ("focusHideHome", Flag(false)),
    ("showRelated", Flag(true)),
    ("closeToTray", Flag(false)),
    ("minimizeToTray", Flag(false)),
    (
        "logLevel",
        Choice("info", &["off", "error", "warn", "info", "debug"]),
    ),
    ("sponsorBlock", Flag(false)),
    ("sponsorNotice", Flag(true)),
    ("sponsorCut", Flag(false)),
    ("returnDislike", Flag(false)),
    ("autoCheckUpdates", Flag(true)),
    ("autoUpdateApp", Flag(true)),
    ("chatView", Choice("top", &["top", "all"])),
    ("superChatHighlights", Flag(true)),
    (
        "playlistOrder",
        Choice("manual", &["manual", "name", "created", "size"]),
    ),
    (
        "groupOrder",
        Choice("manual", &["manual", "name", "size", "recent"]),
    ),
    (
        "channelOrder",
        Choice("recent", &["recent", "name", "followed", "watched"]),
    ),
    (
        "castMaxHeight",
        Among(1080.0, &[720, 1080, 1440, 2160, 4320]),
    ),
    ("castAudioOnly", Flag(false)),
    ("speakSubtitles", Flag(false)),
    ("learningMode", Flag(true)),
    ("pauseEachLine", Flag(false)),
    ("systemCaptionsSeen", Flag(false)),
    ("blurSecondary", Flag(false)),
    ("learningLegend", Flag(true)),
    ("audioDescription", Flag(false)),
    ("subtitlesByService", Flag(false)),
    ("immersiveTranslation", Flag(false)),
    (
        "titleTranslation",
        Choice(
            "replace",
            &["off", "replace", "translationFirst", "originalFirst"],
        ),
    ),
    ("bilingualTranslation", Flag(true)),
    ("translationFirst", Flag(false)),
    (
        "translationStyle",
        Choice(
            "quote",
            &["quote", "plain", "highlight", "underline", "box", "blur"],
        ),
    ),
    ("skipSameLanguage", Flag(true)),
    ("chineseAsOne", Flag(true)),
];

/// The settings of the player, which "Restore all player defaults" puts back
/// (stored names).
const PLAYER_KEYS: &[&str] = &[
    "strategy",
    "batteryStrategy",
    "disabledCodecs",
    "audioQuality",
    "dubbedAudio",
    "audioDevice",
    "videoSync",
    "upscaling",
    "hdr",
    "defaultQuality",
    "meteredQuality",
    "playOrder",
    "defaultSpeed",
    "speeds",
    "defaultVolume",
    "volumeMax",
    "subtitleMode",
    "knownLanguages",
    "libassSubtitles",
    "subtitleLanguage",
    "subtitleOriginal",
    "secondarySubtitleLanguageV2",
    "subtitleFont",
    "subtitleScale",
    "subtitleColor",
    "subtitleOpacity",
    "subtitlePosition",
    "subtitleBorder",
    "subtitleBackground",
    "subtitleBold",
    "secondaryScale",
    "secondaryFont",
    "secondaryColor",
    "secondaryOpacity",
    "pipSubtitles",
    "miniPlayerSubtitles",
    "pauseEachLine",
    "blurSecondary",
    "sponsorBlock",
    "returnDislike",
    "deArrowTitles",
    "deArrowThumbnails",
    "sponsorCategories",
    "sponsorNotice",
    "sponsorCut",
    "mpvConf",
    "proxyMode",
    "proxyAddress",
    "dnsServer",
    "dnsCustomUrl",
    "certificateRoots",
    "caRestrict",
    "caRestrictCustom",
    "postQuantum",
    "skipSilence",
    "mixWithOthers",
    "volumeBalance",
    "directRendering",
    "autosync",
    "audioFilter",
    "picture",
    "audioDelayMs",
    "hwdec",
    "scale",
    "deband",
    "interpolation",
    "cacheSeconds",
    "cacheMemoryMb",
    "ipVersion",
    "cacheMode",
    "playbackSourceV2",
    "pipedServer",
    "invidiousServer",
    "relayFallback",
    "signInWhenBlocked",
];

/// The stored subtitle keys, the app's `subtitleLook` names and their rules.
fn look_rules() -> [(&'static str, &'static str, Rule); 8] {
    let font = if cfg!(windows) { "Microsoft YaHei" } else { "" };
    [
        ("subtitleFont", "font", Text(font, 64)),
        ("subtitleScale", "scale", Clamp(1.0, 0.5, 3.0)),
        ("subtitleColor", "color", AtLeast(0xff_ffff, 0, 0xff_ffff)),
        ("subtitleOpacity", "opacity", Clamp(1.0, 0.1, 1.0)),
        ("subtitlePosition", "position", AtLeast(100, 0, 100)),
        ("subtitleBorder", "border", Clamp(3.0, 0.0, 8.0)),
        ("subtitleBackground", "background", Flag(false)),
        ("subtitleBold", "bold", Flag(false)),
    ]
}

/// Whether [value] is a speed the player takes: 0.1 to 5, in hundredths.
fn usable_speed(value: f64) -> bool {
    (0.1..=5.0).contains(&value) && (value * 100.0 - (value * 100.0).round()).abs() < 1e-6
}

/// The usable [speeds], each once, lowest first, at most [MAX_SPEEDS].
fn speed_list(speeds: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut list: Vec<f64> = speeds.filter(|s| usable_speed(*s)).collect();
    list.sort_by(f64::total_cmp);
    list.dedup();
    list.truncate(MAX_SPEEDS);
    list
}

/// The danmaku settings kept as [raw] (`DanmakuSettings.fromJson`): numbers are
/// cut to their ranges, and the old too small size and too fast crossings
/// give way to today's defaults.
/// The width of the column beside the video (what plays next, comments,
/// chat) as the Flutter app has it (`_sidePanelWidth`), and how narrow and
/// wide its edge is dragged.
const SIDE_WIDTH: f64 = 400.0;
const SIDE_LEAST: f64 = 320.0;
const SIDE_MOST: f64 = 640.0;
/// The room the video's side of the page keeps whatever the column is
/// asked to be.
const VIDEO_LEAST: f64 = 560.0;

/// The column's width when [wanted] on a page [page] wide: within its
/// limits, and never taking the video's room on a narrow page.
fn side_width(wanted: f64, page: f64) -> f64 {
    let wanted = if wanted.is_finite() {
        wanted
    } else {
        SIDE_WIDTH
    };
    let room = if page.is_finite() {
        page - VIDEO_LEAST
    } else {
        SIDE_MOST
    };
    wanted
        .clamp(SIDE_LEAST, room.clamp(SIDE_LEAST, SIDE_MOST))
        .round()
}

fn danmaku(raw: &Value) -> Value {
    let number = |key: &str, or, min, max| Clamp(or, min, max).read(&raw[key]);
    let flag = |key: &str, or| Flag(or).read(&raw[key]);
    let kept = raw.is_object();
    let version = raw["version"].as_i64().unwrap_or(0);
    let size = if kept && version < 3 && raw["size"].as_f64() == Some(44.0) {
        json!(52.0)
    } else {
        number("size", 52.0, 24.0, 96.0)
    };
    let old_pace = version < 2 || (version < 4 && raw["seconds"].as_f64() == Some(12.0));
    let seconds = if old_pace {
        json!(16.0)
    } else {
        number("seconds", 16.0, 4.0, 20.0)
    };
    json!({
        "enabled": flag("enabled", false),
        "opacity": number("opacity", 0.85, 0.2, 1.0),
        "size": size,
        "seconds": seconds,
        "area": number("area", 0.5, 0.25, 1.0),
        "paid": flag("paid", true),
        "comments": flag("comments", true),
    })
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    let list = value.as_array().into_iter().flatten();
    list.filter_map(Value::as_str)
}

/// The entries of the object [value] that [keep] takes.
fn entries(value: &Value, keep: impl Fn(&str) -> bool) -> Value {
    let map = value.as_object().into_iter().flatten();
    let kept = map.filter(|(_, v)| v.as_str().is_some_and(&keep));
    Value::Object(kept.map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// The app's settings as [kept] stores them, on a TV with [tv]. It only
/// reads: [hand_over] tells the other parts.
fn read(kept: &Map<String, Value>, tv: bool) -> Map<String, Value> {
    let mut out = read_all(RULES, kept);
    let of = |key: &str| kept.get(key).unwrap_or(&Value::Null);
    let mut set = |key: &str, value: Value| {
        out.insert(key.to_owned(), value);
    };
    // A default saved on a device with less memory follows it
    // (`defaultBufferMb`).
    let low = lumtub_platform::memory::low();
    let saved = of("cacheMemoryMb").as_f64();
    let phone = cfg!(any(target_os = "android", target_os = "ios"));
    if low && saved.is_none_or(|m| m == 100.0) {
        set("cacheMemoryMb", 32.into());
    } else if phone && saved == Some(100.0) {
        set("cacheMemoryMb", (CACHE_MIB as i32).into());
    }
    // A TV starts with learning off (`AppPreferences.tv`, docs/TV.md).
    if tv {
        set("learningMode", Flag(false).read(of("learningMode")));
    }
    // Before the mode: on meant any subtitle, auto-generated included.
    let older = if of("subtitlesOn").as_bool() == Some(true) {
        "always"
    } else {
        "off"
    };
    set(
        "subtitleMode",
        Choice(older, SUBTITLE_MODES).read(of("subtitleMode")),
    );
    let codes: Vec<String> = Translate::languages().into_iter().map(|l| l.code).collect();
    let code = |c: &str| codes.iter().any(|known| known == c);
    let known = strings(of("knownLanguages")).filter(|c| code(c));
    set(
        "knownLanguages",
        known.take(MAX_LANGUAGES).collect::<Vec<_>>().into(),
    );
    let never = strings(of("neverTranslate")).filter(|c| code(c));
    set(
        "neverTranslate",
        never.take(MAX_LANGUAGES).collect::<Vec<_>>().into(),
    );
    // Simplified Chinese was the default before the interface language was
    // followed, so a value saved then follows it too.
    let target = if kept.contains_key("translateLanguageV2") {
        of("translateLanguageV2").as_str()
    } else {
        of("translateLanguage").as_str().filter(|c| *c != "zh-CN")
    };
    set(
        "translateLanguage",
        target.filter(|c| code(c)).unwrap_or("").into(),
    );
    let immersive = of("immersiveLanguage").as_str().filter(|c| code(c));
    set("immersiveLanguage", immersive.unwrap_or("").into());
    set("translation", of("translation").clone());
    let chosen = of("disabledCodecs").is_array();
    let disabled: Vec<&str> = CODECS
        .iter()
        .copied()
        .filter(|c| strings(of("disabledCodecs")).any(|d| d == *c))
        .collect();
    set("codecsChosen", chosen.into());
    set("disabledCodecs", disabled.into());
    let look = look_rules()
        .into_iter()
        .map(|(stored, name, rule)| (name.to_owned(), rule.read(of(stored))));
    set("subtitleLook", Value::Object(look.collect()));
    set(
        "secondaryScale",
        Clamp(0.9, 0.5, 3.0).read(of("secondaryScale")),
    );
    let filter = of("audioFilter").as_str().unwrap_or("");
    let preset = playback::FILTERS.contains(&filter);
    let custom = !preset && PlayerTuning::filter_usable(filter.to_owned());
    set("normalization", if preset { filter } else { "" }.into());
    set(
        "customAudioFilter",
        if custom { filter.trim() } else { "" }.into(),
    );
    set("mpvConf", Text("", MAX_CONF).read(of("mpvConf")));
    let picture = of("picture");
    let values = PICTURE.map(|(key, limit)| Whole(0, -limit, limit).read(&picture[key]));
    set("picture", Value::Array(values.into()));
    let categories = match of("sponsorCategories") {
        Value::Array(_) => {
            let mut list: Vec<&str> = Vec::new();
            for c in strings(of("sponsorCategories")) {
                if SPONSORS.contains(&c) && !list.contains(&c) {
                    list.push(c);
                }
            }
            list
        }
        _ => SPONSORS[..3].to_vec(),
    };
    set("sponsorCategories", categories.into());
    set(
        "castFormats",
        entries(of("castFormats"), |f| CAST_FORMATS.contains(&f)),
    );
    set(
        "videoOrders",
        entries(of("videoOrders"), |o| VIDEO_ORDERS.contains(&o)),
    );
    let mut reversed: Vec<&str> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in strings(of("reversedPlaylists")) {
        if !id.is_empty() && seen.insert(id) {
            reversed.push(id);
        }
    }
    set("reversedPlaylists", reversed.into());
    let speeds = speed_list(
        of("speeds")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64),
    );
    let speeds = if speeds.is_empty() {
        SPEEDS.to_vec()
    } else {
        speeds
    };
    set("speeds", speeds.into());
    let shortcuts = match of("shortcutKeys") {
        keys @ Value::Object(_) => keys.to_string(),
        _ => String::new(),
    };
    set("shortcuts", shortcuts.into());
    for key in ["pipedServer", "invidiousServer"] {
        let address = Relays::normalize(of(key).as_str().unwrap_or("").to_owned());
        set(key, address.unwrap_or_default().into());
    }
    let comments = !of("focusHideComments").as_bool().unwrap_or(false);
    set("showComments", comments.into());
    set("danmaku", danmaku(of("danmaku")));
    set(
        "caRestrict",
        of("caRestrict").as_str().unwrap_or("off").into(),
    );
    out
}

/// The app's settings in the stored form (the keys of `preferences`).
fn stored(mut app: Map<String, Value>) -> Map<String, Value> {
    let mut take = |key: &str| app.remove(key).unwrap_or(Value::Null);
    let look = take("subtitleLook");
    let normalization = take("normalization");
    let custom = take("customAudioFilter");
    let picture = take("picture");
    let comments = take("showComments");
    let shortcuts = take("shortcuts");
    let chosen = take("codecsChosen");
    let language = take("translateLanguage");
    for (key, name, _) in look_rules() {
        app.insert(key.to_owned(), look[name].clone());
    }
    let filter = match custom.as_str() {
        Some("") | None => normalization,
        _ => custom,
    };
    app.insert("audioFilter".to_owned(), filter);
    let moved = PICTURE.iter().enumerate().filter_map(|(i, (key, _))| {
        let value = &picture[i];
        (value.as_f64()? != 0.0).then(|| ((*key).to_owned(), value.clone()))
    });
    app.insert("picture".to_owned(), Value::Object(moved.collect()));
    let hidden = comments.as_bool() == Some(false);
    app.insert("focusHideComments".to_owned(), hidden.into());
    let keys = shortcuts.as_str().map(object).unwrap_or_default();
    app.insert("shortcutKeys".to_owned(), Value::Object(keys));
    if chosen.as_bool() != Some(true) {
        app.remove("disabledCodecs");
    }
    app.insert("translateLanguageV2".to_owned(), language);
    if let Some(Value::Object(danmaku)) = app.get_mut("danmaku") {
        danmaku.insert("version".to_owned(), 4.into());
    }
    app
}

/// The settings [kept] stores with what is missing or wrong put right, as
/// they are stored; nothing else is changed.
pub(crate) fn checked(kept: &str) -> String {
    let mut app = read(&object(kept), false);
    let translation = Config::from_json(&app["translation"]);
    app.insert("translation".to_owned(), translation.to_json());
    Value::Object(stored(app)).to_string()
}

/// Hands [app] to the parts that use the settings, and keeps in it what they
/// made of them.
fn hand_over(app: &mut Map<String, Value>) {
    let value = |key: &str| app.get(key).cloned().unwrap_or(Value::Null);
    let text = |key: &str| value(key).as_str().unwrap_or("").to_owned();
    let flag = |key: &str| value(key).as_bool().unwrap_or(false);
    let number = |key: &str| value(key).as_f64().unwrap_or(0.0);
    let list = |key: &str| -> Vec<String> { strings(&value(key)).map(str::to_owned).collect() };
    let look = value("subtitleLook");
    let part = |name: &str| look[name].as_f64().unwrap_or(0.0);
    let font = look["font"].as_str().unwrap_or("").to_owned();
    let styled = SubtitleStyle::set(
        font,
        part("scale"),
        part("color"),
        part("opacity"),
        part("position"),
        part("border"),
        look["background"] == true,
        look["bold"] == true,
    );
    SubtitleStyle::set_libass(flag("libassSubtitles"));
    SubtitleStyle::set_second(number("secondaryScale"));
    SubtitleStyle::set_second_look(
        text("secondaryFont"),
        number("secondaryColor"),
        number("secondaryOpacity"),
    );
    Account::set_sign_in_when_blocked(flag("signInWhenBlocked"));
    let device = AudioOutput::set(text("audioDevice"));
    let translation = value("translation");
    if translation.is_object() {
        Translate::configure(translation.to_string());
    }
    Network::set_security(
        text("dnsServer"),
        text("dnsCustomUrl"),
        text("certificateRoots"),
        text("postQuantum"),
    );
    let level = Some(text("caRestrict"))
        .filter(|l| Network::restrict_levels().contains(l))
        .unwrap_or_else(|| "off".to_owned());
    let countries = Network::set_restrict(level.clone(), text("caRestrictCustom"));
    if !Network::set_proxy(text("proxyMode"), text("proxyAddress")) {
        Network::set_proxy("system".to_owned(), String::new());
    }
    Playback::set(
        text("hwdec"),
        text("scale"),
        flag("deband"),
        text("normalization"),
    );
    Playback::set_upscaling(text("upscaling"));
    Playback::set_cache_mode(text("cacheMode"));
    Network::set_ip_version(text("ipVersion"));
    Relays::set(
        text("playbackSourceV2"),
        text("pipedServer"),
        text("invidiousServer"),
        flag("relayFallback"),
    );
    Filters::set_vertical(text("feedVertical"));
    Formats::set(
        text("strategy"),
        text("batteryStrategy"),
        !flag("codecsChosen"),
        list("disabledCodecs"),
        text("audioQuality"),
        text("hdr"),
    );
    Playback::set_more(
        flag("interpolation"),
        text("videoSync"),
        number("volumeMax"),
        number("cacheSeconds"),
        number("cacheMemoryMb"),
    );
    let conf = PlayerTuning::set(
        text("mpvConf"),
        text("customAudioFilter"),
        number("autosync"),
        text("directRendering"),
        flag("mixWithOthers"),
    );
    let picture = value("picture");
    let levels = picture.as_array().into_iter().flatten();
    let adjusted = PlayerTuning::adjust(
        levels.filter_map(Value::as_f64).collect(),
        number("audioDelayMs"),
    );
    if !styled {
        app.remove("subtitleLook");
    }
    if !device {
        app.remove("audioDevice");
    }
    if !adjusted {
        app.insert("picture".to_owned(), json!([0, 0, 0, 0, 0]));
    }
    app.insert("caRestrict".to_owned(), level.into());
    app.insert(
        "restrictedCountries".to_owned(),
        countries.unwrap_or_default().into(),
    );
    app.insert(
        "translation".to_owned(),
        Value::Object(object(&Translate::config())),
    );
    let rejected: Vec<Value> = conf
        .rejected
        .iter()
        .map(|r| json!({"line": r.line, "problem": r.problem}))
        .collect();
    app.insert(
        "confCheck".to_owned(),
        json!({"options": conf.options, "rejected": rejected}),
    );
}

/// The settings kept across runs.
#[module]
pub struct Preferences;

#[module]
impl Preferences {
    /// The defaults in the app's form, as JSON; nothing else is changed.
    pub fn defaults() -> String {
        Value::Object(read(&Map::new(), false)).to_string()
    }

    /// Reads the settings [kept] stores (on a TV with [tv]), hands them to
    /// the parts that use them and gives them in the app's form, with
    /// `restrictedCountries`, `confCheck` and, when the system's captions
    /// turned subtitles on the first time, `captionsSeen`, as JSON.
    pub fn take(kept: String, tv: bool) -> String {
        let mut app = read(&object(&kept), tv);
        // Closed captions turned on in the system turn subtitles on the first
        // time the app sees it (`_followSystemCaptions`).
        if app["systemCaptionsSeen"] == false && SystemSettings::access().captions {
            app.insert("systemCaptionsSeen".to_owned(), true.into());
            if app["subtitleMode"] == "off" {
                app.insert("subtitleMode".to_owned(), "always".into());
            }
            app.insert("captionsSeen".to_owned(), true.into());
        }
        hand_over(&mut app);
        Value::Object(app).to_string()
    }

    /// The app's settings [app] (JSON) as they are stored.
    pub fn stored(app: String) -> String {
        Value::Object(stored(object(&app))).to_string()
    }

    /// The stored form of [app] with every player setting left out, so that
    /// [take] puts back its default.
    pub fn without_player(app: String) -> String {
        let mut kept = stored(object(&app));
        kept.retain(|key, _| !PLAYER_KEYS.contains(&key.as_str()));
        Value::Object(kept).to_string()
    }

    /// Whether Settings may choose [value] for the number [key].
    pub fn accepts(key: String, value: f64) -> bool {
        let narrower = match key.as_str() {
            "seekSeconds" => Some(1.0..=30.0),
            "longSeekSeconds" => Some(5.0..=120.0),
            "volumeStep" => Some(1.0..=20.0),
            _ => None,
        };
        narrower.is_none_or(|range| range.contains(&value))
            && RULES
                .iter()
                .find(|(name, _)| *name == key)
                .is_some_and(|(_, rule)| rule.read(&value.into()).as_f64() == Some(value))
    }

    /// How wide the column beside the video is on a watch page [page] wide,
    /// in points: the [kept] width with how far its edge was [dragged]
    /// towards wider.
    pub fn side_width(kept: f64, dragged: f64, page: f64) -> f64 {
        side_width(kept + dragged, page)
    }

    /// The danmaku settings [raw] (JSON) holds, with what is missing or out of
    /// range put right.
    pub fn danmaku(raw: String) -> String {
        danmaku(&serde_json::from_str(&raw).unwrap_or(Value::Null)).to_string()
    }

    /// Whether the player takes [speed].
    pub fn usable_speed(speed: f64) -> bool {
        usable_speed(speed)
    }

    /// [speeds] with [speed], rounded to hundredths, added; none when it is
    /// not a usable speed.
    pub fn add_speed(speeds: Vec<f64>, speed: f64) -> Option<Vec<f64>> {
        let speed = (speed * 100.0).round() / 100.0;
        usable_speed(speed).then(|| speed_list(speeds.into_iter().chain([speed])))
    }

    /// The dub's language: the first subtitle's [subtitle] language, else
    /// the [shown] one, the
    /// interface's; empty for the original sound (`dubLanguage`).
    pub fn dub_language(dubbed: String, subtitle: String, shown: String) -> String {
        if dubbed == "original" {
            return String::new();
        }
        let tag = if subtitle == "interface" {
            shown
        } else {
            subtitle
        };
        tag.split('-').next().unwrap_or_default().to_owned()
    }

    /// Whether turning off the codecs [disabled] is a choice of the user's
    /// own, not the same as Lumtub's [automatic] one.
    pub fn own_codecs(disabled: Vec<String>, automatic: Vec<String>) -> bool {
        disabled.len() != automatic.len() || disabled.iter().any(|c| !automatic.contains(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(kept: Value) -> Map<String, Value> {
        read(&object(&kept.to_string()), false)
    }

    /// The three settings files as the Flutter app writes them untouched
    /// (`toJson` of its defaults, 0.2.95).
    const FLUTTER_DEFAULTS: [(&str, &str); 3] = [
        (
            "preferences.json",
            include_str!("../testdata/flutter-defaults/preferences.json"),
        ),
        (
            "player_settings.json",
            include_str!("../testdata/flutter-defaults/player_settings.json"),
        ),
        (
            "appearance.json",
            include_str!("../testdata/flutter-defaults/appearance.json"),
        ),
    ];

    #[test]
    fn the_flutter_apps_untouched_settings_come_over_as_this_apps_defaults() {
        use lumtub_settings::flutter_settings::import;
        let dir = std::env::temp_dir().join(format!("flutter-defaults-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the test's folder is made");
        for (name, text) in FLUTTER_DEFAULTS {
            std::fs::write(dir.join(name), text).expect("the test's file is written");
        }
        let writes = import(&dir, &crate::explore::FLUTTER_NAMES);
        let _ = std::fs::remove_dir_all(&dir);
        let entry = |key: &str| {
            let (_, text) = writes.iter().find(|(k, _)| *k == key).expect(key);
            text.clone()
        };
        let theirs = read(&object(&entry("preferences")), false);
        for (key, ours) in read(&Map::new(), false) {
            // Their file spells out the translation service and an empty
            // set of keys; both read as this app's own.
            if key != "translation" && key != "shortcuts" {
                assert_eq!(theirs[&key], ours, "{key}");
            }
        }
        assert_eq!(theirs["translation"]["service"], "google");
        let same = |theirs: String, ours: String| assert_eq!(object(&theirs), object(&ours));
        same(
            crate::looks::Looks::read(entry("looks")),
            crate::looks::Looks::read(String::new()),
        );
        assert_eq!(
            Filters::parse(entry("filters")),
            Filters::parse(String::new())
        );
        use crate::appearance::Appearance;
        same(
            Appearance::warm(entry("warmLight")),
            Appearance::warm(String::new()),
        );
        same(
            Appearance::dark(entry("themeMode")),
            Appearance::dark(String::new()),
        );
        same(
            Appearance::accent(entry("accent")),
            Appearance::accent(String::new()),
        );
        assert_eq!(entry("skin"), "mint");
        assert_eq!(entry("font"), "auto");
        assert_eq!(entry("language"), "system");
        assert_eq!(entry("appIcon"), "classic");
        assert_eq!(
            crate::explore::Explore::kept(entry("exploreFilters")),
            crate::explore::Explore::kept(String::new())
        );
    }

    #[test]
    fn what_is_missing_or_wrong_takes_its_default() {
        let app = of(json!({"hdr": "no", "autoPlay": 1, "defaultQuality": 999}));
        assert_eq!(app["hdr"], "auto");
        assert_eq!(app["autoPlay"], true);
        assert_eq!(app["defaultQuality"], 0.0);
        assert_eq!(app["subtitleMode"], "off");
        assert_eq!(app["showComments"], true);
        assert_eq!(
            app["sponsorCategories"],
            json!(["sponsor", "selfpromo", "interaction"])
        );
        assert_eq!(read(&object("not json"), true)["learningMode"], false);
    }

    #[test]
    fn numbers_are_cut_to_their_range_as_the_flutter_app_does() {
        let app = of(json!({
            "seekSeconds": 99, "volumeStep": 0, "cacheSeconds": 0, "cacheMemoryMb": 5000,
            "picture": {"brightness": 90, "hue": -3},
            "subtitleScale": 9, "subtitleColor": -1,
        }));
        assert_eq!(app["seekSeconds"], 60);
        assert_eq!(app["volumeStep"], 1);
        assert_eq!(app["cacheSeconds"], 60);
        assert_eq!(app["cacheMemoryMb"], 1024);
        assert_eq!(app["picture"], json!([50, 0, 0, 0, -3]));
        assert_eq!(app["subtitleLook"]["scale"], 3.0);
        assert_eq!(app["subtitleLook"]["color"], 0xff_ffff);
    }

    #[test]
    fn the_side_column_keeps_its_limits_and_the_videos_room() {
        // Untouched it is as wide as in the Flutter app.
        assert_eq!(side_width(SIDE_WIDTH, 1080.0), 400.0);
        assert_eq!(side_width(SIDE_WIDTH, 2560.0), 400.0);
        assert_eq!(Preferences::side_width(400.0, 100.0, 1600.0), 500.0);
        assert_eq!(Preferences::side_width(400.0, -30.4, 1600.0), 370.0);
        // Its limits.
        assert_eq!(side_width(100.0, 1600.0), 320.0);
        assert_eq!(side_width(900.0, 1600.0), 640.0);
        // A narrow page keeps the video's room, a kept width is cut there
        // only while the page is narrow.
        assert_eq!(side_width(600.0, 1080.0), 520.0);
        assert_eq!(side_width(600.0, 700.0), 320.0);
        assert_eq!(side_width(f64::NAN, 1600.0), 400.0);
        assert_eq!(side_width(500.0, f64::NAN), 500.0);
        assert_eq!(side_width(f64::INFINITY, f64::INFINITY), 400.0);
        assert_eq!(of(json!({"sidePanelWidth": 5000}))["sidePanelWidth"], 640);
        assert_eq!(of(json!({}))["sidePanelWidth"], 400);
    }

    #[test]
    fn older_forms_are_read() {
        let app = of(json!({"subtitlesOn": true, "translateLanguage": "zh-CN"}));
        assert_eq!(app["subtitleMode"], "always");
        assert_eq!(app["translateLanguage"], "");
        let old = json!({"size": 44, "seconds": 12, "version": 2});
        assert_eq!(danmaku(&old)["size"], 52.0);
        assert_eq!(danmaku(&old)["seconds"], 16.0);
        let new = json!({"size": 44, "seconds": 12, "version": 4});
        assert_eq!(danmaku(&new)["size"], 44.0);
        assert_eq!(danmaku(&new)["seconds"], 12.0);
        // Shared with the Flutter app as it writes it: what only this app
        // has is kept beside it.
        assert!(danmaku(&json!({"merge": true})).get("merge").is_none());
        assert_eq!(of(json!({}))["danmakuMerge"], false);
    }

    #[test]
    fn the_stored_form_reads_back_the_same() {
        let kept = json!({
            "audioFilter": "lavfi=[volume=2]", "focusHideComments": true,
            "disabledCodecs": ["vp9"], "shortcutKeys": {"mute": []},
            "picture": {"gamma": 4}, "speeds": [2, 1, 2, 9],
        });
        let app = of(kept);
        assert_eq!(app["speeds"], json!([1.0, 2.0]));
        let again = stored(app.clone());
        assert_eq!(again["audioFilter"], "lavfi=[volume=2]");
        assert_eq!(again["focusHideComments"], true);
        assert_eq!(again["picture"], json!({"gamma": 4}));
        assert_eq!(read(&again, false), app);
        assert!(!stored(of(json!({}))).contains_key("disabledCodecs"));
    }

    #[test]
    fn player_defaults_leave_the_rest() {
        let app = Value::Object(of(json!({"hdr": "sdr", "autoFullscreen": true})));
        let left = object(&Preferences::without_player(app.to_string()));
        assert!(!left.contains_key("hdr"));
        assert_eq!(left["autoFullscreen"], true);
    }

    #[test]
    fn only_offered_numbers_and_speeds_are_chosen() {
        assert!(Preferences::accepts("seekSeconds".into(), 30.0));
        assert!(!Preferences::accepts("seekSeconds".into(), 31.0));
        assert!(!Preferences::accepts("longSeekSeconds".into(), 4.0));
        assert!(!Preferences::accepts("autosync".into(), 2.5));
        assert_eq!(
            Preferences::add_speed(vec![1.0], 1.104),
            Some(vec![1.0, 1.1])
        );
        assert_eq!(Preferences::add_speed(vec![1.0], 7.0), None);
    }
}
