//! A quick start for a video (see `StreamResolver.quick` in
//! lib/stream_resolver.dart): YouTube's `/player` answer for its visionOS
//! client, whose stream addresses need neither JavaScript nor a PO token,
//! turned into the shape of yt-dlp's answer with the formats the playback
//! rules pick. yt-dlp still resolves the video alongside; anything this
//! cannot play directly is left to it.

use std::ffi::c_char;

use serde_json::{Map, Value, json};

use crate::stream_config;
use lumtub_player::format_policy::{Audio, Codec, Settings};

/// The `/player` request body for [video_id], asked as the client in use
/// (stream_config.rs: yt-dlp's `visionos` unless a newer signed file says
/// otherwise).
pub fn request(video_id: &str) -> Value {
    let config = stream_config::current();
    let mut client = config.quick.context.clone();
    client.insert("hl".into(), json!("en"));
    client.insert("timeZone".into(), json!("UTC"));
    client.insert("utcOffsetMinutes".into(), json!(0));
    json!({
        "context": {"client": client},
        "videoId": video_id,
        "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS"}},
        "contentCheckOk": true,
        "racyCheckOk": true
    })
}

struct Format<'a> {
    raw: &'a Value,
    itag: String,
    url: &'a str,
    codec: String,
    video: bool,
    height: u32,
    fps: u32,
    /// A high dynamic range picture (PQ or HLG, `2160p60 HDR`).
    hdr: bool,
    bitrate: u64,
    default_audio: bool,
    /// Marked `acont=original`: the video's own sound, whichever track
    /// YouTube calls the default.
    original: bool,
    /// The language of the audio track, as yt-dlp's `language` has it.
    language: Option<String>,
    /// The `acont` of the format.
    content: Option<String>,
    /// A descriptive track or a loudness-normalised copy: never a dub.
    plain: bool,
}

fn number(value: Option<&Value>) -> Option<u64> {
    value.and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
}

fn format(raw: &Value) -> Option<Format<'_>> {
    let url = raw.get("url")?.as_str()?;
    if !url.starts_with("https://") || raw.get("drmFamilies").is_some() {
        return None;
    }
    let mime = raw.get("mimeType")?.as_str()?;
    let video = mime.starts_with("video/");
    if !video && !mime.starts_with("audio/") {
        return None;
    }
    let codec = mime
        .split_once("codecs=\"")?
        .1
        .split(['"', ','])
        .next()?
        .trim()
        .to_owned();
    let track = raw.get("audioTrack");
    // Some clients leave `xtags` and `audioTrack` out of the format and
    // only the address carries them (`xtags=acont=dubbed:lang=es`).
    let url_tags = lumtub_net::encoding::query(url, "xtags");
    let url_tag = |name: &str| {
        url_tags.as_deref().and_then(|tags| {
            tags.split(':')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        })
    };
    // Dubbed tracks, and the loudness-normalised copies of a track, are
    // never the default; the original is, or the only one.
    let drc = raw.get("isDrc").and_then(Value::as_bool) == Some(true)
        || raw
            .get("xtags")
            .and_then(Value::as_str)
            .is_some_and(|x| x.contains("drc"))
        || url_tag("drc").as_deref() == Some("1");
    // YouTube can mark an automatic dub as the default track, so the
    // `acont` of the format decides first.
    let content = raw
        .get("xtags")
        .and_then(Value::as_str)
        .and_then(crate::innertube::audio_content)
        .or_else(|| url_tag("acont"));
    // Without an `acont`, the name of the track says (`... original`).
    let named_original = content.is_none()
        && track
            .and_then(|t| t.get("displayName")?.as_str())
            .is_some_and(crate::innertube::says_original);
    let original = !drc && (content.as_deref() == Some("original") || named_original);
    let default_audio = original
        || (!drc
            && content.is_none()
            && track
                .is_none_or(|t| t.get("audioIsDefault").and_then(Value::as_bool) == Some(true)));
    let descriptive = content.as_deref() == Some("descriptive")
        || track
            .and_then(|t| t.get("displayName")?.as_str())
            .is_some_and(|name| name.to_lowercase().contains("descriptive"));
    let language = track
        .and_then(|t| t.get("id")?.as_str())
        .and_then(|id| id.split('.').next())
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
        .or_else(|| url_tag("lang"));
    Some(Format {
        raw,
        itag: number(raw.get("itag"))?.to_string(),
        url,
        codec,
        video,
        height: number(raw.get("height")).unwrap_or(0) as u32,
        fps: number(raw.get("fps")).unwrap_or(0) as u32,
        hdr: raw
            .get("colorInfo")
            .and_then(|c| c.get("transferCharacteristics")?.as_str())
            .is_some_and(|t| t.contains("2084") || t.contains("B67"))
            || raw
                .get("qualityLabel")
                .and_then(Value::as_str)
                .is_some_and(|l| l.contains("HDR")),
        bitrate: number(raw.get("bitrate"))
            .or_else(|| number(raw.get("averageBitrate")))
            .unwrap_or(0),
        default_audio,
        original,
        language,
        content,
        plain: drc || descriptive,
    })
}

