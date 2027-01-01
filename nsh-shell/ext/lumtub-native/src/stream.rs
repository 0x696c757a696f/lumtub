//! What the player plays: the core's quick start (`lumtub_extractor::quick`,
//! YouTube's `/player` answer for a client whose addresses need no
//! JavaScript) with the formats the core's playback rules pick.
//!
//! Stream addresses stay in Rust: TSX gets a numbered [Playable] and hands
//! its number to the player component, which looks the addresses up here.
//! They are never logged or written to disk (SECURE-CODING rule 25,
//! PERFORMANCE.md section 4).

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumtub_extractor::quick;
use lumtub_player::format_policy::{Hdr, Settings};
use lumtub_player::resolved::{self, Lost};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::storyboard::{self, Storyboard};
use crate::subtitles;

/// How many resolved videos are kept for the player; the oldest goes first.
const KEPT: usize = 8;

// Read by the player, which is Windows-only so far.
#[cfg_attr(not(windows), allow(dead_code))]
/// How long a resolved address is used. YouTube's last about six hours;
/// the player asks again after this, well inside that.
const FRESH: Duration = Duration::from_secs(4 * 60 * 60);

/// A video ready for the player.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Playable {
    /// What the player's `source` prop takes.
    pub source: f64,
    /// The title from YouTube's answer.
    pub title: String,
    /// The picture's height, such as 1080.
    pub height: f64,
    /// The video codec, such as `avc1.640028`.
    pub codec: String,
    /// The length in seconds, when given.
    pub seconds: Option<f64>,
    /// The heights this video can be played at here, tallest first, for
    /// the quality menu.
    pub qualities: Vec<Quality>,
    /// "Most replayed" as an SVG picture to lay above the progress bar
    /// (`_HeatPainter`); empty for a video without one.
    pub heatmap: String,
    /// The frames the seek bar previews; none for a video without them.
    pub storyboard: Option<Storyboard>,
    /// The subtitles, in the order the menu lists them; the player's
    /// `subtitle` command takes a place in this list.
    pub subtitles: Vec<Subtitle>,
    /// The language spoken, as far as YouTube's answer tells; empty when it
    /// does not.
    pub language: String,
    /// The languages the sound comes in, the original first; empty when
    /// the video has one.
    pub audio_languages: Vec<AudioLanguage>,
    /// It holds no picture: a download of the sound alone.
    pub sound_only: bool,
    /// What to say as it opens, a message: its download or its tallest
    /// picture is in a codec the playback rules disable, or YouTube only
    /// gave it to the account. Empty for nothing.
    pub note: String,
    /// It has heights above 1080p, which only decode in software here
    /// (`_tellSoftwareQuality`).
    pub software: bool,
}

/// One language of a video's sound, for the audio track menu.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AudioLanguage {
    /// What `YouTube.resolve` takes: `en`, `es-US`, `en-desc`.
    pub code: String,
    /// The language subtag, to name it by.
    pub base: String,
    /// The rest of the code (a region), empty for none.
    pub region: String,
    /// `original`, `dub`, `auto`, `described`, or empty.
    pub kind: String,
    /// The one these addresses were picked for.
    pub selected: bool,
}

/// The sound languages of `info`, the one `wanted` picks marked
/// (`_chosenLanguage`): that code or one beginning with it, `desc` for any
/// described one, else the original.
fn audio_languages(info: &Value, wanted: &str) -> Vec<AudioLanguage> {
    let tracks = resolved::audio_tracks(info);
    let wanted = wanted.to_lowercase();
    let described = wanted.contains("desc");
    let asked = match wanted.as_str() {
        "" => None,
        "desc" => tracks.iter().position(|t| t.kind == "described"),
        _ => tracks
            .iter()
            .position(|t| t.language.to_lowercase() == wanted)
            .or_else(|| {
                tracks.iter().position(|t| {
                    t.language.to_lowercase().starts_with(&wanted)
                        && (described || t.kind != "described")
                })
            }),
    };
    let selected = asked
        .or_else(|| tracks.iter().position(|t| t.kind == "original"))
        .unwrap_or(0);
    tracks
        .into_iter()
        .enumerate()
        .map(|(i, track)| {
            let mut parts = track.language.split('-').filter(|p| *p != "desc");
            let base = parts.next().unwrap_or_default().to_owned();
            let region = parts.collect::<Vec<_>>().join("-");
            AudioLanguage {
                code: track.language,
                base,
                region,
                kind: track.kind.to_owned(),
                selected: i == selected,
            }
        })
        .collect()
}

