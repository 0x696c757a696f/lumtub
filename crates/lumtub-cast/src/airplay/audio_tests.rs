//! Speakers played against receivers faked in this process: transient
//! pairing, the encrypted RTSP exchange, the audio and sync packets, resend
//! requests, NTP timing, volume, pause, seek and teardown, and two
//! receivers kept in step; buffered streams over TCP with PTP timing, rate
//! anchors and buffered flushes, a group of both kinds starting together,
//! and the fall back to realtime audio when the PTP ports are taken.

use super::*;
use crate::airplay::bplist::{self, Value, dict};
use crate::airplay::conn::{message_end, parse_head};
use crate::airplay::crypto::{Framing, hkdf, read_tlv, tag, tlv};
use crate::airplay::{ptp, srp};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::sync_channel;

/// Group tests share the one group a time the core keeps.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().expect("lock poisoned by a panic")
}

/// Method, URI, headers and body.
type Request = (String, String, Vec<(String, String)>, Vec<u8>);

#[derive(Default)]
struct Log {
    /// Method, URI, headers and body of each request.
    requests: Vec<Request>,
    audio: Vec<(rtp::Header, Vec<i16>)>,
    /// Packets of a buffered stream, as they came over TCP.
    buffered: Vec<(buffered::Header, Vec<i16>)>,
    syncs: Vec<Vec<u8>>,
    resent: Vec<(rtp::Header, Vec<i16>)>,
    timing: Option<Vec<u8>>,
    /// Where the sender listens for resend requests.
    sender_control: Option<u16>,
}

impl Log {
    fn methods(&self) -> Vec<String> {
        self.requests.iter().map(|r| r.0.clone()).collect()
    }

    fn header(&self, method: &str, name: &str) -> Vec<String> {
        self.requests
            .iter()
            .filter(|r| r.0 == method)
            .filter_map(|r| {
                r.2.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.clone())
            })
            .collect()
    }

    fn plists(&self, method: &str) -> Vec<Value> {
        self.requests
            .iter()
            .filter(|r| r.0 == method)
            .map(|r| bplist::read(&r.3).expect("a plist"))
            .collect()
    }

    fn anchors(&self) -> Vec<buffered::Anchor> {
        self.requests
            .iter()
            .filter(|r| r.0 == "SETRATEANCHORTIME")
            .map(|r| buffered::read_anchor(&r.3).expect("an anchor"))
            .collect()
    }

    fn bodies(&self, method: &str) -> Vec<String> {
        self.requests
            .iter()
            .filter(|r| r.0 == method)
            .map(|r| String::from_utf8_lossy(&r.3).to_string())
            .collect()
    }
}

struct Fake {
    address: SocketAddr,
    log: Arc<Mutex<Log>>,
    control: Arc<UdpSocket>,
}

impl Fake {
    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.log.lock().unwrap()
    }

    /// Waits until `check` holds, 8 s at most.
    fn until(&self, what: &str, check: impl Fn(&Log) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(8);
        while !check(&self.log()) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn ask_resend(&self, first: u16, count: u16) {
        let port = self.log().sender_control.unwrap();
        self.control
            .send_to(&rtp::resend_request(first, count), ("127.0.0.1", port))
            .unwrap();
    }
}

/// Reads one plain or decrypted request from `buffer`, refilled from
/// `stream`.
fn next_request(
    stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
    framing: &mut Option<Framing>,
) -> Option<Request> {
    let mut chunk = [0u8; 8192];
    loop {
        if let Ok(Some((head, length))) = message_end(buffer)
            && buffer.len() >= head + length
        {
            let (first, headers) = parse_head(&buffer[..head - 4]);
            let body = buffer[head..head + length].to_vec();
            buffer.drain(..head + length);
            let mut parts = first.split(' ');
            let method = parts.next()?.to_string();
            let uri = parts.next()?.to_string();
            return Some((method, uri, headers, body));
        }
        let n = stream.read(&mut chunk).ok().filter(|&n| n > 0)?;
        match framing.as_mut() {
            Some(f) => buffer.extend(f.decrypt(&chunk[..n])?),
            None => buffer.extend_from_slice(&chunk[..n]),
        }
    }
}

