//! What is kept beside the vocabulary book for a card, for its review and
//! its Anki card (lib/app/learning_actions.dart `keepWordFrame`,
//! `keepWordSound`): the frame of the video it was seen in and the sound of
//! the line it was heard in, taken from the player as the card is saved.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use base64::Engine;
use lumtub_learning::mic;
use lumtub_net::http;
use nsh_core::prelude::*;

use crate::learning::state;
use crate::learning_anki_card::media_name;
use crate::learning_shadow::{decode, dump};
use crate::mpv::Mpv;

/// The screen shows the moment of a card this near to it, in seconds; a
/// card saved from an old line in the list keeps the video's cover.
const ON_SCREEN: f64 = 4.0;
/// The sound's rate, enough for a voice.
const RATE: u32 = 22_050;
/// The largest frame read back, in bytes.
const MAX_FRAME: u64 = 8 * 1024 * 1024;

/// The player that opened a video last, and the video's id (empty when it
/// has none).
static PLAYER: Mutex<(Weak<Mpv>, String)> = Mutex::new((Weak::new(), String::new()));
/// One card's media is taken at a time.
static TAKING: Mutex<()> = Mutex::new(());

/// Notes that [mpv] opens the video [id].
pub(crate) fn playing(mpv: &Arc<Mpv>, id: &str) {
    *PLAYER.lock().expect("lock poisoned by a panic") = (Arc::downgrade(mpv), id.to_owned());
}

/// Whether the player's picture can be of the card's [video]: not when both
/// are named and differ.
fn same_video(playing: &str, video: &str) -> bool {
    playing.is_empty() || video.is_empty() || playing == video
}

/// Where the sound of the line of the card [key] is kept in the folder [data].
pub(crate) fn sound_of(data: &Path, key: &str) -> PathBuf {
    data.join("vocabulary-sounds")
        .join(format!("{}.wav", media_name(key)))
}

/// Where the frame the card [key] was seen in is kept in the folder [data].
pub(crate) fn frame_of(data: &Path, key: &str) -> PathBuf {
    data.join("vocabulary-frames")
        .join(format!("{}.jpg", media_name(key)))
}

/// Keeps the frame on screen and the line said at [at_ms] of [video] for
/// the card [key], on a thread of its own: nothing when that video does not
/// play, and no sound when the cache no longer holds the line.
pub(crate) fn keep(data: PathBuf, key: &str, video: &str, at_ms: f64) {
    let (mpv, playing) = {
        let player = PLAYER.lock().expect("lock poisoned by a panic");
        (player.0.upgrade(), player.1.clone())
    };
    let Some(mpv) = mpv else {
        return;
    };
    // A card of another video's line keeps that video's cover.
    let shown = same_video(&playing, video);
    let at = at_ms / 1000.0;
    let line = crate::learning_study::line_around(video, at);
    let (frame, sound) = (frame_of(&data, key), sound_of(&data, key));
    let _ = std::thread::Builder::new()
        .name("word media".into())
        .spawn(move || {
            let _one = TAKING.lock().expect("lock poisoned by a panic");
            if shown {
                keep_frame(&mpv, &frame, at);
            }
            let Some((start, end)) = line else { return };
            let packets = sound.with_extension("mkv");
            let seconds = dump(&mpv, start, end, &packets);
            // Decoding needs the packets only: the player may close.
            drop(mpv);
            if let Some(seconds) = seconds
                && let Err(e) = keep_sound(&packets, &sound, seconds)
            {
                crate::app_warn!("Could not keep the line of a word: {e}");
            }
            let _ = std::fs::remove_file(&packets);
        });
}

fn keep_frame(mpv: &Mpv, frame: &Path, at: f64) {
    let near = mpv
        .double("time-pos")
        .is_some_and(|now| (now - at).abs() <= ON_SCREEN);
    let Some(folder) = frame.parent() else { return };
    if !near || mpv.int64("vid").is_none() || std::fs::create_dir_all(folder).is_err() {
        return;
    }
    // libmpv picks the format by the name's extension.
    let part = frame.with_extension("part.jpg");
    if mpv.command(&["screenshot-to-file", &part.to_string_lossy(), "video"])
        && std::fs::metadata(&part).is_ok_and(|m| m.len() > 0)
    {
        let _ = std::fs::rename(&part, frame);
    }
    let _ = std::fs::remove_file(&part);
}

