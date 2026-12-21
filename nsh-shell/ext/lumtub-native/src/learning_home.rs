//! What the learning pages work out from the pack's state
//! (lib/learning/review.dart `reviewIntervalLabel`, lib/ui/learning): the
//! language they speak of, the learner's level in it, how long until a card
//! comes back and the video a word was heard in.

use std::collections::BTreeMap;

use nsh_core::prelude::*;

use crate::learning::{PackState, pack_at, state};
use crate::learning_entries::{BEYOND, ENGLISH_LEVELS};
use crate::learning_test::LevelTest;
use crate::learning_text::level_scale;
use crate::search::VideoSummary;

/// The first language of `languages`, those the test is made for, in which
/// the learner has a level, else the first with a dictionary, else the one
/// the interface is not in (`_defaultLevelLanguage`).
fn first_language(
    languages: &[String],
    level: impl Fn(&str) -> bool,
    ready: impl Fn(&str) -> bool,
    chinese: bool,
) -> String {
    languages
        .iter()
        .find(|l| level(l))
        .or_else(|| languages.iter().find(|l| ready(l)))
        .cloned()
        .unwrap_or_else(|| if chinese { "en" } else { "es" }.to_owned())
}

/// The learner's level in `language`, none when unset (English: an index of
/// its levels, others from 1).
fn level(english: Option<i64>, levels: &BTreeMap<String, i64>, language: &str) -> Option<i64> {
    if language == "en" {
        english.filter(|&at| at >= 0)
    } else {
        levels.get(language).copied().filter(|&level| level >= 1)
    }
}

/// The name of a level: the CEFR step in English, else its place on the
/// language's scale (`EnglishLevel.cefr`).
fn named(language: &str, level: i64) -> Option<&'static str> {
    let level = usize::try_from(level).ok()?;
    if language == "en" {
        ENGLISH_LEVELS[..BEYOND].get(level).map(|l| l.2)
    } else {
        level_scale(language)?.0.get(level.checked_sub(1)?).copied()
    }
}

/// How long until a card comes back, for the words to say it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Interval {
    /// `min`, `h`, `d`, `mo` or `y`.
    pub unit: String,
    pub amount: String,
}

/// What the learning pages work out.
#[module]
pub struct LearningHome;

#[module]
impl LearningHome {
    /// The language the learning page speaks of first.
    pub fn study_language(chinese: bool) -> String {
        let languages = LevelTest::languages();
        let s = state();
        first_language(
            &languages,
            |l| level(s.english_level, &s.my_levels, l).is_some(),
            |l| pack_at(l).is_some_and(|at| s.packs[at].state != PackState::Missing),
            chinese,
        )
    }

    /// The learner's level in `language`; -1 for none.
    pub fn level_in(language: String) -> f64 {
        let s = state();
        level(s.english_level, &s.my_levels, &language).map_or(-1.0, |at| at as f64)
    }

    /// The name of the learner's level as the language button shows it
    /// ("B1+", "HSK 3"); empty for none.
    pub fn level_name(language: String) -> String {
        let s = state();
        level(s.english_level, &s.my_levels, &language)
            .and_then(|at| named(&language, at))
            .unwrap_or_default()
            .to_owned()
    }

    /// `ms` milliseconds as the grade buttons say it.
    pub fn interval(ms: f64) -> Interval {
        let minutes = (ms / 60_000.0).floor();
        let hours = (ms / 3_600_000.0).floor();
        let days = (ms / 86_400_000.0).round();
        let (unit, amount) = if minutes < 60.0 {
            ("min", minutes.max(1.0).to_string())
        } else if hours < 24.0 {
            ("h", hours.to_string())
        } else if days < 31.0 {
            ("d", days.to_string())
        } else if days < 365.0 {
            ("mo", (days / 30.0).round().to_string())
        } else {
            ("y", format!("{:.1}", days / 365.0))
        };
        Interval {
            unit: unit.into(),
            amount,
        }
    }

    /// The video `id` called `title` a word was heard in.
    pub fn heard_in(id: String, title: String) -> VideoSummary {
        VideoSummary {
            thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
            id,
            kind: "video".into(),
            title,
            channel: String::new(),
            channel_id: String::new(),
            seconds: None,
            views: None,
            live: false,
            starts: None,
            published: None,
            members: false,
            length: String::new(),
            count: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_with_a_level_comes_first_then_one_with_a_dictionary() {
        let languages: Vec<String> = ["ja", "en", "es"].map(str::to_owned).into();
        let pick = |level: &str, ready: &str, chinese| {
            first_language(&languages, |l| l == level, |l| l == ready, chinese)
        };
        assert_eq!(pick("es", "ja", false), "es");
        assert_eq!(pick("", "en", false), "en");
        assert_eq!(pick("", "", false), "es");
        assert_eq!(pick("", "", true), "en");
        let levels = BTreeMap::from([("ja".to_owned(), 1), ("es".to_owned(), 0)]);
        assert_eq!(level(Some(2), &levels, "en"), Some(2));
        assert_eq!(level(None, &levels, "es"), None);
        assert_eq!(named("en", 2), Some("B1+"));
        assert_eq!(named("en", 7), None);
        assert_eq!(named("ja", 1), Some("N5"));
        assert_eq!(named("ja", 0), None);
    }

    #[test]
    fn intervals_step_from_minutes_to_years() {
        let said = |ms: f64| {
            let i = LearningHome::interval(ms);
            format!("{} {}", i.amount, i.unit)
        };
        assert_eq!(said(1.0), "1 min");
        assert_eq!(said(59.0 * 60_000.0), "59 min");
        assert_eq!(said(3_600_000.0), "1 h");
        assert_eq!(said(1.5 * 86_400_000.0), "2 d");
        assert_eq!(said(45.0 * 86_400_000.0), "2 mo");
        assert_eq!(said(548.0 * 86_400_000.0), "1.5 y");
    }
}
