//! A track's own captions moved to when their words are spoken. Captions a
//! channel uploads can run seconds ahead of or behind the speech: TV
//! captions typed live trail the speaker, others were timed to another
//! cut of the video. YouTube's automatic captions time every word to the
//! sound, so where both say the same words, the difference is how far the
//! uploaded track is off. Every step is one pass over the text, plus a
//! sort of the matches.

use std::collections::HashMap;
use std::ffi::c_char;

use crate::subtitles::{cues, time};
use crate::taste::{give, outside};

/// How far apart in time a caption and the speech it matches may be.
const WINDOW: i64 = 30_000;
/// Fewer matches than this say nothing.
const FEWEST: usize = 6;
/// How close to the middle a match must be to agree with it.
const AGREE: i64 = 1_500;
/// Smaller differences are within how captions are usually timed.
const SMALLEST: i64 = 700;

/// The words of [text] as they are compared: lower case, letters and
/// digits only.
fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// [line] without its `<…>` tags.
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

/// The words automatic captions [vtt] say, each with when it starts, in
/// milliseconds. Each cue's last line is the one it adds, word by word
/// after `<00:00:01.000>` marks; a cue repeating the line before adds
/// nothing.
pub fn spoken(vtt: &str) -> Vec<(i64, String)> {
    let vtt = vtt.replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut previous: Vec<String> = Vec::new();
    for block in vtt.split("\n\n") {
        let mut lines = block.lines();
        let Some(start) = lines
            .by_ref()
            .find_map(|l| l.split_once("-->").and_then(|(s, _)| time(s)))
        else {
            continue;
        };
        let Some(last) = lines.rfind(|l| !l.trim().is_empty()) else {
            continue;
        };
        let said = words(&untagged(last));
        if said == previous {
            continue;
        }
        previous = said;
        let mut at = i64::try_from(start).unwrap_or(i64::MAX);
        let mut rest = last;
        while !rest.is_empty() {
            let (piece, next) = match rest.find('<') {
                Some(open) => (&rest[..open], &rest[open..]),
                None => (rest, ""),
            };
            out.extend(words(piece).into_iter().map(|w| (at, w)));
            let Some(close) = next.find('>') else {
                break;
            };
            if let Some(mark) = time(&next[1..close]) {
                at = i64::try_from(mark).unwrap_or(i64::MAX);
            }
            rest = &next[close + 1..];
        }
    }
    out
}

/// How many milliseconds the cues of [track] must move to start when the
/// automatic captions [speech] hear their words: 0 when they already do,
/// or when too few say the same thing to tell.
///
/// Each cue with three words in a row near its start that the speech says
/// once within [WINDOW] of it gives one difference; the middle one is the answer when
/// most of them agree with it.
pub fn offset(track: &str, speech: &str) -> i64 {
    let spoken = spoken(speech);
    let mut threes: HashMap<(&str, &str, &str), Vec<i64>> = HashMap::new();
    for w in spoken.windows(3) {
        threes
            .entry((&w[0].1, &w[1].1, &w[2].1))
            .or_default()
            .push(w[0].0);
    }
    let mut differences = Vec::new();
    for cue in cues(track) {
        let words = words(&cue.text);
        let start = i64::try_from(cue.start).unwrap_or(i64::MAX);
        let length = i64::try_from(cue.end.saturating_sub(cue.start)).unwrap_or(0);
        let count = i64::try_from(words.len()).unwrap_or(i64::MAX).max(1);
        // Three words in a row from the first, second or third on, so a
        // word the speech misheard leaves others to go by; a later word is
        // said its share of the cue after the start.
        for (n, three) in words.windows(3).take(3).enumerate() {
            let Some(times) =
                threes.get(&(three[0].as_str(), three[1].as_str(), three[2].as_str()))
            else {
                continue;
            };
            let said = start.saturating_add(length.saturating_mul(n as i64) / count);
            let mut near = times
                .iter()
                .filter(|&&t| t.saturating_sub(said).abs() <= WINDOW);
            if let (Some(&t), None) = (near.next(), near.next()) {
                differences.push(t.saturating_sub(said));
                break;
            }
        }
    }
    if differences.len() < FEWEST {
        return 0;
    }
    differences.sort_unstable();
    let middle = differences[differences.len() / 2];
    let agreeing: Vec<i64> = differences
        .into_iter()
        .filter(|d| d.saturating_sub(middle).abs() <= AGREE)
        .collect();
    let all = agreeing.len();
    if all < FEWEST {
        return 0;
    }
    let answer = agreeing[all / 2];
    if answer.abs() < SMALLEST { 0 } else { answer }
}

