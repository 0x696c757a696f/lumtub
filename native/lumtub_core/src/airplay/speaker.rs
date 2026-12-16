//! One AirPlay 2 receiver playing realtime audio: pairing (transient, or
//! pair-verify with the keys of an earlier PIN pairing), the encrypted RTSP
//! control channel, SETUP of the session (NTP timing) and of a realtime
//! stream (type 96, ALAC 44100/16/2, 352 frames a packet), RECORD, and
//! then volume, progress, metadata, FLUSH and TEARDOWN from a thread of its
//! own, so a slow receiver never holds up the others. Audio and sync
//! packets go out over UDP; the receiver's resend requests are answered
//! from the last [rtp::RING] packets.

use super::alac;
use super::bplist::{self, Value, dict};
use super::conn::{Conn, Response};
use super::pairing::{self, Credentials};
use super::player::open_events;
use super::rtp::{self, Header, Ring, StreamKey};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const USER_AGENT: &str = "AirPlay/550.10";
/// How often the receiver is told we are still here.
const FEEDBACK: Duration = Duration::from_secs(2);
/// Bytes of an audio packet: header, frame, tag and nonce.
const PACKET_BYTES: usize = 12 + alac::FRAME_BYTES + 16 + 8;

/// How the sender proves itself.
pub enum Auth {
    /// Transient pairing with the fixed PIN, for receivers that ask for no
    /// PIN.
    Transient,
    /// Pair-verify with the keys kept from pairing with the PIN the
    /// receiver showed.
    Paired(Credentials),
}

/// What all receivers of one group share.
pub struct Setup {
    /// Our NTP timing port.
    pub timing_port: u16,
    /// The same for every receiver of a group.
    pub group: String,
    /// Where the stream starts: sequence and RTP time of the first packet.
    pub seq: u16,
    pub rtp: u32,
}

/// What the RTSP thread is asked to do.
enum Command {
    Volume(f64),
    Flush {
        seq: u16,
        rtp: u32,
        done: Sender<()>,
    },
    Progress {
        start: u32,
        now: u32,
        end: u32,
    },
    Metadata {
        rtp: u32,
        title: String,
        artist: String,
    },
    Teardown(Sender<()>),
}

/// The encrypted RTSP channel and what every request carries.
struct Rtsp {
    conn: Conn,
    cseq: u32,
    uri: String,
    dacp: String,
    remote: u32,
}

impl Rtsp {
    fn request(
        &mut self,
        method: &str,
        uri: &str,
        extra: &[(&str, String)],
        content_type: Option<&str>,
        body: &[u8],
    ) -> Result<Response, String> {
        self.cseq += 1;
        let mut headers = vec![
            ("CSeq", self.cseq.to_string()),
            ("DACP-ID", self.dacp.clone()),
            ("Active-Remote", self.remote.to_string()),
            ("Client-Instance", self.dacp.clone()),
            ("User-Agent", USER_AGENT.to_string()),
        ];
        headers.extend(extra.iter().map(|(k, v)| (*k, v.clone())));
        if let Some(kind) = content_type {
            headers.push(("Content-Type", kind.to_string()));
        }
        let answer = self.conn.request(method, uri, "RTSP/1.0", &headers, body)?;
        if answer.code >= 400 {
            return Err(format!("the speaker answered {} to {method}", answer.code));
        }
        Ok(answer)
    }

    fn session(
        &mut self,
        method: &str,
        extra: &[(&str, String)],
        content_type: Option<&str>,
        body: &[u8],
    ) -> Result<Response, String> {
        let uri = self.uri.clone();
        self.request(method, &uri, extra, content_type, body)
    }

    fn parameter(&mut self, text: String) -> Result<Response, String> {
        self.session(
            "SET_PARAMETER",
            &[],
            Some("text/parameters"),
            text.as_bytes(),
        )
    }
}

/// AirPlay's volume in dB from a level of 0 to 1: -30 to 0, or -144 for
/// silence.
pub fn decibels(level: f64) -> f64 {
    if level.is_nan() || level <= 0.0 {
        return -144.0;
    }
    (level.min(1.0) - 1.0) * 30.0
}

/// One DMAP item: a four-letter code, the length and the bytes.
fn dmap(code: &[u8; 4], value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + value.len());
    out.extend_from_slice(code);
    out.extend_from_slice(&(value.len() as u32).to_be_bytes());
    out.extend_from_slice(value);
    out
}

