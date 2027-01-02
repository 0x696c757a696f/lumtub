//! Pauses and plays on a video as the system says of the sound
//! (`lumtub_player::sound_held`).

use std::sync::Mutex;

use lumtub_player::sound_held::{SoundHeld, SoundNotice};

use crate::mpv::Mpv;

/// Tells [held] of [notice] and does to [mpv] what follows.
pub(crate) fn hear(mpv: &Mpv, held: &Mutex<SoundHeld>, notice: SoundNotice) {
    let playing = mpv.string("pause", 8).as_deref() == Some("no");
    let play = held
        .lock()
        .expect("lock poisoned by a panic")
        .hear(notice, playing);
    if let Some(play) = play {
        crate::app_info!("player: the sound is {notice:?}, play: {play}");
        mpv.set_property("pause", if play { "no" } else { "yes" });
    }
}
