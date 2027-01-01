//! What a video yt-dlp resolved for playback offers (see
//! lib/stream_resolver.dart for the side that calls this): how long its
//! stream addresses last, which picture heights exist in which codecs, and
//! whether mpv can play the picked formats straight from their addresses.
//! It reads yt-dlp's `--dump-single-json` answer as yt-dlp printed it.

use std::collections::BTreeMap;
use std::ffi::c_char;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::format_policy::Codec;

/// What is asked about: the codecs the playback rules disable, the height
/// cap (0 for none) and when the answer was fetched, in Unix seconds.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Ask {
    pub disabled: Vec<Codec>,
    pub cap: u32,
    pub fetched: i64,
    /// Whether to read the storyboards and the replay heatmap too: asked
    /// once per video, not for every setting.
    pub extras: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Stream {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// For a live stream that has ended but is still served fragment by
    /// fragment (yt-dlp's post_live): how many and how long each.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fragments: Option<Fragments>,
}

/// A finished live stream's fragments: `&sq=0` to `&sq=count-1` of its
/// address, each about [Fragments::seconds] long and whole on its own
/// (each begins with its own header, as YouTube sends a live stream).
/// The relay serves fragment N at its address with `/N.ext` added, and
/// libmpv joins them in an EDL (see [edl]).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Fragments {
    pub count: u64,
    pub seconds: f64,
}

/// The tallest picture up to the cap exists only in disabled codecs.
#[derive(Serialize, Debug, PartialEq)]
pub struct Lost {
    pub height: u32,
    pub codecs: Vec<Codec>,
    pub playing: u32,
}

/// One language a video's sound is offered in.
#[derive(Serialize, Debug, PartialEq)]
pub struct AudioTrack {
    /// As yt-dlp's `language` has it: `en`, `es-US`.
    pub language: String,
    /// `original`, `dub` (by the creator), `auto` (an automatic dub),
    /// `described` (audio description, for blind and low-vision viewers),
    /// or empty when the format does not say.
    pub kind: &'static str,
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "original" => 0,
        "dub" => 1,
        "auto" => 2,
        "described" => 3,
        _ => 4,
    }
}

/// The languages the audio-only formats in `info["formats"]` are in, the
/// original first, then creators' dubs, automatic dubs and the rest; empty
/// unless the video has sound in more than one. The kind comes from the
/// `audio_content` the core's own answers carry (YouTube's `acont`), else
/// from yt-dlp's `format_note`. Described tracks come under a language of
/// their own (`en-desc`), so choosing one never picks a dub.
pub fn audio_tracks(info: &Value) -> Vec<AudioTrack> {
    let mut found: Vec<AudioTrack> = Vec::new();
    for format in info
        .get("formats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let audio = format.get("vcodec").and_then(Value::as_str) == Some("none")
            && format
                .get("acodec")
                .and_then(Value::as_str)
                .is_some_and(|c| c != "none");
        let Some(language) = format
            .get("language")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|l| audio && !l.is_empty())
        else {
            continue;
        };
        let note = format
            .get("format_note")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_lowercase();
        let content = format
            .get("audio_content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let described =
            content == "descriptive" || note.contains("descriptive") || language.contains("desc");
        // yt-dlp writes `en-desc`; answers that name it like the plain
        // language get the same code of their own, keeping the two apart.
        let language = if described && !language.contains("desc") {
            format!("{language}-desc")
        } else {
            language.to_owned()
        };
        let kind = match content {
            _ if described => "described",
            "original" => "original",
            "dubbed-auto" => "auto",
            "dubbed" => "dub",
            _ if note.contains("original") => "original",
            _ if note.contains("auto") => "auto",
            _ if note.contains("dub") => "dub",
            _ => "",
        };
        match found.iter_mut().find(|t| t.language == language) {
            Some(known) if kind_rank(kind) < kind_rank(known.kind) => known.kind = kind,
            Some(_) => {}
            None => found.push(AudioTrack { language, kind }),
        }
    }
    if found.len() < 2 {
        return Vec::new();
    }
    found.sort_by_key(|t| kind_rank(t.kind));
    found
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// When the addresses stop being used, in Unix seconds: an hour after
    /// they were fetched, or 15 minutes before YouTube's `expire`.
    pub expires: i64,
    /// The YouTube clients (`c=`) the addresses came from, and the formats.
    pub clients: Vec<String>,
    pub formats: Vec<String>,
    /// Heights offered in an allowed codec, highest first.
    pub heights: Vec<u32>,
    pub all_heights: Vec<u32>,
    /// The most frames a second of each height in [heights], when above 30,
    /// for labels such as 1080p60.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub frame_rates: BTreeMap<u32, u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost: Option<Lost>,
    /// The languages the sound comes in, when more than one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub audio_tracks: Vec<AudioTrack>,
    /// The picked streams, when mpv can open them directly; none for live
    /// streams and fragmented formats, which only ytdl_hook plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub streams: Option<Vec<Stream>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storyboard: Option<Storyboard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heatmap: Option<Vec<f64>>,
}

