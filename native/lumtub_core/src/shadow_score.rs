//! 跟读相似度: how closely a take of a line follows the line as the video
//! says it, in melody, rhythm and length, and the two drawn side by side.
//! It says nothing about whether each sound was right.
//!
//! Both are cut into 10 ms frames of 40 ms. Each frame gets its loudness,
//! zero crossings and high-band share (rough timbre, for aligning), and
//! when voiced its pitch by YIN (de Cheveigné and Kawahara 2002) in 60 to
//! 600 Hz, as semitones from the speaker's own median so a man shadowing
//! a woman is not marked down for his voice. Silence before and after is
//! trimmed. Dynamic time warping (Sakoe and Chiba 1978, a band of ±15 %)
//! lines the take up on everything but pitch, so the pitch it is then
//! judged on did not bend the alignment. Then:
//! - pitch: Q = 100 · 2^(−E/2), E the mean gap in semitones over frames
//!   voiced in both (2 semitones off scores 50);
//! - rhythm: Q = 100 · 2^(−E/0.15), E the mean |i/N − j/M| of the path,
//!   so rushing and dragging count but an even tempo does not;
//! - length: Q = 100 · 2^(−|ln r| / ln 1.5), r the ratio of the lengths.
//!
//! Weights 0.4 / 0.4 / 0.2, or 0.5 / 0.35 / 0.15 for tone and
//! pitch-accent languages. The curves and weights are starting values
//! suggested to this project, not a published standard; prosody scored
//! this way agrees with raters at r ≈ 0.8–0.9 in studies of similar
//! methods (Cheng 2011). A take with too little voice to compare, or far
//! shorter than the line, is refused rather than scored.

use serde_json::{Value, json};
use std::ffi::c_char;

use crate::mic::{read_wav, resample};
use crate::taste::{give, text};

const RATE: u32 = 16_000;
const HOP: usize = 160;
const WINDOW: usize = 640;
/// 60 to 600 Hz: the pitch of speaking voices.
const LEAST_LAG: usize = (RATE / 600) as usize;
const MOST_LAG: usize = (RATE / 60) as usize;
const YIN_THRESHOLD: f64 = 0.15;
/// The longest stretch compared, in frames (30 s); a longer one is cut.
const MOST_FRAMES: usize = 3000;
/// Points in each drawn line.
const POINTS: usize = 120;

/// One frame: loudness from 0 to 1, zero crossings and the share of
/// energy in the high band (both 0 to 1), and pitch in semitones from
/// the median when voiced.
#[derive(Clone, Copy, Debug)]
struct Frame {
    loud: f64,
    crossings: f64,
    bright: f64,
    pitch: Option<f64>,
}