/// A receiver that pairs transiently (or refuses to, asking for a PIN),
/// answers the RTSP requests of a realtime stream and keeps what reaches
/// it.
fn fake(refuse: bool) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let data = UdpSocket::bind("127.0.0.1:0").unwrap();
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    let control = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
    let (data_port, tcp_port, control_port) = (
        data.local_addr().unwrap().port(),
        tcp.local_addr().unwrap().port(),
        control.local_addr().unwrap().port(),
    );
    let log = Arc::new(Mutex::new(Log::default()));
    let key: Arc<Mutex<Option<rtp::StreamKey>>> = Arc::new(Mutex::new(None));
    {
        let (log, key) = (log.clone(), key.clone());
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = tcp.accept() else {
                return;
            };
            let mut held = Vec::new();
            let mut chunk = [0u8; 8192];
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    return;
                }
                held.extend_from_slice(&chunk[..n]);
                while let Some(end) = buffered::packet_end(&held).expect("a sane length") {
                    let packet: Vec<u8> = held.drain(..end).collect();
                    let k = key.lock().unwrap();
                    let (header, frame) = buffered::open(k.as_ref().unwrap(), &packet)
                        .expect("a buffered packet that opens");
                    let samples = alac::decode_verbatim(&frame).expect("a verbatim frame");
                    log.lock().unwrap().buffered.push((header, samples));
                }
            }
        });
    }
    {
        let (log, key) = (log.clone(), key.clone());
        std::thread::spawn(move || {
            let mut packet = [0u8; 2048];
            while let Ok(n) = data.recv(&mut packet) {
                let held = key.lock().unwrap();
                let (header, frame) = rtp::open_audio(held.as_ref().unwrap(), &packet[..n])
                    .expect("an audio packet that opens");
                let samples = alac::decode_verbatim(&frame).expect("a verbatim frame");
                log.lock().unwrap().audio.push((header, samples));
            }
        });
    }
    {
        let (log, key, socket) = (log.clone(), key.clone(), control.clone());
        std::thread::spawn(move || {
            let mut packet = [0u8; 2048];
            while let Ok(n) = socket.recv(&mut packet) {
                let got = &packet[..n];
                if got[1] == 0xd4 {
                    log.lock().unwrap().syncs.push(got.to_vec());
                } else if let Some(inner) = rtp::resent_packet(got) {
                    let held = key.lock().unwrap();
                    let (header, frame) = rtp::open_audio(held.as_ref().unwrap(), inner).unwrap();
                    let samples = alac::decode_verbatim(&frame).unwrap();
                    log.lock().unwrap().resent.push((header, samples));
                }
            }
        });
    }
    let thread_log = log.clone();
    std::thread::spawn(move || {
        let log = thread_log;
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut buffer = Vec::new();
        let mut framing: Option<Framing> = None;
        let mut srp_server = None;
        while let Some((method, uri, headers, body)) =
            next_request(&mut stream, &mut buffer, &mut framing)
        {
            log.lock().unwrap().requests.push((
                method.clone(),
                uri.clone(),
                headers.clone(),
                body.clone(),
            ));
            let cseq = headers
                .iter()
                .find(|(k, _)| k == "CSeq")
                .map(|(_, v)| v.clone());
            let mut keys = None;
            let (protocol, kind, reply) = match (method.as_str(), uri.as_str()) {
                ("POST", "/pair-pin-start") => ("HTTP/1.1", "", Vec::new()),
                ("POST", "/pair-setup") => {
                    let asked = read_tlv(&body);
                    let reply = match asked[&tag::SEQ_NO][0] {
                        1 => {
                            assert_eq!(asked[&tag::FLAGS], [0x10], "transient");
                            let server = srp::Server::new("3939", b"salty", &[0x33; 32]);
                            let reply = tlv(&[
                                (tag::SEQ_NO, &[2]),
                                (tag::SALT, b"salty"),
                                (tag::PUBLIC_KEY, &server.public()),
                            ]);
                            srp_server = Some(server);
                            reply
                        }
                        _ if refuse => tlv(&[(tag::SEQ_NO, &[4]), (tag::ERROR, &[2])]),
                        _ => {
                            let server = srp_server.as_ref().unwrap();
                            let (proof, key) = server
                                .check(&asked[&tag::PUBLIC_KEY], &asked[&tag::PROOF])
                                .expect("the transient PIN");
                            keys = Some(key);
                            tlv(&[(tag::SEQ_NO, &[4]), (tag::PROOF, &proof)])
                        }
                    };
                    ("HTTP/1.1", "application/octet-stream", reply)
                }
                ("SETUP", _) => {
                    let asked = bplist::read(&body).expect("a plist");
                    let reply = if let Some(Value::Array(streams)) = asked.get("streams") {
                        let shk = match streams[0].get("shk") {
                            Some(Value::Data(d)) => d.clone(),
                            other => panic!("no shk: {other:?}"),
                        };
                        *key.lock().unwrap() = Some(rtp::StreamKey::new(&shk.try_into().unwrap()));
                        log.lock().unwrap().sender_control = streams[0]
                            .get("controlPort")
                            .and_then(Value::number)
                            .map(|p| p as u16);
                        let kind = streams[0].get("type").and_then(Value::number);
                        let port = if kind == Some(103.0) {
                            tcp_port
                        } else {
                            data_port
                        };
                        dict(vec![(
                            "streams",
                            Value::Array(vec![dict(vec![
                                ("type", Value::Int(kind.unwrap_or(0.0) as i64)),
                                ("dataPort", Value::Int(i64::from(port))),
                                ("controlPort", Value::Int(i64::from(control_port))),
                            ])]),
                        )])
                    } else if asked.get("timingProtocol") == Some(&Value::String("PTP".into())) {
                        dict(vec![(
                            "timingPeerInfo",
                            dict(vec![
                                (
                                    "Addresses",
                                    Value::Array(vec![Value::String("127.0.0.1".into())]),
                                ),
                                ("ID", Value::String("127.0.0.1".into())),
                            ]),
                        )])
                    } else {
                        // Ask the sender's clock, as a receiver does.
                        let timing = asked.get("timingPort").and_then(Value::number).unwrap();
                        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
                        asker
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut request = [0u8; 32];
                        request[..2].copy_from_slice(&[0x80, 0xd2]);
                        request[24..32].copy_from_slice(&0x0102_0304_0506_0708u64.to_be_bytes());
                        asker
                            .send_to(&request, ("127.0.0.1", timing as u16))
                            .unwrap();
                        let mut reply = [0u8; 64];
                        if let Ok(n) = asker.recv(&mut reply) {
                            log.lock().unwrap().timing = Some(reply[..n].to_vec());
                        }
                        dict(vec![("timingPort", Value::Int(0))])
                    };
                    (
                        "RTSP/1.0",
                        "application/x-apple-binary-plist",
                        bplist::write(&reply),
                    )
                }
                _ => ("RTSP/1.0", "", Vec::new()),
            };
            let mut head = format!("{protocol} 200 OK\r\nContent-Length: {}\r\n", reply.len());
            if let Some(c) = cseq {
                head.push_str(&format!("CSeq: {c}\r\n"));
            }
            if !kind.is_empty() {
                head.push_str(&format!("Content-Type: {kind}\r\n"));
            }
            head.push_str("Audio-Latency: 11025\r\n\r\n");
            let mut bytes = head.into_bytes();
            bytes.extend_from_slice(&reply);
            if let Some(f) = framing.as_mut() {
                bytes = f.encrypt(&bytes);
            }
            if stream.write_all(&bytes).is_err() || method == "TEARDOWN" {
                break;
            }
            if let Some(shared) = keys {
                // The receiver writes with the key the sender reads with.
                framing = Some(Framing::new(
                    &hkdf("Control-Salt", "Control-Read-Encryption-Key", &shared),
                    &hkdf("Control-Salt", "Control-Write-Encryption-Key", &shared),
                ));
            }
        }
    });
    Fake {
        address,
        log,
        control,
    }
}

