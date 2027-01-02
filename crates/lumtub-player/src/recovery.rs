//! When a video that stopped because of the network is opened again where it
//! was, and when to give up (lib/playback_recovery.dart).

use std::time::{Duration, Instant};

/// Attempts allowed within [WINDOW].
pub const MAX_ATTEMPTS: usize = 3;
/// How long an attempt counts, so a long video recovers from several
/// separate outages.
pub const WINDOW: Duration = Duration::from_secs(120);
/// How long buffering, or a reopened video, may stand still.
pub const STALL: Duration = Duration::from_secs(20);
/// A pause after which the addresses may be gone, and the video is opened
/// afresh.
pub const LONG_PAUSE: Duration = Duration::from_secs(30 * 60);
/// Decoded playback that counts as recovered, in seconds.
const RECOVERED: f64 = 10.0;
/// How long after a jump forward a failure is taken to have caused it.
const JUMP_WINDOW: Duration = Duration::from_secs(15);

/// libmpv reports the end of a stream it can no longer read as if the video
/// had finished; a real ending is within a few seconds of the duration.
pub fn ended_early(position: f64, duration: f64) -> bool {
    duration > 30.0 && position > 0.0 && position < duration - 5.0
}

#[derive(Debug, Clone, Copy)]
struct Watched {
    position: f64,
    observed: Instant,
    advanced: Instant,
    progress: f64,
}

/// The attempts at reopening one video.
#[derive(Debug, Default)]
pub struct Recovery {
    attempts: Vec<Instant>,
    watched: Option<Watched>,
}

impl Recovery {
    pub const fn new() -> Self {
        Self {
            attempts: Vec::new(),
            watched: None,
        }
    }

    /// Whether another attempt at [position] is allowed; recorded if so.
    pub fn try_attempt(&mut self, position: f64, now: Instant) -> bool {
        self.attempts.retain(|&at| now.duration_since(at) <= WINDOW);
        if self.attempts.len() >= MAX_ATTEMPTS {
            return false;
        }
        self.attempts.push(now);
        self.watched = Some(Watched {
            position,
            observed: now,
            advanced: now,
            progress: 0.0,
        });
        true
    }

    /// Does not count the attempt just allowed.
    pub fn forgive(&mut self) {
        self.attempts.pop();
    }

    /// Whether the reopened video has stood still for [STALL].
    pub fn stalled(&self, now: Instant) -> bool {
        self.watched
            .is_some_and(|w| now.duration_since(w.advanced) >= STALL)
    }

    /// Counts decoded, advancing playback at [rate]; opening, buffering and
    /// seeking start the count again. True once recovered.
    pub fn observe(&mut self, position: f64, playing: bool, rate: f64, now: Instant) -> bool {
        let Some(watched) = &mut self.watched else {
            return false;
        };
        let elapsed = now.duration_since(watched.observed).as_secs_f64();
        let advance = position - watched.position;
        watched.position = position;
        watched.observed = now;
        if !playing || advance < 0.0 || advance > elapsed * rate + 0.5 {
            watched.progress = 0.0;
            return false;
        }
        if advance == 0.0 {
            return false;
        }
        watched.advanced = now;
        watched.progress += advance;
        if watched.progress < RECOVERED {
            return false;
        }
        self.reset();
        true
    }

    pub fn reset(&mut self) {
        self.attempts.clear();
        self.watched = None;
    }
}

/// Frames that failed to decode before the video is opened again.
const BROKEN_FRAMES: usize = 3;
/// The time they must fail within.
const BROKEN_WITHIN: Duration = Duration::from_secs(10);

/// Repeated decoder errors: data cut off mid-frame leaves the decoder
/// failing on every frame over a still picture.
#[derive(Debug, Default)]
pub struct DecodeErrors {
    at: std::collections::VecDeque<Instant>,
}

impl DecodeErrors {
    /// Counts one failed frame; true when the picture is broken.
    pub fn failed(&mut self, now: Instant) -> bool {
        self.at.push_back(now);
        if self.at.len() > BROKEN_FRAMES {
            self.at.pop_front();
        }
        self.at.len() == BROKEN_FRAMES
            && self
                .at
                .front()
                .is_some_and(|first| now.duration_since(*first) <= BROKEN_WITHIN)
    }
}

/// How long after a new decoder its errors are not counted: the last of the
/// old one's still come.
pub const RENEWAL: Duration = Duration::from_secs(5);

/// Whether the system took the decoder away: iOS invalidates an app's
/// VideoToolbox sessions while it is in the background
/// (kVTInvalidSessionErr), and Android takes a MediaCodec back for another
/// app. Every frame fails from then on; a new decoder brings the picture
/// back, opening the stream again does not.
pub fn decoder_lost(text: &str) -> bool {
    text.contains("invalid session")
        || text.contains("-12903")
        || text.contains("IllegalStateException")
            && (text.contains("Released state")
                || text.contains("Pending dequeue output buffer request cancelled"))
}

