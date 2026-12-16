//! AirPlay 2 speakers playing the sound of a video together, in step
//! (lib/cast/airplay_audio.dart): `lumtub_core::airplay::audio` decodes the
//! AAC stream the cast server serves and sends it to every speaker, each
//! with its own volume; `set_volume` without a speaker sets them all. The
//! core's calls block while the speakers answer, as the cast calls here do.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::sync::{Arc, Mutex};

use lumtub_core::airplay::audio;
use lumtub_core::taste::lumtub_string_free;
use serde_json::{Value, json};

use crate::cast::{Device, Found, Media, Protocol, State, Status};
use crate::cast_airplay::{self, PIN_NEEDED};

/// What the core answers when it has no such session.
const NO_SESSION: &str = "no such session";

/// The most speakers of one group the core takes.
pub(crate) const MAX_SPEAKERS: usize = audio::MAX_SPEAKERS;

/// The text of a core answer, which is freed here; none for a null one.
fn taken(answer: *mut c_char) -> Option<Value> {
    if answer.is_null() {
        return None;
    }
    // SAFETY: A non-null answer is a NUL-terminated string the core made
    // with `CString::into_raw`; it stays valid until freed below.
    let read = serde_json::from_slice(unsafe { CStr::from_ptr(answer) }.to_bytes());
    // SAFETY: `answer` came from the core and is freed once, here.
    unsafe { lumtub_string_free(answer) };
    read.ok()
}

/// An answer of the core's audio sender, or its refusal as the error.
fn answered(answer: Option<Value>) -> Result<Value, String> {
    let answer = answer.ok_or("no answer")?;
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None => Ok(answer),
    }
}

/// Whether the core took a steering request.
fn steered(taken: bool) -> Result<(), String> {
    if taken {
        Ok(())
    } else {
        Err(NO_SESSION.to_owned())
    }
}

/// One call to the core's audio sender; [op] is start, seek, pause,
/// resume, volume, stop or status. Blocks while the speakers answer.
fn call(op: &str, session: u64, ask: &Value) -> Result<Value, String> {
    let text = ask.to_string();
    let (bytes, length) = (text.as_ptr(), text.len());
    // SAFETY: `bytes` and `length` are those of `text`, which outlives the
    // call, as each function's `# Safety` asks.
    unsafe {
        match op {
            "start" => answered(taken(audio::lumtub_airplay_audio_start(bytes, length))),
            "seek" => answered(taken(audio::lumtub_airplay_audio_seek(
                session, bytes, length,
            ))),
            "volume" => steered(audio::lumtub_airplay_audio_volume(session, bytes, length))
                .map(|()| json!({})),
            "pause" => steered(audio::lumtub_airplay_audio_pause(session)).map(|()| json!({})),
            "resume" => steered(audio::lumtub_airplay_audio_resume(session)).map(|()| json!({})),
            "stop" => {
                audio::lumtub_airplay_audio_stop(session);
                Ok(json!({}))
            }
            "status" => answered(taken(audio::lumtub_airplay_audio_status(session))),
            _ => Err("unknown request".to_owned()),
        }
    }
}

/// The state lumtub_core reports for a group of speakers.
fn state_of(status: &Value) -> State {
    match status.get("state").and_then(Value::as_str) {
        Some("playing") => State::Playing,
        Some("paused") => State::Paused,
        Some("ended") => State::Stopped,
        _ => State::Loading,
    }
}

/// What the speakers' volumes are, as the page shows them.
pub(crate) struct Volumes {
    pub(crate) master: f64,
    /// Each speaker's id, name and volume, 0 to 1.
    pub(crate) speakers: Vec<(String, String, f64)>,
}

#[derive(Default)]
struct Now {
    session: Option<u64>,
    /// The address the speakers play, which a seek plays again.
    url: Option<String>,
    volumes: HashMap<String, f64>,
    master: Option<f64>,
    /// The speakers that could not play, with why, by name.
    failed: Vec<(String, String)>,
}

/// One or more AirPlay 2 speakers that play the sound together.
pub(crate) struct Speakers {
    members: Vec<Arc<Found>>,
    now: Mutex<Now>,
}

impl Speakers {
    /// The group of [members], each an AirPlay receiver the core can send
    /// sound to; none when one is not.
    pub(crate) fn group(members: Vec<Arc<Found>>) -> Option<Found> {
        let airplay = |m: &Arc<Found>| m.device.airplay().is_some_and(|a| a.streams_audio());
        if members.is_empty() || members.len() > MAX_SPEAKERS || !members.iter().all(airplay) {
            return None;
        }
        let first = &members[0];
        let found = Found {
            id: format!(
                "airplay-speakers:{}",
                members
                    .iter()
                    .map(|m| m.id.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            name: members
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            protocol: Protocol::AirPlay,
            apple: false,
            audio_only: true,
            host: first.host.clone(),
            port: first.port,
            device: Arc::new(Speakers {
                members,
                now: Mutex::new(Now::default()),
            }),
        };
        Some(found)
    }

    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().expect("lock poisoned by a panic")
    }

    /// The speakers that could not play, with why, since the last call.
    pub(crate) fn take_failed(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.now().failed)
    }

