//! Study mode (精学): a video's subtitle lines cut into stretches studied
//! one at a time, where the blind listening of each stops, and the parts a
//! line is said back in from its end. See lib/study_flow.dart, which keeps
//! the step a session is at and hands a whole track over in one call.
//!
//! Times are microseconds, as Dart's `Duration` keeps them, so every sum
//! and comparison is the one Dart made.

use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::c_char;

use lumtub_ffi::{give_json, outside};
use lumtub_subtitle::vtt::{dart_space, dart_trim, js_space};

/// The most lines, chapter starts or texts a request may hold.
const MAX_ITEMS: usize = 500_000;

/// A chapter start this near a cut counts as at it.
const SLACK: i64 = 1_500_000;

/// One subtitle line: `[start, end, text]`, times in microseconds.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Line(pub i64, pub i64, pub String);

/// A stretch studied at a time: lines `first` to `last`, both included,
/// with its span and where its blind listening stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub first: usize,
    pub last: usize,
    pub start: i64,
    pub end: i64,
    pub blind: i64,
}

/// `Duration * factor` in Dart: the microseconds rounded half away from
/// zero.
fn times(micros: i64, factor: f64) -> i64 {
    // Durations here are under a day, so f64 holds them exactly.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let product = (micros as f64 * factor).round() as i64;
    product
}

/// Whether [text] ends a sentence: a stop, then perhaps closing quotes,
/// brackets or spaces.
pub fn ends_sentence(text: &str) -> bool {
    let open = dart_trim(text).trim_end_matches(|c: char| {
        js_space(c) || matches!(c, '"' | '\'' | '”' | '’' | '」' | '』' | '）' | ')' | ']')
    });
    open.ends_with(['.', '!', '?', '。', '！', '？', '…', '؟', '।'])
}

/// Chapter starts in time order, asked whether one falls near a place.
struct Breaks(Vec<i64>);

impl Breaks {
    fn new(mut starts: Vec<i64>) -> Self {
        starts.sort_unstable();
        Breaks(starts)
    }

    /// Whether a start lies in `low..=high`. O(log chapters).
    fn within(&self, low: i64, high: i64) -> bool {
        let at = self.0.partition_point(|&b| b < low);
        self.0.get(at).is_some_and(|&b| b <= high)
    }

    /// Whether a start comes after [at].
    fn after(&self, at: i64) -> bool {
        self.0.last().is_some_and(|&b| b > at)
    }
}

/// Where the blind listening of a stretch from line [first] to [last]
/// stops: after the line that brings it to 15 s, at 30 s at most, never
/// past the stretch.
fn blind_end(lines: &[Line], first: usize, last: usize, start: i64, end: i64) -> i64 {
    const LEAST: i64 = 15_000_000;
    const MOST: i64 = 30_000_000;
    for line in &lines[first..=last] {
        let length = line.1 - start;
        if length >= LEAST {
            return if length > MOST { start + MOST } else { line.1 };
        }
    }
    end
}

