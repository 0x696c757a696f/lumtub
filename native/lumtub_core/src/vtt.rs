//! Just enough WebVTT to translate a track cue by cue, and to show automatic
//! captions as whole lines: the cues of a track, the sentences they make,
//! the lines a sentence shows in, and a translation cut to those lines.
//!
//! It works the way the app's Dart did before (`WebVtt` in
//! lib/subtitle_files.dart), to the character: widths count UTF-16 units as
//! Dart's `String.length` does, `\s` is JavaScript's, trimming is Dart's,
//! and times are Dart `Duration`s in microseconds. Where the Dart looked
//! again at the whole text on every step (the width of a sentence as it
//! grew, every place to cut for every cut), this keeps running totals and
//! stops looking once no later place can be better.

use std::ffi::c_char;

use serde::{Deserialize, Serialize};

use crate::caption_lines::{
    clause_tail, join, joins_unspaced, sentence_end, spaced, unspaced, width,
};
use crate::taste::{give_json, outside};

/// One cue: its timing line and its text on one line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cue {
    pub timing: String,
    pub text: String,
}

/// Microseconds, as Dart's `Duration` keeps them.
type Micros = i64;

const MS: Micros = 1000;
/// How far apart two cues may be and still run on into one sentence.
const GAP: Micros = 1200 * MS;

/// JavaScript's `\s`, which Dart's `RegExp` uses.
pub(crate) fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// What Dart's `String.trim` removes.
pub(crate) fn dart_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

pub(crate) fn dart_trim(s: &str) -> &str {
    s.trim_matches(dart_space)
}

fn char_width(c: char) -> usize {
    c.len_utf16() + usize::from(unspaced(c))
}

fn cjk_stop(c: char) -> bool {
    matches!(
        c,
        '，' | '。' | '、' | '！' | '？' | '；' | '：' | '…' | '）' | '」' | '』'
    )
}

/// `^\s*[\d:.]+\s+-->\s+[\d:.]+`: [line] is a timing line.
fn is_timing(line: &str) -> bool {
    let stamp = |c: char| c.is_ascii_digit() || c == ':' || c == '.';
    let rest = line.trim_start_matches(js_space);
    let after = rest.trim_start_matches(stamp);
    if after.len() == rest.len() {
        return false;
    }
    let rest = after.trim_start_matches(js_space);
    if rest.len() == after.len() {
        return false;
    }
    let Some(rest) = rest.strip_prefix("-->") else {
        return false;
    };
    let after = rest.trim_start_matches(js_space);
    after.len() != rest.len() && after.starts_with(stamp)
}

