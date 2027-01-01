//! A quick start for a live stream: the master playlist YouTube's `/player`
//! answer names (quick.rs asks for it), turned into the shape of yt-dlp's
//! answer with the picture the playback rules pick and the sound that goes
//! with it. Anything this cannot play directly is left to yt-dlp.
//!
//! The playlist is read once and sorted by nothing: O(n) in its lines, of
//! which at most [MAX_LINES] are read.

use std::collections::HashMap;

use lumtub_player::format_policy::{Codec, Settings};
use serde_json::{Value, json};

use crate::stream_config;

/// The most lines read; YouTube lists a few dozen.
const MAX_LINES: usize = 2_000;
/// The largest master playlist read, in bytes.
pub const MAX_BYTES: usize = 512 * 1024;

fn on_youtube(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .is_some_and(|host| host.ends_with(".googlevideo.com"))
}

/// The master playlist of the live stream the `/player` answer [player] is
/// about; none when it is not live now, has ended or cannot be played.
pub fn manifest(player: &Value) -> Option<&str> {
    let flag =
        |key: &str| player.pointer(&format!("/videoDetails/{key}")) == Some(&Value::Bool(true));
    let plays = player.pointer("/playabilityStatus/status")?.as_str()? == "OK";
    if !plays || !flag("isLive") || flag("isUpcoming") || flag("isPostLiveDvr") {
        return None;
    }
    player
        .pointer("/streamingData/hlsManifestUrl")?
        .as_str()
        .filter(|url| on_youtube(url))
}

/// Whether the `/player` answer [player] is about a stream live now that
/// has a picture taller than [height].
pub fn above(player: &Value, height: u64) -> bool {
    let formats = player.pointer("/streamingData/adaptiveFormats");
    player.pointer("/videoDetails/isLive") == Some(&Value::Bool(true))
        && formats.and_then(Value::as_array).is_some_and(|formats| {
            let mut heights = formats.iter().filter_map(|f| f["height"].as_u64());
            heights.any(|h| h > height)
        })
}

/// The attributes of a playlist tag: `A=1,B="x,y"`.
fn attributes(text: &str) -> HashMap<&str, &str> {
    let mut found = HashMap::new();
    let mut rest = text;
    while let Some((name, after)) = rest.split_once('=') {
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => match quoted.split_once('"') {
                Some((value, next)) => (value, next.strip_prefix(',').unwrap_or(next)),
                None => break,
            },
            None => after.split_once(',').unwrap_or((after, "")),
        };
        found.insert(name.trim(), value);
        rest = next;
    }
    found
}

struct Picture<'a> {
    url: &'a str,
    codec: &'a str,
    /// The sound inside the same stream, when it is not a stream of its own.
    sound: Option<&'a str>,
    /// The group its sound is in.
    group: Option<&'a str>,
    width: u32,
    height: u32,
    fps: u32,
    range: &'static str,
    bitrate: u64,
}

fn picture<'a>(tag: &'a str, url: &'a str) -> Option<Picture<'a>> {
    let tag = attributes(tag);
    let mut codec = None;
    let mut sound = None;
    for name in tag.get("CODECS")?.split(',').map(str::trim) {
        if Codec::of(name).is_some() {
            codec = Some(name);
        } else {
            sound = Some(name);
        }
    }
    let (width, height) = tag.get("RESOLUTION")?.split_once('x')?;
    let group = tag.get("AUDIO").copied();
    Some(Picture {
        url,
        codec: codec?,
        sound: sound.filter(|_| group.is_none()),
        group,
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        fps: tag
            .get("FRAME-RATE")
            .and_then(|f| f.parse::<f64>().ok())
            .map_or(0, |f| f.round() as u32),
        range: match tag.get("VIDEO-RANGE").copied() {
            Some("PQ") => "HDR10",
            Some("HLG") => "HLG",
            _ => "SDR",
        },
        bitrate: tag
            .get("BANDWIDTH")
            .and_then(|b| b.parse().ok())
            .unwrap_or(0),
    })
}

/// The number YouTube gives a stream, which its address carries.
fn itag(url: &str) -> &str {
    url.split_once("/itag/")
        .and_then(|(_, rest)| rest.split('/').next())
        .unwrap_or("hls")
}

