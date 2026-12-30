//! 跳过静音: plays silent stretches faster, as the Flutter app's
//! `SilenceSkipper` (lib/skip_silence.dart) does. With subtitle lines the
//! stretches between them are what is skipped. Without, loudness decides:
//! libmpv has no skip-silence of its own, so an ffmpeg `silencedetect`
//! filter goes into the audio chain and mpv's `af-metadata` for it is read;
//! the speed goes up while it reports silence and back to the viewer's at
//! its end. Livestreams are never skipped (the watch page leaves it off).

/// The label of the filter in mpv's audio chain.
pub(crate) const LABEL: &str = "lumtub_silence";
/// The mpv property holding what the filter last reported.
pub(crate) const PROPERTY: &str = "af-metadata/lumtub_silence";
/// What `af add` takes: quieter than -30 dB for half a second is silence.
pub(crate) const FILTER: &str = "@lumtub_silence:lavfi=[silencedetect=n=-30dB:d=0.5]";
/// The speed during silence.
pub(crate) const BOOST: f64 = 4.0;
/// A stretch between lines shorter than this is played as it is, in seconds.
const SHORTEST_GAP: f64 = 1.5;
/// Kept at the viewer's speed after a line ends, for its last sound.
const AFTER_LINE: f64 = 0.25;
/// How long, at the viewer's speed, before a line the speed comes back; it
/// is counted at the raised speed, as positions come only so often.
const BEFORE_LINE: f64 = 0.4;

/// Whether `position` is well between two of `lines` (start and end, in
/// order of start), or before the first or after the last.
fn between(lines: &[(f64, f64)], position: f64) -> bool {
    let after = lines.partition_point(|l| l.0 <= position);
    // The latest end of the lines started by now: lines may overlap.
    let spoken = lines[after.saturating_sub(8)..after]
        .iter()
        .fold(0.0, |end: f64, l| end.max(l.1));
    let next = lines.get(after).map(|l| l.0);
    if next.is_some_and(|n| n - spoken < SHORTEST_GAP) {
        return false;
    }
    let from = if after == 0 { 0.0 } else { spoken + AFTER_LINE };
    position >= from && next.is_none_or(|n| position < n - BEFORE_LINE * BOOST)
}

/// Whether the speed is raised for silence, and the viewer's own speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Skipper {
    pub(crate) enabled: bool,
    pub(crate) user_rate: f64,
    pub(crate) boosted: bool,
    /// Subtitle lines decide now rather than loudness.
    by_lines: bool,
}

impl Default for Skipper {
    fn default() -> Self {
        Self {
            enabled: false,
            user_rate: 1.0,
            boosted: false,
            by_lines: false,
        }
    }
}

/// Whether [text], mpv's `af-metadata` for the filter, says silence
/// started (true), ended (false) or neither (none).
fn silence_in(text: &str) -> Option<bool> {
    if text.contains("silence_end") {
        Some(false)
    } else if text.contains("silence_start") {
        Some(true)
    } else {
        None
    }
}

impl Skipper {
    /// Starts skipping, with [rate] as the viewer's speed.
    pub(crate) fn enable(&mut self, rate: f64) {
        *self = Self {
            enabled: true,
            user_rate: rate,
            boosted: false,
            by_lines: false,
        };
    }

    /// Stops skipping; the speed to go back to when it was raised.
    pub(crate) fn disable(&mut self) -> Option<f64> {
        let back = self.boosted.then_some(self.user_rate);
        self.enabled = false;
        self.boosted = false;
        back
    }

    /// [text] from the filter: the speed to set, if any.
    pub(crate) fn on_metadata(&mut self, text: &str) -> Option<f64> {
        if !self.enabled || self.by_lines {
            return None;
        }
        match silence_in(text)? {
            true if !self.boosted && self.user_rate < BOOST => {
                self.boosted = true;
                Some(BOOST)
            }
            false if self.boosted => {
                self.boosted = false;
                Some(self.user_rate)
            }
            _ => None,
        }
    }

    /// Playback is at `position` with the subtitle `lines`, none when no
    /// subtitle is shown: the speed to set, if any.
    pub(crate) fn on_lines(&mut self, lines: &[(f64, f64)], position: f64) -> Option<f64> {
        if !self.enabled || (lines.is_empty() && !self.by_lines) {
            return None;
        }
        self.by_lines = !lines.is_empty();
        let quiet = self.by_lines && self.user_rate < BOOST && between(lines, position);
        if quiet == self.boosted {
            return None;
        }
        self.boosted = quiet;
        Some(if quiet { BOOST } else { self.user_rate })
    }

    /// mpv reports speed [rate]: kept as the viewer's unless it is only
    /// what skipping set.
    pub(crate) fn observe_rate(&mut self, rate: f64) {
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        if self.enabled && same(rate, BOOST) {
            return;
        }
        if self.enabled && self.boosted {
            if same(rate, self.user_rate) {
                return;
            }
            self.boosted = false;
        }
        self.user_rate = rate;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_raises_the_speed_and_its_end_brings_it_back() {
        let mut s = Skipper::default();
        assert_eq!(s.on_metadata("lavfi.silence_start=1.2"), None);
        s.enable(1.25);
        assert_eq!(
            s.on_metadata("{\"lavfi.silence_start\":\"1.2\"}"),
            Some(BOOST)
        );
        s.observe_rate(BOOST);
        assert_eq!(s.on_metadata("lavfi.silence_start=1.3"), None);
        assert_eq!(
            s.on_metadata("lavfi.silence_end=3.0 lavfi.silence_duration=1.8"),
            Some(1.25)
        );
        s.observe_rate(1.25);
        assert_eq!(s.user_rate, 1.25);
    }

    #[test]
    fn the_viewer_speed_wins_and_off_restores_it() {
        let mut s = Skipper::default();
        s.enable(1.0);
        assert_eq!(s.on_metadata("silence_start"), Some(BOOST));
        s.observe_rate(2.0);
        assert!(!s.boosted);
        assert_eq!(s.user_rate, 2.0);
        assert_eq!(s.on_metadata("silence_start"), Some(BOOST));
        assert_eq!(s.disable(), Some(2.0));
        s.enable(4.0);
        assert_eq!(s.on_metadata("silence_start"), None);
    }

    #[test]
    fn with_lines_the_gaps_between_them_are_skipped() {
        let lines = [(0.5, 4.0), (10.0, 12.0)];
        let mut s = Skipper::default();
        s.enable(1.0);
        assert_eq!(s.on_lines(&lines, 0.1), None);
        assert_eq!(s.on_lines(&lines, 3.0), None);
        assert_eq!(s.on_lines(&lines, 5.0), Some(BOOST));
        assert_eq!(s.on_metadata("silence_end"), None);
        assert_eq!(s.on_lines(&lines, 9.0), Some(1.0));
        assert_eq!(s.on_lines(&lines, 13.0), Some(BOOST));
        assert_eq!(s.on_lines(&[], 13.1), Some(1.0));
    }
}
