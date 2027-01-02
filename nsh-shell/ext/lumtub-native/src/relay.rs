//! Piped servers and Invidious instances, which fetch a video from YouTube
//! for the player (lib/relay_servers.dart, lib/piped_streams.dart,
//! lib/invidious_streams.dart): a built-in list plus a public one
//! downloaded at most once a day, measured fastest first, with a pause
//! after repeated failures. The core reads their answers
//! (`lumtub_player::relay_video`) and picks the streams
//! (`lumtub_player::stream_pick`).
//!
//! A server is not trusted to point the player anywhere: only https
//! addresses on its own hosts or YouTube's are kept, never IP literals or
//! names that resolve into the user's network (SECURE-CODING).

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_net::http;
use lumtub_player::format_policy::Settings;
use lumtub_player::relay_video::{self, RelayVideo};
use lumtub_player::stream_pick::{self, RelayStream};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::cast_media::Muxed;
use crate::stream::{Addresses, Playable, Quality};
use crate::youtube::{message, on_core};

/// "Me at the zoo", 19 s: a server that plays it works.
const PROBE_VIDEO: &str = "jNQXAC9IVRw";
/// How many servers are probed at once.
const PROBE_AT_ONCE: usize = 4;
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
const ASK_TIMEOUT: Duration = Duration::from_secs(8);
/// How long a measurement stands.
const RANKED_FOR: Duration = Duration::from_secs(3 * 60 * 60);
/// How old the downloaded list may get.
const CATALOG_FOR: u64 = 24 * 60 * 60;
const PAUSE: Duration = Duration::from_secs(10 * 60);

/// The two server networks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Piped,
    Invidious,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        match name {
            "piped" => Some(Self::Piped),
            "invidious" => Some(Self::Invidious),
            _ => None,
        }
    }

    fn known(self) -> &'static [&'static str] {
        match self {
            Self::Piped => &[
                "https://api.piped.private.coffee",
                "https://pipedapi.ducks.party",
                "https://pipedapi.kavin.rocks",
            ],
            Self::Invidious => &[
                "https://eu.yt.chocolatemoo53.com",
                "https://yt.chocolatemoo53.com",
                "https://invidious.tiekoetter.com",
                "https://inv.nadeko.net",
                "https://invidious.nerdvpn.de",
            ],
        }
    }

    fn lists(self) -> &'static [&'static str] {
        match self {
            Self::Piped => &[
                "https://raw.githubusercontent.com/TeamPiped/documentation/main/content/docs/public-instances/index.md",
                "https://piped-instances.kavin.rocks/",
            ],
            Self::Invidious => &["https://api.invidious.io/instances.json?sort_by=type,users"],
        }
    }

    fn file(self) -> Option<PathBuf> {
        let name = match self {
            Self::Piped => "piped_servers.json",
            Self::Invidious => "invidious_servers.json",
        };
        Some(crate::ytdlp::app_root()?.join("config").join(name))
    }

    fn state(self) -> &'static Mutex<Servers> {
        &STATES[self as usize]
    }

    fn address(self, server: &str, id: &str) -> String {
        match self {
            Self::Piped => format!("{server}/streams/{id}"),
            Self::Invidious => format!("{server}/api/v1/videos/{id}?local=true"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Piped => "Piped",
            Self::Invidious => "Invidious",
        }
    }
}

/// What the playback source and the fallback switch say.
struct Choice {
    /// `youtube`, `pipedAuto`, `pipedCustom`, `invidiousAuto` or
    /// `invidiousCustom`.
    source: String,
    piped: String,
    invidious: String,
    fallback: bool,
}

static CHOICE: RwLock<Choice> = RwLock::new(Choice {
    source: String::new(),
    piped: String::new(),
    invidious: String::new(),
    fallback: true,
});

#[derive(Default)]
struct Servers {
    loaded: bool,
    catalog: Vec<String>,
    /// Seconds since 1970 when the list was downloaded.
    updated: u64,
    last_good: Option<String>,
    timings: HashMap<String, u64>,
    tried: HashSet<String>,
    ranked: Option<(Instant, Vec<String>)>,
    measuring: bool,
    failures: u32,
    paused_until: Option<Instant>,
}