    /// Each speaker's volume, and the volume of all of them.
    pub(crate) fn volumes(&self) -> Volumes {
        let now = self.now();
        Volumes {
            master: now.master.unwrap_or(1.0),
            speakers: self
                .members
                .iter()
                .map(|m| {
                    (
                        m.id.clone(),
                        m.name.clone(),
                        now.volumes.get(&m.id).copied().unwrap_or(1.0),
                    )
                })
                .collect(),
        }
    }

    /// Sets the volume of [speaker], or of all of them with none.
    pub(crate) fn set_volume(&self, level: f64, speaker: Option<&str>) -> Result<(), String> {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let session = {
            let mut now = self.now();
            match speaker {
                Some(id) => {
                    now.volumes.insert(id.to_owned(), level);
                }
                None => now.master = Some(level),
            }
            now.session
        };
        match session {
            Some(session) => call(
                "volume",
                session,
                &json!({"receiver": speaker, "volume": level}),
            )
            .map(drop),
            None => Ok(()),
        }
    }

    fn steer(&self, op: &str, ask: &Value) -> Result<(), String> {
        let session = self.now().session.ok_or("not playing")?;
        call(op, session, ask).map(drop)
    }

    /// The speakers and what each is asked to start with; the keys of a
    /// PIN pairing go with it.
    fn receivers(&self) -> Result<Vec<Value>, String> {
        let now = self.now();
        let mut receivers = Vec::new();
        for member in &self.members {
            let airplay = member.device.airplay().ok_or("not AirPlay")?;
            let credentials = cast_airplay::credentials(airplay.id());
            if credentials.is_none() && airplay.needs_pin() {
                return Err(PIN_NEEDED.to_owned());
            }
            let mut receiver = json!({
                "id": member.id,
                "name": member.name,
                "address": airplay.address().to_string(),
                "volume": now.volumes.get(&member.id).copied().unwrap_or(1.0),
            });
            if let Some(keys) = credentials {
                receiver["credentials"] = json!(keys);
            }
            receivers.push(receiver);
        }
        Ok(receivers)
    }
}

impl Device for Speakers {
    fn load(&self, media: &Media) -> Result<(), String> {
        let skip = (media.start.max(0.0) * 1000.0) as u64;
        let session = self.now().session;
        if let Some(session) = session {
            // A new address for the same speakers, as after a seek.
            call("seek", session, &json!({"url": media.url, "skipMs": skip}))?;
            self.now().url = Some(media.url.clone());
            return Ok(());
        }
        let mut ask = json!({
            "receivers": self.receivers()?,
            "url": media.url,
            "skipMs": skip,
            "title": media.title,
            "artist": media.artist.clone().unwrap_or_default(),
            "master": self.now().master.unwrap_or(1.0),
        });
        let length = media.duration.map(|d| d - media.offset);
        if let Some(length) = length.filter(|l| *l > 0.0) {
            ask["durationMs"] = json!((length * 1000.0) as u64);
        }
        let answer = match call("start", 0, &ask) {
            Ok(answer) => answer,
            // With one speaker its own reason comes back: a PIN it wants, or
            // keys it no longer takes.
            Err(e)
                if self.members.len() == 1
                    && ["pair again", "needs a PIN", "wrong PIN"]
                        .iter()
                        .any(|m| e.contains(m)) =>
            {
                if let Some(airplay) = self.members[0].device.airplay() {
                    cast_airplay::keep(airplay.id(), None)?;
                }
                return Err(PIN_NEEDED.to_owned());
            }
            Err(e) => return Err(e),
        };
        let session = answer["session"].as_u64().ok_or("no session")?;
        let failed = answer["failed"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| {
                let id = f["id"].as_str().unwrap_or_default();
                let name = self
                    .members
                    .iter()
                    .find(|m| m.id == id)
                    .unwrap_or(&self.members[0])
                    .name
                    .clone();
                (name, f["error"].as_str().unwrap_or_default().to_owned())
            })
            .collect();
        let mut now = self.now();
        now.session = Some(session);
        now.url = Some(media.url.clone());
        now.failed = failed;
        Ok(())
    }

    fn play(&self) -> Result<(), String> {
        self.steer("resume", &json!({}))
    }

    fn pause(&self) -> Result<(), String> {
        self.steer("pause", &json!({}))
    }

    /// Plays the same address again from [position]; the app's cast streams
    /// seek by a new address instead (`Media::restart`).
    fn seek(&self, position: f64) -> Result<(), String> {
        let url = self.now().url.clone().ok_or("not playing")?;
        let skip = (position.max(0.0) * 1000.0) as u64;
        self.steer("seek", &json!({"url": url, "skipMs": skip}))
    }

    fn stop(&self) {
        self.close();
    }