/// The storyboard the seek bar previews from: sprite sheets of frames
/// `width` × `height`, `rows` × `columns` to a sheet, `interval` µs apart,
/// and each sheet's address and length in µs.
#[derive(Serialize, Debug, PartialEq)]
pub struct Storyboard {
    pub width: i64,
    pub height: i64,
    pub rows: i64,
    pub columns: i64,
    pub interval: i64,
    pub sheets: Vec<(String, i64)>,
}

/// How wide a preview frame should be at most: sharp enough for a 160 px
/// preview, small enough to download quickly.
const STORYBOARD_TARGET: i64 = 200;
/// Points the replay heatmap is resampled to.
const HEATMAP_SAMPLES: usize = 100;

/// A positive number of [value]: yt-dlp writes these as integers, a few
/// as floats.
fn positive(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|v| *v > 0.0 && v.is_finite())
}

/// µs of [seconds], rounded half away from zero as Dart's `round` does.
fn micros(seconds: f64) -> Option<i64> {
    let us = (seconds * 1e6).round();
    (us.is_finite() && us.abs() < 9.2e18).then_some(us as i64)
}

/// The most sheets and the most frames on one sheet taken from a storyboard.
const MAX_SHEETS: usize = 100;
const MAX_FRAMES_PER_SHEET: f64 = 100.0;

/// Whether [url] is an https address on one of YouTube's image hosts: the
/// seek bar only draws pictures from there.
fn image_address(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.host_str().is_some_and(|host| {
            [".ytimg.com", ".ggpht.com", ".googleusercontent.com"]
                .iter()
                .any(|suffix| host.ends_with(suffix))
        })
}

/// A storyboard format as yt-dlp prints it; none when a sheet is not on an
/// image host of YouTube or the board is bigger than the seek bar needs.
fn storyboard_of(format: &Value) -> Option<Storyboard> {
    let width = positive(format.get("width"))?;
    let height = positive(format.get("height"))?;
    let rows = positive(format.get("rows"))?;
    let columns = positive(format.get("columns"))?;
    let fragments = format.get("fragments")?.as_array()?;
    if fragments.len() > MAX_SHEETS || rows * columns > MAX_FRAMES_PER_SHEET {
        return None;
    }
    let sheets: Vec<(String, i64)> = fragments
        .iter()
        .filter_map(|f| {
            let url = f.get("url")?.as_str()?;
            Some((url.to_owned(), micros(positive(f.get("duration"))?)?))
        })
        .collect();
    if sheets.iter().any(|(url, _)| !image_address(url)) {
        return None;
    }
    let first = sheets.first()?.1;
    // yt-dlp's fps is frames a second; without it every sheet but the last
    // holds rows × columns frames.
    let per_sheet = (rows * columns).trunc();
    let seconds = match positive(format.get("fps")) {
        Some(fps) => 1.0 / fps,
        None if per_sheet >= 1.0 => first as f64 / 1e6 / per_sheet,
        None => return None,
    };
    Some(Storyboard {
        width: width.trunc() as i64,
        height: height.trunc() as i64,
        rows: rows.trunc() as i64,
        columns: columns.trunc() as i64,
        interval: micros(seconds)?.max(1),
        sheets,
    })
    // A frame smaller than a pixel, or a sheet of no whole frame, is not one
    // to draw.
    .filter(|b| b.width > 0 && b.height > 0 && b.rows > 0 && b.columns > 0)
}