static STATES: LazyLock<[Mutex<Servers>; 2]> = LazyLock::new(Default::default);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn with<T>(kind: Kind, f: impl FnOnce(&mut Servers) -> T) -> T {
    let mut state = kind.state().lock().expect("lock poisoned by a panic");
    if !state.loaded {
        state.loaded = true;
        let read = kind
            .file()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(read) = read {
            state.catalog = read["servers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| normalize(s.as_str()?))
                .collect();
            state.updated = read["updated"].as_u64().unwrap_or(0);
            state.last_good = read["last"].as_str().and_then(normalize);
        }
    }
    f(&mut state)
}

fn save(kind: Kind) {
    /// One write at a time, each of the newest state.
    static WRITING: Mutex<()> = Mutex::new(());
    let Some(file) = kind.file() else { return };
    let _writing = WRITING.lock().expect("lock poisoned by a panic");
    let data = with(
        kind,
        |s| json!({"updated": s.updated, "servers": s.catalog, "last": s.last_good}),
    );
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = crate::learning_store::write_atomic(&file, &data.to_string()) {
        crate::app_warn!("could not save the {} server list: {e}", kind.name());
    }
}

/// A server address as typed, such as `pipedapi.kavin.rocks`, as
/// `https://host`; none when it is not one.
pub(crate) fn normalize(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let rest = match text.split_once("://") {
        Some(("https", rest)) => rest,
        Some(_) => return None,
        None => text,
    };
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let path = path.split(['?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains(char::is_whitespace) {
        return None;
    }
    Some(format!(
        "https://{}{}",
        authority.to_lowercase(),
        path.strip_suffix('/').unwrap_or(path)
    ))
}

fn host_of(address: &str) -> Option<String> {
    let rest = address.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    };
    Some(host.to_lowercase()).filter(|h| !h.is_empty())
}

fn is_youtube_host(host: &str) -> bool {
    ["googlevideo.com", "youtube.com", "ytimg.com"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// A DNS name: not an IP literal in any spelling, localhost or `.local`.
fn is_public_name(host: &str) -> bool {
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.starts_with('[')
        || host.parse::<IpAddr>().is_ok()
    {
        return false;
    }
    let last = host.rsplit('.').next().unwrap_or("");
    last.chars().any(|c| c.is_ascii_lowercase() || c == '-') && !last.starts_with("0x")
}

/// Whether the player may open [url] from a server: https, a public name,
/// and one of [trusted] or YouTube's (lib/media_url_policy.dart).
fn allowed(url: &str, trusted: &[String]) -> bool {
    host_of(url).is_some_and(|host| {
        is_public_name(&host) && (trusted.contains(&host) || is_youtube_host(&host))
    })
}

fn is_inside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_unspecified()
                || v4.octets()[0] == 100 && v4.octets()[1] & 0xc0 == 64
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_multicast()
                || v6.is_unspecified()
                || v6.segments()[0] & 0xfe00 == 0xfc00
                || v6.segments()[0] & 0xffc0 == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_inside(IpAddr::V4(v4)))
        }
    }
}

/// Whether [host] resolves to no address on this computer or its network;
/// one that does not resolve counts as public, as the player cannot reach
/// it either.
async fn resolves_public(host: String) -> bool {
    let found = tokio::time::timeout(
        Duration::from_secs(4),
        tokio::net::lookup_host(format!("{host}:443")),
    )
    .await;
    match found {
        Ok(Ok(mut addresses)) => !addresses.any(|a| is_inside(a.ip())),
        _ => true,
    }
}

/// An Invidious address as the player opens it: a path on the instance
/// made whole, and the instance's own http address made https (it may sit
/// behind a TLS proxy that states it as http).
fn whole(server: &str, host: &str, url: &str) -> String {
    if url.starts_with('/') {
        return format!("{server}{url}");
    }
    match url.strip_prefix("http://") {
        Some(rest) if host_of(&format!("https://{rest}")).as_deref() == Some(host) => {
            format!("https://{rest}")
        }
        _ => url.to_owned(),
    }
}

