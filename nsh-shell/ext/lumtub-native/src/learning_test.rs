//! The level test (lib/learning/level_test.dart, lib/ui/learning/level_test_page.dart):
//! an adaptive vocabulary test whose maths is the core's `level_cat`, over
//! the items a language's `<lang>-leveltest.tsv.gz` on the learning
//! release holds, kept under `data/learn/level-test`.

use std::collections::HashSet;
use std::io::Read;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Instant;

use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::learning::{RELEASE, fetch_to, signed_sums, state};
use crate::learning_card::save_learner;
use crate::learning_store::{Known, now_ms};
use crate::wander::core;

/// The languages the test is made for, in the order offered.
const LANGUAGES: [&str; 10] = ["en", "zh", "ja", "ko", "es", "fr", "de", "it", "pt", "ru"];
/// The most words a test asks.
const MAX_WORDS: usize = 30;

#[derive(Clone)]
struct Item {
    real: bool,
    level: u32,
    text: String,
    traditional: Option<String>,
}

struct Session {
    language: String,
    items: Vec<Item>,
    top: u32,
    answers: Vec<(usize, bool)>,
    current: Option<usize>,
    last_real: Option<usize>,
    step: Value,
    started: Instant,
    seed: u64,
}

static SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(Mutex::default);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads a `<lang>-leveltest.tsv.gz` text: `w|n<TAB>level<TAB>text[<TAB>traditional]`.
fn parse(text: &str) -> Vec<Item> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 3 || !matches!(parts[0], "w" | "n") {
                return None;
            }
            let level: u32 = parts[1].parse().ok()?;
            let word = parts[2].trim();
            if !(1..=9).contains(&level) || word.is_empty() || word.chars().count() > 40 {
                return None;
            }
            Some(Item {
                real: parts[0] == "w",
                level,
                text: word.to_owned(),
                traditional: parts
                    .get(3)
                    .map(|t| t.trim().to_owned())
                    .filter(|t| !t.is_empty()),
            })
        })
        .collect()
}

/// Whether there is enough to draw a test from.
fn usable(items: &[Item]) -> bool {
    let mut levels: Vec<u32> = items.iter().filter(|i| i.real).map(|i| i.level).collect();
    levels.sort_unstable();
    levels.dedup();
    levels.len() >= 3
        && levels
            .iter()
            .all(|l| items.iter().filter(|i| i.real && i.level == *l).count() >= 4)
        && items.iter().any(|i| !i.real)
}

/// What a word looks like at a glance: its script in Japanese, its
/// length elsewhere.
fn shape_of(language: &str, word: &str) -> String {
    match language {
        "zh" => String::new(),
        "ja" => if word.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) {
            "kanji"
        } else {
            "kana"
        }
        .to_owned(),
        "ko" => word.chars().count().to_string(),
        _ => match word.chars().count() {
            0..=4 => "s",
            5..=6 => "m",
            7..=8 => "l",
            _ => "xl",
        }
        .to_owned(),
    }
}

impl Session {
    fn han(&self) -> bool {
        matches!(self.language.as_str(), "zh" | "ja")
    }

    fn shuffle(&mut self, list: &mut [usize]) {
        for i in (1..list.len()).rev() {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            list.swap(i, (self.seed % (i as u64 + 1)) as usize);
        }
    }

    fn advance(&mut self) {
        let used: HashSet<char> = if self.han() {
            self.answers
                .iter()
                .flat_map(|(i, _)| self.items[*i].text.chars())
                .filter(|c| *c >= '\u{4e00}')
                .collect()
        } else {
            HashSet::new()
        };
        let asked: HashSet<usize> = self.answers.iter().map(|(i, _)| *i).collect();
        let fresh = |s: &Session, i: usize| {
            !s.han()
                || s.items[i]
                    .text
                    .chars()
                    .all(|c| c < '\u{4e00}' || !used.contains(&c))
        };
        let (mut reals, mut made): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
        for i in 0..self.items.len() {
            if asked.contains(&i) || !fresh(self, i) {
                continue;
            }
            if self.items[i].real {
                reals.push(i);
            } else {
                made.push(i);
            }
        }
        self.shuffle(&mut reals);
        self.shuffle(&mut made);
        let answers: Vec<Value> = self
            .answers
            .iter()
            .map(|(i, yes)| json!([self.items[*i].level, self.items[*i].real, yes]))
            .collect();
        self.step = core(
            lumtub_learning::level_cat::lumtub_level_cat,
            &json!({"answers": answers,
                "pool": reals.iter().map(|i| self.items[*i].level).collect::<Vec<_>>(),
                "top": self.top, "seconds": self.started.elapsed().as_secs_f64(),
                "madeLeft": !made.is_empty()}),
        );
        if self.step["done"] != json!(false) {
            self.current = None;
            return;
        }
        if self.step["made"] == json!(true) {
            let level = self.step["madeLevel"].as_i64().unwrap_or(1);
            let shape = self
                .last_real
                .map(|i| shape_of(&self.language, &self.items[i].text));
            let cost = |i: &usize| {
                (i64::from(self.items[*i].level) - level).abs() * 2
                    + i64::from(
                        shape
                            .as_ref()
                            .is_some_and(|s| *s != shape_of(&self.language, &self.items[*i].text)),
                    )
            };
            self.current = made.iter().copied().min_by_key(cost);
            return;
        }
        self.current = self.step["next"]
            .as_u64()
            .and_then(|n| reals.get(n as usize).copied());
        self.last_real = self.current.or(self.last_real);
    }
}