/// The storyboard among yt-dlp's `formats` (ids sb0…sb3, format_note
/// "storyboard") whose frames are the widest up to [STORYBOARD_TARGET], else
/// the narrowest above it.
pub fn storyboard(info: &Value) -> Option<Storyboard> {
    let mut boards: Vec<Storyboard> = info
        .get("formats")?
        .as_array()?
        .iter()
        .filter(|f| {
            f.get("format_note").and_then(Value::as_str) == Some("storyboard")
                || f.get("format_id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| id.starts_with("sb"))
        })
        .filter_map(storyboard_of)
        .collect();
    boards.sort_by_key(|b| b.width);
    match boards.iter().rposition(|b| b.width <= STORYBOARD_TARGET) {
        Some(at) => Some(boards.swap_remove(at)),
        None if boards.is_empty() => None,
        None => Some(boards.swap_remove(0)),
    }
}

/// yt-dlp's `heatmap` ("most replayed"), resampled to [HEATMAP_SAMPLES]
/// equally spaced points over the video, each 0..1; none for a video
/// without one (only popular videos have it). Where two parts overlap, the
/// one listed first counts. At most [HEATMAP_SAMPLES] × the parts: a
/// hundred or so each.
pub fn heatmap(info: &Value) -> Option<Vec<f64>> {
    let bins: Vec<(f64, f64, f64)> = info
        .get("heatmap")?
        .as_array()?
        .iter()
        .filter_map(|b| {
            let start = b.get("start_time")?.as_f64()?;
            let end = b.get("end_time")?.as_f64()?;
            let value = b.get("value")?.as_f64()?;
            (end > start).then_some((start, end, value.clamp(0.0, 1.0)))
        })
        .collect();
    if bins.len() < 2 {
        return None;
    }
    let total = bins.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max);
    let samples = HEATMAP_SAMPLES as f64;
    let values = (0..HEATMAP_SAMPLES)
        .map(|i| {
            let at = (i as f64 + 0.5) / samples * total;
            bins.iter()
                .find(|(start, end, _)| at >= *start && at < *end)
                .map_or(0.0, |b| b.2)
        })
        .collect();
    Some(values)
}

/// The formats yt-dlp picked: `requested_formats`, or the answer itself
/// for a single format.
fn tracks(info: &Value) -> Vec<&Value> {
    match info.get("requested_formats").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => list.iter().filter(|t| t.is_object()).collect(),
        _ if info.get("url").is_some_and(Value::is_string) => vec![info],
        _ => Vec::new(),
    }
}

fn query<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let query = url.split_once('?')?.1.split('#').next()?;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
}

/// The streams of [info] when it is a live stream that has just ended,
/// which only the relay can serve fragment by fragment; none for any other
/// video, or when a fragment list is missing or not in order.
pub fn ended_streams(info: &Value) -> Option<Vec<Stream>> {
    post_live(info)
        .then(|| streams(info, &tracks(info)))?
        .filter(|all| all.iter().all(|s| s.fragments.is_some()))
}

/// Whether [info] is a live stream that has ended and that YouTube has not
/// made a normal video of yet.
pub fn post_live(info: &Value) -> bool {
    info.get("live_status").and_then(Value::as_str) == Some("post_live")
}

fn streams(info: &Value, tracks: &[&Value]) -> Option<Vec<Stream>> {
    if info.get("is_live") == Some(&Value::Bool(true))
        || info.get("live_status").and_then(Value::as_str) == Some("is_live")
        || tracks.is_empty()
    {
        return None;
    }
    tracks
        .iter()
        .map(|track| {
            let url = track.get("url").and_then(Value::as_str).unwrap_or("");
            let protocol = track.get("protocol").and_then(Value::as_str).unwrap_or("");
            let fragmented = ["fragments", "fragment_count"]
                .iter()
                .any(|key| track.get(key).is_some_and(|f| !f.is_null()));
            if !url.starts_with("http") {
                return None;
            }
            if fragmented {
                let fragments = post_live_fragments(info, track, url)?;
                return Some(Stream {
                    url: url.to_owned(),
                    size: None,
                    fragments: Some(fragments),
                });
            }
            if !(protocol == "https" || protocol == "http") {
                return None;
            }
            Some(Stream {
                url: url.to_owned(),
                size: track.get("filesize").and_then(Value::as_u64),
                fragments: None,
            })
        })
        .collect()
}

