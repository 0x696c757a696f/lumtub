//! Casting to a TV or a speaker (lib/cast/cast_controller.dart,
//! lib/app/cast_actions.dart, lib/ui/cast_ui.dart): DLNA renderers,
//! Chromecasts and AirPlay receivers found on the LAN (`cast_dlna`,
//! `cast_mdns`, `cast_airplay`); speakers, which play sound only, are sent
//! the AAC track alone as `audio/mp4`, as is any device the user wants no
//! picture on, and AirPlay 2 speakers get the sound from the core itself,
//! several at once in step (`cast_speakers`). The
//! subtitles shown in the player cast with the video (`cast_subtitles`),
//! the one cast session at a time with its status polled from the device,
//! and the stream the device is handed: the
//! picture and sound of a yt-dlp extraction joined by the core's cast
//! server (`lumtub_cast::cast`) into an MPEG transport stream, HLS, MP4 or
//! Matroska, or one progressive mp4 with both.
//!
//! The page polls: [Cast::found] for a search and [Cast::take] for the
//! session, as it polls `Chat.take`.

use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_cast::cast::{Ask, Server};
use lumtub_player::relay::Web;
use lumtub_subtitle::subtitle_rows::Cue;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::cast_airplay::{self, AirPlay, PIN_NEEDED};
use crate::cast_media::{self, Split};
use crate::cast_speakers::Speakers;
use crate::cast_subtitles::{self, Subtitles};
use crate::proxy;
use crate::relay;
use crate::stream;
use crate::youtube::{message, on_core};
use crate::{cast_dlna, cast_mdns};

/// How long a search for devices lasts.
const SEARCH: Duration = Duration::from_secs(6);
/// How often the device is asked for its status.
const POLL: Duration = Duration::from_secs(1);
/// The same while the page has not taken the session, its window hidden or
/// minimised.
const POLL_HIDDEN: Duration = Duration::from_secs(5);
/// Failed status requests in a row after which the device has gone away.
const MISSES: u32 = 8;
/// How often the cast server's log is read and the stream addresses are
/// looked at.
const WATCH: Duration = Duration::from_secs(5);
/// The addresses are renewed once they expire within this many seconds.
const RENEW_WITHIN: u64 = 20 * 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Protocol {
    Dlna,
    Chromecast,
    AirPlay,
}

impl Protocol {
    fn name(self) -> &'static str {
        match self {
            Protocol::Dlna => "dlna",
            Protocol::Chromecast => "chromecast",
            Protocol::AirPlay => "airplay",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum State {
    Loading,
    Playing,
    Paused,
    Stopped,
}

/// What a device reports about the playback it was given, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Status {
    pub(crate) state: State,
    pub(crate) position: f64,
    pub(crate) duration: f64,
}

/// What a TV or speaker is asked to play.
#[derive(Clone)]
pub(crate) struct Media {
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) mime: String,
    pub(crate) start: f64,
    /// Where in the video the stream begins, for a stream the app joins
    /// itself: the device counts its position from there.
    pub(crate) offset: f64,
    /// The video's length, when the device cannot tell it from the stream.
    pub(crate) duration: Option<f64>,
    /// The same video streamed from another position, for a stream the
    /// device cannot seek in itself.
    pub(crate) restart: Option<Arc<Joined>>,
    /// The subtitles shown when the cast began, timed to this stream.
    pub(crate) subtitles: Option<Subtitles>,
    /// The stream is the sound alone, shown to the device as a music track.
    pub(crate) audio_only: bool,
    /// The artist or channel and the picture address of a sound-only
    /// stream, for the device's own display.
    pub(crate) artist: Option<String>,
    pub(crate) image: Option<String>,
}

/// A device that plays an address it is handed, whichever protocol it
/// speaks. Failures are short messages.
pub(crate) trait Device: Send + Sync {
    /// Starts [media] at [Media::start].
    fn load(&self, media: &Media) -> Result<(), String>;
    fn play(&self) -> Result<(), String>;
    fn pause(&self) -> Result<(), String>;
    fn seek(&self, position: f64) -> Result<(), String>;
    /// Stops playback and lets go of the device.
    fn stop(&self);
    /// The current state, or none when the device did not answer.
    fn status(&self) -> Option<Status>;
    /// Drops connections without stopping playback.
    fn close(&self);
    /// The device as an AirPlay receiver, which pairs.
    fn airplay(&self) -> Option<&AirPlay> {
        None
    }
    /// The device as AirPlay 2 speakers playing together, which have a
    /// volume each.
    fn speakers(&self) -> Option<&Speakers> {
        None
    }
}

/// A device found on the LAN.
pub(crate) struct Found {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) protocol: Protocol,
    /// The renderer runs on an iPhone, iPad or Mac, where players take a
    /// transport stream only as HLS.
    pub(crate) apple: bool,
    /// The device plays sound only (a speaker or a speaker group).
    pub(crate) audio_only: bool,
    /// The device's address and a port it listens on, to find which of
    /// this computer's addresses reaches it.
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) device: Arc<dyn Device>,
}

/// Where the searches hand the devices they find.
pub(crate) type Emit = Arc<dyn Fn(Found) + Send + Sync>;

/// The devices found, by id, for [Cast::start] to pick from.
static DEVICES: LazyLock<Mutex<HashMap<String, Arc<Found>>>> = LazyLock::new(Mutex::default);

