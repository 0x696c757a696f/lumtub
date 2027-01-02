//! Reviewing the vocabulary book (lib/learning/review.dart `ReviewStore`,
//! lib/ui/learning/review_page.dart, vocabulary_overview.dart): the words
//! due today, grading them with FSRS from the core, the intervals the
//! grade buttons show, and what the overview counts. The schedule is
//! `review.json` beside the book, read and written as the Flutter app does.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use nsh_core::prelude::*;
use serde_json::Value;

use crate::learning::state;
use crate::learning_store::{Schedule, Unwritten, Word, iso_of, now_ms, word_key};

/// New words brought in a day, so the reviews do not pile up.
const NEW_PER_DAY: usize = 20;
/// Days of reviews the overview draws, 26 weeks.
const ACTIVITY_DAYS: i64 = 182;
const DAY_MS: i64 = 86_400_000;

/// The local `YYYY-MM-DD` of `ms` for a clock `offset` minutes east of UTC.
fn day_of(ms: i64, offset: f64) -> String {
    iso_of(ms + (offset * 60_000.0) as i64)[..10].to_owned()
}

/// The day before `day`.
fn day_before(day: &str) -> String {
    let at = crate::learning_license::parse_time(day).unwrap_or(0) * 1000;
    iso_of(at - DAY_MS)[..10].to_owned()
}

fn text(word: &Word, name: &str) -> String {
    word.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A card of the vocabulary book: a word, or a saved line.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BookCard {
    pub key: String,
    pub word: String,
    pub language: String,
    pub reading: String,
    pub meaning: String,
    pub sentence: String,
    pub translation: String,
    pub video: String,
    pub title: String,
    pub at_ms: f64,
    pub line: bool,
    pub review_off: bool,
}

fn card_of(word: &Word) -> BookCard {
    BookCard {
        key: word_key(word),
        word: text(word, "word"),
        language: text(word, "language"),
        reading: text(word, "reading"),
        meaning: text(word, "meaning"),
        sentence: text(word, "sentence"),
        translation: text(word, "translation"),
        video: text(word, "video"),
        title: text(word, "title"),
        at_ms: word.get("ms").and_then(Value::as_f64).unwrap_or(0.0),
        line: text(word, "kind") == "sentence",
        review_off: word.get("reviewOff") == Some(&Value::Bool(true)),
    }
}

/// Today's review.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ReviewToday {
    /// The cards to review, due ones then new ones, oldest kept first.
    pub queue: Vec<BookCard>,
    /// Cards reviewed today.
    pub reviewed: f64,
    pub streak: f64,
    /// Words remembered until they stay.
    pub known: f64,
    /// Reviewed cards due now, due within a day, and waiting since before today.
    pub due: f64,
    pub soon: f64,
    pub overdue: f64,
    /// When the next words come back, ms from now; -1 when none are waiting.
    pub next_in: f64,
    /// Minutes the queue will likely take.
    pub minutes: f64,
    pub focus: bool,
    pub autoplay: bool,
    pub seconds_per_word: f64,
    pub unlocked: bool,
}

/// Where one language's words stand.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DeckRow {
    pub language: String,
    pub fresh: f64,
    pub learning: f64,
    pub known: f64,
}

/// A video words were saved from.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SourceRow {
    pub video: String,
    pub title: String,
    pub words: f64,
}

/// What the vocabulary book's overview shows.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BookOverview {
    pub decks: Vec<DeckRow>,
    pub sources: Vec<SourceRow>,
    /// Reviews on each of the last 182 days, the oldest first.
    pub activity: Vec<f64>,
    pub seconds_per_word: f64,
}

/// Today's review, the word book and its overview.
#[module]
pub struct Reviews;

/// A writer of the schedule is on its way.
static WRITING: AtomicBool = AtomicBool::new(false);

/// Writes `schedule` soon on a thread of its own: its whole log is joined
/// into the file, too much for the engine's thread at every grade. Changes
/// made meanwhile go out together.
pub(crate) fn save_later(schedule: &mut Schedule) {
    schedule.changed();
    if !WRITING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            WRITING.store(false, Ordering::Release);
            flush_schedule();
        });
    }
}

/// Writes what [save_later] has not yet; for a sync, a backup and an app
/// going out of sight.
pub(crate) fn flush_schedule() {
    let due = state().schedule.unwritten();
    write(due);
}

pub(crate) fn write(due: Option<Unwritten>) {
    if let Some(Err(e)) = due.map(Unwritten::write) {
        crate::app_error!("Could not save the review schedule: {e}");
    }
}

