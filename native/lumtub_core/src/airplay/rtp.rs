//! The UDP side of AirPlay 2 realtime audio: the clock both ends agree on
//! (NTP time, which receivers learn by asking our timing port), the audio
//! packets sealed with ChaCha20-Poly1305 under the stream key `shk`, the
//! sync packets that tie RTP time to NTP time, and the answers to resend
//! requests.

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The payload type of realtime audio (RTP 96).
pub const PAYLOAD_AUDIO: u8 = 0x60;
const PAYLOAD_SYNC: u8 = 0x54;
const PAYLOAD_RESEND_REQUEST: u8 = 0x55;
const PAYLOAD_RESEND_REPLY: u8 = 0x56;
const HEADER: usize = 12;
const TAG: usize = 16;
/// The nonce's last 8 bytes, sent after the tag.
const NONCE_TAIL: usize = 8;
/// Seconds from 1900 (NTP) to 1970 (Unix).
const NTP_UNIX: u64 = 0x83aa_7e80;

/// NTP time (seconds and a 32-bit fraction) of a duration since 1900.
fn ntp_of(since_1900: Duration) -> u64 {
    let fraction = (u64::from(since_1900.subsec_nanos()) << 32) / 1_000_000_000;
    since_1900.as_secs() << 32 | fraction
}

/// When this clock began: a monotonic instant and the wall time then. All
/// later times are counted from it, so a change of the computer's clock
/// does not move the audio.
fn anchor() -> &'static (Instant, Duration) {
    static ANCHOR: OnceLock<(Instant, Duration)> = OnceLock::new();
    ANCHOR.get_or_init(|| {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        (Instant::now(), unix + Duration::from_secs(NTP_UNIX))
    })
}

/// The time of an instant since 1900 on this clock.
fn since_1900(at: Instant) -> Duration {
    let (start, wall) = *anchor();
    match at.checked_duration_since(start) {
        Some(after) => wall + after,
        None => wall.saturating_sub(start - at),
    }
}

/// The time of an instant since 1970 on the same clock as [ntp_at], which
/// PTP uses: speakers timed either way hear a packet at the same instant.
pub fn unix_at(at: Instant) -> Duration {
    since_1900(at).saturating_sub(Duration::from_secs(NTP_UNIX))
}

/// The NTP time of an instant, as 32.32 fixed point.
pub fn ntp_at(at: Instant) -> u64 {
    ntp_of(since_1900(at))
}

pub fn ntp_now() -> u64 {
    ntp_at(Instant::now())
}

/// The reply to an NTP timing request (type 0x52, 32 bytes or more): the
/// asker's send time back as origin, then when it came and now.
pub fn timing_reply(request: &[u8], received: u64, now: u64) -> Option<[u8; 32]> {
    if request.len() < 32 {
        return None;
    }
    let mut reply = [0u8; 32];
    reply[0] = request[0];
    reply[1] = 0xd3;
    reply[2..4].copy_from_slice(&7u16.to_be_bytes());
    reply[8..16].copy_from_slice(&request[24..32]);
    reply[16..24].copy_from_slice(&received.to_be_bytes());
    reply[24..32].copy_from_slice(&now.to_be_bytes());
    Some(reply)
}

/// Answers the timing requests that reach `socket` until `stop` is set.
pub fn answer_timing(socket: UdpSocket, stop: Arc<AtomicBool>) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    let mut packet = [0u8; 128];
    while !stop.load(Ordering::Relaxed) {
        let Ok((n, from)) = socket.recv_from(&mut packet) else {
            continue;
        };
        let received = ntp_now();
        if let Some(reply) = timing_reply(&packet[..n], received, ntp_now()) {
            let _ = socket.send_to(&reply, from);
        }
    }
}

/// The fixed part of an audio packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Set on the first packet after a start or a flush.
    pub marker: bool,
    pub seq: u16,
    pub timestamp: u32,
    pub ssrc: u32,
}

