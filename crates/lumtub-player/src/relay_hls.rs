//! HLS through the relay: a live stream's playlists and every address in
//! them (other playlists, segments, keys) are fetched by the core, with
//! its TLS (certificate authorities, post-quantum encryption), its proxy and its DNS, instead of by
//! libmpv's own HTTPS. A playlist is served with each address in it
//! replaced by a loopback address of the relay; libmpv asks for the
//! playlist again as the stream grows, and every time it is fetched anew.

use crate::relay::{Fetch, Target};
use std::io::{Read, Write};
use std::net::TcpStream;

/// What a relay address serves in HLS.
#[derive(serde::Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Hls {
    /// Not HLS: a stream read in chunks, or a live pair.
    #[default]
    No,
    /// A playlist, served with its addresses through the relay.
    Playlist,
    /// A segment, a key or anything else a playlist names, served as is.
    #[serde(skip)]
    Part,
}

/// A finished live stream's fragments: `&sq=0` to `&sq=count-1` of its
/// address, each about [Fragments::seconds] long and whole on its own
/// (each begins with its own header, as YouTube sends a live stream).
/// The relay serves fragment N at its address with `/N.ext` added, and
/// libmpv joins them in an EDL (see [crate::resolved::edl]).
#[derive(serde::Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Fragments {
    pub count: u64,
    pub seconds: f64,
}

/// The most fragments served: five days of one-second ones.
const MAX_FRAGMENTS: u64 = 432_000;

/// Answers one GET for a fragment [part] of a finished live stream, sent
/// chunked so that libmpv knows where it ends.
pub fn serve_fragment(
    writer: &mut TcpStream,
    part: &Target,
    fetch: &dyn Fetch,
    log: &dyn Fn(String),
) {
    let (status, mut body) = match fetch.get(part, &part.url) {
        Ok(reply) => reply,
        Err(e) => {
            log(format!("Fragment relay could not fetch: {e}"));
            let _ = writer.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
    };
    if !(200..300).contains(&status) {
        log(format!("Fragment relay: YouTube answered {status}"));
        let _ = write!(
            writer,
            "HTTP/1.1 {status} Upstream Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        return;
    }
    let mime = part.mime.as_deref().unwrap_or("application/octet-stream");
    if write!(
        writer,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
    )
    .is_err()
    {
        return;
    }
    let mut buffer = vec![0u8; 64 << 10];
    loop {
        let n = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                // Without the closing chunk libmpv sees the reply cut short.
                log(format!("Fragment relay stopped a fragment: {e}"));
                return;
            }
        };
        if write!(writer, "{n:x}\r\n").is_err()
            || writer.write_all(&buffer[..n]).is_err()
            || writer.write_all(b"\r\n").is_err()
        {
            return;
        }
    }
    let _ = writer.write_all(b"0\r\n\r\n");
}

/// The fragment [piece] (`N.ext`) of [target] as a part to fetch as is;
/// none past its last one or for anything else.
pub fn fragment(target: &Target, piece: &str, fragments: Fragments) -> Option<Target> {
    let n: u64 = piece
        .split_once('.')
        .map_or(piece, |(n, _)| n)
        .parse()
        .ok()?;
    if n >= fragments.count.min(MAX_FRAGMENTS) {
        return None;
    }
    let (head, query) = target.url.split_once('?')?;
    let mut pairs: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("sq="))
        .collect();
    let sq = format!("sq={n}");
    pairs.push(&sq);
    let url = format!("{head}?{}", pairs.join("&"));
    Some(Target {
        url,
        size: 0,
        user_agent: target.user_agent.clone(),
        mime: target.mime.clone(),
        proxy: target.proxy.clone(),
        chunk: target.chunk,
        live: None,
        hls: Hls::Part,
        fragments: None,
    })
}

/// The longest playlist read; YouTube's are a few kilobytes.
const MAX_PLAYLIST: u64 = 4 << 20;

