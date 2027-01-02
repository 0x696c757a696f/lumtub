//! A video left paused in a window nobody sees (minimised, in the tray,
//! behind the lock screen) still holds what libmpv read ahead, up to the
//! cache setting. After a while it keeps the small cache of a phone in the
//! background; the full one is back once the window shows or the video
//! plays (`_parkIfIdle`, lib/app/playback_events.dart).

use std::time::{Duration, Instant};

use crate::mpv::Mpv;

/// How long a video waits paused and unseen before its cache is let go.
const AFTER: Duration = Duration::from_mins(10);

/// What to do with the cache now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Stay,
    Park,
    Return,
}

/// One player's time out of use, looked at on its event thread.
#[derive(Default)]
pub(crate) struct Parking {
    since: Option<Instant>,
    parked: bool,
    /// The small cache is kept for a computer short of memory.
    #[cfg(any(windows, target_os = "linux"))]
    short: bool,
}

impl Parking {
    /// Lets the cache go or gives it back; [idle] while the video is paused
    /// and nobody sees it.
    pub(crate) fn check(&mut self, mpv: &Mpv, idle: bool) {
        match self.step(idle, Instant::now()) {
            Step::Stay => {}
            Step::Park => park(mpv),
            Step::Return => crate::engine_options::background(mpv, false),
        }
        #[cfg(any(windows, target_os = "linux"))]
        if !self.parked {
            let short = crate::memory_pressure::short();
            if short != self.short {
                self.short = short;
                crate::engine_options::background(mpv, short);
            }
        } else {
            // Its return brings the full cache: looked at anew then.
            self.short = false;
        }
    }

    fn step(&mut self, idle: bool, now: Instant) -> Step {
        if !idle {
            self.since = None;
            return if std::mem::take(&mut self.parked) {
                Step::Return
            } else {
                Step::Stay
            };
        }
        let since = *self.since.get_or_insert(now);
        if self.parked || now.duration_since(since) < AFTER {
            return Step::Stay;
        }
        self.parked = true;
        Step::Park
    }
}

/// Has libmpv keep little and read again from where the video is: lower
/// limits alone free nothing it already holds. A stream that cannot go
/// back to its place, such as a live one, keeps what it has.
fn park(mpv: &Mpv) {
    let yes = |name: &str| mpv.string(name, 8).as_deref() == Some("yes");
    if !yes("seekable") || yes("partially-seekable") {
        return;
    }
    let Some(at) = mpv.double("time-pos") else {
        return;
    };
    let before = crate::playback_test::resident_mb();
    crate::engine_options::background(mpv, true);
    mpv.command(&["drop-buffers"]);
    mpv.command(&["seek", &format!("{at:.3}"), "absolute+exact"]);
    crate::app_info!(
        "player: paused unseen for {} minutes, its cache let go; the app held {before} MB",
        AFTER.as_secs() / 60
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_goes_once_after_ten_idle_minutes_and_returns_with_the_viewer() {
        let mut parking = Parking::default();
        let start = Instant::now();
        let at = |minutes: u64| start + Duration::from_mins(minutes);
        assert_eq!(parking.step(true, at(0)), Step::Stay);
        assert_eq!(parking.step(true, at(9)), Step::Stay);
        assert_eq!(parking.step(true, at(10)), Step::Park);
        assert_eq!(parking.step(true, at(30)), Step::Stay);
        assert_eq!(parking.step(false, at(31)), Step::Return);
        assert_eq!(parking.step(false, at(32)), Step::Stay);
    }

    #[test]
    fn a_look_at_the_video_starts_the_wait_again() {
        let mut parking = Parking::default();
        let start = Instant::now();
        let at = |minutes: u64| start + Duration::from_mins(minutes);
        parking.step(true, at(0));
        parking.step(false, at(8));
        assert_eq!(parking.step(true, at(9)), Step::Stay);
        assert_eq!(parking.step(true, at(18)), Step::Stay);
        assert_eq!(parking.step(true, at(19)), Step::Park);
    }
}
