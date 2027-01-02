//! 跟读录音 (lib/shadowing.dart, lib/app/learning_actions.dart): the learner
//! says a subtitle line into the microphone (`lumtub_learning::mic`, the same
//! recorder the Flutter app uses), the take is kept in a temporary folder
//! named by the line's start, and drawn beside the line as the video says it
//! (`lumtub_learning::shadow_score`): loudness, pitch, and in words how close
//! it came. The video's sound of the line is cut out of the player's cache
//! by the player (`player.rs` `lineSound`), which tells this module where
//! the file is (`kept`). Takes live only while the page watches the video.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lumtub_learning::mic::{self, Part};
use lumtub_learning::shadow_score::lumtub_shadow_compare;
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::learning_voice::{play, stop_sound};
use crate::mpv::{self, Mpv};
use crate::player::Emit;
use crate::wander::core;

/// What [Shadow::start] says when the microphone was refused.
#[cfg(any(target_os = "android", target_os = "ios"))]
const DENIED: &str = "denied";
/// Shorter than this, a take is a slip of the key and is not kept.
const SHORTEST: f64 = 0.1;
/// Lines whose video sound is kept without a take.
const KEPT_SOUNDS: usize = 64;
/// Languages of tones and pitch accents, whose pitch weighs more.
const TONAL: [&str; 7] = ["zh", "ja", "vi", "th", "lo", "my", "yue"];
/// The gap between a line and a take, or two lines, when joined, in seconds.
const GAP: f64 = 0.8;

/// A take of one line.
struct Take {
    seconds: f64,
}

#[derive(Default)]
struct Held {
    /// Takes by the line's start, in ms.
    takes: HashMap<i64, Take>,
    /// The take made last.
    last: Option<i64>,
    /// Lines whose sound is cut out of the video: the seconds at the end
    /// of the file that are the line, oldest first.
    sounds: Vec<(i64, f64)>,
    /// A recording's line, while it goes on.
    recording: Option<i64>,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn held<R>(f: impl FnOnce(&mut Held) -> R) -> R {
    f(HELD
        .lock()
        .expect("lock poisoned by a panic")
        .get_or_insert_with(Held::default))
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("Lumtub shadowing")
}

fn file(start: i64, kind: &str, extension: &str) -> PathBuf {
    folder().join(format!("{kind}-{start}.{extension}"))
}

/// Where the sound of the line starting at [start] ms goes, and the
/// packets it is cut from.
pub(crate) fn paths(start: i64) -> (PathBuf, PathBuf) {
    (file(start, "line", "wav"), file(start, "video", "mkv"))
}

/// Whether the line starting at [start] ms has a take.
pub(crate) fn has_take(start: i64) -> bool {
    held(|h| h.takes.contains_key(&start))
}

/// Notes that the sound of the line at [start] ms is cut out, its last
/// [seconds] being the line.
pub(crate) fn kept(start: i64, seconds: f64) {
    held(|h| {
        h.sounds.retain(|(s, _)| *s != start);
        h.sounds.push((start, seconds));
        if h.sounds.len() > KEPT_SOUNDS {
            let free = h.sounds.iter().position(|(s, _)| !h.takes.contains_key(s));
            h.sounds.remove(free.unwrap_or(0));
        }
    });
}

fn original_of(start: i64) -> Option<f64> {
    held(|h| h.sounds.iter().find(|(s, _)| *s == start).map(|(_, s)| *s))
        .filter(|_| file(start, "line", "wav").exists())
}

/// A line drawn: loudness from 0 to 1 and pitch in semitones from the
/// speaker's median, none where it is not voiced.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ShadowShape {
    pub original: Vec<f64>,
    pub original_pitch: Vec<Option<f64>>,
    /// Empty without a take.
    pub take: Vec<f64>,
    pub take_pitch: Vec<Option<f64>>,
    /// From 0 to 100 with a take, -1 without or when it cannot be judged.
    pub score: f64,
    pub pitch: f64,
    pub rhythm: f64,
    pub speed: f64,
    /// What to work on, `close` or what is off; empty for none.
    pub note_pitch: String,
    pub note_rhythm: String,
    pub note_length: String,
    /// The take left too much out, or had too little voice, to be scored.
    pub incomplete: bool,
}

