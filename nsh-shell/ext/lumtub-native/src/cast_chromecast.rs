//! Google Cast (CASTV2) sender (lib/cast/chromecast.dart): a TLS connection
//! to port 8009 carrying length-prefixed protobuf CastMessages whose
//! payloads are JSON, driven through the Default Media Receiver. Messages
//! are read by `lumtub_cast::cast_lan`; only the five CastMessage fields in
//! use are encoded here.
//!
//! One connection serves one request at a time: a call writes its message
//! and reads until its answer comes, answering the device's pings on the
//! way, so nothing waits on a thread of its own.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lumtub_cast::cast_lan::{CastMessage, cast_frames};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use serde_json::{Value, json};

use crate::cast::{Device, Media, State, Status};

const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";
/// The Default Media Receiver, which plays any address it is given.
const DEFAULT_MEDIA_RECEIVER: &str = "CC1AD845";
const SENDER: &str = "sender-0";
const PING_EVERY: Duration = Duration::from_secs(5);

/// Appends [value] as a protobuf varint.
fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value > 0x7f {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn string_field(out: &mut Vec<u8>, field: u64, value: &str) {
    varint(out, (field << 3) | 2);
    varint(out, value.len() as u64);
    out.extend_from_slice(value.as_bytes());
}

/// The protobuf encoding of a message with the 4-byte big-endian length
/// the socket carries: protocol_version CASTV2_1_0, source_id,
/// destination_id, namespace, payload_type STRING and payload_utf8.
fn frame(destination: &str, namespace: &str, payload: &str) -> Vec<u8> {
    let mut body = Vec::new();
    varint(&mut body, 1 << 3);
    varint(&mut body, 0);
    string_field(&mut body, 2, SENDER);
    string_field(&mut body, 3, destination);
    string_field(&mut body, 4, namespace);
    varint(&mut body, 5 << 3);
    varint(&mut body, 0);
    string_field(&mut body, 6, payload);
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out
}

/// The receiver app named [app] in a RECEIVER_STATUS payload: its
/// transport id and session id.
fn receiver_app(json: &Value, app: &str) -> Option<(String, String)> {
    json.pointer("/status/applications")?
        .as_array()?
        .iter()
        .find_map(|entry| {
            let text = |key: &str| entry.get(key)?.as_str();
            (text("appId")? == app).then(|| {
                Some((
                    text("transportId")?.to_owned(),
                    text("sessionId")?.to_owned(),
                ))
            })?
        })
}

/// The first entry of a MEDIA_STATUS payload: its media session id and
/// what it reports; none when it lists none.
fn media_status(json: &Value) -> Option<(i64, Status)> {
    let entry = json.get("status")?.as_array()?.first()?.as_object()?;
    let state = match entry.get("playerState").and_then(Value::as_str) {
        Some("PLAYING") => State::Playing,
        Some("PAUSED") => State::Paused,
        Some("BUFFERING") => State::Loading,
        _ => State::Stopped,
    };
    let seconds = |value: Option<&Value>| {
        value
            .and_then(Value::as_f64)
            .map_or(0.0, |s| (s * 1000.0).round() / 1000.0)
    };
    Some((
        entry
            .get("mediaSessionId")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        Status {
            state,
            position: seconds(entry.get("currentTime")),
            duration: seconds(entry.get("media").and_then(|m| m.get("duration"))),
        },
    ))
}

/// Whether a Cast device's TXT record says it plays sound only. `ca` holds
/// capability bits: 1 is video out, 4 is audio out. A device that does not
/// show video is a speaker; so is a speaker group (`md=Google Cast Group`),
/// whose `ca` may be missing. A record naming neither is taken to show video.
pub(crate) fn audio_only(txt: &BTreeMap<String, String>) -> bool {
    match txt.get("ca").and_then(|ca| ca.trim().parse::<u64>().ok()) {
        Some(ca) => ca & 1 == 0 && ca & 4 != 0,
        None => txt
            .get("md")
            .is_some_and(|md| md.eq_ignore_ascii_case("google cast group")),
    }
}

/// The `metadata` of a LOAD request: a music track (type 3) for sound only,
/// else a generic movie (type 0) with the title.
fn metadata(media: &Media) -> Value {
    if !media.audio_only {
        return json!({"metadataType": 0, "title": media.title});
    }
    let mut music = json!({"metadataType": 3, "title": media.title});
    if let Some(artist) = media.artist.as_deref().filter(|a| !a.is_empty()) {
        music["artist"] = json!(artist);
    }
    if let Some(image) = &media.image {
        music["images"] = json!([{"url": image}]);
    }
    music
}

/// The LOAD request for [media], with its subtitles as a text track.
fn load_request(media: &Media) -> Value {
    let mut load = json!({
        "type": "LOAD",
        "autoplay": true,
        "currentTime": media.start,
        "media": {
            "contentId": media.url,
            "contentType": media.mime,
            "streamType": "BUFFERED",
            "metadata": metadata(media),
        },
    });
    if let Some(subtitles) = &media.subtitles {
        let mut track = json!({
            "trackId": 1,
            "type": "TEXT",
            "subtype": "SUBTITLES",
            "trackContentId": subtitles.vtt,
            "trackContentType": "text/vtt",
            "name": media.title,
        });
        if let Some(language) = &subtitles.language {
            track["language"] = json!(language);
        }
        load["media"]["tracks"] = json!([track]);
        load["activeTrackIds"] = json!([1]);
    }
    load
}

/// Accepts the certificate a Chromecast presents, which is self-signed and
/// chains to no public root; the handshake's signatures are still checked.
#[derive(Debug)]
struct SelfSigned(WebPkiSupportedAlgorithms);

// security-lint: allow tls-bypass (a Chromecast's certificate is self-signed)
impl ServerCertVerifier for SelfSigned {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_schemes()
    }
}