/// The streams a server listed for one video, only on allowed hosts.
struct Found {
    server: String,
    read: RelayVideo,
    title: String,
    seconds: Option<f64>,
}

/// [kind]'s answer from [server] for [id]; rejects when it has no streams.
async fn ask(kind: Kind, server: &str, id: &str) -> Result<Found, String> {
    let response = tokio::time::timeout(
        ASK_TIMEOUT,
        http::client().get(kind.address(server, id)).send(),
    )
    .await
    .map_err(|_| "timed out".to_owned())?
    .map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let body = tokio::time::timeout(ASK_TIMEOUT, http::read_capped(response))
        .await
        .ok()
        .flatten()
        .ok_or("the answer was cut off or too long")?;
    let json: Map<String, Value> =
        serde_json::from_slice(&body).map_err(|_| format!("HTTP {status}"))?;
    let mut read = match kind {
        Kind::Piped => relay_video::piped(&json),
        Kind::Invidious => relay_video::invidious(&json),
    };
    if status != 200 {
        return Err(read
            .error
            .take()
            .unwrap_or_else(|| format!("HTTP {status}")));
    }
    let host = host_of(server).unwrap_or_default();
    let mut trusted = vec![host.clone()];
    trusted.extend(read.proxy_url.as_deref().and_then(host_of));
    let mut hosts = HashSet::new();
    for list in [&mut read.video, &mut read.audio, &mut read.muxed] {
        for stream in list.iter_mut() {
            if kind == Kind::Invidious {
                stream.0 = whole(server, &host, &stream.0);
            }
        }
        list.retain(|s| allowed(&s.0, &trusted));
        hosts.extend(list.iter().filter_map(|s| host_of(&s.0)));
    }
    for host in hosts {
        if !is_youtube_host(&host) && !resolves_public(host.clone()).await {
            crate::app_warn!("dropped streams on {host}, which points into the local network");
            for list in [&mut read.video, &mut read.audio, &mut read.muxed] {
                list.retain(|s| host_of(&s.0).as_deref() != Some(host.as_str()));
            }
        }
    }
    read.video.retain(|s| s.5 && s.2 > 0);
    if nothing(&read) {
        return Err(read.error.unwrap_or_else(|| "no streams".to_owned()));
    }
    let seconds = json
        .get(if kind == Kind::Piped {
            "duration"
        } else {
            "lengthSeconds"
        })
        .and_then(Value::as_f64)
        .filter(|s| *s > 0.0);
    Ok(Found {
        server: server.to_owned(),
        title: json
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        seconds,
        read,
    })
}

/// Whether an answer lists nothing to play. A live video, or whole files
/// only, is an answer: what cannot be played from it is no fault of the
/// server's.
fn nothing(read: &relay_video::RelayVideo) -> bool {
    !read.live && (read.video.is_empty() || read.audio.is_empty()) && read.muxed.is_empty()
}

/// Whether [server] plays videos: it lists picture and sound for
/// [PROBE_VIDEO] and its sound address answers with media bytes. Many
/// still answer, or even list streams, while YouTube lets them fetch none.
async fn plays(kind: Kind, server: &str) -> bool {
    let Ok(found) = ask(kind, server, PROBE_VIDEO).await else {
        return false;
    };
    let (false, Some(audio)) = (found.read.video.is_empty(), found.read.audio.first()) else {
        return false;
    };
    let Ok(mut response) = http::client()
        .get(&audio.0)
        .header("Range", "bytes=0-1023")
        .send()
        .await
    else {
        return false;
    };
    matches!(response.status().as_u16(), 200 | 206)
        && response
            .chunk()
            .await
            .ok()
            .flatten()
            .is_some_and(|c| !c.is_empty())
}