impl Header {
    fn bytes(&self) -> [u8; HEADER] {
        let mut out = [0u8; HEADER];
        out[0] = 0x80;
        out[1] = PAYLOAD_AUDIO | if self.marker { 0x80 } else { 0 };
        out[2..4].copy_from_slice(&self.seq.to_be_bytes());
        out[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
        out[8..12].copy_from_slice(&self.ssrc.to_be_bytes());
        out
    }
}

/// The key audio is sealed with, which the sender chose and gave the
/// receiver in SETUP as `shk`.
pub struct StreamKey(LessSafeKey);

impl StreamKey {
    pub fn new(bytes: &[u8; 32]) -> StreamKey {
        StreamKey(LessSafeKey::new(
            UnboundKey::new(&CHACHA20_POLY1305, bytes).expect("a 32-byte key"),
        ))
    }
}

fn nonce(tail: [u8; NONCE_TAIL]) -> Nonce {
    let mut bytes = [0u8; 12];
    bytes[4..].copy_from_slice(&tail);
    Nonce::assume_unique_for_key(bytes)
}

/// An audio packet: the RTP header, then `payload` sealed with the
/// timestamp and SSRC (header bytes 4 to 12) as associated data, the tag,
/// and the nonce's last 8 bytes. `counter` makes the nonce and must not
/// repeat under one key.
pub fn audio_packet(key: &StreamKey, header: Header, counter: u64, payload: &[u8]) -> Vec<u8> {
    seal(key, &header.bytes(), counter, payload)
}

/// A 12-byte header, then `payload` sealed with header bytes 4 to 12 as
/// associated data, the tag and the nonce's last 8 bytes: the layout of
/// realtime and buffered audio alike.
pub fn seal(key: &StreamKey, head: &[u8; HEADER], counter: u64, payload: &[u8]) -> Vec<u8> {
    let tail = counter.to_le_bytes();
    let mut sealed = payload.to_vec();
    sealed.reserve(TAG + NONCE_TAIL);
    key.0
        .seal_in_place_append_tag(nonce(tail), Aad::from(&head[4..12]), &mut sealed)
        .expect("sealed");
    let mut out = Vec::with_capacity(HEADER + sealed.len() + NONCE_TAIL);
    out.extend_from_slice(head);
    out.extend_from_slice(&sealed);
    out.extend_from_slice(&tail);
    out
}

/// Opens an audio packet as a receiver does; None when it is not one or
/// does not open with `key`.
pub fn open_audio(key: &StreamKey, packet: &[u8]) -> Option<(Header, Vec<u8>)> {
    if packet.len() < HEADER + TAG + NONCE_TAIL || packet[0] != 0x80 {
        return None;
    }
    if packet[1] & 0x7f != PAYLOAD_AUDIO {
        return None;
    }
    let header = Header {
        marker: packet[1] & 0x80 != 0,
        seq: u16::from_be_bytes([packet[2], packet[3]]),
        timestamp: u32::from_be_bytes(packet[4..8].try_into().ok()?),
        ssrc: u32::from_be_bytes(packet[8..12].try_into().ok()?),
    };
    Some((header, open(key, packet)?))
}

/// The payload of a packet sealed by [seal]; None when it is too short or
/// does not open with `key`.
pub fn open(key: &StreamKey, packet: &[u8]) -> Option<Vec<u8>> {
    if packet.len() < HEADER + TAG + NONCE_TAIL {
        return None;
    }
    let split = packet.len() - NONCE_TAIL;
    let tail: [u8; NONCE_TAIL] = packet[split..].try_into().ok()?;
    let mut sealed = packet[HEADER..split].to_vec();
    let length = key
        .0
        .open_in_place(nonce(tail), Aad::from(&packet[4..12]), &mut sealed)
        .ok()?
        .len();
    sealed.truncate(length);
    Some(sealed)
}

/// A sync packet: at NTP time `ntp` the receiver plays RTP time `playing`;
/// `sending` is the RTP time being sent now, so their difference is the
/// latency. `first` marks the first after a start or a flush.
pub fn sync_packet(first: bool, playing: u32, ntp: u64, sending: u32) -> [u8; 20] {
    let mut out = [0u8; 20];
    out[0] = if first { 0x90 } else { 0x80 };
    out[1] = 0x80 | PAYLOAD_SYNC;
    out[2..4].copy_from_slice(&7u16.to_be_bytes());
    out[4..8].copy_from_slice(&playing.to_be_bytes());
    out[8..16].copy_from_slice(&ntp.to_be_bytes());
    out[16..20].copy_from_slice(&sending.to_be_bytes());
    out
}

/// The most packets one resend request may ask for; more is a broken or
/// hostile receiver.
pub const MAX_RESEND: u16 = 512;

/// The packets a receiver asks for again: `count` from sequence `first`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resend {
    pub first: u16,
    pub count: u16,
}