/// The fragments of [track], a stream of a live stream that has ended
/// and that YouTube still serves only fragment by fragment: as many as
/// [set_fragments] found, or as yt-dlp lists, which is [url] with `&sq=0`,
/// `&sq=1`… and each with their number, as the list itself may be cut off
/// (`yt_answer.rs`). Each lasts about the stream's target duration; the
/// video's length spread over them when known.
fn post_live_fragments(info: &Value, track: &Value, url: &str) -> Option<Fragments> {
    if !post_live(info) {
        return None;
    }
    let count = match track.get("fragment_count").and_then(Value::as_u64) {
        Some(count) => count,
        None => listed_fragments(track.get("fragments")?.as_array()?, url)?,
    };
    if count == 0 {
        return None;
    }
    let target = track
        .get("target_duration")
        .and_then(Value::as_f64)
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(5.0);
    let spread = info
        .get("duration")
        .and_then(Value::as_f64)
        .map(|d| d / count as f64)
        .filter(|s| s.is_finite() && *s > target / 2.0 && *s < target * 2.0);
    Some(Fragments {
        count,
        seconds: spread.unwrap_or(target),
    })
}

/// How many fragments yt-dlp's [list] stands for; none when they are not
/// those of [url] in order. yt-dlp writes the address anew for each, so only
/// the server and the path are the same text.
fn listed_fragments(list: &[Value], url: &str) -> Option<u64> {
    let place = |url: &str| url.split_once('?').map(|(place, _)| place.to_owned());
    let of = place(url);
    let sequential = list.iter().enumerate().all(|(n, f)| {
        f.get("url")
            .and_then(Value::as_str)
            .is_some_and(|u| place(u) == of && query(u, "sq") == Some(n.to_string().as_str()))
    });
    let listed = list.len() as u64;
    let told = list
        .first()?
        .get("fragment_count")
        .and_then(Value::as_u64)
        .unwrap_or(listed);
    (sequential && told >= listed).then_some(told)
}

/// Notes in [info], a live stream that has just ended, that track [n] of its
/// `requested_formats` has fragments up to [newest] and that they last
/// [seconds] together, when the server said so.
pub fn set_fragments(info: &mut Value, n: usize, newest: u64, seconds: Option<f64>) {
    let count = newest.saturating_add(1);
    let track = &mut info["requested_formats"][n];
    track["fragment_count"] = Value::from(count);
    let target = track["target_duration"].as_f64().unwrap_or(5.0);
    info["duration"] = Value::from(seconds.unwrap_or(count as f64 * target));
}

pub fn summary(info: &Value, ask: &Ask) -> Summary {
    let tracks = tracks(info);
    let limit = ask.fetched.saturating_add(3600);
    let expire = tracks
        .first()
        .and_then(|t| t.get("url")?.as_str())
        .and_then(|url| query(url, "expire")?.parse::<i64>().ok());
    let mut clients: Vec<String> = Vec::new();
    for track in &tracks {
        let client = track
            .get("url")
            .and_then(Value::as_str)
            .and_then(|u| query(u, "c"))
            .unwrap_or("?")
            .to_owned();
        if !clients.contains(&client) {
            clients.push(client);
        }
    }
    let formats = tracks
        .iter()
        .map(|t| {
            t.get("format_id")
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                .unwrap_or_else(|| "null".into())
        })
        .collect();
    let mut by_height: Vec<(u32, Vec<Codec>)> = Vec::new();
    let mut all = Vec::new();
    for format in info
        .get("formats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(height) = format
            .get("height")
            .and_then(Value::as_u64)
            .filter(|h| *h > 0)
            .map(|h| h as u32)
        else {
            continue;
        };
        let Some(codec) = format
            .get("vcodec")
            .and_then(Value::as_str)
            .and_then(Codec::of)
        else {
            continue;
        };
        if ask.cap > 0 && height > ask.cap {
            continue;
        }
        match by_height.iter_mut().find(|(h, _)| *h == height) {
            Some((_, codecs)) if !codecs.contains(&codec) => codecs.push(codec),
            Some(_) => {}
            None => by_height.push((height, vec![codec])),
        }
    }
    let allows = |codec: &Codec| !ask.disabled.contains(codec);
    let mut heights: Vec<u32> = Vec::new();
    let mut frame_rates: BTreeMap<u32, u32> = BTreeMap::new();
    for format in info
        .get("formats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let height = format
            .get("height")
            .and_then(Value::as_u64)
            .filter(|h| *h > 0)
            .map(|h| h as u32);
        let codec = format
            .get("vcodec")
            .and_then(Value::as_str)
            .filter(|c| *c != "none");
        let (Some(height), Some(codec)) = (height, codec) else {
            continue;
        };
        if !all.contains(&height) {
            all.push(height);
        }
        if Codec::of(codec).is_none_or(|c| allows(&c)) {
            if !heights.contains(&height) {
                heights.push(height);
            }
            let fps = format
                .get("fps")
                .and_then(Value::as_f64)
                .filter(|f| f.is_finite() && *f > 30.5)
                .map(|f| f.round() as u32);
            if let Some(fps) = fps {
                let most = frame_rates.entry(height).or_insert(fps);
                *most = (*most).max(fps);
            }
        }
    }
    heights.sort_unstable_by(|a, b| b.cmp(a));
    all.sort_unstable_by(|a, b| b.cmp(a));
    let lost = (|| {
        let tallest = by_height.iter().map(|(h, _)| *h).max()?;
        let allowed: Vec<u32> = by_height
            .iter()
            .filter(|(_, c)| c.iter().any(allows))
            .map(|(h, _)| *h)
            .collect();
        if allowed.is_empty() || allowed.contains(&tallest) {
            return None;
        }
        let mut codecs = by_height.iter().find(|(h, _)| *h == tallest)?.1.clone();
        codecs.sort_by_key(|c| Codec::ALL.iter().position(|a| a == c));
        Some(Lost {
            height: tallest,
            codecs,
            playing: allowed.into_iter().max()?,
        })
    })();
    let user_agent = tracks
        .iter()
        .copied()
        .chain(std::iter::once(info))
        .find_map(|t| t.get("http_headers")?.get("User-Agent"))
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned));
    Summary {
        expires: expire.map_or(limit, |e| e.saturating_sub(900).min(limit)),
        clients,
        formats,
        heights,
        all_heights: all,
        frame_rates,
        lost,
        audio_tracks: audio_tracks(info),
        streams: streams(info, &tracks),
        user_agent,
        storyboard: ask.extras.then(|| storyboard(info)).flatten(),
        heatmap: ask.extras.then(|| heatmap(info)).flatten(),
    }
}

