//! What to cast of a video (lib/cast/cast_stream.dart): the best picture
//! and sound files of a yt-dlp extraction for the core's cast server to
//! join, or else one progressive mp4 with both.

use lumtub_core::format_policy::Codec;
use serde_json::Value;

/// TVs and Chromecasts decode H.264 up to 1080p everywhere; more is a gamble.
pub(crate) const MAX_HEIGHT: u32 = 1080;

fn is_h264(codec: &str) -> bool {
    codec.starts_with("avc1") || codec.starts_with("h264")
}

/// Whether a stream whose codec is called [name] may play: its codec is
/// not one the playback rules turn off.
fn allows(disabled: &[Codec], name: &str) -> bool {
    let family = [
        (Codec::Av1, ["av01", "av1"].as_slice()),
        (Codec::Vp9, &["vp09", "vp9"]),
        (Codec::H264, &["avc1", "avc3", "h264"]),
        (Codec::Vp8, &["vp08", "vp8"]),
    ]
    .into_iter()
    .find(|(_, prefixes)| prefixes.iter().any(|p| name.to_lowercase().starts_with(p)));
    family.is_none_or(|(codec, _)| !disabled.contains(&codec))
}

/// A single progressive address a TV can play without extra headers.
#[derive(Debug, PartialEq)]
pub(crate) struct Source {
    pub(crate) url: String,
    pub(crate) height: u32,
}

fn text<'a>(format: &'a Value, key: &str) -> &'a str {
    format.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number(format: &Value, key: &str) -> Option<f64> {
    format.get(key).and_then(Value::as_f64)
}

/// The best file of a yt-dlp extraction with picture and sound together and
/// no fragments (format 22 or 18 style): mp4, H.264 first, then the highest
/// picture up to 1080p, skipping codecs [disabled]. None when YouTube lists
/// none.
pub(crate) fn source(info: &Value, disabled: &[Codec]) -> Option<Source> {
    let mut candidates: Vec<(u8, u8, i64, &str)> = Vec::new();
    for format in info.get("formats")?.as_array()? {
        let url = text(format, "url");
        let protocol = text(format, "protocol");
        if !url.starts_with("http")
            || !(protocol == "https" || protocol == "http")
            || format.get("fragments").is_some_and(|f| !f.is_null())
        {
            continue;
        }
        let video = format
            .get("vcodec")
            .and_then(Value::as_str)
            .unwrap_or("none");
        let audio = format
            .get("acodec")
            .and_then(Value::as_str)
            .unwrap_or("none");
        if video == "none"
            || audio == "none"
            || text(format, "ext") != "mp4"
            || !allows(disabled, video)
        {
            continue;
        }
        let height = number(format, "height").unwrap_or(0.0) as i64;
        let bitrate = number(format, "tbr").map_or(0, |t| t.round() as i64);
        // Higher tuples are better: allowed height, then H.264, then size.
        candidates.push((
            u8::from(height <= i64::from(MAX_HEIGHT)),
            u8::from(is_h264(video)),
            height * 100_000 + bitrate,
            url,
        ));
    }
    let best = candidates.into_iter().max_by_key(|c| (c.0, c.1, c.2))?;
    Some(Source {
        url: best.3.to_owned(),
        height: (best.2 / 100_000) as u32,
    })
}

/// A Piped or Invidious stream with picture and sound together: its
/// address, codec, height and bitrate.
pub(crate) struct Muxed(
    pub(crate) String,
    pub(crate) String,
    pub(crate) i64,
    pub(crate) i64,
);

/// The best muxed mp4 stream of a Piped or Invidious answer, by the same
/// rules, skipping codecs [disabled].
pub(crate) fn relay_source(streams: Vec<Muxed>, disabled: &[Codec]) -> Option<Source> {
    let rank = |s: &Muxed| {
        (if s.2 <= i64::from(MAX_HEIGHT) {
            4_000_000
        } else {
            0
        }) + (if is_h264(&s.1) { 2_000_000 } else { 0 })
            + s.2 * 1000
            + s.3 / 1000
    };
    streams
        .into_iter()
        .filter(|s| allows(disabled, &s.1))
        .max_by_key(rank)
        .map(|s| Source {
            url: s.0,
            height: s.2.max(0) as u32,
        })
}