/// The best sound of [sounds] within [limit] bits a second, else the
/// smallest.
fn loudest<'a, 'b>(sounds: &[&'a Format<'b>], limit: u64) -> Option<&'a Format<'b>> {
    sounds
        .iter()
        .copied()
        .filter(|f| f.bitrate <= limit.saturating_add(limit / 10))
        .max_by_key(|f| f.bitrate)
        .or_else(|| sounds.iter().copied().min_by_key(|f| f.bitrate))
}

/// The audio formats in the language [wanted] (a prefix such as `it` or
/// `es-US`) that are dubs or the video's own sound there, a creator's dub
/// before an automatic one; empty when [wanted] is empty or there are none.
fn dubs<'a>(formats: &'a [Format<'a>], wanted: &str) -> Vec<&'a Format<'a>> {
    let wanted = wanted.trim().to_lowercase();
    if wanted.is_empty() {
        return Vec::new();
    }
    let matching: Vec<&Format> = formats
        .iter()
        .filter(|f| !f.video && !f.plain)
        .filter(|f| {
            f.language
                .as_deref()
                .is_some_and(|l| l.to_lowercase().starts_with(&wanted))
        })
        .collect();
    let manual = |f: &&Format| f.content.as_deref() != Some("dubbed-auto");
    if matching.iter().any(manual) {
        matching.into_iter().filter(manual).collect()
    } else {
        matching
    }
}

fn as_ytdlp(f: &Format, user_agent: &str) -> Value {
    let mut out = Map::new();
    out.insert("format_id".into(), json!(f.itag));
    out.insert("url".into(), json!(f.url));
    out.insert("protocol".into(), json!("https"));
    if f.video {
        out.insert("vcodec".into(), json!(f.codec));
        out.insert("acodec".into(), json!("none"));
        out.insert("height".into(), json!(f.height));
        if let Some(width) = number(f.raw.get("width")) {
            out.insert("width".into(), json!(width));
        }
        out.insert("fps".into(), json!(f.fps));
        let hlg = f
            .raw
            .get("colorInfo")
            .and_then(|c| c.get("transferCharacteristics")?.as_str())
            .is_some_and(|t| t.contains("B67"));
        let range = match (f.hdr, hlg) {
            (false, _) => "SDR",
            (true, true) => "HLG",
            (true, false) => "HDR10",
        };
        out.insert("dynamic_range".into(), json!(range));
    } else {
        out.insert("vcodec".into(), json!("none"));
        out.insert("acodec".into(), json!(f.codec));
        out.insert("abr".into(), json!(f.bitrate as f64 / 1000.0));
        if let Some(language) = &f.language {
            out.insert("language".into(), json!(language));
        }
        if let Some(content) = &f.content {
            out.insert("audio_content".into(), json!(content));
        }
        if let Some(name) = f
            .raw
            .get("audioTrack")
            .and_then(|t| t.get("displayName")?.as_str())
        {
            out.insert("format_note".into(), json!(name));
        }
    }
    out.insert("tbr".into(), json!(f.bitrate as f64 / 1000.0));
    if let Some(size) = number(f.raw.get("contentLength")) {
        out.insert("filesize".into(), json!(size));
    }
    out.insert("http_headers".into(), json!({"User-Agent": user_agent}));
    Value::Object(out)
}