fn drawn(part: &Value) -> (Vec<f64>, Vec<Option<f64>>) {
    let peaks = part["peaks"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_f64)
                .map(|v| v.clamp(0.0, 1.0))
                .collect()
        })
        .unwrap_or_default();
    let pitch = part["pitch"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_f64().map(|v| v.clamp(-24.0, 24.0)))
                .collect()
        })
        .unwrap_or_default();
    (peaks, pitch)
}

/// The shape [answer] of the core tells of, none when it could not draw.
fn shape_of(answer: &Value) -> Option<ShadowShape> {
    let incomplete = answer["error"] == "incomplete";
    if answer["error"].is_string() && !incomplete {
        return None;
    }
    let (original, original_pitch) = drawn(&answer["original"]);
    if original.is_empty() {
        return None;
    }
    let (take, take_pitch) = drawn(&answer["take"]);
    let whole = |key: &str| {
        answer[key]
            .as_f64()
            .map_or(-1.0, |v| v.round().clamp(0.0, 100.0))
    };
    let note = |key: &str| answer["notes"][key].as_str().unwrap_or_default().to_owned();
    Some(ShadowShape {
        original,
        original_pitch,
        take,
        take_pitch,
        score: whole("score"),
        pitch: whole("pitch"),
        rhythm: whole("rhythm"),
        speed: whole("speed"),
        note_pitch: note("pitch"),
        note_rhythm: note("rhythm"),
        note_length: note("length"),
        incomplete,
    })
}

/// How long the silent player may take to decode a line.
const DECODING: std::time::Duration = std::time::Duration::from_secs(20);

/// Cuts the sound of the line from [start] to [end] seconds out of
/// [mpv]'s cache on a thread of its own, and tells the page with a
/// `lineSound` event (`{start, ok}`). libmpv writes the cached packets
/// around the line to a file (from the keyframe before it, so only its
/// end is exact), and a second, silent libmpv decodes them to WAV as fast
/// as it can; the last seconds of the file are the line.
pub(crate) fn cut(mpv: &Arc<Mpv>, emit: &Emit, start: f64, end: f64) {
    let (mpv, emit) = (Arc::clone(mpv), Arc::clone(emit));
    let _ = std::thread::Builder::new()
        .name("line sound".into())
        .spawn(move || {
            let line = (start * 1000.0).round() as i64;
            let (sound, packets) = paths(line);
            let dumped = dump(&mpv, start, end, &packets);
            // Decoding needs the packets only: the player may close.
            drop(mpv);
            let seconds = dumped.filter(|_| decode(&packets, &sound, None));
            let _ = std::fs::remove_file(&packets);
            if let Some(seconds) = seconds {
                kept(line, seconds);
            }
            emit(
                "lineSound",
                json!({"start": start, "ok": seconds.is_some()}),
            );
        });
}

/// Writes the packets of the line from [start] to [end] seconds, with a
/// little before and after it, out of [mpv]'s cache to [packets]: how many
/// seconds at their end are the line; none when the cache no longer holds it.
pub(crate) fn dump(mpv: &Mpv, start: f64, end: f64, packets: &Path) -> Option<f64> {
    let from = (start - 0.15).max(0.0);
    let to = end + 0.25;
    let cache: Value = serde_json::from_str(&mpv.string("demuxer-cache-state", 64 * 1024)?).ok()?;
    let held = cache["seekable-ranges"].as_array()?.iter().any(|r| {
        r["start"].as_f64().is_some_and(|s| s <= from) && r["end"].as_f64().is_some_and(|e| e >= to)
    });
    if !held {
        return None;
    }
    std::fs::create_dir_all(packets.parent()?).ok()?;
    let dumped = mpv.command(&[
        "dump-cache",
        &from.to_string(),
        &to.to_string(),
        &packets.to_string_lossy(),
    ]);
    (dumped && size(packets) > 0).then_some(to - from)
}