/// The sample of the source at `frame`, channel `channel`: each frame's
/// samples tell where in the source they come from.
fn sample(frame: u64, channel: u64) -> i16 {
    (frame * 2 + channel) as u16 as i16
}

fn packet_at(frame: u64) -> Vec<i16> {
    (0..alac::SAMPLES as u64)
        .map(|i| sample(frame + i / 2, i % 2))
        .collect()
}

/// A feed of `count` packets from source frame `from`, then the end.
fn feed(from: u64, count: u64) -> Feed {
    let (sender, packets) = sync_channel(16);
    std::thread::spawn(move || {
        for p in 0..count {
            if sender
                .send(Fed::Audio(packet_at(from + p * FRAMES)))
                .is_err()
            {
                return;
            }
        }
        let _ = sender.send(Fed::End);
    });
    Feed::from_channel(packets)
}

fn ask(fakes: &[&Fake]) -> StartAsk {
    StartAsk {
        receivers: fakes
            .iter()
            .enumerate()
            .map(|(i, f)| ReceiverAsk {
                id: format!("speaker{i}"),
                name: format!("Speaker {i}"),
                address: f.address.to_string(),
                credentials: None,
                volume: 1.0,
                features: None,
            })
            .collect(),
        url: String::new(),
        skip_ms: 0,
        title: "Song".into(),
        artist: "Band".into(),
        duration_ms: Some(10_000),
        master: 1.0,
    }
}