/// A picture stream and a sound stream the core's cast server joins for a
/// TV, or, for [sound], the sound stream alone with an empty picture (native/lumtub_core/src/cast.rs): MP4 or WebM files with an index.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Split {
    pub(crate) video: String,
    pub(crate) video_size: u64,
    pub(crate) audio: String,
    pub(crate) audio_size: u64,
    pub(crate) height: u32,
    pub(crate) fps: u32,
    /// h264, vp9 or av1.
    pub(crate) codec: &'static str,
    /// yt-dlp's format ids of the two streams, to find them again in a
    /// newer extraction.
    pub(crate) video_format: String,
    pub(crate) audio_format: String,
}

impl Split {
    /// When YouTube stops accepting the addresses, from their `expire`, in
    /// seconds since 1970.
    pub(crate) fn expires(&self) -> Option<u64> {
        let address = if self.video.is_empty() {
            &self.audio
        } else {
            &self.video
        };
        reqwest::Url::parse(address)
            .ok()?
            .query_pairs()
            .find(|(key, _)| key == "expire")?
            .1
            .parse()
            .ok()
    }

    /// The same two streams in a newer yt-dlp extraction [info], with fresh
    /// addresses; none when it lacks either.
    pub(crate) fn renewed_from(&self, info: &Value) -> Option<Split> {
        let formats = info.get("formats")?.as_array()?;
        let url = |id: &str| {
            formats
                .iter()
                .find(|f| text(f, "format_id") == id && f.get("url").is_some_and(Value::is_string))
                .map(|f| text(f, "url").to_owned())
        };
        Some(Split {
            video: if self.video.is_empty() {
                String::new()
            } else {
                url(&self.video_format)?
            },
            audio: url(&self.audio_format)?,
            ..self.clone()
        })
    }

    /// Whether this is the sound alone ([sound]), with no picture.
    pub(crate) fn is_sound(&self) -> bool {
        self.video.is_empty()
    }

    /// Whether the picture fits an MPEG transport stream, which DLNA
    /// renderers take most reliably.
    pub(crate) fn fits_transport_stream(&self) -> bool {
        self.codec == "h264"
    }
}

fn size_of(format: &Value) -> u64 {
    if let Some(size) = number(format, "filesize") {
        return size as u64;
    }
    reqwest::Url::parse(text(format, "url"))
        .ok()
        .and_then(|u| {
            u.query_pairs()
                .find(|(key, _)| key == "clen")
                .and_then(|(_, v)| v.parse().ok())
        })
        .unwrap_or(0)
}

/// The picture codec of a yt-dlp format a TV may be sent, or none.
fn cast_codec(format: &Value) -> Option<&'static str> {
    let video = format
        .get("vcodec")
        .and_then(Value::as_str)
        .unwrap_or("none");
    let ext = text(format, "ext");
    if is_h264(video) && ext == "mp4" {
        Some("h264")
    } else if (video.starts_with("vp09") || video == "vp9") && ext == "webm" {
        Some("vp9")
    } else if video.starts_with("av01") && ext == "mp4" {
        Some("av1")
    } else {
        None
    }
}

/// Whether a yt-dlp format is a main AAC sound-only file: not a
/// dynamic-range-compressed copy.
fn is_cast_audio(format: &Value) -> bool {
    let v = format
        .get("vcodec")
        .and_then(Value::as_str)
        .unwrap_or("none");
    let a = format
        .get("acodec")
        .and_then(Value::as_str)
        .unwrap_or("none");
    if v != "none" || !a.starts_with("mp4a") || !matches!(text(format, "ext"), "m4a" | "mp4") {
        return false;
    }
    let note = format!(
        "{} {}",
        text(format, "format_note"),
        text(format, "format_id")
    );
    !note.to_lowercase().contains("drc")
}