fn size(file: &Path) -> u64 {
    std::fs::metadata(file).map_or(0, |m| m.len())
}

/// Decodes [packets] to the mono WAV file [sound], at [rate] samples a
/// second when given, on a player that shows and plays nothing.
pub(crate) fn decode(packets: &Path, sound: &Path, rate: Option<u32>) -> bool {
    let Some(decoder) = Mpv::new() else {
        return false;
    };
    for (name, value) in [
        ("config", "no"),
        ("load-scripts", "no"),
        ("terminal", "no"),
        ("idle", "yes"),
        ("vid", "no"),
        ("sid", "no"),
        ("ao", "pcm"),
        ("ao-pcm-file", &sound.to_string_lossy()),
        ("ao-pcm-waveheader", "yes"),
        ("audio-format", "s16"),
        ("audio-channels", "mono"),
        ("untimed", "yes"),
        ("volume", "100"),
    ] {
        decoder.option(name, value);
    }
    if let Some(rate) = rate {
        decoder.option("audio-samplerate", &rate.to_string());
    }
    let started = decoder.initialize()
        && decoder.command(&["loadfile", &packets.to_string_lossy(), "replace"]);
    let deadline = std::time::Instant::now() + DECODING;
    let mut finished = false;
    while started && !finished && std::time::Instant::now() < deadline {
        finished = decoder.wait(0.25).is_some_and(|e| {
            e.event_id == mpv::EVENT_END_FILE || e.event_id == mpv::EVENT_SHUTDOWN
        });
    }
    decoder.destroy();
    finished && size(sound) > 44
}

/// The sound [original] finds, with how many seconds at its end are the
/// line, drawn beside the take of [line].
async fn compared(
    line: i64,
    original: impl FnOnce() -> Option<(PathBuf, f64)> + Send + 'static,
    language: &str,
) -> Option<ShadowShape> {
    let tonal = TONAL.contains(&language);
    let work = move || {
        let (sound, seconds) = original()?;
        let take = has_take(line).then(|| file(line, "take", "wav"));
        let ask = json!({
            "original": sound,
            "seconds": seconds,
            "take": take.unwrap_or_default(),
            "tonal": tonal,
        });
        shape_of(&core(lumtub_shadow_compare, &ask))
    };
    http::runtime().spawn_blocking(work).await.ok()?
}

/// What a saved recording holds.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Exported {
    pub path: String,
    /// Some lines were no longer cut out of the video, so only the take is in.
    pub partial: bool,
}

/// 跟读录音.
#[module]
pub struct Shadow;

#[module]
impl Shadow {
    /// Starts recording the line starting at `start` seconds; the reason when
    /// it could not, `denied` when the system's microphone permission was
    /// refused.
    pub async fn start(start: f64) -> Option<String> {
        #[cfg(target_os = "android")]
        if !crate::android_phone::microphone_allowed().await {
            return Some(DENIED.to_owned());
        }
        #[cfg(target_os = "ios")]
        if !crate::apple_media::microphone(true).await {
            return Some(DENIED.to_owned());
        }
        let line = (start * 1000.0).round() as i64;
        let done = http::runtime().spawn_blocking(mic::start).await;
        #[cfg(target_os = "ios")]
        if !matches!(done, Ok(Ok(()))) {
            crate::apple_media::microphone(false).await;
        }
        match done {
            Ok(Ok(())) => {
                held(|h| h.recording = Some(line));
                None
            }
            Ok(Err(e)) => Some(e),
            Err(_) => Some("stopped".to_owned()),
        }
    }

