//! 本视频重点字幕: the few lines of a video most worth studying closely.
//!
//! Each line gets a value for a learner: best is one new word among words
//! they know (i+1), then a word they are learning met again; a line with
//! more new words than that is left for later. New words said often in the
//! video count more, and a line of three to seven seconds is easiest to
//! play again and say along. The picks then go by maximal marginal
//! relevance (Carbonell and Goldstein 1998): each next line is the one
//! whose value, less its likeness to the lines already picked, is
//! highest, so the picks do not all teach the same word. Likeness is the
//! Jaccard overlap of the words that make the lines worth it, plus 0.25
//! for lines less than 15 s apart, so the picks spread over the video.
//!
//! Following GDEX (Kilgarriff et al. 2008), shortened for listening, a
//! line must be of a size to learn from: 5 to 18 words where words are
//! spaced, 10 to 35 characters where they are not, said in 2 to 12 s
//! (3 to 7 best); all its other words known or being learnt, so at most
//! one is new (95 % of the rest known); lines marked as noise ([Music], ♪) are left out,
//! and a line opening on a pronoun that points outside it (this, that,
//! it, they…) is worth less on its own.

use std::collections::{HashMap, HashSet};

/// How much the value of a line counts against its likeness to the picks.
const LAMBDA: f64 = 0.7;

/// Lines closer than this count as alike, for spreading the picks.
const NEAR_MS: i64 = 15_000;
const NEAR: f64 = 0.25;

/// Openings that need the line before to be understood.
const POINTING: [&str; 12] = [
    "this", "that", "it", "they", "these", "those", "he", "she", "him", "her", "them", "there",
];

/// The lines picked from, by their words and, when known, their times.
pub struct Line<'a> {
    pub words: &'a [String],
    /// Start and end in milliseconds.
    pub span: Option<(i64, i64)>,
    /// A sound marked in the text rather than speech.
    pub noise: bool,
}

/// Up to [most] indexes into [lines], in the order they are said.
/// O(n·most) for n lines.
pub fn key_lines(
    lines: &[Line],
    known: &HashSet<&str>,
    learning: &HashSet<&str>,
    spaced: bool,
    most: usize,
) -> Vec<usize> {
    if most == 0 {
        return Vec::new();
    }
    let mut said: HashMap<&str, usize> = HashMap::new();
    for line in lines {
        for w in line.words {
            if !known.contains(w.as_str()) {
                *said.entry(w.as_str()).or_default() += 1;
            }
        }
    }
    let often = said.values().copied().max().unwrap_or(1).max(1) as f64;
    // Each line's value and the words that make it worth it.
    let mut candidates: Vec<(usize, f64, HashSet<&str>)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let size = if spaced {
            line.words.len()
        } else {
            line.words.iter().map(|w| w.chars().count()).sum()
        };
        let fits = if spaced {
            (5..=18).contains(&size)
        } else {
            (10..=35).contains(&size)
        };
        if line.noise || !fits {
            continue;
        }
        let fresh: HashSet<&str> = line
            .words
            .iter()
            .map(String::as_str)
            .filter(|w| !known.contains(w) && !learning.contains(w))
            .collect();
        let again: HashSet<&str> = line
            .words
            .iter()
            .map(String::as_str)
            .filter(|w| learning.contains(w))
            .collect();
        let mut value = match fresh.len() {
            0 if again.is_empty() => continue,
            0 => 0.7,
            1 => 1.0,
            _ => continue,
        };
        value += 0.15 * again.len().min(2) as f64;
        if spaced && POINTING.contains(&line.words[0].as_str()) {
            value *= 0.8;
        }
        let frequency = fresh
            .iter()
            .map(|w| ((said.get(w).copied().unwrap_or(1) + 1) as f64).ln())
            .fold(0.0, f64::max);
        value += 0.4 * frequency / (often + 1.0).ln();
        if let Some((start, end)) = line.span {
            let seconds = (end - start) as f64 / 1000.0;
            if !(2.0..=12.0).contains(&seconds) {
                continue;
            }
            if !(3.0..=7.0).contains(&seconds) {
                value *= 0.75;
            }
        }
        let mut words = fresh;
        words.extend(again);
        candidates.push((i, value, words));
    }
    let mut picked: Vec<usize> = Vec::new();
    let mut likeness = vec![0.0f64; candidates.len()];
    let mut taken = vec![false; candidates.len()];
    for _ in 0..most.min(candidates.len()) {
        let mut best: Option<(usize, f64)> = None;
        for (c, (_, value, _)) in candidates.iter().enumerate() {
            if taken[c] {
                continue;
            }
            let score = LAMBDA * value - (1.0 - LAMBDA) * likeness[c];
            if best.is_none_or(|(_, b)| score > b) {
                best = Some((c, score));
            }
        }
        let Some((c, _)) = best else { break };
        taken[c] = true;
        picked.push(candidates[c].0);
        let (at, _, chosen) = &candidates[c];
        let when = lines[*at].span;
        for (o, (other, _, words)) in candidates.iter().enumerate() {
            if !taken[o] {
                let near = match (when, lines[*other].span) {
                    (Some((a, _)), Some((b, _))) if (a - b).abs() < NEAR_MS => NEAR,
                    _ => 0.0,
                };
                likeness[o] = likeness[o].max(jaccard(chosen, words) + near);
            }
        }
    }
    picked.sort_unstable();
    picked
}

