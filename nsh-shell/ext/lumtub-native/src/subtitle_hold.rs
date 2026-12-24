//! A video that opens by itself waits on its first picture until the
//! translated subtitles shown with it are loaded, so its first lines are not
//! missed (lib/app/subtitle_actions.dart `_playOnceSubtitlesReady`).
//! Subtitles the video has in the language wanted load while it plays.

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use lumtub_net::http;
use serde_json::json;

use crate::subtitle_files::Player;

/// The most a video waits. It plays as soon as its subtitles are loaded;
/// this only guards against a service that never answers, since the first
/// stretch may take half a minute.
const LONGEST: Duration = Duration::from_secs(60);

/// The subtitles waited for, of the file of `generation`.
struct Held {
    generation: u64,
    first: bool,
    second: bool,
}

/// The video a player holds, if any.
#[derive(Default)]
pub(crate) struct Hold(Mutex<Option<Held>>);

impl Hold {
    /// Waits for the first or `second` subtitle of `generation`; true when
    /// nothing was waited for before.
    fn wait(&self, generation: u64, second: bool) -> bool {
        let mut held = self.0.lock().expect("lock poisoned by a panic");
        let before = held.take().filter(|h| h.generation == generation);
        let starts = before.is_none();
        let now = before.unwrap_or(Held {
            generation,
            first: false,
            second: false,
        });
        *held = Some(Held {
            first: now.first || !second,
            second: now.second || second,
            ..now
        });
        starts
    }

    /// The first or `second` subtitle of `generation` is loaded or never
    /// will be; true when that was the last one waited for.
    fn came(&self, generation: u64, second: bool) -> bool {
        let mut held = self.0.lock().expect("lock poisoned by a panic");
        let Some(now) = held.as_mut().filter(|h| h.generation == generation) else {
            return false;
        };
        if second {
            now.second = false;
        } else {
            now.first = false;
        }
        let done = !now.first && !now.second;
        if done {
            *held = None;
        }
        done
    }

    /// Waits for nothing more of `generation`; true when it did.
    fn end(&self, generation: u64) -> bool {
        self.0
            .lock()
            .expect("lock poisoned by a panic")
            .take_if(|h| h.generation == generation)
            .is_some()
    }
}

impl Player {
    /// Pauses the video that just opened until its first or `second`
    /// subtitle is loaded.
    pub(crate) fn hold(&self, second: bool) {
        let generation = self.generation.load(Ordering::SeqCst);
        let Some(mpv) = self.live(generation) else {
            return;
        };
        if !self.held.wait(generation, second) {
            return;
        }
        mpv.set_property("pause", "yes");
        (self.emit)("held", json!({"on": true}));
        let player = self.clone();
        http::runtime().spawn(async move {
            tokio::time::sleep(LONGEST).await;
            if player.held.end(generation) {
                crate::app_warn!("subtitles: not translated in time; the video plays without them");
                player.go_on(generation);
            }
        });
    }

    /// The first or `second` subtitle of the file of `generation` is loaded
    /// or never will be: the video held for it plays.
    pub(crate) fn subtitle_came(&self, generation: u64, second: bool) {
        if self.held.came(generation, second) {
            self.go_on(generation);
        }
    }

    /// The viewer plays or pauses the video held: it waits no longer.
    pub(crate) fn let_go(&self) {
        if self.held.end(self.generation.load(Ordering::SeqCst)) {
            (self.emit)("held", json!({"on": false}));
        }
    }

    fn go_on(&self, generation: u64) {
        if let Some(mpv) = self.live(generation) {
            (self.emit)("held", json!({"on": false}));
            mpv.set_property("pause", "no");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_waits_for_both_its_subtitles() {
        let hold = Hold::default();
        assert!(hold.wait(1, false));
        assert!(!hold.wait(1, true));
        assert!(!hold.came(1, false));
        assert!(hold.came(1, true));
        assert!(!hold.came(1, true));
    }

    #[test]
    fn another_video_or_the_viewer_ends_the_wait() {
        let hold = Hold::default();
        assert!(hold.wait(1, false));
        assert!(hold.wait(2, true));
        assert!(!hold.came(1, false));
        assert!(hold.end(2));
        assert!(!hold.end(2));
        assert!(!hold.came(2, true));
    }
}
