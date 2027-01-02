//! A video that keeps dropping frames (lib/app/picture_health.dart
//! `_stepDownIfDropping`): with automatic quality, a tenth of the frames
//! dropped in each of three windows of 10 seconds in a row lowers the
//! quality one step.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use nsh_core::prelude::*;

/// How long a window of drops is.
const WINDOW: Duration = Duration::from_secs(9);

/// Windows in a row that dropped a tenth of the frames or more.
const STREAK: u32 = 3;

/// The lowest quality stepped down to.
const LOWEST: f64 = 360.0;

#[derive(Default)]
struct Watch {
    last: Option<(Instant, f64)>,
    streak: u32,
}

fn watch() -> &'static Mutex<Watch> {
    static WATCH: OnceLock<Mutex<Watch>> = OnceLock::new();
    WATCH.get_or_init(Mutex::default)
}

/// The next quality below [height] among [available], at least 360p; none
/// when there is not one (`stepDownHeight`).
fn step_down(height: f64, available: &[f64]) -> Option<f64> {
    available
        .iter()
        .copied()
        .filter(|h| (LOWEST..height).contains(h))
        .max_by(f64::total_cmp)
}

/// Counts a window that [added] frames were dropped in at [fps]; whether
/// the streak is long enough now.
fn count(watch: &mut Watch, added: f64, fps: f64) -> bool {
    watch.streak = if fps > 0.0 && added >= fps {
        watch.streak + 1
    } else {
        0
    };
    if watch.streak < STREAK {
        return false;
    }
    watch.streak = 0;
    true
}

/// How long the picture stands still while the video plays before it counts
/// as stopped.
const FROZEN: Duration = Duration::from_secs(10);
/// How long a video whose picture never came plays before it is opened
/// again.
const BLANK: Duration = Duration::from_secs(15);
/// How long at least between two attempts to bring it back.
const FIX_EVERY: Duration = Duration::from_secs(60);

/// What brings a stopped picture back.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fix {
    RestartDecoder,
    Reopen,
}

/// How far the sound goes on at least in that time, in seconds of the
/// video: a video that waits for data stops both.
const HEARD: f64 = 5.0;

/// The times to look at, `(picture, sound)`: a chosen picture track that
/// never put out a picture stands still, though libmpv then runs `time-pos`
/// by the sound. Without a picture track the times stay as they are.
pub(crate) fn picture_or_none(
    (picture, sound): (f64, f64),
    picture_track: bool,
    shown: bool,
) -> (f64, f64) {
    if picture_track && !shown {
        (f64::MIN, sound)
    } else {
        (picture, sound)
    }
}

/// A picture that stopped while the sound plays on (`_watchPicture`).
#[derive(Default)]
pub(crate) struct Frozen {
    video: String,
    seen: Option<(f64, f64, Instant)>,
    fixed: Option<Instant>,
    restarted: bool,
}

impl Frozen {
    /// Takes the video now playing: another one starts afresh. The same one
    /// opened again keeps the pause between attempts.
    pub(crate) fn open(&mut self, video: &str) {
        if self.video != video {
            *self = Frozen {
                video: video.to_owned(),
                ..Frozen::default()
            };
        }
    }

    /// The times of the picture shown and of the sound heard (`times`),
    /// while the video plays on screen; none when they cannot be told now.
    pub(crate) fn look(&mut self, times: Option<(f64, f64)>, now: Instant) -> Option<Fix> {
        let Some((picture, sound)) = times else {
            self.seen = None;
            return None;
        };
        // No picture at all is a stream that did not open, which a restart
        // of the decoder does not bring back (`_watchPicture`).
        let blank = picture == f64::MIN;
        let stopped = if blank { BLANK } else { FROZEN };
        match self.seen {
            Some((last, heard, since)) if last == picture => {
                if now.duration_since(since) < stopped
                    || sound - heard < HEARD
                    || self
                        .fixed
                        .is_some_and(|at| now.duration_since(at) < FIX_EVERY)
                {
                    return None;
                }
                self.fixed = Some(now);
                self.seen = None;
                // A restart that brought nothing back needs the video again.
                Some(if blank || std::mem::replace(&mut self.restarted, true) {
                    Fix::Reopen
                } else {
                    Fix::RestartDecoder
                })
            }
            _ => {
                if self.seen.is_some() {
                    self.restarted = false;
                }
                self.seen = Some((picture, sound, now));
                None
            }
        }
    }
}

/// Frame drops of the video playing.
#[module]
pub struct PictureHealth;