fn tls() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let algorithms = provider.signature_verification_algorithms;
            let config =
                ClientConfig::builder_with_provider(CryptoProvider::clone(&provider).into())
                    .with_safe_default_protocol_versions()
                    .map_err(|e| e.to_string())?
                    // security-lint: allow tls-bypass (a Chromecast's certificate is self-signed and chains to no public root)
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(SelfSigned(algorithms)))
                    .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
}

/// A Chromecast, driven through the Default Media Receiver.
pub(crate) struct Chromecast {
    address: IpAddr,
    port: u16,
    connection: Mutex<Option<Connection>>,
}

struct Connection {
    socket: StreamOwned<ClientConnection, TcpStream>,
    /// Bytes read and not yet a whole message.
    pending: Vec<u8>,
    request: u32,
    pinged: Instant,
    transport: Option<String>,
    session: Option<String>,
    media_session: Option<i64>,
    duration: f64,
}

impl Chromecast {
    pub(crate) fn new(address: IpAddr, port: u16) -> Chromecast {
        Chromecast {
            address,
            port,
            connection: Mutex::new(None),
        }
    }

    /// Runs [work] on the connection; one that failed is dropped, so the
    /// next call finds it gone.
    fn with<T>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = self.connection.lock().expect("lock poisoned by a panic");
        let connection = guard.as_mut().ok_or("connection lost")?;
        if connection.pinged.elapsed() >= PING_EVERY {
            connection.pinged = Instant::now();
            connection.send("receiver-0", HEARTBEAT, &json!({"type": "PING"}))?;
        }
        let result = work(connection);
        if matches!(&result, Err(e) if e == "connection lost") {
            *guard = None;
        }
        result
    }

    fn connect(&self) -> Result<(), String> {
        let mut guard = self.connection.lock().expect("lock poisoned by a panic");
        if guard.is_some() {
            return Ok(());
        }
        let address = SocketAddr::new(self.address, self.port);
        let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(6))
            .map_err(|e| e.to_string())?;
        let _ = tcp.set_nodelay(true);
        tcp.set_write_timeout(Some(Duration::from_secs(6)))
            .map_err(|e| e.to_string())?;
        // A device that takes the connection and then stays silent must not
        // hold the handshake; each read after it sets its own limit.
        tcp.set_read_timeout(Some(Duration::from_secs(6)))
            .map_err(|e| e.to_string())?;
        let session = ClientConnection::new(tls()?, ServerName::IpAddress(self.address.into()))
            .map_err(|e| e.to_string())?;
        let mut connection = Connection {
            socket: StreamOwned::new(session, tcp),
            pending: Vec::new(),
            request: 0,
            pinged: Instant::now(),
            transport: None,
            session: None,
            media_session: None,
            duration: 0.0,
        };
        connection.send("receiver-0", CONNECTION, &json!({"type": "CONNECT"}))?;
        *guard = Some(connection);
        Ok(())
    }

    fn control(&self, kind: &str, extra: Value) -> Result<(), String> {
        self.with(|c| {
            let (Some(transport), Some(session)) = (c.transport.clone(), c.media_session) else {
                return Err("nothing is playing".to_owned());
            };
            let mut payload = json!({"type": kind, "mediaSessionId": session});
            if let (Some(into), Value::Object(more)) = (payload.as_object_mut(), extra) {
                into.extend(more);
            }
            let reply = c.request(&transport, MEDIA, payload, Duration::from_secs(10))?;
            match reply.get("type").and_then(Value::as_str) {
                Some(t @ ("INVALID_REQUEST" | "INVALID_PLAYER_STATE")) => Err(reply
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or(t)
                    .to_owned()),
                _ => Ok(()),
            }
        })
    }
}