/// The servers a public list names: Piped's documentation table or
/// kavin.rocks's JSON status list, or Invidious's instances JSON.
fn parse_list(kind: Kind, text: &str) -> Vec<String> {
    let json: Option<Value> = serde_json::from_str(text).ok();
    let mut found: Vec<String> = Vec::new();
    let mut add = |s: Option<String>| {
        if let Some(s) = s.filter(|s| !found.contains(s)) {
            found.push(s);
        }
    };
    match (kind, json) {
        (Kind::Piped, Some(Value::Array(list))) => {
            for entry in list.iter().filter(|e| e["up_to_date"] != false) {
                add(entry["api_url"].as_str().and_then(normalize));
            }
        }
        (Kind::Piped, None) => {
            for cell in text
                .lines()
                .filter(|l| l.contains('|'))
                .flat_map(|l| l.split('|'))
            {
                let cell = cell.trim();
                if cell.starts_with("https://") && !cell.contains([' ', '(', ')', '[', ']']) {
                    add(normalize(cell));
                }
            }
        }
        (Kind::Invidious, Some(Value::Array(list))) => {
            for entry in &list {
                let info = &entry[1];
                if info["type"] == "https" && info["api"] == true {
                    let uri = info["uri"]
                        .as_str()
                        .map(str::to_owned)
                        .or_else(|| entry[0].as_str().map(|h| format!("https://{h}")));
                    add(uri.as_deref().and_then(normalize));
                }
            }
            found.truncate(30);
        }
        _ => {}
    }
    found
}

/// Downloads the public lists; keeps the old one when none answers.
async fn update_catalog(kind: Kind) {
    let mut found: Vec<String> = Vec::new();
    for list in kind.lists() {
        let answer = async {
            let response = http::client().get(*list).send().await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            http::read_capped(response).await
        };
        match tokio::time::timeout(ASK_TIMEOUT, answer)
            .await
            .ok()
            .flatten()
        {
            Some(body) => {
                for server in parse_list(kind, &String::from_utf8_lossy(&body)) {
                    if !found.contains(&server) {
                        found.push(server);
                    }
                }
            }
            None => crate::app_warn!("could not read the {} server list {list}", kind.name()),
        }
    }
    if !found.is_empty() {
        with(kind, |s| {
            s.catalog = found;
            s.updated = now();
        });
        save(kind);
    }
}

fn catalog(s: &Servers, kind: Kind) -> Vec<String> {
    let mut all: Vec<String> = kind.known().iter().map(|s| (*s).to_owned()).collect();
    for server in &s.catalog {
        if !all.contains(server) {
            all.push(server.clone());
        }
    }
    all
}

/// Probes [servers], the last one that worked first, a few at a time.
async fn measure(kind: Kind, mut servers: Vec<String>) {
    if let Some(last) = with(kind, |s| s.last_good.clone())
        && let Some(at) = servers.iter().position(|s| *s == last)
    {
        let last = servers.remove(at);
        servers.insert(0, last);
    }
    let mut running = tokio::task::JoinSet::new();
    let mut waiting = servers.into_iter();
    loop {
        while running.len() < PROBE_AT_ONCE {
            let Some(server) = waiting.next() else { break };
            running.spawn(async move {
                let start = Instant::now();
                let works = tokio::time::timeout(PROBE_TIMEOUT, plays(kind, &server))
                    .await
                    .unwrap_or(false);
                (server, works.then(|| start.elapsed().as_millis() as u64))
            });
        }
        let Some(Ok((server, ms))) = running.join_next().await else {
            break;
        };
        with(kind, |s| {
            if let Some(ms) = ms {
                s.timings.insert(server.clone(), ms);
            }
            s.tried.insert(server);
        });
    }
}

