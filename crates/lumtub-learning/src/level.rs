//! How hard a video is for one learner, from its subtitles: how much is
//! said and how fast, whether the captions can be trusted, how much of
//! it the learner knows, and how well a lesson's title names their level.
//! See lib/learning/level_videos.dart, which cuts the lines into words
//! with the dictionaries and asks once a video.

use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::c_char;
use std::sync::LazyLock;

use lumtub_ffi::{give_json, outside};
use lumtub_subtitle::vtt::dart_trim;

/// The most lines, words or titles one request may hold.
const MAX_ITEMS: usize = 500_000;

/// How fast people of each language speak at an everyday pace, in the
/// unit that language is best counted in ([speech_units]): words for
/// languages written with spaces, Chinese characters, Japanese morae,
/// Korean syllables. Starting points from studies of speech rate (2026-11
/// review), to be tuned against the videos learners watch.
fn everyday_pace(language: &str) -> f64 {
    match language {
        "en" | "es" => 170.0,
        "it" | "fr" => 165.0,
        "pt" => 160.0,
        "de" => 140.0,
        "ru" | "pl" => 130.0,
        "zh" => 260.0,
        "ja" => 400.0,
        "ko" => 300.0,
        _ => 170.0,
    }
}

static HAN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Script=Han}").expect("the Han pattern is valid"));

fn is_han(c: char) -> bool {
    let mut buffer = [0u8; 4];
    HAN.is_match(c.encode_utf8(&mut buffer))
}

fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ー')
}

fn is_small_kana(c: char) -> bool {
    matches!(
        c,
        'ゃ' | 'ゅ'
            | 'ょ'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'ゎ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ヮ'
    )
}

/// How much of [language] a word says, in the unit [everyday_pace] counts:
/// a word, or its Chinese characters, Japanese morae (っ, ん and ー one
/// each, a small ゃ part of the one before; kanji with no reading about two
/// each) or Korean syllables. At least one.
pub fn speech_units(language: &str, text: &str, reading: Option<&str>) -> u64 {
    let count = |s: &str, f: &dyn Fn(char) -> bool| s.chars().filter(|&c| f(c)).count() as u64;
    let units = match language {
        "zh" => count(text, &is_han),
        "ko" => count(text, &|c| matches!(c, '가'..='힣')),
        "ja" => {
            let kana = reading.unwrap_or(text);
            let morae = count(kana, &is_kana).saturating_sub(count(kana, &is_small_kana));
            let unread = if reading.is_none() {
                count(text, &is_han) * 2
            } else {
                0
            };
            morae + unread
        }
        _ => 1,
    };
    units.max(1)
}

/// How long lines (start, end) are on screen, overlapping ones counted
/// once. O(n log n) for the sort.
pub fn speech_span(cues: &[(i64, i64)]) -> i64 {
    let mut spans: Vec<(i64, i64)> = cues.iter().copied().filter(|(s, e)| e > s).collect();
    spans.sort_by_key(|&(start, _)| start);
    let mut total = 0i64;
    let mut open: Option<(i64, i64)> = None;
    for (start, end) in spans {
        open = match open {
            Some((from, to)) if start <= to => Some((from, to.max(end))),
            Some((from, to)) => {
                total = total.saturating_add(to - from);
                Some((start, end))
            }
            None => Some((start, end)),
        };
    }
    if let Some((from, to)) = open {
        total = total.saturating_add(to - from);
    }
    total
}

/// The share of [lines] that say the line before again, when it comes
/// three times or more in a row. Graded listening repeats on purpose, but
/// seldom the same whole line three times running.
pub fn repeated_share(lines: &[&str]) -> f64 {
    if lines.len() < 3 {
        return 0.0;
    }
    let mut repeated = 0usize;
    let mut run = 1usize;
    for pair in lines.windows(2) {
        let now = dart_trim(pair[1]);
        let same = !now.is_empty() && now == dart_trim(pair[0]);
        run = if same { run + 1 } else { 1 };
        if run == 3 {
            repeated += 3;
        }
        if run > 3 {
            repeated += 1;
        }
    }
    ratio(repeated, lines.len())
}

