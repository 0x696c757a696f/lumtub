//! The PTP clock (IEEE 1588-2008, version 2, over UDP) that AirPlay 2
//! receivers of buffered audio follow: the sender is the master, sending
//! each receiver Announce every second and a two-step Sync with its
//! Follow_Up eight times a second, and answering Delay_Req and Pdelay_Req.
//! Messages are unicast from our ports 319 (event) and 320 (general) to the
//! same ports of each receiver; receivers such as nqptp take a message only
//! when it comes from the port it goes to. The time is the same clock as
//! the NTP time of realtime audio ([rtp::unix_at]), so speakers timed
//! either way play a packet at the same instant.
//!
//! The header carries transportSpecific 1, as Apple's senders and the
//! receivers that follow them use, and the unicast and PTP timescale flags.
//! Ports below 1024 need privileges on Linux and Android; when they cannot
//! be bound, [Master::shared] fails and the speakers get realtime audio
//! with NTP timing instead.

use super::rtp;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The standard event port (Sync, Delay_Req, Pdelay_Req, Pdelay_Resp).
pub const EVENT_PORT: u16 = 319;
/// The standard general port (Follow_Up, Delay_Resp, Announce).
pub const GENERAL_PORT: u16 = 320;

/// Bytes of the common header.
pub const HEADER: usize = 34;
/// Sync, Delay_Req and Follow_Up: the header and one timestamp.
pub const SHORT: usize = HEADER + 10;
/// Delay_Resp and the Pdelay answers: a timestamp and a port identity.
pub const LONG: usize = HEADER + 20;
/// Announce with its path trace (our clock identity).
pub const ANNOUNCE: usize = HEADER + 30 + 12;

const FLAG_TWO_STEP: u16 = 0x0200;
const FLAG_UNICAST: u16 = 0x0400;
const FLAG_PTP_TIMESCALE: u16 = 0x0008;
/// transportSpecific in the high nibble of the first byte.
const TRANSPORT: u8 = 0x10;
const VERSION: u8 = 2;
/// Our port number within the clock: the first and only one.
const PORT_NUMBER: u16 = 1;
/// The intervals, as log2 of seconds: Sync 1/8 s, Announce 1 s.
const LOG_SYNC: i8 = -3;
const LOG_ANNOUNCE: i8 = 0;
/// What 1588 says for messages sent with no interval.
const LOG_NONE: i8 = 0x7f;
const SYNC_EVERY: Duration = Duration::from_millis(125);
const ANNOUNCE_EVERY: Duration = Duration::from_secs(1);
/// Priority 1 below the 248 Apple's receivers announce, so that ours is
/// the best master; the clock's quality is otherwise the default one.
const PRIORITY_1: u8 = 128;
const PRIORITY_2: u8 = 128;
const CLOCK_CLASS: u8 = 248;
const CLOCK_ACCURACY: u8 = 0xfe;
const CLOCK_VARIANCE: u16 = 0xffff;
/// INTERNAL_OSCILLATOR.
const TIME_SOURCE: u8 = 0xa0;
/// The path trace TLV type.
const TLV_PATH_TRACE: u16 = 0x0008;

/// The kinds of message this master sends or answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sync = 0x0,
    DelayReq = 0x1,
    PdelayReq = 0x2,
    PdelayResp = 0x3,
    FollowUp = 0x8,
    DelayResp = 0x9,
    PdelayRespFollowUp = 0xa,
    Announce = 0xb,
    Signaling = 0xc,
}

impl Kind {
    fn of(nibble: u8) -> Option<Kind> {
        Some(match nibble {
            0x0 => Kind::Sync,
            0x1 => Kind::DelayReq,
            0x2 => Kind::PdelayReq,
            0x3 => Kind::PdelayResp,
            0x8 => Kind::FollowUp,
            0x9 => Kind::DelayResp,
            0xa => Kind::PdelayRespFollowUp,
            0xb => Kind::Announce,
            0xc => Kind::Signaling,
            _ => return None,
        })
    }

    /// The control field of version 1, which version 2 still fills in.
    fn control(self) -> u8 {
        match self {
            Kind::Sync => 0,
            Kind::DelayReq => 1,
            Kind::FollowUp => 2,
            Kind::DelayResp => 3,
            _ => 5,
        }
    }
}

/// A clock identity and port number: who sent a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortIdentity {
    pub clock: u64,
    pub port: u16,
}

impl PortIdentity {
    fn bytes(self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[..8].copy_from_slice(&self.clock.to_be_bytes());
        out[8..].copy_from_slice(&self.port.to_be_bytes());
        out
    }

    fn read(b: &[u8]) -> Option<PortIdentity> {
        Some(PortIdentity {
            clock: u64::from_be_bytes(b.get(..8)?.try_into().ok()?),
            port: u16::from_be_bytes(b.get(8..10)?.try_into().ok()?),
        })
    }
}