/// Reads a packet that came to our control port; Some only for a resend
/// request.
pub fn read_resend(packet: &[u8]) -> Option<Resend> {
    if packet.len() < 8 || packet[1] & 0x7f != PAYLOAD_RESEND_REQUEST {
        return None;
    }
    let first = u16::from_be_bytes([packet[4], packet[5]]);
    let count = u16::from_be_bytes([packet[6], packet[7]]).min(MAX_RESEND);
    (count > 0).then_some(Resend { first, count })
}

/// A resend request, as a receiver sends it.
pub fn resend_request(first: u16, count: u16) -> [u8; 8] {
    let mut out = [0x80, 0x80 | PAYLOAD_RESEND_REQUEST, 0, 1, 0, 0, 0, 0];
    out[4..6].copy_from_slice(&first.to_be_bytes());
    out[6..8].copy_from_slice(&count.to_be_bytes());
    out
}

/// The answer to a resend request: a 4-byte header, then the packet as it
/// was first sent.
pub fn resend_reply(seq: u16, original: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + original.len());
    out.extend_from_slice(&[0x80, 0x80 | PAYLOAD_RESEND_REPLY]);
    out.extend_from_slice(&seq.to_be_bytes());
    out.extend_from_slice(original);
    out
}

/// The audio packet inside a resend reply.
pub fn resent_packet(reply: &[u8]) -> Option<&[u8]> {
    (reply.len() > 4 && reply[1] & 0x7f == PAYLOAD_RESEND_REPLY).then(|| &reply[4..])
}

/// Packets kept for resending, about 4 seconds of audio.
pub const RING: usize = 512;

/// The last [RING] packets sent, by sequence number.
pub struct Ring {
    slots: Vec<Option<(u16, Vec<u8>)>>,
}

impl Default for Ring {
    fn default() -> Self {
        Ring {
            slots: vec![None; RING],
        }
    }
}

impl Ring {
    pub fn put(&mut self, seq: u16, packet: Vec<u8>) {
        self.slots[usize::from(seq) % RING] = Some((seq, packet));
    }

    pub fn get(&self, seq: u16) -> Option<&[u8]> {
        match &self.slots[usize::from(seq) % RING] {
            Some((s, p)) if *s == seq => Some(p),
            _ => None,
        }
    }

    pub fn clear(&mut self) {
        self.slots.fill(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_packets_seal_and_open() {
        let key = StreamKey::new(&[7; 32]);
        let header = Header {
            marker: true,
            seq: 0xbeef,
            timestamp: 0x0102_0304,
            ssrc: 0xa1b2_c3d4,
        };
        let payload = vec![0x55u8; 1412];
        let packet = audio_packet(&key, header, 42, &payload);
        assert_eq!(packet.len(), 12 + 1412 + 16 + 8);
        assert_eq!(
            packet[..12],
            [0x80, 0xe0, 0xbe, 0xef, 1, 2, 3, 4, 0xa1, 0xb2, 0xc3, 0xd4]
        );
        assert_eq!(packet[packet.len() - 8..], 42u64.to_le_bytes());
        assert_ne!(packet[12..12 + 1412], payload[..], "the audio is sealed");
        let (read, opened) = open_audio(&key, &packet).unwrap();
        assert_eq!(read, header);
        assert_eq!(opened, payload);
        // The timestamp is bound to the audio, and so is the key.
        let mut moved = packet.clone();
        moved[7] ^= 1;
        assert!(open_audio(&key, &moved).is_none());
        assert!(open_audio(&StreamKey::new(&[8; 32]), &packet).is_none());
        // As a receiver opens it: ChaCha20-Poly1305 with 4 zero bytes and
        // the 8 sent bytes as nonce, header bytes 4..12 as associated data.
        let raw = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &[7; 32]).unwrap());
        let mut n = [0u8; 12];
        n[4..].copy_from_slice(&packet[packet.len() - 8..]);
        let mut body = packet[12..packet.len() - 8].to_vec();
        let plain = raw
            .open_in_place(
                Nonce::assume_unique_for_key(n),
                Aad::from(&packet[4..12]),
                &mut body,
            )
            .unwrap();
        assert_eq!(plain, &payload[..]);
    }

