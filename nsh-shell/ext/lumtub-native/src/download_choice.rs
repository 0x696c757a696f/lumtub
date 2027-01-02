//! What the download dialog offers (lib/ui/download_dialog.dart,
//! lib/app/download_actions.dart `downloadFormats`): the streams a video
//! really has, read with yt-dlp, and the codec, height and container picked
//! from them by the core (`lumtub_downloads::downloads`). The streams of the
//! last few videos asked are kept, so the dialog's every change answers at
//! once.

use std::sync::{Arc, Mutex};

use lumtub_downloads::downloads::{Container, Formats, Plan, plan, plan_container};
use lumtub_net::http;
use lumtub_player::format_policy::{Codec, Strategy};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::download_extras::{self, SubtitleOffer};
use crate::search::is_video_id;
use crate::stream::Subtitle;
use crate::subtitles::{Kind, Track};
use crate::youtube::{message, on_core};
use crate::{proxy, stream};

/// The videos whose streams are kept.
const KEPT: usize = 4;
/// Above this many frames a second the rate shows beside the height.
const SHOWN_FPS: f64 = 30.5;
/// The containers offered, automatic first (`DownloadContainer`).
const CONTAINERS: [&str; 4] = ["auto", "mkv", "mp4", "webm"];

/// A video's streams and the codecs automatic picks may take, most
/// preferred first (the playback order; any for the quality strategy).
struct Read {
    formats: Formats,
    preference: Vec<Codec>,
    subtitles: Vec<Track>,
    /// The speech recognition subtitle kept for a video without any.
    speech: Mutex<Option<Track>>,
}

impl Read {
    /// The subtitles the video can be saved with.
    fn tracks(&self) -> Vec<Track> {
        if !self.subtitles.is_empty() {
            return self.subtitles.clone();
        }
        let speech = self.speech.lock().expect("lock poisoned by a panic");
        speech.clone().into_iter().collect()
    }
}

/// Looks for a speech recognition subtitle of video [id] when it has none of
/// its own; one may have been made since the streams were read.
async fn find_speech(id: &str) {
    let Some(read) = read_of(id).filter(|r| r.subtitles.is_empty()) else {
        return;
    };
    let asked = id.to_owned();
    let found = http::runtime()
        .spawn_blocking(move || crate::speech::kept(&asked))
        .await
        .ok()
        .flatten();
    let track = found.map(|(language, url)| Track {
        language,
        name: String::new(),
        url,
        kind: Kind::Speech,
    });
    *read.speech.lock().expect("lock poisoned by a panic") = track;
}

/// The videos read last, newest last.
static READ: Mutex<Vec<(String, Arc<Read>)>> = Mutex::new(Vec::new());

/// A height the dialog offers.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct HeightChoice {
    pub height: f64,
    /// `1080p`, or `1080p60` above 30 frames a second.
    pub label: String,
}

/// A container the dialog offers, with why it cannot hold the streams.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ContainerChoice {
    /// `auto`, `mkv`, `mp4` or `webm`.
    pub name: String,
    /// `mp4Vp8`, `mp4Audio`, `webmH264` or `webmAudio`; none when it fits.
    pub problem: Option<String>,
}

/// Everything the dialog shows for its options.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DownloadChoices {
    /// The codecs there are (`av1`, `vp9`, `h264`, `vp8`), in the dialog's order.
    pub codecs: Vec<String>,
    pub has_video: bool,
    pub has_audio: bool,
    /// The heights of the codec picked, tallest first; none for audio only.
    pub heights: Vec<HeightChoice>,
    /// The height of the stream picked.
    pub height: Option<f64>,
    /// The containers, while a picture is picked.
    pub containers: Vec<ContainerChoice>,
    /// Why the container asked for cannot hold the streams; the choice is
    /// then made as automatic.
    pub problem: Option<String>,
    /// What would be downloaded: its codec, height label, container (never
    /// `auto`) and bytes when known; no codec for audio only.
    pub ready: bool,
    pub codec: Option<String>,
    pub label: Option<String>,
    pub container: Option<String>,
    pub size: Option<f64>,
}

/// The dialog's last choices (`DownloadDefaults`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DownloadDefaults {
    /// `auto`, `audio` or a codec name.
    pub codec: String,
    pub height: Option<f64>,
    pub container: String,
}

fn codec_name(codec: Codec) -> String {
    name_of(serde_json::to_value(codec)).unwrap_or_default()
}

fn codec_of(name: &str) -> Option<Codec> {
    serde_json::from_value(json!(name)).ok()
}