fn frames(samples: &[i16], rate: u32) -> Vec<Frame> {
    let samples = resample(samples, rate, RATE);
    let x: Vec<f64> = samples.iter().map(|&s| s as f64 / 32768.0).collect();
    let count = if x.len() > WINDOW + MOST_LAG {
        ((x.len() - WINDOW - MOST_LAG) / HOP + 1).min(MOST_FRAMES)
    } else {
        0
    };
    let mut raw: Vec<(f64, Option<f64>, f64, f64)> = Vec::with_capacity(count);
    let mut difference = vec![0.0f64; MOST_LAG + 1];
    for f in 0..count {
        let at = f * HOP;
        let window = &x[at..at + WINDOW];
        let energy = window.iter().map(|v| v * v).sum::<f64>();
        let rms = (energy / WINDOW as f64).sqrt();
        let crossings = window
            .windows(2)
            .filter(|p| (p[0] >= 0.0) != (p[1] >= 0.0))
            .count() as f64
            / WINDOW as f64;
        // The first difference lifts the high band: its share of energy.
        let high = window
            .windows(2)
            .map(|p| (p[1] - p[0]).powi(2))
            .sum::<f64>();
        let bright = if energy > 0.0 {
            (high / energy / 4.0).min(1.0)
        } else {
            0.0
        };
        let pitch = yin(&x[at..at + WINDOW + MOST_LAG], &mut difference);
        raw.push((rms, pitch, crossings, bright));
    }
    let loudest = raw.iter().map(|r| r.0).fold(0.0, f64::max);
    if loudest <= 0.0 {
        return Vec::new();
    }
    // Quiet frames are not voice, whatever YIN found in their noise.
    let floor = loudest * 0.08;
    let mut voiced: Vec<f64> = raw
        .iter()
        .filter(|r| r.0 > floor)
        .filter_map(|r| r.1)
        .collect();
    let median = if voiced.is_empty() {
        1.0
    } else {
        let mid = voiced.len() / 2;
        *voiced.select_nth_unstable_by(mid, f64::total_cmp).1
    };
    let mut out: Vec<Frame> = raw
        .iter()
        .map(|&(rms, hz, crossings, bright)| Frame {
            loud: (rms / loudest).sqrt(),
            crossings: (crossings * 4.0).min(1.0),
            bright,
            pitch: hz
                .filter(|_| rms > floor)
                .map(|hz| 12.0 * (hz / median).log2()),
        })
        .collect();
    // Silence before and after the voice is not the line.
    let quiet = (floor / loudest).sqrt();
    let first = out.iter().position(|f| f.loud > quiet).unwrap_or(0);
    let last = out
        .iter()
        .rposition(|f| f.loud > quiet)
        .map_or(0, |l| l + 1);
    if first < last {
        out.truncate(last);
        out.drain(..first);
    }
    out
}

/// The pitch of [x]'s first [WINDOW] samples in Hz, or none when unvoiced.
fn yin(x: &[f64], d: &mut [f64]) -> Option<f64> {
    for (lag, slot) in d.iter_mut().enumerate().skip(1) {
        let mut sum = 0.0;
        for i in 0..WINDOW {
            let delta = x[i] - x[i + lag];
            sum += delta * delta;
        }
        *slot = sum;
    }
    // Cumulative mean normalised difference.
    d[0] = 1.0;
    let mut running = 0.0;
    for (lag, slot) in d.iter_mut().enumerate().skip(1) {
        running += *slot;
        *slot = if running > 0.0 {
            *slot * lag as f64 / running
        } else {
            1.0
        };
    }
    let mut lag = LEAST_LAG;
    while lag < MOST_LAG {
        if d[lag] < YIN_THRESHOLD {
            while lag + 1 < MOST_LAG && d[lag + 1] < d[lag] {
                lag += 1;
            }
            // Parabolic interpolation around the dip.
            let (a, b, c) = (d[lag - 1], d[lag], d[lag + 1]);
            let bend = a - 2.0 * b + c;
            let shift = if bend.abs() > 1e-12 {
                0.5 * (a - c) / bend
            } else {
                0.0
            };
            return Some(RATE as f64 / (lag as f64 + shift.clamp(-1.0, 1.0)));
        }
        lag += 1;
    }
    None
}

/// The cost of matching two frames, on how they sound but not on their
/// pitch: loudness, timbre and whether they are voiced.
fn cost(a: Frame, b: Frame) -> f64 {
    let voiced = if a.pitch.is_some() == b.pitch.is_some() {
        0.0
    } else {
        0.3
    };
    (a.loud - b.loud).abs()
        + 0.5 * (a.crossings - b.crossings).abs()
        + 0.5 * (a.bright - b.bright).abs()
        + voiced
}

/// 100, halved for every [half] of [gap].
fn halving(gap: f64, half: f64) -> f64 {
    100.0 * 2f64.powf(-gap / half)
}