/// A subtitle the menu offers; its address stays on the Rust side.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Subtitle {
    /// The language tag, such as `zh-Hans`.
    pub language: String,
    /// YouTube's name for it, for a language without a name here.
    pub name: String,
    /// `uploaded`, `automatic` (captions in the language spoken),
    /// `translated` or `speech` (made by 语音识别).
    pub kind: String,
}

/// The menu's subtitles and their addresses, in the same order.
pub(crate) fn split(tracks: Vec<subtitles::Track>) -> (Vec<Subtitle>, Vec<String>) {
    tracks
        .into_iter()
        .map(|t| {
            (
                Subtitle {
                    language: t.language,
                    name: t.name,
                    kind: t.kind.as_str().to_owned(),
                },
                t.url,
            )
        })
        .unzip()
}

/// A height the quality menu offers.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Quality {
    pub height: f64,
    /// As the Flutter app labels it (lib/video_codec.dart `heightLabel`):
    /// "1080P", "1080P60".
    pub label: String,
}

/// The heights [info] offers in a codec [settings] allows, tallest first,
/// with their frame rates above 30 in the label, and what the disabled
/// codecs keep from playing.
fn qualities(info: &Value, settings: &Settings) -> (Vec<Quality>, Option<Lost>) {
    let summary = resolved::summary(
        info,
        &resolved::Ask {
            disabled: settings.disabled.clone(),
            cap: settings.max_height,
            fetched: 0,
            extras: false,
        },
    );
    let qualities = summary
        .heights
        .iter()
        .map(|&height| {
            let fps = summary.frame_rates.get(&height).copied().unwrap_or(0);
            let named = short_side(info, height);
            Quality {
                height: f64::from(height),
                label: if fps > 30 {
                    format!("{named}P{fps}")
                } else {
                    format!("{named}P")
                },
            }
        })
        .collect();
    (qualities, summary.lost)
}

/// The size a picture [height] lines tall is named by (lib/video_codec.dart
/// `shortSide`): a vertical one goes by its width, taken as the usual size
/// within 4 % of it.
fn short_side(info: &Value, height: u32) -> u32 {
    let width = info["formats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["height"].as_u64() == Some(u64::from(height)))
        .find_map(|f| f["width"].as_u64())
        .and_then(|w| u32::try_from(w).ok())
        .filter(|w| *w > 0 && *w < height);
    let Some(width) = width else {
        return height;
    };
    [144, 240, 360, 480, 720, 1080, 1440, 2160, 4320]
        .into_iter()
        .find(|usual: &u32| usual.abs_diff(width) * 25 <= *usual)
        .unwrap_or(width)
}

/// That the tallest picture is in codecs the rules disable.
fn lost_note(lost: &Lost) -> String {
    let codecs: Vec<&str> = lost.codecs.iter().map(|c| c.label()).collect();
    crate::youtube::message(
        "This video's {0}p is only in {1}, which is disabled; playing {2}p",
        &[
            &lost.height.to_string(),
            &codecs.join(" / "),
            &lost.playing.to_string(),
        ],
    )
}

// Read by the player, which is Windows-only so far.
#[cfg_attr(not(windows), allow(dead_code))]
/// The addresses of one resolved video.
#[derive(Clone)]
pub(crate) struct Addresses {
    /// The video's id, so that it can be resolved again after a failure;
    /// empty when it cannot.
    pub(crate) id: String,
    pub(crate) video: String,
    /// None for a single file that holds both (a local test video).
    pub(crate) audio: Option<String>,
    pub(crate) user_agent: String,
    /// libmpv's `http-proxy` for these addresses; none goes directly.
    pub(crate) proxy: Option<String>,
    /// The subtitles' addresses, in [Playable::subtitles]' order.
    pub(crate) subtitles: Vec<String>,
    /// The file of the video's speech recognition subtitle, the one place after the
    /// others in the list.
    pub(crate) speech: Option<String>,
    /// YouTube's measured loudness of the video, for volume balance.
    pub(crate) loudness: Option<f64>,
    /// The seek bar's preview frames, found by `Storyboards.tile`.
    pub(crate) storyboard: Option<Storyboard>,
    /// A live stream's addresses; `video` is its HLS or split picture.
    pub(crate) live: Option<lumtub_player::playback_relay::Live>,
    /// A live stream that has just ended, played from its fragments.
    pub(crate) ended: Option<lumtub_player::playback_relay::Ended>,
}

impl Addresses {
    /// Whether `video` is a file on this device, which does not expire.
    pub(crate) fn local(&self) -> bool {
        self.live.is_none() && !self.video.contains("://")
    }

    /// The address of subtitle [index] of [Playable::subtitles].
    pub(crate) fn subtitle(&self, index: usize) -> Option<String> {
        self.subtitles.get(index).cloned().or_else(|| {
            crate::speech::address(
                self.speech.as_deref()?,
                index.checked_sub(self.subtitles.len())?,
            )
        })
    }
}

// Read by the player, which is Windows-only so far.
#[cfg_attr(not(windows), allow(dead_code))]
struct Kept {
    number: u64,
    made: Instant,
    addresses: Addresses,
}

struct Store {
    next: u64,
    kept: VecDeque<Kept>,
}

/// The resolved videos, newest last. Locked only for a lookup or an
/// insert, never across an await.
static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
    Mutex::new(Store {
        next: 1,
        kept: VecDeque::new(),
    })
});