/// A device the page lists.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastDevice {
    pub id: String,
    pub name: String,
    /// `dlna`, `chromecast` or `airplay`.
    pub protocol: String,
    /// It plays sound only: a speaker or a speaker group.
    pub audio_only: bool,
    /// An AirPlay 2 speaker that can play with others: it is ticked, not
    /// picked.
    pub speaker: bool,
}

/// How a start went: the receiver that wants its PIN first, if any, and
/// the speakers that could not play.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastStarted {
    /// The id of the AirPlay receiver to pair with (`pair_start`) before
    /// starting again; empty once the cast began.
    pub pin: String,
    /// One message for each speaker of a group that could not play.
    pub failed: Vec<String>,
}

/// The volume of every speaker playing together, and of all at once.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastVolumes {
    pub master: f64,
    pub speakers: Vec<CastSpeaker>,
}

/// One speaker of a group and its volume, 0 to 1.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastSpeaker {
    pub id: String,
    pub name: String,
    pub volume: f64,
}

/// What a search found since the page last asked.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastFound {
    pub devices: Vec<CastDevice>,
    pub searching: bool,
}

struct Search {
    closed: Arc<AtomicBool>,
    found: Arc<Mutex<Vec<CastDevice>>>,
    running: Arc<AtomicUsize>,
}

static SEARCHES: LazyLock<Mutex<HashMap<u32, Search>>> = LazyLock::new(Mutex::default);
static NEXT_SEARCH: AtomicU64 = AtomicU64::new(1);

/// The one cast session: the device, what it last reported, and the
/// controls the casting bar uses.
#[derive(Default)]
struct Session {
    active: Option<Active>,
    /// The last failure, in a short message; cleared by the next action.
    error: Option<String>,
    /// A sentence for the page to show once.
    notice: Option<String>,
    /// Counts starts, so only the newest one keeps its device.
    starts: u64,
}

struct Active {
    serial: u64,
    device: Arc<dyn Device>,
    name: String,
    protocol: Protocol,
    /// The id of the video being cast.
    video: String,
    media: Media,
    status: Status,
    seen_playing: bool,
    /// A seek is loading the stream anew: what the device reports meanwhile
    /// is of the old one.
    seeking: bool,
    misses: u32,
}

static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(Mutex::default);

fn session() -> std::sync::MutexGuard<'static, Session> {
    SESSION.lock().expect("lock poisoned by a panic")
}

/// The session as the page shows it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CastSession {
    pub active: bool,
    /// The device's name.
    pub device: String,
    pub protocol: String,
    pub title: String,
    /// The id of the video being cast.
    pub video: String,
    /// `loading`, `playing`, `paused` or `stopped`.
    pub state: String,
    pub position: f64,
    pub duration: f64,
    pub error: Option<String>,
    /// Said once: the TV has not asked for the video.
    pub notice: Option<String>,
    /// AirPlay 2 speakers play together, each with a volume.
    pub speakers: bool,
}

/// Runs [work], which blocks, away from the caller's thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    lumtub_net::http::runtime()
        .spawn_blocking(work)
        .await
        .expect("a cast task panicked")
}

/// The subtitle lines cast with a video, in [language].
#[derive(Clone)]
struct Words {
    cues: Vec<Cue>,
    language: Option<String>,
}

/// The stream joined by the core's cast server from a position: what the
/// device is handed when it cannot seek in it and the app starts it again.
pub(crate) struct Joined {
    video: String,
    title: String,
    /// `mp4`, `ts`, `hls`, `mkv`, or `audio` for the sound alone.
    kind: &'static str,
    duration: Option<f64>,
    /// This computer's address on the network the device is on.
    here: String,
    port: u16,
    user_agent: Option<String>,
    /// The http proxy the cast server fetches YouTube through, and yt-dlp's
    /// own choice, when it is renewed.
    proxy: Option<String>,
    ytdlp_proxy: Option<String>,
    /// The subtitles cast, from the start of the video.
    words: Words,
    /// Chromecast reads the subtitles from a file even beside a stream that
    /// carries them.
    chromecast: bool,
    /// The picture and sound addresses now, renewed before they expire.
    split: Mutex<Split>,
    /// The artist or channel and the picture address of a sound-only
    /// stream.
    artist: Option<String>,
    image: Option<String>,
    /// AirPlay 2 speakers play the sound itself from the very position, not
    /// from the segment the stream begins at.
    speakers: bool,
}

const MIMES: [(&str, &str); 4] = [
    ("audio", "audio/mp4"),
    ("hls", "application/vnd.apple.mpegurl"),
    ("ts", "video/mpeg"),
    ("mkv", "video/x-matroska"),
];

impl Joined {
    fn current(&self) -> Split {
        self.split.lock().expect("lock poisoned by a panic").clone()
    }

    /// The stream from [at] seconds; the keyframe before it is where it
    /// begins.
    pub(crate) fn media(&self, at: f64) -> Result<Media, String> {
        self.media_once(at, false)
    }

