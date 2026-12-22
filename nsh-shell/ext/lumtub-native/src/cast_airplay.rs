//! AirPlay casting (lib/cast/airplay.dart): Apple TVs and TVs with AirPlay
//! found by mDNS, paired with the PIN they show, and handed an address to
//! play, by `lumtub_cast::airplay` (SRP and ed25519 pairing, the encrypted
//! control connection). AirPlay 2 speakers without a picture (HomePod,
//! AirPort Express 2, speakers and receivers with AirPlay 2) are found too,
//! also as `_raop._tcp`, and marked audio only; the sound is sent to them
//! by `cast_speakers`. The keys kept from pairing are in
//! `airplay-pairings.bin` in the data folder, sealed as the Flutter app
//! seals them.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumtub_cast::airplay;
use serde_json::{Map, Value, json};

use crate::cast::{Device, Emit, Found, Media, Protocol, State, Status};
use crate::cast_mdns::{self, AIRPLAY_SERVICE, RAOP_SERVICE, Service};
use crate::translate_store::{data_file, read_sealed, write_sealed};

/// What loading says when the device wants its PIN first.
pub(crate) const PIN_NEEDED: &str = "PIN needed";

/// The keys kept from pairing with each receiver, by device id, read once.
static PAIRINGS: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

/// The credentials kept for device [id].
pub(crate) fn credentials(id: &str) -> Option<String> {
    let mut all = PAIRINGS.lock().expect("lock poisoned by a panic");
    let all = all.get_or_insert_with(|| {
        data_file("airplay-pairings.bin")
            .and_then(|file| read_sealed(&file))
            .unwrap_or_default()
    });
    all.get(id)?.as_str().map(str::to_owned)
}

/// Keeps [credentials] for device [id], or forgets its pairing.
pub(crate) fn keep(id: &str, credentials: Option<&str>) -> Result<(), String> {
    let mut all = PAIRINGS.lock().expect("lock poisoned by a panic");
    let all = all.get_or_insert_with(Map::new);
    match credentials {
        Some(text) => all.insert(id.to_owned(), json!(text)),
        None => all.remove(id),
    };
    let file = data_file("airplay-pairings.bin").ok_or("no data folder")?;
    let plain = serde_json::to_vec(all).map_err(|e| e.to_string())?;
    write_sealed(&file, &plain)
}

/// One request to the AirPlay sender, which blocks while the device
/// answers; a refusal is the error.
fn ask(request: &Value) -> Result<Value, String> {
    let answer = airplay::handle(&request.to_string());
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None => Ok(answer),
    }
}

/// The feature bits a receiver announces, written "0xLOW,0xHIGH".
fn features(text: Option<&String>) -> u64 {
    let Some(text) = text else {
        return 0;
    };
    let part = |s: &str| {
        let s = s.trim();
        let s = s.strip_prefix("0x").or(s.strip_prefix("0X")).unwrap_or(s);
        u64::from_str_radix(s, 16).unwrap_or(0)
    };
    let mut parts = text.split(',');
    part(parts.next().unwrap_or_default()) | parts.next().map_or(0, |high| part(high) << 32)
}

/// Whether feature bits [features] say lumtub_core can send the sound to
/// the receiver itself: audio (bit 9) or buffered audio (40), with AirPlay
/// 2 pairing and encryption (unified media control 38, HomeKit pairing 46,
/// CoreUtils pairing 48).
fn streams_audio(features: u64) -> bool {
    features & (1 << 9 | 1 << 40) != 0 && features & (1 << 38 | 1 << 46 | 1 << 48) != 0
}

/// The status flags of a receiver's TXT record, `0x`-prefixed hex.
fn status_flags(service: &Service) -> u64 {
    let flags = service
        .txt
        .get("sf")
        .or(service.txt.get("flags"))
        .map_or("0", String::as_str);
    u64::from_str_radix(
        flags
            .strip_prefix("0x")
            .or(flags.strip_prefix("0X"))
            .unwrap_or(flags),
        16,
    )
    .unwrap_or(0)
}

/// Whether [model] is a Mac (`Mac14,2`), which plays no video.
fn is_mac(model: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    model
        .strip_prefix("Mac")
        .and_then(|rest| rest.split_once(','))
        .is_some_and(|(a, b)| digits(a) && digits(b))
}