/// A PTP timestamp: 48 bits of seconds and the nanoseconds.
pub fn timestamp(time: Duration) -> [u8; 10] {
    let mut out = [0u8; 10];
    out[..6].copy_from_slice(&time.as_secs().to_be_bytes()[2..]);
    out[6..].copy_from_slice(&time.subsec_nanos().to_be_bytes());
    out
}

/// Reads a timestamp; None when the nanoseconds are a second or more.
pub fn read_timestamp(b: &[u8]) -> Option<Duration> {
    let b: &[u8; 10] = b.get(..10)?.try_into().ok()?;
    let mut secs = [0u8; 8];
    secs[2..].copy_from_slice(&b[..6]);
    let nanos = u32::from_be_bytes(b[6..].try_into().ok()?);
    (nanos < 1_000_000_000).then(|| Duration::new(u64::from_be_bytes(secs), nanos))
}

/// The PTP time of an instant: the same clock as the NTP time realtime
/// receivers learn, counted from 1970.
pub fn time_at(at: Instant) -> Duration {
    rtp::unix_at(at)
}

/// A message as it was read: enough to answer it or check it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub kind: Kind,
    pub transport: u8,
    pub flags: u16,
    pub domain: u8,
    pub source: PortIdentity,
    pub seq: u16,
    pub log_interval: i8,
    /// The first timestamp of the body, when it has one.
    pub time: Option<Duration>,
    /// The requesting port identity of Delay_Resp and the Pdelay answers.
    pub requester: Option<PortIdentity>,
    /// Announce: the grandmaster and its first priority.
    pub grandmaster: Option<(u64, u8)>,
}

/// Reads one message: version 2, a known kind, and as long as it says and
/// its kind needs. Constant time in the length of `packet`.
pub fn read(packet: &[u8]) -> Option<Message> {
    if packet.len() < HEADER || packet[1] & 0x0f != VERSION {
        return None;
    }
    let length = usize::from(u16::from_be_bytes([packet[2], packet[3]]));
    if length < HEADER || length > packet.len() {
        return None;
    }
    let packet = &packet[..length];
    let kind = Kind::of(packet[0] & 0x0f)?;
    let need = match kind {
        Kind::Sync | Kind::DelayReq | Kind::FollowUp | Kind::PdelayReq => SHORT,
        Kind::DelayResp | Kind::PdelayResp | Kind::PdelayRespFollowUp => LONG,
        Kind::Announce => HEADER + 30,
        Kind::Signaling => HEADER + 10,
    };
    if packet.len() < need {
        return None;
    }
    let body = &packet[HEADER..];
    let time = match kind {
        Kind::Signaling => None,
        _ => read_timestamp(body),
    };
    let requester = match kind {
        Kind::DelayResp | Kind::PdelayResp | Kind::PdelayRespFollowUp => {
            Some(PortIdentity::read(&body[10..20])?)
        }
        _ => None,
    };
    let grandmaster = match kind {
        Kind::Announce => Some((u64::from_be_bytes(body[19..27].try_into().ok()?), body[13])),
        _ => None,
    };
    Some(Message {
        kind,
        transport: packet[0] >> 4,
        flags: u16::from_be_bytes([packet[6], packet[7]]),
        domain: packet[4],
        source: PortIdentity::read(&packet[20..30])?,
        seq: u16::from_be_bytes([packet[30], packet[31]]),
        log_interval: packet[33] as i8,
        time,
        requester,
        grandmaster,
    })
}

fn header(kind: Kind, length: usize, flags: u16, clock: u64, seq: u16, log: i8) -> [u8; HEADER] {
    let mut out = [0u8; HEADER];
    out[0] = TRANSPORT | kind as u8;
    out[1] = VERSION;
    out[2..4].copy_from_slice(&(length as u16).to_be_bytes());
    // Domain 0, no correction.
    out[6..8].copy_from_slice(&flags.to_be_bytes());
    out[20..30].copy_from_slice(
        &PortIdentity {
            clock,
            port: PORT_NUMBER,
        }
        .bytes(),
    );
    out[30..32].copy_from_slice(&seq.to_be_bytes());
    out[32] = kind.control();
    out[33] = log as u8;
    out
}

