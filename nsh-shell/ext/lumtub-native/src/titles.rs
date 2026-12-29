//! Translations of the titles lists show (`TitleTranslations` in
//! lib/title_translation.dart), asked for only while a title is on screen.
//!
//! A title that stays for [DWELL] is queued; one scrolled past sooner is
//! dropped before anything is sent. At most [MAX_IN_FLIGHT] titles are being
//! translated at once, several to a request (`title_batches`). A refusal stops every title for a while, longer each
//! time in a row, so a busy service is not asked again and again and
//! subtitles keep its allowance. Each step costs O(1) per title, apart from
//! `configure`, which goes once over the titles on screen.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use nsh_core::prelude::*;

use crate::translate::translate_titles;
use crate::translate_lang as lang;

const DWELL: Duration = Duration::from_millis(250);
const MAX_IN_FLIGHT: usize = 40;
/// Answers kept in memory; the oldest goes first.
const MAX_KEPT: usize = 4000;
/// How long a title whose translation failed is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(60);
/// Longer text is never sent: no YouTube title is this long.
const MAX_LENGTH: usize = 300;
const MAX_TRIES: u32 = 3;
const FIRST_PAUSE: Duration = Duration::from_secs(15);
const LONGEST_PAUSE: Duration = Duration::from_secs(300);

#[derive(Default)]
struct State {
    on: bool,
    target: String,
    /// The languages left alone besides the target.
    kept_languages: Vec<String>,
    chinese_as_one: bool,
    setup: String,
    /// Raised by `configure`: answers to questions asked before are dropped.
    generation: u64,
    /// Title → its translation, or the title itself when it stays as it is.
    kept: HashMap<String, String>,
    kept_order: VecDeque<String>,
    /// How many views show each title.
    listeners: HashMap<String, usize>,
    /// Titles waiting to be sent, with when they came on screen; oldest first.
    queue: VecDeque<(String, Instant)>,
    queued: HashSet<String>,
    in_flight: HashSet<String>,
    failed: HashMap<String, Instant>,
    tries: HashMap<String, u32>,
    paused_until: Option<Instant>,
    backoff: Duration,
    /// Whether a pump is waiting to run.
    timer: bool,
    /// Titles translated since the page last asked.
    arrived: Vec<String>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

impl State {
    fn needs(&self, text: &str) -> bool {
        lang::has_letters(text)
            && !std::iter::once(&self.target)
                .chain(&self.kept_languages)
                .any(|l| lang::reads_as(text, l, self.chinese_as_one))
    }

    fn keep(&mut self, text: &str, translation: String) {
        if self.kept.insert(text.to_owned(), translation).is_none() {
            self.kept_order.push_back(text.to_owned());
        }
        while self.kept.len() > MAX_KEPT {
            let Some(oldest) = self.kept_order.pop_front() else {
                break;
            };
            self.kept.remove(&oldest);
        }
    }

    fn admit(&mut self, text: &str) {
        if self.kept.contains_key(text)
            || self.queued.contains(text)
            || self.in_flight.contains(text)
        {
            return;
        }
        if let Some(until) = self.failed.get(text) {
            if Instant::now() < *until {
                return;
            }
            self.failed.remove(text);
        }
        if text.trim().is_empty() || text.chars().count() > MAX_LENGTH || !self.needs(text) {
            self.keep(text, text.to_owned());
            return;
        }
        self.queue.push_back((text.to_owned(), Instant::now()));
        self.queued.insert(text.to_owned());
        self.schedule();
    }

    fn schedule(&mut self) {
        if self.timer || self.in_flight.len() >= MAX_IN_FLIGHT {
            return;
        }
        let Some((_, since)) = self.queue.front() else {
            return;
        };
        let mut at = *since + DWELL;
        if let Some(paused) = self.paused_until {
            at = at.max(paused);
        }
        self.timer = true;
        lumtub_net::http::runtime().spawn(async move {
            tokio::time::sleep_until(at.into()).await;
            pump();
        });
    }