/// [line] without `<…>` tags.
fn untagged(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn unescape(text: &str) -> String {
    let mut text = text.to_owned();
    for (from, to) in [
        ("&nbsp;", " "),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ] {
        if text.contains(from) {
            text = text.replace(from, to);
        }
    }
    text
}

/// The cues of [vtt], each with its text on one line and without the word
/// timings of automatic captions. Automatic captions repeat the line before
/// as the first line of the next cue; only new lines stay.
pub fn cues(vtt: &str) -> Vec<Cue> {
    let vtt = vtt.replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut previous: Option<String> = None;
    for block in vtt.split("\n\n").filter(|b| !b.is_empty()) {
        // Runs of three or more line breaks leave empty pieces here, as
        // Dart's split on `\n{2,}` would not; neither has a timing line.
        let block = block.trim_start_matches('\n');
        let mut lines = block.split('\n');
        let Some(timing) = lines.by_ref().find(|l| is_timing(l)) else {
            continue;
        };
        let mut text: Vec<String> = lines
            .filter_map(|line| {
                let clean = unescape(&untagged(line));
                let clean = dart_trim(&clean);
                (!clean.is_empty()).then(|| clean.to_owned())
            })
            .collect();
        if text.first().is_some_and(|f| Some(f) == previous.as_ref()) {
            text.remove(0);
            // Roll-up captions scroll the last line up on its own for a
            // moment before the next one comes in: it stays shown.
            if text.is_empty() {
                if let Some(last) = out.last_mut() {
                    *last = held(last, timing);
                }
                continue;
            }
        }
        let Some(last) = text.last() else {
            continue;
        };
        previous = Some(last.clone());
        out.push(Cue {
            timing: dart_trim(timing).to_owned(),
            text: text.join(" "),
        });
    }
    out
}

/// [cue] kept on to the end of [timing] when [timing] starts while it
/// shows and ends after it.
fn held(cue: &Cue, timing: &str) -> Cue {
    let (start, end) = (start_of(timing), end_of(timing));
    if start > end_of(&cue.timing) || end <= end_of(&cue.timing) {
        return cue.clone();
    }
    let from = cue.timing.split("-->").next().unwrap_or("");
    Cue {
        timing: format!("{} --> {}", dart_trim(from), stamp(end)),
        text: cue.text.clone(),
    }
}

/// Dart's `double.tryParse`: a sign, digits with a point and an exponent,
/// `Infinity` or `NaN`.
fn dart_double(s: &str) -> Option<f64> {
    let s = dart_trim(s);
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    if body == "Infinity" || body == "NaN" {
        let value = if body == "NaN" {
            f64::NAN
        } else {
            f64::INFINITY
        };
        return Some(if s.starts_with('-') { -value } else { value });
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && fraction.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !digits(e) {
            return None;
        }
    }
    s.parse().ok()
}

/// Dart's `int.tryParse`: a sign and decimal digits, or `0x` and hex digits;
/// none past 64 bits.
pub(crate) fn dart_int(s: &str) -> Option<i64> {
    let s = dart_trim(s);
    let (negative, body) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (radix, digits) = match body.get(..2) {
        Some("0x" | "0X") => (16, &body[2..]),
        _ => (10, body),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let value = i128::from_str_radix(digits, radix).ok()?;
    let value = if negative { -value } else { value };
    i64::try_from(value).ok()
}

/// When a cue with [timing] (`00:01:02.500 --> …`) starts.
pub fn start_of(timing: &str) -> Micros {
    let first = dart_trim(timing).split(js_space).next().unwrap_or("");
    let parts: Vec<&str> = first.split(':').collect();
    let n = parts.len();
    let seconds = dart_double(parts[n - 1]).unwrap_or(0.0);
    let minutes = if n > 1 {
        dart_int(parts[n - 2]).unwrap_or(0)
    } else {
        0
    };
    let hours = if n > 2 {
        dart_int(parts[n - 3]).unwrap_or(0)
    } else {
        0
    };
    // Dart's round() goes half away from zero and stops at the ends of int.
    let millis = (seconds * 1000.0).round() as i64;
    millis
        .wrapping_mul(MS)
        .wrapping_add(minutes.wrapping_mul(60_000_000))
        .wrapping_add(hours.wrapping_mul(3_600_000_000))
}

/// When a cue with [timing] ends.
pub fn end_of(timing: &str) -> Micros {
    let mut parts = timing.split("-->");
    let first = parts.next().unwrap_or("");
    match parts.next() {
        Some(second) => start_of(second),
        None => start_of(first),
    }
}

/// `HH:MM:SS.mmm`.
pub fn stamp(at: Micros) -> String {
    let pad = |n: i64, width: usize| format!("{n:0>width$}");
    let hours = at / 3_600_000_000;
    let minutes = (at / 60_000_000).rem_euclid(60);
    let seconds = (at / 1_000_000).rem_euclid(60);
    let millis = (at / 1000).rem_euclid(1000);
    // Dart pads the sign along with the digits: -1 stays "-1".
    let hours = if hours < 0 {
        format!("{hours:>2}").replace(' ', "0")
    } else {
        pad(hours, 2)
    };
    format!(
        "{hours}:{}:{}.{}",
        pad(minutes, 2),
        pad(seconds, 2),
        pad(millis, 3)
    )
}

/// A cue's times, read once.
struct Timed {
    start: Micros,
    end: Micros,
}

fn times(cues: &[Cue]) -> Vec<Timed> {
    cues.iter()
        .map(|c| Timed {
            start: start_of(&c.timing),
            end: end_of(&c.timing),
        })
        .collect()
}

/// Where the sentences of [cues] start and end, as (first cue, cue after
/// the last): a cue runs on into the next while it has no sentence end, the
/// next follows within [GAP], and the sentence stays within [max_width] and
/// [max_length] on screen. One pass: the width adds up as cues join, and a
/// sentence end is looked for in the last cue only.
fn sentence_spans(
    cues: &[Cue],
    times: &[Timed],
    max_length: Micros,
    max_width: usize,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cues.len() {
        let start = times[i].start;
        let mut end = times[i].end;
        let mut last = cues[i].text.as_str();
        let mut wide = width(last);
        let mut j = i + 1;
        while j < cues.len() && !sentence_end(last) {
            let next = &cues[j];
            let joined = wide + width(&next.text) + usize::from(spaced(last, &next.text));
            let next_end = times[j].end;
            if times[j].start.wrapping_sub(end) > GAP
                || next_end.wrapping_sub(start) > max_length
                || joined > max_width
            {
                break;
            }
            wide = joined;
            end = next_end;
            if !next.text.is_empty() {
                last = &next.text;
            }
            j += 1;
        }
        out.push((i, j));
        i = j;
    }
    out
}

/// The text of [cues] from [from] up to [to] as one line.
fn text_of(cues: &[Cue], from: usize, to: usize) -> String {
    cues[from + 1..to]
        .iter()
        .fold(cues[from].text.clone(), |a, c| join(&a, &c.text))
}

/// [cues] joined into sentences, each spanning from its first cue's start
/// to its last cue's end; a sentence of one cue keeps that cue's timing.
pub fn sentences(cues: &[Cue], max_length: Micros, max_width: usize) -> Vec<Cue> {
    let times = times(cues);
    sentence_spans(cues, &times, max_length, max_width)
        .into_iter()
        .map(|(i, j)| {
            if j == i + 1 {
                cues[i].clone()
            } else {
                Cue {
                    timing: format!("{} --> {}", stamp(times[i].start), stamp(times[j - 1].end)),
                    text: text_of(cues, i, j),
                }
            }
        })
        .collect()
}

/// How long and how wide a sentence to translate may grow.
pub const SENTENCE_TIME: Micros = 30_000 * MS;
pub const SENTENCE_WIDTH: usize = 400;

/// A cue a sentence's translation shows in: its timing, and how wide the
/// original is there, for [split_like].
#[derive(Debug, PartialEq, Serialize)]
pub struct Piece {
    pub timing: String,
    pub weight: usize,
}

/// What to translate in a track's own cues (not automatic captions, which
/// caption_lines.rs plans): its sentences, and for each the cues it shows
/// in.
#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub cues: Vec<Cue>,
    pub pieces: Vec<Vec<Piece>>,
}

pub fn plan(vtt: &str) -> Plan {
    let fragments = cues(vtt);
    let times = times(&fragments);
    let spans = sentence_spans(&fragments, &times, SENTENCE_TIME, SENTENCE_WIDTH);
    let cues = spans
        .iter()
        .map(|&(i, j)| Cue {
            timing: format!("{} --> {}", stamp(times[i].start), stamp(times[j - 1].end)),
            text: text_of(&fragments, i, j),
        })
        .collect();
    let pieces = spans
        .iter()
        .map(|&(i, j)| {
            fragments[i..j]
                .iter()
                .map(|f| Piece {
                    timing: f.timing.clone(),
                    weight: width(&f.text),
                })
                .collect()
        })
        .collect();
    Plan { cues, pieces }
}

/// How good a place to cut between [prev] and [next] is: 4 after a stop or
/// a comma, 3 at a space, 2 between two letters of a script written
/// without spaces where a word likely ends ([word_edge]), 1 between two
/// other such letters (inside a word, as likely as not), 0 nowhere.
fn quality(prev: char, next: char) -> u8 {
    if cjk_stop(prev) && !dart_space(next) {
        return 4;
    }
    if dart_space(next) {
        if dart_space(prev) {
            return 0;
        }
        let mut one = [0u8; 4];
        let prev = prev.encode_utf8(&mut one);
        return if clause_tail(prev) || sentence_end(prev) {
            4
        } else {
            3
        };
    }
    if joins_unspaced(prev, next) {
        return if word_edge(prev, next) { 2 } else { 1 };
    }
    0
}

/// Chinese characters that end a word: particles after one.
const ENDS_WORD: &str = "的了着吗呢吧啊呀们地得";
/// Chinese characters that start a word: conjunctions and prepositions.
const STARTS_WORD: &str = "和与或但而就也都还又再被把在从向对给让并却才";

fn hiragana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x309f)
}

