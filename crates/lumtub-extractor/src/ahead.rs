//! What is asked for before it is opened (lib/stream_resolver.dart
//! `prefetch`): one request at a time, and while one runs only the last one
//! asked for waits its turn, so a pointer passing over a grid does not ask
//! for every card.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The most answers kept; the oldest goes first.
const KEPT: usize = 4;
/// How long an answer is used.
const LASTS: Duration = Duration::from_secs(30 * 60);
/// How long what failed is not asked for again (`failureMemory`).
const FAILED: Duration = Duration::from_secs(30);

struct Kept<K, T> {
    key: K,
    item: Arc<T>,
    at: Instant,
    failed: bool,
}

/// The answers asked for ahead, by what they answer.
pub struct Ahead<K, T> {
    kept: VecDeque<Kept<K, T>>,
    running: bool,
    next: Option<K>,
}

impl<K, T> Default for Ahead<K, T> {
    fn default() -> Self {
        Ahead {
            kept: VecDeque::new(),
            running: false,
            next: None,
        }
    }
}

impl<K: PartialEq, T: Default> Ahead<K, T> {
    /// Asks for [key]: where its answer goes when the caller is to ask now,
    /// none when it is there, failed just now or has to wait.
    pub fn ask(&mut self, key: K, now: Instant) -> Option<Arc<T>>
    where
        K: Clone,
    {
        self.kept
            .retain(|k| now.duration_since(k.at) < if k.failed { FAILED } else { LASTS });
        if self.kept.iter().any(|k| k.key == key) {
            return None;
        }
        if self.running {
            self.next = Some(key);
            return None;
        }
        self.running = true;
        if self.kept.len() >= KEPT {
            self.kept.pop_front();
        }
        let item = Arc::<T>::default();
        self.kept.push_back(Kept {
            key,
            item: item.clone(),
            at: now,
            failed: false,
        });
        Some(item)
    }

    /// The request for [key] ended; what to ask for next.
    pub fn ended(&mut self, key: &K, found: bool, now: Instant) -> Option<K> {
        self.running = false;
        if let Some(kept) = self.kept.iter_mut().find(|k| k.key == *key) {
            kept.failed = !found;
            kept.at = now;
        }
        self.next.take()
    }

    /// Takes the answer to [key], which may still be on its way: used once,
    /// so opening the video again after a failure asks anew.
    pub fn take(&mut self, key: &K, now: Instant) -> Option<Arc<T>> {
        let at = self.kept.iter().position(|k| k.key == *key)?;
        let kept = self.kept.remove(at)?;
        (!kept.failed && now.duration_since(kept.at) < LASTS).then_some(kept.item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_runs_and_the_last_asked_waits() {
        let mut ahead = Ahead::<&str, ()>::default();
        let now = Instant::now();
        assert!(ahead.ask("a", now).is_some());
        assert!(ahead.ask("a", now).is_none());
        assert!(ahead.ask("b", now).is_none());
        assert!(ahead.ask("c", now).is_none());
        assert_eq!(ahead.ended(&"a", true, now), Some("c"));
        assert!(ahead.ask("c", now).is_some());
        assert_eq!(ahead.ended(&"c", true, now), None);
    }

    #[test]
    fn an_answer_is_used_once_and_not_when_old() {
        let mut ahead = Ahead::<&str, ()>::default();
        let now = Instant::now();
        ahead.ask("a", now);
        assert!(ahead.take(&"a", now).is_some());
        assert!(ahead.take(&"a", now).is_none());
        ahead.ended(&"a", true, now);
        ahead.ask("b", now);
        ahead.ended(&"b", true, now);
        assert!(ahead.take(&"b", now + LASTS).is_none());
    }

    #[test]
    fn a_failure_is_not_asked_again_at_once() {
        let mut ahead = Ahead::<&str, ()>::default();
        let now = Instant::now();
        ahead.ask("a", now);
        ahead.ended(&"a", false, now);
        assert!(ahead.ask("a", now).is_none());
        assert!(ahead.ask("a", now + FAILED).is_some());
        ahead.ended(&"a", false, now + FAILED);
        assert!(ahead.take(&"a", now + FAILED).is_none());
    }

    #[test]
    fn the_oldest_leaves_first() {
        let mut ahead = Ahead::<usize, ()>::default();
        let now = Instant::now();
        for n in 0..=KEPT {
            ahead.ask(n, now);
            ahead.ended(&n, true, now);
        }
        assert_eq!(ahead.kept.len(), KEPT);
        assert!(ahead.take(&0, now).is_none());
    }
}