    /// A refusal or failure stops every title for a while (15 s, 30 s, …
    /// 5 min); failures of requests already under way count once.
    fn pause(&mut self) {
        let now = Instant::now();
        if self.paused_until.is_some_and(|until| now < until) {
            return;
        }
        self.backoff = if self.backoff.is_zero() {
            FIRST_PAUSE
        } else {
            (self.backoff * 2).min(LONGEST_PAUSE)
        };
        self.paused_until = Some(now + self.backoff);
    }
}

fn pump() {
    let mut s = state();
    s.timer = false;
    let now = Instant::now();
    if s.paused_until.is_none_or(|until| now >= until) {
        let mut sent = Vec::new();
        while s.in_flight.len() < MAX_IN_FLIGHT {
            let Some((text, since)) = s.queue.front().cloned() else {
                break;
            };
            if now.duration_since(since) < DWELL {
                break;
            }
            s.queue.pop_front();
            s.queued.remove(&text);
            s.in_flight.insert(text.clone());
            sent.push(text);
        }
        if !sent.is_empty() {
            let (generation, target) = (s.generation, s.target.clone());
            lumtub_net::http::runtime().spawn(async move {
                translate_titles(sent, &target, |text, result| {
                    answered(generation, text, result.map_err(|e| e.message));
                })
                .await;
            });
        }
    }
    s.schedule();
}

fn answered(generation: u64, text: &str, result: Result<String, String>) {
    let mut s = state();
    if generation != s.generation {
        return;
    }
    s.in_flight.remove(text);
    match result {
        Ok(done) => {
            s.tries.remove(text);
            s.backoff = Duration::ZERO;
            let clean = done.split_whitespace().collect::<Vec<_>>().join(" ");
            let same =
                clean.is_empty() || clean == text.split_whitespace().collect::<Vec<_>>().join(" ");
            s.keep(text, if same { text.to_owned() } else { clean });
            if !same && s.listeners.contains_key(text) {
                s.arrived.push(text.to_owned());
            }
        }
        Err(error) => {
            s.pause();
            // Asked again after the pause while it is still on screen, a few
            // times at most; then left alone for a minute.
            let tries = s.tries.get(text).copied().unwrap_or(0) + 1;
            if tries < MAX_TRIES && s.listeners.contains_key(text) {
                s.tries.insert(text.to_owned(), tries);
                s.queue.push_back((text.to_owned(), Instant::now()));
                s.queued.insert(text.to_owned());
            } else {
                s.tries.remove(text);
                if s.failed.len() >= MAX_KEPT {
                    s.failed.clear();
                }
                s.failed
                    .insert(text.to_owned(), Instant::now() + RETRY_AFTER);
            }
            crate::app_debug!("Title translation failed: {error}");
        }
    }
    s.schedule();
}

/// Titles in lists translated into the immersive translation language.
#[module]
pub struct Titles;

#[module]
impl Titles {
    /// Sets how titles are translated; `setup` names everything the answers
    /// depend on (service, target, languages left alone): when it changes,
    /// what is known is forgotten and the titles on screen are asked again
    /// (the translation cache answers those already made).
    pub fn configure(
        on: bool,
        target: String,
        kept: Vec<String>,
        chinese_as_one: bool,
        setup: String,
    ) {
        let mut s = state();
        if setup != s.setup {
            let listeners = std::mem::take(&mut s.listeners);
            let generation = s.generation + 1;
            *s = State {
                setup,
                generation,
                listeners,
                ..State::default()
            };
        }
        s.on = on;
        s.target = target;
        s.kept_languages = kept;
        s.chinese_as_one = chinese_as_one;
        if !on {
            s.queue.clear();
            s.queued.clear();
            return;
        }
        let shown: Vec<String> = s.listeners.keys().cloned().collect();
        for text in shown {
            s.admit(&text);
        }
    }

    /// `text` is on screen; its translation is asked for once it stays.
    pub fn listen(text: String) {
        let mut s = state();
        *s.listeners.entry(text.clone()).or_default() += 1;
        if s.on {
            s.admit(&text);
        }
    }

    /// `text` left the screen; it is not sent if it has not been yet.
    pub fn unlisten(text: String) {
        let mut s = state();
        let Some(count) = s.listeners.get_mut(&text) else {
            return;
        };
        *count -= 1;
        if *count > 0 {
            return;
        }
        s.listeners.remove(&text);
        if s.queued.remove(&text) {
            s.queue.retain(|(t, _)| *t != text);
        }
    }

    /// The translation to show for `text`; empty while there is none (off,
    /// not known yet, failed, or nothing to translate).
    pub fn lookup(text: String) -> String {
        let s = state();
        match s.kept.get(&text) {
            Some(done) if s.on && *done != text => done.clone(),
            _ => String::new(),
        }
    }

    /// The titles on screen translated since the last call.
    pub fn take() -> Vec<String> {
        std::mem::take(&mut state().arrived)
    }

    /// Titles queued or being translated.
    pub fn waiting() -> u32 {
        let s = state();
        u32::try_from(s.queue.len() + s.in_flight.len()).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_in_a_read_language_are_kept_without_asking() {
        Titles::configure(true, "en".into(), vec![], false, "test".into());
        Titles::listen("How the new engine works, explained".into());
        Titles::listen("🙂 12:30".into());
        assert_eq!(
            Titles::lookup("How the new engine works, explained".into()),
            ""
        );
        assert_eq!(Titles::waiting(), 0);
        Titles::unlisten("How the new engine works, explained".into());
        Titles::unlisten("🙂 12:30".into());
    }
}