/// Sorts the measured servers fastest first and keeps the order.
fn publish(kind: Kind) -> Vec<String> {
    let (ranked, changed) = with(kind, |s| {
        let mut ranked: Vec<String> = s.timings.keys().cloned().collect();
        ranked.sort_by_key(|server| s.timings[server]);
        s.ranked = Some((Instant::now(), ranked.clone()));
        let changed = ranked
            .first()
            .is_some_and(|f| s.last_good.as_ref() != Some(f));
        if changed {
            s.last_good = ranked.first().cloned();
        }
        (ranked, changed)
    });
    crate::app_info!(
        "{} servers by speed: {}",
        kind.name(),
        ranked
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    if changed {
        save(kind);
    }
    ranked
}

/// Measures every server: the known ones at once, a list older than a day
/// downloaded meanwhile, and servers new in it after. Only when none of
/// the known ones answers is the new list waited for.
async fn rank(kind: Kind, one: tokio::sync::MutexGuard<'static, ()>) -> Vec<String> {
    let (before, stale) = with(kind, |s| {
        s.timings.clear();
        s.tried.clear();
        s.measuring = true;
        (
            catalog(s, kind),
            now().saturating_sub(s.updated) > CATALOG_FOR,
        )
    });
    let update = tokio::spawn(async move {
        if stale {
            update_catalog(kind).await;
        }
    });
    measure(kind, before.clone()).await;
    let rest = async move {
        let _ = update.await;
        let new: Vec<String> = with(kind, |s| catalog(s, kind))
            .into_iter()
            .filter(|s| !before.contains(s))
            .collect();
        measure(kind, new).await;
    };
    if with(kind, |s| s.timings.is_empty()) {
        rest.await;
    } else {
        tokio::spawn(async move {
            let _one = one;
            rest.await;
            publish(kind);
        });
    }
    with(kind, |s| s.measuring = false);
    publish(kind)
}

/// How long a measurement that found [servers] stands: finding none takes
/// half a minute, which not every refused video waits for anew.
fn stands_for(servers: &[String]) -> Duration {
    if servers.is_empty() {
        PAUSE
    } else {
        RANKED_FOR
    }
}

/// Held while a network's servers are measured, so no two measurements run
/// at once.
static RANKING: [tokio::sync::Mutex<()>; 2] = [const { tokio::sync::Mutex::const_new(()) }; 2];

/// Servers to try, fastest first, measured again every few hours; videos
/// refused at once share one measurement.
async fn servers(kind: Kind) -> Vec<String> {
    let known = || {
        with(kind, |s| s.ranked.clone())
            .filter(|(at, ranked)| at.elapsed() < stands_for(ranked))
            .map(|(_, ranked)| ranked)
    };
    if let Some(ranked) = known() {
        return ranked;
    }
    let one = RANKING[kind as usize].lock().await;
    match known() {
        Some(ranked) => ranked,
        None => rank(kind, one).await,
    }
}

/// [kind]'s streams for [id] from the named server, or from the two
/// fastest in turn. After three videos in a row failed, the network is
/// skipped for ten minutes.
async fn fetch(kind: Kind, id: &str, named: Option<String>) -> Result<Found, String> {
    if with(kind, |s| s.paused_until.is_some_and(|t| Instant::now() < t)) {
        return Err(match kind {
            Kind::Piped => message("Piped failed repeatedly; skipping it for now", &[]),
            Kind::Invidious => message("Invidious has failed recently, temporarily disabled", &[]),
        });
    }
    let order = match named.clone() {
        Some(server) => vec![server],
        None => servers(kind).await.into_iter().take(2).collect(),
    };
    let mut last = String::new();
    for server in &order {
        match ask(kind, server, id).await {
            Ok(found) => {
                with(kind, |s| s.failures = 0);
                return Ok(found);
            }
            Err(e) => {
                crate::app_warn!(
                    "{} server {server} could not resolve {id}: {e}",
                    kind.name()
                );
                last = e;
                if named.is_none() {
                    with(kind, |s| {
                        if let Some((_, ranked)) = &mut s.ranked {
                            ranked.retain(|r| r != server);
                            ranked.push(server.clone());
                        }
                    });
                }
            }
        }
    }
    with(kind, |s| {
        s.failures += 1;
        if s.failures >= 3 {
            s.failures = 0;
            s.paused_until = Some(Instant::now() + PAUSE);
        }
    });
    Err(match (kind, order.is_empty()) {
        (Kind::Piped, true) => message("No Piped servers available", &[]),
        (Kind::Invidious, true) => message("No Invidious instance available", &[]),
        (Kind::Piped, false) => message("Piped failed to resolve: {0}", &[&last]),
        (Kind::Invidious, false) => message("Invidious parsing failed: {0}", &[&last]),
    })
}

/// [found] for the player with [settings]: the core's picks joined.
fn playable(found: Found, settings: &Settings) -> Option<(Playable, Addresses)> {
    let read = &found.read;
    if read.live {
        return None;
    }
    let streams: Vec<RelayStream> = read
        .video
        .iter()
        .map(|s| RelayStream(s.2, s.1.clone(), s.3))
        .collect();
    let bitrates: Vec<i64> = read.audio.iter().map(|s| s.3).collect();
    let video = &read.video[stream_pick::relay_video(&streams, settings)?];
    let audio = &read.audio[stream_pick::relay_audio(&bitrates, settings)?];
    let qualities = stream_pick::relay_heights(&streams, settings)
        .into_iter()
        .map(|h| Quality {
            height: h as f64,
            label: format!("{h}P"),
        })
        .collect();
    crate::app_info!("playing from {}", found.server);
    Some((
        Playable {
            source: 0.0,
            title: found.title,
            height: video.2 as f64,
            codec: video.1.clone(),
            seconds: found.seconds,
            qualities,
            heatmap: String::new(),
            storyboard: None,
            subtitles: Vec::new(),
            language: String::new(),
            audio_languages: Vec::new(),
            sound_only: false,
            note: String::new(),
            software: false,
            live: false,
        },
        Addresses {
            id: String::new(),
            video: video.0.clone(),
            audio: Some(audio.0.clone()),
            user_agent: String::new(),
            proxy: None,
            subtitles: Vec::new(),
            speech: None,
            loudness: None,
            storyboard: None,
            live: None,
            ended: None,
        },
    ))
}

/// The networks to try for a video, the chosen one first: normally only
/// the one the playback source names, and only without subtitles, which these
/// servers do not give the player; after YouTube refused it, both.
pub(crate) fn order(refused: bool, subtitles: bool) -> Vec<Kind> {
    let choice = CHOICE.read().expect("lock poisoned by a panic");
    let preferred = match choice.source.as_str() {
        "pipedAuto" | "pipedCustom" => Some(Kind::Piped),
        "invidiousAuto" | "invidiousCustom" => Some(Kind::Invidious),
        _ => None,
    };
    if !refused {
        return preferred.filter(|_| !subtitles).into_iter().collect();
    }
    if !choice.fallback {
        return Vec::new();
    }
    let mut all: Vec<Kind> = preferred.into_iter().collect();
    for kind in [Kind::Piped, Kind::Invidious] {
        if !all.contains(&kind) {
            all.push(kind);
        }
    }
    all
}

/// The server the user named for [kind], if any.
fn named(kind: Kind) -> Option<String> {
    let choice = CHOICE.read().expect("lock poisoned by a panic");
    match (kind, choice.source.as_str()) {
        (Kind::Piped, "pipedCustom") => normalize(&choice.piped),
        (Kind::Invidious, "invidiousCustom") => normalize(&choice.invidious),
        _ => None,
    }
}

/// The mp4 streams with picture and sound together that Piped, else
/// Invidious, lists for [id], for a TV to play from one address.
pub(crate) async fn muxed(id: &str) -> Option<Vec<Muxed>> {
    for kind in [Kind::Piped, Kind::Invidious] {
        match fetch(kind, id, named(kind)).await {
            Ok(found) if !found.read.live && !found.read.muxed.is_empty() => {
                return Some(
                    found
                        .read
                        .muxed
                        .into_iter()
                        .map(|s| Muxed(s.0, s.1, s.2, s.3))
                        .collect(),
                );
            }
            Ok(_) => {}
            Err(e) => crate::app_warn!("Cast: {} could not resolve: {e}", kind.name()),
        }
    }
    None
}

/// The first of [kinds] that plays [id], or none.
pub(crate) async fn resolve(
    kinds: Vec<Kind>,
    id: &str,
    settings: &Settings,
) -> Option<(Playable, Addresses)> {
    for kind in kinds {
        match fetch(kind, id, named(kind)).await {
            Ok(found) => {
                if let Some((shown, mut addresses)) = playable(found, settings) {
                    addresses.id = id.to_owned();
                    return Some((shown, addresses));
                }
            }
            Err(e) => crate::app_warn!("{e}; not using {}", kind.name()),
        }
    }
    None
}

/// A server on the list: its address and last measurement.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RelayServer {
    pub address: String,
    pub host: String,
    /// The last response time in ms; none when not measured or it did not
    /// answer (see `tried`).
    pub ms: Option<f64>,
    pub tried: bool,
}