/// Whether the graphics device went away, as after a driver reset:
/// DXGI_ERROR_DEVICE_REMOVED, _HUNG and _RESET, or decoded surfaces that no
/// longer reach the picture.
pub fn graphics_lost(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.contains("mapping hardware decoded surface failed")
        || ["887a0005", "887a0006", "887a0007"]
            .iter()
            .any(|code| text.contains(code))
}

/// Where to reopen: a stream that can no longer be read may jump to its end
/// before it reports the video finished.
#[derive(Debug, Default, Clone, Copy)]
pub struct ResumePoint {
    position: f64,
    observed: Option<Instant>,
    jump: Option<(f64, Instant)>,
}

impl ResumePoint {
    pub fn observe(&mut self, position: f64, rate: f64, now: Instant) {
        if let Some(observed) = self.observed {
            let allowed = now.duration_since(observed).as_secs_f64() * rate + 2.0;
            let recent = self
                .jump
                .is_some_and(|(_, at)| now.duration_since(at) <= JUMP_WINDOW);
            if position - self.position > allowed && !recent {
                self.jump = Some((self.position, now));
            }
        }
        self.position = position;
        self.observed = Some(now);
    }

    /// Where playback was before a recent jump forward, else where it is.
    pub fn before_failure(&self, now: Instant) -> f64 {
        match self.jump {
            Some((before, at)) if now.duration_since(at) <= JUMP_WINDOW => before,
            _ => self.position,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn lines_about_a_lost_decoder_or_graphics_device_are_told_apart() {
        assert!(decoder_lost(
            "vt decoder cb: output image buffer is null: -12903"
        ));
        assert!(decoder_lost(
            "java.lang.IllegalStateException: Released state"
        ));
        assert!(!decoder_lost("java.lang.IllegalStateException: other"));
        assert!(!decoder_lost(
            "Error while decoding frame (hardware decoding)!"
        ));
        assert!(graphics_lost("Device removed: DXGI_ERROR (0x887A0005)"));
        assert!(graphics_lost("Mapping hardware decoded surface failed."));
        assert!(!graphics_lost("Failed to query swap chain"));
    }

    #[test]
    fn three_attempts_in_two_minutes_then_more_later() {
        let start = Instant::now();
        let mut recovery = Recovery::new();
        for second in 0..3 {
            assert!(recovery.try_attempt(5.0, at(start, second)));
        }
        assert!(!recovery.try_attempt(5.0, at(start, 3)));
        assert!(recovery.try_attempt(5.0, at(start, 130)));
    }

    #[test]
    fn ten_seconds_of_progress_recover() {
        let start = Instant::now();
        let mut recovery = Recovery::new();
        assert!(recovery.try_attempt(100.0, start));
        assert!(!recovery.stalled(at(start, 19)) && recovery.stalled(at(start, 20)));
        // A seek to the resume point is not playback.
        assert!(!recovery.observe(500.0, true, 1.0, at(start, 1)));
        for second in 2..11 {
            assert!(!recovery.observe(499.0 + second as f64, true, 1.0, at(start, second)));
        }
        assert!(recovery.observe(510.0, true, 1.0, at(start, 11)));
        assert!(!recovery.stalled(at(start, 60)));
    }

    #[test]
    fn three_failed_frames_in_ten_seconds_break_the_picture() {
        let start = Instant::now();
        let mut errors = DecodeErrors::default();
        assert!(!errors.failed(start) && !errors.failed(at(start, 6)));
        assert!(!errors.failed(at(start, 11)));
        assert!(errors.failed(at(start, 12)));
    }

    #[test]
    fn a_jump_just_before_the_failure_is_undone() {
        let start = Instant::now();
        let mut point = ResumePoint::default();
        point.observe(40.0, 1.0, start);
        point.observe(600.0, 1.0, at(start, 1));
        assert_eq!(point.before_failure(at(start, 2)), 40.0);
        assert_eq!(point.before_failure(at(start, 30)), 600.0);
        assert!(ended_early(40.0, 600.0));
        assert!(!ended_early(598.0, 600.0) && !ended_early(10.0, 20.0));
    }

    #[test]
    fn a_reopened_video_is_fetched_again_only_after_standing_still() {
        let start = Instant::now();
        let mut recovery = Recovery::new();
        assert!(!recovery.stalled(at(start, 100)));
        assert!(recovery.try_attempt(30.0, start));
        assert!(!recovery.stalled(at(start, STALL.as_secs() - 1)));
        assert!(recovery.stalled(at(start, STALL.as_secs())));
        // Progress puts the time it has to stand still off again.
        recovery.observe(31.0, true, 1.0, at(start, STALL.as_secs()));
        assert!(!recovery.stalled(at(start, STALL.as_secs() + 1)));
    }
}
