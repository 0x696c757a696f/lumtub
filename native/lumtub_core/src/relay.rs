//! A loopback HTTP server libmpv reads YouTube streams through. YouTube
//! throttles a request for more than about 10 MB of a stream to a crawl,
//! and libmpv asks for the whole rest of the file at once; the relay
//! answers each libmpv request by fetching the stream in smaller pieces
//! with YouTube's own `range` parameter, as yt-dlp and the YouTube website
//! do. Only addresses the app registered are served, only on 127.0.0.1.
//!
//! Every connection runs on its own thread, so the stream's bytes never
//! pass through Dart. TLS is the operating system's (SChannel on Windows)
//! unless another certificate list was chosen (see [crate::roots]).

use crate::loopback::Loopback;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::raw::c_char;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Bytes fetched from YouTube per request.
pub const CHUNK: u64 = 9 << 20;
/// Registered streams kept; older ones stop being served.
const KEEP: usize = 16;
/// Log lines kept until the app reads them.
const LOG_KEEP: usize = 200;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub url: String,
    pub size: u64,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub mime: Option<String>,
    /// `http://host:port` to fetch through, none for a direct connection.
    #[serde(default)]
    pub proxy: Option<String>,
    /// Bytes fetched from YouTube per request.
    #[serde(default = "chunk")]
    pub chunk: u64,
    /// For a live stream's picture or sound, the name it shares with the
    /// other: it is served as it grows, a fragment at a time, and both
    /// start at the same fragment (see [crate::relay_live]).
    #[serde(default)]
    pub live: Option<String>,
    /// An HLS playlist, or a part one named (see [crate::relay_hls]).
    #[serde(default)]
    pub hls: crate::relay_hls::Hls,
    /// A finished live stream YouTube still serves fragment by fragment
    /// (`&sq=N` of [Target::url]): served as an HLS playlist of them, so
    /// it can be seeked (see [crate::relay_hls::fragment_playlist]).
    #[serde(default)]
    pub fragments: Option<crate::relay_hls::Fragments>,
}

fn chunk() -> u64 {
    CHUNK
}

#[derive(Default)]
struct Shared {
    targets: HashMap<String, Target>,
    order: VecDeque<String>,
    log: VecDeque<String>,
    /// The fragment each live pair starts at, by its shared name.
    live_starts: VecDeque<(String, u64)>,
    /// What HLS playlists named, by token, and each address's token, so a
    /// playlist fetched again names the same ones.
    parts: HashMap<String, Target>,
    part_tokens: HashMap<String, String>,
    /// Tokens from least to most recently named, each with the stamp it
    /// was named with; an entry whose stamp is no longer the token's own
    /// in `part_stamps` was named again later and is skipped.
    part_order: VecDeque<(String, u64)>,
    part_stamps: HashMap<String, u64>,
    part_stamp: u64,
}

pub struct Relay {
    listener: Arc<Loopback>,
    shared: Arc<Mutex<Shared>>,
}

/// What the relay reads from YouTube: the reply's status and body.
/// Status, newest fragment number, body.
type LiveReply = Result<(u16, Option<u64>, Box<dyn Read + Send>), String>;

pub trait Fetch: Send + Sync {
    fn get(&self, target: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String>;

    /// [Fetch::get], with the newest fragment of a live stream YouTube
    /// names in `x-head-seqnum`.
    fn get_live(&self, target: &Target, url: &str) -> LiveReply {
        self.get(target, url)
            .map(|(status, body)| (status, None, body))
    }
}

/// HTTP with the app's TLS, one client per proxy and certificate list.
#[derive(Default)]
pub struct Web {
    clients: Mutex<HashMap<(Option<String>, crate::tls::Tls), reqwest::Client>>,
    /// The [crate::netwatch::generation] the clients were made on.
    network: AtomicU64,
}

/// How long YouTube may take to start answering.
const ANSWER_WAIT: Duration = Duration::from_secs(20);

impl Web {
    fn client(&self, proxy: &Option<String>) -> Result<reqwest::Client, String> {
        let tls = crate::tls::current();
        let key = (proxy.clone(), tls);
        let mut clients = self.clients.lock().expect("lock poisoned by a panic");
        // A new network: the pools hold connections over the old route.
        let network = crate::netwatch::generation();
        if self.network.swap(network, Ordering::AcqRel) != network {
            clients.clear();
        }
        if let Some(client) = clients.get(&key) {
            return Ok(client.clone());
        }
        let mut builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(120))
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .http2_adaptive_window(true)
            // Stream bytes are not compressed; asking for them as they are
            // keeps every range exactly as long as the request said.
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .redirect(crate::redirect::policy())
            // Encrypted DNS, when it is on, finds YouTube's stream servers too.
            .dns_resolver(Arc::new(crate::dns::LiveResolver));
        builder = match proxy {
            Some(p) => builder.proxy(reqwest::Proxy::all(p).map_err(|e| e.to_string())?),
            None => builder.no_proxy(),
        };
        // The system's certificate store unless another list was chosen, as
        // libmpv and the rest of the app: a proxy or security tool that
        // inspects HTTPS installs its own root there.
        let client = crate::tls::apply(builder, tls)
            .build()
            .map_err(|e| e.to_string())?;
        // One per proxy and security setting in use; settings changed back
        // and forth would otherwise keep a connection pool for each.
        if clients.len() >= 4 {
            clients.clear();
        }
        clients.insert(key, client.clone());
        Ok(client)
    }
}

impl Fetch for Web {
    fn get(&self, target: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String> {
        self.get_live(target, url)
            .map(|(status, _, body)| (status, body))
    }

    /// Read from the backup of a server that failed, and from the backup
    /// at once when this one answers 5xx or not at all (see [crate::backup]).
    fn get_live(&self, target: &Target, url: &str) -> LiveReply {
        with_backup(url, |url| self.ask(target, url))
    }
}

/// Asks [url] through `ask`, on the backup of its server while that server
/// is passed over. A server is passed over only once its backup served the
/// request; a backup that stops serving (a live stream's backup can answer
/// 400 to its addresses) is left again when the server itself serves.
pub(crate) fn with_backup(url: &str, ask: impl Fn(&str) -> LiveReply) -> LiveReply {
    let steered = crate::backup::steer(url);
    let answer = ask(&steered);
    let status = answer.as_ref().ok().map(|(status, _, _)| *status);
    if steered != url {
        if crate::backup::served(status) {
            return answer;
        }
        // The backup does not serve this address; the server it stands in
        // for may again (its failure may have been the device's network,
        // cut while the app was suspended).
        if let Ok(reply) = ask(url)
            && crate::backup::served(Some(reply.0))
        {
            crate::backup::restore(url, &format!("{status:?}"));
            return Ok(reply);
        }
        return answer;
    }
    if crate::backup::worth_backup(status)
        && let Some(other) = crate::backup::backup(url)
        && let Ok(reply) = ask(&other)
        && crate::backup::served(Some(reply.0))
    {
        let why = match &answer {
            Ok((status, _, _)) => format!("HTTP {status}"),
            Err(e) => e.clone(),
        };
        crate::backup::avoid(url, &other, &why);
        return Ok(reply);
    }
    answer
}

impl Web {
    fn ask(&self, target: &Target, url: &str) -> LiveReply {
        let client = self.client(&target.proxy)?;
        let mut request = client.get(url);
        if let Some(ua) = &target.user_agent {
            request = request.header("User-Agent", ua);
        }
        let reply = crate::http::runtime()
            .block_on(async { tokio::time::timeout(ANSWER_WAIT, request.send()).await })
            .map_err(|_| "no answer in 20 s".to_string())?
            .map_err(|e| e.to_string())?;
        let status = reply.status().as_u16();
        if matches!(status, 200 | 206) {
            let header = |name: &str| reply.headers().get(name).and_then(|v| v.to_str().ok());
            if let Some(why) = misfit(
                url,
                header("content-type"),
                header("content-length").and_then(|v| v.trim().parse().ok()),
            ) {
                return Err(why);
            }
        }
        let head = reply
            .headers()
            .get("x-head-seqnum")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok());
        Ok((
            status,
            head,
            Box::new(Reply {
                reply,
                piece: bytes::Bytes::new(),
                network: crate::netwatch::generation(),
            }),
        ))
    }
}