    fn media_once(&self, at: f64, again: bool) -> Result<Media, String> {
        let split = self.current();
        let target = |url: &str, size: u64| {
            let mut target = json!({"url": url, "size": size});
            if let Some(agent) = &self.user_agent {
                target["userAgent"] = json!(agent);
            }
            if let Some(proxy) = &self.proxy {
                target["proxy"] = json!(proxy);
            }
            target
        };
        let mut ask = json!({
            "audio": target(&split.audio, split.audio_size),
            "startMs": (at.max(0.0) * 1000.0) as u64,
            "kind": self.kind,
        });
        if !split.is_sound() {
            ask["video"] = target(&split.video, split.video_size);
        }
        if let Some(duration) = self.duration {
            ask["durationMs"] = json!((duration * 1000.0) as u64);
        }
        // HLS and MKV carry the lines inside the stream, timed from the start
        // of the video; there no other subtitle file goes with them.
        let inside = matches!(self.kind, "hls" | "mkv") && !self.words.cues.is_empty();
        if inside {
            ask["subtitles"] = json!({
                "language": self.words.language.clone().unwrap_or_default(),
                "cues": self.words.cues.iter().map(|Cue(s, e, t)| json!([s, e, t])).collect::<Vec<_>>(),
            });
        }
        let ask: Ask = serde_json::from_value(ask).map_err(|e| e.to_string())?;
        match server()?.0.register(ask) {
            Ok((path, begins)) => {
                if split.is_sound() {
                    crate::app_info!(
                        "Casting the sound alone (format {}) joined by lumtub_core from {} s",
                        split.audio_format,
                        begins as u64
                    );
                } else {
                    crate::app_info!(
                        "Casting {}p{} {} joined by lumtub_core from {} s as {}{}",
                        split.height,
                        split.fps,
                        split.codec,
                        begins as u64,
                        self.kind,
                        if inside {
                            format!(" with {} subtitle lines inside", self.words.cues.len())
                        } else {
                            String::new()
                        }
                    );
                }
                // The device counts time from where this stream begins.
                let subtitles = (!self.words.cues.is_empty() && !(inside && !self.chromecast))
                    .then(|| {
                        let offset = (begins * 1000.0).round() as i64;
                        cast_subtitles::serve(
                            &self.words.cues,
                            &self.here,
                            offset,
                            self.words.language.clone(),
                        )
                        .inspect_err(|e| {
                            crate::app_warn!("Cast: could not serve the subtitles: {e}")
                        })
                        .ok()
                    })
                    .flatten();
                Ok(Media {
                    url: format!("http://{}:{}{path}", self.here, self.port),
                    title: self.title.clone(),
                    mime: MIMES
                        .iter()
                        .find(|(kind, _)| *kind == self.kind)
                        .map_or("video/mp4", |(_, mime)| mime)
                        .to_owned(),
                    // Speakers are sent decoded sound, which the core starts at
                    // the very position; other devices start where the stream
                    // does.
                    start: if self.speakers && at > begins {
                        at - begins
                    } else {
                        0.0
                    },
                    offset: begins,
                    duration: self.duration,
                    restart: None,
                    subtitles,
                    audio_only: split.is_sound(),
                    artist: self.artist.clone(),
                    image: self.image.clone(),
                })
            }
            // An address YouTube refuses at once is asked for anew, once.
            Err(e) if !again && (e.contains("answered 403") || e.contains("answered 410")) => {
                crate::app_warn!(
                    "Cast: YouTube refused the stream addresses ({e}); resolving again"
                );
                self.renew();
                if self.current() == split {
                    return Err(e);
                }
                self.media_once(at, true)
            }
            Err(e) => Err(e),
        }
    }

    /// Resolves the video again and gives the cast server the new
    /// addresses of the two streams.
    fn renew(&self) {
        let fresh = lumtub_net::http::runtime()
            .handle()
            .block_on(crate::account::info(
                &self.video,
                &stream::settings(&[], 0),
                self.ytdlp_proxy.as_deref(),
            ));
        let Ok((fresh, _)) = fresh else {
            crate::app_warn!("Cast: could not renew the stream addresses");
            return;
        };
        let current = self.current();
        let Some(next) = current.renewed_from(&fresh) else {
            crate::app_warn!("Cast: the new extraction lacks the formats of the streams");
            return;
        };
        let Some(server) = SERVER.get() else {
            return;
        };
        let picture = if current.is_sound() {
            0
        } else {
            server.renew(&current.video, &next.video)
        };
        let taken = picture + server.renew(&current.audio, &next.audio);
        crate::app_info!("Cast: renewed the stream addresses ({taken} streams)");
        *self.split.lock().expect("lock poisoned by a panic") = next;
    }

    /// Whether the addresses expire soon, by their `expire`.
    fn expires_soon(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.current()
            .expires()
            .is_some_and(|at| at.saturating_sub(now) < RENEW_WITHIN)
    }
}

static SERVER: OnceLock<Server> = OnceLock::new();

/// The cast server and its port, started, or opened again after it closed
/// for being idle.
fn server() -> Result<(&'static Server, u16), String> {
    let server = match SERVER.get() {
        Some(server) => server,
        None => {
            let started = Server::start(Arc::new(Web::default())).map_err(|e| e.to_string())?;
            SERVER.get_or_init(|| started)
        }
    };
    match server.listen() {
        Ok(port) if port != 0 => Ok((server, port)),
        _ => Err("the cast server could not listen".to_owned()),
    }
}

/// Whether [found] is an AirPlay 2 speaker that plays with others.
fn is_speaker(found: &Found) -> bool {
    found.audio_only && found.device.airplay().is_some_and(AirPlay::streams_audio)
}

/// The device [id] a search found, which is an AirPlay receiver.
fn airplay_found(id: &str) -> Result<Arc<Found>, String> {
    DEVICES
        .lock()
        .expect("lock poisoned by a panic")
        .get(id)
        .filter(|found| found.device.airplay().is_some())
        .cloned()
        .ok_or_else(|| "The device was not found".to_owned())
}