/// Keeps [addresses] and gives the number the player asks with.
pub(crate) fn keep(addresses: Addresses) -> u64 {
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let number = store.next;
    store.next += 1;
    if store.kept.len() >= KEPT {
        store.kept.pop_front();
    }
    store.kept.push_back(Kept {
        number,
        made: Instant::now(),
        addresses,
    });
    number
}

/// Keeps [path] as the speech recognition subtitle of the video kept under [number],
/// the place after the others; false when the video is unknown or too old.
pub(crate) fn set_speech(number: u64, path: String) -> bool {
    let mut store = STORE.lock().expect("lock poisoned by a panic");
    let kept = store
        .kept
        .iter_mut()
        .find(|k| k.number == number && (k.addresses.local() || k.made.elapsed() < FRESH));
    kept.map(|k| k.addresses.speech = Some(path)).is_some()
}

// Read by the player, which is Windows-only so far.
#[cfg_attr(not(windows), allow(dead_code))]
/// The addresses kept under [number], none when unknown or too old.
pub(crate) fn addresses(number: u64) -> Option<Addresses> {
    let store = STORE.lock().expect("lock poisoned by a panic");
    store
        .kept
        .iter()
        .find(|k| k.number == number && (k.addresses.local() || k.made.elapsed() < FRESH))
        .map(|k| k.addresses.clone())
}

/// The playback rules for a display of [width] x [height] physical
/// pixels: the automatic cap of format_policy.rs (the tallest 16:9 picture
/// it shows, 1080p until VP9 or AV1 is verified in hardware), as the app
/// applies it.
pub(crate) fn settings(width: u32, height: u32, chosen: u32) -> Settings {
    let mut settings = Settings {
        displays: if width > 0 && height > 0 {
            vec![[width, height]]
        } else {
            Vec::new()
        },
        ..Settings::default()
    };
    crate::formats::apply(&mut settings, chosen);
    // A chosen cap gives way to the automatic one where the policy says so
    // (on battery with the low resource strategy).
    settings.max_height = chosen;
    settings.max_height = match settings.display_height() {
        0 => chosen,
        cap => cap,
    };
    settings
}