/// yt-dlp's answer, as far as playback reads it, for the `/player` answer
/// [player], with the formats [settings] pick as `requested_formats`; none
/// when the video cannot be started this way (not playable, live or about
/// to be, no plain addresses, nothing in an allowed codec).
pub fn info(player: &Value, settings: &Settings) -> Option<Value> {
    (!post_live(player)).then(|| chosen(player, settings))?
}

/// Whether [player] is about a live stream that has ended and that YouTube
/// has not made a normal video of yet.
pub fn post_live(player: &Value) -> bool {
    player.pointer("/videoDetails/isPostLiveDvr") == Some(&Value::Bool(true))
}

/// [info] for a live stream that has just ended, which YouTube serves
/// fragment by fragment: each picked format says how long one lasts
/// (`target_duration`), and [lumtub_player::resolved::set_fragments] adds how many there
/// are, which only its address tells. None for any other video.
pub fn ended(player: &Value, settings: &Settings) -> Option<Value> {
    if !post_live(player) {
        return None;
    }
    let mut info = chosen(player, settings)?;
    info["live_status"] = json!("post_live");
    let raw = player
        .pointer("/streamingData/adaptiveFormats")?
        .as_array()?;
    for format in info["requested_formats"].as_array_mut()? {
        let of = raw.iter().find(|f| f.get("url") == format.get("url"))?;
        let target = of.get("targetDurationSec")?.as_f64()?;
        format["target_duration"] = json!(target);
    }
    Some(info)
}