fn container_of(name: &str) -> Container {
    serde_json::from_value(json!(name)).unwrap_or_default()
}

/// The name serde gives a unit variant (`webmH264`, `mp4`).
fn name_of(value: serde_json::Result<Value>) -> Option<String> {
    value.ok().and_then(|v| v.as_str().map(str::to_owned))
}

/// `1080p`, `1080p60` (`heightLabel`).
fn height_label(height: u32, fps: Option<f64>) -> String {
    match fps {
        Some(fps) if fps > SHOWN_FPS => format!("{height}p{}", fps.round()),
        _ => format!("{height}p"),
    }
}

/// The video's streams, read before by [DownloadFormats::read].
fn read_of(id: &str) -> Option<Arc<Read>> {
    let read = READ.lock().expect("lock poisoned by a panic");
    read.iter().find(|(v, _)| v == id).map(|(_, r)| r.clone())
}

/// The choices for [codec] (`auto`, `audio` or a codec), [height] (the
/// nearest offered) and [container] of video [id] read before.
pub(crate) fn plan_of(id: &str, codec: &str, height: Option<f64>, container: &str) -> Option<Plan> {
    let read = read_of(id)?;
    let audio_only = codec == "audio";
    let codec = codec_of(codec).or_else(|| read.formats.automatic(&read.preference));
    let height = height
        .filter(|h| h.is_finite() && *h > 0.0)
        .map(|h| h as u32);
    Some(plan(
        &read.formats,
        codec,
        height,
        container_of(container),
        audio_only,
    ))
}

