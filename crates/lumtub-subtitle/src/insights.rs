//! Text and numbers Lumtub works out from what it already has: a video's
//! subtitles as a transcript for AI summaries, speech recognition results as subtitles, and
//! watch statistics from the watch time kept on this computer.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::c_char;

use crate::subtitles::{Cue, cues};
use lumtub_ffi::{give, text};

/// `m:ss`, or `h:mm:ss` from an hour on.
fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn ends_sentence(line: &str) -> bool {
    line.trim_end()
        .ends_with(['.', '!', '?', '。', '！', '？', '…'])
}

fn wide(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

/// [cues] as paragraphs, each starting with its time: lines are joined
/// until a pause, a sentence end after a while, or half a minute.
pub fn paragraphs(cues: &[Cue]) -> Vec<String> {
    timed_paragraphs(cues)
        .into_iter()
        .map(|(start, text)| format!("[{}] {}", clock(start), text))
        .collect()
}

/// [paragraphs] as their start times and texts.
fn timed_paragraphs(cues: &[Cue]) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut started = 0;
    let mut last_end = 0;
    for cue in cues {
        let line = cue.text.trim();
        if line.is_empty() {
            continue;
        }
        let pause = cue.start.saturating_sub(last_end) > 2000;
        let long = cue.start.saturating_sub(started) >= 30_000;
        let sentence = ends_sentence(&current) && cue.start.saturating_sub(started) >= 12_000;
        if !current.is_empty() && (pause || long || sentence) {
            out.push((started, std::mem::take(&mut current)));
        }
        if current.is_empty() {
            started = cue.start;
        } else if !(current.chars().last().is_some_and(wide)
            || line.chars().next().is_some_and(wide))
        {
            current.push(' ');
        }
        current.push_str(line);
        last_end = cue.end;
    }
    if !current.is_empty() {
        out.push((started, current));
    }
    out
}

/// [paragraphs] cut into pieces of at most [budget] characters, each sent
/// to the AI in one request. Past [most] pieces the rest is left out.
pub fn transcript(source: &str, budget: usize, most: usize) -> Value {
    let parsed = cues(source);
    let lines = paragraphs(&parsed);
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut size = 0;
    let mut cut = false;
    for line in &lines {
        let length = line.chars().count();
        if size > 0 && size + length + 1 > budget {
            chunks.push(std::mem::take(&mut current));
            size = 0;
            if chunks.len() == most {
                cut = true;
                break;
            }
        }
        if size > 0 {
            current.push('\n');
        }
        current.push_str(line);
        size += length + 1;
    }
    if !current.is_empty() && chunks.len() < most {
        chunks.push(current);
    }
    let end = parsed.iter().map(|c| c.end).max().unwrap_or(0);
    json!({"chunks": chunks, "paragraphs": lines.len(), "cut": cut, "end": end})
}

/// Milliseconds of `h:mm:ss`, `m:ss` or a number of seconds.
fn parse_clock(value: &Value) -> Option<u64> {
    if let Some(seconds) = value.as_f64() {
        return (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1000.0) as u64);
    }
    let text = value.as_str()?.trim().trim_matches(['[', ']']);
    let mut total: u64 = 0;
    let parts: Vec<&str> = text.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    for part in &parts {
        let n: u64 = part.trim().parse().ok()?;
        total = total.checked_mul(60)?.checked_add(n)?;
    }
    total.checked_mul(1000)
}

