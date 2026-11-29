//! The adaptive vocabulary test: from the answers so far, how able the
//! learner looks (a Rasch model on a grid, with made-up words telling how
//! much of a yes is guessing), which word to ask next, and when to stop.

use serde_json::{Value, json};
use std::ffi::c_char;

use crate::taste::{give, text};

/// Where the ability grid starts and ends, and its step.
const GRID_FROM: f64 = -6.0;
const GRID_TO: f64 = 6.0;
const GRID_STEP: f64 = 0.05;

/// The prior on ability: a normal with this spread.
const PRIOR_SD: f64 = 2.0;

/// The hardest and easiest item difficulty, and the clamp around them.
const B_SPAN: f64 = 2.7;
const B_CLAMP: f64 = 4.0;

/// The false alarm rate's prior is Beta(1, 9).
const FA_PRIOR_YES: f64 = 1.0;
const FA_PRIOR_NO: f64 = 9.0;

/// The test stops when ability is known to within this, after at least
/// [MIN_REAL] real words, or at [MAX_ITEMS] words or [MAX_SECONDS].
const STOP_SD: f64 = 0.5;
const MIN_REAL: usize = 12;
const MAX_ITEMS: usize = 30;
const MAX_SECONDS: f64 = 120.0;

/// One made-up word is asked for every [REAL_PER_MADE] real ones.
const REAL_PER_MADE: usize = 2;

/// Yeses to this share of the made-up words (at least [WARN_MADE] asked)
/// mean the learner guessed.
const WARN_RATE: f64 = 0.40;
const WARN_MADE: usize = 3;

/// One answer: the word's level, whether it is real, and whether the
/// learner said they know it.
#[derive(Clone, Copy, Debug)]
pub struct Answer {
    pub level: u32,
    pub real: bool,
    pub yes: bool,
}

/// Why the test is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Ability is known well enough.
    Enough,
    /// The most words were asked.
    Count,
    /// The time ran out.
    Time,
    /// No real words are left to ask.
    Pool,
}

impl Stop {
    fn name(self) -> &'static str {
        match self {
            Self::Enough => "enough",
            Self::Count => "count",
            Self::Time => "time",
            Self::Pool => "pool",
        }
    }
}