#[module]
impl PictureHealth {
    /// Takes the total of frames [dropped] so far by a video of [fps]
    /// frames a second and [height] tall, which may be lowered to the
    /// [available] heights. A window is read once in 9 seconds. The height
    /// to lower to when frames kept dropping, else 0.
    pub fn dropping(dropped: f64, fps: f64, height: f64, available: Vec<f64>) -> f64 {
        let mut watch = watch().lock().expect("lock poisoned by a panic");
        let now = Instant::now();
        let Some((at, before)) = watch.last else {
            watch.last = Some((now, dropped));
            return 0.0;
        };
        if now.duration_since(at) < WINDOW {
            return 0.0;
        }
        watch.last = Some((now, dropped));
        // libmpv counts again from 0 when the video is reloaded.
        let added = if dropped < before {
            dropped
        } else {
            dropped - before
        };
        if !count(&mut watch, added, fps) {
            return 0.0;
        }
        // "Quality first" keeps the picture's height.
        if crate::formats::strategy() == "quality" {
            return 0.0;
        }
        step_down(height, &available).unwrap_or(0.0)
    }

    /// Starts counting again, as a new video opens.
    pub fn reset() {
        *watch().lock().expect("lock poisoned by a panic") = Watch::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_down_one_quality_but_not_below_360p() {
        let heights = [2160.0, 1440.0, 1080.0, 720.0, 480.0, 360.0, 240.0];
        assert_eq!(step_down(1080.0, &heights), Some(720.0));
        assert_eq!(step_down(360.0, &heights), None);
        assert_eq!(step_down(720.0, &[]), None);
    }

    #[test]
    fn three_windows_in_a_row_make_a_streak() {
        let mut watch = Watch::default();
        assert!(!count(&mut watch, 30.0, 30.0));
        assert!(!count(&mut watch, 40.0, 30.0));
        assert!(count(&mut watch, 30.0, 30.0));
        assert!(!count(&mut watch, 30.0, 30.0));
        assert!(!count(&mut watch, 5.0, 30.0));
        assert_eq!(watch.streak, 0);
    }

    #[test]
    fn a_still_picture_restarts_the_decoder_then_reopens() {
        let mut frozen = Frozen::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        // The sound is heard as far as the clock goes.
        let mut look = |s: u64| frozen.look(Some((1.0, s as f64)), at(s));
        assert_eq!(look(0), None);
        assert_eq!(look(11), Some(Fix::RestartDecoder));
        assert_eq!(look(12), None);
        assert_eq!(look(30), None);
        assert_eq!(look(72), Some(Fix::Reopen));
        assert_eq!(frozen.look(None, at(80)), None);
    }

    #[test]
    fn another_video_does_not_wait_out_the_pause_of_the_last() {
        let mut frozen = Frozen::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        frozen.open("a");
        assert_eq!(frozen.look(Some((1.0, 0.0)), at(0)), None);
        assert_eq!(
            frozen.look(Some((1.0, 11.0)), at(11)),
            Some(Fix::RestartDecoder)
        );
        // Opened again, it is still the same video.
        frozen.open("a");
        assert_eq!(frozen.look(Some((1.0, 12.0)), at(12)), None);
        assert_eq!(frozen.look(Some((1.0, 23.0)), at(23)), None);
        frozen.open("b");
        assert_eq!(frozen.look(Some((1.0, 24.0)), at(24)), None);
        assert_eq!(
            frozen.look(Some((1.0, 35.0)), at(35)),
            Some(Fix::RestartDecoder)
        );
    }

    #[test]
    fn a_picture_that_never_came_stands_still_while_its_time_runs() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        // The picture's time follows the sound's.
        let look = |frozen: &mut Frozen, s: u64, track, shown| {
            let times = picture_or_none((s as f64, s as f64), track, shown);
            frozen.look(Some(times), at(s))
        };
        let mut blank = Frozen::default();
        assert_eq!(look(&mut blank, 0, true, false), None);
        assert_eq!(look(&mut blank, 11, true, false), None);
        assert_eq!(look(&mut blank, 16, true, false), Some(Fix::Reopen));
        // Sound alone, and a picture that shows.
        for (track, shown) in [(false, false), (true, true)] {
            let mut fine = Frozen::default();
            assert_eq!(look(&mut fine, 0, track, shown), None);
            assert_eq!(look(&mut fine, 11, track, shown), None);
        }
    }

    #[test]
    fn a_picture_that_waits_with_its_sound_is_left_alone() {
        let mut frozen = Frozen::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        // Both stand still: the video waits for data.
        assert_eq!(frozen.look(Some((1.0, 1.0)), at(0)), None);
        assert_eq!(frozen.look(Some((1.0, 1.0)), at(11)), None);
        assert_eq!(frozen.look(Some((1.0, 1.2)), at(90)), None);
        // Both go on.
        assert_eq!(frozen.look(Some((2.0, 2.0)), at(91)), None);
        assert_eq!(frozen.look(Some((13.0, 13.0)), at(102)), None);
    }
}
