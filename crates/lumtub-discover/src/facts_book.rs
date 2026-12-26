//! What a card shows of a video and its listing may leave out: the length,
//! the views and the day it was published (lib/video_facts_lookup.dart
//! `VideoFactsLookup`). Subscription feeds and some tiles give too little;
//! each such video is asked about once and the answer kept, in the file the
//! Flutter app keeps (`cache/video_facts.json`), so a card fills in after a
//! moment instead of never.
//!
//! The book decides who is asked and when; asking is the caller's.

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::{Map, Value, json};

use crate::wander::{civil_from_days, parse_time};

/// Videos kept; the oldest go first.
pub const KEEP: usize = 5000;
/// Lookups at once.
pub const PARALLEL: usize = 2;
/// Cards waiting at most; the ones asked for longest ago are dropped, as
/// they have most likely scrolled away.
pub const WAITING_AT_MOST: usize = 40;
/// Views older than this are asked again when a card needs them, in seconds.
pub const FRESH_FOR: i64 = 2 * 86_400;
/// A video that had no length yet (live, upcoming, or a live just ended),
/// or no day when a card lacks it, is asked again after this, in seconds.
pub const LENGTHLESS_FOR: i64 = 20 * 60;

/// The facts kept of one video.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    /// In seconds.
    pub length: Option<i64>,
    pub views: Option<i64>,
    /// Seconds since 1970.
    pub published: Option<i64>,
    /// `is_live` or `is_upcoming` when the video was one when asked.
    pub live: Option<String>,
    /// When YouTube was asked, in seconds since 1970; views grow, so old
    /// answers are asked again.
    pub asked: i64,
}

impl Kept {
    /// Whether the answer says anything.
    pub fn any(&self) -> bool {
        self.length.is_some()
            || self.views.is_some()
            || self.published.is_some()
            || self.live.is_some()
    }

    fn to_json(&self) -> Value {
        let mut row = vec![
            json!(self.length),
            json!(self.views),
            json!(self.published.map(iso)),
            json!(iso(self.asked)),
        ];
        if let Some(live) = &self.live {
            row.push(json!(live));
        }
        Value::Array(row)
    }

    fn from_json(raw: &Value) -> Option<Kept> {
        let row = raw.as_array().filter(|r| (4..=5).contains(&r.len()))?;
        Some(Kept {
            length: row[0].as_i64(),
            views: row[1].as_i64(),
            published: row[2].as_str().and_then(parse_time),
            asked: row[3].as_str().and_then(parse_time)?,
            live: row
                .get(4)
                .and_then(Value::as_str)
                .filter(|l| matches!(*l, "is_live" | "is_upcoming"))
                .map(str::to_owned),
        })
    }
}

/// Seconds since 1970 as `2009-04-23T20:31:52Z`.
fn iso(at: i64) -> String {
    let (days, clock) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        clock / 3600,
        clock / 60 % 60,
        clock % 60
    )
}

/// What a card's video lacks.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lacks {
    pub length: bool,
    pub views: bool,
    pub published: bool,
}

impl Lacks {
    pub fn any(self) -> bool {
        self.length || self.views || self.published
    }
}

/// What [`Book::want`] did.
#[derive(Debug, Default, PartialEq)]
pub struct Wanted {
    /// The video now waits to be asked about.
    pub queued: bool,
    /// Videos that waited longest and wait no more.
    pub dropped: Vec<String>,
}

/// The facts known and the videos waiting to be asked about.
#[derive(Debug, Default)]
pub struct Book {
    known: HashMap<String, Kept>,
    /// The known videos, oldest first; one put again is here once more,
    /// and only its last place counts ([`Book::turn`]).
    order: VecDeque<(String, u64)>,
    turn: HashMap<String, u64>,
    turns: u64,
    tried: HashSet<String>,
    waiting: VecDeque<String>,
    running: usize,
    changed: bool,
}