/// Whether [error] from loading means the device wants pairing.
fn wants_pairing(paired: bool, error: &str) -> bool {
    if paired {
        error.contains("pair again")
    } else {
        ["needs a PIN", "needs pairing", "refused"]
            .iter()
            .any(|m| error.contains(m))
    }
}

/// An Apple TV, or a TV with AirPlay, that plays the address it is given.
pub(crate) struct AirPlay {
    id: String,
    address: SocketAddr,
    /// AirPlay 2: unified media control or HomeKit pairing announced.
    v2: bool,
    /// The device asks for the PIN it shows.
    needs_pin: bool,
    /// lumtub_core can send the sound to it, alone or with others.
    streams_audio: bool,
    session: Mutex<Option<u64>>,
    ready: AtomicBool,
}

impl AirPlay {
    /// Whether lumtub_core can send the sound to the device.
    pub(crate) fn streams_audio(&self) -> bool {
        self.streams_audio
    }

    /// The device's id, which names its pairing.
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// Whether the device asks for a PIN to pair with.
    pub(crate) fn needs_pin(&self) -> bool {
        self.needs_pin
    }

    /// Where the device listens.
    pub(crate) fn address(&self) -> SocketAddr {
        self.address
    }

    /// Whether the device asks for a PIN that has not been paired with yet.
    pub(crate) fn needs_pairing(&self) -> bool {
        self.needs_pin && credentials(&self.id).is_none()
    }

    /// Asks the device to show a PIN; the pairing to finish with it.
    pub(crate) fn start_pairing(&self) -> Result<u64, String> {
        let answer = ask(&json!({"op": "pairStart", "address": self.address.to_string()}))?;
        answer["pairing"].as_u64().ok_or("no pairing".to_owned())
    }

    /// Pairs with the PIN the user read off the TV and keeps the keys.
    pub(crate) fn finish_pairing(&self, pairing: u64, pin: &str) -> Result<(), String> {
        let answer = ask(&json!({"op": "pairFinish", "pairing": pairing, "pin": pin}))?;
        let keys = answer["credentials"].as_str().ok_or("no credentials")?;
        keep(&self.id, Some(keys))
    }

    fn steer(&self, request: Value) -> Result<(), String> {
        let session = (*self.session.lock().expect("lock poisoned by a panic"))
            .ok_or("not playing".to_owned())?;
        let mut request = request;
        request["session"] = json!(session);
        ask(&request).map(drop)
    }

    /// What the device's answer [s] says of the playback.
    fn status_of(&self, s: &Value) -> Status {
        let seconds = |key: &str| s[key].as_f64().unwrap_or(0.0);
        let duration = seconds("duration");
        let ready = s["ready"].as_bool() == Some(true);
        // After the end the device reports nothing about the item any more.
        let ended = self.ready.fetch_or(ready, Ordering::SeqCst) && !ready && duration == 0.0;
        Status {
            state: if ended {
                State::Stopped
            } else if !ready {
                State::Loading
            } else if seconds("rate") > 0.0 {
                State::Playing
            } else {
                State::Paused
            },
            position: seconds("position"),
            duration,
        }
    }
}

impl Device for AirPlay {
    fn load(&self, media: &Media) -> Result<(), String> {
        let credentials = credentials(&self.id);
        if credentials.is_none() && self.needs_pin {
            return Err(PIN_NEEDED.to_owned());
        }
        let mut request = json!({
            "op": "play",
            "address": self.address.to_string(),
            "transient": credentials.is_none() && self.v2,
            "v2": self.v2,
            "url": media.url,
            "position": media.start,
        });
        if let Some(keys) = &credentials {
            request["credentials"] = json!(keys);
        }
        match ask(&request) {
            Ok(answer) => {
                *self.session.lock().expect("lock poisoned by a panic") =
                    Some(answer["session"].as_u64().ok_or("no session")?);
                self.ready.store(false, Ordering::SeqCst);
                Ok(())
            }
            Err(e) if wants_pairing(credentials.is_some(), &e) => {
                if credentials.is_some() {
                    keep(&self.id, None)?;
                }
                Err(PIN_NEEDED.to_owned())
            }
            Err(e) => Err(e),
        }
    }