/// Letters and digits only, lower case: what is compared when a quote is
/// looked for in the subtitles.
fn plain(text: &str) -> Vec<char> {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// When [quote] is said in [cues]: the start of the cue its first words
/// are in. Its opening is looked for first; a quote tidied of a filler
/// word or a false start near its beginning is still found by a later
/// stretch of it, at the cue that stretch starts in: counting back could
/// land in the line before, as the words tidied away were never said.
fn find_quote(cues: &[Cue], quote: &str) -> Option<u64> {
    let wanted = plain(quote);
    if wanted.len() < 4 {
        return None;
    }
    let mut all: Vec<char> = Vec::new();
    let mut owner: Vec<usize> = Vec::new();
    for (i, cue) in cues.iter().enumerate() {
        for c in plain(&cue.text) {
            all.push(c);
            owner.push(i);
        }
    }
    // The opening, as long as it is up to 24 letters; then three shorter
    // stretches further on, the last at the very end.
    let opening = wanted.len().min(24);
    let mut tries = vec![(0, opening)];
    const LATER: usize = 12;
    if wanted.len() >= LATER + 4 {
        let last = wanted.len() - LATER;
        for offset in [wanted.len() / 3, wanted.len() * 2 / 3, last] {
            let offset = offset.min(last);
            if offset > 0 && !tries.contains(&(offset, LATER)) {
                tries.push((offset, LATER));
            }
        }
    }
    for (offset, width) in tries {
        let stretch = &wanted[offset..offset + width];
        if let Some(at) = all.windows(width).position(|w| w == stretch) {
            return Some(cues[owner[at]].start);
        }
    }
    None
}

fn short(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most {
        text
    } else {
        text.chars().take(most).collect::<String>() + "…"
    }
}

/// The AI overview a model wrote for the subtitles [source], with every time
/// checked against them, so a made-up time never seeks: a chapter starts
/// where the paragraph its time falls in starts, the first at 0:00, none
/// past the end; a quote starts where its words are said, or else where
/// its paragraph starts, and is marked `found` only in the first case.
/// Answers `{about, chapters: [{ms, end, title}], quotes: [{ms, text,
/// translation, found}]}`.
pub fn overview_check(source: &str, overview: &Value) -> Value {
    let parsed = cues(source);
    let starts: Vec<u64> = timed_paragraphs(&parsed).iter().map(|(s, _)| *s).collect();
    let end = parsed.iter().map(|c| c.end).max().unwrap_or(0);
    let snap = |ms: u64| -> Option<u64> {
        if starts.is_empty() || ms > end.saturating_add(5_000) {
            return None;
        }
        Some(
            starts
                .iter()
                .rev()
                .find(|&&s| s <= ms)
                .copied()
                .unwrap_or(starts[0]),
        )
    };
    let about = short(
        overview.get("about").and_then(Value::as_str).unwrap_or(""),
        2000,
    );
    let mut chapters: Vec<(u64, String, String)> = Vec::new();
    let mut chapter_times = HashSet::new();
    for chapter in overview
        .get("chapters")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let title = short(
            chapter.get("title").and_then(Value::as_str).unwrap_or(""),
            100,
        );
        let summary = short(
            chapter.get("summary").and_then(Value::as_str).unwrap_or(""),
            400,
        );
        let Some(ms) = chapter.get("time").and_then(parse_clock).and_then(snap) else {
            continue;
        };
        if title.is_empty() || !chapter_times.insert(ms) {
            continue;
        }
        chapters.push((ms, title, summary));
    }
    chapters.sort_by_key(|(ms, _, _)| *ms);
    chapters.truncate(30);
    if let Some(first) = chapters.first_mut() {
        first.0 = 0;
    }
    let mut quotes: Vec<Value> = Vec::new();
    for quote in overview
        .get("quotes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = short(quote.get("text").and_then(Value::as_str).unwrap_or(""), 400);
        if text.is_empty() || quotes.iter().any(|q| q["text"] == text.as_str()) {
            continue;
        }
        let translation = short(
            quote
                .get("translation")
                .and_then(Value::as_str)
                .unwrap_or(""),
            400,
        );
        let found = find_quote(&parsed, &text);
        let Some(ms) = found.or_else(|| quote.get("time").and_then(parse_clock).and_then(snap))
        else {
            continue;
        };
        quotes.push(
            json!({"ms": ms, "text": text, "translation": translation, "found": found.is_some()}),
        );
        if quotes.len() == 5 {
            break;
        }
    }
    quotes.sort_by_key(|q| q["ms"].as_u64().unwrap_or(0));
    json!({
        "about": about,
        "chapters": chapters
            .iter()
            .enumerate()
            .map(|(i, (ms, title, summary))| {
                let until = chapters.get(i + 1).map_or(end.max(*ms), |(next, _, _)| *next);
                json!({"ms": ms, "end": until, "title": title, "summary": summary})
            })
            .collect::<Vec<_>>(),
        "quotes": quotes,
    })
}