/// Announce: our clock is the grandmaster, with the path trace that
/// 802.1AS receivers expect.
pub fn announce(clock: u64, seq: u16) -> [u8; ANNOUNCE] {
    let mut out = [0u8; ANNOUNCE];
    out[..HEADER].copy_from_slice(&header(
        Kind::Announce,
        ANNOUNCE,
        FLAG_UNICAST | FLAG_PTP_TIMESCALE,
        clock,
        seq,
        LOG_ANNOUNCE,
    ));
    let body = &mut out[HEADER..];
    // originTimestamp 0 and currentUtcOffset 0, as Apple's senders send.
    body[13] = PRIORITY_1;
    body[14] = CLOCK_CLASS;
    body[15] = CLOCK_ACCURACY;
    body[16..18].copy_from_slice(&CLOCK_VARIANCE.to_be_bytes());
    body[18] = PRIORITY_2;
    body[19..27].copy_from_slice(&clock.to_be_bytes());
    // stepsRemoved 0.
    body[29] = TIME_SOURCE;
    body[30..32].copy_from_slice(&TLV_PATH_TRACE.to_be_bytes());
    body[32..34].copy_from_slice(&8u16.to_be_bytes());
    body[34..42].copy_from_slice(&clock.to_be_bytes());
    out
}

/// Sync of a two-step clock: no time in it, the Follow_Up brings it.
pub fn sync(clock: u64, seq: u16) -> [u8; SHORT] {
    let mut out = [0u8; SHORT];
    out[..HEADER].copy_from_slice(&header(
        Kind::Sync,
        SHORT,
        FLAG_TWO_STEP | FLAG_UNICAST | FLAG_PTP_TIMESCALE,
        clock,
        seq,
        LOG_SYNC,
    ));
    out
}

/// Follow_Up of Sync `seq`: when it left.
pub fn follow_up(clock: u64, seq: u16, sent: Duration) -> [u8; SHORT] {
    let mut out = [0u8; SHORT];
    out[..HEADER].copy_from_slice(&header(
        Kind::FollowUp,
        SHORT,
        FLAG_UNICAST | FLAG_PTP_TIMESCALE,
        clock,
        seq,
        LOG_SYNC,
    ));
    out[HEADER..].copy_from_slice(&timestamp(sent));
    out
}

/// An answer that names the request it answers: Delay_Resp (when the
/// request came), Pdelay_Resp (when it came) or Pdelay_Resp_Follow_Up
/// (when the Pdelay_Resp left).
pub fn answer(clock: u64, kind: Kind, request: &Message, time: Duration) -> [u8; LONG] {
    let (flags, log) = match kind {
        Kind::PdelayResp => (FLAG_TWO_STEP | FLAG_UNICAST | FLAG_PTP_TIMESCALE, LOG_NONE),
        Kind::PdelayRespFollowUp => (FLAG_UNICAST | FLAG_PTP_TIMESCALE, LOG_NONE),
        _ => (FLAG_UNICAST | FLAG_PTP_TIMESCALE, LOG_SYNC),
    };
    let mut out = [0u8; LONG];
    out[..HEADER].copy_from_slice(&header(kind, LONG, flags, clock, request.seq, log));
    out[HEADER..HEADER + 10].copy_from_slice(&timestamp(time));
    out[HEADER + 10..].copy_from_slice(&request.source.bytes());
    out
}

/// Our clock identity: random, made once for the life of the process, as
/// no interface's hardware address can be read everywhere.
pub fn clock_identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        // Never 0 (no clock) nor all ones (every clock).
        u64::from_be_bytes(b).clamp(1, u64::MAX - 1)
    })
}

/// Where the master listens and where it sends: the standard ports, or
/// others in tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ports {
    pub local_event: u16,
    pub local_general: u16,
    pub peer_event: u16,
    pub peer_general: u16,
}

impl Ports {
    pub const STANDARD: Ports = Ports {
        local_event: EVENT_PORT,
        local_general: GENERAL_PORT,
        peer_event: EVENT_PORT,
        peer_general: GENERAL_PORT,
    };
}

/// The PTP master while a group plays: two threads, one sending and one
/// answering, stopped when the last group holding it lets go.
pub struct Master {
    pub clock: u64,
    ports: Ports,
    peers: Arc<Mutex<Vec<IpAddr>>>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

/// The most receivers the master serves; as many as a group has speakers.
pub const MAX_PEERS: usize = super::audio::MAX_SPEAKERS;

impl Master {
    /// The master running on `ports`, started if none is, now serving
    /// `peers` (IPv4 receivers only). Fails when a port cannot be bound:
    /// taken by another PTP program, or below 1024 without the right to
    /// bind it.
    pub fn shared(ports: Ports, peers: &[IpAddr]) -> io::Result<Arc<Master>> {
        static RUNNING: Mutex<Option<Weak<Master>>> = Mutex::new(None);
        let mut running = RUNNING.lock().expect("lock poisoned by a panic");
        if let Some(master) = running.as_ref().and_then(Weak::upgrade)
            && master.ports == ports
        {
            master.set_peers(peers);
            return Ok(master);
        }
        let master = Arc::new(Master::start(ports, peers)?);
        *running = Some(Arc::downgrade(&master));
        Ok(master)
    }