impl Book {
    /// The book the Flutter app's file holds; an unreadable one is empty.
    pub fn from_json(text: &str) -> Book {
        let mut book = Book::default();
        let saved: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
        for (id, raw) in saved.iter().take(KEEP) {
            if let Some(kept) = Kept::from_json(raw).filter(|_| is_video_id(id)) {
                book.put(id, kept);
            }
        }
        book.changed = false;
        book
    }

    /// The book as its file holds it, oldest first.
    pub fn to_json(&self) -> String {
        let mut out = Map::new();
        for (id, turn) in &self.order {
            if self.turn.get(id) == Some(turn)
                && let Some(kept) = self.known.get(id)
            {
                out.insert(id.clone(), kept.to_json());
            }
        }
        Value::Object(out).to_string()
    }

    /// Whether the book differs from its file; cleared by asking.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn known(&self, id: &str) -> Option<&Kept> {
        self.known.get(id)
    }

    /// Notes that a card shows video `id`, which lacks `lacks`, at `now`
    /// (seconds since 1970): it waits to be asked about when nothing is
    /// known of it or what is known is stale, once.
    pub fn want(&mut self, id: &str, lacks: Lacks, now: i64) -> Wanted {
        if !lacks.any() || !is_video_id(id) {
            return Wanted::default();
        }
        let stale = match self.known.get(id) {
            None => true,
            Some(kept) => {
                let since = now - kept.asked;
                (lacks.views && since > FRESH_FOR)
                    || (lacks.length && kept.length.is_none() && since > LENGTHLESS_FOR)
                    // Asked before a card of it lacked its day: the answer
                    // to a card that lacks none need not hold it.
                    || (lacks.published
                        && kept.published.is_none()
                        && kept.live.is_none()
                        && since > LENGTHLESS_FOR)
            }
        };
        if !stale || !self.tried.insert(id.to_owned()) {
            return Wanted::default();
        }
        self.waiting.push_back(id.to_owned());
        let mut dropped = Vec::new();
        while self.waiting.len() > WAITING_AT_MOST {
            if let Some(oldest) = self.waiting.pop_front() {
                self.tried.remove(&oldest);
                dropped.push(oldest);
            }
        }
        Wanted {
            queued: true,
            dropped,
        }
    }

    /// The video to ask about next, the one wanted last first, while fewer
    /// than [`PARALLEL`] are being asked about; [`Book::done`] must follow.
    pub fn start_next(&mut self) -> Option<String> {
        if self.running >= PARALLEL {
            return None;
        }
        let id = self.waiting.pop_back()?;
        self.running += 1;
        Some(id)
    }

    /// The answer about `id`; none when it could not be asked or said
    /// nothing. One still without a length may be asked again once
    /// [`LENGTHLESS_FOR`] has passed; one that failed, next session.
    pub fn done(&mut self, id: &str, facts: Option<Kept>) {
        self.running = self.running.saturating_sub(1);
        let Some(facts) = facts.filter(Kept::any) else {
            return;
        };
        if facts.length.is_none() {
            self.tried.remove(id);
        }
        self.put(id, facts);
    }

    /// What was learnt about `id` without a card waiting for it.
    pub fn learnt(&mut self, id: &str, facts: Kept) {
        if facts.any() {
            self.put(id, facts);
        }
    }

    fn put(&mut self, id: &str, facts: Kept) {
        self.turns += 1;
        self.turn.insert(id.to_owned(), self.turns);
        self.order.push_back((id.to_owned(), self.turns));
        self.known.insert(id.to_owned(), facts);
        self.changed = true;
        while self.known.len() > KEEP {
            let Some((oldest, turn)) = self.order.pop_front() else {
                break;
            };
            if self.turn.get(&oldest) == Some(&turn) {
                self.turn.remove(&oldest);
                self.known.remove(&oldest);
            }
        }
        // The places of videos put again are let go: at the front as they
        // come up, all of them once they outnumber the videos.
        while self
            .order
            .front()
            .is_some_and(|(id, turn)| self.turn.get(id) != Some(turn))
        {
            self.order.pop_front();
        }
        if self.order.len() > 2 * self.known.len().max(KEEP / 10) {
            let turn = &self.turn;
            self.order.retain(|(id, at)| turn.get(id) == Some(at));
        }
    }
}

fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Lacks = Lacks {
        length: true,
        views: true,
        published: true,
    };

    fn id(n: usize) -> String {
        format!("v{n:010}")
    }

    #[test]
    fn a_video_is_asked_about_once_the_last_wanted_first_two_at_a_time() {
        let mut book = Book::default();
        assert!(book.want(&id(1), ALL, 100).queued);
        assert!(!book.want(&id(1), ALL, 100).queued);
        assert!(book.want(&id(2), ALL, 100).queued);
        assert!(book.want(&id(3), ALL, 100).queued);
        assert!(!book.want("not an id", ALL, 100).queued);
        assert!(!book.want(&id(4), Lacks::default(), 100).queued);
        assert_eq!(book.start_next(), Some(id(3)));
        assert_eq!(book.start_next(), Some(id(2)));
        assert_eq!(book.start_next(), None);
        book.done(
            &id(3),
            Some(Kept {
                length: Some(245),
                views: Some(9),
                published: Some(50),
                live: None,
                asked: 100,
            }),
        );
        assert_eq!(book.start_next(), Some(id(1)));
        assert_eq!(book.known(&id(3)).and_then(|k| k.length), Some(245));
        // Known and fresh: not asked again.
        assert!(!book.want(&id(3), ALL, 100 + FRESH_FOR).queued);
    }

    #[test]
    fn a_card_that_lacks_its_day_asks_again_about_a_video_known_without_one() {
        let mut book = Book::default();
        let dayless = Lacks {
            published: true,
            ..Lacks::default()
        };
        let views = Lacks {
            views: true,
            ..Lacks::default()
        };
        book.learnt(
            &id(1),
            Kept {
                length: Some(245),
                views: Some(9),
                published: None,
                live: None,
                asked: 100,
            },
        );
        // A card that has its day is content with what is known.
        let later = 101 + LENGTHLESS_FOR;
        assert!(!book.want(&id(1), views, later).queued);
        // One that lacks it asks, once, and not right after an answer.
        assert!(!book.want(&id(1), dayless, 100 + LENGTHLESS_FOR).queued);
        assert!(book.want(&id(1), dayless, later).queued);
        assert!(!book.want(&id(1), dayless, later + 1).queued);
        assert_eq!(book.start_next(), Some(id(1)));
        book.done(
            &id(1),
            Some(Kept {
                length: Some(245),
                views: Some(9),
                published: Some(50),
                live: None,
                asked: 103,
            }),
        );
        assert_eq!(book.known(&id(1)).and_then(|k| k.published), Some(50));
        // A live has no day to look for.
        book.learnt(
            &id(2),
            Kept {
                length: None,
                views: None,
                published: None,
                live: Some("is_live".to_owned()),
                asked: 100,
            },
        );
        assert!(!book.want(&id(2), dayless, later).queued);
    }

    #[test]
    fn the_cards_that_waited_longest_are_dropped() {
        let mut book = Book::default();
        for n in 0..WAITING_AT_MOST {
            assert!(book.want(&id(n), ALL, 0).dropped.is_empty());
        }
        assert_eq!(book.want(&id(99), ALL, 0).dropped, vec![id(0)]);
        // A dropped one may be wanted again.
        assert!(book.want(&id(0), ALL, 0).queued);
    }

    #[test]
    fn old_views_and_a_missing_length_are_asked_again_in_time() {
        let mut book = Book::default();
        book.want(&id(1), ALL, 1000);
        book.start_next();
        book.done(
            &id(1),
            Some(Kept {
                views: Some(5),
                asked: 1000,
                ..Kept::default()
            }),
        );
        assert!(!book.want(&id(1), ALL, 1000 + LENGTHLESS_FOR).queued);
        assert!(book.want(&id(1), ALL, 1001 + LENGTHLESS_FOR).queued);
        book.start_next();
        book.done(
            &id(1),
            Some(Kept {
                length: Some(60),
                views: Some(6),
                asked: 5000,
                ..Kept::default()
            }),
        );
        // Answered in full this session: not asked again in it.
        assert!(!book.want(&id(1), ALL, 5001 + FRESH_FOR).queued);
        // In a later one the views are asked again after two days, by a
        // card that lacks them; one that lacks the length alone has it.
        let views = Lacks {
            views: true,
            ..Lacks::default()
        };
        let length = Lacks {
            length: true,
            ..Lacks::default()
        };
        let mut later = Book::from_json(&book.to_json());
        assert!(!later.want(&id(1), views, 5000 + FRESH_FOR).queued);
        assert!(!later.want(&id(1), length, 5001 + FRESH_FOR).queued);
        assert!(later.want(&id(1), views, 5001 + FRESH_FOR).queued);
    }

    #[test]
    fn an_answer_that_says_nothing_or_failed_is_not_kept() {
        let mut book = Book::default();
        book.want(&id(1), ALL, 0);
        book.start_next();
        book.done(&id(1), None);
        assert!(book.known(&id(1)).is_none());
        assert!(!book.take_changed());
        // Tried this session: not asked again.
        assert!(!book.want(&id(1), ALL, 10).queued);
        assert_eq!(book.running, 0);
    }

    #[test]
    fn the_file_is_the_flutter_apps_and_holds_the_newest() {
        let text = r#"{"abcdefghijk":[245,1200,"2026-12-01T00:00:00.000Z","2026-12-20T08:30:00.000Z"],
            "ABCDEFGHIJK":[null,7,null,"2026-12-21T00:00:00.000Z","is_live"],
            "bad id":[1,1,null,"2026-12-21T00:00:00.000Z"],
            "aaaaaaaaaaa":[1,1,null,"never"]}"#;
        let mut book = Book::from_json(text);
        assert!(!book.take_changed());
        let kept = book.known("abcdefghijk").unwrap();
        assert_eq!((kept.length, kept.views), (Some(245), Some(1200)));
        assert_eq!(kept.published, parse_time("2026-12-01"));
        assert_eq!(
            book.known("ABCDEFGHIJK").unwrap().live.as_deref(),
            Some("is_live")
        );
        assert!(book.known("bad id").is_none() && book.known("aaaaaaaaaaa").is_none());
        let again = Book::from_json(&book.to_json());
        assert_eq!(again.known("abcdefghijk"), book.known("abcdefghijk"));
        assert_eq!(again.known("ABCDEFGHIJK"), book.known("ABCDEFGHIJK"));
        assert_eq!(iso(1_240_518_712), "2009-04-23T20:31:52Z");

        let mut full = Book::default();
        for n in 0..KEEP + 3 {
            full.put(
                &id(n),
                Kept {
                    views: Some(1),
                    ..Kept::default()
                },
            );
        }
        // One put again keeps its newer place.
        full.put(
            &id(3),
            Kept {
                views: Some(2),
                ..Kept::default()
            },
        );
        assert_eq!(full.known.len(), KEEP);
        assert!(full.known(&id(0)).is_none() && full.known(&id(2)).is_none());
        assert_eq!(full.known(&id(3)).and_then(|k| k.views), Some(2));
        assert!(full.order.len() <= KEEP + 1);
        assert!(full.take_changed());
        // A few videos put again and again keep few places.
        let mut few = Book::default();
        for round in 0..KEEP {
            few.put(&id(round % 3), Kept::default());
        }
        assert!(few.order.len() <= KEEP / 5 + 1);
        assert_eq!(few.known.len(), 3);
    }
}