#[allow(clippy::cast_precision_loss)]
fn ratio(part: usize, whole: usize) -> f64 {
    part as f64 / whole as f64
}

/// The share of ten-second stretches with speech that say more than two
/// and a half times what [language]'s everyday pace would: captions piled
/// up, repeated or mistimed.
pub fn rushed_share(language: &str, starts: &[i64], units: &[u64]) -> f64 {
    let limit = everyday_pace(language) / 6.0 * 2.5;
    let mut windows: HashMap<i64, u64> = HashMap::new();
    for (&start, &said) in starts.iter().zip(units) {
        if said > 0 {
            *windows.entry(start / 10_000).or_default() += said;
        }
    }
    if windows.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let rushed = windows.values().filter(|&&v| v as f64 > limit).count();
    ratio(rushed, windows.len())
}

/// A video's words and lines as they are kept ([LevelFeatures] in Dart):
/// each line's words as indexes into the words, a maybe-name written as
/// `-(index + 1)`.
#[derive(Deserialize)]
pub struct Features {
    pub language: String,
    pub words: Vec<String>,
    pub lines: Vec<Vec<i64>>,
    pub starts: Vec<i64>,
    pub speech: i64,
    pub units: i64,
}

/// What the learner brings to one video: whether they know each word, its
/// chance of being known when not, whether it is being learnt, and the
/// Chinese and Japanese characters they know from other words.
#[derive(Deserialize)]
pub struct Learner {
    pub known: Vec<bool>,
    #[serde(default)]
    pub chance: Option<Vec<f64>>,
    #[serde(default)]
    pub learning: Option<Vec<bool>>,
    #[serde(default)]
    pub characters: Vec<u32>,
}

/// What a video's features say for one learner.
#[derive(Debug, PartialEq)]
pub struct Measure {
    pub known: f64,
    pub said: u64,
    pub new_words: usize,
    pub per_minute: f64,
    pub new_per_minute: f64,
    pub hardest_minute: Option<f64>,
    pub learning: usize,
}