/// Days since 1970-01-01 of `YYYY-MM-DD`.
fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `YYYY-MM-DD` of a [day_number].
fn day_text(number: i64) -> String {
    let z = number + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Watch statistics of `{days: {day: {channel: seconds}}, names: {channel: name},
/// today, span}`: today, the last 7 and [span] days, all of it, the
/// seconds of each of the last [span] days and the channels watched most
/// in them.
pub fn watch_stats(input: &Value) -> Value {
    let (mut before, mut most) = (0u64, 0u64);
    let today = input
        .get("today")
        .and_then(Value::as_str)
        .and_then(day_number)
        .unwrap_or(0);
    let span = input
        .get("span")
        .and_then(Value::as_i64)
        .unwrap_or(30)
        .clamp(1, 366);
    let names = input.get("names").and_then(Value::as_object);
    let mut daily: HashMap<i64, u64> = HashMap::new();
    let mut channels: HashMap<&str, u64> = HashMap::new();
    let (mut week, mut month, mut total) = (0u64, 0u64, 0u64);
    for (day, watched) in input
        .get("days")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some(number) = day_number(day) else {
            continue;
        };
        let age = today - number;
        for (channel, seconds) in watched.as_object().into_iter().flatten() {
            let seconds = seconds.as_u64().unwrap_or(0);
            total += seconds;
            if (0..span).contains(&age) {
                month += seconds;
                *daily.entry(number).or_default() += seconds;
                *channels.entry(channel.as_str()).or_default() += seconds;
            }
            if (0..7).contains(&age) {
                week += seconds;
            } else if (7..14).contains(&age) {
                before += seconds;
            }
        }
    }
    for seconds in daily.values() {
        most = most.max(*seconds);
    }
    let days: Vec<Value> = (0..span)
        .rev()
        .map(|age| {
            json!([
                day_text(today - age),
                daily.get(&(today - age)).copied().unwrap_or(0)
            ])
        })
        .collect();
    let mut top: Vec<(&str, u64)> = channels.into_iter().filter(|(_, s)| *s > 0).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let top: Vec<Value> = top
        .into_iter()
        .take(10)
        .map(|(key, seconds)| {
            json!([
                key,
                names
                    .and_then(|n| n.get(key))
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                seconds
            ])
        })
        .collect();
    json!({
        "today": daily.get(&today).copied().unwrap_or(0),
        "week": week,
        "month": month,
        "total": total,
        "average": month / span as u64,
        "change": (before > 0).then(|| (week as f64 / before as f64 * 100.0).round() - 100.0),
        "scale": chart_scale(most),
        "days": days,
        "top": top,
    })
}

/// The top of a chart of days whose longest is [most] seconds: the next
/// length of time that is round, and whose half is too; 0 for none.
fn chart_scale(most: u64) -> u64 {
    const MINUTES: [u64; 13] = [10, 20, 30, 60, 90, 120, 180, 240, 360, 480, 720, 960, 1440];
    if most == 0 {
        return 0;
    }
    let tops = MINUTES.iter().map(|m| m * 60);
    tops.into_iter().find(|top| *top >= most).unwrap_or(most)
}

