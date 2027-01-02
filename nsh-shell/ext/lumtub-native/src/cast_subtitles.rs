//! The subtitles cast with a video (lib/cast/cast_subtitles.dart): the
//! lines of the subtitle shown in the player, with the second subtitle
//! above them when that is on too, served as WebVTT (Chromecast) and SRT
//! (DLNA) on this computer's address. The TV asks for them itself;
//! Chromecast's receiver needs CORS to read them, so any page may, but
//! only given the unguessable address (SECURE-CODING rule 16).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use lumtub_settings::sync_crypto::hex;
use lumtub_subtitle::subtitle_rows::{self, Cue, Row};

use crate::subtitle_list;

/// The addresses of the subtitle files a TV is given.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Subtitles {
    pub(crate) vtt: String,
    pub(crate) srt: String,
    pub(crate) language: Option<String>,
}

/// The most files kept; the newest few.
const KEPT: usize = 8;
/// How long a client may take to send its request, and the most of it read.
const READ_WITHIN: Duration = Duration::from_secs(2);
const MAX_REQUEST: usize = 8 * 1024;
/// Requests answered at once, each on a thread of its own; one more is
/// refused, so no device on the network can hold the television's.
const MAX_AT_ONCE: usize = 8;

/// A served file: its path, content type and body.
type File = (String, &'static str, Vec<u8>);

static FILES: Mutex<Vec<File>> = Mutex::new(Vec::new());
static SERIAL: Mutex<u64> = Mutex::new(0);
static PORT: OnceLock<Result<u16, String>> = OnceLock::new();

/// The lines cast for subtitle [main], or two shown together: each line of
/// [main] with what [second] says meanwhile above it, as the player shows
/// them. With [main] empty, [second] alone.
pub(crate) fn lines(main: &[Cue], second: &[Cue]) -> Vec<Cue> {
    if main.is_empty() || second.is_empty() {
        return if main.is_empty() { second } else { main }.to_vec();
    }
    subtitle_rows::pair(main, second)
        .into_iter()
        .map(|Row(start, end, text, second)| {
            let text = match second {
                Some(second) if !second.is_empty() => format!("{second}\n{text}"),
                _ => text,
            };
            Cue(start, end, text)
        })
        .collect()
}

/// The lines to cast with video [source]: the subtitle [first] shown in
/// the player, with the second one above it when that is on too, or the
/// second alone (`Playable.subtitles` places, -1 for none); empty when none
/// is shown or its lines cannot be read.
pub(crate) async fn shown(source: f64, first: f64, second: f64) -> Vec<Cue> {
    async fn read(source: f64, index: f64) -> Vec<Cue> {
        if index < 0.0 {
            return Vec::new();
        }
        subtitle_list::cues(source, index)
            .await
            .map(|cues| cues.to_vec())
            .unwrap_or_else(|e| {
                crate::app_warn!("Cast: could not read subtitle {index}: {e}");
                Vec::new()
            })
    }
    lines(&read(source, first).await, &read(source, second).await)
}

/// [cues] as they fall in a stream that begins [offset] milliseconds into
/// the video: earlier lines are left out and one under way starts at zero.
pub(crate) fn from(cues: &[Cue], offset: i64) -> Vec<Cue> {
    if offset <= 0 {
        return cues.to_vec();
    }
    cues.iter()
        .filter(|cue| cue.1 > offset)
        .map(|Cue(start, end, text)| Cue((start - offset).max(0), end - offset, text.clone()))
        .collect()
}

/// `H:MM:SS` and milliseconds, parted by [point].
fn stamp(ms: i64, point: char) -> String {
    let ms = ms.max(0);
    format!(
        "{:02}:{:02}:{:02}{point}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// [cues] as a WebVTT file.
pub(crate) fn vtt(cues: &[Cue]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for Cue(start, end, text) in cues {
        out += &format!(
            "{} --> {}\n{}\n\n",
            stamp(*start, '.'),
            stamp(*end, '.'),
            text.replace("-->", "->")
        );
    }
    out
}

/// [cues] as an SRT file.
pub(crate) fn srt(cues: &[Cue]) -> String {
    let mut out = String::new();
    for (i, Cue(start, end, text)) in cues.iter().enumerate() {
        out += &format!(
            "{}\n{} --> {}\n{text}\n\n",
            i + 1,
            stamp(*start, ','),
            stamp(*end, ',')
        );
    }
    out
}

/// Registers [cues] for a stream beginning [offset] milliseconds into the
/// video and gives their addresses as seen from [host].
pub(crate) fn serve(
    cues: &[Cue],
    host: &str,
    offset: i64,
    language: Option<String>,
) -> Result<Subtitles, String> {
    let port = (*PORT.get_or_init(start)).clone()?;
    let lines = from(cues, offset);
    // A random path part, so another device on the network cannot guess the address.
    let token = hex(&lumtub_platform::vault::random(16).ok_or("no randomness")?);
    let name = {
        let mut serial = SERIAL.lock().expect("lock poisoned by a panic");
        *serial += 1;
        format!("{token}/sub{serial}")
    };
    {
        let mut files = FILES.lock().expect("lock poisoned by a panic");
        files.push((
            format!("/{name}.vtt"),
            "text/vtt; charset=utf-8",
            vtt(&lines).into_bytes(),
        ));
        files.push((
            format!("/{name}.srt"),
            "application/x-subrip; charset=utf-8",
            srt(&lines).into_bytes(),
        ));
        let extra = files.len().saturating_sub(KEPT);
        files.drain(..extra);
    }
    let base = format!("http://{host}:{port}/{name}");
    Ok(Subtitles {
        vtt: format!("{base}.vtt"),
        srt: format!("{base}.srt"),
        language,
    })
}

/// Binds the server, once: two registrations at once share it.
fn start() -> Result<u16, String> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::Builder::new()
        .name("cast-subtitles".to_owned())
        .spawn(move || {
            let busy = Arc::new(());
            for stream in listener.incoming().flatten() {
                if Arc::strong_count(&busy) > MAX_AT_ONCE {
                    continue;
                }
                let held = Arc::clone(&busy);
                let _ = std::thread::Builder::new()
                    .name("cast-subtitle".to_owned())
                    .spawn(move || {
                        answer(stream);
                        drop(held);
                    });
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(port)
}

/// Answers one request: the file at its path, nothing else.
fn answer(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(READ_WITHIN));
    let _ = stream.set_write_timeout(Some(READ_WITHIN));
    let asked = Instant::now();
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < MAX_REQUEST {
        if asked.elapsed() > READ_WITHIN {
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    let line = String::from_utf8_lossy(&head);
    let mut parts = line.lines().next().unwrap_or_default().split(' ');
    let (method, target) = (parts.next(), parts.next().unwrap_or_default());
    let path = target.split('?').next().unwrap_or_default();
    let file = FILES
        .lock()
        .expect("lock poisoned by a panic")
        .iter()
        .find(|(name, ..)| name == path)
        .map(|(_, kind, body)| (*kind, body.clone()));
    let _ = stream.write_all(&response(method.unwrap_or_default(), file));
}

/// The reply to [method] for [file]: its type and body.
fn response(method: &str, file: Option<(&str, Vec<u8>)>) -> Vec<u8> {
    let (status, kind, body) = match (method, file) {
        ("OPTIONS", _) => ("204 No Content", None, Vec::new()),
        ("GET" | "HEAD", Some((kind, body))) => ("200 OK", Some(kind), body),
        _ => ("404 Not Found", None, Vec::new()),
    };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nAccess-Control-Allow-Headers: *\r\nConnection: close\r\n"
    );
    if let Some(kind) = kind {
        head += &format!("Content-Type: {kind}\r\nContent-Length: {}\r\n", body.len());
    } else {
        head += "Content-Length: 0\r\n";
    }
    head += "\r\n";
    let mut out = head.into_bytes();
    if method == "GET" {
        out.extend_from_slice(&body);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: i64, end: i64, text: &str) -> Cue {
        Cue(start, end, text.to_owned())
    }

    #[test]
    fn one_subtitle_is_cast_as_it_is_and_two_as_a_pair() {
        let main = [cue(0, 1000, "Hello")];
        let second = [cue(0, 1000, "你好")];
        assert_eq!(lines(&main, &[]), main);
        assert_eq!(lines(&[], &second), second);
        assert_eq!(lines(&main, &second), [cue(0, 1000, "你好\nHello")]);
    }

    #[test]
    fn a_silent_client_does_not_hold_up_the_television() {
        let served = serve(&[cue(0, 1000, "Hello")], "127.0.0.1", 0, None).unwrap();
        let (host, path) = served.vtt["http://".len()..].split_once('/').unwrap();
        let _silent = TcpStream::connect(host).unwrap();
        let asked = Instant::now();
        let mut tv = TcpStream::connect(host).unwrap();
        write!(tv, "GET /{path} HTTP/1.1\r\n\r\n").unwrap();
        let mut reply = String::new();
        tv.read_to_string(&mut reply).unwrap();
        assert!(reply.contains("Hello"), "{reply}");
        assert!(asked.elapsed() < READ_WITHIN);
    }

    #[test]
    fn a_stream_that_begins_later_drops_and_trims_lines() {
        let cues = [
            cue(0, 1000, "a"),
            cue(1500, 4000, "b"),
            cue(5000, 6000, "c"),
        ];
        assert_eq!(from(&cues, 0), cues);
        assert_eq!(from(&cues, 2000), [cue(0, 2000, "b"), cue(3000, 4000, "c")]);
    }

    #[test]
    fn the_files_are_webvtt_and_srt() {
        let cues = [cue(1500, 3_723_004, "a --> b")];
        assert_eq!(
            vtt(&cues),
            "WEBVTT\n\n00:00:01.500 --> 01:02:03.004\na -> b\n\n"
        );
        assert_eq!(srt(&cues), "1\n00:00:01,500 --> 01:02:03,004\na --> b\n\n");
    }

    #[test]
    fn only_a_registered_file_is_served_with_cors() {
        let ok = response("GET", Some(("text/vtt", b"WEBVTT".to_vec())));
        let ok = String::from_utf8(ok).unwrap();
        assert!(ok.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(ok.contains("Access-Control-Allow-Origin: *\r\n"));
        assert!(ok.contains("Content-Length: 6\r\n"));
        assert!(ok.ends_with("\r\n\r\nWEBVTT"));
        let head = response("HEAD", Some(("text/vtt", b"WEBVTT".to_vec())));
        assert!(head.ends_with(b"Content-Length: 6\r\n\r\n"));
        assert!(response("OPTIONS", None).starts_with(b"HTTP/1.1 204 "));
        assert!(response("GET", None).starts_with(b"HTTP/1.1 404 "));
        assert!(response("POST", Some(("text/vtt", Vec::new()))).starts_with(b"HTTP/1.1 404 "));
    }

    #[test]
    fn a_registered_file_is_fetched_over_the_network() {
        let found = serve(&[cue(0, 1000, "Hi")], "127.0.0.1", 0, Some("en".into())).unwrap();
        assert_eq!(found.language.as_deref(), Some("en"));
        let (host, path) = found
            .vtt
            .strip_prefix("http://")
            .unwrap()
            .split_once('/')
            .unwrap();
        let mut stream = TcpStream::connect(host).unwrap();
        write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 200 OK"));
        assert!(reply.ends_with("WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nHi\n\n"));
        let mut stream = TcpStream::connect(host).unwrap();
        write!(stream, "GET /nothing HTTP/1.1\r\n\r\n").unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 404"));
    }
}