/// A stream an EDL joins: one address, or the fragments of a finished
/// live stream served at `address/N.ext` (see [Fragments]).
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum Track {
    Whole(String),
    Fragmented {
        address: String,
        count: u64,
        seconds: f64,
        #[serde(default)]
        mime: Option<String>,
    },
}

/// The most fragments joined: five days of one-second ones.
const MAX_FRAGMENTS: u64 = 432_000;

/// An mpv EDL address playing [tracks] as one video, the way mpv's
/// ytdl_hook builds it. Fragments are joined as DASH: libmpv opens each
/// only when it plays it and seeks by their lengths.
pub fn edl(tracks: &[Track]) -> String {
    let parts: Vec<String> = tracks
        .iter()
        .map(|track| match track {
            Track::Whole(a) => format!("!new_stream;!no_clip;!no_chapters;%{}%{a}", a.len()),
            Track::Fragmented {
                address,
                count,
                seconds,
                mime,
            } => {
                let ext = match mime.as_deref().unwrap_or("") {
                    m if m.contains("webm") => "webm",
                    m if m.starts_with("audio") => "m4a",
                    _ => "mp4",
                };
                let seconds = if seconds.is_finite() && *seconds > 0.0 {
                    *seconds
                } else {
                    5.0
                };
                let mut out = String::from("!new_stream;!mp4_dash");
                for n in 0..(*count).min(MAX_FRAGMENTS) {
                    let url = format!("{address}/{n}.{ext}");
                    out.push_str(&format!(";%{}%{url},length={seconds:.3}", url.len()));
                }
                out
            }
        })
        .collect();
    format!("edl://{}", parts.join(";"))
}

/// The [Summary] of yt-dlp's answer [info] for [ask], as JSON; null when the
/// answer does not parse. Free it with `lumtub_string_free`.
///
/// # Safety
/// Both must point to that many bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_resolved(
    info: *const u8,
    info_len: usize,
    ask: *const u8,
    ask_len: usize,
) -> *mut c_char {
    // SAFETY: The caller passes `ask` pointing at `ask_len` readable bytes, as this function
    // requires.
    let ask: Ask =
        serde_json::from_str(unsafe { lumtub_ffi::text(ask, ask_len) }).unwrap_or_default();
    // SAFETY: The caller passes `info` pointing at `info_len` readable bytes, as this function
    // requires.
    match serde_json::from_str::<Value>(unsafe { lumtub_ffi::outside(info, info_len) }) {
        Ok(info) if info.is_object() => lumtub_ffi::give_json(&summary(&info, &ask)),
        _ => std::ptr::null_mut(),
    }
}