/// A network's servers: answering fastest first, then unmeasured, then
/// unreachable.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RelayList {
    pub servers: Vec<RelayServer>,
    /// When the public list was downloaded, in ms since 1970; none if never.
    pub updated: Option<f64>,
    pub measuring: bool,
}

fn list(kind: Kind) -> RelayList {
    with(kind, |s| {
        let rank = |server: &String| {
            s.timings
                .get(server)
                .copied()
                .unwrap_or(if s.tried.contains(server) {
                    1 << 31
                } else {
                    1 << 30
                })
        };
        let mut servers = catalog(s, kind);
        servers.sort_by_key(rank);
        RelayList {
            servers: servers
                .into_iter()
                .map(|address| RelayServer {
                    host: host_of(&address).unwrap_or_default(),
                    ms: s.timings.get(&address).map(|ms| *ms as f64),
                    tried: s.tried.contains(&address),
                    address,
                })
                .collect(),
            updated: (s.updated > 0).then_some(s.updated as f64 * 1000.0),
            measuring: s.measuring,
        }
    })
}

/// Piped and Invidious servers.
#[module]
pub struct Relays;

#[module]
impl Relays {
    /// Uses the playback [source] with the named servers and the fallback
    /// switch; the chosen network's servers are measured meanwhile, so the
    /// first video does not wait for it.
    pub fn set(source: String, piped: String, invidious: String, fallback: bool) {
        let kind = match source.as_str() {
            "pipedAuto" => Some(Kind::Piped),
            "invidiousAuto" => Some(Kind::Invidious),
            _ => None,
        };
        *CHOICE.write().expect("lock poisoned by a panic") = Choice {
            source,
            piped,
            invidious,
            fallback,
        };
        if let Some(kind) = kind {
            http::runtime().spawn(servers(kind));
        }
    }