/// Answers one GET for [target], an HLS playlist or part. [register] gives
/// the loopback address that serves another [Target].
pub fn serve(
    writer: &mut TcpStream,
    target: &Target,
    fetch: &dyn Fetch,
    register: &dyn Fn(Target) -> Option<String>,
    log: &dyn Fn(String),
) {
    let (status, mut body) = match fetch.get(target, &target.url) {
        Ok(reply) => reply,
        Err(e) => {
            log(format!("HLS relay could not fetch: {e}"));
            let _ = writer.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
    };
    if !(200..300).contains(&status) {
        log(format!("HLS relay: YouTube answered {status}"));
        let _ = write!(
            writer,
            "HTTP/1.1 {status} Upstream Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        return;
    }
    if target.hls == Hls::Playlist {
        let mut bytes = Vec::new();
        if (&mut body)
            .take(MAX_PLAYLIST)
            .read_to_end(&mut bytes)
            .is_err()
        {
            let _ = writer.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        }
        let text = rewrite(
            &String::from_utf8_lossy(&bytes),
            &target.url,
            &|url, hls| {
                register(Target {
                    url: url.to_string(),
                    size: 0,
                    user_agent: target.user_agent.clone(),
                    mime: None,
                    proxy: target.proxy.clone(),
                    chunk: target.chunk,
                    live: None,
                    hls,
                    fragments: None,
                })
            },
        );
        let _ = write!(
            writer,
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
            text.len()
        );
        let _ = writer.write_all(text.as_bytes());
        return;
    }
    // A part's length is not known ahead; the reply ends where the
    // connection does.
    let mime = target.mime.as_deref().unwrap_or("application/octet-stream");
    if write!(
        writer,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: close\r\n\r\n"
    )
    .is_err()
    {
        return;
    }
    if let Err(e) = std::io::copy(&mut body, writer) {
        log(format!("HLS relay stopped a segment: {e}"));
    }
}

/// [playlist], read from [base], with every address in it replaced by
/// what [register] gives for it; one it gives none for stays as it was.
pub fn rewrite(
    playlist: &str,
    base: &str,
    register: &dyn Fn(&str, Hls) -> Option<String>,
) -> String {
    let base = reqwest::Url::parse(base).ok();
    // An address in the playlist is held to the rules of a redirect: no
    // step from https down to http, and no hop from a public server to this
    // PC or the local network. One that breaks them is blanked, so the
    // player does not fetch it on its own either.
    let refused = |url: &reqwest::Url| {
        base.as_ref()
            .is_some_and(|base| lumtub_net::redirect::check(base, url).is_err())
    };
    let resolve = |reference: &str| -> Option<Result<String, Refused>> {
        let url = match &base {
            Some(base) => base.join(reference).ok()?,
            None => reqwest::Url::parse(reference).ok()?,
        };
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        if refused(&url) {
            return Some(Err(Refused));
        }
        Some(Ok(url.to_string()))
    };
    let mut out = String::with_capacity(playlist.len() * 2);
    // The next address is a playlist: it follows #EXT-X-STREAM-INF.
    let mut variant = false;
    for line in playlist.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push_str(line);
        } else if let Some(tag) = trimmed.strip_prefix('#') {
            if tag.starts_with("EXT-X-STREAM-INF") {
                variant = true;
            }
            out.push_str(&rewrite_uri_attribute(trimmed, &|reference| {
                let Ok(url) = resolve(reference)? else {
                    return Some(String::new());
                };
                let kind = if tag.starts_with("EXT-X-MEDIA") || tag.starts_with("EXT-X-I-FRAME") {
                    Hls::Playlist
                } else {
                    Hls::Part
                };
                register(&url, kind)
            }));
        } else {
            let kind = if variant || looks_like_playlist(trimmed) {
                Hls::Playlist
            } else {
                Hls::Part
            };
            variant = false;
            match resolve(trimmed) {
                Some(Ok(url)) => match register(&url, kind) {
                    Some(address) => out.push_str(&address),
                    None => out.push_str(line),
                },
                Some(Err(Refused)) => out.push('#'),
                None => out.push_str(line),
            }
        }
        out.push('\n');
    }
    out
}

/// An address in a playlist that broke the redirect rules.
struct Refused;

fn looks_like_playlist(reference: &str) -> bool {
    let path = reference.split(['?', '#']).next().unwrap_or_default();
    path.ends_with(".m3u8") || path.ends_with(".m3u")
}