/// The original or default track first, then about 128 kbit/s AAC LC.
fn audio_rank(format: &Value) -> (i64, i64, i64, i64) {
    let int = |key: &str| number(format, key).map_or(0, |n| n.round() as i64);
    let abr = int("abr");
    (int("language_preference"), i64::from(abr <= 160), abr, 0)
}

/// Whether a yt-dlp format is a plain https file of known size.
fn is_plain(format: &Value) -> bool {
    text(format, "url").starts_with("https://")
        && text(format, "protocol") == "https"
        && format.get("fragments").is_none_or(Value::is_null)
        && format.get("has_drm") != Some(&Value::Bool(true))
}

/// A format with the tuple it is ranked by.
type Ranked<'a> = (&'a Value, (i64, i64, i64, i64));

/// The best picture up to [max_height] and the main AAC sound of a yt-dlp
/// extraction, as plain https files of known size. Up to 1080p only H.264
/// is taken, which nearly every TV decodes; above it VP9 or AV1 too (H.264
/// first, then VP9, at the same height and frame rate). None when YouTube
/// lists no such pair.
pub(crate) fn split(info: &Value, max_height: u32) -> Option<Split> {
    let rank_of = |codec: &str| match codec {
        "h264" => 2,
        "vp9" => 1,
        _ => 0,
    };
    let mut video: Option<Ranked> = None;
    let mut audio: Option<Ranked> = None;
    for format in info.get("formats")?.as_array()? {
        if !is_plain(format) || size_of(format) == 0 {
            continue;
        }
        let v = format
            .get("vcodec")
            .and_then(Value::as_str)
            .unwrap_or("none");
        let a = format
            .get("acodec")
            .and_then(Value::as_str)
            .unwrap_or("none");
        let int =
            |key: &str, default: i64| number(format, key).map_or(default, |n| n.round() as i64);
        if a == "none" && v != "none" {
            let Some(codec) = cast_codec(format) else {
                continue;
            };
            if max_height <= MAX_HEIGHT && codec != "h264" {
                continue;
            }
            let height = number(format, "height").map_or(0, |h| h as i64);
            if height <= 0 || height > i64::from(max_height) {
                continue;
            }
            let rank = (height, int("fps", 30), rank_of(codec), int("tbr", 0));
            if video.is_none_or(|(_, best)| rank > best) {
                video = Some((format, rank));
            }
        } else if is_cast_audio(format) {
            let rank = audio_rank(format);
            if audio.is_none_or(|(_, best)| rank > best) {
                audio = Some((format, rank));
            }
        }
    }
    let ((video, (height, fps, ..)), (audio, _)) = (video?, audio?);
    Some(Split {
        video: text(video, "url").to_owned(),
        video_size: size_of(video),
        audio: text(audio, "url").to_owned(),
        audio_size: size_of(audio),
        height: height as u32,
        fps: fps as u32,
        codec: cast_codec(video)?,
        video_format: text(video, "format_id").to_owned(),
        audio_format: text(audio, "format_id").to_owned(),
    })
}