/// [edl] of the JSON list of [Track]s [json]; null when it does not parse.
///
/// # Safety
/// [json] must point to [len] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_edl(json: *const u8, len: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, as this function requires.
    match serde_json::from_str::<Vec<Track>>(unsafe { lumtub_ffi::text(json, len) }) {
        Ok(list) if !list.is_empty() => lumtub_ffi::give(edl(&list)),
        _ => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info() -> Value {
        json!({
            "formats": [
                {"format_id": "137", "height": 1080, "vcodec": "avc1.640028"},
                {"format_id": "248", "height": 1080, "vcodec": "vp09.00.40.08"},
                {"format_id": "401", "height": 2160, "vcodec": "av01.0.12M.08"},
                {"format_id": "313", "height": 2160, "vcodec": "vp9"},
                {"format_id": "140", "vcodec": "none"},
                {"format_id": "sb0", "height": 90, "vcodec": "none"}
            ],
            "requested_formats": [
                {"format_id": "248", "url": "https://r1.googlevideo.com/videoplayback?expire=1900003600&c=WEB&itag=248", "protocol": "https", "filesize": 1000, "http_headers": {"User-Agent": "UA"}},
                {"format_id": "140", "url": "https://r1.googlevideo.com/videoplayback?expire=1900003600&c=WEB&itag=140", "protocol": "https"}
            ]
        })
    }

    #[test]
    fn frame_rates_label_heights_above_30() {
        let info = json!({"formats": [
            {"height": 1080, "vcodec": "avc1.640028", "fps": 30},
            {"height": 1080, "vcodec": "vp09.00.40.08", "fps": 60},
            {"height": 720, "vcodec": "avc1.4d401f", "fps": 59.94},
            {"height": 480, "vcodec": "avc1.4d401e", "fps": 25},
            {"height": 1440, "vcodec": "vp09.00.50.08", "fps": 50}
        ]});
        let s = summary(&info, &Ask::default());
        assert_eq!(
            s.frame_rates,
            BTreeMap::from([(720, 60), (1080, 60), (1440, 50)])
        );
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(
            json["frameRates"],
            json!({"720": 60, "1080": 60, "1440": 50})
        );
        // A disabled codec's frames do not count.
        let s = summary(
            &info,
            &Ask {
                disabled: vec![Codec::Vp9],
                ..Ask::default()
            },
        );
        assert_eq!(s.frame_rates, BTreeMap::from([(720, 60)]));
    }

    #[test]
    fn lists_the_audio_languages() {
        let formats = |list: Value| json!({"formats": list});
        let sound = |language: &str, note: &str, content: Option<&str>| {
            let mut f = json!({"vcodec": "none", "acodec": "opus", "language": language, "format_note": note});
            if let Some(content) = content {
                f["audio_content"] = json!(content);
            }
            f
        };
        let info = formats(json!([
            sound("it", "Italian auto-dubbed", Some("dubbed-auto")),
            sound("en-US", "English (United States) original (default), low", None),
            sound("en-US", "English (United States) original (default), medium", None),
            sound("de", "German", Some("dubbed")),
            sound("fr", "French dubbed", None),
            sound("en-desc", "English descriptive", None),
            {"format_id": "137", "height": 1080, "vcodec": "avc1", "acodec": "none", "language": "xx"}
        ]));
        let tracks = audio_tracks(&info);
        let list: Vec<(&str, &str)> = tracks
            .iter()
            .map(|t| (t.language.as_str(), t.kind))
            .collect();
        assert_eq!(
            list,
            [
                ("en-US", "original"),
                ("de", "dub"),
                ("fr", "dub"),
                ("it", "auto"),
                ("en-desc", "described")
            ]
        );
        // Described sound named like the plain language gets a code of its own.
        let described = formats(json!([
            sound("en", "English original", None),
            sound("en", "English descriptive", Some("descriptive")),
        ]));
        let list: Vec<(String, &str)> = audio_tracks(&described)
            .into_iter()
            .map(|t| (t.language, t.kind))
            .collect();
        assert_eq!(
            list,
            [
                ("en".to_owned(), "original"),
                ("en-desc".to_owned(), "described")
            ]
        );
        let one = formats(json!([sound("en", "English original", None)]));
        assert!(audio_tracks(&one).is_empty());
        assert!(audio_tracks(&json!({})).is_empty());
        let json = serde_json::to_value(summary(&info, &Ask::default())).unwrap();
        assert_eq!(
            json["audioTracks"][0],
            json!({"language": "en-US", "kind": "original"})
        );
    }

    #[test]
    fn reads_heights_expiry_and_streams() {
        let s = summary(
            &info(),
            &Ask {
                fetched: 1_900_000_000,
                ..Ask::default()
            },
        );
        assert_eq!(s.heights, [2160, 1080]);
        assert_eq!(s.all_heights, [2160, 1080]);
        assert_eq!(s.expires, 1_900_002_700);
        assert_eq!(s.clients, ["WEB"]);
        assert_eq!(s.formats, ["248", "140"]);
        assert_eq!(s.user_agent.as_deref(), Some("UA"));
        assert_eq!(s.lost, None);
        let streams = s.streams.unwrap();
        assert_eq!(streams[0].size, Some(1000));
        assert_eq!(streams[1].size, None);
        // A far expiry is capped at an hour after fetching.
        let late = summary(
            &info(),
            &Ask {
                fetched: 1_800_000_000,
                ..Ask::default()
            },
        );
        assert_eq!(late.expires, 1_800_003_600);
    }

    #[test]
    fn says_what_disabled_codecs_cost() {
        let ask = Ask {
            disabled: vec![Codec::Av1, Codec::Vp9],
            fetched: 0,
            cap: 0,
            extras: false,
        };
        let s = summary(&info(), &ask);
        assert_eq!(s.heights, [1080]);
        assert_eq!(
            s.lost,
            Some(Lost {
                height: 2160,
                codecs: vec![Codec::Av1, Codec::Vp9],
                playing: 1080
            })
        );
        assert_eq!(summary(&info(), &Ask { cap: 1080, ..ask }).lost, None);
    }

    #[test]
    fn leaves_live_and_fragmented_streams_to_ytdl_hook() {
        let mut live = info();
        live["live_status"] = json!("is_live");
        assert_eq!(summary(&live, &Ask::default()).streams, None);
        let mut fragmented = info();
        fragmented["requested_formats"][0]["fragments"] = json!([{"url": "x"}]);
        assert_eq!(summary(&fragmented, &Ask::default()).streams, None);
        let single = json!({"url": "https://a/b?c=TV", "protocol": "https", "format_id": 18});
        let s = summary(&single, &Ask::default());
        assert_eq!(s.formats, ["18"]);
        assert_eq!(s.clients, ["TV"]);
        assert_eq!(s.streams.unwrap().len(), 1);
        assert_eq!(summary(&json!({}), &Ask::default()).streams, None);
    }

    #[test]
    fn builds_edl_of_fragments() {
        let address = "http://127.0.0.1:9/t".to_string();
        let edl = edl(&[
            Track::Fragmented {
                address: address.clone(),
                count: 2,
                seconds: 5.0,
                mime: Some("video/mp4".into()),
            },
            Track::Fragmented {
                address,
                count: 1,
                seconds: 2.0,
                mime: Some("audio/mp4".into()),
            },
        ]);
        assert_eq!(
            edl,
            "edl://!new_stream;!mp4_dash;%26%http://127.0.0.1:9/t/0.mp4,length=5.000;%26%http://127.0.0.1:9/t/1.mp4,length=5.000;\
             !new_stream;!mp4_dash;%26%http://127.0.0.1:9/t/0.m4a,length=2.000"
        );
        let parsed: Vec<Track> =
            serde_json::from_str(r#"["https://a",{"address":"http://x","count":3,"seconds":5}]"#)
                .unwrap();
        assert_eq!(parsed[0], Track::Whole("https://a".into()));
        assert!(matches!(parsed[1], Track::Fragmented { count: 3, .. }));
    }

    #[test]
    fn streams_a_finished_live_stream_by_its_fragments() {
        let base = "https://r1.googlevideo.com/videoplayback?expire=1900003600&c=VISIONOS&itag=136";
        let track = |itag: &str, n: usize| {
            let url = base.replace("136", itag);
            json!({
                "format_id": itag,
                "url": url,
                "protocol": "http_dash_segments",
                "target_duration": 5.0,
                "fragments": (0..n).map(|i| json!({"url": format!("{url}&sq={i}"), "fragment_count": n})).collect::<Vec<_>>(),
            })
        };
        let mut info = json!({
            "live_status": "post_live",
            "duration": 30.0,
            "requested_formats": [track("136", 6), track("140", 6)],
        });
        let streams = summary(&info, &Ask::default()).streams.unwrap();
        assert_eq!(streams.len(), 2);
        assert_eq!(streams[0].url, base);
        assert_eq!(
            streams[1].fragments,
            Some(Fragments {
                count: 6,
                seconds: 5.0
            })
        );
        // Fragments of anything else, or not in order, are left to libmpv.
        info["live_status"] = json!("was_live");
        assert_eq!(summary(&info, &Ask::default()).streams, None);
        info["live_status"] = json!("post_live");
        info["requested_formats"][0]["fragments"][1]["url"] = json!(format!("{base}&sq=4"));
        assert_eq!(summary(&info, &Ask::default()).streams, None);
    }

    #[test]
    fn counts_the_fragments_of_a_list_that_was_cut_off() {
        let url = "https://r1.googlevideo.com/videoplayback?itag=136&fexp=1,2";
        // yt-dlp writes the address anew, with the comma escaped.
        let list = |count: u64| -> Vec<Value> {
            (0..3)
                .map(|n| {
                    json!({
                        "url": format!("https://r1.googlevideo.com/videoplayback?itag=136&fexp=1%2C2&sq={n}"),
                        "fragment_count": count,
                    })
                })
                .collect()
        };
        assert_eq!(listed_fragments(&list(21_600), url), Some(21_600));
        assert_eq!(listed_fragments(&list(3), url), Some(3));
        // Fewer than are listed, or another address's.
        assert_eq!(listed_fragments(&list(2), url), None);
        assert_eq!(
            listed_fragments(&list(3), "https://r2.googlevideo.com/videoplayback?a"),
            None
        );
        assert_eq!(listed_fragments(&[], url), None);
    }

    #[test]
    fn fragments_counted_at_the_address_need_no_list() {
        let track = |itag: u32| json!({"url": format!("https://r1.googlevideo.com/videoplayback?itag={itag}"), "protocol": "https", "target_duration": 2.0});
        let mut info = json!({
            "live_status": "post_live",
            "duration": 0,
            "requested_formats": [track(136), track(140)],
        });
        assert_eq!(ended_streams(&info), None);
        set_fragments(&mut info, 0, 5_399, None);
        assert_eq!(ended_streams(&info), None, "the sound is not counted yet");
        set_fragments(&mut info, 1, 5_399, Some(10_810.0));
        let streams = ended_streams(&info).expect("streams");
        let fragments = streams[1].fragments.expect("fragments");
        assert_eq!(fragments.count, 5_400);
        assert!((fragments.seconds - 10_810.0 / 5_400.0).abs() < 1e-9);
        assert_eq!(info["duration"], 10_810.0);
    }

    #[test]
    fn builds_edl_with_byte_lengths() {
        assert_eq!(
            edl(&[
                Track::Whole("https://a/é".into()),
                Track::Whole("https://b".into())
            ]),
            "edl://!new_stream;!no_clip;!no_chapters;%12%https://a/é;!new_stream;!no_clip;!no_chapters;%9%https://b"
        );
    }

    #[test]
    fn a_storyboard_only_comes_from_youtubes_image_hosts() {
        let board = |url: &str, rows: u32, sheets: usize| {
            json!({"formats": [{
                "format_id": "sb1", "format_note": "storyboard", "width": 160, "height": 90,
                "rows": rows, "columns": 5, "fps": 0.1,
                "fragments": (0..sheets).map(|_| json!({"url": url, "duration": 250.0})).collect::<Vec<_>>(),
            }]})
        };
        let ok = "https://i.ytimg.com/sb/x/storyboard3_L1/M0.jpg?sigh=a";
        assert!(storyboard(&board(ok, 5, 3)).is_some());
        assert!(storyboard(&board("https://yt3.ggpht.com/a", 5, 1)).is_some());
        assert!(storyboard(&board("https://lh3.googleusercontent.com/a", 5, 1)).is_some());
        for url in [
            "http://i.ytimg.com/a",
            "https://evil.example/a",
            "https://ytimg.com.evil.example/a",
            "https://i.ytimg.com:8443/a",
            "https://user@i.ytimg.com/a",
            "file:///etc/passwd",
            "x",
        ] {
            assert!(storyboard(&board(url, 5, 1)).is_none(), "{url}");
        }
        assert!(storyboard(&board(ok, 21, 1)).is_none());
        assert!(storyboard(&board(ok, 5, 101)).is_none());
        assert!(storyboard(&board(ok, 5, 100)).is_some());
    }
}