fn keep_sound(packets: &Path, sound: &Path, seconds: f64) -> Result<(), String> {
    let whole = sound.with_extension("part.wav");
    let kept = if decode(packets, &whole, Some(RATE)) {
        std::fs::read(&whole)
            .map_err(|e| e.to_string())
            .and_then(|bytes| mic::tail(&bytes, seconds))
            .and_then(|line| std::fs::write(&whole, line).map_err(|e| e.to_string()))
            .and_then(|()| std::fs::rename(&whole, sound).map_err(|e| e.to_string()))
    } else {
        Err("the sound could not be decoded".to_owned())
    };
    let _ = std::fs::remove_file(&whole);
    kept
}

/// Deletes what is kept for the card [key].
pub(crate) fn forget(data: &Path, key: &str) {
    let _ = std::fs::remove_file(sound_of(data, key));
    let _ = std::fs::remove_file(frame_of(data, key));
}

/// The kept sound of [key]'s line and its length in seconds; none without one.
pub(crate) fn sound(key: &str) -> Option<(PathBuf, f64)> {
    let file = sound_of(&state().data(), key);
    let (samples, rate) = mic::read_wav(&std::fs::read(&file).ok()?).ok()?;
    let seconds = samples.len() as f64 / f64::from(rate);
    (seconds > 0.0).then_some((file, seconds))
}

/// The sound and the frame kept for a card of the vocabulary book.
#[module]
pub struct WordMedia;

#[module]
impl WordMedia {
    /// Whether the line of the card `key` was kept as it was said.
    pub fn sounded(key: String) -> bool {
        sound_of(&state().data(), &key).exists()
    }

    /// Plays the line of the card `key` at `volume`: how many seconds it
    /// lasts, 0 when there is none.
    pub async fn play(key: String, volume: f64) -> f64 {
        let work = move || {
            sound(&key)
                .filter(|(file, _)| crate::learning_voice::play(file, volume).is_empty())
                .map_or(0.0, |(_, seconds)| seconds)
        };
        http::runtime().spawn_blocking(work).await.unwrap_or(0.0)
    }

    /// The frame the card `key` was seen in as a picture's source; empty
    /// without one.
    pub async fn frame(key: String) -> String {
        let work = move || {
            let file = frame_of(&state().data(), &key);
            let small = std::fs::metadata(&file).is_ok_and(|m| m.len() <= MAX_FRAME);
            let bytes = std::fs::read(&file).ok().filter(|_| small)?;
            let text = base64::engine::general_purpose::STANDARD.encode(bytes);
            Some(format!("data:image/jpeg;base64,{text}"))
        };
        let done = http::runtime().spawn_blocking(work).await;
        done.ok().flatten().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_taken_of_the_cards_own_video_only() {
        assert!(same_video("abc", "abc"));
        assert!(same_video("", "abc"));
        assert!(!same_video("abc", "def"));
    }

    #[test]
    fn a_cards_media_is_named_as_the_flutter_app_names_it() {
        let data = Path::new("data");
        assert_eq!(
            sound_of(data, "en:cat"),
            data.join("vocabulary-sounds")
                .join(format!("{}.wav", media_name("en:cat")))
        );
        assert_eq!(media_name("en:cat").len(), 16);
    }

    #[test]
    fn what_is_kept_goes_with_its_card() {
        let data = std::env::temp_dir().join(format!("lumtub-media-{}", std::process::id()));
        for file in [sound_of(&data, "en:cat"), frame_of(&data, "en:cat")] {
            std::fs::create_dir_all(file.parent().expect("a folder")).unwrap();
            std::fs::write(&file, b"x").unwrap();
        }
        forget(&data, "en:cat");
        assert!(!sound_of(&data, "en:cat").exists() && !frame_of(&data, "en:cat").exists());
        let _ = std::fs::remove_dir_all(data);
    }
}