    /// Stops recording and keeps the take of the line, in place of any
    /// earlier one: its length in seconds; none when nothing was heard.
    pub async fn stop() -> Option<f64> {
        let line = held(|h| h.recording.take())?;
        let heard = http::runtime().spawn_blocking(mic::stop).await.ok();
        #[cfg(target_os = "ios")]
        {
            crate::apple_media::microphone(false).await;
            // libmpv opens its audio output again in the session iOS has back.
            crate::player::reload_audio();
        }
        let heard = heard??;
        let (samples, rate) = heard;
        if rate == 0 || samples.is_empty() {
            return None;
        }
        let seconds = samples.len() as f64 / f64::from(rate);
        if seconds < SHORTEST {
            return None;
        }
        std::fs::create_dir_all(folder()).ok()?;
        std::fs::write(file(line, "take", "wav"), mic::wav(&samples, rate)).ok()?;
        held(|h| {
            h.takes.insert(line, Take { seconds });
            h.last = Some(line);
        });
        Some(seconds)
    }

    /// How many lines have a take.
    pub fn takes() -> f64 {
        held(|h| h.takes.len() as f64)
    }

    /// The start in seconds of the line recorded last; none before a take.
    pub fn last() -> Option<f64> {
        held(|h| h.last).map(|l| l as f64 / 1000.0)
    }

    /// Whether the line starting at `start` seconds has a take.
    pub fn has(start: f64) -> bool {
        has_take((start * 1000.0).round() as i64)
    }

    /// Whether the video's sound of the line starting at `start` seconds is cut out.
    pub fn sounded(start: f64) -> bool {
        original_of((start * 1000.0).round() as i64).is_some()
    }

    /// The line starting at `start` seconds drawn as the video says it, and
    /// with its take the take and how close it came to the `language`. None
    /// while the video's sound of the line is not cut out.
    pub async fn shape(start: f64, language: String) -> Option<ShadowShape> {
        let line = (start * 1000.0).round() as i64;
        let original = move || Some((file(line, "line", "wav"), original_of(line)?));
        compared(line, original, &language).await
    }

    /// The line kept with the card `key` of the vocabulary book drawn as
    /// the video said it, and with the take recorded at `start` that take
    /// and how close it came. None without a kept line.
    pub async fn card(key: String, start: f64, language: String) -> Option<ShadowShape> {
        let line = (start * 1000.0).round() as i64;
        compared(line, move || crate::learning_media::sound(&key), &language).await
    }

    /// Forgets the take of the line starting at `start` seconds, and any
    /// recording of it going on.
    pub async fn drop_take(start: f64) {
        let line = (start * 1000.0).round() as i64;
        let work = move || {
            let recording = held(|h| {
                h.takes.remove(&line);
                h.last = h.last.filter(|l| *l != line);
                h.recording.take_if(|l| *l == line).is_some()
            });
            if recording {
                let _ = mic::stop();
            }
            let _ = std::fs::remove_file(file(line, "take", "wav"));
            recording
        };
        let _recording = http::runtime().spawn_blocking(work).await;
        // Left while recording: the audio session goes back to playing.
        #[cfg(target_os = "ios")]
        if matches!(_recording, Ok(true)) {
            crate::apple_media::microphone(false).await;
        }
    }

    /// Plays the take of the line starting at `start` seconds at `volume`;
    /// empty when it plays, else what went wrong. Its length is `lengthOf`.
    pub fn hear(start: f64, volume: f64) -> String {
        let line = (start * 1000.0).round() as i64;
        play(&file(line, "take", "wav"), volume)
    }

    /// The length of the take of the line starting at `start` seconds.
    pub fn length_of(start: f64) -> f64 {
        let line = (start * 1000.0).round() as i64;
        held(|h| h.takes.get(&line).map_or(0.0, |t| t.seconds))
    }

    /// Stops the take playing.
    pub fn quiet() {
        stop_sound();
    }

    /// Saves recordings in the download folder as one WAV file: `what` 0 is
    /// the last take alone, 1 the line then the take, 2 every line recorded,
    /// each then its take. Rejects with a sentence to show.
    pub async fn export(what: f64, video: String) -> Result<Exported, String> {
        let work = move || export(what as u8, &video);
        http::runtime()
            .spawn_blocking(work)
            .await
            .map_err(|_| "The export was stopped.".to_owned())?
    }