fn katakana(c: char) -> bool {
    matches!(c as u32, 0x30a0..=0x30ff | 0x31f0..=0x31ff)
}

fn han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff)
}

/// Whether a word likely ends between [prev] and [next], two letters of a
/// script written without spaces: after a Chinese particle or before a
/// conjunction or preposition, or where Japanese kana turn to kanji or to
/// the other kana.
fn word_edge(prev: char, next: char) -> bool {
    ENDS_WORD.contains(prev)
        || STARTS_WORD.contains(next)
        || hiragana(prev) && (han(next) || katakana(next))
        || katakana(prev) && (han(next) || hiragana(next))
}

/// How far from where a piece should end [split_like] looks, in shares. A
/// place is kept only within half a share and costs at most its distance
/// plus 0.75 of a share, so one further off than 1.25 shares never beats
/// it and, chosen for want of one, is dropped anyway: the answer is the
/// same as looking everywhere, and each piece looks at about 2.5 shares of
/// characters (widths are at least 1), n + m in all.
const REACH: f64 = 1.25;

/// What a place of each [quality] costs on top of its distance, in shares:
/// a cut inside a word only where no better place is near.
fn penalty(quality: u8) -> f64 {
    match quality {
        4 => 0.0,
        3 => 0.15,
        2 => 0.3,
        _ => 0.75,
    }
}