/// The warping path between [a] and [b] inside a band, first frames
/// first. O(n·band) time and memory.
fn warp(a: &[Frame], b: &[Frame]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    if n == 0 || m == 0 {
        return Vec::new();
    }
    // ±15 % of the line, and always room for the difference in length.
    let band = (n.max(m) * 15 / 100).max(n.abs_diff(m) + 10);
    let centre = |i: usize| i * m / n;
    let width = 2 * band + 1;
    let mut total = vec![f64::INFINITY; n * width];
    let slot = |i: usize, j: usize| -> Option<usize> {
        let c = centre(i) as isize;
        let k = j as isize - c + band as isize;
        (0..width as isize)
            .contains(&k)
            .then(|| i * width + k as usize)
    };
    for (i, &left) in a.iter().enumerate() {
        let c = centre(i);
        let from = c.saturating_sub(band);
        let to = (c + band + 1).min(m);
        for (j, &right) in b.iter().enumerate().take(to).skip(from) {
            let here = cost(left, right);
            let best = if i == 0 && j == 0 {
                0.0
            } else {
                let mut best = f64::INFINITY;
                if i > 0 {
                    for (p, q) in [(i - 1, j), (i - 1, j.wrapping_sub(1))] {
                        if q < m
                            && let Some(s) = slot(p, q)
                        {
                            best = best.min(total[s]);
                        }
                    }
                }
                if j > 0
                    && let Some(s) = slot(i, j - 1)
                {
                    best = best.min(total[s]);
                }
                best
            };
            if let Some(s) = slot(i, j) {
                total[s] = here + best;
            }
        }
    }
    let mut path = vec![(n - 1, m - 1)];
    let (mut i, mut j) = (n - 1, m - 1);
    let at = |i: usize, j: usize| slot(i, j).map_or(f64::INFINITY, |s| total[s]);
    while i > 0 || j > 0 {
        let steps = [
            (i.checked_sub(1), j.checked_sub(1)),
            (i.checked_sub(1), Some(j)),
            (Some(i), j.checked_sub(1)),
        ];
        let mut best = (f64::INFINITY, i, j);
        for (p, q) in steps {
            if let (Some(p), Some(q)) = (p, q) {
                let v = at(p, q);
                if v < best.0 {
                    best = (v, p, q);
                }
            }
        }
        if best.0.is_infinite() {
            break;
        }
        (i, j) = (best.1, best.2);
        path.push((i, j));
    }
    path.reverse();
    path
}

/// [frames] as [POINTS] loudness peaks and pitches for drawing.
fn drawn(frames: &[Frame]) -> Value {
    let mut peaks = Vec::with_capacity(POINTS);
    let mut pitch = Vec::with_capacity(POINTS);
    for p in 0..POINTS {
        let from = p * frames.len() / POINTS;
        let to = ((p + 1) * frames.len() / POINTS)
            .max(from + 1)
            .min(frames.len());
        let part = &frames[from.min(frames.len())..to];
        peaks.push(part.iter().map(|f| f.loud).fold(0.0, f64::max));
        let voiced: Vec<f64> = part.iter().filter_map(|f| f.pitch).collect();
        pitch.push(if voiced.is_empty() {
            Value::Null
        } else {
            json!(voiced.iter().sum::<f64>() / voiced.len() as f64)
        });
    }
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    json!({
        "peaks": peaks.into_iter().map(round).collect::<Vec<_>>(),
        "pitch": pitch.into_iter().map(|v| v.as_f64().map_or(Value::Null, |v| json!(round(v)))).collect::<Vec<_>>(),
    })
}

/// [samples] at [rate] drawn: `{original: {peaks, pitch}, seconds}`.
pub fn shape(samples: &[i16], rate: u32) -> Value {
    let a = frames(samples, rate);
    if a.len() < 10 {
        return json!({"error": "too short"});
    }
    json!({"original": drawn(&a), "seconds": [a.len() as f64 * HOP as f64 / RATE as f64]})
}