    /// Forgets every take and lets go of the microphone, for a new video or
    /// the page closing.
    pub async fn forget() {
        let work = || {
            let _ = mic::stop();
            let recording = held(|h| std::mem::take(h).recording.is_some());
            let _ = std::fs::remove_dir_all(folder());
            recording
        };
        let _recording = http::runtime().spawn_blocking(work).await;
        // Left while recording: the audio session goes back to playing.
        #[cfg(target_os = "ios")]
        if matches!(_recording, Ok(true)) {
            crate::apple_media::microphone(false).await;
        }
    }
}

fn export(what: u8, video: &str) -> Result<Exported, String> {
    let (last, mut starts) = held(|h| {
        let mut starts: Vec<i64> = h.takes.keys().copied().collect();
        starts.sort_unstable();
        (h.last, starts)
    });
    let last = last.ok_or("There is nothing to save.")?;
    if what != 2 {
        starts = vec![last];
    }
    let id: String = video
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(64)
        .collect();
    let id = if id.is_empty() {
        "video".to_owned()
    } else {
        id
    };
    let at = last / 1000;
    let stamp = format!("{}m{:02}s", at / 60, at % 60);
    let name = match what {
        0 => format!("lumtub-shadowing-{id}-{stamp}.wav"),
        1 => format!("lumtub-shadowing-{id}-{stamp}-with-line.wav"),
        _ => format!("lumtub-shadowing-{id}-{}-lines.wav", starts.len()),
    };
    let read = |path: PathBuf| std::fs::read(path).map_err(|e| e.to_string());
    let mut partial = false;
    let bytes = if what == 0 {
        read(file(last, "take", "wav"))?
    } else {
        let mut files = Vec::new();
        for &start in &starts {
            let original = original_of(start).map(|s| (read(file(start, "line", "wav")), s));
            let original = match original {
                Some((bytes, s)) => Some((bytes?, s)),
                None => None,
            };
            partial |= original.is_none();
            let seconds = original.as_ref().map_or(0.0, |(_, s)| *s);
            files.push((
                original.map(|(b, _)| b),
                seconds,
                read(file(start, "take", "wav"))?,
            ));
        }
        if what == 1 && partial {
            return Err("The line is no longer buffered. Play it once more, then save.".into());
        }
        let parts: Vec<Part> = files
            .iter()
            .map(|(original, seconds, take)| Part {
                original: original.as_deref(),
                seconds: *seconds,
                take,
            })
            .collect();
        mic::join(&parts, GAP)?
    };
    let path = crate::local_files::export_staging(&name)?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(Exported {
        path: path.to_string_lossy().into_owned(),
        partial,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_made_of_the_cores_answer() {
        let answer = json!({
            "notes": {"pitch": "close", "rhythm": "rushed early", "length": "slow"},
            "score": 81.0, "pitch": 90.0, "rhythm": 70.0, "speed": 60.0,
            "original": {"peaks": [0.1, 2.0], "pitch": [null, 3.0]},
            "take": {"peaks": [0.5], "pitch": [1.0]},
        });
        let shape = shape_of(&answer).expect("a shape");
        assert_eq!(shape.original, vec![0.1, 1.0]);
        assert_eq!(shape.original_pitch, vec![None, Some(3.0)]);
        assert_eq!(
            (shape.score, shape.note_rhythm.as_str()),
            (81.0, "rushed early")
        );
        assert!(!shape.incomplete);
        let incomplete = json!({"error": "incomplete", "original": {"peaks": [0.2], "pitch": []}, "take": {"peaks": [0.1], "pitch": []}});
        let shape = shape_of(&incomplete).expect("a shape");
        assert!(shape.incomplete && shape.score < 0.0);
        assert!(shape_of(&json!({"error": "too short"})).is_none());
    }

    #[test]
    fn the_sound_of_a_line_is_found_only_while_its_file_is() {
        kept(777_000, 2.5);
        assert!(original_of(777_000).is_none());
        let (sound, _) = paths(777_000);
        std::fs::create_dir_all(folder()).unwrap();
        std::fs::write(&sound, b"x").unwrap();
        assert_eq!(original_of(777_000), Some(2.5));
        let _ = std::fs::remove_file(sound);
    }
}