/// Why a 200 or 206 reply from a googlevideo media address cannot be the
/// bytes asked for: a text page
/// (googlevideo's error documents) instead of media, or more bytes than the
/// `range` in [url] covers, which means the range was ignored and the body
/// starts at the beginning of the file.
pub(crate) fn misfit(url: &str, kind: Option<&str>, length: Option<u64>) -> Option<String> {
    // Playlists and other pages are text by nature; only media addresses
    // are judged.
    if !url.contains("/videoplayback") {
        return None;
    }
    if let Some(kind) = kind {
        let kind = kind.trim().to_ascii_lowercase();
        if kind.starts_with("text/") || kind.starts_with("application/json") {
            return Some(format!(
                "YouTube answered with a page ({kind}) instead of media"
            ));
        }
    }
    let wanted = query(url, "range").and_then(|range| {
        let (from, to) = range.split_once('-')?;
        let (from, to): (u64, u64) = (from.parse().ok()?, to.parse().ok()?);
        to.checked_sub(from).map(|n| n + 1)
    })?;
    match length {
        Some(length) if length > wanted => Some(format!(
            "YouTube sent {length} bytes for a range of {wanted}"
        )),
        _ => None,
    }
}

/// A reply's body, read on the calling thread a network piece at a time.
struct Reply {
    reply: reqwest::Response,
    piece: bytes::Bytes,
    /// The network the reply came over; a read gives up once it changed.
    network: u64,
}

/// How often a waiting read looks whether the network changed.
const NETWORK_CHECK: Duration = Duration::from_secs(1);

impl Read for Reply {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        while self.piece.is_empty() {
            // Not ready within the check: nothing of the body is lost, the
            // next call waits for the same piece.
            let next = crate::http::runtime()
                .block_on(async { tokio::time::timeout(NETWORK_CHECK, self.reply.chunk()).await });
            match next {
                Ok(Ok(Some(piece))) => self.piece = piece,
                Ok(Ok(None)) => return Ok(0),
                Ok(Err(e)) => return Err(std::io::Error::other(e)),
                Err(_) if crate::netwatch::generation() != self.network => {
                    return Err(std::io::Error::other("the network changed"));
                }
                Err(_) => {}
            }
        }
        let n = buffer.len().min(self.piece.len());
        buffer[..n].copy_from_slice(&self.piece[..n]);
        self.piece = self.piece.slice(n..);
        Ok(n)
    }
}

impl Relay {
    /// Listens on a random loopback port, and again when the system takes
    /// the socket away (see [Loopback]).
    pub fn start(fetch: Arc<dyn Fetch>) -> std::io::Result<Relay> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let open = Arc::new(AtomicUsize::new(0));
        let serving = shared.clone();
        let logged = Arc::downgrade(&shared);
        let listener = Loopback::start(
            "relay",
            Box::new(move |client| {
                // libmpv keeps a few connections; anything past the cap is
                // another local program, turned away.
                if open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                    return;
                }
                open.fetch_add(1, Ordering::Relaxed);
                let shared = serving.clone();
                let fetch = fetch.clone();
                let done = open.clone();
                let spawned = std::thread::Builder::new()
                    .name("relay-client".into())
                    .spawn(move || {
                        serve(client, &shared, fetch.as_ref());
                        done.fetch_sub(1, Ordering::Relaxed);
                    });
                if spawned.is_err() {
                    open.fetch_sub(1, Ordering::Relaxed);
                }
            }),
            Box::new(move |line| {
                if let Some(shared) = logged.upgrade() {
                    log(&shared, line);
                }
            }),
        )?;
        Ok(Relay { listener, shared })
    }

    /// The port, listening again first when the socket was taken away.
    pub fn port(&self) -> u16 {
        self.listener.ensure()
    }

    /// A loopback address that serves [target], or none when its size is
    /// unknown (it is needed for seeking).
    pub fn register(&self, mut target: Target) -> Option<String> {
        if (target.size == 0
            && target.live.is_none()
            && target.hls == crate::relay_hls::Hls::No
            && target.fragments.is_none())
            || target.url.is_empty()
            || target.chunk == 0
        {
            return None;
        }
        if target.mime.is_none() {
            target.mime = query(&target.url, "mime");
        }
        // The type goes into a reply's header as it is: one that is not a
        // plain media type is dropped, so it cannot add lines to the header.
        target.mime = target.mime.filter(|mime| is_media_type(mime));
        let token = token(&target.url);
        let mut shared = self.shared.lock().expect("lock poisoned by a panic");
        shared.targets.insert(token.clone(), target);
        shared.order.push_back(token.clone());
        while shared.order.len() > KEEP {
            if let Some(old) = shared.order.pop_front() {
                shared.targets.remove(&old);
            }
        }
        drop(shared);
        Some(format!("http://127.0.0.1:{}/{}", self.port(), token))
    }

    /// The log lines since the last call.
    pub fn take_log(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .shared
            .lock()
            .expect("lock poisoned by a panic")
            .log
            .drain(..)
            .collect();
        lines.extend(crate::backup::take_log());
        lines.extend(crate::netwatch::take_log());
        lines
    }
}

/// Addresses HLS playlists named that are kept; a live stream's
/// playlists name a few new segments every few seconds.
const PARTS_KEPT: usize = 4096;