impl Connection {
    fn send(&mut self, destination: &str, namespace: &str, payload: &Value) -> Result<(), String> {
        self.socket
            .write_all(&frame(destination, namespace, &payload.to_string()))
            .and_then(|()| self.socket.flush())
            .map_err(|_| "connection lost".to_owned())
    }

    /// Reads for up to [wait], answers pings, and gives the JSON payloads
    /// of the messages that came.
    fn read(&mut self, wait: Duration) -> Result<Vec<Value>, String> {
        self.socket
            .sock
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
            .map_err(|e| e.to_string())?;
        let mut chunk = [0u8; 16 * 1024];
        match self.socket.read(&mut chunk) {
            Ok(0) => return Err("connection lost".to_owned()),
            Ok(n) => self.pending.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return Err("connection lost".to_owned()),
        }
        let (messages, used): (Vec<CastMessage>, usize) =
            cast_frames(&self.pending).map_err(|_| "connection lost".to_owned())?;
        self.pending.drain(..used);
        let mut payloads = Vec::new();
        for message in messages {
            let Ok(json) = serde_json::from_str::<Value>(&message.payload) else {
                continue;
            };
            if !json.is_object() {
                continue;
            }
            match json.get("type").and_then(Value::as_str) {
                Some("PING") => self.send(&message.source, HEARTBEAT, &json!({"type": "PONG"}))?,
                Some("MEDIA_STATUS") => {
                    if let Some((session, _)) = media_status(&json).filter(|(s, _)| *s != 0) {
                        self.media_session = Some(session);
                    }
                }
                _ => {}
            }
            payloads.push(json);
        }
        Ok(payloads)
    }

    /// Sends [payload] with a request id and reads until the answer to it.
    fn request(
        &mut self,
        destination: &str,
        namespace: &str,
        mut payload: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        self.request += 1;
        let id = self.request;
        payload["requestId"] = json!(id);
        self.send(destination, namespace, &payload)?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("timed out".to_owned());
            }
            for reply in self.read(left)? {
                if reply.get("requestId").and_then(Value::as_u64) == Some(u64::from(id)) {
                    return Ok(reply);
                }
            }
        }
    }

    /// Starts the Default Media Receiver and gives its transport and
    /// session ids.
    fn launch(&mut self) -> Result<(String, String), String> {
        self.request += 1;
        let launch =
            json!({"type": "LAUNCH", "appId": DEFAULT_MEDIA_RECEIVER, "requestId": self.request});
        self.send("receiver-0", RECEIVER, &launch)?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("timed out".to_owned());
            }
            for reply in self.read(left)? {
                match reply.get("type").and_then(Value::as_str) {
                    Some("RECEIVER_STATUS") => {
                        if let Some(app) = receiver_app(&reply, DEFAULT_MEDIA_RECEIVER) {
                            return Ok(app);
                        }
                    }
                    Some("LAUNCH_ERROR") => {
                        return Err(reply
                            .get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("launch failed")
                            .to_owned());
                    }
                    _ => {}
                }
            }
        }
    }
}

impl Device for Chromecast {
    fn load(&self, media: &Media) -> Result<(), String> {
        let loaded = self.connect().and_then(|()| {
            self.with(|c| {
                let (transport, session) = c.launch()?;
                c.transport = Some(transport.clone());
                c.session = Some(session);
                c.send(&transport, CONNECTION, &json!({"type": "CONNECT"}))?;
                let reply = c.request(
                    &transport,
                    MEDIA,
                    load_request(media),
                    Duration::from_secs(20),
                )?;
                let kind = reply.get("type").and_then(Value::as_str).unwrap_or("");
                if kind != "MEDIA_STATUS" {
                    return Err(match reply.get("reason").and_then(Value::as_str) {
                        Some(reason) => format!("{kind}: {reason}"),
                        None => kind.to_owned(),
                    });
                }
                if let Some((session, status)) = media_status(&reply) {
                    c.media_session = Some(session);
                    c.duration = status.duration;
                }
                Ok(())
            })
        });
        if loaded.is_err() {
            self.close();
        }
        loaded
    }

    fn play(&self) -> Result<(), String> {
        self.control("PLAY", Value::Null)
    }