/// [line] with the value of its `URI="…"` attribute replaced, when
/// [replace] gives one.
fn rewrite_uri_attribute(line: &str, replace: &dyn Fn(&str) -> Option<String>) -> String {
    let Some(at) = line.find("URI=\"") else {
        return line.to_string();
    };
    let start = at + 5;
    let Some(length) = line[start..].find('"') else {
        return line.to_string();
    };
    let reference = &line[start..start + length];
    match replace(reference) {
        Some(address) => format!("{}{}{}", &line[..start], address, &line[start + length..]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn a_public_playlist_cannot_point_to_this_pc_or_drop_to_http() {
        let media = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"http://127.0.0.1:9/key\"\n#EXTINF:5.0,\nhttp://m.example/seg1.ts\n#EXTINF:5.0,\nhttps://10.0.0.1/seg2.ts\n#EXTINF:5.0,\nseg3.ts\n";
        let seen = Mutex::new(Vec::new());
        let text = rewrite(media, "https://m.example/p/index.m3u8", &|url, _| {
            seen.lock().unwrap().push(url.to_string());
            Some("L".into())
        });
        assert_eq!(
            seen.into_inner().unwrap(),
            vec!["https://m.example/p/seg3.ts".to_string()]
        );
        assert_eq!(
            text,
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"\"\n#EXTINF:5.0,\n#\n#EXTINF:5.0,\n#\n#EXTINF:5.0,\nL\n"
        );
    }

    #[test]
    fn rewrites_every_address() {
        let master = "#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"audio/index.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"avc1\"\nhttps://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/playlist/index\n\n#EXT-X-STREAM-INF:BANDWIDTH=2\nlow/index.m3u8?a=1\n";
        let seen = Mutex::new(Vec::new());
        let text = rewrite(
            master,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/id/x/file/index.m3u8",
            &|url, kind| {
                seen.lock().unwrap().push((url.to_string(), kind));
                Some(format!("http://127.0.0.1:1/{}", seen.lock().unwrap().len()))
            },
        );
        let seen = seen.into_inner().unwrap();
        assert_eq!(
            seen,
            vec![
                (
                    "https://manifest.googlevideo.com/api/manifest/hls_variant/id/x/file/audio/index.m3u8".to_string(),
                    Hls::Playlist
                ),
                (
                    "https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/playlist/index".to_string(),
                    Hls::Playlist
                ),
                (
                    "https://manifest.googlevideo.com/api/manifest/hls_variant/id/x/file/low/index.m3u8?a=1".to_string(),
                    Hls::Playlist
                ),
            ]
        );
        assert_eq!(
            text,
            "#EXTM3U\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"http://127.0.0.1:1/1\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"avc1\"\nhttp://127.0.0.1:1/2\n\n#EXT-X-STREAM-INF:BANDWIDTH=2\nhttp://127.0.0.1:1/3\n"
        );

        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://k.example/key\"\n#EXTINF:5.0,\nhttps://rr1---sn-x.googlevideo.com/videoplayback/id/x/sq/100/file/seg.ts\n#EXTINF:5.0,\nskd://not-http\n";
        let kinds = Mutex::new(Vec::new());
        let text = rewrite(media, "https://m.example/p/index.m3u8", &|url, kind| {
            kinds.lock().unwrap().push((url.to_string(), kind));
            Some("L".into())
        });
        assert_eq!(
            kinds.into_inner().unwrap(),
            vec![
                ("https://m.example/p/init.mp4".to_string(), Hls::Part),
                ("https://k.example/key".to_string(), Hls::Part),
                (
                    "https://rr1---sn-x.googlevideo.com/videoplayback/id/x/sq/100/file/seg.ts"
                        .to_string(),
                    Hls::Part
                ),
            ]
        );
        assert!(text.contains("#EXT-X-MAP:URI=\"L\"\n"), "{text}");
        assert!(
            text.contains("#EXT-X-KEY:METHOD=AES-128,URI=\"L\"\n"),
            "{text}"
        );
        assert!(text.contains("#EXTINF:5.0,\nL\n"), "{text}");
        assert!(text.contains("skd://not-http"), "{text}");
        assert!(text.contains("#EXT-X-MEDIA-SEQUENCE:100\n"), "{text}");
    }
}