/// The track's title and artist as a DMAP list item.
pub fn metadata(title: &str, artist: &str) -> Vec<u8> {
    let mut items = dmap(b"minm", title.as_bytes());
    items.extend(dmap(b"asar", artist.as_bytes()));
    items.extend(dmap(b"asal", b""));
    dmap(b"mlit", &items)
}

fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    let _ = getrandom::fill(&mut out);
    out
}

pub fn uuid() -> String {
    let h: String = random::<16>().iter().map(|x| format!("{x:02X}")).collect();
    format!(
        "{}-{}-4{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[13..16],
        &h[16..20],
        &h[20..32]
    )
}

/// A port from a SETUP answer.
fn port(value: Option<&Value>) -> Option<u16> {
    value
        .and_then(Value::number)
        .filter(|p| (1.0..=65_535.0).contains(p))
        .map(|p| p as u16)
}

/// The data and control ports a stream SETUP was answered with.
pub fn stream_ports(body: &[u8]) -> Option<(u16, u16)> {
    let answer = bplist::read(body)?;
    let stream = match answer.get("streams")? {
        Value::Array(streams) => streams.first()?,
        _ => return None,
    };
    Some((
        port(stream.get("dataPort"))?,
        port(stream.get("controlPort"))?,
    ))
}

/// A receiver taking part in a group.
pub struct Speaker {
    pub id: String,
    pub name: String,
    data: UdpSocket,
    data_to: SocketAddr,
    control: Arc<UdpSocket>,
    control_to: SocketAddr,
    key: StreamKey,
    ring: Arc<Mutex<Ring>>,
    commands: Sender<Command>,
    failed: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
}