/// [lines] cut into stretches of about [target], each at least half as
/// long and at most half as long again (60 to 180 s for two minutes).
/// A stretch ends where a sentence ends; a chapter start in [breaks] that
/// falls between two lines ends it there instead, so chapters stay whole
/// unless they are too long. A short end joins the stretch before it.
///
/// Each stretch looks at the lines up to the longest stretch past its
/// start, and each chapter question is a binary search: about linear in
/// the lines for the usual track.
pub fn units(lines: &[Line], breaks: Vec<i64>, target: i64) -> Vec<Unit> {
    if lines.is_empty() {
        return Vec::new();
    }
    let breaks = Breaks::new(breaks);
    let shortest = times(target, 0.5);
    let longest = times(target, 1.5);
    let little = times(shortest, 0.5);
    let chapter_after = |j: usize| {
        let Some(next) = lines.get(j + 1) else {
            return false;
        };
        // After the line's start (by more than the slack), and within the
        // slack of the gap between the two lines.
        let low = (lines[j].0 + SLACK + 1).max(lines[j].1 - SLACK);
        breaks.within(low, next.0 + SLACK)
    };
    let gap_after = |j: usize| lines.get(j + 1).map_or(0, |next| next.0 - lines[j].1);
    let mut units: Vec<Unit> = Vec::new();
    let mut first = 0;
    while first < lines.len() {
        let start = lines[first].0;
        let mut chapter = None;
        let mut sentence: Option<(usize, i64)> = None;
        let mut gap: Option<usize> = None;
        for (j, line) in lines.iter().enumerate().skip(first) {
            let length = line.1 - start;
            if length > longest && j > first {
                break;
            }
            // A chapter shorter than the shortest stretch is joined to the
            // next.
            if length >= shortest && chapter_after(j) {
                chapter = Some(j);
                break;
            }
            if length < shortest {
                continue;
            }
            if ends_sentence(&line.2) {
                let off = (length - target).abs();
                let better = match sentence {
                    None => true,
                    Some((s, best)) => off < best || off == best && gap_after(j) > gap_after(s),
                };
                if better {
                    sentence = Some((j, off));
                }
            }
            if gap.is_none_or(|g| gap_after(j) > gap_after(g)) {
                gap = Some(j);
            }
        }
        let mut cut = chapter
            .or(sentence.map(|(s, _)| s))
            .or(gap)
            .unwrap_or_else(|| {
                // Not even the shortest stretch is left, or one line is longer
                // than the longest: up to the end, or that line alone.
                let mut j = first;
                while j + 1 < lines.len() && lines[j + 1].1 - start <= longest {
                    j += 1;
                }
                j
            });
        // What is left after this cut is too short to be a stretch of its
        // own.
        if cut + 1 < lines.len() && chapter.is_none() {
            let end = lines[lines.len() - 1].1;
            let rest = end - lines[cut + 1].0;
            if rest < little
                && end - start <= longest + little
                && !breaks.after(lines[cut + 1].0 + SLACK)
            {
                cut = lines.len() - 1;
            }
        }
        let end = lines[cut].1;
        units.push(Unit {
            first,
            last: cut,
            start,
            end,
            blind: blind_end(lines, first, cut, start, end),
        });
        first = cut + 1;
    }
    // A last stretch far too short joins the one before, unless a chapter
    // starts it.
    if let [.., before, last] = units[..]
        && last.end - last.start < little
        && !breaks.within(last.start - SLACK, last.start + SLACK)
    {
        units.truncate(units.len() - 2);
        units.push(Unit {
            first: before.first,
            last: last.last,
            start: before.start,
            end: last.end,
            blind: blind_end(lines, before.first, last.last, before.start, last.end),
        });
    }
    units
}

/// One part of a line said back from its end: the words from `from` (a
/// share of the line's length in UTF-16 units, as Dart counts, 0 at its
/// start) to the end.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub text: String,
    pub before: String,
    pub from: f64,
}

/// Where a word or character starts in a line: in bytes, and in UTF-16
/// units for the share Dart plays from.
#[derive(Clone, Copy)]
struct At {
    byte: usize,
    unit: usize,
}

/// [text] in growing parts from its end, as reverse chunking (逆向分块)
/// follows it: the last few words, then a few more, up to the whole line.
/// Lines in a script without spaces go by characters. Four parts at most.
/// Linear in the line.
pub fn chunks(text: &str) -> Vec<Chunk> {
    let clean = text.replace('\n', " ");
    let clean = dart_trim(&clean);
    if clean.is_empty() {
        return Vec::new();
    }
    let spaced = clean.chars().any(js_space);
    let mut starts: Vec<At> = Vec::new();
    let mut unit = 0;
    let mut in_word = false;
    for (byte, c) in clean.char_indices() {
        if spaced {
            let space = js_space(c);
            if !space && !in_word {
                starts.push(At { byte, unit });
            }
            in_word = !space;
        } else {
            starts.push(At { byte, unit });
        }
        unit += c.len_utf16();
    }
    let length = unit;
    let count = starts.len();
    let least = if spaced { 3 } else { 4 };
    let size = least.max(count.div_ceil(4));
    let whole = Chunk {
        text: clean.to_owned(),
        before: String::new(),
        from: 0.0,
    };
    if count <= size {
        return vec![whole];
    }
    // A part starts after a comma or other pause in the line when one is
    // near, so it is a phrase said in one breath rather than a cut word run.
    let pause_before = |unit: usize| {
        unit > 0
            && clean[..starts[unit].byte]
                .trim_end_matches(dart_space)
                .ends_with([',', ';', ':', '，', '、', '；', '：', '—', '–'])
    };
    let mut cuts: Vec<usize> = Vec::new();
    let mut next = count - size;
    while next > 0 {
        let previous = cuts.last().copied().unwrap_or(count);
        let mut cut = next;
        let mut d = 1;
        while d <= size / 2 && !pause_before(cut) {
            if next > d && pause_before(next - d) {
                cut = next - d;
            } else if next + d + 1 < previous && pause_before(next + d) {
                cut = next + d;
            }
            d += 1;
        }
        // The rest is too short to be a step of its own: the whole line
        // follows.
        if cut < size / 2 && !pause_before(cut) {
            break;
        }
        cuts.push(cut);
        let Some(left) = cut.checked_sub(size) else {
            break;
        };
        next = left;
    }
    let mut out: Vec<Chunk> = cuts
        .into_iter()
        .map(|cut| {
            let at = starts[cut];
            #[allow(clippy::cast_precision_loss)]
            let from = at.unit as f64 / length as f64;
            Chunk {
                text: clean[at.byte..].to_owned(),
                before: clean[..at.byte].trim_end_matches(dart_space).to_owned(),
                from,
            }
        })
        .collect();
    out.push(whole);
    out
}

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    Units {
        lines: Vec<Line>,
        #[serde(default)]
        breaks: Vec<i64>,
        target: i64,
    },
    Chunks {
        texts: Vec<String>,
    },
    EndsSentence {
        text: String,
    },
}