/// Logs which dynamic range [info] plays for video [id] and which HDR
/// versions it offered (lib/dynamic_range.dart `rangeChoice`).
pub(crate) fn log_range(id: &str, info: &Value, settings: &Settings) {
    let listed = |key: &str| {
        info.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let picture = |f: &&Value| f["vcodec"].as_str().is_some_and(|c| c != "none");
    let hdr = |f: &&Value| f["dynamic_range"].as_str().is_some_and(|r| r != "SDR");
    let named = |f: &Value| {
        format!(
            "{} {}p {} {}",
            f["format_id"].as_str().unwrap_or("?"),
            f["height"].as_u64().unwrap_or(0),
            f["vcodec"].as_str().unwrap_or("?"),
            f["dynamic_range"].as_str().unwrap_or("range unknown")
        )
    };
    let picked = listed("requested_formats").find(picture).map(named);
    let offered = listed("formats").filter(picture).filter(hdr).count();
    let setting = match settings.hdr {
        Hdr::Auto => "auto",
        Hdr::Sdr => "sdr",
        Hdr::Hdr => "hdr",
    };
    crate::app_info!(
        "Range of {id}: picked {}; {offered} HDR versions offered; setting {setting}, strategy {}{}, height cap {}p",
        picked.as_deref().unwrap_or("no picture"),
        crate::formats::strategy(),
        if settings.battery { " on battery" } else { "" },
        settings.max_height
    );
}

/// The two formats [info] (the core's yt-dlp-shaped answer) asks for, as a
/// [Playable] without its number and the addresses; none when it does not
/// hold a video and an audio format with plain addresses.
pub(crate) fn pick(info: &Value, settings: &Settings) -> Option<(Playable, Addresses)> {
    crate::scrobble::note_music(info);
    let formats = info.get("requested_formats").and_then(Value::as_array);
    fn url(format: &Value) -> Option<&str> {
        format
            .get("url")?
            .as_str()
            .filter(|u| u.starts_with("https://"))
    }
    let live = lumtub_player::playback_relay::live(info, settings);
    let ended = lumtub_player::playback_relay::ended(info);
    // Without the fragments its addresses never get past the first seconds.
    if ended.is_none() && lumtub_player::resolved::post_live(info) {
        return None;
    }
    let video = formats
        .into_iter()
        .flatten()
        .find(|f| f.get("acodec").and_then(Value::as_str) == Some("none"));
    let audio = formats
        .into_iter()
        .flatten()
        .find(|f| f.get("vcodec").and_then(Value::as_str) == Some("none"));
    // A live stream may be one HLS stream with picture and sound together.
    if live.is_none() && (video.is_none() || audio.is_none()) {
        return None;
    }
    let user_agent = info
        .pointer("/http_headers/User-Agent")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (menu, subtitle_urls) = split(subtitles::with_offers(subtitles::from_info(info)));
    let (qualities, lost) = qualities(info, settings);
    let playable = Playable {
        source: 0.0,
        title: info
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect(),
        height: video
            .and_then(|v| v.get("height"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        codec: video
            .and_then(|v| v.get("vcodec"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        seconds: info.get("duration").and_then(Value::as_f64),
        software: qualities.iter().any(|q| q.height > 1080.0) && crate::formats::software_only(),
        qualities,
        note: lost.map_or_else(String::new, |lost| lost_note(&lost)),
        sound_only: false,
        heatmap: lumtub_player::resolved::heatmap(info)
            .map_or_else(String::new, |values| heat_svg(&values)),
        storyboard: storyboard::of(info),
        language: info
            .as_object()
            .map_or_else(String::new, |info| subtitles::language_spoken(info, &menu)),
        subtitles: menu,
        audio_languages: audio_languages(info, &settings.audio_language),
    };
    let addresses = Addresses {
        id: info
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        video: match &live {
            Some(l) => l.hls.clone().or_else(|| l.split.clone().map(|s| s.0))?,
            None => url(video?)?.to_owned(),
        },
        // Without HLS the split's sound goes with its picture.
        audio: match &live {
            Some(l) if l.hls.is_some() => l.hls_sound.clone(),
            Some(l) => l.split.as_ref().map(|s| s.1.clone()),
            None => Some(url(audio?)?.to_owned()),
        },
        user_agent: user_agent.to_owned(),
        proxy: None,
        subtitles: subtitle_urls,
        speech: None,
        loudness: None,
        storyboard: playable.storyboard.clone(),
        live,
        ended,
    };
    Some((playable, addresses))
}

/// [values] (0..1 over the video) as a soft curve with the area under it,
/// 1000 by 16 units, stretched to the bar it lies over; empty when flat.
fn heat_svg(values: &[f64]) -> String {
    let peak = values.iter().copied().fold(0.0, f64::max);
    let n = values.len();
    if n < 2 || peak <= 0.0 {
        return String::new();
    }
    let points: Vec<(f64, f64)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            (
                i as f64 / (n - 1) as f64 * 1000.0,
                16.0 - (v / peak).clamp(0.0, 1.0) * 15.0 - 1.0,
            )
        })
        .collect();
    let mut line = format!("M{:.1} {:.2}", points[0].0, points[0].1);
    for i in 1..n - 1 {
        let (x, y) = points[i];
        let (nx, ny) = points[i + 1];
        line.push_str(&format!(
            " Q{x:.1} {y:.2} {:.1} {:.2}",
            (x + nx) / 2.0,
            (y + ny) / 2.0
        ));
    }
    let (lx, ly) = points[n - 1];
    line.push_str(&format!(" L{lx:.1} {ly:.2}"));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 16" preserveAspectRatio="none"><path d="{line} L1000 16 L0 16 Z" fill="white" fill-opacity="0.14"/><path d="{line}" fill="none" stroke="white" stroke-opacity="0.3" stroke-width="1" vector-effect="non-scaling-stroke"/></svg>"#
    )
}

/// The primary screen in physical pixels, which caps the height picked;
/// `(0, 0)` (no cap from the screen) where it is not read yet.
pub(crate) fn screen() -> (u32, u32) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        // SAFETY: GetSystemMetrics takes a constant and reads no memory of ours.
        let (width, height) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        (width.max(0) as u32, height.max(0) as u32)
    }
    #[cfg(not(windows))]
    {
        (0, 0)
    }
}