/// [text] cut into as many pieces as [weights], each about as wide as its
/// share: after punctuation, else at a space, else where a word likely
/// ends, else between two letters of a script written without spaces, so
/// each piece shows with the words it says. Where there is no place at
/// all near where a piece should end, that piece is left empty and its
/// words show with the next one's. Just [text] when there is nowhere to
/// cut at all.
///
/// O(n + m log n) for n characters and m [weights]: each piece looks only
/// at places within [REACH] shares of where it should end.
pub fn split_like(text: &str, weights: &[i64]) -> Vec<String> {
    let text = dart_trim(text);
    let total: i64 = weights.iter().fold(0i64, |a, &b| a.wrapping_add(b));
    if weights.len() < 2 || total <= 0 {
        return vec![text.to_owned()];
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    // Width of the text before each character.
    let mut before = Vec::with_capacity(chars.len() + 1);
    before.push(0i64);
    for &(_, c) in &chars {
        before.push(before[before.len() - 1] + char_width(c) as i64);
    }
    let full = before[chars.len()];
    let share = full as f64 / weights.len() as f64;
    // Where each piece ends; None joins it to the next.
    let mut cuts: Vec<Option<usize>> = Vec::with_capacity(weights.len());
    let mut last = 0;
    let mut used = 0i64;
    for &weight in &weights[..weights.len() - 1] {
        used = used.wrapping_add(weight);
        let target = full.wrapping_mul(used) as f64 / total as f64;
        let mut best = None;
        let mut best_cost = f64::INFINITY;
        let reach = REACH * share;
        let start = before.partition_point(|&w| (w as f64) < target - reach);
        for k in start.max(last + 1)..chars.len() {
            let distance = (before[k] as f64 - target).abs();
            // Widths only grow from here: no later place can cost less.
            if before[k] as f64 > target && (distance > best_cost || distance > reach) {
                break;
            }
            let q = quality(chars[k - 1].1, chars[k].1);
            if q == 0 {
                continue;
            }
            let cost = distance + penalty(q) * share;
            if cost < best_cost {
                best_cost = cost;
                best = Some(k);
            }
        }
        // A place further off than half a piece would show words long
        // before or after they are said.
        let best = best.filter(|&k| (before[k] as f64 - target).abs() <= share / 2.0);
        if let Some(k) = best {
            last = k;
        }
        cuts.push(best);
    }
    if cuts.iter().all(Option::is_none) {
        return vec![text.to_owned()];
    }
    let mut parts = Vec::with_capacity(weights.len());
    let mut from = 0;
    for cut in cuts.into_iter().chain([Some(chars.len())]) {
        let Some(k) = cut else {
            parts.push(String::new());
            continue;
        };
        let (a, b) = (chars[from].0, chars.get(k).map_or(text.len(), |c| c.0));
        let part = dart_trim(&text[a..b]);
        if part.is_empty() {
            return vec![text.to_owned()];
        }
        parts.push(part.to_owned());
        from = k;
    }
    parts
}

/// The [plan] of the track [vtt]: `{"cues": [[timing, text]…], "pieces":
/// [[[timing, weight]…]…]}`, with no cues when the track has none.
///
/// # Safety
/// [vtt] must point to [len] bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_vtt_plan(vtt: *const u8, len: usize) -> *mut c_char {
    // SAFETY: `vtt` points to `len` readable bytes, per this function's `# Safety`.
    let plan = plan(unsafe { outside(vtt, len) });
    let cues: Vec<(&str, &str)> = plan
        .cues
        .iter()
        .map(|c| (c.timing.as_str(), c.text.as_str()))
        .collect();
    let pieces: Vec<Vec<(&str, usize)>> = plan
        .pieces
        .iter()
        .map(|p| p.iter().map(|p| (p.timing.as_str(), p.weight)).collect())
        .collect();
    give_json(&serde_json::json!({"cues": cues, "pieces": pieces}))
}