impl Speaker {
    /// Pairs, sets up the session and stream, and starts recording at
    /// `setup.seq`/`setup.rtp` with the volume `level` (0 to 1). Blocks
    /// while the receiver answers.
    pub fn connect(
        id: String,
        name: String,
        address: SocketAddr,
        auth: &Auth,
        setup: &Setup,
        level: f64,
    ) -> Result<Speaker, String> {
        let mut conn =
            Conn::open(address).map_err(|e| format!("could not reach the speaker: {e}"))?;
        let shared = match auth {
            Auth::Transient => pairing::transient(&mut conn)?,
            Auth::Paired(c) => pairing::verify(&mut conn, c)?.to_vec(),
        };
        let (write, read) = pairing::control_keys(&shared);
        conn.encrypt(&write, &read);
        let local = match conn.local_ip().parse::<IpAddr>() {
            Ok(IpAddr::V6(ip)) => format!("[{ip}]"),
            Ok(ip) => ip.to_string(),
            Err(_) => "0.0.0.0".to_string(),
        };
        let session = u32::from_be_bytes(random::<4>());
        let mut rtsp = Rtsp {
            conn,
            cseq: 0,
            uri: format!("rtsp://{local}/{session}"),
            dacp: format!(
                "{:08X}{:08X}",
                u32::from_be_bytes(random::<4>()),
                u32::from_be_bytes(random::<4>())
            ),
            remote: u32::from_be_bytes(random::<4>()),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let plist = Some("application/x-apple-binary-plist");
        let answer = rtsp.session(
            "SETUP",
            &[],
            plist,
            &bplist::write(&dict(vec![
                ("deviceID", Value::String("AA:BB:CC:DD:EE:FF".into())),
                ("sessionUUID", Value::String(uuid())),
                ("timingPort", Value::Int(i64::from(setup.timing_port))),
                ("timingProtocol", Value::String("NTP".into())),
                ("isMultiSelectAirPlay", Value::Bool(true)),
                ("groupUUID", Value::String(setup.group.clone())),
                ("groupContainsGroupLeader", Value::Bool(false)),
                ("macAddress", Value::String("AA:BB:CC:DD:EE:FF".into())),
                ("model", Value::String("iPhone14,3".into())),
                ("name", Value::String("Lumtub".into())),
                ("osBuildVersion", Value::String("20F66".into())),
                ("osName", Value::String("iPhone OS".into())),
                ("osVersion", Value::String("16.5".into())),
                ("senderSupportsRelay", Value::Bool(false)),
                ("sourceVersion", Value::String("690.7.1".into())),
                ("statsCollectionEnabled", Value::Bool(false)),
            ])),
        )?;
        let events = bplist::read(&answer.body).and_then(|v| port(v.get("eventPort")));
        if let Some(events) = events {
            open_events(address, events, &shared, stop.clone())?;
        }
        let control =
            UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("no control port: {e}"))?;
        let control_port = control.local_addr().map_err(|e| e.to_string())?.port();
        let shk = random::<32>();
        let answer = rtsp.session(
            "SETUP",
            &[],
            plist,
            &bplist::write(&dict(vec![(
                "streams",
                Value::Array(vec![dict(vec![
                    ("audioFormat", Value::Int(0x40000)),
                    ("audioMode", Value::String("default".into())),
                    ("controlPort", Value::Int(i64::from(control_port))),
                    ("ct", Value::Int(2)),
                    ("isMedia", Value::Bool(true)),
                    ("latencyMax", Value::Int(88_200)),
                    ("latencyMin", Value::Int(11_025)),
                    ("shk", Value::Data(shk.to_vec())),
                    ("spf", Value::Int(alac::FRAMES as i64)),
                    ("sr", Value::Int(i64::from(alac::RATE))),
                    ("type", Value::Int(96)),
                    ("supportsDynamicStreamID", Value::Bool(false)),
                    (
                        "streamConnectionID",
                        Value::Int(i64::from(u32::from_be_bytes(random::<4>()))),
                    ),
                ])]),
            )])),
        )?;
        let (data_port, receiver_control) =
            stream_ports(&answer.body).ok_or("the speaker did not say where to send the audio")?;
        rtsp.session(
            "RECORD",
            &[
                ("Range", "npt=0-".into()),
                (
                    "RTP-Info",
                    format!("seq={};rtptime={}", setup.seq, setup.rtp),
                ),
                ("X-Apple-ProtocolVersion", "1".into()),
            ],
            None,
            &[],
        )?;
        rtsp.parameter(format!("volume: {:.6}\r\n", decibels(level)))?;
        let data = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("no data port: {e}"))?;
        let control = Arc::new(control);
        let ring = Arc::new(Mutex::new(Ring::default()));
        let failed = Arc::new(Mutex::new(None));
        let (commands, inbox) = channel();
        let (flag, fail) = (stop.clone(), failed.clone());
        std::thread::Builder::new()
            .name("lumtub-airplay-rtsp".into())
            .spawn(move || steer(rtsp, inbox, flag, fail))
            .map_err(|e| e.to_string())?;
        let (socket, packets, flag) = (control.clone(), ring.clone(), stop.clone());
        let receiver = address.ip();
        std::thread::Builder::new()
            .name("lumtub-airplay-resend".into())
            .spawn(move || resend(&socket, receiver, &packets, &flag))
            .map_err(|e| e.to_string())?;
        Ok(Speaker {
            id,
            name,
            data,
            data_to: SocketAddr::new(address.ip(), data_port),
            control,
            control_to: SocketAddr::new(address.ip(), receiver_control),
            key: StreamKey::new(&shk),
            ring,
            commands,
            failed,
            stop,
        })
    }

    /// Seals and sends one frame; `counter` is the group's packet count,
    /// which never repeats.
    pub fn send(&self, header: Header, counter: u64, frame: &[u8]) {
        let packet = rtp::audio_packet(&self.key, header, counter, frame);
        debug_assert!(packet.len() <= PACKET_BYTES);
        let _ = self.data.send_to(&packet, self.data_to);
        self.ring
            .lock()
            .expect("lock poisoned by a panic")
            .put(header.seq, packet);
    }

    pub fn sync(&self, packet: &[u8; 20]) {
        let _ = self.control.send_to(packet, self.control_to);
    }

    pub fn volume(&self, level: f64) {
        let _ = self.commands.send(Command::Volume(decibels(level)));
    }

    /// Asks the receiver to drop what it holds from `rtp` on; the answer
    /// comes on the returned channel.
    pub fn flush(&self, seq: u16, rtp: u32) -> Receiver<()> {
        self.ring.lock().expect("lock poisoned by a panic").clear();
        let (done, wait) = channel();
        let _ = self.commands.send(Command::Flush { seq, rtp, done });
        wait
    }

    pub fn progress(&self, start: u32, now: u32, end: u32) {
        let _ = self.commands.send(Command::Progress { start, now, end });
    }

    pub fn metadata(&self, rtp: u32, title: &str, artist: &str) {
        let _ = self.commands.send(Command::Metadata {
            rtp,
            title: title.to_string(),
            artist: artist.to_string(),
        });
    }

    /// Ends the session; the answer comes on the returned channel.
    pub fn teardown(&self) -> Receiver<()> {
        let (done, wait) = channel();
        let _ = self.commands.send(Command::Teardown(done));
        wait
    }

    /// Why the receiver stopped taking part, if it did.
    pub fn error(&self) -> Option<String> {
        self.failed
            .lock()
            .expect("lock poisoned by a panic")
            .clone()
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The RTSP thread: carries out commands and sends feedback every
/// [FEEDBACK]; ends after TEARDOWN, when `stop` is set or the receiver
/// fails, which `failed` then tells.
fn steer(
    mut rtsp: Rtsp,
    inbox: Receiver<Command>,
    stop: Arc<AtomicBool>,
    failed: Arc<Mutex<Option<String>>>,
) {
    let fail = |e: String| *failed.lock().expect("lock poisoned by a panic") = Some(e);
    loop {
        let command = match inbox.recv_timeout(FEEDBACK) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let done = match command {
            None => rtsp.request("POST", "/feedback", &[], None, &[]).map(drop),
            Some(Command::Volume(db)) => rtsp.parameter(format!("volume: {db:.6}\r\n")).map(drop),
            Some(Command::Progress { start, now, end }) => rtsp
                .parameter(format!("progress: {start}/{now}/{end}\r\n"))
                .map(drop),
            Some(Command::Metadata { rtp, title, artist }) => rtsp
                .session(
                    "SET_PARAMETER",
                    &[("RTP-Info", format!("rtptime={rtp}"))],
                    Some("application/x-dmap-tagged"),
                    &metadata(&title, &artist),
                )
                .map(drop),
            Some(Command::Flush { seq, rtp, done }) => {
                let answer = rtsp.session(
                    "FLUSH",
                    &[("RTP-Info", format!("seq={seq};rtptime={rtp}"))],
                    None,
                    &[],
                );
                let _ = done.send(());
                answer.map(drop)
            }
            Some(Command::Teardown(done)) => {
                let _ = rtsp.session("TEARDOWN", &[], None, &[]);
                rtsp.conn.shutdown();
                let _ = done.send(());
                break;
            }
        };
        if let Err(e) = done {
            fail(e);
            rtsp.conn.shutdown();
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
}

/// Answers resend requests on our control port from `ring`, only those
/// from the receiver itself, so no other host can have packets sent
/// anywhere.
fn resend(socket: &UdpSocket, receiver: IpAddr, ring: &Mutex<Ring>, stop: &AtomicBool) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    let mut packet = [0u8; 64];
    while !stop.load(Ordering::Relaxed) {
        let Ok((n, from)) = socket.recv_from(&mut packet) else {
            continue;
        };
        if from.ip() != receiver {
            continue;
        }
        let Some(ask) = rtp::read_resend(&packet[..n]) else {
            continue;
        };
        let held = ring.lock().expect("lock poisoned by a panic");
        for i in 0..ask.count {
            let seq = ask.first.wrapping_add(i);
            if let Some(original) = held.get(seq) {
                let _ = socket.send_to(&rtp::resend_reply(seq, original), from);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_in_decibels() {
        assert_eq!(decibels(1.0), 0.0);
        assert_eq!(decibels(0.5), -15.0);
        assert_eq!(decibels(0.0), -144.0);
        assert_eq!(decibels(f64::NAN), -144.0);
        assert_eq!(decibels(2.0), 0.0);
    }

    #[test]
    fn metadata_is_dmap() {
        let m = metadata("Song", "Band");
        assert_eq!(&m[..4], b"mlit");
        assert_eq!(
            u32::from_be_bytes(m[4..8].try_into().unwrap()) as usize,
            m.len() - 8
        );
        assert_eq!(&m[8..12], b"minm");
        assert_eq!(&m[16..20], b"Song");
        assert_eq!(&m[20..24], b"asar");
    }

    #[test]
    fn stream_ports_are_read() {
        let body = bplist::write(&dict(vec![(
            "streams",
            Value::Array(vec![dict(vec![
                ("type", Value::Int(96)),
                ("dataPort", Value::Int(6001)),
                ("controlPort", Value::Int(6002)),
            ])]),
        )]));
        assert_eq!(stream_ports(&body), Some((6001, 6002)));
        let bad = bplist::write(&dict(vec![(
            "streams",
            Value::Array(vec![dict(vec![
                ("dataPort", Value::Int(70_000)),
                ("controlPort", Value::Int(1)),
            ])]),
        )]));
        assert_eq!(stream_ports(&bad), None);
        assert_eq!(stream_ports(b"junk"), None);
    }
}
