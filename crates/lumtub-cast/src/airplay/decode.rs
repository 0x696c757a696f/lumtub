//! The sound sent to AirPlay speakers: an AAC stream in MP4 (the core's own
//! cast server serves the video's sound that way, fetched from YouTube
//! through the user's network settings) decoded to 16-bit stereo PCM at
//! 44.1 kHz and cut into packets of [alac::FRAMES] frames. Decoding is
//! Symphonia's, in this process: the app ships no ffmpeg.

use super::alac;
use std::io::{Cursor, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as MediaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;

/// What the decoder hands on.
#[derive(Debug)]
pub enum Fed {
    /// One packet: [alac::SAMPLES] interleaved samples (the last one of the
    /// stream may be shorter).
    Audio(Vec<i16>),
    /// The stream ended.
    End,
    Failed(String),
}

/// Packets decoded ahead of sending, about 0.75 s.
const AHEAD: usize = 96;
/// The most bytes of an HTTP answer's head.
const MAX_HEAD: usize = 16 << 10;
/// Silence after which the stream is given up.
const SILENCE: Duration = Duration::from_secs(30);

/// A decoder running on its own thread; dropping it stops the thread.
pub struct Feed {
    pub packets: Receiver<Fed>,
    stop: Arc<AtomicBool>,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl Feed {
    /// Decodes the stream at `url` (plain HTTP to an address, as the cast
    /// server serves it), leaving out its first `skip` frames.
    pub fn http(url: &str, skip: u64) -> Result<Feed, String> {
        let (address, path) = split_url(url)?;
        let (sender, packets) = sync_channel(AHEAD);
        let stop = Arc::new(AtomicBool::new(false));
        let stream = Arc::new(Mutex::new(None));
        let feed = Feed {
            packets,
            stop: stop.clone(),
            stream: stream.clone(),
        };
        std::thread::Builder::new()
            .name("lumtub-airplay-decode".into())
            .spawn(move || {
                let fed = match get(address, &path, &stream, &stop) {
                    Ok(body) => decode(body, skip, &sender, &stop),
                    Err(e) => Err(e),
                };
                let _ = sender.send(match fed {
                    Ok(()) => Fed::End,
                    Err(e) => Fed::Failed(e),
                });
            })
            .map_err(|e| e.to_string())?;
        Ok(feed)
    }

    /// Decodes `data` on a thread, for tests and fuzzing.
    pub fn bytes(data: Vec<u8>, skip: u64) -> Feed {
        let (sender, packets) = sync_channel(AHEAD);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let fed = decode(Cursor::new(data), skip, &sender, &flag);
            let _ = sender.send(match fed {
                Ok(()) => Fed::End,
                Err(e) => Fed::Failed(e),
            });
        });
        Feed {
            packets,
            stop,
            stream: Arc::new(Mutex::new(None)),
        }
    }

    /// A feed of packets made elsewhere, for tests.
    pub fn from_channel(packets: Receiver<Fed>) -> Feed {
        Feed {
            packets,
            stop: Arc::new(AtomicBool::new(false)),
            stream: Arc::new(Mutex::new(None)),
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(s) = self
            .stream
            .lock()
            .expect("lock poisoned by a panic")
            .as_ref()
        {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

/// The address and path of an `http://` URL whose host is an IP address.
fn split_url(url: &str) -> Result<(SocketAddr, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("only http:// addresses are decoded")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let address = host
        .parse::<SocketAddr>()
        .or_else(|_| format!("{host}:80").parse())
        .map_err(|_| format!("not an address: {host}"))?;
    if path.contains(['\r', '\n', ' ']) {
        return Err("bad path".into());
    }
    Ok((address, path))
}

/// GETs `path`; the body as a reader, after a 200 answer.
fn get(
    address: SocketAddr,
    path: &str,
    keep: &Mutex<Option<TcpStream>>,
    stop: &AtomicBool,
) -> Result<impl Read + Send + Sync + 'static, String> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|e| format!("could not reach the stream: {e}"))?;
    stream
        .set_read_timeout(Some(SILENCE))
        .map_err(|e| e.to_string())?;
    if let Ok(clone) = stream.try_clone() {
        *keep.lock().expect("lock poisoned by a panic") = Some(clone);
    }
    if stop.load(Ordering::Relaxed) {
        return Err("stopped".into());
    }
    let host = match address {
        SocketAddr::V4(a) => a.to_string(),
        SocketAddr::V6(a) => format!("[{}]:{}", a.ip(), a.port()),
    };
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .map_err(|e| format!("could not ask for the stream: {e}"))?;
    let mut head = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(at) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        if head.len() > MAX_HEAD {
            return Err("the stream's answer is too long".into());
        }
        let n = stream
            .read(&mut chunk)
            .map_err(|e| format!("no answer from the stream: {e}"))?;
        if n == 0 {
            return Err("the stream closed before answering".into());
        }
        head.extend_from_slice(&chunk[..n]);
    };
    let first = head
        .split(|&b| b == b'\r')
        .next()
        .map(|l| String::from_utf8_lossy(l).to_string())
        .unwrap_or_default();
    if first.split_whitespace().nth(1) != Some("200") {
        return Err(format!("the stream answered {first}"));
    }
    let body = head.split_off(end);
    Ok(Cursor::new(body).chain(stream))
}

/// Turns 44.1 kHz stereo frames of any rate and channel count into the
/// packets [Fed::Audio] carries.
struct Packer {
    /// Frames still to leave out.
    skip: u64,
    samples: Vec<i16>,
    /// The input rate, and how far into the next input frame the next
    /// output frame falls, for linear resampling.
    rate: u32,
    phase: f64,
    previous: [f32; 2],
}

impl Packer {
    fn new(skip: u64) -> Packer {
        Packer {
            skip,
            samples: Vec::with_capacity(alac::SAMPLES * 2),
            rate: alac::RATE,
            phase: 0.0,
            previous: [0.0; 2],
        }
    }

    fn sample(value: f32) -> i16 {
        (value * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16
    }

    fn frame(&mut self, frame: [f32; 2]) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        self.samples.push(Self::sample(frame[0]));
        self.samples.push(Self::sample(frame[1]));
    }

    /// Takes interleaved samples of `channels` channels at `rate` Hz.
    fn push(&mut self, interleaved: &[f32], channels: usize, rate: u32) {
        if channels == 0 || rate == 0 {
            return;
        }
        if rate != self.rate {
            self.rate = rate;
            self.phase = 0.0;
        }
        let stereo = |i: usize| -> [f32; 2] {
            let at = i * channels;
            let left = interleaved.get(at).copied().unwrap_or(0.0);
            let right = if channels > 1 {
                interleaved.get(at + 1).copied().unwrap_or(0.0)
            } else {
                left
            };
            [left, right]
        };
        let frames = interleaved.len() / channels;
        if rate == alac::RATE {
            for i in 0..frames {
                self.frame(stereo(i));
            }
            return;
        }
        // Linear interpolation between the frame before and the one at
        // each output time; `previous` is the input frame before this run.
        let step = f64::from(rate) / f64::from(alac::RATE);
        let mut t = self.phase;
        while t < frames as f64 {
            let i = t.floor() as usize;
            let before = if i == 0 { self.previous } else { stereo(i - 1) };
            let after = stereo(i);
            let w = (t - i as f64) as f32;
            self.frame([
                before[0] + (after[0] - before[0]) * w,
                before[1] + (after[1] - before[1]) * w,
            ]);
            t += step;
        }
        self.phase = t - frames as f64;
        if frames > 0 {
            self.previous = stereo(frames - 1);
        }
    }

    /// Whole packets taken so far.
    fn ready(&mut self) -> Vec<Vec<i16>> {
        let mut out = Vec::new();
        while self.samples.len() >= alac::SAMPLES {
            let rest = self.samples.split_off(alac::SAMPLES);
            out.push(std::mem::replace(&mut self.samples, rest));
        }
        out
    }
}

/// Decodes the first audio track of an MP4 read from `input` and sends its
/// packets to `out` until the stream ends, `stop` is set or nobody takes
/// them any more.
pub fn decode(
    input: impl Read + Send + Sync + 'static,
    skip: u64,
    out: &SyncSender<Fed>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let source = MediaSourceStream::new(Box::new(ReadOnlySource::new(input)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("m4a");
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("the sound could not be read: {e}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("the stream has no sound")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err("the stream has no sound".into());
    };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| format!("the sound's codec is not supported: {e}"))?;
    let mut packer = Packer::new(skip);
    let mut interleaved: Vec<f32> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(MediaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("the sound stopped: {e}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged packet is left out, as players do.
            Err(MediaError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("the sound could not be decoded: {e}")),
        };
        let channels = decoded.spec().channels().count();
        let rate = decoded.spec().rate();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        packer.push(&interleaved, channels, rate);
        for samples in packer.ready() {
            if out.send(Fed::Audio(samples)).is_err() {
                return Ok(());
            }
        }
    }
    if !packer.samples.is_empty() {
        let _ = out.send(Fed::Audio(std::mem::take(&mut packer.samples)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_split() {
        let (a, p) = split_url("http://192.168.1.2:8080/abc.m4a").unwrap();
        assert_eq!(a.to_string(), "192.168.1.2:8080");
        assert_eq!(p, "/abc.m4a");
        let (a, _) = split_url("http://[::1]:9/x").unwrap();
        assert_eq!(a.port(), 9);
        assert!(split_url("https://example.com/x").is_err());
        assert!(split_url("http://example.com/x").is_err());
        assert!(split_url("http://1.2.3.4:5/a b").is_err());
    }

    #[test]
    fn packer_cuts_packets_and_skips() {
        let mut p = Packer::new(2);
        let input: Vec<f32> = (0..2000).map(|i| (i % 7) as f32 / 10.0).collect();
        p.push(&input, 2, 44_100);
        let packets = p.ready();
        // 1000 frames, 2 left out: two packets of 352 and 296 frames left.
        assert_eq!(packets.len(), 2);
        assert_eq!(p.samples.len(), (998 - 704) * 2);
        assert_eq!(packets[0][0], Packer::sample(input[4]));
        // Mono is sent to both channels.
        let mut m = Packer::new(0);
        m.push(&[0.5; 400], 1, 44_100);
        let one = m.ready();
        assert_eq!(one[0][0], one[0][1]);
    }

    #[test]
    fn packer_resamples_48_khz() {
        let mut p = Packer::new(0);
        // One second at 48 kHz in ten pieces gives a second at 44.1 kHz.
        for _ in 0..10 {
            p.push(&vec![0.25f32; 4800 * 2], 2, 48_000);
        }
        let frames = p.ready().len() * alac::FRAMES + p.samples.len() / 2;
        assert!((frames as i64 - 44_100).abs() <= 2, "{frames}");
        assert!(p.ready().is_empty());
        assert_eq!(p.samples.last().copied(), Some(Packer::sample(0.25)));
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        let feed = Feed::bytes(b"not a media file at all".to_vec(), 0);
        assert!(matches!(feed.packets.recv().unwrap(), Fed::Failed(_)));
    }

    /// An AAC file as the cast server sends it (fragmented MP4), made by
    /// ffmpeg when it is installed: 2 s of a 1 kHz tone decodes to about 2 s
    /// of loud 44.1 kHz stereo (AAC's priming
    /// frames are not trimmed).
    #[test]
    fn decodes_fragmented_aac() {
        let dir = std::env::temp_dir().join(format!("lumtub-airplay-aac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("sine=frequency=1000:duration=2:sample_rate=44100")
            .args(["-ac", "2", "-c:a", "aac", "-b:a", "128k", "-movflags"])
            .arg("+frag_keyframe+empty_moov+default_base_moof")
            .args(["-frag_duration", "500000"])
            .arg(&file)
            .status();
        let Ok(made) = made else {
            return;
        };
        assert!(made.success());
        let data = std::fs::read(&file).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let feed = Feed::bytes(data, 441);
        let mut samples = Vec::new();
        loop {
            match feed.packets.recv().unwrap() {
                Fed::Audio(s) => samples.extend(s),
                Fed::End => break,
                Fed::Failed(e) => panic!("{e}"),
            }
        }
        let frames = samples.len() / 2;
        assert!(
            (86_000..90_500).contains(&frames),
            "{frames} frames for 2 s less 10 ms, with the encoder's priming"
        );
        let loud = samples[20_000..20_400]
            .iter()
            .map(|s| i32::from(*s).abs())
            .max();
        assert!(loud.unwrap() > 2000, "{loud:?}");
    }
}