/// The best sound of a yt-dlp extraction for a speaker, as a [Split] with
/// no picture: the main AAC file (itag 140 and its kind), a plain https file
/// of known size, which the cast server serves as `audio/mp4`. None when
/// YouTube lists none.
pub(crate) fn sound(info: &Value) -> Option<Split> {
    let mut best: Option<Ranked> = None;
    for f in info.get("formats")?.as_array()? {
        if is_cast_audio(f) && is_plain(f) && size_of(f) > 0 {
            let rank = audio_rank(f);
            if best.is_none_or(|(_, top)| rank > top) {
                best = Some((f, rank));
            }
        }
    }
    let (audio, _) = best?;
    Some(Split {
        video: String::new(),
        video_size: 0,
        audio: text(audio, "url").to_owned(),
        audio_size: size_of(audio),
        height: 0,
        fps: 0,
        codec: "aac",
        video_format: String::new(),
        audio_format: text(audio, "format_id").to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn video(id: &str, codec: &str, ext: &str, height: u32, fps: u32, tbr: u32) -> Value {
        json!({
            "format_id": id, "url": format!("https://v.example/{id}?expire=1900000000&clen=1000"),
            "protocol": "https", "vcodec": codec, "acodec": "none", "ext": ext,
            "height": height, "fps": fps, "tbr": tbr
        })
    }

    fn sound(id: &str, abr: u32, note: &str) -> Value {
        json!({
            "format_id": id, "url": format!("https://a.example/{id}"), "protocol": "https",
            "vcodec": "none", "acodec": "mp4a.40.2", "ext": "m4a", "abr": abr,
            "filesize": 5000, "format_note": note
        })
    }

    fn muxed(id: &str, codec: &str, height: u32, tbr: u32) -> Value {
        json!({
            "format_id": id, "url": format!("https://m.example/{id}"), "protocol": "https",
            "vcodec": codec, "acodec": "mp4a.40.2", "ext": "mp4", "height": height, "tbr": tbr
        })
    }

    #[test]
    fn up_to_1080p_only_h264_is_split() {
        let info = json!({"formats": [
            video("137", "avc1.640028", "mp4", 1080, 30, 4000),
            video("248", "vp09.00.40.08", "webm", 1080, 30, 2500),
            video("299", "avc1.64002a", "mp4", 1080, 60, 7000),
            video("313", "vp09.00.50.08", "webm", 2160, 30, 12000),
            sound("140", 128, "medium"),
            sound("140-drc", 128, "medium, DRC"),
            sound("139", 48, "low"),
        ]});
        let picked = split(&info, 1080).unwrap();
        assert_eq!(
            (picked.video_format.as_str(), picked.audio_format.as_str()),
            ("299", "140")
        );
        assert_eq!(
            (picked.height, picked.fps, picked.codec),
            (1080, 60, "h264")
        );
        assert_eq!((picked.video_size, picked.audio_size), (1000, 5000));
        assert!(picked.fits_transport_stream());
        assert_eq!(picked.expires(), Some(1_900_000_000));
    }

    #[test]
    fn above_1080p_vp9_and_av1_are_taken_vp9_first() {
        let info = json!({"formats": [
            video("313", "vp09.00.50.08", "webm", 2160, 30, 12000),
            video("401", "av01.0.12M.08", "mp4", 2160, 30, 9000),
            video("137", "avc1.640028", "mp4", 1080, 30, 4000),
            sound("140", 128, "medium"),
        ]});
        let picked = split(&info, 4320).unwrap();
        assert_eq!(
            (picked.video_format.as_str(), picked.codec, picked.height),
            ("313", "vp9", 2160)
        );
        assert!(!picked.fits_transport_stream());
        assert_eq!(split(&info, 1440).unwrap().video_format, "137");
        assert_eq!(split(&info, 720), None);
    }

    #[test]
    fn the_sound_alone_is_the_main_aac_file() {
        let mut protected = sound("141", 256, "premium");
        protected["has_drm"] = json!(true);
        let info = json!({"formats": [
            video("137", "avc1.640028", "mp4", 1080, 30, 4000),
            sound("139", 48, "low"),
            sound("140-drc", 128, "medium, DRC"),
            sound("251", 160, "medium"),
            protected,
            sound("140", 128, "medium"),
        ]});
        let picked = super::sound(&info).unwrap();
        // Up to 160 kbit/s is taken, and then the higher rate.
        assert_eq!(picked.audio_format, "251");
        assert!(picked.is_sound() && picked.video.is_empty() && picked.audio_size == 5000);
        assert_eq!(picked.expires(), None);
        assert!(!picked.fits_transport_stream());
        assert_eq!(
            super::sound(&json!({"formats": [video("137", "avc1.640028", "mp4", 1080, 30, 4000)]})),
            None
        );
        assert_eq!(super::sound(&json!({})), None);
    }

    #[test]
    fn the_sound_alone_is_renewed_and_expires_by_its_own_address() {
        let mut first = sound("140", 128, "medium");
        first["url"] = json!("https://a.example/140?expire=1900000001");
        let info = json!({"formats": [first]});
        let picked = super::sound(&info).unwrap();
        assert_eq!(picked.expires(), Some(1_900_000_001));
        let mut fresh = info.clone();
        fresh["formats"][0]["url"] = json!("https://a.example/140?expire=1900009999");
        let renewed = picked.renewed_from(&fresh).unwrap();
        assert_eq!(renewed.audio, "https://a.example/140?expire=1900009999");
        assert!(renewed.is_sound());
        assert_eq!(picked.renewed_from(&json!({"formats": []})), None);
    }

    #[test]
    fn fragments_drm_and_unsized_files_are_not_split() {
        let mut fragmented = video("137", "avc1.640028", "mp4", 1080, 30, 4000);
        fragmented["fragments"] = json!([{"url": "x"}]);
        let mut unsized_one = video("299", "avc1.64002a", "mp4", 720, 30, 7000);
        unsized_one["url"] = json!("https://v.example/299");
        let info = json!({"formats": [fragmented, unsized_one, sound("140", 128, "medium")]});
        assert_eq!(split(&info, 1080), None);
        assert_eq!(split(&json!({}), 1080), None);
    }

    #[test]
    fn renewing_finds_the_same_formats_in_a_newer_extraction() {
        let info = json!({"formats": [video("137", "avc1.640028", "mp4", 1080, 30, 4000), sound("140", 128, "medium")]});
        let first = split(&info, 1080).unwrap();
        let mut fresh = info.clone();
        fresh["formats"][0]["url"] = json!("https://v.example/new?expire=1900009999");
        let renewed = first.renewed_from(&fresh).unwrap();
        assert_eq!(renewed.video, "https://v.example/new?expire=1900009999");
        assert_eq!(renewed.audio, first.audio);
        assert_eq!(renewed.video_size, first.video_size);
        assert_eq!(
            first.renewed_from(&json!({"formats": [fresh["formats"][0].clone()]})),
            None
        );
    }

    #[test]
    fn the_progressive_file_is_h264_mp4_up_to_1080p_first() {
        let info = json!({"formats": [
            muxed("22", "avc1.64001F", 720, 1500),
            muxed("18", "avc1.42001E", 360, 500),
            muxed("37", "avc1.640028", 1080, 3000),
            muxed("vp", "vp09.00.50.08", 1080, 9000),
            muxed("hi", "avc1.640033", 2160, 20000),
            video("137", "avc1.640028", "mp4", 1080, 30, 4000),
        ]});
        assert_eq!(
            source(&info, &[]),
            Some(Source {
                url: "https://m.example/37".into(),
                height: 1080
            })
        );
        assert_eq!(
            source(&info, &[Codec::H264]).unwrap().url,
            "https://m.example/vp"
        );
        assert_eq!(
            source(
                &json!({"formats": [video("137", "avc1.640028", "mp4", 1080, 30, 4000)]}),
                &[]
            ),
            None
        );
    }

    #[test]
    fn a_relay_stream_is_ranked_the_same_way() {
        let streams = vec![
            Muxed("https://r/360".into(), "avc1.42001E".into(), 360, 500_000),
            Muxed("https://r/720".into(), "avc1.64001F".into(), 720, 1_500_000),
            Muxed(
                "https://r/4k".into(),
                "avc1.640033".into(),
                2160,
                20_000_000,
            ),
        ];
        assert_eq!(relay_source(streams, &[]).unwrap().url, "https://r/720");
        assert_eq!(relay_source(Vec::new(), &[]), None);
    }

    #[test]
    fn a_disabled_codec_is_not_allowed() {
        assert!(!allows(&[Codec::Vp9], "vp09.00.50.08"));
        assert!(allows(&[Codec::Vp9], "avc1.640028"));
        assert!(allows(&[Codec::Vp9], "mp4a.40.2"));
    }
}
