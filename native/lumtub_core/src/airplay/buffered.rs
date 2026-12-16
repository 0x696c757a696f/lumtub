//! Buffered audio (AirPlay 2 stream type 103) and which speakers get it.
//!
//! A buffered stream goes over TCP to the receiver's data port: each packet
//! is a 2-byte length (counting itself), a 12-byte RTP-like header and the
//! frame sealed with ChaCha20-Poly1305 under `shk`, as realtime packets are
//! ([rtp::seal]). In the header the 23 bits after the first byte are the
//! sequence number (the marker bit set above them), and the SSRC field
//! names the audio format. When a packet plays is set by
//! SETRATEANCHORTIME: RTP time `rtpTime` plays at PTP time
//! `networkTimeSecs` + `networkTimeFrac` / 2^64 of the clock
//! `networkTimeTimelineID`, at `rate` 1; rate 0 pauses. FLUSHBUFFERED drops
//! what the receiver holds up to `flushUntilSeq`/`flushUntilTS`.
//!
//! The frames are the same Apple Lossless frames realtime speakers get
//! (`ct` 2, `audioFormat` 0x40000, format code 0x12000000), so speakers of
//! both kinds in one group hear the same samples at the same RTP times.
//! Apple's receivers and Shairport Sync take ALAC in buffered streams.
//! Passing the source's AAC through was weighed and left out: a seek
//! starts at a frame inside an AAC packet, the cast stream is not always
//! 44.1 kHz AAC-LC, and realtime speakers of the same group need decoded
//! samples on the same RTP clock anyway.

use super::bplist::{self, Value, dict};
use super::rtp::{self, StreamKey};

/// The format code in the SSRC field: ALAC, 44.1 kHz, 16 bits, stereo.
pub const FORMAT_ALAC_44100_16_2: u32 = 0x1200_0000;
/// The `audioFormat` bit of SETUP for the same.
pub const AUDIO_FORMAT_ALAC_44100_16_2: i64 = 0x40000;
/// Sequence numbers are 23 bits wide.
pub const SEQ_MASK: u32 = 0x7f_ffff;
/// The largest packet a receiver reads, length included.
pub const MAX_PACKET: usize = 16 << 10;

/// Feature bits of a receiver (from its `features` or `ft` TXT record).
pub mod feature {
    /// Realtime audio (stream type 96).
    pub const AUDIO: u32 = 9;
    /// Buffered audio (stream type 103).
    pub const BUFFERED_AUDIO: u32 = 40;
    /// PTP timing.
    pub const PTP: u32 = 41;
    /// SETPEERSX, the peer list with clock identities.
    pub const SET_PEERS_EXTENDED: u32 = 52;
}

/// Whether `features` has bit `bit`.
pub fn has(features: u64, bit: u32) -> bool {
    features & (1 << bit) != 0
}

/// How a speaker is sent audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Type 96 over UDP, with NTP timing from our timing port and sync
    /// packets.
    Realtime,
    /// Type 103 over TCP, with PTP timing from our master clock and rate
    /// anchors.
    Buffered,
}

impl Stream {
    pub fn name(self) -> &'static str {
        match self {
            Stream::Realtime => "realtime",
            Stream::Buffered => "buffered",
        }
    }

    pub fn timing(self) -> &'static str {
        match self {
            Stream::Realtime => "NTP",
            Stream::Buffered => "PTP",
        }
    }
}

/// Whether a speaker with `features` asks for buffered audio with PTP:
/// both bits 40 (buffered audio) and 41 (PTP), as HomePods, Apple TVs and
/// recent AirPlay 2 receivers announce. Such receivers prefer it, and some
/// (Shairport Sync) take no NTP timing at all. Unknown features keep the
/// realtime stream that every AirPlay 2 speaker takes.
pub fn wants_buffered(features: Option<u64>) -> bool {
    features.is_some_and(|f| has(f, feature::BUFFERED_AUDIO) && has(f, feature::PTP))
}

/// The stream a speaker gets: buffered with PTP when it [wants_buffered],
/// our PTP master runs (`ptp`, its ports could be bound) and it is
/// reached over IPv4 (the master speaks IPv4 only); realtime with NTP in
/// every other case, as the fallback.
pub fn choose(features: Option<u64>, ptp: bool, ipv4: bool) -> Stream {
    if wants_buffered(features) && ptp && ipv4 {
        Stream::Buffered
    } else {
        Stream::Realtime
    }
}

/// The header of a buffered packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// 23 bits; higher bits are dropped.
    pub seq: u32,
    pub timestamp: u32,
    /// The format code ([FORMAT_ALAC_44100_16_2]).
    pub format: u32,
}