#[module]
impl Reviews {
    /// The queue and counts of today's review at the clock's `offset`
    /// (minutes east of UTC); only the words heard in `video` when given
    /// (empty for those saved without one).
    pub fn today(offset: f64, video: Option<String>) -> ReviewToday {
        let s = state();
        let now = now_ms();
        let today = day_of(now, offset);
        let words = s.book.words();
        let new_today = s.schedule.new_today(&today, |ms| day_of(ms, offset));
        let mut room = NEW_PER_DAY.saturating_sub(new_today);
        let (mut old, mut fresh) = (Vec::new(), Vec::new());
        let (mut due, mut soon, mut overdue) = (0, 0, 0);
        let mut next: Option<i64> = None;
        let start_of_day = now - (now + (offset * 60_000.0) as i64).rem_euclid(DAY_MS);
        for w in words.iter().rev() {
            let off = w.get("reviewOff") == Some(&Value::Bool(true));
            let key = word_key(w);
            let state = if off { None } else { s.schedule.of(&key) };
            if let Some(r) = state {
                if r.due <= now {
                    due += 1;
                    if r.due < start_of_day {
                        overdue += 1;
                    }
                } else {
                    if r.due <= now + DAY_MS {
                        soon += 1;
                    }
                    next = Some(next.map_or(r.due, |n| n.min(r.due)));
                }
            }
            let wanted = video.as_deref().is_none_or(|v| text(w, "video") == v);
            if off {
                continue;
            }
            match s.schedule.of(&key) {
                None if room > 0 => {
                    room -= 1;
                    if wanted {
                        fresh.push(card_of(w));
                    }
                }
                Some(r) if r.due <= now && wanted => old.push(card_of(w)),
                _ => {}
            }
        }
        old.extend(fresh);
        let count = old.len();
        ReviewToday {
            minutes: if count == 0 {
                0.0
            } else {
                ((count as f64 * s.schedule.pace / 60.0).round()).max(1.0)
            },
            queue: old,
            reviewed: s.schedule.reviewed_on(&today) as f64,
            streak: s.schedule.streak(&today, day_before) as f64,
            known: s.schedule.known_count(
                words
                    .iter()
                    .map(word_key)
                    .collect::<Vec<_>>()
                    .iter()
                    .map(String::as_str),
            ) as f64,
            due: due as f64,
            soon: soon as f64,
            overdue: overdue as f64,
            next_in: next.map_or(-1.0, |n| (n - now) as f64),
            focus: s.schedule.focus,
            autoplay: s.schedule.autoplay,
            seconds_per_word: s.schedule.pace,
            unlocked: s.unlocked(),
        }
    }

    /// Keeps the grade (1 forgot, 2 hard, 3 remembered, 4 easy) of the
    /// card `key`; `seconds` is how long it was on screen.
    pub fn grade(key: String, grade: f64, seconds: f64, offset: f64) {
        let mut s = state();
        let now = now_ms();
        let today = day_of(now, offset);
        s.schedule
            .grade(&key, grade as u8, now, Some(seconds), &today);
        save_later(&mut s.schedule);
        s.changed();
    }

    /// How long until the card `key` comes back after each grade, in ms.
    pub fn preview(key: String) -> Vec<f64> {
        let s = state();
        let now = now_ms();
        (1..=4)
            .map(|g| (s.schedule.preview(&key, g, now).due - now) as f64)
            .collect()
    }

    /// How well the card `key` is held now: the chance it is still known
    /// and its stability in days; empty for a card never reviewed
    /// (`ReviewStore.memoryOf`).
    pub fn memory(key: String) -> Vec<f64> {
        let s = state();
        s.schedule.of(&key).map_or_else(Vec::new, |r| {
            vec![
                lumtub_learning::review::retrievability(&r.to_fsrs(), now_ms()),
                r.stability,
            ]
        })
    }

    /// 专注复习 on or off.
    pub fn set_focus(on: bool) {
        let mut s = state();
        s.schedule.focus = on;
        save_later(&mut s.schedule);
    }

    /// Whether each card plays its line as it comes up.
    pub fn set_autoplay(on: bool) {
        let mut s = state();
        s.schedule.autoplay = on;
        save_later(&mut s.schedule);
    }

    /// Every card of the book, newest first.
    pub fn book() -> Vec<BookCard> {
        state().book.words().iter().map(card_of).collect()
    }

    /// The five cards saved last, for the learning page.
    pub fn recent() -> Vec<BookCard> {
        state().book.words().iter().take(5).map(card_of).collect()
    }

    /// Takes a card out of the book.
    pub fn remove(key: String) {
        let mut s = state();
        if s.book.remove(&key) {
            let _ = s.book.save();
            crate::learning_media::forget(&s.data(), &key);
            s.changed();
        }
    }

    /// Saves a line only, or reviews it too.
    pub fn set_review_off(key: String, off: bool) {
        let mut s = state();
        s.book.set_review_off(&key, off);
        let _ = s.book.save();
        s.changed();
    }