/// The loopback address on [port] that serves [part], an address an HLS
/// playlist named; the same one each time the playlist names it.
fn register_part(shared: &Mutex<Shared>, port: u16, part: Target) -> String {
    let mut shared = shared.lock().expect("lock poisoned by a panic");
    let shared = &mut *shared;
    let key = format!("{:?} {}", part.hls, part.url);
    let token = match shared.part_tokens.get(&key) {
        Some(token) if shared.parts.contains_key(token) => token.clone(),
        _ => {
            let token = token(&part.url);
            shared.parts.insert(token.clone(), part);
            shared.part_tokens.insert(key, token.clone());
            token
        }
    };
    // Named again, it goes to the back: a live variant playlist a master
    // named once stays while its segments come and go.
    shared.part_stamp += 1;
    shared.part_stamps.insert(token.clone(), shared.part_stamp);
    shared
        .part_order
        .push_back((token.clone(), shared.part_stamp));
    while shared.parts.len() > PARTS_KEPT {
        let Some((old, stamp)) = shared.part_order.pop_front() else {
            break;
        };
        if shared.part_stamps.get(&old) != Some(&stamp) {
            continue;
        }
        shared.part_stamps.remove(&old);
        if let Some(gone) = shared.parts.remove(&old) {
            shared
                .part_tokens
                .remove(&format!("{:?} {}", gone.hls, gone.url));
        }
    }
    // Skipped entries are dropped in one pass once they are as many as
    // the kept ones, so each registration costs O(1) amortised.
    if shared.part_order.len() > 2 * PARTS_KEPT {
        let stamps = &shared.part_stamps;
        shared
            .part_order
            .retain(|(token, stamp)| stamps.get(token) == Some(stamp));
    }
    format!("http://127.0.0.1:{port}/{token}")
}

/// The fragment the live pair [pair] starts at: [behind] fragments before
/// the newest, [head], for whichever of its streams asks first.
fn live_start(shared: &Mutex<Shared>, pair: &str, head: u64, behind: &dyn Fn() -> u64) -> u64 {
    let known = |shared: &Shared| {
        shared
            .live_starts
            .iter()
            .find(|(name, _)| name == pair)
            .map(|(_, start)| *start)
    };
    if let Some(start) = known(&shared.lock().expect("lock poisoned by a panic")) {
        return start;
    }
    // Measured unlocked, as it asks YouTube; the other stream may have
    // started meanwhile, and then its start stands.
    let start = head.saturating_sub(behind());
    let mut shared = shared.lock().expect("lock poisoned by a panic");
    if let Some(start) = known(&shared) {
        return start;
    }
    shared.live_starts.push_back((pair.to_string(), start));
    while shared.live_starts.len() > KEEP {
        shared.live_starts.pop_front();
    }
    start
}

fn log(shared: &Mutex<Shared>, line: String) {
    let mut shared = shared.lock().expect("lock poisoned by a panic");
    if shared.log.len() >= LOG_KEEP {
        shared.log.pop_front();
    }
    shared.log.push_back(line);
}

/// A path no other program on this computer can guess: 128 random bits,
/// so the relay serves only what the app itself registered. Without the
/// system's randomness it falls back to a hash of the time and [url].
fn token(url: &str) -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let mut hash = Sha256::new();
        hash.update(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
                .to_le_bytes(),
        );
        hash.update(COUNT.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        hash.update(std::process::id().to_le_bytes());
        hash.update(url.as_bytes());
        bytes.copy_from_slice(&hash.finalize()[..16]);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The value of [name] in [url]'s query, percent-decoded.
/// Whether [text] is a plain media type such as `video/mp4` or
/// `audio/webm; codecs="opus"`: at most 128 visible ASCII characters and
/// spaces, so nothing that could end a header line.
fn is_media_type(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text.contains('/')
        && text.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
}

pub(crate) fn query(url: &str, name: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next()?;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then(|| decode(value))
    })
}

pub(crate) fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => match std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(b) => {
                    out.push(b);
                    i += 3;
                    continue;
                }
                None => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a `Range` header asks for out of a stream's bytes.
#[derive(Debug, PartialEq)]
pub enum Range {
    Whole,
    /// The first and last byte.
    Part(u64, u64),
    Unsatisfiable,
}

pub fn byte_range(header: Option<&str>, size: u64) -> Range {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return Range::Whole;
    };
    let Some((from, to)) = spec.split_once('-') else {
        return Range::Whole;
    };
    if !from.chars().all(|c| c.is_ascii_digit()) || !to.chars().all(|c| c.is_ascii_digit()) {
        return Range::Whole;
    }
    let from: Option<u64> = from.parse().ok();
    let to: Option<u64> = to.parse().ok();
    let (start, end) = match (from, to) {
        (None, Some(suffix)) => (size.saturating_sub(suffix), size - 1),
        (start, to) => (start.unwrap_or(0), to.map_or(size - 1, |t| t.min(size - 1))),
    };
    if start >= size || start > end {
        Range::Unsatisfiable
    } else {
        Range::Part(start, end)
    }
}

/// Answers the requests on one connection from libmpv, then closes it
/// gracefully: Windows resets a connection closed with bytes still unread,
/// and a reset can discard the end of the reply on its way to libmpv.
fn serve(client: TcpStream, shared: &Mutex<Shared>, fetch: &dyn Fetch) {
    let _ = client.set_nodelay(true);
    // A connection left idle that long holds a place under the cap; libmpv
    // simply opens another when it needs one.
    let _ = client.set_read_timeout(Some(IDLE_TIMEOUT));
    let Ok(mut writer) = client.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(client);
    answer(&mut reader, &mut writer, shared, fetch);
    let _ = writer.flush();
    let _ = writer.shutdown(Shutdown::Write);
    let _ = reader
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(2)));
    let mut rest = [0u8; 4096];
    while matches!(reader.read(&mut rest), Ok(n) if n > 0) {}
}