/// How much of [features] a learner knows. A word not known still counts
/// by its chance of being known (the learner model); a new Chinese or
/// Japanese word of two or more characters all known from other words
/// counts as half known. A name counts only when known. The hardest
/// minute is the tenth percentile of minute-long stretches, a half minute
/// apart, among those that say 40 words or more. None when [learner] does
/// not match [features]. Linear in what is said, apart from sorting the
/// minutes.
pub fn measure(features: &Features, learner: &Learner) -> Option<Measure> {
    let n = features.words.len();
    if learner.known.len() != n
        || learner.chance.as_ref().is_some_and(|c| c.len() != n)
        || learner.learning.as_ref().is_some_and(|l| l.len() != n)
        || features.lines.len() != features.starts.len()
    {
        return None;
    }
    let known = &learner.known;
    let partly: Vec<f64> = (0..n)
        .map(|i| match &learner.chance {
            Some(chance) if !known[i] => {
                let p = chance[i];
                if p.is_nan() { p } else { p.clamp(0.0, 1.0) }
            }
            _ => 0.0,
        })
        .collect();
    let studied = learner
        .learning
        .as_ref()
        .map_or(0, |l| (0..n).filter(|&i| !known[i] && l[i]).count());
    let characters: HashSet<u32> = learner.characters.iter().copied().collect();
    // The video's own known words add characters.
    let own: HashSet<char> = (0..n)
        .filter(|&i| known[i])
        .flat_map(|i| features.words[i].chars())
        .collect();
    let cjk = features.language == "zh" || features.language == "ja";
    let half: Vec<bool> = (0..n)
        .map(|i| {
            let word = &features.words[i];
            cjk && !known[i]
                && word.chars().nth(1).is_some()
                && word
                    .chars()
                    .all(|c| is_han(c) && (characters.contains(&u32::from(c)) || own.contains(&c)))
        })
        .collect();
    let mut said = 0u64;
    let mut understood = 0.0f64;
    let mut unknown: HashSet<usize> = HashSet::new();
    // Minute-long stretches starting every half minute: a line counts in
    // the two that hold its start.
    let mut windows: HashMap<i64, (u64, f64)> = HashMap::new();
    for (line, &start) in features.lines.iter().zip(&features.starts) {
        let half30 = start / 30_000;
        for &raw in line {
            let Ok(i) = usize::try_from(if raw >= 0 { raw } else { -raw - 1 }) else {
                return None;
            };
            if i >= n {
                return None;
            }
            // A name says nothing about what is understood, unless known.
            if raw < 0 && !known[i] {
                continue;
            }
            let got = if known[i] {
                1.0
            } else {
                let guess: f64 = if half[i] { 0.5 } else { 0.0 };
                guess.max(partly[i])
            };
            said += 1;
            understood += got;
            if !known[i] {
                unknown.insert(i);
            }
            let mut add = |window: i64| {
                let slot = windows.entry(window).or_default();
                slot.0 += 1;
                slot.1 += got;
            };
            add(half30);
            if half30 > 0 {
                add(half30 - 1);
            }
        }
    }
    // A stretch of few words (music, a pause, closing credits) tells
    // nothing.
    #[allow(clippy::cast_precision_loss)]
    let mut shares: Vec<f64> = windows
        .values()
        .filter(|(count, _)| *count >= 40)
        .map(|(count, got)| got / *count as f64)
        .collect();
    shares.sort_by(f64::total_cmp);
    // Short clips count as half a minute of speech at least, so a few lines
    // do not read as a torrent of words.
    #[allow(clippy::cast_precision_loss)]
    let minutes = features.speech.clamp(30_000, 1 << 31) as f64 / 60_000.0;
    #[allow(clippy::cast_precision_loss)]
    let said_f = said as f64;
    #[allow(clippy::cast_precision_loss)]
    let units = features.units as f64;
    let hardest = if shares.is_empty() {
        None
    } else {
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let at = ((shares.len() - 1) as f64 * 0.1).floor() as usize;
        Some(shares[at])
    };
    Some(Measure {
        known: if said == 0 { 0.0 } else { understood / said_f },
        said,
        new_words: unknown.len(),
        per_minute: units / minutes,
        new_per_minute: (said_f - understood) / minutes,
        hardest_minute: hardest,
        learning: studied,
    })
}

static LEVEL_NAMES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\b)(?:N[1-5]|HSK[\t\n\x0b\x0c\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]?[1-9]|TOPIK[\t\n\x0b\x0c\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]?I{1,2}|[ABC][12])(?-u:\b)",
    )
    .expect("the level name pattern is valid")
});

/// How well a lesson's [title] matches [tag] (the learner's level): 2 when
/// it names it, 1 when it names no level (or there is no tag), 0 when it
/// names only others.
pub fn lesson_fit(title: &str, tag: Option<&str>) -> u8 {
    let Some(tag) = tag else { return 1 };
    let upper = title.to_uppercase();
    let mut named = false;
    let wanted = tag.to_uppercase().replace(' ', "");
    for found in LEVEL_NAMES.find_iter(&upper) {
        named = true;
        let name: String = found
            .as_str()
            .chars()
            .filter(|&c| !lumtub_subtitle::vtt::js_space(c))
            .collect();
        if name == wanted {
            return 2;
        }
    }
    if named { 0 } else { 1 }
}

/// What a video was found to be for the learner, as kept ([LevelReading]
/// in Dart).
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Reading {
    pub language: String,
    pub known: Option<f64>,
    pub automatic: bool,
    pub per_minute: f64,
    pub hardest_minute: Option<f64>,
    pub confidence: i64,
    pub learning: i64,
}