fn session_of(answer: &Json) -> u64 {
    answer["session"].as_u64().unwrap()
}

#[test]
fn two_speakers_play_in_step() {
    let _serial = serial();
    let (one, two) = (fake(false), fake(false));
    let answer = start_with(ask(&[&one, &two]), feed(0, 2000)).unwrap();
    assert_eq!(answer["failed"], json!([]));
    let session = session_of(&answer);
    assert_eq!(status(session)["state"], "loading");
    for f in [&one, &two] {
        f.until("40 packets", |l| l.audio.len() >= 40 && !l.syncs.is_empty());
    }

    // The exchange: transient pairing in the clear, then encrypted RTSP.
    let log = one.log();
    assert_eq!(
        log.methods()[..7],
        [
            "POST",
            "POST",
            "POST",
            "SETUP",
            "SETUP",
            "RECORD",
            "SET_PARAMETER"
        ]
    );
    assert_eq!(log.header("POST", "X-Apple-HKP"), ["4", "4", "4"]);
    let setups: Vec<Value> = log
        .requests
        .iter()
        .filter(|r| r.0 == "SETUP")
        .map(|r| bplist::read(&r.3).unwrap())
        .collect();
    assert_eq!(
        setups[0].get("timingProtocol"),
        Some(&Value::String("NTP".into()))
    );
    let Some(Value::Array(streams)) = setups[1].get("streams") else {
        panic!("no streams");
    };
    let stream = &streams[0];
    for (k, v) in [
        ("type", 96),
        ("ct", 2),
        ("audioFormat", 0x40000),
        ("spf", 352),
        ("sr", 44_100),
    ] {
        assert_eq!(stream.get(k), Some(&Value::Int(v)), "{k}");
    }
    assert!(matches!(stream.get("shk"), Some(Value::Data(d)) if d.len() == 32));
    assert_eq!(log.bodies("SET_PARAMETER")[0], "volume: 0.000000\r\n");
    let info = log.header("RECORD", "RTP-Info")[0].clone();

    // NTP timing: our send time comes back as the origin.
    let timing = log.timing.clone().expect("a timing reply");
    assert_eq!(timing[1], 0xd3);
    assert_eq!(timing[8..16], 0x0102_0304_0506_0708u64.to_be_bytes());

    // Audio: marked first, then one sequence number and 352 frames apart,
    // and exactly the source's samples.
    let first = log.audio[0].0;
    assert!(first.marker);
    assert_eq!(
        info,
        format!("seq={};rtptime={}", first.seq, first.timestamp)
    );
    for (i, (header, samples)) in log.audio.iter().take(40).enumerate() {
        assert_eq!(header.seq, first.seq.wrapping_add(i as u16));
        assert_eq!(
            header.timestamp,
            first.timestamp.wrapping_add(i as u32 * 352)
        );
        assert_eq!(header.marker, i == 0);
        assert_eq!(*samples, packet_at(i as u64 * FRAMES));
    }
    // The first sync packet: the first packet plays 2 s after it is sent.
    let sync = &log.syncs[0];
    assert_eq!(sync[0], 0x90);
    let playing = u32::from_be_bytes(sync[4..8].try_into().unwrap());
    let sending = u32::from_be_bytes(sync[16..20].try_into().unwrap());
    assert_eq!(sending.wrapping_sub(playing), LATENCY);
    assert_eq!(sending, first.timestamp);
    drop(log);

    // The other speaker got the same packets at the same times, and the
    // same clock in the same sync packets.
    {
        let (a, b) = (one.log(), two.log());
        assert_eq!(a.syncs[0], b.syncs[0]);
        for (x, y) in a.audio.iter().zip(&b.audio).take(40) {
            assert_eq!(x.0, y.0);
            assert_eq!(x.1, y.1);
        }
    }

    // A lost packet is sent again as it was.
    let third = one.log().audio[2].clone();
    one.ask_resend(third.0.seq, 2);
    one.until("resent packets", |l| l.resent.len() >= 2);
    assert_eq!(one.log().resent[0], third);

    // Volume per speaker, then for all.
    assert!(steer(
        session,
        Control::Volume(Some("speaker0".into()), 0.5)
    ));
    one.until("a volume", |l| l.bodies("SET_PARAMETER").len() >= 4);
    assert!(steer(session, Control::Volume(None, 0.5)));
    one.until("the master volume", |l| {
        l.bodies("SET_PARAMETER")
            .contains(&"volume: -22.500000\r\n".to_string())
    });
    two.until("the master volume", |l| {
        l.bodies("SET_PARAMETER")
            .contains(&"volume: -15.000000\r\n".to_string())
    });
    // Metadata and progress went with the start.
    assert!(
        one.log()
            .bodies("SET_PARAMETER")
            .iter()
            .any(|b| b.starts_with("progress: "))
    );
    assert!(
        one.log()
            .header("SET_PARAMETER", "Content-Type")
            .contains(&"application/x-dmap-tagged".to_string())
    );

    // Pausing before anything was heard flushes, and resuming plays the
    // source again from its start, marked anew.
    assert!(steer(session, Control::Pause));
    one.until("a flush", |l| l.methods().contains(&"FLUSH".to_string()));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(status(session)["state"], "paused");
    let before = one.log().audio.len();
    let flushed = one.log().header("FLUSH", "RTP-Info")[0].clone();
    assert!(steer(session, Control::Resume));
    one.until("audio after resuming", |l| l.audio.len() >= before + 5);
    {
        let log = one.log();
        let (header, samples) = &log.audio[before];
        assert!(header.marker);
        assert_eq!(
            flushed,
            format!("seq={};rtptime={}", header.seq, header.timestamp)
        );
        assert_eq!(*samples, packet_at(0));
        assert_eq!(log.syncs.iter().filter(|s| s[0] == 0x90).count(), 2);
    }

    // Seeking flushes and plays the new feed.
    assert!(steer(session, Control::Seek(feed(441_000, 100), 441_000)));
    one.until("a second flush", |l| {
        l.methods().iter().filter(|m| *m == "FLUSH").count() == 2
    });
    one.until("the new place", |l| {
        l.audio.iter().any(|(_, s)| *s == packet_at(441_000))
    });
    let at = status(session)["position"].as_f64().unwrap();
    assert!((9.9..10.1).contains(&at), "{at}");

    stop(session);
    one.until("a teardown", |l| {
        l.methods().contains(&"TEARDOWN".to_string())
    });
    two.until("a teardown", |l| {
        l.methods().contains(&"TEARDOWN".to_string())
    });
    assert_eq!(status(session)["error"], "no such session");
}