/// Compares [take] with [original], both 16-bit samples with their rates.
pub fn compare(original: (&[i16], u32), take: (&[i16], u32), tonal: bool) -> Value {
    let a = frames(original.0, original.1);
    let b = frames(take.0, take.1);
    if a.len() < 10 || b.len() < 10 {
        return json!({"error": "too short"});
    }
    let voiced = |f: &[Frame]| f.iter().filter(|f| f.pitch.is_some()).count();
    // Half the line left out, or hardly any voice: nothing fair to score.
    if (b.len() as f64) < a.len() as f64 * 0.5 || voiced(&b) * 10 < voiced(&a) * 3 {
        return json!({"error": "incomplete", "original": drawn(&a), "take": drawn(&b)});
    }
    let path = warp(&a, &b);
    let mut pitch_gap = 0.0;
    let mut pitched = 0usize;
    let mut stray = 0.0;
    // Ahead (+) or behind (−) of the original, in each half of the line.
    let mut lead = [0.0f64; 2];
    let mut counted = [0usize; 2];
    let (n, m) = ((a.len() - 1).max(1) as f64, (b.len() - 1).max(1) as f64);
    for &(i, j) in &path {
        if let (Some(x), Some(y)) = (a[i].pitch, b[j].pitch) {
            pitch_gap += (x - y).abs().min(12.0);
            pitched += 1;
        }
        let (at, ahead) = (i as f64 / n, j as f64 / m - i as f64 / n);
        stray += ahead.abs();
        let half = usize::from(at >= 0.5);
        lead[half] += ahead;
        counted[half] += 1;
    }
    if pitched < 10 {
        return json!({"error": "incomplete", "original": drawn(&a), "take": drawn(&b)});
    }
    let pitch_score = halving(pitch_gap / pitched as f64, 2.0);
    let rhythm_score = halving(stray / path.len() as f64, 0.15);
    let ratio = b.len() as f64 / a.len() as f64;
    let speed_score = halving(ratio.ln().abs(), 1.5f64.ln());
    let (wp, wr, ws) = if tonal {
        (0.50, 0.35, 0.15)
    } else {
        (0.40, 0.40, 0.20)
    };
    let score = wp * pitch_score + wr * rhythm_score + ws * speed_score;
    let seconds = |frames: usize| frames as f64 * HOP as f64 / RATE as f64;
    // What to work on, in words: the UI shows these, not the numbers,
    // until the scores are calibrated against listeners.
    let range = |f: &[Frame]| {
        let mut p: Vec<f64> = f.iter().filter_map(|f| f.pitch).collect();
        if p.len() < 10 {
            return 0.0;
        }
        p.sort_unstable_by(f64::total_cmp);
        p[p.len() * 9 / 10] - p[p.len() / 10]
    };
    let (theirs, mine) = (range(&a), range(&b));
    let pitch_note = if mine < theirs * 0.6 {
        "flat"
    } else if mine > theirs * 1.6 && mine - theirs > 2.0 {
        "wide"
    } else if pitch_score < 60.0 {
        "off"
    } else {
        "close"
    };
    let mean = |h: usize| lead[h] / counted[h].max(1) as f64;
    let worst = if mean(0).abs() >= mean(1).abs() { 0 } else { 1 };
    let rhythm_note = if rhythm_score >= 70.0 || mean(worst).abs() < 0.03 {
        "close"
    } else {
        match (worst, mean(worst) > 0.0) {
            (0, true) => "rushed early",
            (0, false) => "dragged early",
            (_, true) => "rushed late",
            (_, false) => "dragged late",
        }
    };
    let length_note = if ratio > 1.15 {
        "slow"
    } else if ratio < 0.87 {
        "fast"
    } else {
        "close"
    };
    json!({
        "notes": {"pitch": pitch_note, "rhythm": rhythm_note, "length": length_note},
        "score": score.round(),
        "pitch": pitch_score.round(),
        "rhythm": rhythm_score.round(),
        "speed": speed_score.round(),
        "seconds": [seconds(a.len()), seconds(b.len())],
        "original": drawn(&a),
        "take": drawn(&b),
    })
}