    fn pause(&self) -> Result<(), String> {
        self.control("PAUSE", Value::Null)
    }

    fn seek(&self, position: f64) -> Result<(), String> {
        self.control("SEEK", json!({"currentTime": position}))
    }

    fn stop(&self) {
        let stopped = self.with(|c| match c.session.clone() {
            Some(session) => c
                .request(
                    "receiver-0",
                    RECEIVER,
                    json!({"type": "STOP", "sessionId": session}),
                    Duration::from_secs(3),
                )
                .map(drop),
            None => Ok(()),
        });
        if let Err(e) = stopped {
            crate::app_warn!("Chromecast stop failed: {e}");
        }
        self.close();
    }

    fn status(&self) -> Option<Status> {
        self.with(|c| {
            let transport = c.transport.clone().ok_or("no transport")?;
            let reply = c.request(
                &transport,
                MEDIA,
                json!({"type": "GET_STATUS"}),
                Duration::from_secs(4),
            )?;
            let Some((session, status)) = media_status(&reply) else {
                return Ok(Status {
                    state: State::Stopped,
                    position: 0.0,
                    duration: 0.0,
                });
            };
            c.media_session = Some(session);
            if status.duration > 0.0 {
                c.duration = status.duration;
            }
            Ok(Status {
                duration: c.duration,
                ..status
            })
        })
        .ok()
    }