#[test]
fn a_speaker_that_refuses_is_left_out() {
    let _serial = serial();
    let (good, bad) = (fake(false), fake(true));
    let answer = start_with(ask(&[&good, &bad]), feed(0, 500)).unwrap();
    assert_eq!(answer["failed"][0]["id"], "speaker1");
    assert_eq!(answer["failed"][0]["error"], "wrong PIN");
    good.until("audio", |l| !l.audio.is_empty());
    stop(session_of(&answer));

    let alone = fake(true);
    let error = start_with(ask(&[&alone]), feed(0, 10)).unwrap_err();
    assert_eq!(error, "wrong PIN");
}

#[test]
fn a_short_sound_ends() {
    let _serial = serial();
    let one = fake(false);
    let session = session_of(&start_with(ask(&[&one]), feed(0, 40)).unwrap());
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let s = status(session);
        if s["state"] == "ended" {
            // 40 packets of 352 frames.
            let at = s["position"].as_f64().unwrap();
            assert!((at - 40.0 * 352.0 / 44_100.0).abs() < 0.01, "{at}");
            break;
        }
        assert!(Instant::now() < deadline, "{s}");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(one.log().audio.len(), 40);
    stop(session);
}

#[test]
fn asks_are_checked() {
    let _serial = serial();
    let mut none = ask(&[]);
    assert_eq!(
        start_with(none, feed(0, 1)).unwrap_err(),
        "no speaker chosen"
    );
    none = ask(&[]);
    none.receivers.push(ReceiverAsk {
        id: "x".into(),
        name: String::new(),
        address: "nowhere".into(),
        credentials: None,
        volume: 1.0,
        features: None,
    });
    assert!(
        start_with(none, feed(0, 1))
            .unwrap_err()
            .contains("not an address")
    );
    assert!(start(r#"{"receivers":[],"url":"https://x/y"}"#).is_err());
    assert!(!steer(987_654, Control::Pause));
    assert_eq!(frames_of_ms(1000), 44_100);
}

/// The whole way through the extern functions: AAC served over HTTP (as
/// the cast server serves it), decoded, and heard by a speaker. Needs
/// ffmpeg to make the AAC; skipped without it.
#[test]
fn plays_aac_from_an_address() {
    let _serial = serial();
    let dir = std::env::temp_dir().join(format!("lumtub-airplay-http-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.m4a");
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("sine=frequency=500:duration=3:sample_rate=48000")
        .args(["-ac", "2", "-c:a", "aac", "-movflags"])
        .arg("+frag_keyframe+empty_moov+default_base_moof")
        .arg(&file)
        .status();
    let Ok(made) = made else {
        return;
    };
    assert!(made.success());
    let data = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/token.m4a", server.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = server.accept().unwrap();
        let mut head = [0u8; 1024];
        let n = client.read(&mut head).unwrap();
        assert!(head[..n].starts_with(b"GET /token.m4a HTTP/1.1\r\n"));
        client
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nConnection: close\r\n\r\n")
            .unwrap();
        client.write_all(&data).unwrap();
    });
    let one = fake(false);
    let ask = json!({
        "receivers": [{ "id": "a", "name": "A", "address": one.address.to_string() }],
        "url": url,
        "skipMs": 100,
    });
    let text = ask.to_string();
    // SAFETY: The pointer and length are those of `text`, which outlives the call.
    let answer = unsafe { lumtub_airplay_audio_start(text.as_ptr(), text.len()) };
    // SAFETY: The core made this string and it is read once, then freed.
    let answer = unsafe { std::ffi::CString::from_raw(answer) };
    let answer: Json = serde_json::from_str(answer.to_str().unwrap()).unwrap();
    let session = session_of(&answer);
    one.until("loud audio", |l| {
        l.audio
            .iter()
            .any(|(_, s)| s.iter().any(|v| v.unsigned_abs() > 2000))
    });
    assert!(lumtub_airplay_audio_pause(session));
    one.until("a flush", |l| l.methods().contains(&"FLUSH".to_string()));
    lumtub_airplay_audio_stop(session);
    one.until("a teardown", |l| {
        l.methods().contains(&"TEARDOWN".to_string())
    });
}

/// Feature bits of a HomePod: realtime and buffered audio, PTP, and
/// AirPlay 2 pairing.
const HOMEPOD: i64 = 1 << 9 | 1 << 38 | 1 << 40 | 1 << 41 | 1 << 46 | 1 << 48;

/// A PTP receiver on loopback that keeps what the master sends it.
struct PtpPeer {
    ports: ptp::Ports,
    got: Arc<Mutex<Vec<ptp::Message>>>,
}

impl PtpPeer {
    fn new() -> PtpPeer {
        let got = Arc::new(Mutex::new(Vec::new()));
        let mut ports = [0u16; 2];
        for (i, port) in ports.iter_mut().enumerate() {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            *port = socket.local_addr().unwrap().port();
            let got = got.clone();
            std::thread::spawn(move || {
                let mut packet = [0u8; 256];
                while let Ok(n) = socket.recv(&mut packet) {
                    let m = ptp::read(&packet[..n]).expect("a PTP message");
                    assert_eq!(i == 0, m.kind == ptp::Kind::Sync, "on its port");
                    got.lock().unwrap().push(m);
                }
            });
        }
        PtpPeer {
            ports: ptp::Ports {
                local_event: 0,
                local_general: 0,
                peer_event: ports[0],
                peer_general: ports[1],
            },
            got,
        }
    }

    fn kinds(&self) -> Vec<ptp::Kind> {
        self.got.lock().unwrap().iter().map(|m| m.kind).collect()
    }
}

fn ask_with(fakes: &[&Fake], features: &[Option<i64>]) -> StartAsk {
    let mut a = ask(fakes);
    for (r, f) in a.receivers.iter_mut().zip(features) {
        r.features = *f;
    }
    a
}

fn nanos_now() -> u64 {
    ptp::time_at(Instant::now()).as_nanos() as u64
}

#[test]
fn a_buffered_speaker_plays_over_tcp_with_ptp() {
    let _serial = serial();
    let one = fake(false);
    let peer = PtpPeer::new();
    let asked_at = nanos_now();
    let answer = start_on(
        ask_with(&[&one], &[Some(HOMEPOD)]),
        feed(0, 2000),
        peer.ports,
    )
    .unwrap();
    assert_eq!(answer["ptpError"], Json::Null);
    let session = session_of(&answer);
    one.until("40 buffered packets and an anchor", |l| {
        l.buffered.len() >= 40 && !l.anchors().is_empty()
    });
    let clock = ptp::clock_identity();

    let log = one.log();
    assert_eq!(
        log.methods()[..8],
        [
            "POST",
            "POST",
            "POST",
            "SETUP",
            "SETPEERS",
            "SETUP",
            "RECORD",
            "SET_PARAMETER"
        ]
    );
    // PTP timing with us as the timing peer, and no NTP port.
    let setups = log.plists("SETUP");
    assert_eq!(
        setups[0].get("timingProtocol"),
        Some(&Value::String("PTP".into()))
    );
    assert_eq!(setups[0].get("timingPort"), None);
    let info = setups[0].get("timingPeerInfo").unwrap();
    assert_eq!(info.get("ClockID"), Some(&Value::Int(clock as i64)));
    assert_eq!(
        info.get("Addresses"),
        Some(&Value::Array(vec![Value::String("127.0.0.1".into())]))
    );
    // The group's buffered receivers and us, as plain addresses.
    assert_eq!(
        log.plists("SETPEERS")[0],
        Value::Array(vec![
            Value::String("127.0.0.1".into()),
            Value::String("127.0.0.1".into())
        ])
    );
    assert_eq!(
        log.header("SETPEERS", "Content-Type"),
        ["/peer-list-changed"]
    );
    let Some(Value::Array(streams)) = setups[1].get("streams") else {
        panic!("no streams");
    };
    for (k, v) in [
        ("type", 103),
        ("ct", 2),
        ("audioFormat", 0x40000),
        ("spf", 352),
    ] {
        assert_eq!(streams[0].get(k), Some(&Value::Int(v)), "{k}");
    }

    // The audio: sequence numbers one apart, 352 frames apart, the ALAC
    // format code, and exactly the source's samples.
    let (first, _) = log.buffered[0];
    for (i, (header, samples)) in log.buffered.iter().take(40).enumerate() {
        assert_eq!(header.seq, (first.seq + i as u32) & buffered::SEQ_MASK);
        assert_eq!(
            header.timestamp,
            first.timestamp.wrapping_add(i as u32 * 352)
        );
        assert_eq!(header.format, buffered::FORMAT_ALAC_44100_16_2);
        assert_eq!(*samples, packet_at(i as u64 * FRAMES));
    }
    // The anchor: the first packet plays two seconds after it was sent,
    // on our clock.
    let anchor = log.anchors()[0];
    assert!(anchor.playing);
    assert_eq!(anchor.clock, clock);
    let (at, rtp) = anchor.time.unwrap();
    assert_eq!(rtp, first.timestamp);
    let ahead = at as i64 - asked_at as i64;
    assert!((2_000_000_000..3_000_000_000).contains(&ahead), "{ahead}");
    drop(log);
    let status = status(session);
    assert_eq!(status["receivers"][0]["stream"], "buffered");
    assert_eq!(status["receivers"][0]["timing"], "PTP");

    // The master keeps the receiver in time.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !(peer.kinds().contains(&ptp::Kind::Announce)
        && peer.kinds().contains(&ptp::Kind::FollowUp))
    {
        assert!(Instant::now() < deadline, "{:?}", peer.kinds());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        peer.got
            .lock()
            .unwrap()
            .iter()
            .all(|m| m.source.clock == clock)
    );

    // Pausing: rate 0, then everything sent is flushed.
    assert!(steer(session, Control::Pause));
    one.until("a buffered flush", |l| {
        l.methods().contains(&"FLUSHBUFFERED".to_string())
    });
    std::thread::sleep(Duration::from_millis(200));
    {
        let log = one.log();
        let anchors = log.anchors();
        assert!(!anchors[1].playing);
        assert_eq!(anchors[1].time, None);
        let (seq, ts) = buffered::read_flush(
            &log.requests
                .iter()
                .find(|r| r.0 == "FLUSHBUFFERED")
                .unwrap()
                .3,
        )
        .unwrap();
        let (last, _) = *log.buffered.last().unwrap();
        assert_eq!((seq, ts), (last.seq, last.timestamp));
    }
    let before = one.log().buffered.len();
    // Resuming anchors anew at the next packet, which plays the source
    // from where it was not heard yet.
    assert!(steer(session, Control::Resume));
    one.until("audio after resuming", |l| {
        l.buffered.len() >= before + 5 && l.anchors().len() >= 3
    });
    {
        let log = one.log();
        let (header, samples) = &log.buffered[before];
        assert_eq!(
            header.seq,
            (log.buffered[before - 1].0.seq + 1) & buffered::SEQ_MASK
        );
        let anchor = log.anchors()[2];
        assert!(anchor.playing);
        assert_eq!(anchor.time.unwrap().1, header.timestamp);
        assert_eq!(*samples, packet_at(0));
    }

    // Seeking flushes again; stopping tears down.
    assert!(steer(session, Control::Seek(feed(441_000, 100), 441_000)));
    one.until("a second buffered flush", |l| {
        l.methods().iter().filter(|m| *m == "FLUSHBUFFERED").count() == 2
    });
    one.until("the new place", |l| {
        l.buffered.iter().any(|(_, s)| *s == packet_at(441_000))
    });
    stop(session);
    one.until("a teardown", |l| {
        l.methods().contains(&"TEARDOWN".to_string())
    });
}