/// What follows from a [Reading]: the share known as a listener feels it,
/// its band, how fast it speaks and how far its subtitles can be trusted.
#[derive(Debug, PartialEq)]
pub struct Derived {
    pub heard: Option<f64>,
    /// 0 easy, 1 right, 2 challenging, 3 hard, 4 too hard.
    pub level: Option<u8>,
    /// 0 slow, 1 moderate, 2 fast.
    pub pace: u8,
    pub trust: f64,
    pub unreliable: bool,
    pub doubtful: bool,
}

/// What each step of the everyday pace takes off the share heard (1.5
/// times as fast takes 2 points, at most 3; slower gives at most 1 back),
/// and the share of the gap to the hardest minutes it takes (at most 2).
const PACE_COST: f64 = 0.04;
const STRETCH_COST: f64 = 0.25;

/// The band of a share known: 98 % and up easy, 95 right, 90
/// challenging, 80 hard, below that too hard.
pub fn band(known: f64) -> u8 {
    if known >= 0.98 {
        0
    } else if known >= 0.95 {
        1
    } else if known >= 0.90 {
        2
    } else if known >= 0.80 {
        3
    } else {
        4
    }
}

/// [reading] worked out: the share known as a listener feels it is the
/// share known, less for speech faster than the language's everyday pace
/// (more for slower, a little) and for hard stretches well below the
/// whole. Slow speech orders a video sooner but never puts it in an
/// easier band than the words alone do. Starting values, to be tuned
/// against what learners answer.
pub fn derive(reading: &Reading) -> Derived {
    let everyday = everyday_pace(&reading.language);
    let heard = reading.known.map(|k| {
        let mut cost = 0.0;
        if reading.per_minute > 0.0 {
            cost += ((reading.per_minute / everyday - 1.0) * PACE_COST).clamp(-0.01, 0.03);
        }
        if let Some(hardest) = reading.hardest_minute
            && hardest < k
        {
            cost += ((k - hardest) * STRETCH_COST).clamp(0.0, 0.02);
        }
        (k - cost).clamp(0.0, 1.0)
    });
    let level = match (reading.known, heard) {
        (Some(k), Some(h)) => Some(band(if h < k { h } else { k })),
        _ => None,
    };
    let speed = reading.per_minute / everyday;
    let pace = if speed < 0.8 {
        0
    } else if speed > 1.2 {
        2
    } else {
        1
    };
    let unreliable = reading.confidence < 60;
    let doubtful = reading.confidence < 80;
    let trust = if unreliable {
        0.3
    } else if !reading.automatic {
        1.0
    } else if doubtful {
        0.6
    } else {
        0.85
    };
    Derived {
        heard,
        level,
        pace,
        trust,
        unreliable,
        doubtful,
    }
}

/// The lengths, in seconds, a learner at [tier] most often keeps
/// watching: shorter for beginners. Only a nudge in the order.
pub fn preferred_seconds(tier: i64) -> (i64, i64) {
    match tier {
        0 => (120, 720),
        1 => (180, 1500),
        _ => (300, 2700),
    }
}

/// One video to order: its reading and what the list knows of it.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Candidate {
    pub reading: Reading,
    pub seconds: Option<i64>,
    pub channel_fit: Option<f64>,
}

/// What a video next to the band picked loses, so every one that fits
/// exactly shows first.
pub const NEAR_LEVEL_COST: f64 = 0.05;