fn jaccard(a: &HashSet<&str>, b: &HashSet<&str>) -> f64 {
    let shared = a.intersection(b).count();
    let all = a.len() + b.len() - shared;
    if all == 0 {
        0.0
    } else {
        shared as f64 / all as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn one_new_word_first_and_not_the_same_word_twice() {
        let lines = [
            line(&["i", "really", "do", "like", "red", "apples"]),
            line(&["i", "really", "do", "like", "red", "apples", "too"]),
            line(&["you", "really", "do", "like", "red", "pears"]),
            line(&["zork", "blip", "quux", "frob", "zap", "zip"]),
            line(&["hi"]),
        ];
        let lines: Vec<Line> = lines
            .iter()
            .enumerate()
            .map(|(i, w)| Line {
                words: w,
                span: Some((i as i64 * 60_000, i as i64 * 60_000 + 4000)),
                noise: false,
            })
            .collect();
        let known: HashSet<&str> = ["i", "really", "do", "like", "red", "you", "too"]
            .into_iter()
            .collect();
        let picks = key_lines(&lines, &known, &HashSet::new(), true, 2);
        // 'apples' and 'pears' rather than 'apples' twice.
        assert_eq!(picks.len(), 2);
        assert!(picks.contains(&2));
        assert!(picks.contains(&0) || picks.contains(&1));
        assert!(!picks.contains(&4));
    }

    #[test]
    fn learning_words_count_and_order_is_kept() {
        let lines = [
            line(&["我们", "今天", "一起", "学习", "中文"]),
            line(&["我们", "今天", "一起", "学习", "日文"]),
            line(&["我们", "今天", "一起", "学习", "法文"]),
            line(&["音乐", "音乐", "音乐", "音乐", "音乐"]),
        ];
        let lines: Vec<Line> = lines
            .iter()
            .enumerate()
            .map(|(i, w)| Line {
                words: w,
                span: None,
                noise: i == 3,
            })
            .collect();
        let known: HashSet<&str> = ["我们", "今天", "一起", "学习"].into_iter().collect();
        let learning: HashSet<&str> = ["法文"].into_iter().collect();
        assert_eq!(
            key_lines(&lines, &known, &learning, false, 4),
            vec![0, 1, 2]
        );
        assert_eq!(
            key_lines(&lines, &known, &learning, false, 0),
            Vec::<usize>::new()
        );
    }
}