/// How a test stands.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct TestView {
    /// The word to ask; empty when the test is over.
    pub word: String,
    pub traditional: String,
    pub done: bool,
    /// How far along, 0 to 1.
    pub progress: f64,
    pub answered: f64,
    /// The highest level probably known, 0 for none.
    pub level: f64,
    /// The chance of knowing each level, from the first, with its level.
    pub known: Vec<f64>,
    pub levels: Vec<f64>,
    /// 0 to 1: yeses to real words minus yeses to made-up ones.
    pub score: f64,
    pub false_alarms: f64,
    pub unreliable: bool,
    /// The language's made-up words are not yet checked by native speakers.
    pub beta: bool,
}

fn view(s: &Session) -> TestView {
    let mut levels: Vec<u32> = s.items.iter().filter(|i| i.real).map(|i| i.level).collect();
    levels.sort_unstable();
    levels.dedup();
    let known: Vec<f64> = s.step["known"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let item = s.current.map(|i| &s.items[i]);
    TestView {
        word: item.map_or_else(String::new, |i| i.text.clone()),
        traditional: item.and_then(|i| i.traditional.clone()).unwrap_or_default(),
        done: item.is_none(),
        progress: (s.answers.len() as f64 / MAX_WORDS as f64).min(1.0),
        answered: s.answers.len() as f64,
        level: s.step["level"].as_f64().unwrap_or(0.0),
        levels: levels
            .into_iter()
            .filter(|l| (*l as usize) <= known.len())
            .map(f64::from)
            .collect(),
        known,
        score: (s.step["score"].as_f64().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0),
        false_alarms: s.step["falseAlarms"].as_f64().unwrap_or(0.0),
        unreliable: s.step["warn"] == json!(true),
        beta: s.language != "zh",
    }
}

/// The items kept for `language`, read from its file.
fn read_bank(path: &std::path::Path) -> Option<Vec<Item>> {
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).ok()?)
        .take(16 << 20)
        .read_to_string(&mut text)
        .ok()?;
    Some(parse(&text)).filter(|items| usable(items))
}