fn answer(
    reader: &mut BufReader<TcpStream>,
    writer: &mut TcpStream,
    shared: &Mutex<Shared>,
    fetch: &dyn Fetch,
) {
    let mut buffer = vec![0u8; 256 << 10];
    let mut first = true;
    loop {
        // The first request has to come soon and whole: a connection that
        // only holds a place under the cap is let go. Between requests
        // libmpv may wait long.
        let ask = if first {
            read_request_within(reader, Some(FIRST_HEAD))
        } else {
            read_request(reader)
        };
        let Some((method, path, headers)) = ask else {
            return;
        };
        if first {
            first = false;
            let _ = reader.get_ref().set_read_timeout(Some(IDLE_TIMEOUT));
        }
        let keep_open = !headers
            .get("connection")
            .is_some_and(|v| v.eq_ignore_ascii_case("close"));
        // A fragmented stream's fragments are its token, a slash and the
        // fragment's number.
        let (token, piece) = match path.trim_start_matches('/').split_once('/') {
            Some((token, piece)) => (token, Some(piece)),
            None => (path.trim_start_matches('/'), None),
        };
        let target = {
            let shared = shared.lock().expect("lock poisoned by a panic");
            shared
                .targets
                .get(token)
                .or_else(|| shared.parts.get(token))
                .cloned()
                .filter(|t| piece.is_none() || t.fragments.is_some())
        };
        // Nothing it may have: the connection is not kept for more.
        let Some(target) = target.filter(|_| method == "GET" || method == "HEAD") else {
            let _ = writer.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };
        if let Some(fragments) = target.fragments {
            match piece.and_then(|piece| crate::relay_hls::fragment(&target, piece, fragments)) {
                Some(part) if method == "GET" => {
                    crate::relay_hls::serve_fragment(writer, &part, fetch, &|line| {
                        log(shared, line)
                    })
                }
                Some(part) => {
                    let mime = part.mime.as_deref().unwrap_or("application/octet-stream");
                    let _ = write!(
                        writer,
                        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: close\r\n\r\n"
                    );
                }
                None => {
                    let _ = writer.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
            }
            return;
        }
        if target.hls != crate::relay_hls::Hls::No {
            if method == "GET" {
                let port = writer.local_addr().map_or(0, |a| a.port());
                let register = |part: Target| Some(register_part(shared, port, part));
                crate::relay_hls::serve(writer, &target, fetch, &register, &|line| {
                    log(shared, line)
                });
            } else {
                let _ = writer.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nConnection: close\r\n\r\n",
                );
            }
            return;
        }
        if let Some(pair) = target.live.clone() {
            if method == "GET" {
                let start =
                    |head: u64, behind: &dyn Fn() -> u64| live_start(shared, &pair, head, behind);
                crate::relay_live::stream(writer, &target, fetch, start, |line| log(shared, line));
            } else {
                let mime = target.mime.as_deref().unwrap_or("application/octet-stream");
                let _ = write!(
                    writer,
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: close\r\n\r\n"
                );
            }
            return;
        }
        let size = target.size;
        let (status, start, end) = match byte_range(headers.get("range").map(String::as_str), size)
        {
            Range::Whole => ("200 OK", 0, size - 1),
            Range::Part(s, e) => ("206 Partial Content", s, e),
            Range::Unsatisfiable => {
                let _ = write!(
                    writer,
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\n\r\n"
                );
                if !keep_open {
                    return;
                }
                continue;
            }
        };
        // The first chunk is asked for before answering, so a refusal such as
        // an expired address (403) reaches libmpv as that status at once
        // rather than as a reply that breaks off, which it retries.
        let first = if method == "GET" {
            let to = (start + target.chunk - 1).min(end);
            match request(fetch, &target, start, to) {
                Ok(body) => Some(drain(body, to + 1 - start)),
                Err(stop) => {
                    let code = match stop {
                        Stop::Refused(code, _) => code,
                        _ => 502,
                    };
                    log(
                        shared,
                        format!("Chunked relay stopped before answering: {}", stop.why()),
                    );
                    let _ = write!(
                        writer,
                        "HTTP/1.1 {code} Upstream Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    return;
                }
            }
        } else {
            None
        };
        let mut head = format!(
            "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n",
            end - start + 1
        );
        if status.starts_with("206") {
            head.push_str(&format!("Content-Range: bytes {start}-{end}/{size}\r\n"));
        }
        if let Some(mime) = &target.mime {
            head.push_str(&format!("Content-Type: {mime}\r\n"));
        }
        head.push_str(if keep_open {
            "Connection: keep-alive\r\n\r\n"
        } else {
            "Connection: close\r\n\r\n"
        });
        if writer.write_all(head.as_bytes()).is_err() {
            return;
        }
        if method == "HEAD" {
            if !keep_open {
                return;
            }
            continue;
        }
        let done = std::thread::scope(|scope| {
            let mut ahead = Ahead {
                scope,
                fetch,
                target: &target,
                next: None,
                handle: None,
                first,
            };
            let mut position = start;
            while position <= end {
                let last = (position + target.chunk - 1).min(end);
                ahead.next = (last < end).then(|| (last + 1, (last + target.chunk).min(end)));
                match copy(position, last, writer, shared, &mut buffer, &mut ahead) {
                    Ok(()) => position = last + 1,
                    Err(Stop::Client) => return false,
                    Err(stop) => {
                        log(shared, format!("Chunked relay stopped: {}", stop.why()));
                        return false;
                    }
                }
            }
            true
        });
        if !done {
            return;
        }
        let _ = writer.flush();
        if !keep_open {
            return;
        }
    }
}

pub(crate) type Request = (String, String, HashMap<String, String>);

/// Connections served at once.
const MAX_CONNECTIONS: usize = 64;
/// How long a connection may wait for its next request.
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);
/// How long a new connection has to send its first request head whole.
const FIRST_HEAD: Duration = Duration::from_secs(10);
/// The longest request or header line read.
const MAX_LINE: u64 = 8 << 10;

