//! Plays the sound of a video on one or more AirPlay 2 speakers at once
//! (multi-room): one decoder feeds every speaker the same packets, with
//! the same sequence numbers and RTP times, and one clock says when each
//! packet plays. A packet is sent [LATENCY] before it plays, so every
//! speaker starts together two seconds after the first packet, as owntones
//! does. Each speaker has its own session, key and volume; a master volume
//! scales them all.
//!
//! Speakers that announce buffered audio and PTP (feature bits 40 and 41)
//! get a buffered stream timed by our PTP master; the others, and all of
//! them when the master's ports cannot be bound, get realtime audio timed
//! by NTP ([buffered::choose]). NTP and PTP time are one clock here, so a
//! group of both kinds starts together: realtime speakers learn the start
//! from the first sync packet, buffered ones from the rate anchor, both
//! naming the same instant.

use super::buffered::{self, Stream};
use super::decode::{Fed, Feed};
use super::pairing::Credentials;
use super::ptp::{self, Master, Ports};
use super::speaker::{Auth, Ptp, Setup, Speaker};
use super::{alac, rtp};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How far ahead of playing each packet is sent: 2 s in frames.
pub const LATENCY: u32 = 88_200;
/// The most speakers in one group.
pub const MAX_SPEAKERS: usize = 16;
/// Packets decoded before playback starts, about a quarter second.
const START_PACKETS: usize = 32;
/// Packets taken from the decoder ahead of sending.
const PENDING: usize = 64;
/// Packets kept after sending, for pausing without losing what the
/// speakers held and for telling the position: 8 s.
const HISTORY: usize = 1024;
const SYNC_EVERY: Duration = Duration::from_secs(1);
/// The longest wait for speakers to answer FLUSH or TEARDOWN.
const ANSWER_WAIT: Duration = Duration::from_secs(3);
/// How often the status is written while playing.
const STATUS_EVERY: Duration = Duration::from_millis(200);

const FRAMES: u64 = alac::FRAMES as u64;
const RATE: f64 = alac::RATE as f64;