/// How well [candidate] fits [band] (None: graded listening, ordered by
/// nearness to 96 % known whatever its band): nearest the band's middle
/// first, less for subtitles that look broken, a little more for a length
/// the learner's [tier] suits, a channel whose videos fitted before, and
/// each word being learnt it brings back (up to five). [shift] moves the
/// aim by what the learner answered; with [near_cost], a video of another
/// band than [band] loses [NEAR_LEVEL_COST].
pub fn score(
    band: Option<u8>,
    candidate: &Candidate,
    tier: i64,
    shift: f64,
    near_cost: bool,
) -> f64 {
    let derived = derive(&candidate.reading);
    let known = derived.heard.unwrap_or(0.0);
    let target = match band {
        Some(0) => 0.985,
        Some(1) | None => 0.965,
        Some(2) => 0.925,
        Some(3) => 0.85,
        Some(_) => 0.75,
    } + shift;
    let mut score = -(known - target).abs();
    // Pace and hard stretches are in the share heard already; new words a
    // minute would count them twice.
    score -= (1.0 - derived.trust) * 0.1;
    if derived.unreliable {
        score -= 1.0;
    }
    if let Some(seconds) = candidate.seconds {
        let (from, to) = preferred_seconds(tier);
        if (from..=to).contains(&seconds) {
            score += 0.004;
        }
    }
    if let Some(fit) = candidate.channel_fit {
        score += 0.005 * fit;
    }
    #[allow(clippy::cast_precision_loss)]
    let learning = candidate.reading.learning.clamp(0, 5) as f64;
    score += 0.003 * learning;
    if near_cost && band.is_some() && derived.level != band {
        score -= NEAR_LEVEL_COST;
    }
    score
}

/// How far one answer that a video felt too hard ([too_hard]) or too easy
/// moves the aim, for the learner's [count]th answer in a language: full
/// at first, then half after five and a quarter after fifteen, so the aim
/// settles instead of swinging.
pub fn felt_step(too_hard: bool, count: i64) -> f64 {
    let step = if too_hard { 0.008 } else { 0.006 };
    let share = if count >= 15 {
        0.25
    } else if count >= 5 {
        0.5
    } else {
        1.0
    };
    step * share
}

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Ask {
    /// Each line's words as `[text, reading or null]`, with the lines'
    /// `[start, end, text]`.
    Speech {
        language: String,
        cues: Vec<(i64, i64, String)>,
        said: Vec<Vec<(String, Option<String>)>>,
    },
    Measure {
        features: Features,
        learner: Learner,
    },
    Fits {
        titles: Vec<String>,
        tag: Option<String>,
    },
    Readings {
        readings: Vec<Reading>,
    },
    Scores {
        band: Option<u8>,
        tier: i64,
        shift: f64,
        #[serde(default)]
        near_cost: bool,
        candidates: Vec<Candidate>,
    },
    Bands {
        known: Vec<f64>,
    },
    FeltStep {
        too_hard: bool,
        count: i64,
    },
}