/// `HH:MM:SS.mmm` of [ms], 0 for times before the start.
fn stamp(ms: i64) -> String {
    let ms = ms.max(0);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// [vtt] with every time in it, of cues and of words, [by] milliseconds
/// later (earlier when negative), none before the start.
pub fn shifted(vtt: &str, by: i64) -> String {
    let moved =
        |s: &str| time(s).map(|t| stamp(i64::try_from(t).unwrap_or(i64::MAX).saturating_add(by)));
    let mut out = String::with_capacity(vtt.len() + vtt.len() / 16);
    for line in vtt.split_inclusive('\n') {
        if let Some((start, rest)) = line.split_once("-->") {
            let end_len = rest
                .trim_start()
                .find(char::is_whitespace)
                .unwrap_or(rest.trim_start().len());
            let lead = rest.len() - rest.trim_start().len();
            let end = &rest[lead..lead + end_len];
            if let (Some(s), Some(e)) = (moved(start), moved(end)) {
                out.push_str(&s);
                out.push_str(" --> ");
                out.push_str(&e);
                out.push_str(&rest[lead + end_len..]);
                continue;
            }
        }
        let mut rest = line;
        while let Some(open) = rest.find('<') {
            out.push_str(&rest[..open]);
            let tail = &rest[open..];
            let Some(close) = tail.find('>') else {
                rest = tail;
                break;
            };
            match moved(&tail[1..close]) {
                Some(t) => {
                    out.push('<');
                    out.push_str(&t);
                    out.push('>');
                }
                None => out.push_str(&tail[..=close]),
            }
            rest = &tail[close + 1..];
        }
        out.push_str(rest);
    }
    out
}

/// [offset] of [track] from the speech in [speech], in milliseconds.
///
/// # Safety
/// [track] and [speech] must point to their lengths of bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_caption_offset(
    track: *const u8,
    track_length: usize,
    speech: *const u8,
    speech_length: usize,
) -> i64 {
    // SAFETY: `track` points to `track_length` readable bytes, per this function's `# Safety`.
    let track = unsafe { outside(track, track_length) };
    // SAFETY: `speech` points to `speech_length` readable bytes, per this function's `# Safety`.
    let speech = unsafe { outside(speech, speech_length) };
    offset(track, speech)
}