/// [info] of a video that is not live, whole or still in fragments.
fn chosen(player: &Value, settings: &Settings) -> Option<Value> {
    if player.get("playabilityStatus")?.get("status")?.as_str()? != "OK" {
        return None;
    }
    let details = player.get("videoDetails")?;
    let flag = |key: &str| details.get(key).and_then(Value::as_bool) == Some(true);
    if flag("isLive") || flag("isUpcoming") {
        return None;
    }
    let data = player.get("streamingData")?;
    let raw = data.get("adaptiveFormats")?.as_array()?;
    if raw.iter().any(|f| f.get("url").is_none()) {
        // Ciphered addresses need YouTube's JavaScript: yt-dlp's work.
        return None;
    }
    let formats: Vec<Format> = raw.iter().filter_map(format).collect();
    let order = settings.codec_order();
    let rank = |f: &Format| Codec::of(&f.codec).and_then(|c| order.iter().position(|o| *o == c));
    let cap = settings.max_height;
    // The same picture in the range the settings prefer (see
    // Settings::format_sort): standard range before HDR, or HDR first on
    // a screen that shows it, before the codec and the bitrate.
    let hdr_first = settings.prefers_hdr();
    let range = |f: &Format| f.hdr == hdr_first;
    let video = formats
        .iter()
        .filter(|f| f.video && f.height > 0 && (cap == 0 || f.height <= cap) && rank(f).is_some())
        .max_by(|a, b| {
            (a.height, a.fps)
                .cmp(&(b.height, b.fps))
                .then(range(a).cmp(&range(b)))
                .then(rank(b).cmp(&rank(a)))
                .then(a.bitrate.cmp(&b.bitrate))
        })?;
    let limit = match settings.audio {
        Audio::Best => u64::MAX,
        Audio::Medium => 128_000,
        Audio::Low => 64_000,
    };
    // A dub in the language asked for, a creator's before an automatic one;
    // none leaves the original.
    let dub = dubs(&formats, &settings.audio_language);
    // A track marked original wins; without one, the default track, but
    // never a dubbed one (then yt-dlp is left to choose).
    let marked = formats.iter().any(|f| !f.video && f.original);
    // Nothing says which track is the original and there are tracks in
    // several languages: the default flag may sit on a dub (YouTube makes
    // a dub the default), so yt-dlp is left to choose.
    let mut spoken: Vec<&str> = formats
        .iter()
        .filter(|f| !f.video && !f.plain)
        .filter_map(|f| f.language.as_deref())
        .collect();
    spoken.sort_unstable();
    spoken.dedup();
    // Several default-looking sound tracks of one itag: the same kind of
    // stream in different languages, with nothing saying which is whose.
    let mut defaults: Vec<&str> = formats
        .iter()
        .filter(|f| !f.video && !f.plain && f.default_audio)
        .map(|f| f.itag.as_str())
        .collect();
    let all = defaults.len();
    defaults.sort_unstable();
    defaults.dedup();
    let unsure = !marked && (spoken.len() > 1 || defaults.len() < all);
    let own: Vec<&Format> = formats
        .iter()
        .filter(|f| !f.video && !unsure && if marked { f.original } else { f.default_audio })
        .collect();
    let audio = loudest(&dub, limit).or_else(|| loudest(&own, limit))?;
    // The addresses were issued for the User-Agent the request went with.
    let config = stream_config::current();
    let user_agent = config.quick.user_agent();
    let all: Vec<Value> = formats.iter().map(|f| as_ytdlp(f, user_agent)).collect();
    Some(json!({
        "id": details.get("videoId"),
        "title": details.get("title"),
        "duration": number(details.get("lengthSeconds")),
        "live_status": "not_live",
        "formats": all,
        "requested_formats": [as_ytdlp(video, user_agent), as_ytdlp(audio, user_agent)],
        "http_headers": {"User-Agent": user_agent}
    }))
}

/// The `/player` request for the video id [id], as JSON `{body, headers,
/// tv: {body, headers}}`, `tv` being the signed-out TV client's request
/// for when this one is refused. Free it with `lumtub_string_free`.
///
/// # Safety
/// [id] must point to [len] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_quick_request(id: *const u8, len: usize) -> *mut c_char {
    // SAFETY: The caller passes `id` pointing at `len` readable bytes, per this function's `#
    // Safety`.
    let id = unsafe { lumtub_ffi::text(id, len) };
    lumtub_ffi::give_json(&json!({
        "body": request(id),
        "headers": headers(),
        "tv": crate::tv_history::anonymous_player(id)
    }))
}

/// YouTube's experiment that lets a client without a PO token read only the
/// first minute or so of its streams (from `fexp`, 2026-12): the rest, and
/// at times the sound from its first byte, is answered with 403.
const TOKEN_EXPERIMENT: &str = "52227522";

/// Whether the `/player` answer [player] was given under
/// [TOKEN_EXPERIMENT]. YouTube puts a visitor in it, not a video: asked as
/// another visitor, the answer is most often free of it.
pub fn cut_short(player: &Value) -> bool {
    player
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| lumtub_net::encoding::query(f.get("url")?.as_str()?, "fexp"))
        .any(|ids| ids.split(',').any(|id| id == TOKEN_EXPERIMENT))
}

/// The headers the `/player` request goes with.
pub fn headers() -> Value {
    let config = stream_config::current();
    let client = &config.quick;
    json!({
        "X-YouTube-Client-Name": client.id.to_string(),
        "X-YouTube-Client-Version": client.version(),
        "User-Agent": client.user_agent(),
        "Origin": "https://www.youtube.com"
    })
}