/// The answer to one JSON [request] from Dart:
/// - `{"ask": "speech", "language", "cues", "said"}` gives `{"units": [per
///   line], "speech", "repeated", "rushed"}`;
/// - `{"ask": "measure", "features", "learner"}` gives the [Measure];
/// - `{"ask": "fits", "titles", "tag"}` gives `{"fits": [0, 1 or 2, …]}`;
/// - `{"ask": "readings", "readings"}` gives `{"readings": [[heard, level,
///   pace, trust, unreliable, doubtful], …]}` ([derive]);
/// - `{"ask": "scores", "band", "tier", "shift", "nearCost", "candidates"}`
///   gives `{"scores"}` ([score]);
/// - `{"ask": "bands", "known"}` gives `{"bands"}`;
/// - `{"ask": "feltStep", "tooHard", "count"}` gives `{"step"}`.
///
/// `{}` for anything else, lists past [MAX_ITEMS], or a learner that does
/// not match the features.
pub fn answer(request: &str) -> Value {
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return json!({});
    };
    match ask {
        Ask::Speech {
            language,
            cues,
            said,
        } if cues.len() <= MAX_ITEMS && said.len() == cues.len() => {
            let units: Vec<u64> = said
                .iter()
                .map(|line| {
                    line.iter()
                        .map(|(text, reading)| speech_units(&language, text, reading.as_deref()))
                        .sum()
                })
                .collect();
            let spans: Vec<(i64, i64)> = cues.iter().map(|(s, e, _)| (*s, *e)).collect();
            let lines: Vec<&str> = cues.iter().map(|(_, _, t)| t.as_str()).collect();
            let starts: Vec<i64> = cues.iter().map(|(s, _, _)| *s).collect();
            json!({
                "units": units,
                "speech": speech_span(&spans),
                "repeated": repeated_share(&lines),
                "rushed": rushed_share(&language, &starts, &units),
            })
        }
        Ask::Measure { features, learner }
            if features.words.len() <= MAX_ITEMS && features.lines.len() <= MAX_ITEMS =>
        {
            match measure(&features, &learner) {
                Some(m) => json!({
                    "known": m.known,
                    "said": m.said,
                    "newWords": m.new_words,
                    "perMinute": m.per_minute,
                    "newPerMinute": m.new_per_minute,
                    "hardestMinute": m.hardest_minute,
                    "learning": m.learning,
                }),
                None => json!({}),
            }
        }
        Ask::Fits { titles, tag } if titles.len() <= MAX_ITEMS => {
            let fits: Vec<u8> = titles
                .iter()
                .map(|t| lesson_fit(t, tag.as_deref()))
                .collect();
            json!({ "fits": fits })
        }
        Ask::Readings { readings } if readings.len() <= MAX_ITEMS => {
            let all: Vec<Value> = readings
                .iter()
                .map(|r| {
                    let d = derive(r);
                    json!([d.heard, d.level, d.pace, d.trust, d.unreliable, d.doubtful])
                })
                .collect();
            json!({ "readings": all })
        }
        Ask::Scores {
            band,
            tier,
            shift,
            near_cost,
            candidates,
        } if candidates.len() <= MAX_ITEMS && shift.is_finite() => {
            let scores: Vec<f64> = candidates
                .iter()
                .map(|c| score(band, c, tier, shift, near_cost))
                .collect();
            json!({ "scores": scores })
        }
        Ask::Bands { known } if known.len() <= MAX_ITEMS => {
            let bands: Vec<u8> = known.iter().map(|&k| band(k)).collect();
            json!({ "bands": bands })
        }
        Ask::FeltStep { too_hard, count } => json!({ "step": felt_step(too_hard, count) }),
        _ => json!({}),
    }
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_level(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_in_each_language_s_units() {
        assert_eq!(speech_units("zh", "学生们", None), 3);
        assert_eq!(speech_units("ko", "안녕하세요", None), 5);
        assert_eq!(speech_units("ja", "東京", Some("とうきょう")), 4);
        assert_eq!(speech_units("ja", "ちょっと", None), 3);
        assert_eq!(speech_units("it", "casa", None), 1);
    }

    #[test]
    fn spans_repeats_and_races() {
        assert_eq!(
            speech_span(&[(0, 2000), (1000, 3000), (10000, 11000)]),
            4000
        );
        assert_eq!(speech_span(&[]), 0);
        assert!(repeated_share(&["a", "b", "c", "d"]).abs() < 1e-12);
        assert!((repeated_share(&["a", "a", "a", "b"]) - 0.75).abs() < 1e-12);
        assert!((rushed_share("en", &[0, 10000], &[80, 20]) - 0.5).abs() < 1e-12);
    }

    fn italian() -> Features {
        let mut lines = vec![vec![0, 0, 1], vec![0, -3]];
        let mut starts = vec![0, 1000];
        for i in 0..20 {
            lines.push(vec![1, 1]);
            starts.push(61000 + i * 1000);
        }
        Features {
            language: "it".to_owned(),
            words: vec!["io".to_owned(), "casa".to_owned(), "Roma".to_owned()],
            lines,
            starts,
            speech: 120_000,
            units: 44,
        }
    }

    #[test]
    fn known_words_names_and_the_hardest_minute() {
        let features = italian();
        let learner = Learner {
            known: vec![true, false, false],
            chance: None,
            learning: None,
            characters: Vec::new(),
        };
        let m = measure(&features, &learner).expect("matching learner");
        assert_eq!(m.said, 44);
        assert!((m.known - 3.0 / 44.0).abs() < 1e-12);
        assert_eq!(m.new_words, 1);
        assert!((m.per_minute - 22.0).abs() < 1e-12);
        assert!((m.new_per_minute - 20.5).abs() < 1e-12);
        assert_eq!(m.hardest_minute, Some(0.0));
        let knows_name = Learner {
            known: vec![true, false, true],
            ..learner
        };
        assert_eq!(measure(&features, &knows_name).map(|m| m.said), Some(45));
    }

    #[test]
    fn a_chinese_word_of_known_characters_is_half_known() {
        let features = Features {
            language: "zh".to_owned(),
            words: vec!["学生".to_owned(), "学".to_owned(), "生".to_owned()],
            lines: vec![vec![0, 1, 2]],
            starts: vec![0],
            speech: 60_000,
            units: 4,
        };
        let learner = Learner {
            known: vec![false, true, true],
            chance: None,
            learning: None,
            characters: Vec::new(),
        };
        let m = measure(&features, &learner).expect("matching learner");
        assert!((m.known - 2.5 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn lesson_titles_naming_the_level() {
        assert_eq!(lesson_fit("JLPT N5 grammar in 10 minutes", Some("N5")), 2);
        assert_eq!(
            lesson_fit("Corso di cinese HSK3 lezione 1", Some("HSK 3")),
            2
        );
        assert_eq!(lesson_fit("JLPT N2 listening", Some("N5")), 0);
        assert_eq!(lesson_fit("Japanese for everyone", Some("N5")), 1);
        assert_eq!(lesson_fit("anything", None), 1);
    }

    #[test]
    fn readings_scores_and_steps() {
        let reading = Reading {
            language: "en".to_owned(),
            known: Some(0.96),
            per_minute: 170.0,
            confidence: 100,
            ..Reading::default()
        };
        let d = derive(&reading);
        assert_eq!(d.heard, Some(0.96));
        assert_eq!(d.level, Some(1));
        assert_eq!(d.pace, 1);
        assert!((d.trust - 1.0).abs() < 1e-12);
        let fast = derive(&Reading {
            per_minute: 255.0,
            ..reading.clone()
        });
        assert!(fast.heard < d.heard);
        assert_eq!(fast.pace, 2);
        let short = Candidate {
            reading: reading.clone(),
            seconds: Some(300),
            channel_fit: None,
        };
        let long = Candidate {
            seconds: Some(7200),
            ..Candidate {
                reading,
                seconds: None,
                channel_fit: None,
            }
        };
        assert!(score(Some(1), &short, 0, 0.0, false) > score(Some(1), &long, 0, 0.0, false));
        assert!((felt_step(true, 0) - 0.008).abs() < 1e-12);
        assert!((felt_step(false, 20) - 0.0015).abs() < 1e-12);
        assert_eq!(band(0.97), 1);
    }

    #[test]
    fn requests_name_their_fields_as_dart_does() {
        let step = answer(r#"{"ask": "feltStep", "tooHard": true, "count": 0}"#);
        assert_eq!(step["step"].as_f64(), Some(0.008));
        let near = |cost: bool| {
            answer(&format!(
                r#"{{"ask": "scores", "band": 0, "tier": 1, "shift": 0, "nearCost": {cost},
                    "candidates": [{{"reading": {{"language": "en", "known": 0.9,
                    "perMinute": 170, "hardestMinute": null, "confidence": 100}}}}]}}"#
            ))["scores"][0]
                .as_f64()
        };
        assert!(near(true) < near(false));
    }

    #[test]
    fn a_learner_that_does_not_match_is_refused() {
        let learner = Learner {
            known: vec![true],
            chance: None,
            learning: None,
            characters: Vec::new(),
        };
        assert_eq!(measure(&italian(), &learner), None);
    }
}