/// [shifted] for Dart: [vtt] moved [by] milliseconds.
///
/// # Safety
/// [vtt] must point to [length] bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_caption_shifted(
    vtt: *const u8,
    length: usize,
    by: i64,
) -> *mut c_char {
    // SAFETY: `vtt` points to `length` readable bytes, per this function's `# Safety`.
    give(shifted(unsafe { outside(vtt, length) }, by))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Automatic captions of [words], one every 400 ms from [from] ms, six
    /// to a line, the way YouTube writes them.
    fn speech(words: &[&str], from: i64) -> String {
        let mut out = String::from("WEBVTT\nKind: captions\nLanguage: en\n\n");
        let mut previous = String::new();
        for (n, line) in words.chunks(6).enumerate() {
            let at = from + 2400 * n as i64;
            let mut text = line[0].to_owned();
            for (k, w) in line.iter().enumerate().skip(1) {
                text.push_str(&format!("<{}><c> {w}</c>", stamp(at + 400 * k as i64)));
            }
            out.push_str(&format!(
                "{} --> {} align:start position:0%\n{previous}\n{text}\n\n",
                stamp(at),
                stamp(at + 2390)
            ));
            out.push_str(&format!(
                "{} --> {} align:start position:0%\n{}\n \n\n",
                stamp(at + 2390),
                stamp(at + 2400),
                line.join(" ")
            ));
            previous = line.join(" ");
        }
        out
    }

    /// An uploaded track of the same [words], in upper case, a line of six
    /// every 2.4 s from [from] ms.
    fn track(words: &[&str], from: i64) -> String {
        let mut out = String::from("WEBVTT\n\n");
        for (n, line) in words.chunks(6).enumerate() {
            let at = from + 2400 * n as i64;
            out.push_str(&format!(
                "{} --> {}\n{}\n\n",
                stamp(at),
                stamp(at + 2400),
                line.join(" ").to_uppercase()
            ));
        }
        out
    }

    fn talk() -> Vec<&'static str> {
        "the asian american community has been crying loudly for people to hear and for the \
         media frankly to publicize in the last few years during covid there was a massive \
         spike in anti asian hate crimes right we saw that and i want to point out something \
         i welcome that the victims are not the victims they care about it sickened me but \
         also moved me to discuss something we often don't talk about on this show tonight"
            .split(' ')
            .filter(|w| !w.is_empty())
            .collect()
    }

    #[test]
    fn hears_each_word_when_it_is_said() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nso<00:00:01.300><c> it's</c><00:00:01.700><c> FINE,</c>\n\n00:00:02.000 --> 00:00:02.010\nso it's FINE,\n \n";
        assert_eq!(
            spoken(vtt),
            [
                (1000, "so".to_owned()),
                (1300, "its".to_owned()),
                (1700, "fine".to_owned())
            ]
        );
    }

    #[test]
    fn a_track_ahead_of_the_speech_moves_later() {
        let words = talk();
        let speech = speech(&words, 10_000);
        assert_eq!(offset(&track(&words, 5_200), &speech), 4_800);
        assert_eq!(offset(&track(&words, 13_000), &speech), -3_000);
    }

    #[test]
    fn a_track_on_time_stays() {
        let words = talk();
        assert_eq!(offset(&track(&words, 10_200), &speech(&words, 10_000)), 0);
    }

    #[test]
    fn other_words_say_nothing() {
        let words = talk();
        let other: Vec<&str> = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do \
                                eiusmod tempor incididunt ut labore et dolore magna aliqua ut \
                                enim ad minim veniam quis nostrud exercitation ullamco laboris"
            .split(' ')
            .filter(|w| !w.is_empty())
            .collect();
        assert_eq!(offset(&track(&words, 5_000), &speech(&other, 10_000)), 0);
        assert_eq!(offset(&track(&words, 5_000), ""), 0);
        assert_eq!(offset("", &speech(&words, 0)), 0);
    }

    #[test]
    fn moves_cues_and_words_and_keeps_the_rest() {
        let vtt = "WEBVTT\nKind: captions\n\n00:01:27.119 --> 00:01:29.421 align:start position:0% line:76%\nPUMMELED BY BLACK TEENS, IT\nSI<00:01:27.153><c>CK</c>ENED <i>ME</i> TO\n";
        assert_eq!(
            shifted(vtt, 4_000),
            "WEBVTT\nKind: captions\n\n00:01:31.119 --> 00:01:33.421 align:start position:0% line:76%\nPUMMELED BY BLACK TEENS, IT\nSI<00:01:31.153><c>CK</c>ENED <i>ME</i> TO\n"
        );
        assert_eq!(
            shifted("00:00:01.000 --> 00:00:03.000\nA\n", -2_000),
            "00:00:00.000 --> 00:00:01.000\nA\n"
        );
    }

    #[test]
    fn a_moved_track_matches_the_speech() {
        let words = talk();
        let speech = speech(&words, 10_000);
        let moved = shifted(&track(&words, 5_200), 4_800);
        assert_eq!(offset(&moved, &speech), 0);
        assert_eq!(cues(&moved)[0].start, 10_000);
    }

    /// TV roll-up captions, as YouTube gives a channel's "CC1" track: each
    /// line typed in under the one before, then scrolled up on its own.
    fn roll_up(words: &[&str], from: i64) -> String {
        let mut out = String::from("WEBVTT\nKind: captions\nLanguage: en\n\n");
        let mut previous = String::new();
        for (n, line) in words.chunks(6).enumerate() {
            let at = from + 2400 * n as i64;
            let text = line.join(" ").to_uppercase();
            let typed = format!("{}<{}><c>{}</c>", &text[..2], stamp(at + 33), &text[2..]);
            out.push_str(&format!(
                "{} --> {} align:start position:0% line:76%\n{previous}\n{typed}\n\n",
                stamp(at),
                stamp(at + 2267)
            ));
            out.push_str(&format!(
                "{} --> {} align:start position:0% line:76%\n{text}\n \n\n",
                stamp(at + 2267),
                stamp(at + 2400)
            ));
            previous = text;
        }
        out
    }

    #[test]
    fn roll_up_captions_ahead_of_misheard_speech_move_later() {
        let words = talk();
        // Every fifth word misheard.
        let heard: Vec<&str> = words
            .iter()
            .enumerate()
            .map(|(n, w)| if n % 5 == 3 { "uh" } else { w })
            .collect();
        let track = roll_up(&words, 6_000);
        assert_eq!(offset(&track, &speech(&heard, 10_000)), 4_000);
        let moved = shifted(&track, 4_000);
        assert_eq!(cues(&moved)[1].start, 12_400);
        assert_eq!(offset(&moved, &speech(&heard, 10_000)), 0);
    }
}
