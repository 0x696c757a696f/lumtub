//! Where each video stopped (lib/library_store.dart `WatchProgress`):
//! seconds in and seconds long for the last videos, kept as
//! `[[id, [at, long]]]`, oldest first. A video watched to the credits is kept
//! as finished and starts from the beginning. The page keeps the map and
//! stores it.

use std::sync::Mutex;

use nsh_core::prelude::*;
use serde_json::Value;

/// The most videos remembered (`_maxProgress`).
const MAX_PROGRESS: usize = 500;
/// Past this share of a video it counts as watched to the end.
pub(crate) const FINISHED: f64 = 0.95;
/// Earlier than this, in seconds, a video starts from the beginning.
const RESUME_FROM: f64 = 10.0;

/// The video to open at a moment the next time it plays, and the second.
static MOMENT: Mutex<Option<(String, f64)>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Stopped {
    pub id: String,
    pub at: f64,
    pub long: f64,
}

/// A position to keep.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Position {
    pub at: f64,
    pub long: f64,
    /// How many of the oldest videos to forget to make room.
    pub drop: f64,
}

fn kept(value: &Value) -> Option<Stopped> {
    Some(Stopped {
        id: value[0].as_str()?.to_owned(),
        at: value[1][0].as_f64()?,
        long: value[1][1].as_f64()?,
    })
}

/// The positions of the videos watched.
#[module]
pub struct WatchProgress;

#[module]
impl WatchProgress {
    /// The last videos kept as `text`; entries of the wrong shape are
    /// dropped.
    pub fn parse(text: String) -> Vec<Stopped> {
        let value: Value = serde_json::from_str(&text).unwrap_or_default();
        let mut all: Vec<Stopped> = value
            .as_array()
            .map(|all| all.iter().filter_map(kept).collect())
            .unwrap_or_default();
        all.drain(..all.len().saturating_sub(MAX_PROGRESS));
        all
    }

    /// The share watched, 0 to 1; none when the length is unknown.
    pub fn share(at: f64, long: f64) -> Option<f64> {
        (long > 0.0).then(|| (at / long).min(1.0))
    }

    /// Whether the video was watched to the end.
    pub fn finished(at: f64, long: f64) -> bool {
        Self::share(at, long).is_some_and(|share| share >= FINISHED)
    }

    /// Where the video resumes, in seconds; 0 for the beginning.
    pub fn resume_at(at: f64, long: f64) -> f64 {
        if long > 0.0 && at >= RESUME_FROM && at / long < FINISHED {
            at
        } else {
            0.0
        }
    }

    /// What to keep of a video `duration` seconds long at `position`, beside
    /// `others` videos.
    pub fn stopped(position: f64, duration: f64, others: f64) -> Position {
        let finished = position / duration >= FINISHED;
        Position {
            at: if finished { duration } else { position }.round(),
            long: duration.round(),
            drop: (others + 1.0 - MAX_PROGRESS as f64).max(0.0),
        }
    }

    /// Opens video `id` at `seconds` the next time it starts playing, as a
    /// saved word's moment does.
    pub fn play_from(id: String, seconds: f64) {
        *MOMENT.lock().expect("lock poisoned by a panic") = Some((id, seconds));
    }

    /// Where `id` was asked to open at, once.
    pub fn take_moment(id: String) -> Option<f64> {
        MOMENT
            .lock()
            .expect("lock poisoned by a panic")
            .take_if(|(video, _)| *video == id)
            .map(|(_, seconds)| seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_positions_are_read() {
        let many: Vec<String> = (0..MAX_PROGRESS + 2)
            .map(|n| format!(r#"["{n}",[1,2]]"#))
            .collect();
        let all = WatchProgress::parse(format!("[{},[3,[1,2]],[\"x\",[null,2]]]", many.join(",")));
        assert_eq!((all.len(), all[0].id.as_str()), (MAX_PROGRESS, "2"));
    }

    #[test]
    fn a_video_resumes_unless_barely_started_or_finished() {
        assert_eq!(WatchProgress::resume_at(9.0, 100.0), 0.0);
        assert_eq!(WatchProgress::resume_at(50.0, 100.0), 50.0);
        assert_eq!(WatchProgress::resume_at(95.0, 100.0), 0.0);
        assert_eq!(WatchProgress::share(200.0, 100.0), Some(1.0));
        assert_eq!(WatchProgress::share(1.0, 0.0), None);
        assert!(WatchProgress::finished(95.0, 100.0));
        let kept = WatchProgress::stopped(96.0, 100.4, MAX_PROGRESS as f64);
        assert_eq!((kept.at, kept.long, kept.drop), (100.0, 100.0, 1.0));
    }

    #[test]
    fn a_moment_is_taken_once_by_its_video() {
        WatchProgress::play_from("v".into(), 4.0);
        assert_eq!(WatchProgress::take_moment("w".into()), None);
        assert_eq!(WatchProgress::take_moment("v".into()), Some(4.0));
        assert_eq!(WatchProgress::take_moment("v".into()), None);
    }
}