    /// `text` as the server address it is read as; none when it is not one.
    pub fn normalize(text: String) -> Option<String> {
        normalize(&text)
    }

    /// `kind`'s (`piped` or `invidious`) servers as last measured.
    pub fn servers(kind: String) -> RelayList {
        Kind::of(&kind).map_or(
            RelayList {
                servers: Vec::new(),
                updated: None,
                measuring: false,
            },
            list,
        )
    }

    /// Measures `kind`'s servers again, after downloading the public list
    /// first when `update`.
    pub async fn measure(kind: String, update: bool) -> Result<RelayList, String> {
        let kind = Kind::of(&kind).ok_or_else(|| "unknown".to_owned())?;
        on_core(async move {
            if update {
                update_catalog(kind).await;
            }
            let one = RANKING[kind as usize].lock().await;
            // Videos asking meanwhile wait for this measurement.
            with(kind, |s| s.ranked = None);
            rank(kind, one).await;
            Ok(list(kind))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_video_or_a_whole_file_is_no_failure_of_the_server() {
        let read = |answer: Value| relay_video::piped(answer.as_object().expect("an object"));
        assert!(nothing(&read(
            json!({"videoStreams": [], "audioStreams": []})
        )));
        assert!(!nothing(&read(json!({"livestream": true}))));
        let whole = json!({"videoStreams": [{"url": "https://a.example/v", "videoOnly": false,
            "quality": "360p", "codec": "avc1", "height": 360, "mimeType": "video/mp4"}]});
        assert!(!nothing(&read(whole)));
    }

    #[test]
    fn finding_no_server_stands_for_a_while_too() {
        assert_eq!(stands_for(&[]), PAUSE);
        assert_eq!(stands_for(&["https://a.example".to_owned()]), RANKED_FOR);
    }

    #[test]
    fn addresses_are_read_as_https_servers() {
        assert_eq!(
            normalize(" pipedapi.kavin.rocks/ ").as_deref(),
            Some("https://pipedapi.kavin.rocks")
        );
        assert_eq!(
            normalize("https://Yewtu.be:8443/api/").as_deref(),
            Some("https://yewtu.be:8443/api")
        );
        assert_eq!(normalize("http://yewtu.be"), None);
        assert_eq!(normalize("https://user@yewtu.be"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn only_the_servers_own_hosts_and_youtube_may_be_played() {
        let trusted = vec!["proxy.example.org".to_owned()];
        assert!(allowed(
            "https://proxy.example.org/videoplayback?x",
            &trusted
        ));
        assert!(allowed(
            "https://rr1---sn.googlevideo.com/videoplayback",
            &trusted
        ));
        assert!(!allowed("http://proxy.example.org/v", &trusted));
        assert!(!allowed("https://other.example.org/v", &trusted));
        assert!(!allowed("https://127.0.0.1/v", &["127.0.0.1".to_owned()]));
        assert!(!allowed("https://[::1]/v", &["[::1]".to_owned()]));
        assert!(!allowed("https://nas.local/v", &["nas.local".to_owned()]));
        assert!(!allowed("https://2130706433/v", &["2130706433".to_owned()]));
        assert!(!allowed("https://a@proxy.example.org/v", &trusted));
    }

    #[test]
    fn addresses_inside_the_network_are_found() {
        for inside in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(is_inside(inside.parse().unwrap()), "{inside}");
        }
        assert!(!is_inside("8.8.8.8".parse().unwrap()));
        assert!(!is_inside("2001:4860::8888".parse().unwrap()));
    }

    #[test]
    fn invidious_paths_and_http_self_addresses_are_made_whole() {
        let server = "https://inv.example.org";
        let host = "inv.example.org";
        assert_eq!(
            whole(server, host, "/latest_version?id=x"),
            "https://inv.example.org/latest_version?id=x"
        );
        assert_eq!(
            whole(server, host, "http://inv.example.org/v"),
            "https://inv.example.org/v"
        );
        assert_eq!(
            whole(server, host, "http://other.org/v"),
            "http://other.org/v"
        );
    }

    #[test]
    fn public_lists_are_read() {
        let table = "| Instance | API |\n|---|---|\n| kavin | https://pipedapi.kavin.rocks |\n| bad | https://x.org (down) |";
        assert_eq!(
            parse_list(Kind::Piped, table),
            vec!["https://pipedapi.kavin.rocks"]
        );
        let status = r#"[{"api_url":"https://a.org","up_to_date":true},{"api_url":"https://b.org","up_to_date":false}]"#;
        assert_eq!(parse_list(Kind::Piped, status), vec!["https://a.org"]);
        let instances = r#"[["yewtu.be",{"type":"https","api":true,"uri":"https://yewtu.be"}],["x.onion",{"type":"onion","api":true}],["c.org",{"type":"https","api":false}]]"#;
        assert_eq!(
            parse_list(Kind::Invidious, instances),
            vec!["https://yewtu.be"]
        );
    }

    #[test]
    fn the_chosen_network_goes_first_and_only_without_subtitles() {
        *CHOICE.write().unwrap() = Choice {
            source: "invidiousAuto".into(),
            piped: String::new(),
            invidious: String::new(),
            fallback: true,
        };
        assert_eq!(order(false, false), vec![Kind::Invidious]);
        assert!(order(false, true).is_empty());
        assert_eq!(order(true, true), vec![Kind::Invidious, Kind::Piped]);
        *CHOICE.write().unwrap() = Choice {
            source: "youtube".into(),
            piped: String::new(),
            invidious: String::new(),
            fallback: false,
        };
        assert!(order(false, false).is_empty());
        assert!(order(true, false).is_empty());
    }
}