    fn close(&self) {
        *self.connection.lock().expect("lock poisoned by a panic") = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast_subtitles::Subtitles;

    #[test]
    fn a_message_is_framed_as_castv2_protobuf() {
        let bytes = frame("receiver-0", CONNECTION, r#"{"type":"CONNECT"}"#);
        let length = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
        assert_eq!(length, bytes.len() - 4);
        // protocol_version = CASTV2_1_0, then source_id "sender-0".
        assert_eq!(&bytes[4..6], &[0x08, 0x00]);
        assert_eq!(&bytes[6..16], b"\x12\x08sender-0");
        assert!(bytes.windows(12).any(|w| w == b"\x1a\x0areceiver-0"));
        // payload_type STRING (field 5 = 0) comes before the payload (field 6).
        assert!(bytes.windows(2).any(|w| w == [0x28, 0x00]));
        let (messages, used) = cast_frames(&bytes).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(
            (
                messages[0].source.as_str(),
                messages[0].destination.as_str(),
                messages[0].namespace.as_str(),
                messages[0].payload.as_str()
            ),
            (
                "sender-0",
                "receiver-0",
                CONNECTION,
                r#"{"type":"CONNECT"}"#
            )
        );
    }

    #[test]
    fn a_long_payload_has_a_multi_byte_length() {
        let payload = "x".repeat(300);
        let bytes = frame("d", MEDIA, &payload);
        let (messages, used) = cast_frames(&bytes).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(messages[0].payload, payload);
    }

    #[test]
    fn the_receiver_app_is_found_by_its_id() {
        let status = json!({"type": "RECEIVER_STATUS", "status": {"applications": [
            {"appId": "OTHER", "transportId": "t0", "sessionId": "s0"},
            {"appId": DEFAULT_MEDIA_RECEIVER, "transportId": "t1", "sessionId": "s1"},
        ]}});
        assert_eq!(
            receiver_app(&status, DEFAULT_MEDIA_RECEIVER),
            Some(("t1".to_owned(), "s1".to_owned()))
        );
        assert_eq!(receiver_app(&status, "NONE"), None);
        assert_eq!(
            receiver_app(&json!({"status": {}}), DEFAULT_MEDIA_RECEIVER),
            None
        );
        assert_eq!(
            receiver_app(
                &json!({"status": {"applications": [{"appId": DEFAULT_MEDIA_RECEIVER}]}}),
                DEFAULT_MEDIA_RECEIVER
            ),
            None
        );
    }

    #[test]
    fn a_media_status_gives_state_position_and_length() {
        let status = json!({"type": "MEDIA_STATUS", "status": [
            {"mediaSessionId": 7, "playerState": "PLAYING", "currentTime": 12.3456, "media": {"duration": 600.5}}
        ]});
        let (session, read) = media_status(&status).unwrap();
        assert_eq!(session, 7);
        assert_eq!(read.state, State::Playing);
        assert_eq!((read.position, read.duration), (12.346, 600.5));
        for (name, state) in [
            ("PAUSED", State::Paused),
            ("BUFFERING", State::Loading),
            ("IDLE", State::Stopped),
        ] {
            let entry = json!({"status": [{"playerState": name}]});
            assert_eq!(media_status(&entry).unwrap().1.state, state);
        }
        assert!(media_status(&json!({"status": []})).is_none());
        assert!(media_status(&json!({"type": "PONG"})).is_none());
    }

    #[test]
    fn the_load_request_names_the_stream() {
        let media = Media {
            url: "http://192.168.1.2:5000/a.mp4".into(),
            title: "A video".into(),
            mime: "video/mp4".into(),
            start: 30.5,
            offset: 0.0,
            duration: None,
            restart: None,
            subtitles: None,
            audio_only: false,
            artist: None,
            image: None,
        };
        let load = load_request(&media);
        assert_eq!(load["type"], "LOAD");
        assert_eq!(load["autoplay"], true);
        assert_eq!(load["currentTime"], 30.5);
        assert_eq!(load["media"]["contentId"], "http://192.168.1.2:5000/a.mp4");
        assert_eq!(load["media"]["contentType"], "video/mp4");
        assert_eq!(load["media"]["streamType"], "BUFFERED");
        assert_eq!(load["media"]["metadata"]["title"], "A video");
        assert!(load["media"]["tracks"].is_null() && load["activeTrackIds"].is_null());
    }

    #[test]
    fn subtitles_are_a_text_track_shown_from_the_start() {
        let media = Media {
            url: "http://192.168.1.2:5000/a.mp4".into(),
            title: "A video".into(),
            mime: "video/mp4".into(),
            start: 0.0,
            offset: 0.0,
            duration: None,
            restart: None,
            subtitles: Some(Subtitles {
                vtt: "http://192.168.1.2:6000/t/sub1.vtt".into(),
                srt: "http://192.168.1.2:6000/t/sub1.srt".into(),
                language: Some("en".into()),
            }),
            audio_only: false,
            artist: None,
            image: None,
        };
        let load = load_request(&media);
        let track = &load["media"]["tracks"][0];
        assert_eq!(track["trackId"], 1);
        assert_eq!(track["type"], "TEXT");
        assert_eq!(track["subtype"], "SUBTITLES");
        assert_eq!(
            track["trackContentId"],
            "http://192.168.1.2:6000/t/sub1.vtt"
        );
        assert_eq!(track["trackContentType"], "text/vtt");
        assert_eq!(track["name"], "A video");
        assert_eq!(track["language"], "en");
        assert_eq!(load["activeTrackIds"], json!([1]));
    }

    #[test]
    fn sound_alone_is_a_music_track() {
        let media = Media {
            url: "http://192.168.1.2:5000/a.m4a".into(),
            title: "A song".into(),
            mime: "audio/mp4".into(),
            start: 0.0,
            offset: 12.0,
            duration: None,
            restart: None,
            subtitles: None,
            audio_only: true,
            artist: Some("A channel".into()),
            image: Some("https://i.ytimg.com/vi/x/hq.jpg".into()),
        };
        let load = load_request(&media);
        assert_eq!(load["media"]["contentType"], "audio/mp4");
        let music = &load["media"]["metadata"];
        assert_eq!(music["metadataType"], 3);
        assert_eq!(music["title"], "A song");
        assert_eq!(music["artist"], "A channel");
        assert_eq!(music["images"][0]["url"], "https://i.ytimg.com/vi/x/hq.jpg");
        let bare = Media {
            artist: Some(String::new()),
            image: None,
            ..media
        };
        let music = load_request(&bare)["media"]["metadata"].clone();
        assert!(music["artist"].is_null() && music["images"].is_null());
    }

    #[test]
    fn a_cast_device_without_video_out_is_a_speaker() {
        let txt = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        // Video and audio out: a TV, or a Chromecast.
        assert!(!audio_only(&txt(&[("ca", "5")])));
        assert!(!audio_only(&txt(&[("ca", "199"), ("md", "Chromecast")])));
        // Audio out alone: a speaker or a display-less receiver.
        assert!(audio_only(&txt(&[("ca", "4")])));
        assert!(audio_only(&txt(&[("ca", "196")])));
        // A group names itself, whatever `ca` is not there.
        assert!(audio_only(&txt(&[("md", "Google Cast Group")])));
        assert!(audio_only(&txt(&[("md", "google cast group")])));
        // Neither bit, or nothing: taken to show video.
        assert!(!audio_only(&txt(&[("ca", "0")])));
        assert!(!audio_only(&txt(&[("ca", "x"), ("md", "Chromecast")])));
        assert!(!audio_only(&txt(&[])));
    }

    #[test]
    fn the_tls_configuration_builds() {
        assert!(tls().is_ok());
    }
}
