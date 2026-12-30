//! Which of a video's addresses libmpv reads through the loopback relay
//! (lib/app/playback_open.dart `_open`): YouTube's own streams, fetched in
//! chunks with the app's TLS, DNS and proxy, and a live stream's HLS or
//! split picture and sound. Local files and the addresses of Piped and
//! Invidious servers are opened as they are.

use std::time::{Duration, Instant};

use lumtub_net::encoding::query;
use serde_json::Value;

use crate::format_policy::Settings;
use crate::relay::{CHUNK, Relay, Target};
use crate::relay_hls;
use crate::resolved::{self, Fragments, Track, edl};
use crate::stream_pick::{self, Hls};

/// A live split that broke within this long of opening broke "at once".
const AT_ONCE: Duration = Duration::from_secs(60);

/// How a stream is fetched.
#[derive(Debug, Clone, Default)]
pub struct Via {
    pub user_agent: String,
    /// `http://host:port`, none for a direct connection.
    pub proxy: Option<String>,
}

/// Whether [url] is one of YouTube's stream servers.
pub fn youtube_stream(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    let host = host.to_ascii_lowercase();
    !host.contains('@')
        && ["googlevideo.com", "youtube.com"]
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn target(url: &str, size: u64, via: &Via) -> Target {
    Target {
        url: url.to_owned(),
        size,
        user_agent: Some(via.user_agent.clone()).filter(|a| !a.is_empty()),
        mime: None,
        proxy: via.proxy.clone(),
        chunk: CHUNK,
        live: None,
        hls: relay_hls::Hls::No,
        fragments: None,
    }
}

/// The length of the file behind a stream address, needed for seeking.
fn length(url: &str) -> Option<u64> {
    query(url, "clen")?.parse().ok().filter(|n| *n > 0)
}

/// Relay addresses for a video's [picture] and [sound]; none unless every
/// one of them is a YouTube stream of known length.
pub fn files(
    relay: &Relay,
    picture: &str,
    sound: Option<&str>,
    via: &Via,
) -> Option<(String, Option<String>)> {
    let serve = |url: &str| {
        if !youtube_stream(url) {
            return None;
        }
        relay.register(target(url, length(url)?, via))
    };
    let picture = serve(picture)?;
    let sound = match sound {
        Some(url) => Some(serve(url)?),
        None => None,
    };
    Some((picture, sound))
}

/// A live stream that has just ended: YouTube serves its picture and sound
/// only fragment by fragment until it has made a normal video of them, and
/// their addresses alone answer a single fragment.
#[derive(Debug, Clone, PartialEq)]
pub struct Ended {
    pub streams: Vec<(String, Fragments)>,
}

/// [Ended] of yt-dlp's answer [info]; none for any other video.
pub fn ended(info: &Value) -> Option<Ended> {
    let streams = resolved::ended_streams(info)?
        .into_iter()
        .filter(|stream| youtube_stream(&stream.url))
        .filter_map(|stream| Some((stream.url, stream.fragments?)))
        .collect::<Vec<_>>();
    (!streams.is_empty()).then_some(Ended { streams })
}

/// The address libmpv opens for [ended]: every fragment through [relay],
/// joined to one video it can seek in.
pub fn open_ended(relay: &Relay, ended: &Ended, via: &Via) -> Option<String> {
    let tracks = ended
        .streams
        .iter()
        .map(|(url, fragments)| {
            let mut target = target(url, 0, via);
            target.fragments = Some(*fragments);
            Some(Track::Fragmented {
                address: relay.register(target)?,
                count: fragments.count,
                seconds: fragments.seconds,
                mime: query(url, "mime"),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(edl(&tracks))
}

/// What a live stream can be played from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    /// Picture above 1080p and its sound, as separate growing streams.
    pub split: Option<(String, String)>,
    pub split_agent: String,
    /// One HLS stream with picture and sound together, or the picture alone
    /// with its sound in [Live::hls_sound].
    pub hls: Option<String>,
    pub hls_sound: Option<String>,
    pub hls_agent: String,
}

/// The picture and the sound [info] asks for when they are two HLS streams.
fn hls_pair(info: &Value) -> Option<(&Value, &Value)> {
    let asked = info.get("requested_formats")?.as_array()?;
    let alone = |without: &str| {
        asked.iter().find(|f| {
            f.get(without).and_then(Value::as_str) == Some("none")
                && f.get("protocol")
                    .and_then(Value::as_str)
                    .is_some_and(|p| p.starts_with("m3u8"))
        })
    };
    Some((alone("acodec")?, alone("vcodec")?))
}

/// The live streams of yt-dlp's answer [info]; none when it is not live or
/// lists nothing playable.
pub fn live(info: &Value, settings: &Settings) -> Option<Live> {
    if info.get("live_status").and_then(Value::as_str) != Some("is_live") {
        return None;
    }
    let formats = info.get("formats").and_then(Value::as_array);
    let at = |i: usize| formats.and_then(|f| f.get(i));
    let url = |f: &Value| {
        f.get("url")
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("https://"))
            .map(str::to_owned)
    };
    let agent = |f: &Value| {
        f.pointer("/http_headers/User-Agent")
            .or_else(|| info.pointer("/http_headers/User-Agent"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let mut live = Live::default();
    if let Some((picture, sound)) = stream_pick::live_split(info, settings, 1080)
        && let (Some(picture), Some(sound)) = (at(picture), at(sound))
        && let (Some(p), Some(s)) = (url(picture), url(sound))
    {
        live.split = Some((p, s));
        live.split_agent = agent(picture);
    }
    let tall = |f: &Value| f.get("height").and_then(Value::as_u64).unwrap_or(0);
    let mut together = 0;
    let chosen = match stream_pick::live_hls(info, settings) {
        Some(Hls::Format(i)) => at(i).map(|f| {
            together = tall(f);
            (url(f), agent(f))
        }),
        Some(Hls::Info) => Some((url(info), agent(info))),
        Some(Hls::Manifest(m)) => {
            Some((Some(m).filter(|u| u.starts_with("https://")), agent(info)))
        }
        None => None,
    };
    if let Some((found, agent)) = chosen {
        live.hls = found;
        live.hls_agent = agent;
    }
    // A quick start's picture and sound come as two HLS streams.
    if let Some((picture, sound)) = hls_pair(info)
        && (live.hls.is_none() || tall(picture) > together)
        && let (Some(p), Some(s)) = (url(picture), url(sound))
    {
        live.hls = Some(p);
        live.hls_sound = Some(s);
        live.hls_agent = agent(picture);
    }
    (live.split.is_some() || live.hls.is_some()).then_some(live)
}

/// The address libmpv opens for a live stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub url: String,
    /// The sound, when it is a stream of its own.
    pub sound: Option<String>,
    pub user_agent: String,
    pub relayed: bool,
    pub split: bool,
}

/// [live] for libmpv: the split streams through [relay] when [split] is
/// allowed, else its HLS through the relay, else its HLS address itself.
/// [pair] names the two streams of one split so they start together.
pub fn open_live(
    relay: Option<&Relay>,
    live: &Live,
    proxy: Option<&str>,
    split: bool,
    pair: &str,
) -> Option<Opened> {
    let via = |agent: &str| Via {
        user_agent: agent.to_owned(),
        proxy: proxy.map(str::to_owned),
    };
    if let (Some(relay), Some((picture, sound)), true) = (relay, &live.split, split) {
        let serve = |url: &str| {
            let mut target = target(url, 0, &via(&live.split_agent));
            target.live = Some(pair.to_owned());
            relay.register(target)
        };
        if let (Some(picture), Some(sound)) = (serve(picture), serve(sound)) {
            return Some(Opened {
                url: edl(&[Track::Whole(picture), Track::Whole(sound)]),
                sound: None,
                user_agent: live.split_agent.clone(),
                relayed: true,
                split: true,
            });
        }
    }
    let hls = live.hls.as_ref()?;
    let playlists = |relay: &Relay| {
        let serve = |url: &str| {
            let mut target = target(url, 0, &via(&live.hls_agent));
            target.hls = relay_hls::Hls::Playlist;
            relay.register(target)
        };
        let picture = serve(hls)?;
        Some(match &live.hls_sound {
            Some(sound) => (picture, Some(serve(sound)?)),
            None => (picture, None),
        })
    };
    let served = relay.and_then(playlists);
    let relayed = served.is_some();
    let (url, sound) = served.unwrap_or_else(|| (hls.clone(), live.hls_sound.clone()));
    Some(Opened {
        url,
        sound,
        user_agent: live.hls_agent.clone(),
        relayed,
        split: false,
    })
}

/// Whether mpv's [message] says the relay itself refused it: the system
/// took its socket away (lib/chunked_relay.dart `loopbackRefused`).
pub fn loopback_refused(message: &str) -> bool {
    message.lines().any(|line| {
        let line = line.to_ascii_lowercase();
        ["127.0.0.1", "localhost"].iter().any(|host| {
            line.find(host)
                .is_some_and(|at| line[at..].contains("refused"))
        })
    })
}

/// Whether mpv's [message] says a server refused an address: 403, or 410
/// for one that expired.
pub fn forbidden(message: &str) -> bool {
    ["HTTP error 403", "HTTP error 410"]
        .iter()
        .any(|said| message.contains(said))
}

/// Whether libmpv's cache, as its `demuxer-cache-state` [state] tells,
/// holds [at] seconds of a split live stream (`_splitHolds`). It has only
/// the fragments fetched so far: a seek outside them would leave the
/// decoder without a keyframe.
pub fn holds(state: &str, at: f64) -> bool {
    let state: Value = serde_json::from_str(state).unwrap_or_default();
    let ranges = state.get("seekable-ranges").and_then(Value::as_array);
    ranges.into_iter().flatten().any(|range| {
        let side = |key: &str| range.get(key).and_then(Value::as_f64);
        matches!((side("start"), side("end")), (Some(start), Some(end)) if at >= start && at <= end - 1.0)
    })
}

/// What the failures of one video leave out on its next open.
#[derive(Debug, Default, Clone, Copy)]
pub struct Route {
    unrelayed: bool,
    split_broke: bool,
    split_off: bool,
    /// How the file open now is read, and since when.
    opened: Option<(bool, bool, Instant)>,
}

impl Route {
    pub const fn new() -> Self {
        Self {
            unrelayed: false,
            split_broke: false,
            split_off: false,
            opened: None,
        }
    }

    pub fn use_relay(&self) -> bool {
        !self.unrelayed
    }

    pub fn use_split(&self) -> bool {
        !self.split_off
    }

    /// Whether the file open now is a live stream split into picture and
    /// sound.
    pub fn split(&self) -> bool {
        self.opened.is_some_and(|(_, split, _)| split)
    }

    pub fn opened(&mut self, relayed: bool, split: bool, now: Instant) {
        self.opened = Some((relayed, split, now));
    }

    /// The file open now failed. A stream that broke through the relay is
    /// opened without it, unless the relay only [refused] libmpv or the TLS
    /// settings are [strict] ones libmpv cannot follow. A split live stream
    /// that broke at once twice is played from HLS.
    pub fn failed(&mut self, refused: bool, strict: bool, now: Instant) {
        let Some((relayed, split, since)) = self.opened.take() else {
            return;
        };
        if relayed && !refused && !strict && !split {
            self.unrelayed = true;
        }
        if split && now.duration_since(since) < AT_ONCE {
            self.split_off = self.split_broke;
            self.split_broke = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::Fetch;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;

    /// Stands in for YouTube: answers every request with the bytes its
    /// `range` parameter names.
    struct Upstream;

    impl Fetch for Upstream {
        fn get(&self, _: &Target, url: &str) -> Result<(u16, Box<dyn Read + Send>), String> {
            let range = query(url, "range").ok_or("no range")?;
            let (from, to) = range.split_once('-').ok_or("bad range")?;
            let from: usize = from.parse().map_err(|_| "from")?;
            let to: usize = to.parse().map_err(|_| "to")?;
            let body = b"0123456789"[from..=to].to_vec();
            Ok((200, Box::new(std::io::Cursor::new(body))))
        }
    }

    #[test]
    fn only_refused_addresses_are_forbidden() {
        assert!(forbidden("http: HTTP error 403 Forbidden"));
        assert!(forbidden("http: HTTP error 410 Gone"));
        assert!(!forbidden("http: HTTP error 429 Too Many Requests"));
        assert!(!forbidden("Can not open external file"));
    }

    fn get(address: &str) -> String {
        let rest = address.strip_prefix("http://").expect("loopback");
        let (host, path) = rest.split_once('/').expect("a path");
        let mut client = TcpStream::connect(host).expect("listening");
        write!(client, "GET /{path} HTTP/1.1\r\nConnection: close\r\n\r\n").expect("sent");
        let mut reply = Vec::new();
        client.read_to_end(&mut reply).expect("a reply");
        String::from_utf8_lossy(&reply).into_owned()
    }

    #[test]
    fn youtube_files_of_known_length_go_through_the_relay() {
        let relay = Relay::start(Arc::new(Upstream)).expect("a relay");
        let url = "https://rr1.googlevideo.com/videoplayback?clen=10&mime=video%2Fmp4";
        let via = Via::default();
        let (picture, sound) = files(&relay, url, Some(url), &via).expect("relayed");
        assert!(picture.starts_with("http://127.0.0.1:") && sound.is_some());
        assert!(get(&picture).ends_with("0123456789"));
        for other in [
            "/home/videos/a.mp4",
            "https://pipedproxy.example/videoplayback?clen=10",
            "https://rr1.googlevideo.com.example/videoplayback?clen=10",
            "https://rr1.googlevideo.com/videoplayback",
        ] {
            assert_eq!(files(&relay, other, None, &via), None, "{other}");
        }
        assert_eq!(files(&relay, url, Some("/a.m4a"), &via), None);
    }

    fn info() -> Value {
        let fragmented = |id: &str, vcodec: &str, acodec: &str, height: u32| {
            json!({"format_id": id, "vcodec": vcodec, "acodec": acodec, "height": height,
                "protocol": "https",
                "url": format!("https://rr1.googlevideo.com/{id}?live=1")})
        };
        json!({"live_status": "is_live", "formats": [
            fragmented("313", "vp9", "none", 2160),
            fragmented("140", "none", "mp4a.40.2", 0),
            {"format_id": "96", "vcodec": "avc1.640028", "acodec": "mp4a.40.2", "height": 1080,
             "protocol": "m3u8_native", "url": "https://manifest.googlevideo.com/x.m3u8"},
        ]})
    }

    #[test]
    fn a_live_stream_plays_split_then_from_hls() {
        let relay = Relay::start(Arc::new(Upstream)).expect("a relay");
        let found = live(&info(), &Settings::default()).expect("live");
        let split = open_live(Some(&relay), &found, None, true, "v-1").expect("split");
        assert!(split.split && split.relayed && split.url.starts_with("edl://"));
        let hls = open_live(Some(&relay), &found, None, false, "v-2").expect("hls");
        assert!(!hls.split && hls.relayed && hls.url.starts_with("http://127.0.0.1:"));
        let direct = open_live(None, &found, None, true, "v-3").expect("direct");
        assert!(!direct.relayed && direct.url.ends_with("x.m3u8"));
        assert_eq!(live(&json!({"formats": []}), &Settings::default()), None);
    }

    #[test]
    fn a_live_quick_start_goes_through_the_relay_with_its_sound_apart() {
        let part = |itag: u32, vcodec: &str, acodec: &str, height: u32| {
            json!({"format_id": itag.to_string(), "vcodec": vcodec, "acodec": acodec,
                "height": height, "protocol": "m3u8_native",
                "http_headers": {"User-Agent": "A"},
                "url": format!("https://manifest.googlevideo.com/{itag}.m3u8")})
        };
        let picture = part(312, "avc1.64002a", "none", 1080);
        let sound = part(234, "none", "mp4a.40.2", 0);
        let mut info = json!({"live_status": "is_live", "formats": [picture],
            "requested_formats": [picture, sound]});
        let found = live(&info, &Settings::default()).expect("live");
        let relay = Relay::start(Arc::new(Upstream)).expect("a relay");
        let opened = open_live(Some(&relay), &found, None, true, "v-1").expect("opened");
        assert!(opened.relayed && !opened.split && opened.user_agent == "A");
        for address in [Some(&opened.url), opened.sound.as_ref()] {
            assert!(address.is_some_and(|a| a.starts_with("http://127.0.0.1:")));
        }
        let direct = open_live(None, &found, None, true, "v-2").expect("direct");
        assert!(direct.url.ends_with("312.m3u8"));
        assert!(direct.sound.is_some_and(|s| s.ends_with("234.m3u8")));
        // One stream that holds both, as tall, is simpler.
        info["formats"] = json!([picture, part(96, "avc1.640028", "mp4a.40.2", 1080)]);
        let found = live(&info, &Settings::default()).expect("live");
        assert!(found.hls_sound.is_none() && found.hls.is_some_and(|h| h.ends_with("96.m3u8")));
    }

    #[test]
    fn a_live_stream_that_just_ended_plays_from_its_fragments() {
        let track = |itag: u32, mime: &str, count: usize| {
            let url = format!("https://rr1.googlevideo.com/{itag}?live=1&mime={mime}");
            let fragments: Vec<_> = (0..count)
                .map(|n| json!({"url": format!("{url}&sq={n}")}))
                .collect();
            json!({"url": url, "protocol": "http_dash_segments", "target_duration": 5.0,
                "fragments": fragments})
        };
        let mut info = json!({"live_status": "post_live", "duration": 15, "requested_formats":
            [track(247, "video%2Fwebm", 3), track(251, "audio%2Fwebm", 3)]});
        let relay = Relay::start(Arc::new(Upstream)).expect("a relay");
        let found = ended(&info).expect("ended");
        let url = open_ended(&relay, &found, &Via::default()).expect("an address");
        assert_eq!(url.matches("!new_stream;!mp4_dash").count(), 2, "{url}");
        assert_eq!(url.matches("http://127.0.0.1:").count(), 6, "{url}");
        assert_eq!(url.matches(".webm,length=5.000").count(), 6, "{url}");
        assert!(!url.contains("googlevideo"), "{url}");
        // Without its fragments the address answers only one of them.
        info["requested_formats"][0]["fragments"] = json!([]);
        assert_eq!(ended(&info), None);
        info["live_status"] = json!("was_live");
        assert_eq!(ended(&info), None);
    }

    #[test]
    fn failures_drop_the_relay_and_then_the_split() {
        let now = Instant::now();
        let mut route = Route::new();
        route.opened(true, false, now);
        route.failed(true, false, now);
        route.opened(true, false, now);
        route.failed(false, true, now);
        assert!(route.use_relay());
        route.opened(true, false, now);
        route.failed(false, false, now);
        assert!(!route.use_relay());

        let mut route = Route::new();
        route.opened(true, true, now);
        route.failed(false, false, now + Duration::from_secs(90));
        route.opened(true, true, now);
        route.failed(false, false, now);
        assert!(route.use_split() && route.use_relay());
        route.opened(true, true, now);
        route.failed(false, false, now);
        assert!(!route.use_split());
    }

    #[test]
    fn the_cache_holds_what_its_ranges_cover() {
        let state = r#"{"seekable-ranges":[{"start":10.0,"end":60.5}],"eof":false}"#;
        assert!(holds(state, 10.0) && holds(state, 59.5));
        assert!(!holds(state, 9.9) && !holds(state, 60.0));
        assert!(!holds("", 1.0));
    }

    #[test]
    fn a_refusal_names_the_loopback() {
        assert!(loopback_refused("tcp: 127.0.0.1:4: Connection refused"));
        assert!(!loopback_refused("tcp: example.org: Connection refused"));
    }
}