/// `HH:MM:SS.mmm`, as WebVTT writes times.
fn vtt_time(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// [text] in pieces of about [size] characters, broken after punctuation
/// or a space where one is near, so long recognized sentences fit on screen.
fn pieces(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= size + size / 3 {
        return vec![text.to_string()];
    }
    let count = chars.len().div_ceil(size);
    let target = chars.len().div_ceil(count);
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut end = (start + target).min(chars.len());
        if end < chars.len() {
            let low = start + target * 2 / 3;
            let high = (start + target * 4 / 3).min(chars.len() - 1);
            let good = |c: char| {
                matches!(
                    c,
                    '，' | '。' | '！' | '？' | '、' | '；' | ',' | '.' | '!' | '?' | ';'
                )
            };
            if let Some(at) = (low..=high).find(|&i| good(chars[i])) {
                end = at + 1;
            } else if let Some(at) = (low..=high).rev().find(|&i| chars[i] == ' ') {
                end = at;
            }
        }
        let piece: String = chars[start..end]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        if !piece.is_empty() {
            out.push(piece);
        }
        start = end;
    }
    out
}

/// WebVTT of what an OpenAI-compatible `/audio/transcriptions` answered
/// (`verbose_json`) for each part of a video's audio:
/// `{parts: [{offset: ms, segments: [{start, end, text, no_speech_prob}]}]}`,
/// [start] and [end] in seconds from the part's start. Silence Whisper
/// filled with made-up words is left out and long sentences are split.
pub fn speech_vtt(input: &Value) -> String {
    let mut cues: Vec<(u64, u64, String)> = Vec::new();
    for part in input
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let offset = part
            .get("offset")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(10_000_000_000);
        for segment in part
            .get("segments")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let text = segment
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let quiet = segment
                .get("no_speech_prob")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                > 0.8;
            if text.is_empty() || quiet {
                continue;
            }
            let second = |name: &str| {
                (segment
                    .get(name)
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1e7)
                    * 1000.0) as u64
            };
            let start = offset.saturating_add(second("start"));
            let end = offset
                .saturating_add(second("end"))
                .max(start.saturating_add(500));
            let size = if text.chars().any(wide) { 22 } else { 48 };
            let parts = pieces(&text, size);
            let total: usize = parts
                .iter()
                .map(|p| p.chars().count())
                .sum::<usize>()
                .max(1);
            let mut at = start;
            for (i, piece) in parts.iter().enumerate() {
                let next = if i + 1 == parts.len() {
                    end
                } else {
                    at.saturating_add(
                        (end - start).saturating_mul(piece.chars().count() as u64) / total as u64,
                    )
                };
                cues.push((at, next.max(at.saturating_add(300)), piece.clone()));
                at = next;
            }
        }
    }
    cues.sort_by_key(|c| c.0);
    let mut out = String::from("WEBVTT\n\n");
    for i in 0..cues.len() {
        let (start, mut end, ref text) = cues[i];
        if let Some(next) = cues.get(i + 1) {
            end = end.min(next.0.max(start.saturating_add(300)));
        }
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            vtt_time(start),
            vtt_time(end),
            text
        ));
    }
    out
}

/// [speech_vtt] for Dart.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_speech_vtt(json: *const u8, length: usize) -> *mut c_char {
    let input: Value =
        // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
        serde_json::from_str(unsafe { lumtub_ffi::outside(json, length) }).unwrap_or(Value::Null);
    give(speech_vtt(&input))
}

/// [transcript] for Dart, from `{source, budget, most}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_summary_transcript(json: *const u8, length: usize) -> *mut c_char {
    let input: Value =
        // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
        serde_json::from_str(unsafe { lumtub_ffi::outside(json, length) }).unwrap_or(Value::Null);
    let source = input.get("source").and_then(Value::as_str).unwrap_or("");
    let budget = input
        .get("budget")
        .and_then(Value::as_u64)
        .unwrap_or(12_000)
        .max(500) as usize;
    let most = input
        .get("most")
        .and_then(Value::as_u64)
        .unwrap_or(8)
        .max(1) as usize;
    give(transcript(source, budget, most).to_string())
}