fn one() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReceiverAsk {
    id: String,
    #[serde(default)]
    name: String,
    address: String,
    credentials: Option<String>,
    #[serde(default = "one")]
    volume: f64,
    /// The receiver's feature bits, as signed 64 bits (Dart's int).
    #[serde(default)]
    features: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartAsk {
    receivers: Vec<ReceiverAsk>,
    url: String,
    #[serde(default)]
    skip_ms: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    duration_ms: Option<u64>,
    #[serde(default = "one")]
    master: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeekAsk {
    url: String,
    #[serde(default)]
    skip_ms: u64,
}

#[derive(Deserialize)]
struct VolumeAsk {
    receiver: Option<String>,
    volume: f64,
}

fn frames_of_ms(ms: u64) -> u64 {
    ms.saturating_mul(u64::from(alac::RATE)) / 1000
}

enum Control {
    Pause,
    Resume,
    Seek(Feed, u64),
    Volume(Option<String>, f64),
    Stop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Waiting for the first packets of the sound.
    Loading,
    Playing,
    Paused,
    /// The sound ended, or nothing can play it any more.
    Ended,
}

/// A packet sent: its RTP time, the source frame it began at and its
/// samples (none for silence sent while the decoder was behind).
struct Sent {
    rtp: u64,
    source: u64,
    samples: Option<Vec<i16>>,
}

struct Engine {
    speakers: Vec<Speaker>,
    levels: Vec<f64>,
    master: f64,
    feed: Feed,
    fed_done: bool,
    feed_error: Option<String>,
    /// Decoded and not sent yet, with the source frame each begins at.
    pending: VecDeque<(u64, Vec<i16>)>,
    source_next: u64,
    history: VecDeque<Sent>,
    seq: u16,
    /// RTP time of the next packet, never wrapping (the low 32 bits are
    /// sent).
    rtp_next: u64,
    /// Counts packets for the nonce, which must not repeat.
    counter: u64,
    ssrc: u32,
    /// When frame `.1` is sent; it plays [LATENCY] later.
    anchor: Option<(Instant, u64)>,
    /// The next packet starts anew (after a start, pause or flush): it is
    /// marked, and a first sync packet goes before it.
    fresh: bool,
    next_sync: Instant,
    phase: Phase,
    /// The position while nothing plays, in source frames.
    held: u64,
    title: String,
    artist: String,
    duration: Option<u64>,
    status: Arc<Mutex<Json>>,
    published: Option<(Instant, Phase)>,
}

impl Engine {
    fn take_decoded(&mut self) {
        while self.pending.len() < PENDING && !self.fed_done {
            match self.feed.packets.try_recv() {
                Ok(Fed::Audio(samples)) => {
                    let frames = (samples.len() / alac::CHANNELS) as u64;
                    self.pending.push_back((self.source_next, samples));
                    self.source_next += frames;
                }
                Ok(Fed::End) | Err(TryRecvError::Disconnected) => self.fed_done = true,
                Ok(Fed::Failed(e)) => {
                    self.fed_done = true;
                    self.feed_error = Some(e);
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }

    /// The RTP time playing at `now`.
    fn played(&self, now: Instant) -> Option<i64> {
        let (start, rtp) = self.anchor?;
        let after = now.saturating_duration_since(start).as_secs_f64();
        Some(rtp as i64 + (after * RATE) as i64 - i64::from(LATENCY))
    }

    /// When the packet at `rtp` is due to be sent.
    fn due(&self, rtp: u64) -> Option<Instant> {
        let (start, first) = self.anchor?;
        Some(start + Duration::from_secs_f64(rtp.saturating_sub(first) as f64 / RATE))
    }

    /// The source position right after the last packet sent.
    fn last_source(&self) -> u64 {
        match self.history.back() {
            Some(Sent {
                source,
                samples: Some(s),
                ..
            }) => source + (s.len() / alac::CHANNELS) as u64,
            Some(sent) => sent.source,
            None => self.held,
        }
    }

    /// The source position heard at `now`, in frames.
    fn position(&self, now: Instant) -> u64 {
        let (Phase::Playing, Some(played)) = (self.phase, self.played(now)) else {
            return self.held;
        };
        let heard = self.history.iter().rev().find(|s| s.rtp as i64 <= played);
        match heard {
            Some(sent) if sent.samples.is_some() => {
                sent.source + (played as u64 - sent.rtp).min(FRAMES)
            }
            Some(sent) => sent.source,
            None => self.history.front().map_or(self.held, |s| s.source),
        }
    }

    /// Tells buffered speakers that the next packet, due to be sent now,
    /// plays [LATENCY] later: the instant the sync packets give realtime
    /// speakers.
    fn anchor(&self, now: Instant) {
        let plays = ptp::time_at(now) + Duration::from_secs_f64(f64::from(LATENCY) / RATE);
        for speaker in &self.speakers {
            speaker.anchor(self.rtp_next as u32, plays);
        }
    }

    fn sync(&self, now: Instant, first: bool) {
        let Some(played) = self.played(now) else {
            return;
        };
        let packet = rtp::sync_packet(
            first,
            played as u32,
            rtp::ntp_at(now),
            (played + i64::from(LATENCY)) as u32,
        );
        for speaker in &self.speakers {
            speaker.sync(&packet);
        }
    }

    /// Starts sending from `now`: what is sent now plays [LATENCY] later.
    fn begin(&mut self, now: Instant) {
        self.anchor = Some((now, self.rtp_next));
        self.fresh = true;
        self.next_sync = now + SYNC_EVERY;
        self.phase = Phase::Playing;
        self.anchor(now);
        let at = self.pending.front().map_or(self.held, |p| p.0);
        let rtp = self.rtp_next as u32;
        for speaker in &self.speakers {
            if !self.title.is_empty() {
                speaker.metadata(rtp, &self.title, &self.artist);
            }
            if let Some(length) = self.duration {
                let start = rtp.wrapping_sub(at as u32);
                speaker.progress(start, rtp, start.wrapping_add(length as u32));
            }
        }
    }

    fn send_due(&mut self, now: Instant) {
        if self.fresh {
            self.sync(now, true);
        }
        while let Some(due) = self.due(self.rtp_next) {
            if due > now {
                break;
            }
            let (source, samples) = match self.pending.pop_front() {
                Some((source, samples)) => (source, Some(samples)),
                // The decoder is behind: silence keeps the speakers going.
                None if !self.fed_done => (self.last_source(), None),
                None => break,
            };
            let frame = alac::encode(samples.as_deref().unwrap_or(&[]));
            let header = rtp::Header {
                marker: self.fresh,
                seq: self.seq,
                timestamp: self.rtp_next as u32,
                ssrc: self.ssrc,
            };
            for speaker in &self.speakers {
                speaker.send(header, self.counter, &frame);
            }
            self.fresh = false;
            self.counter += 1;
            self.seq = self.seq.wrapping_add(1);
            self.history.push_back(Sent {
                rtp: self.rtp_next,
                source,
                samples,
            });
            self.rtp_next += FRAMES;
        }
        if now >= self.next_sync {
            self.sync(now, false);
            self.next_sync += SYNC_EVERY;
            if self.next_sync < now {
                self.next_sync = now + SYNC_EVERY;
            }
        }
        let played = self.played(now).unwrap_or(0);
        while self.history.len() > HISTORY
            || self
                .history
                .front()
                .is_some_and(|s| ((s.rtp + FRAMES + u64::from(alac::RATE)) as i64) < played)
        {
            self.history.pop_front();
        }
    }

    /// Asks every speaker to drop what it holds and waits for their answers.
    fn flush(&mut self) {
        let waits: Vec<Receiver<()>> = self
            .speakers
            .iter()
            .map(|s| s.flush(self.seq, self.rtp_next as u32, self.counter))
            .collect();
        wait_all(waits);
        self.anchor = None;
        self.fresh = true;
    }

    fn pause(&mut self, now: Instant) {
        match self.phase {
            Phase::Playing => {
                let heard = self.position(now);
                let played = self.played(now).unwrap_or(i64::MAX);
                // What the speakers held and did not play yet is sent again
                // on resuming.
                while let Some(last) = self.history.back() {
                    if ((last.rtp + FRAMES) as i64) <= played {
                        break;
                    }
                    if let Some(sent) = self.history.pop_back()
                        && let Some(samples) = sent.samples
                    {
                        self.pending.push_front((sent.source, samples));
                    }
                }
                self.history.clear();
                self.held = self.pending.front().map_or(heard, |p| p.0.min(heard));
                self.flush();
                self.phase = Phase::Paused;
            }
            Phase::Loading => self.phase = Phase::Paused,
            Phase::Paused | Phase::Ended => {}
        }
    }

    fn seek(&mut self, feed: Feed, skip: u64) {
        self.feed = feed;
        self.fed_done = false;
        self.feed_error = None;
        self.pending.clear();
        self.history.clear();
        self.source_next = skip;
        self.held = skip;
        self.flush();
        self.phase = Phase::Loading;
    }

    fn volume(&mut self, receiver: Option<&str>, level: f64) {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match receiver {
            None => self.master = level,
            Some(id) => {
                for (speaker, l) in self.speakers.iter().zip(self.levels.iter_mut()) {
                    if speaker.id == id {
                        *l = level;
                    }
                }
            }
        }
        for (speaker, l) in self.speakers.iter().zip(&self.levels) {
            if receiver.is_none_or(|id| speaker.id == id) {
                speaker.volume(l * self.master);
            }
        }
    }

    fn step(&mut self, now: Instant) {
        self.take_decoded();
        if self.phase == Phase::Loading {
            if self.pending.len() >= START_PACKETS || (self.fed_done && !self.pending.is_empty()) {
                self.begin(now);
            } else if self.fed_done {
                self.phase = Phase::Ended;
            }
        }
        match self.phase {
            Phase::Playing => {
                self.send_due(now);
                let finished = self.fed_done
                    && self.pending.is_empty()
                    && self.played(now).is_some_and(|p| p >= self.rtp_next as i64);
                if finished {
                    self.held = self.last_source();
                    self.anchor = None;
                    self.phase = Phase::Ended;
                }
            }
            Phase::Loading | Phase::Paused | Phase::Ended => {}
        }
        if self.speakers.iter().all(|s| s.error().is_some()) {
            self.phase = Phase::Ended;
        }
    }

    /// How long to sleep before the next step.
    fn wait(&self, now: Instant) -> Duration {
        let wait = match self.phase {
            Phase::Playing if !self.pending.is_empty() || !self.fed_done => {
                let due = self.due(self.rtp_next).unwrap_or(now);
                due.min(self.next_sync).saturating_duration_since(now)
            }
            Phase::Playing | Phase::Loading => Duration::from_millis(10),
            Phase::Paused | Phase::Ended => STATUS_EVERY,
        };
        wait.min(Duration::from_millis(50))
    }

    fn publish(&mut self, now: Instant) {
        if let Some((at, phase)) = self.published
            && phase == self.phase
            && now.duration_since(at) < STATUS_EVERY
        {
            return;
        }
        self.published = Some((now, self.phase));
        let audible = self
            .anchor
            .is_some_and(|(_, first)| self.played(now).is_some_and(|p| p >= first as i64));
        let state = match self.phase {
            Phase::Playing if audible => "playing",
            Phase::Playing | Phase::Loading => "loading",
            Phase::Paused => "paused",
            Phase::Ended => "ended",
        };
        let receivers: Vec<Json> = self
            .speakers
            .iter()
            .zip(&self.levels)
            .map(|(s, level)| {
                json!({
                    "id": s.id,
                    "name": s.name,
                    "volume": level,
                    "stream": s.stream.name(),
                    "timing": s.stream.timing(),
                    "error": s.error(),
                })
            })
            .collect();
        let error = self.feed_error.clone().or_else(|| {
            self.speakers
                .iter()
                .all(|s| s.error().is_some())
                .then(|| "every speaker stopped".to_string())
        });
        let value = json!({
            "state": state,
            "position": self.position(now) as f64 / RATE,
            "master": self.master,
            "receivers": receivers,
            "error": error,
        });
        *self.status.lock().expect("lock poisoned by a panic") = value;
    }

    fn run(mut self, inbox: Receiver<Control>) {
        loop {
            let now = Instant::now();
            self.step(now);
            self.publish(now);
            let control = match inbox.recv_timeout(self.wait(now)) {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => Control::Stop,
            };
            let now = Instant::now();
            match control {
                Control::Pause => self.pause(now),
                Control::Resume if self.phase == Phase::Paused => self.phase = Phase::Loading,
                Control::Resume => {}
                Control::Seek(feed, skip) => self.seek(feed, skip),
                Control::Volume(receiver, level) => self.volume(receiver.as_deref(), level),
                Control::Stop => break,
            }
            self.published = None;
        }
        let waits: Vec<Receiver<()>> = self.speakers.iter().map(Speaker::teardown).collect();
        wait_all(waits);
    }
}

/// Waits for every answer, [ANSWER_WAIT] at most in all.
fn wait_all(waits: Vec<Receiver<()>>) {
    let deadline = Instant::now() + ANSWER_WAIT;
    for wait in waits {
        let _ = wait.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    }
}

/// A group playing: the engine's thread, how to steer it and what it says.
struct Group {
    control: Sender<Control>,
    status: Arc<Mutex<Json>>,
    thread: Option<JoinHandle<()>>,
    timing: Arc<AtomicBool>,
    /// The PTP master, while buffered speakers play.
    ptp: Option<Arc<Master>>,
}

impl Group {
    fn stop(&mut self) {
        let _ = self.control.send(Control::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.timing.store(true, Ordering::Relaxed);
        self.ptp = None;
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.stop();
    }
}

fn groups() -> &'static Mutex<HashMap<u64, Group>> {
    static GROUPS: OnceLock<Mutex<HashMap<u64, Group>>> = OnceLock::new();
    GROUPS.get_or_init(Default::default)
}

fn next_id() -> u64 {
    static ID: AtomicU64 = AtomicU64::new(1);
    ID.fetch_add(1, Ordering::Relaxed)
}

fn random_u32() -> u32 {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    u32::from_be_bytes(b)
}

/// A speaker to connect: where, who and how loud.
struct Target {
    id: String,
    name: String,
    address: SocketAddr,
    auth: Auth,
    volume: f64,
    features: Option<u64>,
    stream: Stream,
}

/// The speakers that answered, with their own volume, and why the others
/// did not, by id.
struct Connected {
    speakers: Vec<Speaker>,
    levels: Vec<f64>,
    failed: Vec<(String, String)>,
}

/// Connects to every target at once.
fn connect_all(targets: Vec<Target>, setup: &Setup, master: f64) -> Connected {
    let results: Vec<(String, Result<Speaker, String>, f64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = targets
            .into_iter()
            .map(|t| {
                scope.spawn(move || {
                    let connected = Speaker::connect(
                        t.id.clone(),
                        t.name.clone(),
                        t.address,
                        &t.auth,
                        setup,
                        t.volume * master,
                        t.stream,
                        t.features,
                    );
                    (t.id, connected, t.volume)
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut out = Connected {
        speakers: Vec::new(),
        levels: Vec::new(),
        failed: Vec::new(),
    };
    for (id, result, volume) in results {
        match result {
            Ok(s) => {
                out.speakers.push(s);
                out.levels.push(volume);
            }
            Err(e) => out.failed.push((id, e)),
        }
    }
    out
}

/// Starts a group on the speakers of `ask` with the sound `feed` gives;
/// blocks while the speakers are set up.
fn start_with(ask: StartAsk, feed: Feed) -> Result<Json, String> {
    start_on(ask, feed, Ports::STANDARD)
}

/// [start_with], with the PTP master on `ports`.
fn start_on(ask: StartAsk, feed: Feed, ports: Ports) -> Result<Json, String> {
    if ask.receivers.is_empty() {
        return Err("no speaker chosen".into());
    }
    if ask.receivers.len() > MAX_SPEAKERS {
        return Err(format!("at most {MAX_SPEAKERS} speakers play together"));
    }
    let mut targets = Vec::new();
    for r in ask.receivers {
        let auth = match r.credentials.as_deref() {
            Some(c) => Auth::Paired(Credentials::parse(c).ok_or("unreadable credentials")?),
            None => Auth::Transient,
        };
        targets.push(Target {
            address: r
                .address
                .parse()
                .map_err(|_| format!("not an address: {}", r.address))?,
            name: if r.name.is_empty() {
                r.id.clone()
            } else {
                r.name
            },
            id: r.id,
            auth,
            volume: if r.volume.is_finite() {
                r.volume.clamp(0.0, 1.0)
            } else {
                1.0
            },
            features: r.features.map(|f| f as u64),
            stream: Stream::Realtime,
        });
    }
    // The PTP master runs only for speakers that want buffered audio; when
    // its ports cannot be bound they all fall back to realtime audio.
    // LUMTUB_AIRPLAY_REALTIME keeps every speaker on realtime audio.
    let realtime_only = std::env::var_os("LUMTUB_AIRPLAY_REALTIME").is_some();
    let peers: Vec<IpAddr> = targets
        .iter()
        .filter(|t| buffered::wants_buffered(t.features) && t.address.is_ipv4())
        .map(|t| t.address.ip())
        .collect();
    let (master_clock, ptp_error) = if peers.is_empty() || realtime_only {
        (None, None)
    } else {
        match Master::shared(ports, &peers) {
            Ok(m) => (Some(m), None),
            Err(e) => {
                let why = format!(
                    "no PTP clock (ports {}/{}: {e}); buffered speakers get realtime audio",
                    ports.local_event, ports.local_general
                );
                eprintln!("lumtub: AirPlay: {why}");
                (None, Some(why))
            }
        }
    };
    for t in &mut targets {
        t.stream = buffered::choose(
            t.features.filter(|_| !realtime_only),
            master_clock.is_some(),
            t.address.is_ipv4(),
        );
    }
    let master = if ask.master.is_finite() {
        ask.master.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let timing = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("no timing port: {e}"))?;
    let timing_port = timing.local_addr().map_err(|e| e.to_string())?.port();
    let timing_stop = Arc::new(AtomicBool::new(false));
    let flag = timing_stop.clone();
    std::thread::Builder::new()
        .name("lumtub-airplay-timing".into())
        .spawn(move || rtp::answer_timing(timing, flag))
        .map_err(|e| e.to_string())?;
    let setup = Setup {
        timing_port,
        group: super::speaker::uuid(),
        seq: random_u32() as u16,
        rtp: random_u32(),
        ptp: master_clock.as_ref().map(|m| Ptp {
            clock: m.clock,
            sender: super::speaker::uuid(),
            peers: peers.clone(),
        }),
    };
    let Connected {
        speakers,
        levels,
        failed,
    } = connect_all(targets, &setup, master);
    if speakers.is_empty() {
        timing_stop.store(true, Ordering::Relaxed);
        return Err(failed
            .first()
            .map(|(_, e)| e.clone())
            .unwrap_or_else(|| "no speaker answered".into()));
    }
    let status = Arc::new(Mutex::new(json!({ "state": "loading", "position": 0.0 })));
    let skip = frames_of_ms(ask.skip_ms);
    let engine = Engine {
        speakers,
        levels,
        master,
        feed,
        fed_done: false,
        feed_error: None,
        pending: VecDeque::new(),
        source_next: skip,
        history: VecDeque::new(),
        seq: setup.seq,
        rtp_next: u64::from(setup.rtp),
        counter: 0,
        ssrc: random_u32(),
        anchor: None,
        fresh: true,
        next_sync: Instant::now(),
        phase: Phase::Loading,
        held: skip,
        title: ask.title,
        artist: ask.artist,
        duration: ask.duration_ms.map(frames_of_ms),
        status: status.clone(),
        published: None,
    };
    let (control, inbox) = channel();
    let thread = std::thread::Builder::new()
        .name("lumtub-airplay-audio".into())
        .spawn(move || engine.run(inbox))
        .map_err(|e| e.to_string())?;
    let id = next_id();
    // One group plays at a time, as one cast does.
    let old: Vec<Group> = {
        let mut all = groups().lock().expect("lock poisoned by a panic");
        let old = all.drain().map(|(_, g)| g).collect();
        all.insert(
            id,
            Group {
                control,
                status,
                thread: Some(thread),
                timing: timing_stop,
                ptp: master_clock,
            },
        );
        old
    };
    drop(old);
    let failed: Vec<Json> = failed
        .into_iter()
        .map(|(id, error)| json!({ "id": id, "error": error }))
        .collect();
    Ok(json!({ "session": id, "failed": failed, "ptpError": ptp_error }))
}

fn start(ask: &str) -> Result<Json, String> {
    let ask: StartAsk = serde_json::from_str(ask).map_err(|e| e.to_string())?;
    let feed = Feed::http(&ask.url, frames_of_ms(ask.skip_ms))?;
    start_with(ask, feed)
}

fn steer(session: u64, control: Control) -> bool {
    groups()
        .lock()
        .expect("lock poisoned by a panic")
        .get(&session)
        .is_some_and(|g| g.control.send(control).is_ok())
}

fn seek(session: u64, ask: &str) -> Result<Json, String> {
    let ask: SeekAsk = serde_json::from_str(ask).map_err(|e| e.to_string())?;
    let skip = frames_of_ms(ask.skip_ms);
    let feed = Feed::http(&ask.url, skip)?;
    if steer(session, Control::Seek(feed, skip)) {
        Ok(json!({}))
    } else {
        Err("no such session".into())
    }
}

fn status(session: u64) -> Json {
    match groups()
        .lock()
        .expect("lock poisoned by a panic")
        .get(&session)
    {
        Some(g) => g.status.lock().expect("lock poisoned by a panic").clone(),
        None => json!({ "error": "no such session" }),
    }
}

fn stop(session: u64) {
    let group = groups()
        .lock()
        .expect("lock poisoned by a panic")
        .remove(&session);
    drop(group);
}

fn answer(result: Result<Json, String>) -> *mut std::os::raw::c_char {
    crate::taste::give_json(&result.unwrap_or_else(|error| json!({ "error": error })))
}

/// Starts playing the sound at an address on AirPlay 2 speakers, given as
/// JSON: `receivers` (each `id`, `name`, `address` as `ip:port`, optional
/// `credentials` from PIN pairing, `volume` 0 to 1 and `features`, the
/// feature bits that choose its stream), `url` (plain HTTP, as the cast
/// server serves it), `skipMs`, `title`, `artist`, `durationMs` and
/// `master`. Answers `session`, the speakers that `failed` and
/// `ptpError` when buffered speakers fell back to realtime audio, or
/// `error` when none could play. Blocks while the speakers
/// are set up. Free the answer with `lumtub_string_free`.
///
/// # Safety
/// [json] points at [len] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_airplay_audio_start(
    json: *const u8,
    len: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, as this function requires.
    answer(start(unsafe { crate::taste::text(json, len) }))
}

/// Plays another address (`url`, `skipMs` in JSON) on the speakers of
/// [session], as after a seek: the speakers drop what they hold.
///
/// # Safety
/// [json] points at [len] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_airplay_audio_seek(
    session: u64,
    json: *const u8,
    len: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, as this function requires.
    answer(seek(session, unsafe { crate::taste::text(json, len) }))
}

/// Pauses [session]; false when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_airplay_audio_pause(session: u64) -> bool {
    steer(session, Control::Pause)
}

/// Resumes [session] where it paused; false when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_airplay_audio_resume(session: u64) -> bool {
    steer(session, Control::Resume)
}

/// Sets a volume of [session] from JSON: `volume` 0 to 1 for the speaker
/// `receiver`, or for all (the master volume) when `receiver` is null.
///
/// # Safety
/// [json] points at [len] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_airplay_audio_volume(
    session: u64,
    json: *const u8,
    len: usize,
) -> bool {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, as this function requires.
    let text = unsafe { crate::taste::text(json, len) };
    match serde_json::from_str::<VolumeAsk>(text) {
        Ok(ask) => steer(session, Control::Volume(ask.receiver, ask.volume)),
        Err(_) => false,
    }
}

/// Stops [session] and ends each speaker's session; blocks a few seconds
/// at most.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_airplay_audio_stop(session: u64) {
    stop(session);
}

/// What [session] is doing, as JSON: `state` (loading, playing, paused or
/// ended), `position` in seconds of the address played, `master`, each of
/// the `receivers` with its `volume`, `stream` (realtime or buffered),
/// `timing` (NTP or PTP) and `error`, and `error`.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_airplay_audio_status(session: u64) -> *mut std::os::raw::c_char {
    crate::taste::give_json(&status(session))
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
