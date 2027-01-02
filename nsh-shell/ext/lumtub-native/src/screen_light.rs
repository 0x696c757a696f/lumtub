//! The screen's brightness, which a finger on the left half of the video
//! sets on a phone or tablet for as long as the video is there. The
//! picture's own brightness stays with the sliders in the player's panel,
//! and for a screen nothing here can dim.

#[cfg(any(target_os = "android", target_os = "ios", test))]
mod scale {
    /// What is shown for a screen whose brightness is unknown.
    pub(super) const UNKNOWN: f64 = 50.0;
    /// The darkest a swipe goes: the picture must stay findable.
    const DARKEST: f64 = 1.0;
    /// Android counts in light, of which the eye sees the first steps best;
    /// its own slider bends the scale about so. iOS counts as its slider
    /// does.
    const BEND: f64 = if cfg!(target_os = "ios") { 1.0 } else { 2.2 };

    /// [light] of the system, 0 to 1, in percent of the slider.
    pub(super) fn percent(light: f64) -> f64 {
        if !(0.0..=1.0).contains(&light) {
            return UNKNOWN;
        }
        (light.powf(1.0 / BEND) * 100.0).round().max(DARKEST)
    }

    pub(super) fn light(percent: f64) -> f64 {
        (percent / 100.0).powf(BEND)
    }

    pub(super) fn stepped(percent: f64, steps: f64) -> f64 {
        (percent + steps).clamp(DARKEST, 100.0)
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
mod held {
    use super::scale;
    use std::sync::Mutex;

    /// The brightness a finger starts from or has set, in percent.
    #[derive(Default)]
    struct Held {
        now: Option<f64>,
        /// The system's, to give back; none while nothing was changed.
        before: Option<f64>,
    }

    static HELD: Mutex<Held> = Mutex::new(Held {
        now: None,
        before: None,
    });

    /// Reads the screen's brightness, as a finger comes down. Main thread.
    pub(crate) fn look() {
        let light = system::now();
        let mut held = HELD.lock().expect("lock poisoned by a panic");
        if held.before.is_none() {
            held.now = light.map(scale::percent);
        }
    }

    /// [steps] percent brighter, for [apply] to show; the brightness then.
    pub(crate) fn step(steps: f64) -> f64 {
        let mut held = HELD.lock().expect("lock poisoned by a panic");
        let now = held.now.unwrap_or(scale::UNKNOWN);
        held.before.get_or_insert(now);
        let next = scale::stepped(now, steps);
        held.now = Some(next);
        next
    }

    /// Shows what [step] set last. Main thread.
    pub(crate) fn apply() {
        let now = HELD.lock().expect("lock poisoned by a panic").now;
        if let Some(now) = now {
            system::set(Some(scale::light(now)));
        }
    }

    /// Whether the screen must be given back: [give_back] does it.
    pub(crate) fn taken() -> bool {
        HELD.lock()
            .expect("lock poisoned by a panic")
            .before
            .is_some()
    }

    /// The system's own brightness again. Main thread.
    pub(crate) fn give_back() {
        let before = {
            let mut held = HELD.lock().expect("lock poisoned by a panic");
            held.now = None;
            held.before.take()
        };
        if let Some(before) = before {
            // Android goes by its setting again, which may have changed
            // meanwhile; iOS has only the one value.
            system::set(cfg!(target_os = "ios").then(|| scale::light(before)));
        }
    }

    #[cfg(target_os = "android")]
    use crate::android_phone::screen_light as system;

    #[cfg(target_os = "ios")]
    mod system {
        use objc2::msg_send;
        use objc2::rc::Retained;
        use objc2::runtime::AnyObject;
        use objc2_core_foundation::CGFloat;

        fn screen() -> Option<Retained<AnyObject>> {
            let screen = crate::apple_media::class(c"UIScreen")?;
            // SAFETY: UIScreen's documented API, on the main thread.
            Some(unsafe { msg_send![screen, mainScreen] })
        }

        pub(super) fn now() -> Option<f64> {
            let screen = screen()?;
            // SAFETY: as in [screen].
            let light: CGFloat = unsafe { msg_send![&screen, brightness] };
            Some(light)
        }

        pub(super) fn set(light: Option<f64>) {
            if let (Some(screen), Some(light)) = (screen(), light) {
                // SAFETY: as in [screen].
                let (): () = unsafe { msg_send![&screen, setBrightness: light as CGFloat] };
            }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) use held::{apply, give_back, look, step, taken};

#[cfg(test)]
mod tests {
    use super::scale::*;

    #[test]
    fn the_screens_light_and_the_slider_go_together() {
        for percent_ in [1.0, 20.0, 50.0, 100.0] {
            assert_eq!(percent(light(percent_)), percent_);
        }
        // Half the slider is less than half the light.
        assert!(light(50.0) < 0.3);
        assert_eq!(percent(-1.0), UNKNOWN);
        assert_eq!(percent(f64::NAN), UNKNOWN);
    }

    #[test]
    fn a_swipe_stays_within_the_screens_range() {
        assert_eq!(stepped(50.0, 7.0), 57.0);
        assert_eq!(stepped(3.0, -20.0), 1.0);
        assert_eq!(stepped(95.0, 20.0), 100.0);
    }
}
