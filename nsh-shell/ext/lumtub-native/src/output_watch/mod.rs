//! Notices that the headphones or the speaker playing were pulled out on a
//! computer, where the sound would go on out loud
//! (`lumtub_player::sound_held`). A thread sleeps until the system tells of
//! a change; nothing is asked in between. A phone tells through notices of
//! its own (`android_media`, `player_ios`).

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, Weak};
use std::time::Duration;

use lumtub_player::sound_held::{SoundHeld, SoundNotice, pulled};

use crate::mpv::Mpv;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

/// How long a system may take to drop an output after it moved the sound
/// to the next one.
const GOING: Duration = Duration::from_millis(300);

/// What wakes the watching thread.
enum Told {
    Changed,
    End,
}

/// Wakes the watching thread; called by the system's notices, which must
/// not wait. Any thread.
struct Wake(SyncSender<Told>);

impl Wake {
    fn changed(&self) {
        // Full: a look is due already.
        let _ = self.0.try_send(Told::Changed);
    }
}

/// Watches the sound output until it is dropped.
pub(crate) struct OutputWatch(SyncSender<Told>);

impl OutputWatch {
    /// Pauses [mpv] when the output it plays on is pulled out.
    pub(crate) fn new(mpv: Weak<Mpv>) -> OutputWatch {
        let held = Mutex::new(SoundHeld::default());
        Self::start(move || {
            // A device chosen in Settings plays alone: without it nothing is
            // heard.
            if crate::audio_output::device() != "auto" {
                return;
            }
            if let Some(mpv) = mpv.upgrade() {
                crate::sound_notice::hear(&mpv, &held, SoundNotice::Unplugged);
            }
        })
    }

    fn start(tell: impl Fn() + Send + 'static) -> OutputWatch {
        let (send, told) = sync_channel(1);
        let wake = Wake(send.clone());
        let started = std::thread::Builder::new()
            .name("sound output".into())
            .spawn(move || watch(wake, &told, tell));
        if let Err(err) = started {
            crate::app_warn!("sound output: {err}");
        }
        OutputWatch(send)
    }
}

impl Drop for OutputWatch {
    fn drop(&mut self) {
        // The thread may be busy with a look: it must not be waited for
        // here.
        let end = self.0.clone();
        if end.try_send(Told::End).is_err() {
            std::thread::spawn(move || end.send(Told::End));
        }
    }
}

fn watch(wake: Wake, told: &Receiver<Told>, tell: impl Fn()) {
    let Some(mut system) = platform::System::new(wake) else {
        crate::app_debug!("sound output: the system tells nothing of it");
        return;
    };
    let mut playing = system.output();
    while let Ok(Told::Changed) = told.recv() {
        let now = system.output();
        let Some(old) = &playing else {
            playing = now;
            continue;
        };
        let moved = now.as_ref().is_none_or(|now| now.id != old.id);
        let mut there = !moved || system.there(&old.id);
        if moved && there {
            std::thread::sleep(GOING);
            there = system.there(&old.id);
        }
        if pulled(old, now.as_ref(), there) {
            tell();
        }
        if now.is_some() || !there {
            playing = now;
        }
    }
}

/// Against a real sound server, which the build machines lack:
/// `pulseaudio` and `pactl` make outputs and take them away.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::mpsc::channel;

    fn pactl(arguments: &[&str]) -> String {
        let done = Command::new("pactl")
            .args(arguments)
            .output()
            .expect("pactl runs");
        assert!(done.status.success(), "{arguments:?}");
        String::from_utf8(done.stdout)
            .expect("text")
            .trim()
            .to_owned()
    }

    #[test]
    #[ignore = "needs a running PulseAudio"]
    fn an_output_taken_away_is_told() {
        let sink = |name: &str| {
            pactl(&[
                "load-module",
                "module-null-sink",
                &format!("sink_name={name}"),
            ])
        };
        let (_speakers, usb) = (sink("speakers"), sink("usb"));
        pactl(&["set-default-sink", "usb"]);
        let (told, heard) = channel();
        let watch = OutputWatch::start(move || told.send(()).unwrap());
        std::thread::sleep(GOING);
        // Only chosen, and changed in volume: nothing was pulled.
        pactl(&["set-default-sink", "speakers"]);
        pactl(&["set-sink-volume", "speakers", "50%"]);
        pactl(&["set-default-sink", "usb"]);
        assert!(heard.recv_timeout(GOING * 4).is_err());
        pactl(&["unload-module", &usb]);
        heard.recv_timeout(GOING * 4).unwrap();
        // The thread ends with the watch.
        drop(watch);
        assert!(
            heard
                .recv_timeout(GOING * 4)
                .is_err_and(|end| end == std::sync::mpsc::RecvTimeoutError::Disconnected)
        );
    }
}
