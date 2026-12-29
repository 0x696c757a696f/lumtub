//! When a picture-in-picture window closes because the app came back.
//!
//! Back from the background, the video belongs in the app again. The
//! system tells of the way back in several notices, of the app and of its
//! scene, in an order that differs between systems; and it ignores a
//! closing asked for while the app is still on its way, so the closing is
//! asked again for a while.

use std::time::Duration;

/// How long after a closing it is asked again while the window is still
/// open.
pub const CLOSE_AGAIN: Duration = Duration::from_millis(250);
/// How many times a closing is asked again: three seconds in all.
pub const CLOSE_TRIES: u32 = 12;

/// Whether a picture-in-picture window open now belongs back in the app:
/// only after a trip to the background, whichever order the app's and its
/// scene's notices come in. A window opened with the app on screen stays.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PipReturn {
    /// Set when the app leaves for the background, until it is back and
    /// active.
    away: bool,
}

impl PipReturn {
    /// The app (or its scene) went to the background.
    pub fn left_app(&mut self) {
        self.away = true;
    }

    /// The app (or its scene) is about to come to the foreground;
    /// `active`: whether the app is active already. True when the window
    /// closes now.
    pub fn entering_foreground(&mut self, active: bool) -> bool {
        self.away = true;
        self.became_active(active)
    }

    /// The app (or its scene) became active, or is `active` now. True when
    /// the window closes now.
    pub fn became_active(&mut self, active: bool) -> bool {
        if self.away && active {
            self.away = false;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_closes_once_the_app_is_back_and_active() {
        let mut state = PipReturn::default();
        state.left_app();
        assert!(!state.entering_foreground(false));
        assert!(state.became_active(true));
        assert!(!state.became_active(true));
    }

    #[test]
    fn a_scene_active_before_the_app_says_it_comes_back_closes_it_too() {
        let mut state = PipReturn::default();
        state.left_app();
        assert!(state.became_active(true));
        assert!(state.entering_foreground(true));
        assert!(!state.became_active(true));
    }

    #[test]
    fn the_way_back_alone_is_enough() {
        let mut state = PipReturn::default();
        assert!(!state.entering_foreground(false));
        assert!(state.became_active(true));
    }

    #[test]
    fn a_window_opened_with_the_app_on_screen_stays() {
        let mut state = PipReturn::default();
        assert!(!state.became_active(true));
        assert!(!state.became_active(true));
    }

    #[test]
    fn a_trip_away_is_used_up_by_the_return() {
        let mut state = PipReturn::default();
        state.left_app();
        let _ = state.entering_foreground(false);
        let _ = state.became_active(true);
        assert!(!state.became_active(true));
    }

    #[test]
    fn the_closing_is_asked_again_for_three_seconds() {
        assert_eq!(CLOSE_AGAIN * CLOSE_TRIES, Duration::from_secs(3));
    }
}
