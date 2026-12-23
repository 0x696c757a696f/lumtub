//! A downloaded video plays from its file, offline too
//! (lib/app/playback_open.dart `_openLocal`): what the player opens, the
//! subtitles, chapters and SponsorBlock segments saved with it, and what
//! the watch page says of it without YouTube. The files are read off the
//! UI thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lumtub_downloads::local::LocalVideo;
use lumtub_net::http;
use lumtub_player::format_policy::{Codec, Settings};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::details::{Chapter, WatchDetails};
use crate::extras::SkipSegment;
use crate::stream::{self, Addresses, Playable};
use crate::subtitles::{self, Kind, Track};
use crate::{downloads, youtube};

/// How long the start of a download saved without subtitles waits for the
/// ones YouTube has.
const SUBTITLE_WAIT: Duration = Duration::from_secs(2);
/// The largest subtitle file read, in bytes.
const MAX_SUBTITLE: u64 = 16 * 1024 * 1024;

/// How a downloaded video plays.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SavedFile {
    /// The file holds no picture.
    pub sound_only: bool,
    /// The codec the playback rules disable, such as `AV1`: the video is
    /// streamed instead. Empty when the file plays.
    pub refused: String,
}

/// The finished download of video [id]; none without one whose file is
/// there.
async fn find(id: &str) -> Option<LocalVideo> {
    let id = id.to_owned();
    http::runtime()
        .spawn_blocking(move || LocalVideo::read(&downloads::finished_file(&id)?))
        .await
        .ok()
        .flatten()
}

/// The codec [settings] keep [video] from playing in, if they do.
fn refused(video: &LocalVideo, settings: &Settings) -> Option<Codec> {
    video.codec().filter(|c| !settings.allows(*c))
}

/// The finished download of [id] when it plays from its file.
async fn playing(id: &str) -> Option<LocalVideo> {
    let (width, height) = stream::screen();
    let settings = stream::settings(width, height, 0);
    find(id)
        .await
        .filter(|video| refused(video, &settings).is_none())
}

/// What a finished download of a video means for opening it.
pub(crate) enum Found {
    /// It plays from its file.
    Plays(Box<(Playable, Addresses)>),
    /// The rules disable its codec, so the video is streamed.
    Refused(SavedFile),
}

/// The finished download of [id] under [settings]; none without one.
pub(crate) async fn open(id: &str, settings: &Settings) -> Option<Found> {
    let video = find(id).await?;
    if let Some(codec) = refused(&video, settings) {
        crate::app_warn!(
            "The download of {id} is {}, a codec the playback rules disable; playing online instead",
            codec.label()
        );
        return Some(Found::Refused(SavedFile {
            sound_only: false,
            refused: codec.label().to_owned(),
        }));
    }
    let mut tracks = saved_tracks(&video);
    // A download with no subtitles of its own, or only a bilingual file,
    // takes YouTube's when it answers in time.
    if tracks.iter().all(|t| t.language.contains('+')) {
        let asked = id.to_owned();
        let online = youtube::on_core(async move {
            tokio::time::timeout(SUBTITLE_WAIT, youtube::player(&asked))
                .await
                .map_err(|_| "no answer in time".to_owned())?
        })
        .await
        .map(|player| subtitles::with_offers(subtitles::from_player(&player)));
        match online {
            Ok(found) if !found.is_empty() => tracks = found,
            Ok(_) => {}
            Err(_) => crate::app_info!("The download of {id} keeps its own subtitles"),
        }
    }
    crate::app_info!("{id} plays from its download");
    Some(Found::Plays(Box::new(ready(id, &video, tracks))))
}

/// The subtitles saved with [video].
fn saved_tracks(video: &LocalVideo) -> Vec<Track> {
    video
        .subtitles()
        .into_iter()
        .map(|(path, language)| Track {
            language,
            name: String::new(),
            url: path.to_string_lossy().into_owned(),
            kind: Kind::Uploaded,
        })
        .collect()
}

/// [video] for the player, with subtitles [tracks].
fn ready(id: &str, video: &LocalVideo, tracks: Vec<Track>) -> (Playable, Addresses) {
    let (menu, subtitles) = stream::split(tracks);
    let playable = Playable {
        source: 0.0,
        title: video.text("title").to_owned(),
        height: 0.0,
        codec: video.text("vcodec").to_owned(),
        seconds: video.info.get("duration").and_then(Value::as_f64),
        qualities: Vec::new(),
        heatmap: String::new(),
        storyboard: None,
        subtitles: menu,
        audio_languages: Vec::new(),
        saved: Some(SavedFile {
            sound_only: video.sound_only(),
            refused: String::new(),
        }),
    };
    let addresses = Addresses {
        id: id.to_owned(),
        video: video.file.to_string_lossy().into_owned(),
        audio: None,
        user_agent: String::new(),
        proxy: None,
        subtitles,
        speech: None,
        loudness: None,
        storyboard: None,
        live: None,
    };
    (playable, addresses)
}

