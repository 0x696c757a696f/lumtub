//! Which of a video's streams plays when Lumtub picks them itself rather
//! than yt-dlp: a live stream above 1080p (split picture and sound), the
//! live HLS stream a phone hands libmpv, and the streams of a Piped or
//! Invidious server. The same rules as the yt-dlp expression of
//! format_policy.rs: disabled codecs never play, the height cap holds, and
//! the codec order breaks ties (see lib/live_split.dart and
//! lib/piped_streams.dart for the side that plays the picks).
//!
//! Every pick sorts the streams once: O(n log n) in their number.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::ffi::c_char;

use crate::format_policy::{Audio, Codec, Settings, Strategy};
use crate::taste::{give_json, outside};

/// The most formats one pick reads; a yt-dlp answer lists a few hundred.
const MAX_FORMATS: usize = 10_000;

/// The family of a codec name as yt-dlp, Piped or Invidious give it; a
/// value that is not text is read as its JSON text, as Dart's `toString`.
fn codec_of(value: Option<&Value>) -> Option<Codec> {
    match value? {
        Value::Null => None,
        Value::String(name) => Codec::of(name),
        other => Codec::of(&other.to_string()),
    }
}

fn allows(settings: &Settings, codec: Option<Codec>) -> bool {
    codec.is_none_or(|c| !settings.disabled.contains(&c))
}

/// A number in [format], 0 when it is missing or not one.
fn number(format: &Map<String, Value>, key: &str) -> f64 {
    format.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// The height of [format] when it is a whole number.
fn height(format: &Map<String, Value>) -> Option<i64> {
    format.get("height").and_then(Value::as_i64)
}

fn text<'a>(format: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    format.get(key).and_then(Value::as_str)
}

/// Whether [format]'s protocol starts with `m3u8`.
fn hls_protocol(format: &Map<String, Value>) -> bool {
    text(format, "protocol").is_some_and(|p| p.starts_with("m3u8"))
}

/// The last value of [key] in the query of [url], undecoded.
fn query_value<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let query = url.split_once('?')?.1;
    let query = query.split('#').next().unwrap_or("");
    query.split('&').rev().find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then_some(v)
    })
}

/// A live address answering one fragment per `sq`: plain HTTPS, no
/// manifest, no fragment list, `live=1`.
fn fragmented(format: &Map<String, Value>) -> bool {
    let Some(url) = text(format, "url") else {
        return false;
    };
    text(format, "protocol") == Some("https")
        && format.get("manifest_url").is_none_or(Value::is_null)
        && format.get("fragments").is_none_or(Value::is_null)
        && query_value(url, "live") == Some("1")
}

/// Orders the codecs by [Settings]' preference; one not in it comes last.
struct CodecRank(Vec<Codec>);

impl CodecRank {
    fn new(settings: &Settings) -> Self {
        CodecRank(settings.codec_order())
    }

    fn of(&self, codec: Option<Codec>) -> usize {
        codec
            .and_then(|c| self.0.iter().position(|&o| o == c))
            .unwrap_or(self.0.len())
    }
}

/// Taller first, then more frames a second, the preferred codec, and the
/// higher bitrate.
fn better_picture(a: &Map<String, Value>, b: &Map<String, Value>, rank: &CodecRank) -> Ordering {
    let height = |f: &Map<String, Value>| height(f).unwrap_or(0);
    height(b)
        .cmp(&height(a))
        .then_with(|| number(b, "fps").total_cmp(&number(a, "fps")))
        .then_with(|| {
            rank.of(codec_of(a.get("vcodec")))
                .cmp(&rank.of(codec_of(b.get("vcodec"))))
        })
        .then_with(|| number(b, "tbr").total_cmp(&number(a, "tbr")))
}