impl Header {
    fn bytes(&self) -> [u8; 12] {
        let seq = (self.seq & SEQ_MASK) | 0x80_0000;
        let mut out = [0u8; 12];
        out[0] = 0x80;
        out[1..4].copy_from_slice(&seq.to_be_bytes()[1..]);
        out[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
        out[8..12].copy_from_slice(&self.format.to_be_bytes());
        out
    }
}

/// One packet as it goes on the TCP connection, its length first.
/// `counter` makes the nonce and must not repeat under one key.
pub fn packet(key: &StreamKey, header: Header, counter: u64, frame: &[u8]) -> Vec<u8> {
    let sealed = rtp::seal(key, &header.bytes(), counter, frame);
    let mut out = Vec::with_capacity(2 + sealed.len());
    out.extend_from_slice(&((sealed.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&sealed);
    out
}

/// Where the first packet of `stream` ends, its length included: Some
/// when it is all there, an error when the length cannot be one.
pub fn packet_end(stream: &[u8]) -> Result<Option<usize>, String> {
    let Some(length) = stream.get(..2) else {
        return Ok(None);
    };
    let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
    if !(2 + 12..=MAX_PACKET).contains(&length) {
        return Err(format!("a buffered packet of {length} bytes"));
    }
    Ok((stream.len() >= length).then_some(length))
}

/// Opens one packet (its length included) as a receiver does.
pub fn open(key: &StreamKey, packet: &[u8]) -> Option<(Header, Vec<u8>)> {
    let body = packet.get(2..)?;
    if body.len() < 12 || body[0] != 0x80 {
        return None;
    }
    let header = Header {
        seq: u32::from_be_bytes(body[0..4].try_into().ok()?) & SEQ_MASK,
        timestamp: u32::from_be_bytes(body[4..8].try_into().ok()?),
        format: u32::from_be_bytes(body[8..12].try_into().ok()?),
    };
    Some((header, rtp::open(key, body)?))
}

/// A rate anchor: what SETRATEANCHORTIME carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    /// The PTP clock the time is on.
    pub clock: u64,
    /// PTP time in nanoseconds; with `rtp`, only when playing.
    pub time: Option<(u64, u32)>,
    pub playing: bool,
}

const NANOS: u128 = 1_000_000_000;

/// SETRATEANCHORTIME's body: RTP time `rtp` plays at PTP time `nanos` of
/// `clock` and playing goes on; or, with no time, the receiver pauses.
pub fn anchor_body(anchor: &Anchor) -> Vec<u8> {
    let mut entries = Vec::new();
    if let Some((nanos, rtp)) = anchor.time {
        let secs = nanos / 1_000_000_000;
        let fraction = ((u128::from(nanos % 1_000_000_000) << 64) / NANOS) as u64;
        entries.extend([
            ("networkTimeSecs", Value::Int(secs as i64)),
            // The fraction is unsigned; its bits go as they are.
            ("networkTimeFrac", Value::Int(fraction as i64)),
            ("networkTimeFlags", Value::Int(0)),
            ("networkTimeTimelineID", Value::Int(anchor.clock as i64)),
            ("rtpTime", Value::Int(i64::from(rtp))),
        ]);
    }
    entries.push(("rate", Value::Int(i64::from(anchor.playing))));
    bplist::write(&dict(entries))
}

fn int(value: &Value, key: &str) -> Option<u64> {
    match value.get(key)? {
        Value::Int(i) => Some(*i as u64),
        _ => None,
    }
}

/// Reads SETRATEANCHORTIME's body as a receiver does.
pub fn read_anchor(body: &[u8]) -> Option<Anchor> {
    let value = bplist::read(body)?;
    let playing = match value.get("rate")? {
        Value::Int(i) => i & 1 != 0,
        Value::Real(r) => *r != 0.0,
        _ => return None,
    };
    let time = match int(&value, "networkTimeSecs") {
        Some(secs) => {
            let fraction = int(&value, "networkTimeFrac").unwrap_or(0);
            let nanos = ((u128::from(fraction) * NANOS) >> 64) as u64;
            Some((
                secs.checked_mul(1_000_000_000)?.checked_add(nanos)?,
                u32::try_from(int(&value, "rtpTime")?).ok()?,
            ))
        }
        None => None,
    };
    Some(Anchor {
        clock: int(&value, "networkTimeTimelineID").unwrap_or(0),
        time,
        playing,
    })
}

/// FLUSHBUFFERED's body: drop everything held up to packet `seq` at RTP
/// time `rtp`, now.
pub fn flush_body(seq: u32, rtp: u32) -> Vec<u8> {
    bplist::write(&dict(vec![
        ("flushUntilSeq", Value::Int(i64::from(seq & SEQ_MASK))),
        ("flushUntilTS", Value::Int(i64::from(rtp))),
    ]))
}

/// Reads FLUSHBUFFERED's body: the last sequence number and RTP time
/// dropped.
pub fn read_flush(body: &[u8]) -> Option<(u32, u32)> {
    let value = bplist::read(body)?;
    Some((
        (int(&value, "flushUntilSeq")? as u32) & SEQ_MASK,
        u32::try_from(int(&value, "flushUntilTS")?).ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_follows_the_feature_bits() {
        let realtime_only = 1 << 9 | 1 << 48;
        let homepod = 1 << 9 | 1 << 38 | 1 << 40 | 1 << 41 | 1 << 46 | 1 << 48;
        let buffered_no_ptp = 1 << 9 | 1 << 40 | 1 << 48;
        let ptp_no_buffered = 1 << 9 | 1 << 41 | 1 << 48;
        assert_eq!(choose(Some(homepod), true, true), Stream::Buffered);
        // Shairport Sync announces no realtime bit and needs PTP.
        assert_eq!(
            choose(Some(1 << 40 | 1 << 41 | 1 << 48), true, true),
            Stream::Buffered
        );
        assert_eq!(choose(Some(realtime_only), true, true), Stream::Realtime);
        assert_eq!(choose(Some(buffered_no_ptp), true, true), Stream::Realtime);
        assert_eq!(choose(Some(ptp_no_buffered), true, true), Stream::Realtime);
        assert_eq!(choose(None, true, true), Stream::Realtime);
        // No master (its ports were taken), or IPv6: the fallback.
        assert_eq!(choose(Some(homepod), false, true), Stream::Realtime);
        assert_eq!(choose(Some(homepod), true, false), Stream::Realtime);
        assert!(wants_buffered(Some(homepod)));
        assert!(!wants_buffered(Some(realtime_only)));
        assert_eq!(Stream::Buffered.timing(), "PTP");
    }

    #[test]
    fn packets_are_framed_and_sealed() {
        let key = StreamKey::new(&[9; 32]);
        let header = Header {
            seq: 0x12_3456,
            timestamp: 0x0102_0304,
            format: FORMAT_ALAC_44100_16_2,
        };
        let frame = vec![0x42u8; 1412];
        let p = packet(&key, header, 77, &frame);
        assert_eq!(p.len(), 2 + 12 + 1412 + 16 + 8);
        assert_eq!(u16::from_be_bytes([p[0], p[1]]) as usize, p.len());
        assert_eq!(
            p[2..14],
            [0x80, 0x92, 0x34, 0x56, 1, 2, 3, 4, 0x12, 0, 0, 0]
        );
        assert_eq!(p[p.len() - 8..], 77u64.to_le_bytes());
        assert_eq!(packet_end(&p), Ok(Some(p.len())));
        assert_eq!(packet_end(&p[..100]), Ok(None));
        assert_eq!(packet_end(&p[..1]), Ok(None));
        assert!(packet_end(&[0, 5, 1, 2, 3]).is_err());
        let (read, opened) = open(&key, &p).unwrap();
        assert_eq!(read, header);
        assert_eq!(opened, frame);
        // Sequence numbers wrap at 23 bits.
        let wrapped = packet(
            &key,
            Header {
                seq: 0x80_0001,
                ..header
            },
            78,
            &frame,
        );
        assert_eq!(open(&key, &wrapped).unwrap().0.seq, 1);
        let mut moved = p.clone();
        moved[9] ^= 1;
        assert!(open(&key, &moved).is_none(), "the timestamp is bound");
        assert!(open(&StreamKey::new(&[1; 32]), &p).is_none());
        assert!(open(&key, &p[..20]).is_none());
    }

    #[test]
    fn anchors_round_trip() {
        let anchor = Anchor {
            clock: 0xf842_885f_7175_0008,
            time: Some((1_700_000_000_250_000_000, 4_000_000_000)),
            playing: true,
        };
        let body = anchor_body(&anchor);
        let value = bplist::read(&body).unwrap();
        assert_eq!(
            value.get("networkTimeSecs"),
            Some(&Value::Int(1_700_000_000))
        );
        // A quarter second is 2^62 of 2^64.
        assert_eq!(value.get("networkTimeFrac"), Some(&Value::Int(1 << 62)));
        assert_eq!(value.get("rate"), Some(&Value::Int(1)));
        assert_eq!(value.get("rtpTime"), Some(&Value::Int(4_000_000_000)));
        assert_eq!(read_anchor(&body), Some(anchor));
        let pause = Anchor {
            clock: 0,
            time: None,
            playing: false,
        };
        assert_eq!(read_anchor(&anchor_body(&pause)), Some(pause));
        // Fractions round down by at most a nanosecond.
        let odd = Anchor {
            time: Some((5_123_456_789, 7)),
            ..anchor
        };
        let (nanos, _) = read_anchor(&anchor_body(&odd)).unwrap().time.unwrap();
        assert!((5_123_456_788..=5_123_456_789).contains(&nanos));
        assert_eq!(read_anchor(b"junk"), None);
    }

    #[test]
    fn flushes_round_trip() {
        assert_eq!(read_flush(&flush_body(0x80_0005, 99)), Some((5, 99)));
        assert_eq!(read_flush(b"junk"), None);
    }
}