/// [overview_check] for Dart, from `{source, overview}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_overview_check(json: *const u8, length: usize) -> *mut c_char {
    let input: Value =
        // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
        serde_json::from_str(unsafe { lumtub_ffi::outside(json, length) }).unwrap_or(Value::Null);
    let source = input.get("source").and_then(Value::as_str).unwrap_or("");
    give(overview_check(source, input.get("overview").unwrap_or(&Value::Null)).to_string())
}

/// [watch_stats] for Dart.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_watch_stats(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let input: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or(Value::Null);
    give(watch_stats(&input).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: u64, end: u64, text: &str) -> Cue {
        Cue {
            start,
            end,
            text: text.into(),
            words: Vec::new(),
        }
    }

    #[test]
    fn joins_lines_into_timed_paragraphs() {
        let lines = paragraphs(&[
            cue(0, 2000, "hello there"),
            cue(2000, 4000, "this is a test."),
            cue(9000, 11_000, "after a pause"),
            cue(11_000, 12_000, "你好"),
            cue(12_000, 13_000, "世界"),
            cue(3_700_000, 3_701_000, "an hour in"),
        ]);
        assert_eq!(
            lines,
            vec![
                "[0:00] hello there this is a test.",
                "[0:09] after a pause你好世界",
                "[1:01:40] an hour in"
            ]
        );
    }

    #[test]
    fn checks_the_times_of_an_overview() {
        let source = "WEBVTT\n\n00:00.000 --> 00:04.000\nWelcome to the show.\n\n\
            00:20.000 --> 00:24.000\nThe first thing to know is that\n\n\
            00:24.000 --> 00:28.000\nbatteries hate the cold.\n\n\
            01:10.000 --> 01:14.000\nIn the end it is all about heat.\n";
        let overview = json!({
            "about": "  A talk   about batteries. ",
            "chapters": [
                {"time": "0:22", "title": "Cold", "summary": "  Why   batteries fade in winter. "},
                {"time": "0:03", "title": "Start"},
                {"time": "1:12", "title": "Heat"},
                {"time": "9:00", "title": "Made up"},
                {"time": "1:11", "title": "Same paragraph"},
                {"time": "nonsense", "title": "Bad"},
            ],
            "quotes": [
                {"time": "0:00", "text": "Batteries hate the cold.", "translation": "电池怕冷。"},
                {"time": "0:00", "text": "So, um, in the end it is all about heat.", "translation": ""},
                {"time": "1:10", "text": "Something nobody said at all"},
                {"time": "30:00", "text": "Nobody said this either"},
            ],
        });
        let checked = overview_check(source, &overview);
        assert_eq!(checked["about"], "A talk about batteries.");
        assert_eq!(
            checked["chapters"],
            json!([
                {"ms": 0, "end": 20_000, "title": "Start", "summary": ""},
                {"ms": 20_000, "end": 70_000, "title": "Cold", "summary": "Why batteries fade in winter."},
                {"ms": 70_000, "end": 74_000, "title": "Heat", "summary": ""}
            ])
        );
        assert_eq!(
            checked["quotes"],
            json!([
                {"ms": 24_000, "text": "Batteries hate the cold.", "translation": "电池怕冷。", "found": true},
                {"ms": 70_000, "text": "So, um, in the end it is all about heat.", "translation": "", "found": true},
                {"ms": 70_000, "text": "Something nobody said at all", "translation": "", "found": false},
            ])
        );
        assert_eq!(parse_clock(&json!("1:02:03")), Some(3_723_000));
        assert_eq!(parse_clock(&json!(12.5)), Some(12_500));
        assert_eq!(transcript(source, 12_000, 8)["end"], 74_000);
    }

    #[test]
    fn cuts_the_transcript_into_pieces() {
        let source: String = (0..40)
            .map(|i| {
                format!(
                    "{:02}:{:02}.000 --> {:02}:{:02}.500\nline number {i}.\n\n",
                    i * 5 / 60,
                    i * 5 % 60,
                    i * 5 / 60,
                    i * 5 % 60 + 4
                )
            })
            .collect();
        let source = format!("WEBVTT\n\n{source}");
        let answer = transcript(&source, 60, 3);
        let chunks = answer["chunks"].as_array().unwrap();
        assert_eq!(chunks.len(), 3);
        assert!(
            chunks[0]
                .as_str()
                .unwrap()
                .starts_with("[0:00] line number 0.")
        );
        assert_eq!(answer["cut"], true);
        let whole = transcript(&source, 100_000, 3);
        assert_eq!(whole["chunks"].as_array().unwrap().len(), 1);
        assert_eq!(whole["cut"], false);
    }

    #[test]
    fn turns_recognized_speech_into_subtitles() {
        let vtt = speech_vtt(&json!({"parts": [
            {"offset": 0, "segments": [
                {"start": 0.0, "end": 2.5, "text": " Hello there. "},
                {"start": 3.0, "end": 4.0, "text": "Thanks for watching!", "no_speech_prob": 0.95},
            ]},
            {"offset": 600_000, "segments": [
                {"start": 1.0, "end": 9.0, "text": "这是一段很长的识别结果，里面有好几个分句，应该被拆成两条字幕显示，不然一行放不下。"},
            ]},
        ]}));
        assert!(vtt.starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:02.500\nHello there.\n\n"));
        assert!(!vtt.contains("Thanks for watching"));
        assert!(vtt.contains("00:10:01.000 --> "));
        let cues = cues(&vtt);
        assert_eq!(cues.len(), 3);
        assert!(cues[1].text.ends_with('，'));
        assert_eq!(cues[2].end, 609_000);
        assert_eq!(cues[1].end, cues[2].start);
    }

    #[test]
    fn counts_days_both_ways() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_text(day_number("2024-02-29").unwrap()), "2024-02-29");
        assert_eq!(
            day_text(day_number("2026-10-27").unwrap() + 5),
            "2026-11-01"
        );
        assert_eq!(day_number("2026-13-01"), None);
    }

    #[test]
    fn adds_up_watch_time() {
        let stats = watch_stats(&json!({
            "today": "2026-10-27",
            "span": 30,
            "names": {"UC1": "One", "UC2": "Two"},
            "days": {
                "2026-10-27": {"UC1": 600, "UC2": 60},
                "2026-10-21": {"UC2": 1200},
                "2026-10-01": {"UC1": 100},
                "2025-01-01": {"UC1": 5000},
            },
        }));
        assert_eq!(stats["today"], 660);
        assert_eq!(stats["week"], 1860);
        assert_eq!(stats["month"], 1960);
        assert_eq!(stats["total"], 6960);
        assert_eq!(stats["days"].as_array().unwrap().len(), 30);
        assert_eq!(stats["days"][29], json!(["2026-10-27", 660]));
        assert_eq!(stats["top"][0], json!(["UC2", "Two", 1260]));
        assert_eq!(stats["top"][1], json!(["UC1", "One", 700]));
        // Nothing the week before: no change to tell.
        assert_eq!(stats["change"], Value::Null);
        // The longest day took just 20 minutes.
        assert_eq!(stats["scale"], 1200);
    }

    #[test]
    fn a_week_is_told_against_the_one_before_it() {
        let stats = watch_stats(&json!({
            "today": "2026-10-27",
            "days": {
                "2026-10-27": {"UC1": 900},
                "2026-10-20": {"UC1": 1200},
                "2026-10-13": {"UC1": 9000},
            },
        }));
        assert_eq!(stats["change"], -25.0);
        assert_eq!(stats["scale"], 3 * 3600);
    }

    #[test]
    fn a_chart_ends_at_a_round_length_of_time() {
        assert_eq!(chart_scale(0), 0);
        assert_eq!(chart_scale(1), 600);
        assert_eq!(chart_scale(601), 1200);
        assert_eq!(chart_scale(7_200), 7_200);
        assert_eq!(chart_scale(7_201), 10_800);
        assert_eq!(chart_scale(86_400), 86_400);
        // Two players at once can pass a day's length.
        assert_eq!(chart_scale(90_000), 90_000);
    }
}