/// One line of at most [MAX_LINE] bytes; a longer one ends the request.
fn read_bounded_line(
    reader: &mut BufReader<TcpStream>,
    line: &mut String,
    deadline: Option<Instant>,
) -> Option<usize> {
    let mut bytes = Vec::new();
    loop {
        if let Some(deadline) = deadline {
            let left = deadline
                .checked_duration_since(Instant::now())
                .filter(|l| !l.is_zero())?;
            reader.get_ref().set_read_timeout(Some(left)).ok()?;
        }
        let room = MAX_LINE as usize - bytes.len();
        let (used, done) = match reader.fill_buf() {
            Ok([]) => break,
            Ok(buf) => {
                let window = &buf[..buf.len().min(room)];
                match window.iter().position(|&b| b == b'\n') {
                    Some(i) => {
                        bytes.extend_from_slice(&window[..=i]);
                        (i + 1, true)
                    }
                    None => {
                        bytes.extend_from_slice(window);
                        (window.len(), false)
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        reader.consume(used);
        if done {
            break;
        }
        if bytes.len() as u64 >= MAX_LINE {
            return None;
        }
    }
    let n = bytes.len();
    line.push_str(&String::from_utf8(bytes).ok()?);
    Some(n)
}

pub(crate) fn read_request(reader: &mut BufReader<TcpStream>) -> Option<Request> {
    read_request_within(reader, None)
}

/// Reads a request head that has to arrive whole within `total`, so a slow
/// client cannot hold a connection.
pub(crate) fn read_request_within(
    reader: &mut BufReader<TcpStream>,
    total: Option<Duration>,
) -> Option<Request> {
    let deadline = total.map(|t| Instant::now() + t);
    let mut line = String::new();
    let mut total = 0;
    read_bounded_line(reader, &mut line, deadline).filter(|&n| n > 0)?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = HashMap::new();
    loop {
        let mut header = String::new();
        let n = read_bounded_line(reader, &mut header, deadline)?;
        total += n;
        if n == 0 || total > 32 << 10 {
            return None;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    Some((method, path, headers))
}

pub(crate) enum Stop {
    /// libmpv hung up, most often to seek.
    Client,
    /// YouTube's side failed.
    Upstream(String),
    /// YouTube answered with this status instead of the bytes, and what
    /// was asked and answered, for the log.
    Refused(u16, String),
}

impl Stop {
    pub(crate) fn why(&self) -> String {
        match self {
            Stop::Client => "libmpv hung up".into(),
            Stop::Upstream(message) => message.clone(),
            Stop::Refused(status, detail) if detail.is_empty() => {
                format!("YouTube answered {status}")
            }
            Stop::Refused(status, detail) => format!("YouTube answered {status} ({detail})"),
        }
    }
}

pub(crate) type Body = Box<dyn Read + Send>;

/// Bytes moved from a YouTube reply to its drained copy at a time.
const PIECE: usize = 64 << 10;

/// A YouTube reply read to its end on its own thread, at the network's
/// pace, and handed on as libmpv asks for it. Once libmpv's cache is full it
/// reads at playback speed; a reply left that long half-read is cut off
/// (every ~35 s on a user's log). At most [limit] bytes wait, about one
/// chunk, since a reply is never longer.
struct Drained {
    pieces: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
    current: Vec<u8>,
    at: usize,
}

pub(crate) fn drain(mut body: Body, limit: u64) -> Body {
    let (tx, rx) = std::sync::mpsc::sync_channel((limit / PIECE as u64 + 1) as usize);
    std::thread::spawn(move || {
        loop {
            let mut piece = vec![0; PIECE];
            match body.read(&mut piece) {
                Ok(0) => break,
                Ok(n) => {
                    piece.truncate(n);
                    // Gone when libmpv hung up; the reply is dropped with it.
                    if tx.send(Ok(piece)).is_err() {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    break;
                }
            }
        }
    });
    Box::new(Drained {
        pieces: rx,
        current: Vec::new(),
        at: 0,
    })
}

impl Read for Drained {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        while self.at == self.current.len() {
            match self.pieces.recv() {
                Ok(piece) => {
                    self.current = piece?;
                    self.at = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let n = buffer.len().min(self.current.len() - self.at);
        buffer[..n].copy_from_slice(&self.current[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// The following chunk's request, opened on a helper thread while the current
/// chunk is still being read.
struct Ahead<'s, 'e> {
    scope: &'s std::thread::Scope<'s, 'e>,
    fetch: &'e dyn Fetch,
    target: &'e Target,
    /// Range of the chunk after the current one, none for the last chunk.
    next: Option<(u64, u64)>,
    handle: Option<std::thread::ScopedJoinHandle<'s, Result<Body, Stop>>>,
    /// The first chunk's reply, opened before the response head was sent.
    first: Option<Body>,
}

impl<'s, 'e> Ahead<'s, 'e> {
    fn start(&mut self) {
        if let Some((from, to)) = self.next.take() {
            let (fetch, target) = (self.fetch, self.target);
            self.handle = Some(self.scope.spawn(move || {
                request(fetch, target, from, to).map(|body| drain(body, to + 1 - from))
            }));
        }
    }
}

/// Sends bytes [from] to [to] of the target. A reply YouTube cuts short is
/// continued from the next missing byte; libmpv sees one unbroken reply.
fn copy(
    from: u64,
    to: u64,
    into: &mut impl Write,
    shared: &Mutex<Shared>,
    buffer: &mut [u8],
    ahead: &mut Ahead,
) -> Result<(), Stop> {
    let (fetch, target) = (ahead.fetch, ahead.target);
    let mut next = from;
    let mut attempt = 0;
    while next <= to {
        // Only this chunk's first request was opened ahead; continuing a
        // broken reply asks anew and leaves the next chunk's request waiting.
        let pending = if attempt == 0 {
            ahead.handle.take()
        } else {
            None
        };
        let opened = if attempt == 0 {
            ahead.first.take()
        } else {
            None
        };
        let prefetched = opened.or_else(|| match pending {
            Some(handle) => match handle.join() {
                Ok(Ok(body)) => Some(body),
                Ok(Err(stop @ (Stop::Upstream(_) | Stop::Refused(..)))) => {
                    log(
                        shared,
                        format!(
                            "Prefetch of the next chunk failed ({}), requesting again",
                            stop.why()
                        ),
                    );
                    None
                }
                _ => None,
            },
            None => None,
        });
        let mut body = match prefetched {
            Some(body) => body,
            None => drain(request(fetch, target, next, to)?, to + 1 - next),
        };
        let mut received = 0u64;
        let mut failure = None;
        loop {
            match body.read(buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let wanted = (to + 1 - next - received).min(n as u64) as usize;
                    into.write_all(&buffer[..wanted])
                        .map_err(|_| Stop::Client)?;
                    received += wanted as u64;
                    if ahead.handle.is_none() && received * 4 >= (to + 1 - from) * 3 {
                        ahead.start();
                    }
                    if wanted < n {
                        // More than asked for would shift every later byte.
                        return Err(Stop::Upstream(format!(
                            "YouTube sent more than bytes {next}-{to}"
                        )));
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    failure = Some(e.to_string());
                    break;
                }
            }
        }
        next += received;
        if next <= to {
            let why = failure.unwrap_or_else(|| "ended early".into());
            if attempt >= 2 || received == 0 {
                return Err(Stop::Upstream(format!(
                    "YouTube broke off at byte {next} ({why})"
                )));
            }
            log(
                shared,
                format!("YouTube reply broke off at byte {next} ({why}), continuing from there"),
            );
        }
        attempt += 1;
    }
    Ok(())
}

pub(crate) fn request(
    fetch: &dyn Fetch,
    target: &Target,
    from: u64,
    to: u64,
) -> Result<Box<dyn Read + Send>, Stop> {
    // Appended as text: rebuilding the query could re-encode signed values.
    let url = format!("{}&range={from}-{to}", target.url);
    let mut attempt = 0;
    loop {
        match fetch.get(target, &url) {
            Ok((200 | 206, body)) => return Ok(body),
            Ok((status, body)) => {
                // A 403 means the address expired; the app reopens the video.
                if status == 403 || attempt >= 1 {
                    return Err(Stop::Refused(status, refusal(target, body)));
                }
            }
            Err(e) => {
                // A connection YouTube dropped, before any byte of this reply.
                if attempt >= 1 {
                    return Err(Stop::Upstream(e));
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        attempt += 1;
    }
}

/// What was asked and what YouTube said when it refused an address: the
/// client it was made for, the server, how long it had left, whether a
/// user agent went with it and the start of the reply. No signature or
/// other value of the address is written.
fn refusal(target: &Target, body: Box<dyn Read + Send>) -> String {
    let mut said = Vec::new();
    let _ = body.take(300).read_to_end(&mut said);
    let said: String = String::from_utf8_lossy(&said)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let host = target
        .url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?']).next())
        .unwrap_or("?");
    let left = query(&target.url, "expire")
        .and_then(|e| e.parse::<i64>().ok())
        .map(|e| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64;
            format!("{} s", e - now)
        });
    let mut parts = vec![
        format!(
            "client {}",
            query(&target.url, "c").unwrap_or_else(|| "?".into())
        ),
        format!("host {host}"),
        format!("expires in {}", left.as_deref().unwrap_or("?")),
        format!(
            "user agent {}",
            if target.user_agent.is_some() {
                "sent"
            } else {
                "none"
            }
        ),
        format!(
            "proxy {}",
            if target.proxy.is_some() { "yes" } else { "no" }
        ),
    ];
    // The address is bound to the network address that asked for it: one
    // asked over the other IP family, or through another route, than the
    // relay reads it over is refused. Only the family is written.
    if let Some(ip) = query(&target.url, "ip") {
        parts.push(format!(
            "issued to {}",
            match ip.parse::<std::net::IpAddr>() {
                Ok(std::net::IpAddr::V4(_)) => "IPv4",
                Ok(std::net::IpAddr::V6(_)) => "IPv6",
                Err(_) => "?",
            }
        ));
    }
    for name in ["pot", "n", "sig", "lsig"] {
        if query(&target.url, name).is_some() {
            parts.push(format!("has {name}"));
        }
    }
    let said = said.trim();
    if !said.is_empty() {
        parts.push(format!("said \"{said}\""));
    }
    parts.join(", ")
}

static RELAY: OnceLock<Relay> = OnceLock::new();

/// Starts the relay once; its port, or 0 when it could not listen.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_relay_start() -> u16 {
    if let Some(relay) = RELAY.get() {
        return relay.port();
    }
    match Relay::start(Arc::new(Web::default())) {
        Ok(relay) => RELAY.get_or_init(|| relay).port(),
        Err(_) => 0,
    }
}

/// The loopback address for the [Target] in [json], or null.
///
/// # Safety
/// [json] points at [len] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_relay_register(json: *const u8, len: usize) -> *mut c_char {
    let Some(relay) = RELAY.get() else {
        return std::ptr::null_mut();
    };
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, per this function's `#
    // Safety`.
    match serde_json::from_str::<Target>(unsafe { crate::taste::text(json, len) })
        .ok()
        .and_then(|t| relay.register(t))
    {
        Some(address) => crate::taste::give(address),
        None => std::ptr::null_mut(),
    }
}

/// The relay's log lines since the last call, as a JSON array.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_relay_log() -> *mut c_char {
    let lines = RELAY.get().map(Relay::take_log).unwrap_or_default();
    crate::taste::give_json(&lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn misfit_replies() {
        let url = "https://r1.googlevideo.com/videoplayback?id=x&range=100-199";
        assert_eq!(misfit(url, Some("video/mp4"), Some(100)), None);
        assert_eq!(misfit(url, Some("audio/webm"), Some(40)), None);
        assert_eq!(misfit(url, None, None), None);
        assert!(misfit(url, Some("video/mp4"), Some(5000)).is_some());
        assert!(misfit(url, Some("text/plain; charset=utf-8"), Some(10)).is_some());
        assert!(misfit(url, Some("TEXT/HTML"), None).is_some());
        let live = "https://r1.googlevideo.com/videoplayback?id=x&sq=5";
        assert_eq!(misfit(live, Some("video/webm"), Some(1 << 20)), None);
        let playlist = "https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/index.m3u8";
        assert_eq!(misfit(playlist, Some("text/plain"), Some(900)), None);
    }
    use std::io::Cursor;

    /// The user's log, 0.2.82 on iOS: a live stream's server could not be
    /// reached as the app came back from the background, its backup took
    /// over, and answered 400 to every address resolved afterwards, so the
    /// live never opened again. The server serves once more and is read
    /// from; a backup that answers 4xx is never taken.
    #[test]
    fn a_backup_that_stops_serving_is_left_for_its_server() {
        let _lock = crate::backup::TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::backup::forget();
        let url = "https://rr1---sn-8vq54voxpu-925e.googlevideo.com/videoplayback?itag=308&mn=sn-8vq54voxpu-925e%2Csn-2ohpa5-5a&live=1";
        let asked = Mutex::new(Vec::<String>::new());
        let server_up = std::sync::atomic::AtomicBool::new(false);
        let backup_status = std::sync::atomic::AtomicU16::new(200);
        let ask = |u: &str| -> LiveReply {
            asked.lock().unwrap().push(u.to_string());
            let status = if u.contains("sn-2ohpa5-5a.") {
                backup_status.load(Ordering::SeqCst)
            } else if server_up.load(Ordering::SeqCst) {
                200
            } else {
                return Err("error sending request".into());
            };
            Ok((status, Some(6919), Box::new(Cursor::new(Vec::new()))))
        };
        // The device's network is cut: the backup serves and is kept.
        assert_eq!(with_backup(url, ask).unwrap().0, 200);
        assert!(crate::backup::steer(url).contains("sn-2ohpa5-5a."));
        // The backup now refuses the new addresses; the server serves.
        backup_status.store(400, Ordering::SeqCst);
        server_up.store(true, Ordering::SeqCst);
        asked.lock().unwrap().clear();
        assert_eq!(with_backup(url, ask).unwrap().0, 200);
        assert_eq!(asked.lock().unwrap().len(), 2);
        assert_eq!(crate::backup::steer(url), url);
        // Read from the server alone from then on.
        asked.lock().unwrap().clear();
        assert_eq!(with_backup(url, ask).unwrap().0, 200);
        assert_eq!(*asked.lock().unwrap(), vec![url.to_string()]);
        // A server that fails while its backup answers 400 is not passed
        // over: the server's own answer stands.
        server_up.store(false, Ordering::SeqCst);
        assert!(with_backup(url, ask).is_err());
        assert_eq!(crate::backup::steer(url), url);
        crate::backup::forget();
    }

    /// Fetches over real HTTPS through LUMTUB_TEST_PROXY, which may inspect
    /// TLS with a root from the system store. Run with --ignored.
    #[test]
    #[ignore]
    fn fetches_https_with_the_system_roots() {
        let proxy = std::env::var("LUMTUB_TEST_PROXY").ok();
        let target = Target {
            url: String::new(),
            size: 0,
            user_agent: None,
            mime: None,
            proxy,
            chunk: chunk(),
            live: None,
            hls: Default::default(),
            fragments: None,
        };
        let (status, mut body) = Web::default()
            .get(
                &target,
                "https://static.crates.io/crates/bytes/1.11.1/download",
            )
            .expect("fetch");
        assert_eq!(status, 200);
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).unwrap();
        assert!(bytes.len() > 1000);
    }

    /// Serves [data] like googlevideo, cutting each reply after [cut] bytes.
    struct Fake {
        data: Vec<u8>,
        cut: Option<usize>,
        status: u16,
        calls: Mutex<Vec<String>>,
    }

    impl Fetch for Fake {
        fn get(&self, _: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String> {
            self.calls.lock().unwrap().push(url.to_string());
            let range = query(url, "range").unwrap();
            let (a, b) = range.split_once('-').unwrap();
            let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
            let mut slice = self.data[a..=b.min(self.data.len() - 1)].to_vec();
            if let Some(cut) = self.cut {
                slice.truncate(cut);
            }
            Ok((self.status, Box::new(Cursor::new(slice))))
        }
    }

    fn fake(size: usize, cut: Option<usize>, status: u16) -> Arc<Fake> {
        Arc::new(Fake {
            data: (0..size).map(|i| (i % 251) as u8).collect(),
            cut,
            status,
            calls: Mutex::new(vec![]),
        })
    }

    fn get(address: &str, range: Option<&str>) -> (String, Vec<u8>) {
        let path = address.trim_start_matches("http://");
        let (host, path) = path.split_once('/').unwrap();
        let mut stream = TcpStream::connect(host).unwrap();
        let range = range.map_or(String::new(), |r| format!("Range: {r}\r\n"));
        write!(
            stream,
            "GET /{path} HTTP/1.1\r\nHost: {host}\r\n{range}Connection: close\r\n\r\n"
        )
        .unwrap();
        let mut all = vec![];
        stream.read_to_end(&mut all).unwrap();
        let split = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (
            String::from_utf8_lossy(&all[..split]).into_owned(),
            all[split + 4..].to_vec(),
        )
    }

    fn target(size: u64) -> Target {
        Target {
            url: "https://example.com/videoplayback?mime=video%2Fwebm&clen=1".into(),
            size,
            user_agent: None,
            mime: None,
            proxy: None,
            chunk: CHUNK,
            live: None,
            hls: Default::default(),
            fragments: None,
        }
    }

    #[test]
    fn a_part_named_again_outlives_newer_parts() {
        let shared = Mutex::new(Shared::default());
        let part = |url: String, hls| Target {
            url,
            hls,
            ..target(0)
        };
        let playlist = || {
            part(
                "https://example.com/v.m3u8".into(),
                crate::relay_hls::Hls::Playlist,
            )
        };
        let first = register_part(&shared, 1, playlist());
        for i in 0..3 * PARTS_KEPT {
            register_part(
                &shared,
                1,
                part(
                    format!("https://example.com/{i}.ts"),
                    crate::relay_hls::Hls::Part,
                ),
            );
            if i % 100 == 0 {
                assert_eq!(register_part(&shared, 1, playlist()), first);
            }
        }
        let shared = shared.lock().unwrap();
        assert_eq!(shared.parts.len(), PARTS_KEPT);
        assert!(shared.part_order.len() <= 2 * PARTS_KEPT);
        assert_eq!(shared.part_tokens.len(), PARTS_KEPT);
        let token = first.rsplit('/').next().unwrap();
        assert!(shared.parts.contains_key(token));
    }

    #[test]
    fn reads_ranges() {
        assert_eq!(byte_range(None, 100), Range::Whole);
        assert_eq!(byte_range(Some("bytes=10-"), 100), Range::Part(10, 99));
        assert_eq!(byte_range(Some("bytes=10-200"), 100), Range::Part(10, 99));
        assert_eq!(byte_range(Some("bytes=-30"), 100), Range::Part(70, 99));
        assert_eq!(byte_range(Some("bytes=100-"), 100), Range::Unsatisfiable);
        assert_eq!(byte_range(Some("bytes=5-2"), 100), Range::Unsatisfiable);
        assert_eq!(
            query("https://x/v?a=1&mime=video%2Fmp4", "mime").as_deref(),
            Some("video/mp4")
        );
    }

    #[test]
    fn only_plain_media_types_reach_a_header() {
        assert!(is_media_type("video/mp4"));
        assert!(is_media_type("audio/webm; codecs=\"opus\""));
        assert!(!is_media_type("video/mp4\r\nSet-Cookie: a=b"));
        assert!(!is_media_type("video/mp4\n"));
        assert!(!is_media_type(""));
        assert!(!is_media_type(&format!("video/{}", "a".repeat(200))));
    }

    #[test]
    fn serves_a_range_in_chunks() {
        let size = (CHUNK * 2 + 1234) as usize;
        let source = fake(size, None, 200);
        let relay = Relay::start(source.clone()).unwrap();
        let address = relay.register(target(size as u64)).unwrap();
        let (head, body) = get(&address, Some("bytes=100-"));
        assert!(head.starts_with("HTTP/1.1 206"), "{head}");
        assert!(
            head.contains(&format!("Content-Range: bytes 100-{}/{size}", size - 1)),
            "{head}"
        );
        assert!(head.contains("Content-Type: video/webm"), "{head}");
        assert_eq!(body, source.data[100..]);
        let calls = source.calls.lock().unwrap();
        assert_eq!(calls.len(), 3);
        assert!(calls[0].ends_with(&format!("&range=100-{}", 100 + CHUNK - 1)));
    }

    #[test]
    fn drains_a_reply_before_it_is_read() {
        struct Counted(Arc<AtomicU64>, u64);
        impl Read for Counted {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let n = (self.1 - self.0.load(Ordering::SeqCst)).min(buffer.len() as u64) as usize;
                buffer[..n].fill(7);
                self.0.fetch_add(n as u64, Ordering::SeqCst);
                Ok(n)
            }
        }
        let read = Arc::new(AtomicU64::new(0));
        let size = 3 * PIECE as u64 + 5;
        let mut drained = drain(Box::new(Counted(read.clone(), size)), size);
        // Nothing has asked for a byte yet, and the reply is in already.
        for _ in 0..100 {
            if read.load(Ordering::SeqCst) == size {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(read.load(Ordering::SeqCst), size);
        let mut all = Vec::new();
        drained.read_to_end(&mut all).unwrap();
        assert_eq!(all.len() as u64, size);
        assert!(all.iter().all(|&b| b == 7));
    }

    #[test]
    fn prefetches_each_range_once() {
        let size = (CHUNK * 3 + 77) as usize;
        let source = fake(size, None, 200);
        let relay = Relay::start(source.clone()).unwrap();
        let address = relay.register(target(size as u64)).unwrap();
        let (_, body) = get(&address, None);
        assert!(body == source.data);
        let mut calls = source.calls.lock().unwrap().clone();
        calls.sort();
        let mut want: Vec<String> = (0..4u64)
            .map(|i| {
                format!(
                    "&range={}-{}",
                    i * CHUNK,
                    ((i + 1) * CHUNK - 1).min(size as u64 - 1)
                )
            })
            .collect();
        want.sort();
        assert_eq!(calls.len(), 4);
        for (c, w) in calls.iter().zip(&want) {
            assert!(c.ends_with(w), "{c} {w}");
        }
        assert!(relay.take_log().is_empty());
    }

    #[test]
    fn continues_a_cut_chunk_before_the_prefetched_one() {
        // Each reply breaks off past the point where the next chunk is
        // asked for, so the rest of a chunk must not come from that request.
        let size = (CHUNK * 2 + 10) as usize;
        let source = fake(size, Some((CHUNK * 4 / 5) as usize), 206);
        let relay = Relay::start(source.clone()).unwrap();
        let address = relay.register(target(size as u64)).unwrap();
        let (_, body) = get(&address, None);
        assert!(body == source.data);
    }

    #[test]
    fn continues_a_reply_cut_short() {
        let source = fake(1000, Some(400), 206);
        let relay = Relay::start(source.clone()).unwrap();
        let address = relay.register(target(1000)).unwrap();
        let (head, body) = get(&address, None);
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert_eq!(body, source.data);
        assert!(
            relay
                .take_log()
                .iter()
                .any(|l| l.contains("broke off at byte 400"))
        );
    }

    #[test]
    fn stops_on_403_and_unknown_addresses() {
        let source = fake(1000, None, 403);
        let relay = Relay::start(source.clone()).unwrap();
        let address = relay.register(target(1000)).unwrap();
        let (head, body) = get(&address, None);
        // Passed on as YouTube's status, so libmpv fails at once.
        assert!(head.starts_with("HTTP/1.1 403"), "{head}");
        assert!(body.is_empty());
        assert_eq!(source.calls.lock().unwrap().len(), 1);
        assert!(relay.take_log().iter().any(|l| l.contains("403")));
        let (head, _) = get(&format!("http://127.0.0.1:{}/nothing", relay.port()), None);
        assert!(head.starts_with("HTTP/1.1 404"));
        let (head, _) = get(&address, Some("bytes=5000-"));
        assert!(head.starts_with("HTTP/1.1 416"), "{head}");
        assert_eq!(relay.register(target(0)), None);
    }

    #[test]
    fn a_refusal_says_what_was_asked_without_the_address() {
        let mut target = target(1000);
        target.url = "https://rr1---sn-x.googlevideo.com/videoplayback?c=TVHTML5&expire=9999999999&ip=203.0.113.7&sig=SECRET&n=abc&clen=1".into();
        target.user_agent = Some("ua".into());
        let detail = refusal(&target, Box::new(Cursor::new(b"Forbidden\n".to_vec())));
        assert!(detail.contains("issued to IPv4"), "{detail}");
        assert!(!detail.contains("203.0.113"), "{detail}");
        assert!(detail.contains("client TVHTML5"), "{detail}");
        assert!(
            detail.contains("host rr1---sn-x.googlevideo.com"),
            "{detail}"
        );
        assert!(detail.contains("user agent sent"), "{detail}");
        assert!(
            detail.contains("has sig") && detail.contains("has n") && !detail.contains("has pot"),
            "{detail}"
        );
        assert!(detail.contains("said \"Forbidden\""), "{detail}");
        assert!(
            !detail.contains("SECRET") && !detail.contains("abc"),
            "{detail}"
        );
    }

    #[test]
    fn serves_hls_through_itself() {
        struct Pages(HashMap<String, (u16, Vec<u8>)>, Mutex<Vec<String>>);
        impl Fetch for Pages {
            fn get(&self, _: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String> {
                self.1.lock().unwrap().push(url.to_string());
                let (status, body) = self.0.get(url).cloned().ok_or("unknown")?;
                Ok((status, Box::new(Cursor::new(body))))
            }
        }
        let segment: Vec<u8> = (0..300_000).map(|i| (i % 253) as u8).collect();
        let pages = Arc::new(Pages(
            HashMap::from([
                (
                    "https://m.example/variant/index.m3u8".to_string(),
                    (200, b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nhttps://m.example/playlist/index\n".to_vec()),
                ),
                (
                    "https://m.example/playlist/index".to_string(),
                    (200, b"#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:7\n#EXTINF:5,\n/sq/7/seg.ts\n#EXTINF:5,\nhttps://gone.example/x.ts\n".to_vec()),
                ),
                ("https://m.example/sq/7/seg.ts".to_string(), (200, segment.clone())),
                ("https://gone.example/x.ts".to_string(), (403, Vec::new())),
            ]),
            Mutex::new(vec![]),
        ));
        let relay = Relay::start(pages.clone()).unwrap();
        let mut master = target(0);
        master.url = "https://m.example/variant/index.m3u8".into();
        master.hls = crate::relay_hls::Hls::Playlist;
        let address = relay.register(master).unwrap();
        let (head, body) = get(&address, None);
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(head.contains("mpegurl"), "{head}");
        let body = String::from_utf8(body).unwrap();
        let variant = body.lines().nth(2).unwrap().to_string();
        assert!(variant.starts_with("http://127.0.0.1:"), "{body}");
        // The same playlist fetched again names the same addresses.
        let (_, again) = get(&address, None);
        assert_eq!(String::from_utf8(again).unwrap(), body);
        let (_, media) = get(&variant, None);
        let media = String::from_utf8(media).unwrap();
        let parts: Vec<&str> = media.lines().filter(|l| l.starts_with("http")).collect();
        assert_eq!(parts.len(), 2, "{media}");
        assert!(media.contains("#EXT-X-MEDIA-SEQUENCE:7"));
        let (head, bytes) = get(parts[0], None);
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(bytes == segment);
        let (head, _) = get(parts[1], None);
        assert!(head.starts_with("HTTP/1.1 403"), "{head}");
        assert!(
            pages
                .1
                .lock()
                .unwrap()
                .contains(&"https://m.example/sq/7/seg.ts".to_string())
        );
    }

    /// Serves the fragment `&sq=N` of a finished live stream from [0].
    struct Fragmented(Vec<Vec<u8>>, Mutex<Vec<String>>);

    impl Fetch for Fragmented {
        fn get(&self, _: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String> {
            self.1.lock().unwrap().push(url.to_string());
            let n: usize = query(url, "sq").ok_or("no sq")?.parse().map_err(|_| "sq")?;
            match self.0.get(n) {
                Some(bytes) => Ok((200, Box::new(Cursor::new(bytes.clone())))),
                None => Ok((404, Box::new(Cursor::new(Vec::new())))),
            }
        }
    }

    fn dechunk(mut body: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        loop {
            let line = body.windows(2).position(|w| w == b"\r\n").unwrap();
            let n = usize::from_str_radix(std::str::from_utf8(&body[..line]).unwrap(), 16).unwrap();
            if n == 0 {
                return out;
            }
            out.extend_from_slice(&body[line + 2..line + 2 + n]);
            body = &body[line + 4 + n..];
        }
    }

    #[test]
    fn serves_the_fragments_of_a_finished_live_stream() {
        let pieces: Vec<Vec<u8>> = (0..3u8).map(|n| vec![n; 100_000 + n as usize]).collect();
        let fetch = Arc::new(Fragmented(pieces.clone(), Mutex::new(vec![])));
        let relay = Relay::start(fetch.clone()).unwrap();
        let address = relay
            .register(Target {
                url: "https://r1.googlevideo.com/videoplayback?id=x&mime=video%2Fmp4&sq=9&sig=a%3D"
                    .into(),
                fragments: Some(crate::relay_hls::Fragments {
                    count: 3,
                    seconds: 5.0,
                }),
                ..target(0)
            })
            .unwrap();
        for (n, piece) in pieces.iter().enumerate() {
            let (head, bytes) = get(&format!("{address}/{n}.mp4"), None);
            assert!(head.starts_with("HTTP/1.1 200"), "{head}");
            assert!(head.contains("video/mp4"), "{head}");
            assert!(head.contains("chunked"), "{head}");
            assert_eq!(&dechunk(&bytes), piece);
        }
        assert_eq!(
            fetch.1.lock().unwrap()[1],
            "https://r1.googlevideo.com/videoplayback?id=x&mime=video%2Fmp4&sig=a%3D&sq=1"
        );
        for gone in [
            format!("{address}/3.mp4"),
            address.clone(),
            format!("{address}/x"),
        ] {
            let (head, _) = get(&gone, None);
            assert!(head.starts_with("HTTP/1.1 404"), "{head}");
        }
        // Only a fragmented stream has pieces.
        let plain = relay.register(target(10)).unwrap();
        let (head, _) = get(&format!("{plain}/0.mp4"), None);
        assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    }

    #[test]
    fn closes_on_an_overlong_line() {
        let relay = Relay::start(fake(10, None, 200)).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", relay.port())).unwrap();
        let long = "a".repeat(MAX_LINE as usize * 2);
        let _ = write!(stream, "GET /{long} HTTP/1.1\r\n\r\n");
        let mut all = vec![];
        let _ = stream.read_to_end(&mut all);
        assert!(all.is_empty());
    }
}