/// The language of the saved subtitle at [path] (`<name>.en.vtt`), empty
/// for an address.
pub(crate) fn language_of(path: &str) -> &str {
    if path.contains("://") {
        return "";
    }
    Path::new(path)
        .file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once('.'))
        .map_or("", |(_, tag)| tag.strip_suffix("-orig").unwrap_or(tag))
}

/// The saved subtitle at [path], as [Addresses::subtitle] gives it; none
/// for an address.
pub(crate) fn subtitle(path: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    if path.contains("://") {
        return None;
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.extension().is_some_and(|e| e == "vtt" || e == "srt") {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_SUBTITLE)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// The SponsorBlock segments saved with the download of [id] that plays;
/// none when they are to be asked for.
pub(crate) async fn segments(id: &str) -> Option<Vec<SkipSegment>> {
    let saved = playing(id).await?.segments()?;
    Some(
        saved
            .into_iter()
            .map(|s| SkipSegment {
                start: s.start as f64 / 1000.0,
                end: s.end as f64 / 1000.0,
                category: s.category,
            })
            .collect(),
    )
}

/// [answer] (YouTube's details of video [id]) with the chapters of the
/// download that plays, whose times are the file's; what was saved with a
/// download when YouTube gave none.
pub(crate) async fn details(
    id: &str,
    answer: Result<WatchDetails, String>,
    language: &str,
) -> Result<WatchDetails, String> {
    let Some(video) = playing(id).await else {
        return answer;
    };
    let mut details = match answer {
        Ok(details) => details,
        Err(e) if video.text("title").is_empty() => return Err(e),
        Err(_) => crate::details::saved(&video.info, language),
    };
    let chapters = chapters(&video);
    if chapters.len() > 1 {
        details.chapters = chapters;
    }
    Ok(details)
}

/// The chapters saved with [video], in order.
fn chapters(video: &LocalVideo) -> Vec<Chapter> {
    let list = video.info.get("chapters").and_then(Value::as_array);
    let mut chapters: Vec<Chapter> = list
        .into_iter()
        .flatten()
        .take(crate::details::MAX_CHAPTERS)
        .filter_map(|c| {
            Some(Chapter {
                start: c.get("start_time")?.as_f64().filter(|s| *s >= 0.0)?,
                title: c.get("title")?.as_str()?.trim().to_owned(),
            })
        })
        .collect();
    chapters.sort_by(|a, b| a.start.total_cmp(&b.start));
    chapters
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn video(info: Value) -> LocalVideo {
        LocalVideo {
            file: PathBuf::from("/v/A [x].mp4"),
            info: info.as_object().cloned().unwrap_or_default(),
        }
    }

    #[test]
    fn a_download_plays_its_file_with_what_was_saved() {
        let video = video(json!({"title": "A", "duration": 61, "vcodec": "avc1.640028"}));
        let track = Track {
            language: "en".to_owned(),
            name: String::new(),
            url: "/v/A [x].en.vtt".to_owned(),
            kind: Kind::Uploaded,
        };
        let (playable, addresses) = ready("x", &video, vec![track]);
        assert_eq!(playable.seconds, Some(61.0));
        assert_eq!(playable.subtitles[0].language, "en");
        assert!(!playable.saved.is_some_and(|s| s.sound_only));
        assert_eq!(addresses.video, "/v/A [x].mp4");
        assert!(addresses.local());
        assert_eq!(addresses.subtitle(0).as_deref(), Some("/v/A [x].en.vtt"));
    }

    #[test]
    fn the_rules_refuse_a_disabled_codec() {
        let settings = Settings {
            disabled: vec![Codec::Av1],
            ..Settings::default()
        };
        let av1 = video(json!({"vcodec": "av01.0.08M.08"}));
        assert_eq!(refused(&av1, &settings), Some(Codec::Av1));
        assert_eq!(refused(&video(json!({})), &settings), None);
    }

    #[test]
    fn a_saved_subtitle_is_a_file_not_an_address() {
        assert_eq!(language_of("/v/A [x].zh-Hans.vtt"), "zh-Hans");
        assert_eq!(language_of("https://www.youtube.com/a.en.vtt"), "");
        assert_eq!(subtitle("https://www.youtube.com/a.en.vtt"), None);
        assert_eq!(subtitle("/etc/hostname"), None);
        assert_eq!(subtitle("a.en.vtt"), None);
    }

    #[test]
    fn saved_chapters_come_in_order() {
        let video = video(json!({"chapters": [
            {"start_time": 30.0, "title": " Two "},
            {"start_time": 0.0, "title": "One"},
            {"title": "No time"}
        ]}));
        let titles: Vec<String> = chapters(&video).into_iter().map(|c| c.title).collect();
        assert_eq!(titles, ["One", "Two"]);
    }
}