    #[test]
    fn sync_packets_carry_both_times() {
        let p = sync_packet(true, 1000, 0x0000_0001_8000_0000, 1000 + 88_200);
        assert_eq!(p[..4], [0x90, 0xd4, 0, 7]);
        assert_eq!(u32::from_be_bytes(p[4..8].try_into().unwrap()), 1000);
        assert_eq!(
            u64::from_be_bytes(p[8..16].try_into().unwrap()),
            0x1_8000_0000
        );
        assert_eq!(u32::from_be_bytes(p[16..20].try_into().unwrap()), 89_200);
        assert_eq!(sync_packet(false, 0, 0, 0)[0], 0x80);
    }

    #[test]
    fn resend_requests_are_read_and_bounded() {
        assert_eq!(
            read_resend(&resend_request(65_535, 3)),
            Some(Resend {
                first: 65_535,
                count: 3
            })
        );
        assert_eq!(read_resend(&resend_request(1, 60_000)).unwrap().count, 512);
        assert_eq!(read_resend(&resend_request(1, 0)), None);
        assert_eq!(read_resend(&sync_packet(false, 1, 2, 3)), None);
        assert_eq!(read_resend(&[0x80]), None);
        let reply = resend_reply(9, b"packet");
        assert_eq!(reply[..4], [0x80, 0xd6, 0, 9]);
        assert_eq!(resent_packet(&reply), Some(&b"packet"[..]));
    }

    #[test]
    fn ring_keeps_the_latest_packets() {
        let mut ring = Ring::default();
        ring.put(65_535, vec![1]);
        ring.put(0, vec![2]);
        assert_eq!(ring.get(65_535), Some(&[1u8][..]));
        assert_eq!(ring.get(0), Some(&[2u8][..]));
        ring.put(512, vec![3]);
        assert_eq!(ring.get(0), None, "overwritten by a later packet");
        assert_eq!(ring.get(512), Some(&[3u8][..]));
    }

    #[test]
    fn timing_replies_echo_the_request() {
        let mut request = [0u8; 32];
        request[0] = 0x80;
        request[1] = 0xd2;
        request[24..32].copy_from_slice(&0x1122_3344_5566_7788u64.to_be_bytes());
        let reply = timing_reply(&request, 10, 11).unwrap();
        assert_eq!(reply[..4], [0x80, 0xd3, 0, 7]);
        assert_eq!(reply[8..16], 0x1122_3344_5566_7788u64.to_be_bytes());
        assert_eq!(reply[16..24], 10u64.to_be_bytes());
        assert_eq!(reply[24..32], 11u64.to_be_bytes());
        assert!(timing_reply(&request[..31], 1, 1).is_none());
    }

    #[test]
    fn the_clock_moves_with_instants() {
        let now = Instant::now();
        let later = now + Duration::from_millis(1500);
        let d = ntp_at(later) - ntp_at(now);
        // 1.5 s in 32.32 fixed point, give or take rounding.
        assert!((d as i64 - 0x1_8000_0000i64).abs() < 16, "{d:x}");
        // Within a second of the wall clock, counted from 1900.
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + NTP_UNIX;
        assert!(((ntp_now() >> 32) as i64 - wall as i64).abs() <= 1);
    }

    #[test]
    fn timing_responder_answers_on_udp() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || answer_timing(socket, flag));
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        asker
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = [0u8; 32];
        request[..2].copy_from_slice(&[0x80, 0xd2]);
        let sent = ntp_now();
        request[24..32].copy_from_slice(&sent.to_be_bytes());
        asker.send_to(&request, address).unwrap();
        let mut reply = [0u8; 64];
        let n = asker.recv(&mut reply).unwrap();
        assert_eq!(n, 32);
        assert_eq!(reply[8..16], sent.to_be_bytes());
        let answered = u64::from_be_bytes(reply[24..32].try_into().unwrap());
        assert!(answered >= sent && answered - sent < 1 << 32);
        stop.store(true, Ordering::Relaxed);
        thread.join().unwrap();
    }
}