/// The dialog's choices of video [id], as [plan_of] asks.
fn choices(id: &str, codec: &str, height: Option<f64>, container: &str) -> Option<DownloadChoices> {
    let read = read_of(id)?;
    let formats = &read.formats;
    let audio_only = codec == "audio";
    let picked = codec_of(codec).or_else(|| formats.automatic(&read.preference));
    let wanted = height
        .filter(|h| h.is_finite() && *h > 0.0)
        .map(|h| h as u32);
    let video = (!audio_only)
        .then(|| formats.pick_video(picked, wanted))
        .flatten();
    let fps_at = |h: u32| {
        formats
            .video
            .iter()
            .filter(|f| f.height == h && picked.is_none_or(|c| f.codec == c))
            .filter_map(|f| f.fps)
            .reduce(f64::max)
    };
    let audio = formats.audio_best();
    let wanted_container = container_of(container);
    let mut chosen = plan(formats, picked, wanted, wanted_container, audio_only);
    let problem = chosen
        .problem
        .and_then(|p| name_of(serde_json::to_value(p)));
    if problem.is_some() {
        chosen = plan(formats, picked, wanted, Container::Auto, audio_only);
    }
    let selection = chosen.selection.as_ref();
    let shown_fps = selection
        .and_then(|s| s.video.as_ref())
        .and_then(|v| formats.video.iter().find(|f| &f.id == v))
        .and_then(|f| f.fps);
    Some(DownloadChoices {
        codecs: formats.codecs().into_iter().map(codec_name).collect(),
        has_video: !formats.video.is_empty(),
        has_audio: !formats.audio.is_empty(),
        heights: if audio_only {
            Vec::new()
        } else {
            formats
                .heights(picked)
                .into_iter()
                .map(|h| HeightChoice {
                    height: f64::from(h),
                    label: height_label(h, fps_at(h)),
                })
                .collect()
        },
        height: video.map(|v| f64::from(v.height)),
        containers: video
            .map(|v| {
                CONTAINERS
                    .iter()
                    .map(|&name| ContainerChoice {
                        name: name.to_owned(),
                        problem: (name != "auto")
                            .then(|| plan_container(container_of(name), v.codec, &audio).problem)
                            .flatten()
                            .and_then(|p| name_of(serde_json::to_value(p))),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        problem,
        ready: selection.is_some(),
        codec: selection.and_then(|s| s.codec).map(codec_name),
        label: selection
            .and_then(|s| s.height)
            .map(|h| height_label(h, shown_fps)),
        container: selection.and_then(|s| name_of(serde_json::to_value(s.container))),
        size: selection.and_then(|s| s.size).map(|s| s as f64),
    })
}

/// The selection a task keeps of [plan] (`DownloadSelection.toJson`).
pub(crate) fn selection_json(plan: &Plan) -> Option<Value> {
    serde_json::to_value(plan.selection.as_ref()?).ok()
}

/// What [saved] (`downloads.json`'s `defaults`) remembers.
pub(crate) fn defaults_of(saved: Option<&Value>) -> DownloadDefaults {
    let field = |key: &str| saved.and_then(|d| d.get(key));
    let codec = field("codec").and_then(Value::as_str).unwrap_or("auto");
    let known = codec == "audio" || codec_of(codec).is_some();
    let container = field("container").and_then(Value::as_str).unwrap_or("auto");
    DownloadDefaults {
        codec: if known { codec } else { "auto" }.to_owned(),
        height: field("height").and_then(Value::as_u64).map(|h| h as f64),
        container: if CONTAINERS.contains(&container) {
            container
        } else {
            "auto"
        }
        .to_owned(),
    }
}

/// The download dialog's formats.
#[module]
pub struct DownloadFormats;

#[module]
impl DownloadFormats {
    /// Reads the streams video [id] can be downloaded as; rejects with a
    /// sentence to show when they cannot be read, or there are none.
    pub async fn read(id: String) -> Result<bool, String> {
        if !is_video_id(&id) {
            return Err(message("This video isn't available", &[]));
        }
        if read_of(&id).is_some() {
            find_speech(&id).await;
            return Ok(true);
        }
        let settings = stream::settings(&[], 0);
        let preference = if settings.strategy == Strategy::Quality {
            Vec::new()
        } else {
            settings.codec_order()
        };
        let asked = id.clone();
        let info = on_core(async move {
            let route = proxy::route().await;
            // Signed in where the video is refused without the account.
            crate::account::recent_info(&asked, &settings, route.ytdlp.as_deref())
                .await
                .map(|(info, _)| info)
        })
        .await?;
        let mut formats = Formats::parse(&info);
        // The core joins AAC, Opus and Dolby sound with the picture.
        let joins = |codec: &str| {
            let codec = codec.to_lowercase();
            ["mp4a", "opus", "ac-3", "ec-3"]
                .iter()
                .any(|p| codec.starts_with(p))
        };
        if formats.audio.iter().any(|a| joins(&a.codec)) {
            formats.audio.retain(|a| joins(&a.codec));
        }
        if formats.video.is_empty() && formats.audio.is_empty() {
            return Err(message("No downloadable formats found", &[]));
        }
        let subtitles = crate::subtitles::from_info(&info);
        {
            let mut read = READ.lock().expect("lock poisoned by a panic");
            read.retain(|(v, _)| *v != id);
            read.push((
                id.clone(),
                Arc::new(Read {
                    formats,
                    preference,
                    subtitles,
                    speech: Mutex::default(),
                }),
            ));
            let extra = read.len().saturating_sub(KEPT);
            read.drain(..extra);
        }
        find_speech(&id).await;
        Ok(true)
    }

    /// The choices for [codec] (`auto`, `audio` or a codec), [height] and
    /// [container] of video [id]; none before [read] answered.
    pub fn choose(
        id: String,
        codec: String,
        height: Option<f64>,
        container: String,
    ) -> Option<DownloadChoices> {
        choices(&id, &codec, height, &container)
    }

    /// The subtitles of video [id] read before that can be saved: the
    /// uploader's and YouTube's captions, with the translation into
    /// [want] first when none is in it (`subtitleOptionsFor`).
    pub fn subtitles(id: String, want: String) -> Vec<Subtitle> {
        offered(&id, &want)
            .into_iter()
            .map(|t| Subtitle {
                language: t.language,
                name: t.name,
                kind: t.kind.as_str().to_owned(),
            })
            .collect()
    }

    /// Saves subtitle [index] of [subtitles](Self::subtitles) as SRT
    /// ([srt]) or WebVTT beside the downloads, named after video [id]'s
    /// [title]; the file's path (`saveSubtitle`).
    pub async fn save_subtitle(
        id: String,
        title: String,
        index: f64,
        want: String,
        srt: bool,
    ) -> Result<String, String> {
        let track = offered(&id, &want)
            .into_iter()
            .nth(index as usize)
            .ok_or_else(|| message("Couldn't read the subtitle list", &[]))?;
        let vtt = crate::subtitle_files::whole(&track.url)
            .await
            .ok_or_else(|| message("Couldn't connect. Check your network or proxy.", &[]))?;
        let text = if srt { to_srt(&vtt) } else { vtt };
        let ending = if srt { "srt" } else { "vtt" };
        let path = download_path(&title, &id, &format!(".{}.{ending}", track.language));
        written(path, text.into_bytes()).await
    }

    /// The subtitles the dialog offers to put inside video [id], read
    /// before, with the first picks: last time's, else in the first of
    /// [wants] (the first and second subtitle languages).
    pub fn subtitle_offer(id: String, wants: Vec<String>) -> Option<SubtitleOffer> {
        let read = read_of(&id)?;
        let remembered = crate::downloads::remembered("subtitles");
        Some(download_extras::offer(
            &read.tracks(),
            &wants,
            remembered.as_ref(),
        ))
    }

    /// The bottom line of a bilingual track under subtitle [top] of those
    /// offered ([languages], [kinds]) (`_bottomFor`).
    pub fn bottom_line(
        languages: Vec<String>,
        kinds: Vec<String>,
        top: f64,
        wants: Vec<String>,
    ) -> Option<f64> {
        let offered: Vec<Subtitle> = languages
            .into_iter()
            .zip(kinds)
            .map(|(language, kind)| Subtitle {
                language,
                name: String::new(),
                kind,
            })
            .collect();
        let top = (top >= 0.0 && (top as usize) < offered.len()).then_some(top as usize);
        download_extras::bottom_for(&offered, top, &wants).map(|i| i as f64)
    }

    /// Saves video [id]'s largest cover beside the downloads, named after
    /// its [title]; the file's path (`saveCover`).
    pub async fn save_cover(id: String, title: String) -> Result<String, String> {
        let bytes = cover_bytes(&id).await?;
        written(download_path(&title, &id, ".jpg"), bytes).await
    }
}

/// Video [id]'s largest cover (`_coverBytes`).
pub(crate) async fn cover_bytes(id: &str) -> Result<Vec<u8>, String> {
    if !is_video_id(id) {
        return Err(message("This video isn't available", &[]));
    }
    let mut reached = false;
    for name in ["maxresdefault", "sddefault", "hqdefault"] {
        let Some(answer) = answered(&format!("https://i.ytimg.com/vi/{id}/{name}.jpg")).await
        else {
            continue;
        };
        reached = true;
        // YouTube answers a missing size with a 404 or a small placeholder.
        if let Some(bytes) = answer.filter(|b| b.len() >= MIN_COVER) {
            return Ok(bytes);
        }
    }
    Err(if reached {
        message("This video has no cover image", &[])
    } else {
        message(
            "Couldn't download the cover; check the network or proxy",
            &[],
        )
    })
}

/// The subtitles of video [id] read before.
pub(crate) fn tracks(id: &str) -> Vec<Track> {
    read_of(id).map(|r| r.tracks()).unwrap_or_default()
}

/// Smaller answers are YouTube's placeholder for a missing size.
const MIN_COVER: usize = 2000;
/// The longest title in a saved file's name, in characters.
const NAME_CHARS: usize = 120;

/// What [DownloadFormats::subtitles] offers.
fn offered(id: &str, want: &str) -> Vec<Track> {
    let Some(read) = read_of(id) else {
        return Vec::new();
    };
    let tracks = read.tracks();
    let want = want.to_lowercase();
    let speaks = |t: &Track| {
        let language = t.language.to_lowercase();
        language == want
            || language.starts_with(&format!("{want}-"))
            || want.starts_with(&format!("{language}-"))
    };
    let own = tracks
        .iter()
        .any(|t| t.kind != Kind::Translated && speaks(t));
    let translation = (!own)
        .then(|| {
            tracks
                .iter()
                .find(|t| t.kind == Kind::Translated && speaks(t))
        })
        .flatten();
    translation
        .into_iter()
        .chain(tracks.iter().filter(|t| t.kind != Kind::Translated))
        .cloned()
        .collect()
}

/// What the server of [url] answered: none when it was not reached, and no
/// body when it refused or has nothing there.
async fn answered(url: &str) -> Option<Option<Vec<u8>>> {
    let url = url.to_owned();
    http::runtime()
        .spawn(async move {
            let response = http::client().get(&url).send().await.ok()?;
            if !response.status().is_success() {
                return Some(None);
            }
            http::read_capped(response).await.map(Some)
        })
        .await
        .ok()
        .flatten()
}

/// Where a file saved beside the downloads goes: `title [id]suffix`
/// (`_downloadPath`).
fn download_path(title: &str, id: &str, suffix: &str) -> std::path::PathBuf {
    let clean: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = clean.chars().take(NAME_CHARS).collect();
    let name = if short.trim().is_empty() {
        id
    } else {
        short.trim()
    };
    std::path::PathBuf::from(crate::downloads::directory()).join(format!("{name} [{id}]{suffix}"))
}

/// Writes [bytes] to [path], making its folder; the path.
async fn written(path: std::path::PathBuf, bytes: Vec<u8>) -> Result<String, String> {
    let failed = |e: std::io::Error| message("Could not save: {0}", &[&e.to_string()]);
    let work = move || -> Result<String, String> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        std::fs::write(&path, bytes).map_err(failed)?;
        Ok(path.to_string_lossy().into_owned())
    };
    http::runtime()
        .spawn_blocking(work)
        .await
        .map_err(|_| message("Could not save: {0}", &["stopped"]))?
}

/// [vtt]'s lines as SRT (lib/subtitle_cues.dart `toSrt`).
fn to_srt(vtt: &str) -> String {
    let stamp = |ms: u64| {
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    };
    lumtub_subtitle::subtitles::cues(vtt)
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{}\n{} --> {}\n{}\n\n",
                i + 1,
                stamp(c.start),
                stamp(c.end),
                c.text
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formats() -> Formats {
        let f = |id: &str, vcodec: &str, acodec: &str, height: u32, fps: f64, ext: &str| json!({"format_id": id, "vcodec": vcodec, "acodec": acodec, "height": height, "fps": fps, "ext": ext, "url": format!("http://x/{id}"), "protocol": "https", "filesize": 1000});
        Formats::parse(&json!({"formats": [
            f("137", "avc1.640028", "none", 1080, 30.0, "mp4"),
            f("299", "avc1.64002a", "none", 1080, 60.0, "mp4"),
            f("248", "vp09.00.40.08", "none", 1080, 30.0, "webm"),
            f("136", "avc1.4d401f", "none", 720, 30.0, "mp4"),
            f("140", "none", "mp4a.40.2", 0, 0.0, "m4a"),
        ]}))
    }

    #[test]
    fn srt_numbers_each_line() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\n\n01:00:00.000 --> 01:00:01.000\nBye\n";
        assert_eq!(
            to_srt(vtt),
            "1\n00:00:01,000 --> 00:00:02,500\nHello\n\n2\n01:00:00,000 --> 01:00:01,000\nBye\n\n"
        );
    }

    fn keep(id: &str) {
        let mut read = READ.lock().expect("lock poisoned by a panic");
        read.retain(|(v, _)| v != id);
        read.push((
            id.to_owned(),
            Arc::new(Read {
                formats: formats(),
                preference: vec![Codec::H264],
                subtitles: Vec::new(),
                speech: Mutex::default(),
            }),
        ));
    }

    #[test]
    fn offers_what_the_video_has() {
        keep("aaaaaaaaaaa");
        let c = choices("aaaaaaaaaaa", "auto", None, "auto").expect("read");
        assert_eq!(c.codecs, ["vp9", "h264"]);
        assert_eq!(
            c.heights
                .iter()
                .map(|h| h.label.as_str())
                .collect::<Vec<_>>(),
            ["1080p60", "720p"]
        );
        assert_eq!(c.codec.as_deref(), Some("h264"));
        assert_eq!(c.container.as_deref(), Some("mp4"));
        assert_eq!(c.label.as_deref(), Some("1080p60"));
        assert_eq!(c.size, Some(2000.0));
    }

    #[test]
    fn a_container_that_cannot_hold_the_streams_falls_back() {
        keep("bbbbbbbbbbb");
        let c = choices("bbbbbbbbbbb", "h264", None, "webm").expect("read");
        assert_eq!(c.problem.as_deref(), Some("webmH264"));
        assert_eq!(c.container.as_deref(), Some("mp4"));
        let webm = c
            .containers
            .iter()
            .find(|x| x.name == "webm")
            .expect("offered");
        assert_eq!(webm.problem.as_deref(), Some("webmH264"));
    }

    #[test]
    fn audio_only_takes_the_m4a_track() {
        keep("ccccccccccc");
        let c = choices("ccccccccccc", "audio", None, "auto").expect("read");
        assert!(c.heights.is_empty() && c.containers.is_empty());
        assert!(c.ready && c.codec.is_none());
        let plan = plan_of("ccccccccccc", "audio", None, "auto").expect("read");
        assert_eq!(
            selection_json(&plan),
            Some(json!({"audioOnly": true, "audio": "140", "container": "mkv", "size": 1000}))
        );
    }

    #[test]
    fn unknown_defaults_are_automatic() {
        let d = defaults_of(Some(
            &json!({"codec": "h265", "height": 720, "container": "avi"}),
        ));
        assert_eq!(
            (d.codec.as_str(), d.height, d.container.as_str()),
            ("auto", Some(720.0), "auto")
        );
    }
}