/// Fetches `language`'s items, checked against the signed list, and keeps
/// them; offline the copy kept serves.
async fn fetch_bank(language: &str, path: &std::path::Path) -> Result<(), String> {
    let name = format!("{language}-leveltest.tsv.gz");
    let sums = signed_sums().await?;
    let expected = sums.of(&name).ok_or("not published")?;
    if let Ok(kept) = std::fs::read(path)
        && crate::learning_license::hex(&sha2::Sha256::digest(&kept)) == expected
    {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(|e| e.to_string())?;
    fetch_to(&format!("{RELEASE}/{name}"), path, &expected, Some(4 << 20)).await
}

use sha2::Digest;

/// The adaptive vocabulary test that finds a level.
#[module]
pub struct LevelTest;

#[module]
impl LevelTest {
    /// The languages the test is made for, those with a dictionary here first.
    pub fn languages() -> Vec<String> {
        let s = state();
        let here = |l: &str| {
            crate::learning::pack_at(l)
                .is_some_and(|at| s.packs[at].state != crate::learning::PackState::Missing)
        };
        let (with, without): (Vec<&str>, Vec<&str>) = LANGUAGES.iter().partition(|l| here(l));
        with.into_iter().chain(without).map(str::to_owned).collect()
    }

    /// Fetches `language`'s test and starts it; false when it cannot be had.
    pub async fn load(language: String) -> bool {
        if !LANGUAGES.contains(&language.as_str()) {
            return false;
        }
        let path = state()
            .root
            .join("data")
            .join("learn")
            .join("level-test")
            .join(format!("{language}-leveltest.tsv.gz"));
        let (file, name) = (path.clone(), language.clone());
        let fetched = http::runtime()
            .spawn(async move { fetch_bank(&name, &file).await })
            .await;
        if let Ok(Err(e)) | Err(e) = fetched.map_err(|e| e.to_string()) {
            crate::app_warn!("Could not fetch the {language} level test: {e}");
        }
        let Some(items) = read_bank(&path) else {
            return false;
        };
        let top = items.iter().map(|i| i.level).max().unwrap_or(1);
        *session() = Some(Session {
            language,
            items,
            top,
            answers: Vec::new(),
            current: None,
            last_real: None,
            step: Value::Null,
            started: Instant::now(),
            seed: now_ms() as u64 | 1,
        });
        true
    }

    /// Starts the test again from its first word.
    pub fn start() -> TestView {
        let mut guard = session();
        let Some(s) = guard.as_mut() else {
            return TestView {
                done: true,
                ..TestView::default()
            };
        };
        s.answers.clear();
        s.last_real = None;
        s.started = Instant::now();
        s.advance();
        view(s)
    }

    /// Answers the word asked; the learner model hears each real word's
    /// answer when the test is over.
    pub fn answer(yes: bool) -> TestView {
        let mut guard = session();
        let Some(s) = guard.as_mut() else {
            return TestView::default();
        };
        if let Some(at) = s.current {
            s.answers.push((at, yes));
            s.advance();
            if s.current.is_none() {
                let mut learning = state();
                for (i, said) in &s.answers {
                    let item = &s.items[*i];
                    if item.real {
                        let key = Known::key_of(&s.language, &item.text);
                        let sign = if *said { "testYes" } else { "testNo" };
                        learning.learner.note(&key, sign, Some("read"));
                    }
                }
                save_learner(&learning);
                learning.changed();
            }
        }
        view(s)
    }

    /// Takes the last answer back and asks that word again.
    pub fn back() -> TestView {
        let mut guard = session();
        let Some(s) = guard.as_mut() else {
            return TestView::default();
        };
        if let Some((at, _)) = s.answers.pop() {
            s.current = Some(at);
        }
        view(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank() -> Vec<Item> {
        let mut text = String::new();
        for level in 1..=5 {
            for n in 0..6 {
                text.push_str(&format!("w\t{level}\treal{level}x{n}\n"));
            }
            text.push_str(&format!("n\t{level}\tmade{level}\n"));
        }
        parse(&text)
    }

    #[test]
    fn the_items_are_read_and_a_thin_bank_is_refused() {
        let items = bank();
        assert_eq!(items.len(), 35);
        assert!(usable(&items));
        assert!(!usable(&items[..10]));
        let odd = parse("# c\nw\t0\tbad\nw\t2\t\nx\t1\ty\nw\t3\t字\t字\u{7e41}\n");
        assert_eq!(odd.len(), 1);
        assert_eq!(odd[0].traditional.as_deref(), Some("字\u{7e41}"));
    }

    #[test]
    fn a_test_that_knows_everything_ends_high_and_one_that_guesses_is_doubted() {
        let run = |said: &dyn Fn(&Item) -> bool| {
            let items = bank();
            let mut s = Session {
                language: "en".into(),
                top: 5,
                items,
                answers: Vec::new(),
                current: None,
                last_real: None,
                step: Value::Null,
                started: Instant::now(),
                seed: 7,
            };
            s.advance();
            let mut guard = 0;
            while let Some(at) = s.current {
                let yes = said(&s.items[at]);
                s.answers.push((at, yes));
                s.advance();
                guard += 1;
                assert!(guard <= MAX_WORDS);
            }
            view(&s)
        };
        let honest = run(&|i| i.real);
        assert!(honest.done && honest.level >= 4.0, "{honest:?}");
        assert!(!honest.unreliable);
        let nothing = run(&|_| false);
        assert!(nothing.level <= 1.0, "{nothing:?}");
        let guesser = run(&|_| true);
        assert!(guesser.unreliable, "{guesser:?}");
    }

    #[test]
    fn words_are_shaped_by_script_or_length() {
        assert_eq!(shape_of("ja", "食べる"), "kanji");
        assert_eq!(shape_of("ja", "たべる"), "kana");
        assert_eq!(shape_of("en", "cat"), "s");
        assert_eq!(shape_of("en", "elephants!"), "xl");
        assert_eq!(shape_of("zh", "你"), "");
    }
}