/// This computer's address on the network [found] is on.
fn address_facing(found: &Found) -> Result<String, String> {
    let address = (found.host.as_str(), found.port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("no address")?;
    let socket =
        TcpStream::connect_timeout(&address, Duration::from_secs(4)).map_err(|e| e.to_string())?;
    Ok(socket
        .local_addr()
        .map_err(|e| e.to_string())?
        .ip()
        .to_string())
}

/// The kind of stream to give [found]: Apple's players take a transport
/// stream only as HLS; TVs take it whole. A format chosen for the device
/// wins; TS and HLS carry H.264 and AAC only.
fn stream_kind(format: &str, split: &Split, found: &Found) -> &'static str {
    match format {
        "ts" | "hls" if !split.fits_transport_stream() => "mp4",
        "ts" => "ts",
        "hls" => "hls",
        "mkv" => "mkv",
        "mp4" => "mp4",
        _ if found.protocol == Protocol::Dlna && split.fits_transport_stream() => {
            if found.apple {
                "hls"
            } else {
                "ts"
            }
        }
        _ if found.protocol == Protocol::AirPlay && split.fits_transport_stream() => "hls",
        _ => "mp4",
    }
}

fn no_stream() -> String {
    message(
        "No stream can be cast (a single MP4 address with sound is needed)",
        &[],
    )
}

/// What is cast of a video.
struct Want {
    id: String,
    title: String,
    start: f64,
    max_height: u32,
    format: String,
    /// The subtitle lines cast with the video.
    words: Words,
    /// The sound alone, for a speaker or a device the user wants no picture
    /// on, with the artist and cover picture the device shows.
    sound: Option<Look>,
}

/// How a device shows the sound it is cast.
struct Look {
    artist: Option<String>,
    image: Option<String>,
}

/// Who a speaker names for yt-dlp's answer `info`: the song's artists,
/// else `channel`, else the channel of the answer.
fn shown_artist(info: &Value, channel: Option<&str>) -> Option<String> {
    let names: Vec<&str> = match info["artists"].as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).collect(),
        None => info["artist"].as_str().into_iter().collect(),
    };
    let names = names.join(", ");
    Some(names)
        .filter(|n| !n.trim().is_empty())
        .or_else(|| channel.map(str::to_owned))
        .or_else(|| info["channel"].as_str().map(str::to_owned))
}