    fn play(&self) -> Result<(), String> {
        self.steer(json!({"op": "rate", "value": 1.0}))
    }

    fn pause(&self) -> Result<(), String> {
        self.steer(json!({"op": "rate", "value": 0.0}))
    }

    fn seek(&self, position: f64) -> Result<(), String> {
        self.steer(json!({"op": "seek", "seconds": position}))
    }

    fn stop(&self) {
        self.close();
    }

    fn status(&self) -> Option<Status> {
        let session = (*self.session.lock().expect("lock poisoned by a panic"))?;
        let answer = ask(&json!({"op": "status", "session": session})).ok()?;
        Some(self.status_of(&answer))
    }

    /// Ends the session; the device stops once its connection is gone.
    fn close(&self) {
        let session = self
            .session
            .lock()
            .expect("lock poisoned by a panic")
            .take();
        if let Some(session) = session
            && let Err(e) = ask(&json!({"op": "stop", "session": session}))
        {
            crate::app_info!("Error while ending the cast: {e}");
        }
    }

    fn airplay(&self) -> Option<&AirPlay> {
        Some(self)
    }
}

fn receiver(service: &Service, id: String, name: String, features: u64, audio_only: bool) -> Found {
    let address = SocketAddr::new(service.host, service.port);
    Found {
        id: id.clone(),
        name,
        protocol: Protocol::AirPlay,
        apple: false,
        audio_only,
        host: service.host.to_string(),
        port: service.port,
        device: Arc::new(AirPlay {
            id,
            address,
            v2: features & (1 << 38 | 1 << 48) != 0,
            needs_pin: status_flags(service) & (0x8 | 0x200) != 0,
            streams_audio: streams_audio(features),
            session: Mutex::new(None),
            ready: AtomicBool::new(false),
        }),
    }
}

/// A receiver found by mDNS as `_airplay._tcp`: one that plays video, or a
/// speaker the core can send sound to; none for others.
pub(crate) fn found(service: &Service) -> Option<Found> {
    let txt = |key: &str| service.txt.get(key);
    let features = features(txt("features").or(txt("ft")));
    // Macs take sound, not addresses to play.
    let video = features & 1 != 0 && !is_mac(txt("model").map_or("", String::as_str));
    if !video && !streams_audio(features) {
        return None;
    }
    let id = format!("airplay:{}", txt("deviceid").unwrap_or(&service.id));
    Some(receiver(
        service,
        id,
        service.name.clone(),
        features,
        !video,
    ))
}

/// A speaker found as `_raop._tcp` (named `AABBCCDDEEFF@Name`) that the
/// core can send sound to; none for others, such as first-generation
/// AirPlay speakers.
fn found_raop(service: &Service) -> Option<Found> {
    let (mac, name) = service.name.split_once('@')?;
    if mac.len() != 12 || !mac.bytes().all(|b| b.is_ascii_hexdigit()) || name.is_empty() {
        return None;
    }
    let txt = |key: &str| service.txt.get(key);
    let features = features(txt("ft").or(txt("features")));
    if !streams_audio(features) {
        return None;
    }
    let mac = mac.to_ascii_uppercase();
    let id = format!(
        "airplay:{}",
        (0..12)
            .step_by(2)
            .map(|i| &mac[i..i + 2])
            .collect::<Vec<_>>()
            .join(":")
    );
    Some(receiver(service, id, name.to_owned(), features, true))
}