/// The answer to one JSON [request] from Dart: `{"ask": "units", "lines",
/// "breaks", "target"}` gives `{"units": [[first, last, start, end,
/// blind], …]}`; `{"ask": "chunks", "texts"}` gives `{"chunks": [[[text,
/// before, from], …], …]}`, one list per text; `{"ask": "endsSentence",
/// "text"}` gives `{"ends"}`. `{}` for anything else, a list past
/// [MAX_ITEMS], or a target that is not positive.
pub fn answer(request: &str) -> Value {
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return json!({});
    };
    match ask {
        Ask::Units {
            lines,
            breaks,
            target,
        } if lines.len() <= MAX_ITEMS && breaks.len() <= MAX_ITEMS && target > 0 => {
            let units: Vec<Value> = units(&lines, breaks, target)
                .iter()
                .map(|u| json!([u.first, u.last, u.start, u.end, u.blind]))
                .collect();
            json!({ "units": units })
        }
        Ask::Chunks { texts } if texts.len() <= MAX_ITEMS => {
            let all: Vec<Value> = texts
                .iter()
                .map(|text| {
                    Value::Array(
                        chunks(text)
                            .into_iter()
                            .map(|c| json!([c.text, c.before, c.from]))
                            .collect(),
                    )
                })
                .collect();
            json!({ "chunks": all })
        }
        Ask::EndsSentence { text } => json!({ "ends": ends_sentence(&text) }),
        _ => json!({}),
    }
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_study_flow(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    fn talk(total: i64) -> Vec<Line> {
        (0..total / 4)
            .map(|i| {
                let text = if (i + 1) % 3 == 0 {
                    "and so it ends."
                } else {
                    "some words go here"
                };
                Line(i * 4 * S, i * 4 * S + 4 * S - 200_000, text.to_owned())
            })
            .collect()
    }

    #[test]
    fn stretches_end_at_sentences_within_bounds() {
        let lines = talk(600);
        let units = units(&lines, Vec::new(), 120 * S);
        assert_eq!(units[0].first, 0);
        assert_eq!(units.last().map(|u| u.last), Some(lines.len() - 1));
        for pair in units.windows(2) {
            assert_eq!(pair[0].last + 1, pair[1].first);
            assert!(ends_sentence(&lines[pair[0].last].2));
            let length = pair[0].end - pair[0].start;
            assert!((60 * S..=180 * S).contains(&length));
        }
    }

    #[test]
    fn a_chapter_start_ends_a_stretch() {
        let lines = talk(300);
        let units = units(&lines, vec![84 * S], 120 * S);
        assert_eq!(lines[units[0].last + 1].0, 84 * S);
    }

    #[test]
    fn blind_listening_stops_after_15_s_at_30_s_at_most() {
        let lines = talk(300);
        let first = units(&lines, Vec::new(), 120 * S)[0];
        assert_eq!(first.blind, lines[3].1);
        let long = vec![
            Line(0, 40 * S, "one very long line.".to_owned()),
            Line(40 * S, 100 * S, "next.".to_owned()),
            Line(100 * S, 130 * S, "end.".to_owned()),
        ];
        assert_eq!(units(&long, Vec::new(), 120 * S)[0].blind, 30 * S);
    }

    #[test]
    fn chunks_grow_from_the_end() {
        let chunks = chunks("I would have gone there if I had known about it");
        assert_eq!(chunks[0].text, "known about it");
        assert_eq!(chunks[0].before, "I would have gone there if I had");
        assert_eq!(chunks.last().map(|c| c.from), Some(0.0));
        let comma = super::chunks("When we got there, the shop had already closed for the day");
        assert!(
            comma
                .iter()
                .any(|c| c.text == "the shop had already closed for the day")
        );
        assert_eq!(super::chunks("Thank you").len(), 1);
        let chinese = super::chunks("今天我们来聊一聊这个问题的答案");
        assert_eq!(chinese[0].text, "题的答案");
        assert!(chinese.len() <= 4);
    }

    #[test]
    fn sentence_ends() {
        assert!(ends_sentence("It ends.” "));
        assert!(ends_sentence("完了。」"));
        assert!(!ends_sentence("and then"));
    }
}