/// What to cast of video [want] to [found]: the picture and sound streams
/// joined by the core's cast server when YouTube has a better picture apart
/// than together (up to its maximum height), else one progressive mp4 with
/// sound, from the yt-dlp extraction or from a Piped or Invidious server,
/// with the subtitle words. For sound alone, the best AAC stream as
/// `audio/mp4` from the cast server.
async fn media_for(found: Arc<Found>, want: Want) -> Result<Media, String> {
    let Want {
        id,
        title,
        start,
        max_height,
        format,
        words,
        sound,
    } = want;
    let settings = stream::settings(&[], 0);
    let route = proxy::route().await;
    // As playback does: signed in when YouTube refuses without.
    let info = match crate::account::recent_info(&id, &settings, route.ytdlp.as_deref()).await {
        Ok((info, _)) => Some(info),
        Err(e) => {
            crate::app_warn!("Cast: yt-dlp could not resolve: {e}");
            None
        }
    };
    if let Some(look) = sound {
        let split = info
            .as_ref()
            .and_then(cast_media::sound)
            .ok_or_else(no_stream)?;
        let agent = info
            .as_ref()
            .and_then(|i| i.pointer("/http_headers/User-Agent"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let duration = info
            .as_ref()
            .and_then(|i| i.get("duration"))
            .and_then(Value::as_f64);
        // A song goes by its artists, as the speaker's screen shows it.
        let artist = info
            .as_ref()
            .and_then(|i| shown_artist(i, look.artist.as_deref()));
        return blocking(move || {
            let (_, port) = server()?;
            let joined = Arc::new(Joined {
                kind: "audio",
                video: id,
                title,
                duration,
                here: address_facing(&found)?,
                port,
                user_agent: agent,
                proxy: route.mpv,
                ytdlp_proxy: route.ytdlp,
                words: Words {
                    cues: Vec::new(),
                    language: None,
                },
                chromecast: false,
                split: Mutex::new(split),
                artist,
                image: look.image,
                speakers: found.device.speakers().is_some(),
            });
            let media = joined.media(start)?;
            Ok(Media {
                restart: Some(joined),
                ..media
            })
        })
        .await;
    }
    let mut source = info
        .as_ref()
        .and_then(|info| cast_media::source(info, &settings.disabled));
    if let Some(split) = info
        .as_ref()
        .and_then(|info| cast_media::split(info, max_height))
        .filter(|split| split.height > source.as_ref().map_or(0, |s| s.height))
    {
        let agent = info
            .as_ref()
            .and_then(|i| i.pointer("/http_headers/User-Agent"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let duration = info
            .as_ref()
            .and_then(|i| i.get("duration"))
            .and_then(Value::as_f64);
        let (video, proxy, ytdlp_proxy, height) =
            (id.clone(), route.mpv, route.ytdlp, split.height);
        let (title, format, found) = (title.clone(), format.clone(), found.clone());
        let words = words.clone();
        let joined = blocking(move || {
            let (_, port) = server()?;
            let joined = Arc::new(Joined {
                kind: stream_kind(&format, &split, &found),
                video,
                title,
                duration,
                here: address_facing(&found)?,
                port,
                user_agent: agent,
                proxy,
                ytdlp_proxy,
                words,
                chromecast: found.protocol == Protocol::Chromecast,
                split: Mutex::new(split),
                artist: None,
                image: None,
                speakers: false,
            });
            let media = joined.media(start)?;
            Ok::<_, String>(Media {
                restart: Some(joined),
                ..media
            })
        })
        .await;
        match joined {
            Ok(media) => return Ok(media),
            Err(e) => {
                crate::app_warn!("Cast: could not join the {height}p picture with its sound: {e}")
            }
        }
    }
    if source.is_none() {
        source = relay::muxed(&id)
            .await
            .and_then(|streams| cast_media::relay_source(streams, &settings.disabled));
    }
    let source = source.ok_or_else(no_stream)?;
    crate::app_info!(
        "Casting the {}p file with picture and sound together",
        source.height
    );
    let subtitles = if words.cues.is_empty() {
        None
    } else {
        blocking(move || {
            address_facing(&found)
                .and_then(|host| cast_subtitles::serve(&words.cues, &host, 0, words.language))
                .inspect_err(|e| crate::app_warn!("Cast: could not serve the subtitles: {e}"))
                .ok()
        })
        .await
    };
    Ok(Media {
        url: source.url,
        title,
        mime: "video/mp4".to_owned(),
        start,
        offset: 0.0,
        duration: None,
        restart: None,
        subtitles,
        audio_only: false,
        artist: None,
        image: None,
    })
}

/// Ends the session; the device is told to stop only with [stop_device].
fn end(stop_device: bool) {
    let active = session().active.take();
    if let Some(active) = active {
        if stop_device {
            active.device.stop();
        } else {
            active.device.close();
        }
    }
}

/// Starts [media] on [found], replacing any session; when another start
/// came meanwhile, this one lets its device go.
fn begin(found: &Found, media: Media, video: String) -> Result<(), String> {
    let serial = {
        let mut now = session();
        now.starts += 1;
        now.starts
    };
    end(false);
    session().error = None;
    let device = found.device.clone();
    if let Err(e) = device.load(&media) {
        device.close();
        return Err(e);
    }
    let watched = media.restart.clone();
    {
        let mut now = session();
        if now.starts != serial {
            drop(now);
            device.close();
            return Ok(());
        }
        now.active = Some(Active {
            serial,
            device,
            name: found.name.clone(),
            protocol: found.protocol,
            video: video.clone(),
            status: Status {
                state: State::Loading,
                position: media.offset + media.start,
                duration: media.duration.unwrap_or(0.0),
            },
            media,
            seen_playing: false,
            seeking: false,
            misses: 0,
        });
    }
    std::thread::spawn(move || poll(serial));
    if let Some(joined) = watched {
        std::thread::spawn(move || watch(serial, &joined, &video));
    }
    Ok(())
}

/// When the page last took the session.
static TAKEN: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether the device is due another status request: [untaken] is how long
/// the page has not taken the session, [unasked] since the last request.
fn due(untaken: Duration, unasked: Duration) -> bool {
    untaken < POLL * 3 || unasked >= POLL_HIDDEN
}

/// Asks the device for its status every [POLL], or every [POLL_HIDDEN] while
/// nobody looks, while the session lives.
fn poll(serial: u64) {
    let mut asked = Instant::now();
    loop {
        std::thread::sleep(POLL);
        let untaken = TAKEN
            .lock()
            .expect("lock poisoned by a panic")
            .map_or(Duration::MAX, |at| at.elapsed());
        if !due(untaken, asked.elapsed()) {
            continue;
        }
        asked = Instant::now();
        if !refresh(serial) {
            return;
        }
    }
}

/// One status request; false once the session ended.
fn refresh(serial: u64) -> bool {
    let Some(device) = session()
        .active
        .as_ref()
        .filter(|a| a.serial == serial)
        .map(|a| a.device.clone())
    else {
        return false;
    };
    let next = device.status();
    let mut now = session();
    let Some(active) = now.active.as_mut().filter(|a| a.serial == serial) else {
        return false;
    };
    let Some(mut next) = next else {
        // A device that stays silent has gone away.
        active.misses += 1;
        if active.misses >= MISSES {
            now.error = Some("connection lost".to_owned());
            drop(now);
            end(false);
            return false;
        }
        return true;
    };
    active.misses = 0;
    if active.seeking {
        return true;
    }
    let media = &active.media;
    if media.offset > 0.0 || media.duration.is_some() {
        next.position += media.offset;
        next.duration = media.duration.unwrap_or(next.duration);
    }
    if next.state == State::Playing {
        active.seen_playing = true;
    }
    if next.state == State::Stopped && active.seen_playing {
        // Finished on the device, or stopped with its remote.
        drop(now);
        end(false);
        return false;
    }
    active.status = next;
    true
}

/// The newest watch of a joined stream; an older one ends.
static WATCHING: AtomicU64 = AtomicU64::new(0);

/// While a joined stream is cast: copies the cast server's log into the
/// app's, tells when the TV has not asked for the video, and renews the
/// stream addresses before YouTube lets them expire or once it has
/// refused one. It ends once the video was seen casting and no longer is,
/// or if it never started.
fn watch(serial: u64, joined: &Joined, video: &str) {
    WATCHING.store(serial, Ordering::SeqCst);
    let (mut seen, mut asked) = (false, false);
    for tick in 1u32.. {
        std::thread::sleep(WATCH);
        if WATCHING.load(Ordering::SeqCst) != serial {
            return;
        }
        let Some(server) = SERVER.get() else {
            return;
        };
        for line in server.take_log() {
            asked |= line.contains(" asked ");
            crate::app_info!("{line}");
        }
        if !asked && tick == 4 {
            crate::app_warn!("Cast: the device has not asked for the stream in 20 s");
            session().notice = Some(message(
                "The TV has not asked Lumtub for the video yet. If it does not start, a firewall on this computer may be blocking Lumtub; allow it on this network.",
                &[],
            ));
        }
        let casting = session().active.as_ref().is_some_and(|a| a.video == video);
        seen |= casting;
        if !casting && (seen || tick > 12) {
            return;
        }
        if joined.expires_soon() || server.expired() {
            joined.renew();
        }
    }
}

/// The devices the app tests list without a network (the page asks for
/// them when its storage holds `pretendCastDevices`): a Chromecast TV, a
/// Cast speaker and two AirPlay 2 speakers, at addresses nothing answers
/// on.
fn pretended() -> Vec<Found> {
    let chromecast = |id: &str, name: &str, audio_only: bool, last: u8| {
        let host = std::net::IpAddr::from([192, 0, 2, last]);
        Found {
            id: id.to_owned(),
            name: name.to_owned(),
            protocol: Protocol::Chromecast,
            apple: false,
            audio_only,
            host: host.to_string(),
            port: 8009,
            device: Arc::new(crate::cast_chromecast::Chromecast::new(host, 8009)),
        }
    };
    let airplay = |name: &str, mac: &str, last: u8| {
        crate::cast_airplay::found(&crate::cast_mdns::Service {
            id: format!("{name}._airplay._tcp.local"),
            name: name.to_owned(),
            host: std::net::IpAddr::from([192, 0, 2, last]),
            port: 7000,
            txt: [("features", "0x200,0x40"), ("deviceid", mac)]
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        })
    };
    [
        Some(chromecast("pretend-tv", "Test TV", false, 10)),
        Some(chromecast("pretend-cast", "Test Cast speaker", true, 11)),
        airplay("Test Speaker A", "AA:00:00:00:00:0A", 12),
        airplay("Test Speaker B", "AA:00:00:00:00:0B", 13),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Casting to a TV or a speaker.
#[module]
pub struct Cast;

/// From Android 17 devices on the local network are reached only once the
/// user allows it (`askLocalNetwork`). Older versions know no such
/// permission and answer at once; a refusal leaves the search finding
/// nothing.
fn ask_local_network() {
    #[cfg(target_os = "android")]
    {
        const PERMISSION: &str = "android.permission.ACCESS_LOCAL_NETWORK";
        let _ =
            lumtub_net::http::runtime().block_on(nsh_android::permissions::request(&[PERMISSION]));
    }
}

#[module]
impl Cast {
    /// Starts a search for devices, which lasts a few seconds; the number
    /// to ask [found] and [cancel] with. With [pretend] the devices of
    /// `pretend` are listed too, for tests that have no network.
    pub fn search(pretend: bool) -> f64 {
        let number = NEXT_SEARCH.fetch_add(1, Ordering::Relaxed) as u32;
        let closed = Arc::new(AtomicBool::new(false));
        let list = Arc::new(Mutex::new(Vec::new()));
        let running = Arc::new(AtomicUsize::new(3));
        let emit: Emit = {
            let list = list.clone();
            Arc::new(move |found: Found| {
                list.lock()
                    .expect("lock poisoned by a panic")
                    .push(CastDevice {
                        id: found.id.clone(),
                        name: found.name.clone(),
                        protocol: found.protocol.name().to_owned(),
                        audio_only: found.audio_only,
                        speaker: is_speaker(&found),
                    });
                DEVICES
                    .lock()
                    .expect("lock poisoned by a panic")
                    .insert(found.id.clone(), Arc::new(found));
            })
        };
        if pretend {
            for found in pretended() {
                emit(found);
            }
        }
        // Away from the caller: Android may first have to ask the user.
        let (asked_closed, asked_running) = (closed.clone(), running.clone());
        std::thread::spawn(move || {
            ask_local_network();
            // Given back when the last of the three searches ends.
            #[cfg(target_os = "android")]
            let lock = Arc::new(crate::android_phone::MulticastLock::hold());
            for discover in [
                cast_dlna::discover,
                cast_mdns::discover,
                cast_airplay::discover,
            ] {
                let (closed, running, emit) =
                    (asked_closed.clone(), asked_running.clone(), emit.clone());
                #[cfg(target_os = "android")]
                let lock = lock.clone();
                std::thread::spawn(move || {
                    #[cfg(target_os = "android")]
                    let _lock = lock;
                    discover(SEARCH, &closed, &emit);
                    if running.fetch_sub(1, Ordering::SeqCst) == 1 {
                        closed.store(true, Ordering::SeqCst);
                    }
                });
            }
        });
        SEARCHES.lock().expect("lock poisoned by a panic").insert(
            number,
            Search {
                closed,
                found: list,
                running,
            },
        );
        f64::from(number)
    }

    /// The devices search [number] found since the last call.
    pub fn found(number: f64) -> CastFound {
        let mut searches = SEARCHES.lock().expect("lock poisoned by a panic");
        let Some(search) = searches.get(&(number as u32)) else {
            return CastFound {
                devices: Vec::new(),
                searching: false,
            };
        };
        let searching = search.running.load(Ordering::SeqCst) > 0;
        let devices = std::mem::take(&mut *search.found.lock().expect("lock poisoned by a panic"));
        if !searching {
            searches.remove(&(number as u32));
        }
        CastFound { devices, searching }
    }

    /// Stops search [number].
    pub fn cancel(number: f64) {
        if let Some(search) = SEARCHES
            .lock()
            .expect("lock poisoned by a panic")
            .remove(&(number as u32))
        {
            search.closed.store(true, Ordering::SeqCst);
        }
    }

    /// Casts video [video], called [title], to the devices [devices] from
    /// [start] seconds, replacing any session: the picture up to
    /// [max_height] tall, in [format] (`ts`, `hls`, `mp4`, `mkv`; empty
    /// for Auto), with the subtitles [subtitle] and [second] of video
    /// [source] shown in the player (`Playable.subtitles` places, -1 for
    /// none), in [language]. A speaker, or [audio_only], gets the sound
    /// alone, shown as by [artist] with the picture at [image]. Several
    /// devices are AirPlay 2 speakers that play together. The answer names
    /// the AirPlay receiver that wants to be paired first (`pair_start`);
    /// start again once it is. Rejects with a sentence to show when the
    /// device refuses or no stream can be cast.
    #[allow(clippy::too_many_arguments)]
    pub async fn start(
        devices: Vec<String>,
        video: String,
        title: String,
        start: f64,
        live: bool,
        max_height: f64,
        format: String,
        source: f64,
        subtitle: f64,
        second: f64,
        language: String,
        audio_only: bool,
        artist: String,
        image: String,
    ) -> Result<CastStarted, String> {
        let members = {
            let known = DEVICES.lock().expect("lock poisoned by a panic");
            devices
                .iter()
                .map(|id| known.get(id).cloned())
                .collect::<Option<Vec<_>>>()
                .filter(|members| !members.is_empty())
                .ok_or("The device was not found")?
        };
        if live || !crate::search::is_video_id(&video) {
            return Err(no_stream());
        }
        let waiting = |id: &str| CastStarted {
            pin: id.to_owned(),
            failed: Vec::new(),
        };
        if let Some(member) = members
            .iter()
            .find(|m| m.device.airplay().is_some_and(AirPlay::needs_pairing))
        {
            return Ok(waiting(&member.id));
        }
        // An AirPlay 2 speaker is sent the sound by the core, alone or with
        // others.
        let found = if members.len() > 1 || is_speaker(&members[0]) {
            Arc::new(Speakers::group(members.clone()).ok_or("The device was not found")?)
        } else {
            members[0].clone()
        };
        let height = max_height.clamp(0.0, 8640.0) as u32;
        let start = if start.is_finite() {
            start.max(0.0)
        } else {
            0.0
        };
        let sound = (found.audio_only || audio_only).then(|| Look {
            artist: Some(artist).filter(|a| !a.is_empty()),
            image: Some(image).filter(|i| !i.is_empty()),
        });
        let cues = if sound.is_some() {
            Vec::new()
        } else {
            cast_subtitles::shown(source, subtitle, second).await
        };
        if !cues.is_empty() {
            crate::app_info!("Cast: with {} subtitle lines", cues.len());
        }
        let language = Some(language).filter(|l| !l.is_empty());
        let words = Words { cues, language };
        let want = Want {
            id: video.clone(),
            title,
            start,
            max_height: height,
            format,
            words,
            sound,
        };
        let media = on_core(media_for(found.clone(), want)).await?;
        let device = found.device.clone();
        match blocking(move || begin(&found, media, video)).await {
            Err(e) if e == PIN_NEEDED => Ok(waiting(&members[0].id)),
            Err(e) => Err(e),
            Ok(()) => Ok(CastStarted {
                pin: String::new(),
                failed: device.speakers().map_or_else(Vec::new, |speakers| {
                    speakers
                        .take_failed()
                        .into_iter()
                        .map(|(name, why)| message("{0} could not play: {1}", &[&name, &why]))
                        .collect()
                }),
            }),
        }
    }

    /// Has the AirPlay receiver [device] show a PIN; the pairing to finish
    /// with [pair_finish].
    pub async fn pair_start(device: String) -> Result<f64, String> {
        let found = airplay_found(&device)?;
        let pairing =
            blocking(move || found.device.airplay().ok_or("not AirPlay")?.start_pairing()).await?;
        Ok(pairing as f64)
    }

    /// Pairs with the PIN the user read off the TV and keeps the keys.
    pub async fn pair_finish(device: String, pairing: f64, pin: String) -> Result<(), String> {
        let found = airplay_found(&device)?;
        blocking(move || {
            found
                .device
                .airplay()
                .ok_or("not AirPlay")?
                .finish_pairing(pairing as u64, &pin)
        })
        .await
    }

    /// The session and what it last reported; a notice is given once.
    pub fn take() -> CastSession {
        *TAKEN.lock().expect("lock poisoned by a panic") = Some(Instant::now());
        let mut now = session();
        let notice = now.notice.take();
        let error = now.error.clone();
        match &now.active {
            Some(a) => CastSession {
                active: true,
                device: a.name.clone(),
                protocol: a.protocol.name().to_owned(),
                title: a.media.title.clone(),
                video: a.video.clone(),
                state: match a.status.state {
                    State::Loading => "loading",
                    State::Playing => "playing",
                    State::Paused => "paused",
                    State::Stopped => "stopped",
                }
                .to_owned(),
                position: a.status.position,
                duration: a.status.duration,
                error,
                notice,
                speakers: a.device.speakers().is_some(),
            },
            None => CastSession {
                active: false,
                device: String::new(),
                protocol: String::new(),
                title: String::new(),
                video: String::new(),
                state: "stopped".to_owned(),
                position: 0.0,
                duration: 0.0,
                error,
                notice,
                speakers: false,
            },
        }
    }

    /// The volume of every speaker playing together; none listed when the
    /// session is not of speakers.
    pub fn volumes() -> CastVolumes {
        let device = session().active.as_ref().map(|a| a.device.clone());
        match device.as_deref().and_then(|d| d.speakers()) {
            Some(speakers) => {
                let volumes = speakers.volumes();
                CastVolumes {
                    master: volumes.master,
                    speakers: volumes
                        .speakers
                        .into_iter()
                        .map(|(id, name, volume)| CastSpeaker { id, name, volume })
                        .collect(),
                }
            }
            None => CastVolumes {
                master: 1.0,
                speakers: Vec::new(),
            },
        }
    }

    /// Sets the volume, 0 to 1, of speaker [speaker] of the group playing,
    /// or of all of them when it is empty.
    pub async fn set_volume(level: f64, speaker: String) {
        blocking(move || {
            let Some(device) = session().active.as_ref().map(|a| a.device.clone()) else {
                return;
            };
            let Some(speakers) = device.speakers() else {
                return;
            };
            let speaker = Some(speaker.as_str()).filter(|s| !s.is_empty());
            if let Err(e) = speakers.set_volume(level, speaker) {
                crate::app_warn!("Cast action failed: {e}");
            }
        })
        .await;
    }

    /// Pauses or resumes the device, by what it last reported.
    pub async fn toggle() {
        blocking(|| {
            let Some((device, playing)) = session()
                .active
                .as_ref()
                .map(|a| (a.device.clone(), a.status.state == State::Playing))
            else {
                return;
            };
            session().error = None;
            let done = if playing {
                device.pause()
            } else {
                device.play()
            };
            let mut now = session();
            match done {
                Ok(()) => {
                    if let Some(active) = now
                        .active
                        .as_mut()
                        .filter(|a| Arc::ptr_eq(&a.device, &device))
                    {
                        active.status.state = if playing {
                            State::Paused
                        } else {
                            State::Playing
                        };
                    }
                }
                Err(e) => {
                    crate::app_warn!("Cast action failed: {e}");
                    now.error = Some(e);
                }
            }
        })
        .await;
    }

    /// Moves the device to [position] seconds; a stream the app joins
    /// itself starts again from the keyframe before it.
    pub async fn seek(position: f64) {
        blocking(move || {
            let Some((device, media)) = session()
                .active
                .as_ref()
                .map(|a| (a.device.clone(), a.media.clone()))
            else {
                return;
            };
            session().error = None;
            // Stopped while the new stream loads is not the end of the video.
            if media.restart.is_some()
                && let Some(active) = session().active.as_mut()
            {
                active.seeking = true;
                active.seen_playing = false;
                active.status.state = State::Loading;
            }
            let moved = match &media.restart {
                Some(joined) => joined.media(position).and_then(|next| {
                    device.load(&next)?;
                    Ok(Some(next))
                }),
                None => device.seek(position).map(|()| None),
            };
            let mut now = session();
            let mut current = now
                .active
                .as_mut()
                .filter(|a| Arc::ptr_eq(&a.device, &device));
            if let Some(active) = &mut current {
                active.seeking = false;
            }
            match (moved, current) {
                (Ok(Some(next)), Some(active)) => {
                    active.status = Status {
                        state: State::Loading,
                        position: next.offset,
                        duration: next.duration.unwrap_or(active.status.duration),
                    };
                    active.media = Media {
                        restart: media.restart,
                        ..next
                    };
                }
                (Ok(None), Some(active)) => active.status.position = position,
                (Ok(_), None) => {}
                (Err(e), _) => {
                    crate::app_warn!("Cast action failed: {e}");
                    now.error = Some(e);
                }
            }
        })
        .await;
    }

    /// Stops the device and ends the session; where it was, in seconds, so
    /// local playback can carry on from there. None when nothing was cast.
    pub async fn stop() -> Option<f64> {
        blocking(|| {
            let (name, at) = session()
                .active
                .as_ref()
                .map(|a| (a.name.clone(), a.status.position))?;
            end(true);
            crate::app_info!("Stopped casting to {name}");
            Some(at)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speaker_names_the_song_s_artists() {
        let song = serde_json::json!({"artists": ["A", "B"], "channel": "C - Topic"});
        assert_eq!(shown_artist(&song, Some("C")).as_deref(), Some("A, B"));
        let other = serde_json::json!({"channel": "C"});
        assert_eq!(shown_artist(&other, None).as_deref(), Some("C"));
    }

    #[test]
    fn a_hidden_window_asks_the_device_less_often() {
        let second = Duration::from_secs(1);
        assert!(due(second, second));
        assert!(!due(POLL_HIDDEN, second));
        assert!(due(Duration::MAX, POLL_HIDDEN));
    }
}