/// [compare] for Dart, from `{original: WAV path, seconds: the line's
/// length at its end, take: WAV path, tonal: whether the language is a
/// tone or pitch-accent one}`, or [shape] without a take;
/// `{error}` when it cannot.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_shadow_compare(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let ask: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let done = (|| -> Result<Value, String> {
        let read = |key: &str| -> Result<(Vec<i16>, u32), String> {
            let path = ask[key].as_str().ok_or("no path")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            if bytes.len() > 64 << 20 {
                return Err("too long".into());
            }
            read_wav(&bytes)
        };
        let (mut original, rate) = read("original")?;
        // Only the end of the original is the line.
        if let Some(seconds) = ask["seconds"].as_f64().filter(|s| *s > 0.0) {
            let keep = ((seconds * rate as f64) as usize).min(original.len());
            original.drain(..original.len() - keep);
        }
        // Without a take yet, only the line is drawn.
        if ask["take"].as_str().is_none_or(str::is_empty) {
            return Ok(shape(&original, rate));
        }
        let (take, take_rate) = read("take")?;
        let tonal = ask["tonal"].as_bool().unwrap_or(false);
        Ok(compare((&original, rate), (&take, take_rate), tonal))
    })();
    give(done.unwrap_or_else(|e| json!({ "error": e })).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A voice-like tone gliding from [from] to [to] Hz over [seconds].
    fn glide(from: f64, to: f64, seconds: f64) -> Vec<i16> {
        let n = (seconds * RATE as f64) as usize;
        let mut phase = 0.0f64;
        (0..n)
            .map(|i| {
                let t = i as f64 / n as f64;
                phase += 2.0 * std::f64::consts::PI * (from + (to - from) * t) / RATE as f64;
                let envelope = (std::f64::consts::PI * t).sin();
                (8000.0 * envelope * (phase.sin() + 0.5 * (2.0 * phase).sin())) as i16
            })
            .collect()
    }

    #[test]
    fn yin_finds_the_pitch() {
        let tone = glide(200.0, 200.0, 0.2);
        let x: Vec<f64> = tone.iter().map(|&s| s as f64 / 32768.0).collect();
        let mut d = vec![0.0; MOST_LAG + 1];
        let hz = yin(&x[800..800 + WINDOW + MOST_LAG], &mut d).unwrap();
        assert!((hz - 200.0).abs() < 3.0, "{hz}");
    }

    #[test]
    fn the_same_melody_lower_and_slower_scores_well_and_the_opposite_badly() {
        let original = glide(180.0, 300.0, 1.5);
        // An octave lower and a little slower: the melody still rises.
        let good = glide(90.0, 150.0, 1.8);
        let bad = glide(320.0, 140.0, 1.0);
        let good = compare((&original, RATE), (&good, RATE), false);
        let bad = compare((&original, RATE), (&bad, RATE), false);
        assert!(good["score"].as_f64().unwrap() > 75.0, "{good}");
        assert!(
            bad["score"].as_f64().unwrap() < good["score"].as_f64().unwrap() - 20.0,
            "{bad}"
        );
        assert_eq!(good["original"]["peaks"].as_array().unwrap().len(), POINTS);
        assert_eq!(good["notes"]["length"], "slow", "{good}");
        // The same line said on one note is flat.
        let monotone = compare((&original, RATE), (&glide(200.0, 200.0, 1.5), RATE), false);
        assert_eq!(monotone["notes"]["pitch"], "flat", "{monotone}");
    }

    #[test]
    fn silence_and_short_takes_are_refused() {
        let quiet = vec![0i16; RATE as usize];
        assert!(compare((&quiet, RATE), (&quiet, RATE), false)["error"].is_string());
        // Half the line left out.
        let line = glide(180.0, 300.0, 2.0);
        let half = glide(180.0, 240.0, 0.8);
        assert_eq!(
            compare((&line, RATE), (&half, RATE), false)["error"],
            "incomplete"
        );
        assert!(
            compare((&glide(200.0, 200.0, 1.0), RATE), (&[1, 2, 3], RATE), false)["error"]
                .is_string()
        );
    }
}