/// A realtime and a buffered speaker in one group: the same packets, and
/// the first sync packet and the rate anchor name the same instant for the
/// same RTP time.
#[test]
fn a_mixed_group_starts_together() {
    let _serial = serial();
    let (realtime, buffered_one) = (fake(false), fake(false));
    let peer = PtpPeer::new();
    let answer = start_on(
        ask_with(&[&realtime, &buffered_one], &[None, Some(HOMEPOD)]),
        feed(0, 2000),
        peer.ports,
    )
    .unwrap();
    let session = session_of(&answer);
    realtime.until("audio and a sync", |l| {
        l.audio.len() >= 20 && !l.syncs.is_empty()
    });
    buffered_one.until("audio and an anchor", |l| {
        l.buffered.len() >= 20 && !l.anchors().is_empty()
    });
    let receivers = status(session)["receivers"].clone();
    assert_eq!(receivers[0]["stream"], "realtime");
    assert_eq!(receivers[0]["timing"], "NTP");
    assert_eq!(receivers[1]["stream"], "buffered");
    assert_eq!(
        realtime.log().plists("SETUP")[0].get("timingProtocol"),
        Some(&Value::String("NTP".into()))
    );
    // Only the buffered speaker is a PTP peer.
    assert_eq!(
        buffered_one.log().plists("SETPEERS")[0],
        Value::Array(vec![
            Value::String("127.0.0.1".into()),
            Value::String("127.0.0.1".into())
        ])
    );

    let (r, b) = (realtime.log(), buffered_one.log());
    for ((x, xs), (y, ys)) in r.audio.iter().zip(&b.buffered).take(20) {
        assert_eq!(x.timestamp, y.timestamp);
        assert_eq!(xs, ys);
    }
    let sync = &r.syncs[0];
    let playing = u32::from_be_bytes(sync[4..8].try_into().unwrap());
    let ntp = u64::from_be_bytes(sync[8..16].try_into().unwrap());
    let (at, rtp) = b.anchors()[0].time.unwrap();
    // When RTP time `rtp` plays by the sync packet, in nanoseconds since
    // 1970, and by the anchor.
    let ntp_nanos =
        ((ntp >> 32) - 0x83aa_7e80) * 1_000_000_000 + (((ntp & 0xffff_ffff) * 1_000_000_000) >> 32);
    let by_sync =
        ntp_nanos as i64 + (i64::from(rtp.wrapping_sub(playing)) * 1_000_000_000) / 44_100;
    assert!(
        (by_sync - at as i64).abs() < 2_000_000,
        "{} ms apart",
        (by_sync - at as i64) / 1_000_000
    );
    drop((r, b));
    stop(session);
}

