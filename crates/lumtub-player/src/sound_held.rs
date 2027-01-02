//! What calls, other apps and a pulled plug do to playback
//! (docs/REQUIREMENTS.md, "SHOULD — audio").

/// What the system says of the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundNotice {
    /// Another app plays from now on.
    Taken,
    /// A call, an alarm or a voice assistant has the sound for a while.
    Interrupted,
    /// That is over; `resume`: the system suggests playing on.
    Over { resume: bool },
    /// The headphones or the speaker playing are gone: the sound would go
    /// on out loud.
    Unplugged,
}

/// Whether a video waits for an interruption to end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SoundHeld {
    waiting: bool,
}

impl SoundHeld {
    /// Takes [notice], while the video is `playing` or paused: whether to
    /// play (true) or pause (false) now, none to leave it as it is. Only a
    /// video that an interruption paused plays on after it.
    pub fn hear(&mut self, notice: SoundNotice, playing: bool) -> Option<bool> {
        match notice {
            SoundNotice::Interrupted => {
                self.waiting |= playing;
                playing.then_some(false)
            }
            SoundNotice::Over { resume } => {
                let waited = std::mem::take(&mut self.waiting);
                (waited && resume && !playing).then_some(true)
            }
            SoundNotice::Taken | SoundNotice::Unplugged => {
                self.waiting = false;
                playing.then_some(false)
            }
        }
    }
}

/// The output a computer plays on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundOutput {
    /// The system's name of it.
    pub id: String,
    /// It plays through a plug for headphones, which the speakers may share
    /// it with.
    pub headphones: bool,
}

/// Whether the plug of [old] was pulled, now that the sound goes to [now];
/// `there`: [old] can still play, so that the user only chose another one.
pub fn pulled(old: &SoundOutput, now: Option<&SoundOutput>, there: bool) -> bool {
    match now {
        Some(now) if now.id == old.id => old.headphones && !now.headphones,
        _ => !there,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulled_plug_is_told_from_a_change_of_mind() {
        let output = |id: &str, headphones| SoundOutput {
            id: id.into(),
            headphones,
        };
        let (speakers, plug) = (output("built in", false), output("built in", true));
        let usb = output("usb", false);
        // One output, which the plug shares with the speakers.
        assert!(pulled(&plug, Some(&speakers), true));
        assert!(!pulled(&speakers, Some(&plug), true));
        // An output of its own: gone, or only no longer chosen.
        assert!(pulled(&usb, Some(&speakers), false));
        assert!(!pulled(&usb, Some(&speakers), true));
        // The last one is gone; or the system has no answer for a moment.
        assert!(pulled(&usb, None, false));
        assert!(!pulled(&usb, None, true));
    }

    const OVER: SoundNotice = SoundNotice::Over { resume: true };

    #[test]
    fn a_video_plays_on_after_a_call() {
        let mut held = SoundHeld::default();
        assert_eq!(held.hear(SoundNotice::Interrupted, true), Some(false));
        // Told twice, as some phones do.
        assert_eq!(held.hear(SoundNotice::Interrupted, false), None);
        assert_eq!(held.hear(OVER, false), Some(true));
        assert_eq!(held.hear(OVER, false), None);
    }

    #[test]
    fn a_paused_video_stays_paused_after_a_call() {
        let mut held = SoundHeld::default();
        assert_eq!(held.hear(SoundNotice::Interrupted, false), None);
        assert_eq!(held.hear(OVER, false), None);
    }

    #[test]
    fn nothing_plays_on_by_itself_after_another_app_or_a_pulled_plug() {
        for end in [SoundNotice::Taken, SoundNotice::Unplugged] {
            let mut held = SoundHeld::default();
            assert_eq!(held.hear(end, true), Some(false));
            assert_eq!(held.hear(OVER, false), None);
            // Also when it happens during a call.
            assert_eq!(held.hear(SoundNotice::Interrupted, true), Some(false));
            assert_eq!(held.hear(end, false), None);
            assert_eq!(held.hear(OVER, false), None);
        }
    }

    #[test]
    fn the_system_may_advise_against_playing_on() {
        let mut held = SoundHeld::default();
        assert_eq!(held.hear(SoundNotice::Interrupted, true), Some(false));
        assert_eq!(held.hear(SoundNotice::Over { resume: false }, false), None);
        assert_eq!(held.hear(OVER, false), None);
    }
}