    /// The overview above the book's words, the clock `offset` minutes east of UTC.
    pub fn overview(offset: f64) -> BookOverview {
        let s = state();
        let now = now_ms();
        let mut by: HashMap<String, (f64, f64, f64)> = HashMap::new();
        let mut videos: HashMap<String, (String, f64)> = HashMap::new();
        for w in s
            .book
            .words()
            .iter()
            .filter(|w| text(w, "kind") != "sentence")
        {
            let (key, language) = (word_key(w), text(w, "language"));
            let row = by.entry(language).or_default();
            match s.schedule.of(&key) {
                None => row.0 += 1.0,
                Some(r) if r.known() => row.2 += 1.0,
                Some(_) => row.1 += 1.0,
            }
            let video = text(w, "video");
            if !video.is_empty() {
                let entry = videos.entry(video).or_default();
                entry.1 += 1.0;
                if entry.0.is_empty() {
                    entry.0 = text(w, "title");
                }
            }
        }
        let mut decks: Vec<DeckRow> = by
            .into_iter()
            .map(|(language, (fresh, learning, known))| DeckRow {
                language,
                fresh,
                learning,
                known,
            })
            .collect();
        decks.sort_by(|a, b| {
            let total = |d: &DeckRow| d.fresh + d.learning + d.known;
            total(b)
                .total_cmp(&total(a))
                .then(a.language.cmp(&b.language))
        });
        let mut sources: Vec<SourceRow> = videos
            .into_iter()
            .map(|(video, (title, words))| SourceRow {
                video,
                title,
                words,
            })
            .collect();
        sources.sort_by(|a, b| b.words.total_cmp(&a.words).then(a.video.cmp(&b.video)));
        sources.truncate(4);
        BookOverview {
            decks,
            sources,
            activity: (0..ACTIVITY_DAYS)
                .rev()
                .map(|ago| s.schedule.reviewed_on(&day_of(now - ago * DAY_MS, offset)) as f64)
                .collect(),
            seconds_per_word: s.schedule.pace,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_follow_the_clock_and_the_one_before() {
        // 2026-12-16 00:30 UTC is still the 15th in New York.
        let ms = crate::learning_license::parse_time("2026-12-16T00:30:00Z").unwrap() * 1000;
        assert_eq!(day_of(ms, 0.0), "2026-12-16");
        assert_eq!(day_of(ms, -300.0), "2026-12-15");
        assert_eq!(day_before("2026-03-01"), "2026-02-28");
    }

    #[test]
    fn grading_schedules_the_word_and_counts_the_day_and_streak() {
        let mut schedule = crate::learning_store::Schedule::default();
        let now = 1_800_000_000_000;
        assert!(schedule.streak("2026-12-16", day_before) == 0);
        schedule.grade("en:cat", 3, now, Some(10.0), "2026-12-16");
        schedule.grade("en:dog", 1, now, None, "2026-12-16");
        assert_eq!(schedule.reviewed_on("2026-12-16"), 2);
        assert_eq!(schedule.streak("2026-12-16", day_before), 1);
        // Yesterday's streak lives until today ends.
        assert_eq!(schedule.streak("2026-12-17", day_before), 1);
        let cat = schedule.of("en:cat").unwrap();
        assert_eq!(cat.reps, 1);
        assert!(cat.due >= now + 10 * 60 * 1000);
        assert_eq!(schedule.of("en:dog").unwrap().lapses, 1);
        // Easy comes back later than hard.
        let hard = schedule.preview("en:cat", 2, now + 3_600_000).due;
        let easy = schedule.preview("en:cat", 4, now + 3_600_000).due;
        assert!(easy > hard);
        // Looked up again within the hour of its grade changes nothing.
        assert!(!schedule.looked_up_again("en:cat", now + 60_000));
        assert!(schedule.looked_up_again("en:cat", now + 2 * 3_600_000));
    }

    #[test]
    fn the_schedule_file_keeps_unknown_fields_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("lumtub-review-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("review.json");
        std::fs::write(&file, r#"{"future":7,"pace":20,"days":{"2026-12-01":3}}"#).unwrap();
        let mut schedule = crate::learning_store::Schedule::open(&file, "abcdef0123456789");
        assert_eq!(schedule.reviewed_on("2026-12-01"), 3);
        assert_eq!(schedule.pace, 20.0);
        schedule.grade("en:cat", 3, 1_800_000_000_000, None, "2026-12-16");
        schedule.focus = true;
        schedule.save().unwrap();
        let again = crate::learning_store::Schedule::open(&file, "abcdef0123456789");
        assert!(again.focus && again.autoplay);
        assert_eq!(again.reviewed_on("2026-12-16"), 1);
        assert_eq!(again.of("en:cat").unwrap().reps, 1);
        let saved = crate::learning_store::read_object(&file);
        assert_eq!(saved["future"], 7);
        assert_eq!(saved["revlog"][0]["k"], "en:cat");
        let _ = std::fs::remove_dir_all(dir);
    }
}