/// [cues] of [vtt], or, with `"sentences": true`, the [sentences] they
/// make (`"time"` ms long and `"width"` wide at most), as [[timing, text]…];
/// null when [json] does not parse.
///
/// # Safety
/// [json] must point to [len] bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_vtt_cues(json: *const u8, len: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        #[serde(default)]
        vtt: String,
        #[serde(default)]
        sentences: bool,
        #[serde(default = "seven")]
        time: i64,
        #[serde(default = "ninety")]
        width: usize,
    }
    fn seven() -> i64 {
        7000
    }
    fn ninety() -> usize {
        90
    }
    // SAFETY: `json` points to `len` readable bytes, per this function's `# Safety`.
    let Ok(ask) = serde_json::from_str::<Ask>(unsafe { outside(json, len) }) else {
        return std::ptr::null_mut();
    };
    let mut cues = cues(&ask.vtt);
    if ask.sentences {
        cues = sentences(&cues, ask.time.saturating_mul(MS), ask.width);
    }
    let out: Vec<(&str, &str)> = cues
        .iter()
        .map(|c| (c.timing.as_str(), c.text.as_str()))
        .collect();
    give_json(&out)
}

/// [split_like] for each `[text, [weight…]]` of the JSON list [json]: the
/// pieces of each; null when it does not parse.
///
/// # Safety
/// [json] must point to [len] bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_vtt_split(json: *const u8, len: usize) -> *mut c_char {
    // SAFETY: `json` points to `len` readable bytes, per this function's `# Safety`.
    match serde_json::from_str::<Vec<(String, Vec<i64>)>>(unsafe { outside(json, len) }) {
        Ok(asks) => {
            let out: Vec<Vec<String>> = asks.iter().map(|(t, w)| split_like(t, w)).collect();
            give_json(&out)
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_dart_did() {
        assert_eq!(start_of("00:01:02.500 --> 00:01:04.000"), 62_500_000);
        assert_eq!(
            end_of("00:01:02.500 --> 00:01:04.000 align:start"),
            64_000_000
        );
        assert_eq!(start_of("02.250"), 2_250_000);
        assert_eq!(start_of("1:00:00.000"), 3_600_000_000);
        assert_eq!(start_of("0x1:00.5"), 60_500_000);
        assert_eq!(start_of("junk"), 0);
        assert_eq!(stamp(3_723_004_000), "01:02:03.004");
        assert_eq!(stamp(-1_500_000), "00:00:59.500");
    }

    #[test]
    fn cues_keep_their_settings_and_lose_repeated_lines() {
        let vtt = "WEBVTT\n\n00:00:00.000 --> 00:00:01.000 line:10%\n<c>one</c>\n\n00:00:01.000 --> 00:00:02.000\none\ntwo &amp; three\n\n\n\n00:00:02.000 --> 00:00:03.000\ntwo &amp; three\n";
        let cues = cues(vtt);
        assert_eq!(cues[0].timing, "00:00:00.000 --> 00:00:01.000 line:10%");
        assert_eq!(
            cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
            ["one", "two & three"]
        );
    }

    #[test]
    fn sentences_join_until_a_stop() {
        let vtt = "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nhello\n\n00:00:01.000 --> 00:00:02.000\nworld.\n\n00:00:02.000 --> 00:00:03.000\n你好\n\n00:00:03.000 --> 00:00:04.000\n世界。\n";
        let out = sentences(&cues(vtt), 7000 * MS, 90);
        assert_eq!(out[0].text, "hello world.");
        assert_eq!(out[0].timing, "00:00:00.000 --> 00:00:02.000");
        assert_eq!(out[1].text, "你好世界。");
        let plan = plan(vtt);
        assert_eq!(
            plan.pieces[0].iter().map(|p| p.weight).collect::<Vec<_>>(),
            [5, 6]
        );
    }

    #[test]
    fn translations_cut_where_the_cues_do() {
        assert_eq!(
            split_like("one two, three four", &[8, 10]),
            ["one two,", "three four"]
        );
        assert_eq!(
            split_like("我们今天，去公园散步", &[5, 5]),
            ["我们今天，", "去公园散步"]
        );
        assert_eq!(split_like("abcd", &[1, 1]), ["abcd"]);
        // Where a word likely ends rather than inside one.
        assert_eq!(
            split_like("能够提起公诉的执法部门。", &[24, 10]),
            ["能够提起公诉的", "执法部门。"]
        );
        assert_eq!(
            split_like(
                "我的意思是那种可以逮捕人而不用担心，遭到训斥",
                &[10, 10, 10]
            ),
            ["我的意思是那种", "可以逮捕人而不用担心，", "遭到训斥"]
        );
        assert_eq!(
            split_like(
                "昨日の夜、東京でとても大きな地震がありましたが被害はありませんでした",
                &[20, 20, 20]
            ),
            [
                "昨日の夜、東京でとても",
                "大きな地震がありましたが",
                "被害はありませんでした"
            ]
        );
        // A long sentence with no punctuation still shows piece by piece
        // with its lines, never whole from its first line on.
        assert_eq!(
            split_like(
                "我的意思是那种可以逮捕人而不用担心遭到训斥的执法部门",
                &[30, 30, 30]
            ),
            [
                "我的意思是那种可以逮捕人",
                "而不用担心",
                "遭到训斥的执法部门"
            ]
        );
        // Inside a word only where nothing better is near.
        assert_eq!(
            split_like("新冠疫情期间反亚裔仇恨犯罪", &[1, 1]),
            ["新冠疫情期间", "反亚裔仇恨犯罪"]
        );
        assert_eq!(
            split_like("一二三四五六七八", &[1, 1]),
            ["一二三四", "五六七八"]
        );
    }

    /// [split_like]'s choice of places, looking at every place.
    fn cuts_everywhere(text: &str, weights: &[i64]) -> Vec<Option<usize>> {
        let text = dart_trim(text);
        let total: i64 = weights.iter().sum();
        let chars: Vec<char> = text.chars().collect();
        let mut before = vec![0i64];
        for &c in &chars {
            before.push(before[before.len() - 1] + char_width(c) as i64);
        }
        let full = before[chars.len()];
        let share = full as f64 / weights.len() as f64;
        let (mut cuts, mut last, mut used) = (Vec::new(), 0, 0i64);
        for &weight in &weights[..weights.len() - 1] {
            used += weight;
            let target = (full * used) as f64 / total as f64;
            let (mut best, mut best_cost) = (None, f64::INFINITY);
            for k in last + 1..chars.len() {
                let q = quality(chars[k - 1], chars[k]);
                if q == 0 {
                    continue;
                }
                let cost = (before[k] as f64 - target).abs() + penalty(q) * share;
                if cost < best_cost {
                    best_cost = cost;
                    best = Some(k);
                }
            }
            let best = best.filter(|&k| (before[k] as f64 - target).abs() <= share / 2.0);
            if let Some(k) = best {
                last = k;
            }
            cuts.push(best);
        }
        cuts
    }

    /// The pieces [cuts] make of [text], as [split_like] gives them.
    fn pieces_at(text: &str, cuts: &[Option<usize>]) -> Vec<String> {
        let text = dart_trim(text);
        if cuts.iter().all(Option::is_none) {
            return vec![text.to_owned()];
        }
        let chars: Vec<char> = text.chars().collect();
        let (mut parts, mut from) = (Vec::new(), 0);
        for cut in cuts.iter().copied().chain([Some(chars.len())]) {
            let Some(k) = cut else {
                parts.push(String::new());
                continue;
            };
            let part: String = chars[from..k].iter().collect();
            let part = dart_trim(&part).to_owned();
            if part.is_empty() {
                return vec![text.to_owned()];
            }
            parts.push(part);
            from = k;
        }
        parts
    }

    #[test]
    fn split_like_looks_near_each_end_only_and_cuts_the_same() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let alphabet = [
            'a', 'b', ' ', ',', '.', '我', '们', '，', '。', '!', 'の', 'カ', '的', '和',
        ];
        for _ in 0..3000 {
            let len = 1 + next(80) as usize;
            let text: String = (0..len)
                .map(|_| alphabet[next(alphabet.len() as u64) as usize])
                .collect();
            // Some weights zero or below, as timings can make them.
            let weights: Vec<i64> = (0..2 + next(8))
                .map(|_| next(30) as i64 - if next(10) == 0 { 10 } else { 0 })
                .collect();
            if weights.iter().sum::<i64>() <= 0 {
                continue;
            }
            assert_eq!(
                split_like(&text, &weights),
                pieces_at(&text, &cuts_everywhere(&text, &weights)),
                "{text:?} {weights:?}"
            );
        }
    }

    #[test]
    fn split_like_stays_linear_on_text_with_nowhere_to_cut() {
        // 100 000 letters in 5 000 pieces: looking everywhere took seconds.
        let weights = vec![1i64; 5000];
        for text in ["我".repeat(100_000), format!("{} 尾", "字".repeat(100_000))] {
            let started = std::time::Instant::now();
            let _ = split_like(&text, &weights);
            assert!(started.elapsed() < std::time::Duration::from_millis(500));
        }
    }

    #[test]
    fn roll_up_lines_stay_while_they_scroll() {
        let vtt = "WEBVTT\n\n00:01:27.119 --> 00:01:29.421 align:start position:0% line:76%\nPUMMELED BY BLACK TEENS, IT\nSI<00:01:27.153><c>CK</c>ENED ME TO\n\n00:01:29.421 --> 00:01:29.555 align:start position:0% line:76%\nSICKENED ME TO\n \n\n00:01:29.555 --> 00:01:30.823 align:start position:0% line:76%\nSICKENED ME TO\nDISCUSS SOMETHING\n";
        let cues = cues(vtt);
        assert_eq!(
            cues.iter().map(|c| c.timing.as_str()).collect::<Vec<_>>(),
            [
                "00:01:27.119 --> 00:01:29.555",
                "00:01:29.555 --> 00:01:30.823 align:start position:0% line:76%"
            ]
        );
        assert_eq!(cues[1].text, "DISCUSS SOMETHING");
    }

    #[test]
    fn no_cues_no_plan() {
        assert!(plan("not a track").cues.is_empty());
    }
}