/// Where the test stands and what comes next.
#[derive(Clone, Debug)]
pub struct Step {
    pub theta: f64,
    pub sd: f64,
    /// The false alarm rate used for guessing.
    pub guess: f64,
    pub stop: Option<Stop>,
    /// The index in the pool of the real word to ask, when the next is a real one.
    pub next: Option<usize>,
    /// The next word is a made-up one, of about [made_level].
    pub made: bool,
    pub made_level: u32,
    /// The highest level with at least an even chance of being known; 0 for none.
    pub level: u32,
    /// The chance of knowing each level, from 1.
    pub known: Vec<f64>,
    /// The LexTALE score, 0 to 100: 50 · (hits + 1 − false alarms).
    pub score: f64,
    /// The made-up words answered yes, as a share.
    pub false_alarms: f64,
    pub warn: bool,
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// How hard a word of [level] is on the ability scale, for levels 1 to [top].
pub fn difficulty(level: u32, top: u32) -> f64 {
    if top <= 1 {
        return 0.0;
    }
    let at = f64::from(level.clamp(1, top) - 1) / f64::from(top - 1);
    (-B_SPAN + 2.0 * B_SPAN * at).clamp(-B_CLAMP, B_CLAMP)
}

/// The chance of a yes to a real word of difficulty [b] from ability [theta], with [guess] of
/// the yeses blind.
fn p_yes(theta: f64, b: f64, guess: f64) -> f64 {
    guess + (1.0 - guess) * sigmoid(theta - b)
}

/// How much one real word tells about ability at [theta].
fn information(theta: f64, b: f64, guess: f64) -> f64 {
    let s = sigmoid(theta - b);
    let p = p_yes(theta, b, guess);
    let slope = (1.0 - guess) * s * (1.0 - s);
    slope * slope / (p * (1.0 - p)).max(1e-12)
}

/// The false alarm rate: the mean of its posterior given the made-up words answered.
fn false_alarm_rate(answers: &[Answer]) -> f64 {
    let made = answers.iter().filter(|a| !a.real);
    let (yes, all) = made.fold((0.0, 0.0), |(y, n), a| {
        (y + f64::from(u8::from(a.yes)), n + 1.0)
    });
    (FA_PRIOR_YES + yes) / (FA_PRIOR_YES + FA_PRIOR_NO + all)
}

/// The mean and spread of ability after [answers], on the grid.
fn posterior(answers: &[Answer], top: u32, guess: f64) -> (f64, f64) {
    let points = ((GRID_TO - GRID_FROM) / GRID_STEP).round() as usize + 1;
    let thetas: Vec<f64> = (0..points)
        .map(|i| GRID_FROM + GRID_STEP * i as f64)
        .collect();
    let logs: Vec<f64> = thetas
        .iter()
        .map(|&t| {
            let mut log = -0.5 * (t / PRIOR_SD).powi(2);
            for a in answers.iter().filter(|a| a.real) {
                let p = p_yes(t, difficulty(a.level, top), guess).clamp(1e-9, 1.0 - 1e-9);
                log += if a.yes { p.ln() } else { (1.0 - p).ln() };
            }
            log
        })
        .collect();
    let top_log = logs.iter().copied().fold(f64::MIN, f64::max);
    let weights: Vec<f64> = logs.iter().map(|l| (l - top_log).exp()).collect();
    let total: f64 = weights.iter().sum();
    let mean = thetas.iter().zip(&weights).map(|(t, w)| t * w).sum::<f64>() / total;
    let var = thetas
        .iter()
        .zip(&weights)
        .map(|(t, w)| (t - mean).powi(2) * w)
        .sum::<f64>()
        / total;
    (mean, var.sqrt())
}

/// The state after [answers] and what to ask next from [pool], the levels of the real words not
/// asked yet, after [seconds] of the test; [top] is the highest level.
pub fn step(answers: &[Answer], pool: &[u32], top: u32, seconds: f64) -> Step {
    step_with(answers, pool, top, seconds, true)
}

/// [step] when made-up words are left to ask only if [made_left].
pub fn step_with(
    answers: &[Answer],
    pool: &[u32],
    top: u32,
    seconds: f64,
    made_left: bool,
) -> Step {
    let top = top.max(1);
    let guess = false_alarm_rate(answers);
    let (theta, sd) = posterior(answers, top, guess);
    let reals = answers.iter().filter(|a| a.real).count();
    let made = answers.len() - reals;
    let stop = if answers.len() >= MAX_ITEMS {
        Some(Stop::Count)
    } else if seconds >= MAX_SECONDS {
        Some(Stop::Time)
    } else if reals >= MIN_REAL && sd <= STOP_SD {
        Some(Stop::Enough)
    } else if pool.is_empty() {
        Some(Stop::Pool)
    } else {
        None
    };
    let ask_made = made_left && (made + 1) * REAL_PER_MADE <= reals;
    let mut next = None;
    if stop.is_none() && !ask_made {
        let mut best = f64::MIN;
        for (i, &level) in pool.iter().enumerate() {
            let info = information(theta, difficulty(level, top), guess);
            if info > best + 1e-12 {
                best = info;
                next = Some(i);
            }
        }
    }
    let known: Vec<f64> = (1..=top)
        .map(|l| sigmoid(theta - difficulty(l, top)))
        .collect();
    let level = known
        .iter()
        .rposition(|&p| p >= 0.5)
        .map_or(0, |i| i as u32 + 1);
    let real_yes = answers.iter().filter(|a| a.real && a.yes).count();
    let made_yes = answers.iter().filter(|a| !a.real && a.yes).count();
    let hits = if reals == 0 {
        0.0
    } else {
        real_yes as f64 / reals as f64
    };
    let false_alarms = if made == 0 {
        0.0
    } else {
        made_yes as f64 / made as f64
    };
    // The level whose difficulty is nearest ability.
    let made_level = (1..=top)
        .min_by(|&a, &b| {
            (difficulty(a, top) - theta)
                .abs()
                .total_cmp(&(difficulty(b, top) - theta).abs())
        })
        .unwrap_or(1);
    Step {
        theta,
        sd,
        guess,
        stop,
        next,
        made: stop.is_none() && ask_made,
        made_level,
        level,
        known,
        score: (50.0 * (hits + 1.0 - false_alarms)).clamp(0.0, 100.0),
        false_alarms,
        warn: made >= WARN_MADE && false_alarms >= WARN_RATE,
    }
}

fn answer_of(value: &Value) -> Option<Answer> {
    let a = value.as_array()?;
    Some(Answer {
        level: u32::try_from(a.first()?.as_u64()?).ok()?,
        real: a.get(1)?.as_bool()?,
        yes: a.get(2)?.as_bool()?,
    })
}

fn json_of(step: &Step) -> Value {
    json!({
        "done": step.stop.is_some(),
        "reason": step.stop.map(Stop::name),
        "next": step.next,
        "made": step.made,
        "madeLevel": step.made_level,
        "level": step.level,
        "known": step.known,
        "score": step.score,
        "falseAlarms": step.false_alarms,
        "warn": step.warn,
        "theta": step.theta,
        "sd": step.sd,
        "guess": step.guess,
    })
}

/// [step] for Dart, from `{answers: [[level, real, yes], …], pool: [level, …], top, seconds}` and
/// `madeLeft: false` when no made-up word is left to ask.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_level_cat(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let input: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or(Value::Null);
    let list = |key: &str| {
        input
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let answers: Vec<Answer> = list("answers").iter().filter_map(answer_of).collect();
    let pool: Vec<u32> = list("pool")
        .iter()
        .filter_map(|v| v.as_u64().and_then(|l| u32::try_from(l).ok()))
        .collect();
    let top = input
        .get("top")
        .and_then(Value::as_u64)
        .map_or(9, |t| t.min(99) as u32);
    let seconds = input.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);
    let made_left = input
        .get("madeLeft")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    give(json_of(&step_with(&answers, &pool, top, seconds, made_left)).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic random source.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// A learner of ability [theta] who says yes to a made-up word with chance [alarm]; with
    /// [noisy] false its yeses to real words are certain where ability is above difficulty.
    fn run(theta: f64, alarm: f64, noisy: bool, seed: u64) -> (Vec<Answer>, Step) {
        let mut dice = Dice(seed);
        let mut pool: Vec<u32> = (1..=9).flat_map(|l| [l; 12]).collect();
        let mut answers = Vec::new();
        let mut now = step(&answers, &pool, 9, 0.0);
        while now.stop.is_none() {
            let answer = if now.made {
                Answer {
                    level: now.made_level,
                    real: false,
                    yes: dice.next() < alarm,
                }
            } else {
                let i = now.next.expect("a real word is asked");
                let level = pool.remove(i);
                let b = difficulty(level, 9);
                let yes = if noisy {
                    dice.next() < sigmoid(theta - b)
                } else {
                    theta >= b
                };
                Answer {
                    level,
                    real: true,
                    yes,
                }
            };
            answers.push(answer);
            now = step(&answers, &pool, 9, answers.len() as f64 * 3.0);
        }
        (answers, now)
    }

    #[test]
    fn difficulty_spans_the_scale() {
        assert!((difficulty(1, 9) + 2.7).abs() < 1e-9);
        assert!((difficulty(9, 9) - 2.7).abs() < 1e-9);
        assert!(difficulty(5, 9).abs() < 1e-9);
        assert!((difficulty(4, 6) - 0.54).abs() < 1e-9);
        assert_eq!(difficulty(1, 1), 0.0);
    }

    #[test]
    fn a_new_test_asks_a_real_word_and_knows_nothing() {
        let s = step(&[], &[1, 5, 9], 9, 0.0);
        assert!(s.stop.is_none());
        assert!(!s.made);
        assert_eq!(s.next, Some(1), "the middle word tells most at ability 0");
        assert!(s.theta.abs() < 1e-6);
        assert!((s.sd - PRIOR_SD).abs() < 0.05);
    }

    #[test]
    fn the_guess_rate_starts_weak() {
        assert!((false_alarm_rate(&[]) - 0.1).abs() < 1e-9);
        let yes = Answer {
            level: 1,
            real: false,
            yes: true,
        };
        let no = Answer {
            level: 1,
            real: false,
            yes: false,
        };
        assert!((false_alarm_rate(&[yes; 5]) - 6.0 / 15.0).abs() < 1e-9);
        assert!((false_alarm_rate(&[no; 10]) - 1.0 / 20.0).abs() < 1e-9);
    }

    #[test]
    fn made_up_words_come_one_in_three() {
        let (answers, _) = run(0.5, 0.0, true, 7);
        let made = answers.iter().filter(|a| !a.real).count();
        let reals = answers.len() - made;
        assert!(
            made * 2 <= reals && (made + 1) * 2 >= reals,
            "{reals} real, {made} made-up"
        );
        assert!(answers[0].real && answers[1].real);
        assert!(!answers[2].real);
    }

    #[test]
    fn learners_of_several_abilities_land_near_their_level() {
        for theta in [-2.4, -1.0, 0.0, 1.0, 2.4] {
            let (answers, end) = run(theta, 0.0, false, 3);
            let truth = (1..=9)
                .rev()
                .find(|&l| difficulty(l, 9) <= theta)
                .unwrap_or(0);
            assert!(
                end.level.abs_diff(truth) <= 1,
                "ability {theta}: level {} for {truth} after {} words",
                end.level,
                answers.len()
            );
            assert!(answers.len() <= MAX_ITEMS);
            assert!(
                (end.theta - theta).abs() < 1.0,
                "ability {theta}: estimated {}",
                end.theta
            );
            assert!(!end.warn);
        }
    }

    #[test]
    fn noisy_learners_are_found_too() {
        for (theta, seed) in [(-1.5, 11), (0.0, 12), (1.5, 13)] {
            let (_, end) = run(theta, 0.05, true, seed);
            assert!(
                (end.theta - theta).abs() < 1.3,
                "ability {theta}: estimated {}",
                end.theta
            );
        }
    }

    #[test]
    fn a_clear_learner_stops_early() {
        let (answers, end) = run(0.3, 0.0, false, 5);
        assert_eq!(end.stop, Some(Stop::Enough));
        assert!(end.sd <= STOP_SD);
        assert!(answers.iter().filter(|a| a.real).count() >= MIN_REAL);
        assert!(answers.len() < MAX_ITEMS);
    }

    #[test]
    fn it_does_not_stop_on_sureness_before_twelve_real_words() {
        let answers: Vec<Answer> = (0..11)
            .map(|i| Answer {
                level: 1 + (i % 2) * 8,
                real: true,
                yes: i % 2 == 0,
            })
            .collect();
        let s = step(&answers, &[5; 5], 9, 10.0);
        assert_ne!(s.stop, Some(Stop::Enough));
    }

    #[test]
    fn it_stops_at_thirty_words_and_at_two_minutes() {
        let answers: Vec<Answer> = (0..30)
            .map(|i| Answer {
                level: 5,
                real: i % 3 != 2,
                yes: i % 2 == 0,
            })
            .collect();
        assert_eq!(step(&answers, &[5; 9], 9, 10.0).stop, Some(Stop::Count));
        assert_eq!(
            step(&answers[..4], &[5; 9], 9, 120.0).stop,
            Some(Stop::Time)
        );
        assert_eq!(step(&answers[..4], &[5; 9], 9, 119.0).stop, None);
        assert_eq!(step(&answers[..4], &[], 9, 1.0).stop, Some(Stop::Pool));
    }

    #[test]
    fn yeses_to_made_up_words_warn() {
        let (answers, end) = run(0.0, 0.9, false, 21);
        assert!(end.warn, "false alarms {}", end.false_alarms);
        assert!(end.guess > 0.3);
        assert!(answers.iter().any(|a| !a.real && a.yes));
    }

    #[test]
    fn a_guess_rate_makes_a_yes_to_a_hard_word_say_less() {
        let yes_hard = [Answer {
            level: 9,
            real: true,
            yes: true,
        }; 3];
        let honest = step(&yes_hard, &[5; 4], 9, 0.0);
        let mut guessing = yes_hard.to_vec();
        guessing.extend(
            [Answer {
                level: 5,
                real: false,
                yes: true,
            }; 4],
        );
        let guessed = step(&guessing, &[5; 4], 9, 0.0);
        assert!(
            guessed.theta < honest.theta,
            "{} vs {}",
            guessed.theta,
            honest.theta
        );
        assert!(guessed.score < honest.score);
    }

    #[test]
    fn the_quality_score_is_lextale_like() {
        let mut answers = vec![
            Answer {
                level: 3,
                real: true,
                yes: true
            };
            4
        ];
        answers.extend(
            [Answer {
                level: 3,
                real: false,
                yes: false,
            }; 2],
        );
        assert!((step(&answers, &[3], 9, 0.0).score - 100.0).abs() < 1e-9);
        answers.extend(
            [Answer {
                level: 3,
                real: false,
                yes: true,
            }; 2],
        );
        // Hits 1, false alarms 2 of 4.
        assert!((step(&answers, &[3], 9, 0.0).score - 75.0).abs() < 1e-9);
    }

    #[test]
    fn json_in_and_out() {
        let input = json!({
            "answers": [[5, true, true], [7, true, false], [5, false, false]],
            "pool": [3, 5, 7],
            "top": 9,
            "seconds": 12.0,
        })
        .to_string();
        // SAFETY: `input` is UTF-8 of the length passed.
        let ptr = unsafe { lumtub_level_cat(input.as_ptr(), input.len()) };
        // SAFETY: `ptr` was just made by `give`, so it is a CString's raw pointer.
        let answer = unsafe { std::ffi::CString::from_raw(ptr) }
            .into_string()
            .expect("UTF-8");
        let value: Value = serde_json::from_str(&answer).expect("JSON");
        assert_eq!(value["done"], false);
        assert!(value["next"].is_u64());
        assert_eq!(value["known"].as_array().map(Vec::len), Some(9));
    }
}