/// Searches the LAN for AirPlay receivers that play video and AirPlay 2
/// speakers until [closed] is set, handing each to [emit] once. A speaker
/// found only as `_raop._tcp` comes at the end, if no `_airplay._tcp`
/// answer named it.
pub(crate) fn discover(timeout: Duration, closed: &Arc<AtomicBool>, emit: &Emit) {
    let seen = Mutex::new(HashSet::new());
    let raop = Mutex::new(HashMap::new());
    std::thread::scope(|scope| {
        scope.spawn(|| {
            cast_mdns::search(AIRPLAY_SERVICE, timeout, closed, |service| {
                if let Some(device) = found(&service)
                    && seen
                        .lock()
                        .expect("lock poisoned by a panic")
                        .insert(device.id.clone())
                {
                    emit(device);
                }
            });
        });
        scope.spawn(|| {
            cast_mdns::search(RAOP_SERVICE, timeout, closed, |service| {
                if let Some(device) = found_raop(&service) {
                    raop.lock()
                        .expect("lock poisoned by a panic")
                        .insert(device.id.clone(), device);
                }
            });
        });
    });
    let seen = seen.into_inner().expect("lock poisoned by a panic");
    let mut rest: Vec<Found> = raop
        .into_inner()
        .expect("lock poisoned by a panic")
        .into_values()
        .filter(|device| !seen.contains(&device.id))
        .collect();
    rest.sort_by(|a, b| a.id.cmp(&b.id));
    for device in rest {
        if !closed.load(Ordering::Relaxed) {
            emit(device);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn service(txt: &[(&str, &str)]) -> Service {
        Service {
            id: "Living._airplay._tcp.local".into(),
            name: "Living Room".into(),
            host: IpAddr::from([192, 168, 1, 30]),
            port: 7000,
            txt: txt
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    fn airplay(device: &Found) -> &AirPlay {
        device.device.airplay().unwrap()
    }

    #[test]
    fn feature_bits_are_read_from_low_and_high_words() {
        assert_eq!(features(None), 0);
        assert_eq!(features(Some(&"0x5A7FFFF7,0x1E".into())), 0x1e_5a7f_fff7);
        assert_eq!(features(Some(&"0X1".into())), 1);
        assert_eq!(features(Some(&"zz".into())), 0);
    }

    #[test]
    fn only_receivers_that_play_video_are_listed() {
        assert!(found(&service(&[])).is_none());
        assert!(found(&service(&[("features", "0x2")])).is_none());
        let mac = service(&[("features", "0x1"), ("model", "Mac14,2")]);
        assert!(found(&mac).is_none());
        assert!(is_mac("Mac14,2") && !is_mac("MacBook") && !is_mac("AppleTV6,2"));
        let tv = found(&service(&[
            ("features", "0x1"),
            ("deviceid", "AA:BB"),
            ("model", "AppleTV6,2"),
        ]))
        .unwrap();
        assert_eq!(tv.id, "airplay:AA:BB");
        assert_eq!(tv.name, "Living Room");
        assert_eq!((tv.host.as_str(), tv.port), ("192.168.1.30", 7000));
        assert_eq!(tv.protocol, Protocol::AirPlay);
    }

    #[test]
    fn the_device_id_falls_back_to_the_service_and_flags_say_pin() {
        let tv = found(&service(&[("ft", "0x1"), ("sf", "0x200")])).unwrap();
        assert_eq!(tv.id, "airplay:Living._airplay._tcp.local");
        let device = airplay(&tv);
        assert!(device.needs_pin && !device.v2);
        let v2 = found(&service(&[("features", "0x1,0x40"), ("flags", "0x4")])).unwrap();
        assert!(airplay(&v2).v2 && !airplay(&v2).needs_pin);
    }

    #[test]
    fn speakers_that_take_sound_are_listed_as_audio_only() {
        // Audio (bit 9) with unified media control (38): a HomePod or an
        // AirPlay 2 speaker, with no video.
        let bits = |low: u64, high: u64| format!("{low:#x},{high:#x}");
        let speaker = found(&service(&[
            ("features", &bits(1 << 9, 1 << 6)),
            ("deviceid", "AA:BB"),
        ]))
        .unwrap();
        assert!(speaker.audio_only);
        assert!(airplay(&speaker).streams_audio());
        // Buffered audio (40) with HomeKit pairing (46) counts too.
        assert!(found(&service(&[("features", &bits(0, 1 << 8 | 1 << 14))])).is_some());
        // Audio alone, or AirPlay 2 pairing alone, is not enough.
        assert!(found(&service(&[("features", &bits(1 << 9, 0))])).is_none());
        assert!(found(&service(&[("features", &bits(0, 1 << 6))])).is_none());
        // A Mac plays no video but takes sound.
        let mac = found(&service(&[
            ("features", &bits(1 | 1 << 9, 1 << 6)),
            ("model", "Mac14,2"),
        ]))
        .unwrap();
        assert!(mac.audio_only);
        // A TV with both is a TV that can also take sound.
        let tv = found(&service(&[("features", &bits(1 | 1 << 9, 1 << 6))])).unwrap();
        assert!(!tv.audio_only && airplay(&tv).streams_audio());
        // A video receiver without sound streaming is not a speaker.
        let old = found(&service(&[("features", "0x1")])).unwrap();
        assert!(!old.audio_only && !airplay(&old).streams_audio());
    }

    #[test]
    fn a_raop_speaker_is_named_after_its_address() {
        let raop = |name: &str, ft: &str| {
            let mut s = service(&[("ft", ft)]);
            s.name = name.to_owned();
            found_raop(&s)
        };
        let speaker = raop("a0b1c2d3e4f5@Kitchen", "0x200,0x40").unwrap();
        assert_eq!(speaker.id, "airplay:A0:B1:C2:D3:E4:F5");
        assert_eq!(speaker.name, "Kitchen");
        assert!(speaker.audio_only);
        // The same speaker named by `_airplay._tcp` gets the same id.
        let named = found(&service(&[
            ("features", "0x200,0x40"),
            ("deviceid", "A0:B1:C2:D3:E4:F5"),
        ]))
        .unwrap();
        assert_eq!(named.id, speaker.id);
        // First-generation speakers without AirPlay 2, and odd names, are not.
        assert!(raop("a0b1c2d3e4f5@Kitchen", "0x200").is_none());
        assert!(raop("Kitchen", "0x200,0x40").is_none());
        assert!(raop("a0b1c2d3e4@Kitchen", "0x200,0x40").is_none());
        assert!(raop("zzzzzzzzzzzz@Kitchen", "0x200,0x40").is_none());
        assert!(raop("a0b1c2d3e4f5@", "0x200,0x40").is_none());
    }

    #[test]
    fn an_ipv6_receiver_is_addressed_in_brackets() {
        let mut v6 = service(&[("features", "0x1")]);
        v6.host = "fe80::1".parse().unwrap();
        let tv = found(&v6).unwrap();
        assert_eq!(airplay(&tv).address.to_string(), "[fe80::1]:7000");
    }

    #[test]
    fn some_errors_mean_the_device_wants_pairing() {
        assert!(wants_pairing(true, "stale keys: pair again"));
        assert!(!wants_pairing(true, "needs a PIN"));
        assert!(wants_pairing(false, "the device needs a PIN"));
        assert!(wants_pairing(false, "refused by the device"));
        assert!(!wants_pairing(false, "pair again"));
    }

    #[test]
    fn the_status_follows_what_the_device_reports() {
        let tv = found(&service(&[("features", "0x1")])).unwrap();
        let device = airplay(&tv);
        let state = |s: Value| device.status_of(&s).state;
        assert_eq!(state(json!({"ready": false})), State::Loading);
        assert_eq!(
            state(json!({"ready": true, "rate": 1.0, "duration": 90.0})),
            State::Playing
        );
        assert_eq!(
            state(json!({"ready": true, "rate": 0.0, "duration": 90.0})),
            State::Paused
        );
        let ended = device.status_of(&json!({"ready": false, "duration": 0.0}));
        assert_eq!(ended.state, State::Stopped);
        let moving = device.status_of(&json!({"ready": true, "rate": 1.0, "position": 4.5}));
        assert_eq!(moving.position, 4.5);
    }

    #[test]
    fn requests_before_a_session_are_refused() {
        let tv = found(&service(&[("features", "0x1")])).unwrap();
        let device = airplay(&tv);
        assert_eq!(device.pause().unwrap_err(), "not playing");
        assert!(device.status().is_none());
    }

    #[test]
    fn the_sender_refuses_what_it_cannot_read() {
        assert!(ask(&json!({"op": "nonsense"})).is_err());
        assert_eq!(
            ask(&json!({"op": "status", "session": 987_654})).unwrap_err(),
            "no such session"
        );
        let pair = ask(&json!({"op": "pairFinish", "pairing": 1, "pin": "1"}));
        assert_eq!(pair.unwrap_err(), "pairing ended; start again");
    }
}