fn formats(info: &Value) -> Vec<(usize, &Map<String, Value>)> {
    info.get("formats")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .take(MAX_FORMATS)
                .enumerate()
                .filter_map(|(i, f)| Some((i, f.as_object()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// The positions in `info.formats` of the tallest live picture above
/// [above] within the cap in an allowed codec, and of the sound to join it
/// with (AAC, format 140, first, else the best); none when either is
/// missing or the cap is [above] or lower.
pub fn live_split(info: &Value, settings: &Settings, above: i64) -> Option<(usize, usize)> {
    let cap = i64::from(settings.max_height);
    if cap > 0 && cap <= above {
        return None;
    }
    let rank = CodecRank::new(settings);
    let all: Vec<_> = formats(info)
        .into_iter()
        .filter(|(_, f)| fragmented(f))
        .collect();
    let mut videos: Vec<_> = all
        .iter()
        .filter(|(_, f)| {
            let codec = codec_of(f.get("vcodec"));
            text(f, "acodec") == Some("none")
                && height(f).is_some_and(|h| h > above && (cap <= 0 || h <= cap))
                && codec.is_some()
                && allows(settings, codec)
        })
        .collect();
    videos.sort_by(|(_, a), (_, b)| better_picture(a, b, &rank));
    let mut audios: Vec<_> = all
        .iter()
        .filter(|(_, f)| {
            text(f, "vcodec") == Some("none") && text(f, "acodec").is_some_and(|a| a != "none")
        })
        .collect();
    audios.sort_by(|(_, a), (_, b)| {
        let aac = |f: &Map<String, Value>| text(f, "format_id") == Some("140");
        aac(b)
            .cmp(&aac(a))
            .then_with(|| number(b, "abr").total_cmp(&number(a, "abr")))
    });
    Some((videos.first()?.0, audios.first()?.0))
}

/// The best live HLS stream with picture and sound together.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Hls {
    /// The position in `info.formats`.
    Format(usize),
    /// yt-dlp's own pick, `info` itself, when the formats list has none.
    Info,
    /// Only the manifest's address is known.
    Manifest(String),
}

/// The live HLS stream with picture and sound within the cap in an allowed
/// codec, else the lowest one above the cap, else yt-dlp's own pick.
pub fn live_hls(info: &Value, settings: &Settings) -> Option<Hls> {
    let cap = i64::from(settings.max_height);
    let rank = CodecRank::new(settings);
    let muxed: Vec<_> = formats(info)
        .into_iter()
        .filter(|(_, f)| {
            hls_protocol(f)
                && text(f, "url").is_some()
                && text(f, "vcodec").is_some_and(|v| v != "none")
                && f.get("acodec") != Some(&Value::String("none".to_owned()))
                && allows(settings, codec_of(f.get("vcodec")))
        })
        .collect();
    let height = |f: &Map<String, Value>| height(f).unwrap_or(0);
    let mut candidates: Vec<_> = muxed
        .iter()
        .filter(|(_, f)| cap <= 0 || height(f) <= cap)
        .collect();
    if candidates.is_empty() {
        candidates = muxed
            .iter()
            .min_by_key(|(_, f)| height(f))
            .into_iter()
            .collect();
    }
    candidates.sort_by(|(_, a), (_, b)| better_picture(a, b, &rank));
    if let Some((at, _)) = candidates.first() {
        return Some(Hls::Format(*at));
    }
    let info_map = info.as_object()?;
    if text(info_map, "url").is_some() && hls_protocol(info_map) {
        return Some(Hls::Info);
    }
    text(info_map, "manifest_url").map(|m| Hls::Manifest(m.to_owned()))
}

/// Whether yt-dlp, asked with the live expression, would join an HLS
/// picture taller than the single stream [muxed_height] tall and above
/// 1080p with its sound.
pub fn taller_split_hls(info: &Value, settings: &Settings, muxed_height: i64) -> bool {
    let cap = i64::from(settings.max_height);
    if cap > 0 && cap <= 1080 {
        return false;
    }
    formats(info).into_iter().any(|(_, f)| {
        hls_protocol(f)
            && text(f, "acodec") == Some("none")
            && text(f, "vcodec").is_some_and(|v| v != "none")
            && allows(settings, codec_of(f.get("vcodec")))
            && height(f).is_some_and(|h| h > 1080 && h > muxed_height && (cap <= 0 || h <= cap))
    })
}

/// A Piped or Invidious video stream: its height, codec name and bitrate.
#[derive(Deserialize)]
pub struct RelayStream(pub i64, pub String, pub i64);

/// The video stream a Piped or Invidious video plays: the highest allowed
/// height within the cap (else the lowest there is) in the first preferred
/// codec that has one; with the quality strategy the best picture wins.
pub fn relay_video(streams: &[RelayStream], settings: &Settings) -> Option<usize> {
    let allowed: Vec<usize> = (0..streams.len())
        .filter(|&i| allows(settings, Codec::of(&streams[i].1)))
        .collect();
    let lowest = allowed.iter().map(|&i| streams[i].0).min()?;
    let limit = i64::from(settings.max_height);
    let mut within: Vec<usize> = allowed
        .iter()
        .copied()
        .filter(|&i| limit == 0 || streams[i].0 <= limit)
        .collect();
    if within.is_empty() {
        within = allowed
            .into_iter()
            .filter(|&i| streams[i].0 == lowest)
            .collect();
    }
    within.sort_by(|&a, &b| {
        streams[b]
            .0
            .cmp(&streams[a].0)
            .then(streams[b].2.cmp(&streams[a].2))
    });
    if settings.strategy != Strategy::Quality {
        for codec in settings.codec_order() {
            if let Some(&i) = within
                .iter()
                .find(|&&i| Codec::of(&streams[i].1) == Some(codec))
            {
                return Some(i);
            }
        }
    }
    within.first().copied()
}

/// The sound a Piped or Invidious video plays: the best bitrate within the
/// audio setting's limit (with a tenth to spare), else the lowest.
pub fn relay_audio(bitrates: &[i64], settings: &Settings) -> Option<usize> {
    let limit = match settings.audio {
        Audio::Best => None,
        Audio::Medium => Some(128_000.0),
        Audio::Low => Some(64_000.0),
    };
    let mut order: Vec<usize> = (0..bitrates.len()).collect();
    order.sort_by(|&a, &b| bitrates[b].cmp(&bitrates[a]));
    order
        .iter()
        .copied()
        .find(|&i| limit.is_none_or(|l| bitrates[i] as f64 <= l * 1.1))
        .or_else(|| order.last().copied())
}

/// The heights of the allowed video streams, tallest first, each once.
pub fn relay_heights(streams: &[RelayStream], settings: &Settings) -> Vec<i64> {
    let mut heights: Vec<i64> = streams
        .iter()
        .filter(|s| allows(settings, Codec::of(&s.1)))
        .map(|s| s.0)
        .collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    heights
}

/// What Dart asks (see [answer]).
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    Live {
        info: Value,
        settings: Settings,
    },
    Relay {
        settings: Settings,
        #[serde(default)]
        video: Vec<RelayStream>,
        #[serde(default)]
        audio: Vec<i64>,
    },
}

fn pair(split: Option<(usize, usize)>) -> Value {
    split.map_or(Value::Null, |(video, audio)| {
        serde_json::json!([video, audio])
    })
}

/// The answer to [request] as JSON, every pick for one video in one call
/// so the streams cross the FFI once:
/// - `live`: `{split, splitAny, hls, taller}`: the [live_split] positions
///   above 1080p and above 0 (`[video, audio]` or null), the [live_hls]
///   pick (`{format}`, `{info: true}`, `{manifest}` or null) and whether
///   [taller_split_hls] holds over it;
/// - `relay`: `{video, audio, heights}`.
///
/// `{}` when the request does not read.
pub fn answer(request: &str) -> Value {
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return serde_json::json!({});
    };
    match ask {
        Ask::Live { info, settings } => {
            let hls = live_hls(&info, &settings);
            let hls_height = match &hls {
                Some(Hls::Format(at)) => info["formats"][*at]["height"].as_i64().unwrap_or(0),
                Some(Hls::Info) => info["height"].as_i64().unwrap_or(0),
                _ => 0,
            };
            serde_json::json!({
                "split": pair(live_split(&info, &settings, 1080)),
                "splitAny": pair(live_split(&info, &settings, 0)),
                "hls": match hls {
                    Some(Hls::Format(at)) => serde_json::json!({ "format": at }),
                    Some(Hls::Info) => serde_json::json!({ "info": true }),
                    Some(Hls::Manifest(url)) => serde_json::json!({ "manifest": url }),
                    None => Value::Null,
                },
                "taller": taller_split_hls(&info, &settings, hls_height),
            })
        }
        Ask::Relay {
            settings,
            video,
            audio,
        } => serde_json::json!({
            "video": relay_video(&video, &settings),
            "audio": relay_audio(&audio, &settings),
            "heights": relay_heights(&video, &settings),
        }),
    }
}

/// [answer] for Dart. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_stream_pick(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn settings(json: Value) -> Settings {
        serde_json::from_value(json).unwrap()
    }

    fn live(id: &str, height: Option<i64>, vcodec: &str, acodec: &str, extra: Value) -> Value {
        let mut f = json!({
            "format_id": id,
            "protocol": "https",
            "url": format!("https://rr.googlevideo.com/videoplayback?live=1&id={id}"),
            "vcodec": vcodec,
            "acodec": acodec,
        });
        if let Some(h) = height {
            f["height"] = json!(h);
        }
        for (k, v) in extra.as_object().unwrap() {
            f[k] = v.clone();
        }
        f
    }

    #[test]
    fn splits_a_tall_live() {
        let info = json!({"formats": [
            live("299", Some(1080), "avc1.64002a", "none", json!({})),
            live("308", Some(1440), "vp09.00.50.08", "none", json!({"fps": 60})),
            live("400", Some(1440), "av01.0.12M.08", "none", json!({"fps": 60})),
            live("315", Some(2160), "vp09.00.51.08", "none", json!({"manifest_url": "x"})),
            live("251", None, "none", "opus", json!({"abr": 160})),
            live("140", None, "none", "mp4a.40.2", json!({"abr": 128})),
            json!("not a format"),
        ]});
        let auto = settings(json!({}));
        assert_eq!(live_split(&info, &auto, 1080), Some((1, 5)));
        let av1 = settings(json!({"strategy": "quality", "hardware": ["av1"]}));
        assert_eq!(live_split(&info, &av1, 1080), Some((2, 5)));
        let no_vp9 = settings(json!({"disabled": ["vp9"]}));
        assert_eq!(live_split(&info, &no_vp9, 1080), Some((2, 5)));
        let capped = settings(json!({"maxHeight": 1080}));
        assert_eq!(live_split(&info, &capped, 1080), None);
        assert_eq!(live_split(&info, &auto, 0).map(|p| p.0), Some(1));
        assert_eq!(live_split(&json!({}), &auto, 1080), None);
    }

    #[test]
    fn picks_live_hls() {
        let hls = |id: &str, height: i64, vcodec: &str, acodec: &str| {
            json!({"format_id": id, "protocol": "m3u8_native", "url": id, "height": height,
                   "vcodec": vcodec, "acodec": acodec})
        };
        let info = json!({"formats": [
            hls("94", 480, "avc1.4d401f", "mp4a"),
            hls("96", 1080, "avc1.640028", "mp4a"),
            hls("301", 1080, "avc1.640028", "mp4a"),
            hls("v", 2160, "vp09", "none"),
        ]});
        let auto = settings(json!({}));
        assert_eq!(live_hls(&info, &auto), Some(Hls::Format(1)));
        let capped = settings(json!({"maxHeight": 360}));
        assert_eq!(live_hls(&info, &capped), Some(Hls::Format(0)));
        assert!(taller_split_hls(&info, &auto, 1080));
        assert!(!taller_split_hls(
            &info,
            &settings(json!({"maxHeight": 1080})),
            1080
        ));
        assert!(!taller_split_hls(
            &info,
            &settings(json!({"disabled": ["vp9"]})),
            1080
        ));
        let own = json!({"url": "u", "protocol": "m3u8"});
        assert_eq!(live_hls(&own, &auto), Some(Hls::Info));
        let manifest = json!({"manifest_url": "m"});
        assert_eq!(
            live_hls(&manifest, &auto),
            Some(Hls::Manifest("m".to_owned()))
        );
        assert_eq!(live_hls(&json!([]), &auto), None);
    }

    #[test]
    fn picks_relay_streams() {
        let streams = vec![
            RelayStream(1080, "avc1.640028".into(), 3_000_000),
            RelayStream(1080, "vp9".into(), 2_000_000),
            RelayStream(2160, "av01.0.12M.08".into(), 9_000_000),
            RelayStream(720, "avc1.4d401f".into(), 1_500_000),
        ];
        let auto = settings(json!({}));
        assert_eq!(relay_video(&streams, &auto), Some(0));
        let quality = settings(json!({"strategy": "quality"}));
        assert_eq!(relay_video(&streams, &quality), Some(2));
        let capped = settings(json!({"maxHeight": 480, "disabled": ["h264"]}));
        assert_eq!(relay_video(&streams, &capped), Some(1));
        assert_eq!(relay_heights(&streams, &capped), vec![2160, 1080]);
        assert_eq!(relay_video(&[], &auto), None);
        let bitrates = [160_000, 130_000, 50_000];
        assert_eq!(relay_audio(&bitrates, &auto), Some(0));
        assert_eq!(
            relay_audio(&bitrates, &settings(json!({"audio": "medium"}))),
            Some(1)
        );
        assert_eq!(
            relay_audio(&[200_000, 90_000], &settings(json!({"audio": "low"}))),
            Some(1)
        );
        assert_eq!(relay_audio(&[], &auto), None);
    }

    #[test]
    fn answers_every_live_pick_at_once() {
        let request = json!({
            "ask": "live",
            "settings": {},
            "info": {"formats": [
                {"protocol": "m3u8", "url": "a", "height": 1080, "vcodec": "avc1", "acodec": "mp4a"},
                {"protocol": "m3u8", "url": "b", "height": 2160, "vcodec": "vp9", "acodec": "none"},
            ]},
        });
        let got = answer(&request.to_string());
        assert_eq!(got["hls"], json!({"format": 0}));
        assert_eq!(got["taller"], json!(true));
        assert_eq!(got["split"], Value::Null);
        assert_eq!(answer("{}"), json!({}));
    }
}