    fn start(ports: Ports, peers: &[IpAddr]) -> io::Result<Master> {
        let any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
        let event = UdpSocket::bind(SocketAddr::new(any, ports.local_event))?;
        let general = UdpSocket::bind(SocketAddr::new(any, ports.local_general))?;
        event.set_read_timeout(Some(Duration::from_millis(100)))?;
        let clock = clock_identity();
        let stop = Arc::new(AtomicBool::new(false));
        let wanted = peers;
        let peers = Arc::new(Mutex::new(Vec::new()));
        let event = Arc::new(event);
        let general = Arc::new(general);
        let mut threads = Vec::new();
        {
            let (event, general, peers, stop) =
                (event.clone(), general.clone(), peers.clone(), stop.clone());
            threads.push(
                std::thread::Builder::new()
                    .name("lumtub-ptp-send".into())
                    .spawn(move || send(clock, ports, &event, &general, &peers, &stop))?,
            );
        }
        {
            let (peers, stop) = (peers.clone(), stop.clone());
            threads.push(
                std::thread::Builder::new()
                    .name("lumtub-ptp-answer".into())
                    .spawn(move || respond(clock, ports, &event, &general, &peers, &stop))?,
            );
        }
        let master = Master {
            clock,
            ports,
            peers,
            stop,
            threads,
        };
        master.set_peers(wanted);
        Ok(master)
    }

    /// The receivers to keep in time: IPv4 addresses, [MAX_PEERS] at most.
    pub fn set_peers(&self, peers: &[IpAddr]) {
        let mut kept: Vec<IpAddr> = Vec::new();
        for ip in peers {
            if ip.is_ipv4() && !kept.contains(ip) && kept.len() < MAX_PEERS {
                kept.push(*ip);
            }
        }
        *self.peers.lock().expect("lock poisoned by a panic") = kept;
    }
}

impl Drop for Master {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Joined, so that the ports are free again for the next group.
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Sends Sync and Follow_Up every [SYNC_EVERY] and Announce every
/// [ANNOUNCE_EVERY] to each peer, until `stop` is set.
fn send(
    clock: u64,
    ports: Ports,
    event: &UdpSocket,
    general: &UdpSocket,
    peers: &Mutex<Vec<IpAddr>>,
    stop: &AtomicBool,
) {
    let (mut sync_seq, mut announce_seq) = (0u16, 0u16);
    let mut next_announce = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        let now: Vec<IpAddr> = peers.lock().expect("lock poisoned by a panic").clone();
        if started >= next_announce {
            let message = announce(clock, announce_seq);
            for ip in &now {
                let _ = general.send_to(&message, SocketAddr::new(*ip, ports.peer_general));
            }
            announce_seq = announce_seq.wrapping_add(1);
            next_announce = started + ANNOUNCE_EVERY;
        }
        let message = sync(clock, sync_seq);
        for ip in &now {
            let sent = time_at(Instant::now());
            if event
                .send_to(&message, SocketAddr::new(*ip, ports.peer_event))
                .is_ok()
            {
                let follow = follow_up(clock, sync_seq, sent);
                let _ = general.send_to(&follow, SocketAddr::new(*ip, ports.peer_general));
            }
        }
        sync_seq = sync_seq.wrapping_add(1);
        std::thread::sleep(SYNC_EVERY.saturating_sub(started.elapsed()));
    }
}

/// Answers Delay_Req and Pdelay_Req from peers only, so that no other host
/// can have us send anything anywhere.
fn respond(
    clock: u64,
    ports: Ports,
    event: &UdpSocket,
    general: &UdpSocket,
    peers: &Mutex<Vec<IpAddr>>,
    stop: &AtomicBool,
) {
    let mut packet = [0u8; 256];
    while !stop.load(Ordering::Relaxed) {
        let (n, from) = match event.recv_from(&mut packet) {
            Ok(received) => received,
            // The 100 ms read timeout, to look at [stop]; an error that
            // comes at once, as a closed socket's, must not spin.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let came = time_at(Instant::now());
        if !peers
            .lock()
            .expect("lock poisoned by a panic")
            .contains(&from.ip())
        {
            continue;
        }
        let Some(request) = read(&packet[..n]) else {
            continue;
        };
        match request.kind {
            Kind::DelayReq => {
                let reply = answer(clock, Kind::DelayResp, &request, came);
                let _ = general.send_to(&reply, SocketAddr::new(from.ip(), ports.peer_general));
            }
            Kind::PdelayReq => {
                let reply = answer(clock, Kind::PdelayResp, &request, came);
                let left = time_at(Instant::now());
                let to = SocketAddr::new(from.ip(), ports.peer_event);
                if event.send_to(&reply, to).is_ok() {
                    let follow = answer(clock, Kind::PdelayRespFollowUp, &request, left);
                    let _ =
                        general.send_to(&follow, SocketAddr::new(from.ip(), ports.peer_general));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "ptp_tests.rs"]
mod tests;