/// [info] for the `/player` answer [player] and the format policy settings
/// [settings] (as `lumtub_format_policy` takes them), as JSON; null when the
/// video cannot be started this way. Free it with `lumtub_string_free`.
///
/// # Safety
/// Both must point to that many bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_quick_info(
    player: *const u8,
    player_len: usize,
    settings: *const u8,
    settings_len: usize,
) -> *mut c_char {
    // SAFETY: The caller passes `settings` pointing at `settings_len` readable bytes, per this
    // function's `# Safety`.
    let settings: Settings =
        serde_json::from_str(unsafe { lumtub_ffi::text(settings, settings_len) })
            .unwrap_or_default();
    // SAFETY: The caller passes `player` pointing at `player_len` readable bytes, per this
    // function's `# Safety`.
    let Ok(player) =
        serde_json::from_str::<Value>(unsafe { lumtub_ffi::outside(player, player_len) })
    else {
        return std::ptr::null_mut();
    };
    match info(&player, &settings) {
        Some(info) => lumtub_ffi::give_json(&info),
        None => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumtub_player::resolved::{Ask, summary};

    fn stream(itag: u32, mime: &str, height: u32, bitrate: u64) -> Value {
        let mut f = json!({"itag": itag, "url": format!("https://rr1.googlevideo.com/videoplayback?expire=1900003600&c=VISIONOS&itag={itag}"), "mimeType": mime, "bitrate": bitrate, "contentLength": "1000"});
        if height > 0 {
            f["height"] = json!(height);
            f["width"] = json!(height * 16 / 9);
            f["fps"] = json!(30);
        }
        f
    }

    fn player() -> Value {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": "abc", "title": "T", "lengthSeconds": "60"},
            "streamingData": {"adaptiveFormats": [
                stream(137, "video/mp4; codecs=\"avc1.640028\"", 1080, 4_000_000),
                stream(248, "video/webm; codecs=\"vp9\"", 1080, 2_500_000),
                stream(399, "video/mp4; codecs=\"av01.0.08M.08\"", 1080, 2_000_000),
                stream(313, "video/webm; codecs=\"vp9\"", 2160, 15_000_000),
                stream(136, "video/mp4; codecs=\"avc1.4d401f\"", 720, 1_500_000),
                stream(140, "audio/mp4; codecs=\"mp4a.40.2\"", 0, 130_000),
                stream(251, "audio/webm; codecs=\"opus\"", 0, 140_000),
                stream(250, "audio/webm; codecs=\"opus\"", 0, 70_000),
            ]}
        })
    }

    #[test]
    fn a_live_stream_that_just_ended_says_how_long_its_fragments_are() {
        let mut ended_one = player();
        ended_one["videoDetails"]["isPostLiveDvr"] = json!(true);
        let settings = Settings::default();
        assert_eq!(info(&ended_one, &settings), None);
        assert_eq!(ended(&player(), &settings), None);
        // Nothing says how long a fragment is: left to yt-dlp.
        assert_eq!(ended(&ended_one, &settings), None);
        let formats = ended_one["streamingData"]["adaptiveFormats"].as_array_mut();
        for format in formats.expect("formats") {
            format["targetDurationSec"] = json!(2);
        }
        let found = ended(&ended_one, &settings).expect("a start");
        assert_eq!(found["live_status"], "post_live");
        let tracks = found["requested_formats"].as_array().expect("tracks");
        assert_eq!(tracks.len(), 2);
        assert!(tracks.iter().all(|t| t["target_duration"] == 2.0));
    }

    fn picked(info: &Value) -> Vec<String> {
        info["requested_formats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["format_id"].as_str().unwrap().to_owned())
            .collect()
    }

    fn settings(json: &str) -> Settings {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn picks_like_the_format_policy() {
        // Without verified hardware decoding: 1080p is the cap and H.264 first.
        let auto = info(&player(), &settings(r#"{"maxHeight":1080}"#)).unwrap();
        assert_eq!(picked(&auto), ["137", "251"]);
        let vp9 = info(&player(), &settings(r#"{"hardware":["vp9"]}"#)).unwrap();
        assert_eq!(picked(&vp9), ["313", "251"]);
        let no_vp9 = info(
            &player(),
            &settings(r#"{"hardware":["av1"],"disabled":["vp9"]}"#),
        )
        .unwrap();
        assert_eq!(picked(&no_vp9), ["399", "251"]);
        let low = info(&player(), &settings(r#"{"maxHeight":720,"audio":"low"}"#)).unwrap();
        assert_eq!(picked(&low), ["136", "250"]);
    }

    #[test]
    fn standard_range_before_hdr_unless_quality_first() {
        let mut p = player();
        let mut hdr = stream(
            337,
            "video/webm; codecs=\"vp09.02.51.10.01.09.16.09.00\"",
            2160,
            30_000_000,
        );
        hdr["colorInfo"] =
            json!({"transferCharacteristics": "COLOR_TRANSFER_CHARACTERISTICS_SMPTEST2084"});
        p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap()
            .push(hdr);
        let auto = info(&p, &settings(r#"{"hardware":["vp9"]}"#)).unwrap();
        assert_eq!(picked(&auto), ["313", "251"]);
        let quality = info(
            &p,
            &settings(r#"{"strategy":"quality","hardware":["vp9"]}"#),
        )
        .unwrap();
        assert_eq!(picked(&quality)[0], "337");
    }

    #[test]
    fn hdr_first_on_a_screen_that_shows_it() {
        let mut p = player();
        // Smaller than the standard range one: the range decides, not the
        // bitrate.
        let mut hdr = stream(
            337,
            "video/webm; codecs=\"vp09.02.51.10.01.09.16.09.00\"",
            2160,
            1_000_000,
        );
        hdr["colorInfo"] =
            json!({"transferCharacteristics": "COLOR_TRANSFER_CHARACTERISTICS_SMPTEST2084"});
        p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap()
            .push(hdr);
        let shown = info(&p, &settings(r#"{"nativeHdr":true,"hardware":["vp9"]}"#)).unwrap();
        assert_eq!(picked(&shown)[0], "337");
        let video = &shown["requested_formats"][0];
        assert_eq!(video["dynamic_range"], "HDR10");
        let standard = info(&p, &settings(r#"{"hardware":["vp9"]}"#)).unwrap();
        assert_eq!(picked(&standard)[0], "313");
        assert_eq!(standard["requested_formats"][0]["dynamic_range"], "SDR");
    }

    #[test]
    fn plays_directly_through_the_resolved_summary() {
        let info = info(&player(), &settings(r#"{"maxHeight":1080}"#)).unwrap();
        let s = summary(
            &info,
            &Ask {
                fetched: 1_900_000_000,
                ..Ask::default()
            },
        );
        assert_eq!(s.clients, ["VISIONOS"]);
        assert_eq!(s.streams.unwrap().len(), 2);
        assert_eq!(s.all_heights, [2160, 1080, 720]);
        assert_eq!(
            s.user_agent.as_deref(),
            Some(stream_config::built_in().quick.user_agent())
        );
    }

    #[test]
    fn reads_the_tracks_from_the_address_when_the_format_leaves_them_out() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        for (lang, content, bitrate) in [
            ("ar", "dubbed", 128_800),
            ("pt", "dubbed", 130_100),
            ("es", "dubbed", 130_600),
            ("en", "original", 124_300),
        ] {
            let mut f = stream(251, "audio/webm; codecs=\"opus\"", 0, bitrate);
            let url = format!(
                "{}&xtags=acont%3D{content}%3Alang%3D{lang}",
                f["url"].as_str().unwrap()
            );
            f["url"] = json!(url);
            list.push(f);
        }
        let mut drc = stream(251, "audio/webm; codecs=\"opus\"", 0, 140_000);
        drc["url"] = json!(format!(
            "{}&xtags=acont%3Doriginal%3Adrc%3D1%3Alang%3Den",
            drc["url"].as_str().unwrap()
        ));
        list.push(drc);
        let own = info(&p, &settings("{}")).unwrap();
        assert_eq!(own["requested_formats"][1]["language"], json!("en"));
        assert_eq!(own["requested_formats"][1]["abr"], json!(124.3));
        let dub = info(&p, &settings(r#"{"audioLanguage":"es"}"#)).unwrap();
        assert_eq!(dub["requested_formats"][1]["language"], json!("es"));
    }

    #[test]
    fn same_itag_tracks_with_nothing_to_tell_them_apart_are_left_to_ytdlp() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.push(stream(251, "audio/webm; codecs=\"opus\"", 0, 150_000));
        assert!(info(&p, &settings("{}")).is_none());
    }

    #[test]
    fn prefers_the_original_audio_track() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        let mut dub = stream(251, "audio/webm; codecs=\"opus\"", 0, 160_000);
        dub["audioTrack"] = json!({"audioIsDefault": false});
        list.push(dub);
        let mut drc = stream(251, "audio/webm; codecs=\"opus\"", 0, 150_000);
        drc["isDrc"] = json!(true);
        list.push(drc);
        let info = info(&p, &settings("{}")).unwrap();
        assert_eq!(info["requested_formats"][1]["abr"], json!(140.0));
    }

    #[test]
    fn an_automatic_dub_flagged_default_never_beats_the_original() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        let mut dub = stream(251, "audio/webm; codecs=\"opus\"", 0, 160_000);
        dub["audioTrack"] = json!({"id": "it.3", "audioIsDefault": true});
        dub["xtags"] = json!("acont=dubbed-auto:lang=it");
        list.push(dub);
        let mut original = stream(251, "audio/webm; codecs=\"opus\"", 0, 130_000);
        original["audioTrack"] = json!({"id": "en.4", "audioIsDefault": false});
        original["xtags"] = json!("acont=original:lang=en");
        list.push(original);
        let info = info(&p, &settings("{}")).unwrap();
        assert_eq!(info["requested_formats"][1]["abr"], json!(130.0));
    }

    fn dubbed(settings_json: &str) -> Value {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        let tracks = [
            (
                251,
                "en.4",
                "acont=original:lang=en",
                "English original",
                130_000,
            ),
            (
                252,
                "it.3",
                "acont=dubbed-auto:lang=it",
                "Italian auto-dubbed",
                140_000,
            ),
            (253, "de.3", "acont=dubbed:lang=de", "German", 120_000),
            (
                254,
                "de.2",
                "acont=dubbed-auto:lang=de",
                "German auto-dubbed",
                160_000,
            ),
        ];
        for (itag, id, xtags, name, bitrate) in tracks {
            let mut f = stream(itag, "audio/webm; codecs=\"opus\"", 0, bitrate);
            f["audioTrack"] =
                json!({"id": id, "displayName": name, "audioIsDefault": id == "en.4"});
            f["xtags"] = json!(xtags);
            list.push(f);
        }
        info(&p, &settings(settings_json)).unwrap()
    }

    #[test]
    fn a_dub_flagged_default_never_beats_an_original_named_as_such() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        let mut hindi = stream(252, "audio/webm; codecs=\"opus\"", 0, 160_000);
        hindi["audioTrack"] =
            json!({"id": "hi.3", "displayName": "Hindi (India)", "audioIsDefault": true});
        list.push(hindi);
        let mut english = stream(251, "audio/webm; codecs=\"opus\"", 0, 130_000);
        english["audioTrack"] = json!({"id": "en.4", "displayName": "English (United States) original", "audioIsDefault": false});
        list.push(english);
        let info = info(&p, &settings("{}")).unwrap();
        assert_eq!(picked(&info)[1], "251");
    }

    #[test]
    fn an_unmarked_default_among_several_languages_is_left_to_ytdlp() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        for (itag, id, default) in [(252, "hi.3", true), (251, "en.4", false)] {
            let mut f = stream(itag, "audio/webm; codecs=\"opus\"", 0, 130_000);
            f["audioTrack"] = json!({"id": id, "audioIsDefault": default});
            list.push(f);
        }
        assert!(info(&p, &settings("{}")).is_none());
        // Asking for Hindi still plays it.
        let hindi = info(&p, &settings(r#"{"audioLanguage":"hi"}"#)).unwrap();
        assert_eq!(picked(&hindi)[1], "252");
    }

    #[test]
    fn plays_the_original_unless_a_dub_is_asked_for() {
        assert_eq!(picked(&dubbed("{}"))[1], "251");
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":""}"#))[1], "251");
    }

    #[test]
    fn plays_the_dub_in_the_language_chosen() {
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":"it"}"#))[1], "252");
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":"IT"}"#))[1], "252");
        // The creator's dub beats an automatic one, whatever the bitrate.
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":"de"}"#))[1], "253");
        // Asking for the original's own language plays the original.
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":"en"}"#))[1], "251");
    }

    #[test]
    fn falls_back_to_the_original_without_a_dub_in_the_language() {
        assert_eq!(picked(&dubbed(r#"{"audioLanguage":"ja"}"#))[1], "251");
    }

    #[test]
    fn says_the_language_and_kind_of_each_audio_format() {
        let info = dubbed("{}");
        let notes: Vec<&str> = info["formats"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["language"].as_str())
            .collect();
        assert_eq!(notes, ["en", "it", "de", "de"]);
        assert_eq!(info["formats"][6]["audio_content"], json!("dubbed-auto"));
    }

    #[test]
    fn dubs_are_left_to_ytdlp_when_no_track_is_marked_original() {
        let mut p = player();
        let list = p["streamingData"]["adaptiveFormats"]
            .as_array_mut()
            .unwrap();
        list.retain(|f| f["mimeType"].as_str().unwrap().starts_with("video/"));
        let mut dub = stream(251, "audio/webm; codecs=\"opus\"", 0, 160_000);
        dub["audioTrack"] = json!({"id": "it.3", "audioIsDefault": true});
        dub["xtags"] = json!("acont=dubbed-auto:lang=it");
        list.push(dub);
        assert!(info(&p, &settings("{}")).is_none());
    }

    #[test]
    fn leaves_the_rest_to_ytdlp() {
        let s = settings("{}");
        let mut live = player();
        live["videoDetails"]["isLive"] = json!(true);
        assert!(info(&live, &s).is_none());
        let mut refused = player();
        refused["playabilityStatus"]["status"] = json!("LOGIN_REQUIRED");
        assert!(info(&refused, &s).is_none());
        let mut ciphered = player();
        ciphered["streamingData"]["adaptiveFormats"][0]
            .as_object_mut()
            .unwrap()
            .remove("url");
        assert!(info(&ciphered, &s).is_none());
        assert!(info(&player(), &settings(r#"{"disabled":["h264","vp9","av1"]}"#)).is_none());
    }

    #[test]
    fn a_visitor_in_the_token_experiment_is_told_by_the_addresses() {
        let player =
            |url: &str| json!({"streamingData": {"adaptiveFormats": [{"itag": 18}, {"url": url}]}});
        let at = "https://rr1.googlevideo.com/videoplayback?expire=1&fexp=";
        assert!(cut_short(&player(&format!(
            "{at}51552689%2C52227522%2C51565116&c=X"
        ))));
        assert!(!cut_short(&player(&format!("{at}51552689%2C522275220"))));
        assert!(!cut_short(&player(
            "https://rr1.googlevideo.com/videoplayback?c=X"
        )));
        assert!(!cut_short(
            &json!({"playabilityStatus": {"status": "ERROR"}})
        ));
    }
}