/// [pick] for YouTube's `/player` answer [player] under [settings].
pub(crate) fn from_player(player: &Value, settings: &Settings) -> Option<(Playable, Addresses)> {
    from_start(player, quick::info(player, settings)?, settings)
}

/// [from_player] with what the core made of [player] in [info].
pub(crate) fn from_start(
    player: &Value,
    mut info: Value,
    settings: &Settings,
) -> Option<(Playable, Addresses)> {
    if let Some(text) = player.pointer("/videoDetails/shortDescription") {
        info["description"] = text.clone();
    }
    let (mut playable, mut addresses) = pick(&info, settings)?;
    (playable.subtitles, addresses.subtitles) =
        split(subtitles::with_offers(subtitles::from_player(player)));
    if let Some(info) = info.as_object() {
        playable.language = subtitles::language_spoken(info, &playable.subtitles);
    }
    addresses.loudness = crate::volume_balance::loudness_in(player);
    Some((playable, addresses))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn info() -> Value {
        json!({
            "title": "A video",
            "duration": 61,
            "http_headers": {"User-Agent": "UA"},
            "requested_formats": [
                {"url": "https://v.example/video", "vcodec": "avc1.640028", "acodec": "none", "height": 1080},
                {"url": "https://v.example/audio", "vcodec": "none", "acodec": "mp4a.40.2"}
            ]
        })
    }

    #[test]
    fn a_vertical_picture_is_named_by_its_width() {
        let info = serde_json::json!({"formats": [
            {"height": 1920, "width": 1080},
            {"height": 854, "width": 480},
            {"height": 720, "width": 1280},
        ]});
        assert_eq!(super::short_side(&info, 1920), 1080);
        assert_eq!(super::short_side(&info, 854), 480);
        assert_eq!(super::short_side(&info, 720), 720);
    }

    #[test]
    fn the_sound_languages_mark_the_one_asked_for() {
        let audio = |language: &str, note: &str| json!({"vcodec": "none", "acodec": "opus", "language": language, "format_note": note});
        let info = json!({"formats": [
            audio("es-US", "dubbed"),
            audio("en", "original (default)"),
            audio("en-desc", "descriptive"),
        ]});
        let chosen = |wanted: &str| {
            audio_languages(&info, wanted)
                .into_iter()
                .find(|t| t.selected)
                .map(|t| t.code)
        };
        assert_eq!(chosen("").as_deref(), Some("en"));
        assert_eq!(chosen("es").as_deref(), Some("es-US"));
        assert_eq!(chosen("desc").as_deref(), Some("en-desc"));
        assert_eq!(chosen("fr").as_deref(), Some("en"));
        let spanish = &audio_languages(&info, "")[1];
        assert_eq!(
            (spanish.base.as_str(), spanish.region.as_str()),
            ("es", "US")
        );
        assert!(audio_languages(&json!({"formats": [audio("en", "")]}), "").is_empty());
    }

    #[test]
    fn the_requested_formats_are_picked() {
        let (playable, addresses) = pick(&info(), &Settings::default()).expect("a pick");
        assert_eq!(playable.title, "A video");
        assert_eq!(playable.height, 1080.0);
        assert_eq!(playable.codec, "avc1.640028");
        assert_eq!(playable.seconds, Some(61.0));
        assert_eq!(addresses.video, "https://v.example/video");
        assert_eq!(addresses.audio.as_deref(), Some("https://v.example/audio"));
        assert_eq!(addresses.user_agent, "UA");
    }

    #[test]
    fn a_live_stream_that_just_ended_needs_its_fragments() {
        let mut info = info();
        info["live_status"] = json!("post_live");
        assert!(pick(&info, &Settings::default()).is_none());
        for format in info["requested_formats"].as_array_mut().expect("array") {
            let url = "https://rr1.googlevideo.com/a?live=1";
            format["url"] = json!(url);
            format["fragments"] = json!([{"url": format!("{url}&sq=0")}]);
        }
        let (_, addresses) = pick(&info, &Settings::default()).expect("a pick");
        assert_eq!(addresses.ended.expect("ended").streams.len(), 2);
        assert!(addresses.live.is_none());
    }

    #[test]
    fn plain_http_and_missing_parts_are_refused() {
        let mut plain = info();
        plain["requested_formats"][0]["url"] = json!("http://v.example/video");
        assert!(pick(&plain, &Settings::default()).is_none());
        let mut lone = info();
        lone["requested_formats"]
            .as_array_mut()
            .expect("array")
            .pop();
        assert!(pick(&lone, &Settings::default()).is_none());
        assert!(pick(&json!({}), &Settings::default()).is_none());
    }

    #[test]
    fn the_store_keeps_the_newest() {
        let first = keep(Addresses {
            id: String::new(),
            video: "https://v.example/0".into(),
            audio: None,
            user_agent: String::new(),
            proxy: None,
            subtitles: Vec::new(),
            speech: None,
            loudness: None,
            storyboard: None,
            live: None,
            ended: None,
        });
        for n in 1..=KEPT {
            keep(Addresses {
                id: String::new(),
                video: format!("https://v.example/{n}"),
                audio: None,
                user_agent: String::new(),
                proxy: None,
                subtitles: Vec::new(),
                speech: None,
                loudness: None,
                storyboard: None,
                live: None,
                ended: None,
            });
        }
        assert!(addresses(first).is_none());
        assert!(addresses(first + KEPT as u64).is_some());
    }

    #[test]
    fn most_replayed_is_a_curve_over_the_whole_bar() {
        assert!(heat_svg(&[0.0, 0.0]).is_empty());
        let svg = heat_svg(&[0.2, 1.0, 0.5]);
        assert!(
            svg.starts_with("<svg") && svg.contains("M0.0 12.00") && svg.contains("L1000.0 7.50")
        );
    }

    #[test]
    fn a_chosen_height_replaces_the_screens_cap() {
        assert_eq!(settings(1280, 720, 1080).max_height, 1080);
        assert!(addresses(u64::MAX).is_none());
    }

    #[test]
    fn a_1440p_screen_is_capped_at_1080p_without_modern_hardware_decoding() {
        let _held = crate::formats::TESTS.lock();
        let set = |automatic| {
            crate::formats::Formats::set(
                "auto".into(),
                "same".into(),
                automatic,
                vec![],
                "best".into(),
                "auto".into(),
            )
        };
        assert!(set(false));
        assert_eq!(settings(2560, 1440, 0).max_height, 1080);
        assert_eq!(settings(1280, 720, 0).max_height, 720);
        assert!(set(true));
        let automatic = settings(2560, 1440, 0);
        assert!(
            automatic
                .hardware
                .contains(&lumtub_player::format_policy::Codec::Vp9)
                || automatic
                    .disabled
                    .contains(&lumtub_player::format_policy::Codec::Vp9)
        );
    }
}