    fn status(&self) -> Option<Status> {
        let session = self.now().session?;
        let position = |s: &Value| s.get("position").and_then(Value::as_f64).unwrap_or(0.0);
        match call("status", session, &json!({})) {
            Ok(s) => Some(Status {
                state: state_of(&s),
                position: position(&s),
                duration: 0.0,
            }),
            // Every speaker stopped, or the sound could not be read.
            Err(e) if e != NO_SESSION => Some(Status {
                state: State::Stopped,
                position: 0.0,
                duration: 0.0,
            }),
            Err(_) => None,
        }
    }

    /// Ends every speaker's session: nothing plays without the app sending.
    fn close(&self) {
        let session = self.now().session.take();
        if let Some(session) = session {
            let _ = call("stop", session, &json!({}));
        }
    }

    fn speakers(&self) -> Option<&Speakers> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::*;
    use crate::cast_mdns::Service;

    fn speaker(name: &str, mac: &str, features: &str) -> Arc<Found> {
        let service = Service {
            id: format!("{name}._airplay._tcp.local"),
            name: name.to_owned(),
            host: IpAddr::from([192, 168, 1, 40]),
            port: 7000,
            txt: [("features", features), ("deviceid", mac), ("sf", "0x4")]
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        Arc::new(crate::cast_airplay::found(&service).unwrap())
    }

    const AIRPLAY_2: &str = "0x200,0x40";

    #[test]
    fn speakers_play_together_under_one_name() {
        let kitchen = speaker("Kitchen", "AA:01", AIRPLAY_2);
        let den = speaker("Den", "AA:02", AIRPLAY_2);
        let group = Speakers::group(vec![kitchen.clone(), den.clone()]).unwrap();
        assert_eq!(group.id, "airplay-speakers:airplay:AA:01,airplay:AA:02");
        assert_eq!(group.name, "Kitchen, Den");
        assert!(group.audio_only);
        assert_eq!(group.protocol, Protocol::AirPlay);
        assert_eq!((group.host.as_str(), group.port), ("192.168.1.40", 7000));
        // A receiver that cannot be sent sound, or no one, is no group.
        let tv = speaker("TV", "AA:03", "0x1");
        assert!(Speakers::group(vec![kitchen.clone(), tv]).is_none());
        assert!(Speakers::group(Vec::new()).is_none());
        let many = vec![kitchen; MAX_SPEAKERS + 1];
        assert!(Speakers::group(many).is_none());
    }

    #[test]
    fn each_speaker_has_a_volume_and_all_have_one() {
        let group = Speakers::group(vec![
            speaker("Kitchen", "AA:01", AIRPLAY_2),
            speaker("Den", "AA:02", AIRPLAY_2),
        ])
        .unwrap();
        let speakers = group.device.speakers().unwrap();
        let before = speakers.volumes();
        assert_eq!(before.master, 1.0);
        assert!(before.speakers.iter().all(|(.., volume)| *volume == 1.0));
        // Without a session the levels are kept for the start.
        speakers.set_volume(0.25, Some("airplay:AA:02")).unwrap();
        speakers.set_volume(0.5, None).unwrap();
        speakers.set_volume(7.0, Some("airplay:AA:01")).unwrap();
        let after = speakers.volumes();
        assert_eq!(after.master, 0.5);
        assert_eq!(
            after.speakers,
            [
                ("airplay:AA:01".to_owned(), "Kitchen".to_owned(), 1.0),
                ("airplay:AA:02".to_owned(), "Den".to_owned(), 0.25),
            ]
        );
        // Nothing plays: no status, and steering is refused.
        assert!(group.device.status().is_none());
        assert_eq!(group.device.pause().unwrap_err(), "not playing");
        assert_eq!(group.device.seek(3.0).unwrap_err(), "not playing");
        assert!(speakers.take_failed().is_empty());
    }

    #[test]
    fn the_core_states_become_cast_states() {
        let state = |s: &str| state_of(&json!({"state": s}));
        assert_eq!(state("playing"), State::Playing);
        assert_eq!(state("paused"), State::Paused);
        assert_eq!(state("ended"), State::Stopped);
        assert_eq!(state("loading"), State::Loading);
        assert_eq!(state_of(&json!({})), State::Loading);
    }

    #[test]
    fn the_core_refuses_what_has_no_session() {
        assert_eq!(call("pause", 987_654, &json!({})).unwrap_err(), NO_SESSION);
        assert_eq!(call("resume", 987_654, &json!({})).unwrap_err(), NO_SESSION);
        assert_eq!(
            call("volume", 987_654, &json!({"volume": 0.5})).unwrap_err(),
            NO_SESSION
        );
        assert_eq!(call("status", 987_654, &json!({})).unwrap_err(), NO_SESSION);
        assert!(call("stop", 987_654, &json!({})).is_ok());
        assert_eq!(
            call("nonsense", 0, &json!({})).unwrap_err(),
            "unknown request"
        );
        assert!(call("start", 0, &json!({"receivers": []})).is_err());
    }
}