/// yt-dlp's answer, as far as playback reads it, for the live `/player`
/// answer [player] and its [master] playlist, with the streams [settings]
/// pick as `requested_formats`; none when it lists nothing they allow, or
/// sound in several languages, which yt-dlp is left to choose from.
pub fn info(player: &Value, master: &str, settings: &Settings) -> Option<Value> {
    if !master.starts_with("#EXTM3U") {
        return None;
    }
    let mut pictures = Vec::new();
    // The sound of each group: the one marked default, else the first.
    let mut sounds: HashMap<&str, (bool, &str)> = HashMap::new();
    let mut language = None;
    let mut next = None;
    for line in master.lines().take(MAX_LINES).map(str::trim) {
        if let Some(tag) = line.strip_prefix("#EXT-X-MEDIA:") {
            let tag = attributes(tag);
            let (Some(url), Some(group)) = (tag.get("URI"), tag.get("GROUP-ID")) else {
                continue;
            };
            if tag.get("TYPE") != Some(&"AUDIO") || !on_youtube(url) {
                continue;
            }
            if let Some(spoken) = tag.get("LANGUAGE")
                && *language.get_or_insert(*spoken) != *spoken
            {
                return None;
            }
            let default = tag.get("DEFAULT") == Some(&"YES");
            let kept = sounds.entry(group).or_insert((default, url));
            if default && !kept.0 {
                *kept = (default, url);
            }
        } else if let Some(tag) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            next = Some(tag);
        } else if !line.is_empty() && !line.starts_with('#') {
            pictures.extend(
                next.take()
                    .filter(|_| on_youtube(line))
                    .and_then(|tag| picture(tag, line)),
            );
        }
    }
    let order = settings.codec_order();
    let rank = |p: &Picture| Codec::of(p.codec).and_then(|c| order.iter().position(|o| *o == c));
    let sound_of = |p: &Picture| Some(sounds.get(p.group?)?.1);
    let plays = |p: &&Picture| rank(p).is_some() && (p.sound.is_some() || sound_of(p).is_some());
    let cap = settings.max_height;
    let hdr = settings.prefers_hdr();
    let best = pictures
        .iter()
        .filter(plays)
        .filter(|p| cap == 0 || p.height <= cap)
        .max_by_key(|p| {
            (
                p.height,
                p.fps,
                (p.range != "SDR") == hdr,
                std::cmp::Reverse(rank(p)),
                p.bitrate,
            )
        })
        .or_else(|| pictures.iter().filter(plays).min_by_key(|p| p.height))?;
    // The addresses were issued for the User-Agent the request went with.
    let config = stream_config::current();
    let headers = json!({"User-Agent": config.quick.user_agent()});
    let shown = |p: &Picture| {
        json!({
            "format_id": itag(p.url),
            "url": p.url,
            "protocol": "m3u8_native",
            "vcodec": p.codec,
            "acodec": p.sound.unwrap_or("none"),
            "width": p.width,
            "height": p.height,
            "fps": p.fps,
            "dynamic_range": p.range,
            "tbr": p.bitrate as f64 / 1000.0,
            "http_headers": headers,
        })
    };
    let mut asked = vec![shown(best)];
    if let Some(url) = sound_of(best) {
        asked.push(json!({
            "format_id": itag(url),
            "url": url,
            "protocol": "m3u8_native",
            "vcodec": "none",
            "acodec": "mp4a.40.2",
            "http_headers": headers,
        }));
    }
    let details = player.get("videoDetails")?;
    Some(json!({
        "id": details.get("videoId"),
        "title": details.get("title"),
        "live_status": "is_live",
        "formats": pictures.iter().map(shown).collect::<Vec<_>>(),
        "requested_formats": asked,
        "http_headers": headers,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "https://manifest.googlevideo.com/api/manifest";

    fn player() -> Value {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": "abcdefghijk", "title": "Harbour camera", "isLive": true},
            "streamingData": {"hlsManifestUrl": format!("{HOST}/hls_variant/id/x/file/index.m3u8")}
        })
    }

    fn stream(itag: u32, codecs: &str, size: &str, extra: &str) -> String {
        format!(
            "#EXT-X-STREAM-INF:BANDWIDTH={itag}000,CODECS=\"{codecs}\",RESOLUTION={size},FRAME-RATE=30{extra}\n{HOST}/hls_playlist/id/x/itag/{itag}/playlist/index.m3u8\n"
        )
    }

    fn sound(itag: u32, extra: &str) -> String {
        format!(
            "#EXT-X-MEDIA:URI=\"{HOST}/hls_playlist/id/x/itag/{itag}/playlist/index.m3u8\",TYPE=AUDIO,GROUP-ID=\"{itag}\",NAME=\"Default\"{extra}\n"
        )
    }

    /// Picture and sound apart, as YouTube gives them to its visionOS client.
    fn apart() -> String {
        [
            "#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n".to_owned(),
            sound(233, ",DEFAULT=YES,AUTOSELECT=YES"),
            sound(234, ",DEFAULT=YES,AUTOSELECT=YES"),
            stream(
                229,
                "mp4a.40.5,avc1.4D4015",
                "426x240",
                ",VIDEO-RANGE=SDR,AUDIO=\"233\",CLOSED-CAPTIONS=NONE",
            ),
            stream(
                270,
                "mp4a.40.2,avc1.640028",
                "1920x1080",
                ",VIDEO-RANGE=SDR,AUDIO=\"234\",CLOSED-CAPTIONS=NONE",
            ),
            stream(
                614,
                "mp4a.40.2,vp09.00.40.08",
                "1920x1080",
                ",VIDEO-RANGE=SDR,AUDIO=\"234\"",
            ),
            stream(
                625,
                "mp4a.40.2,vp09.00.50.08",
                "3840x2160",
                ",VIDEO-RANGE=SDR,AUDIO=\"234\"",
            ),
        ]
        .concat()
    }

    fn settings(text: &str) -> Settings {
        serde_json::from_str(text).unwrap()
    }

    fn picked(info: &Value) -> Vec<&str> {
        info["requested_formats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["format_id"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn a_live_stream_says_whether_it_has_more_than_a_height() {
        let player = |live: bool| {
            json!({
                "videoDetails": {"isLive": live},
                "streamingData": {"adaptiveFormats": [{"itag": 140}, {"height": 1440}]},
            })
        };
        assert!(above(&player(true), 1080));
        assert!(!above(&player(true), 1440) && !above(&player(false), 1080));
        assert!(!above(&json!({}), 1080));
    }

    #[test]
    fn only_a_stream_live_now_has_a_playlist_to_start_from() {
        assert!(manifest(&player()).is_some());
        for (at, value) in [
            ("/videoDetails/isLive", json!(false)),
            ("/playabilityStatus/status", json!("LOGIN_REQUIRED")),
            (
                "/streamingData/hlsManifestUrl",
                json!("https://googlevideo.com.example/index.m3u8"),
            ),
            (
                "/streamingData/hlsManifestUrl",
                json!("http://manifest.googlevideo.com/index.m3u8"),
            ),
        ] {
            let mut player = player();
            *player.pointer_mut(at).unwrap() = value;
            assert!(manifest(&player).is_none(), "{at}");
        }
        let mut soon = player();
        soon["videoDetails"]["isUpcoming"] = json!(true);
        assert!(manifest(&soon).is_none());
    }

    #[test]
    fn the_picture_follows_the_rules_and_brings_the_sound_of_its_group() {
        let master = apart();
        let of = |rules: &str| info(&player(), &master, &settings(rules)).unwrap();
        assert_eq!(picked(&of("{}")), ["625", "234"]);
        assert_eq!(picked(&of(r#"{"maxHeight":300}"#)), ["229", "233"]);
        // Nothing within the cap: the lowest there is.
        assert_eq!(picked(&of(r#"{"maxHeight":144}"#)), ["229", "233"]);
        let h264 = of(r#"{"maxHeight":1080,"disabled":["vp9"]}"#);
        assert_eq!(picked(&h264), ["270", "234"]);
        assert_eq!(h264["live_status"], "is_live");
        assert_eq!(h264["requested_formats"][0]["acodec"], "none");
        assert_eq!(h264["formats"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn a_stream_with_its_sound_inside_is_one_address() {
        let master = format!(
            "#EXTM3U\n{}{}",
            stream(93, "mp4a.40.2,avc1.4D401E", "640x360", ""),
            stream(96, "mp4a.40.2,avc1.640028", "1920x1080", "")
        );
        let info = info(&player(), &master, &settings("{}")).unwrap();
        assert_eq!(picked(&info), ["96"]);
        assert_eq!(info["requested_formats"][0]["acodec"], "mp4a.40.2");
    }

    #[test]
    fn what_cannot_be_read_or_chosen_is_left_to_ytdlp() {
        let none = |master: &str, rules: &str| info(&player(), master, &settings(rules)).is_none();
        assert!(none("<html></html>", "{}"));
        assert!(none("#EXTM3U\n", "{}"));
        assert!(none(&apart(), r#"{"disabled":["vp9","h264"]}"#));
        // A picture whose sound the playlist does not name.
        let silent = stream(270, "avc1.640028", "1920x1080", ",AUDIO=\"9\"");
        assert!(none(&format!("#EXTM3U\n{silent}"), "{}"));
        // Sound in several languages.
        let dubbed = format!(
            "#EXTM3U\n{}{}{}",
            sound(234, ",LANGUAGE=\"en\",DEFAULT=YES"),
            sound(234, ",LANGUAGE=\"es\""),
            stream(270, "avc1.640028", "1920x1080", ",AUDIO=\"234\"")
        );
        assert!(none(&dubbed, "{}"));
        // An address outside YouTube.
        let elsewhere = apart().replace("manifest.googlevideo.com", "example.com");
        assert!(none(&elsewhere, "{}"));
    }
}