/// When the PTP ports are taken, a speaker that wants buffered audio gets
/// realtime audio with NTP timing, and the answer says why.
#[test]
fn a_taken_ptp_port_falls_back_to_realtime() {
    let _serial = serial();
    let one = fake(false);
    let taken = UdpSocket::bind("0.0.0.0:0").unwrap();
    let mut ports = PtpPeer::new().ports;
    ports.local_event = taken.local_addr().unwrap().port();
    let answer = start_on(ask_with(&[&one], &[Some(HOMEPOD)]), feed(0, 500), ports).unwrap();
    assert!(
        answer["ptpError"]
            .as_str()
            .unwrap()
            .contains("buffered speakers get realtime audio")
    );
    let session = session_of(&answer);
    one.until("realtime audio", |l| l.audio.len() >= 5);
    let log = one.log();
    assert_eq!(
        log.plists("SETUP")[0].get("timingProtocol"),
        Some(&Value::String("NTP".into()))
    );
    assert!(!log.methods().contains(&"SETPEERS".to_string()));
    let Some(Value::Array(streams)) = log.plists("SETUP")[1].get("streams").cloned() else {
        panic!("no streams");
    };
    assert_eq!(streams[0].get("type"), Some(&Value::Int(96)));
    assert!(log.buffered.is_empty());
    drop(log);
    assert_eq!(status(session)["receivers"][0]["stream"], "realtime");
    stop(session);
}
