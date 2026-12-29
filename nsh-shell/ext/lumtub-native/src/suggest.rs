//! YouTube's search suggestions for what has been typed so far, from the
//! completion service the website uses (lib/search_suggestions.dart
//! `SearchSuggestions`); the core reads the answer.

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumtub_extractor::suggestions;
use lumtub_net::http;
use reqwest::{StatusCode, Url};
use tokio::sync::watch;

/// How many texts' answers are kept, the least recently asked out first.
const CACHE: usize = 200;
/// How long an answer is kept.
const TTL: Duration = Duration::from_secs(10 * 60);
/// How long the service is waited for.
const WAIT: Duration = Duration::from_secs(4);
/// How long nothing is asked after the service said "too many requests".
const BACK_OFF: Duration = Duration::from_secs(60);

/// The answers kept and the end of a back-off.
struct Kept {
    answers: VecDeque<(String, Vec<String>, Instant)>,
    quiet_until: Option<Instant>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept {
    answers: VecDeque::new(),
    quiet_until: None,
});

/// The number of the newest request: asking again ends the request still
/// waiting, so at most one is on the way, and it is for the newest text.
static NEWEST: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);

fn kept() -> std::sync::MutexGuard<'static, Kept> {
    KEPT.lock().expect("lock poisoned by a panic")
}

impl Kept {
    /// The answer kept for [key] at [now], if it is not older than [TTL].
    fn get(&mut self, key: &str, now: Instant) -> Option<Vec<String>> {
        let at = self.answers.iter().position(|(k, ..)| k == key)?;
        let hit = self.answers.remove(at)?;
        if now.duration_since(hit.2) >= TTL {
            return None;
        }
        let list = hit.1.clone();
        self.answers.push_back(hit);
        Some(list)
    }

    fn put(&mut self, key: String, list: Vec<String>, now: Instant) {
        self.answers.push_back((key, list, now));
        while self.answers.len() > CACHE {
            self.answers.pop_front();
        }
    }

    /// Whether the service may be asked at [now].
    fn may_ask(&self, now: Instant) -> bool {
        self.quiet_until.is_none_or(|end| now >= end)
    }
}

/// The request for [text] in YouTube's interface language [language].
fn address(text: &str, language: &str) -> Option<Url> {
    Url::parse_with_params(
        "https://suggestqueries-clients6.youtube.com/complete/search",
        [
            ("client", "firefox"),
            ("ds", "yt"),
            ("hl", &crate::web_session::youtube_hl(language)),
            ("ie", "utf-8"),
            ("oe", "utf-8"),
            ("q", text),
        ],
    )
    .ok()
}

/// The suggestions for [query]; none when it is empty or the service does
/// not answer.
///
/// A newer call (for any text, an empty one too) supersedes this one while
/// it waits: it gives none and its request is dropped.
pub(crate) async fn for_query(query: &str, language: &str) -> Vec<String> {
    NEWEST.send_modify(|number| *number += 1);
    let mut newer = NEWEST.subscribe();
    let text = query.trim();
    let key = format!("{language}\u{1f}{text}");
    if text.is_empty() {
        return Vec::new();
    }
    {
        let mut kept = kept();
        if let Some(list) = kept.get(&key, Instant::now()) {
            return list;
        }
        if !kept.may_ask(Instant::now()) {
            return Vec::new();
        }
    }
    let Some(url) = address(text, language) else {
        return Vec::new();
    };
    let asked = async {
        let response = http::client().get(url).send().await.ok()?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            kept().quiet_until = Some(Instant::now() + BACK_OFF);
            return None;
        }
        if !response.status().is_success() {
            return None;
        }
        http::read_capped(response).await
    };
    let body = tokio::select! {
        answer = tokio::time::timeout(WAIT, asked) => answer,
        _ = newer.changed() => return Vec::new(),
    };
    let Ok(Some(body)) = body else {
        return Vec::new();
    };
    let list = suggestions::suggestions(&body);
    kept().put(key, list.clone(), Instant::now());
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_names_the_text_and_language() {
        let url = address("a b&c", "zh-Hans").expect("url");
        assert_eq!(url.host_str(), Some("suggestqueries-clients6.youtube.com"));
        let query: Vec<_> = url.query_pairs().collect();
        assert!(query.iter().any(|(k, v)| k == "q" && v == "a b&c"));
        assert!(query.iter().any(|(k, v)| k == "hl" && v == "zh-CN"));
    }

    #[test]
    fn answers_expire_and_the_oldest_go_first() {
        let start = Instant::now();
        let mut kept = Kept {
            answers: VecDeque::new(),
            quiet_until: None,
        };
        kept.put("a".to_owned(), vec!["x".to_owned()], start);
        assert_eq!(kept.get("a", start + TTL / 2), Some(vec!["x".to_owned()]));
        assert_eq!(kept.get("a", start + TTL), None);
        assert!(kept.answers.is_empty());
        for i in 0..CACHE + 5 {
            kept.put(i.to_string(), Vec::new(), start);
        }
        assert_eq!(kept.answers.len(), CACHE);
        assert_eq!(kept.get("0", start), None);
        assert!(kept.get("204", start).is_some());
    }

    #[test]
    fn nothing_is_asked_during_a_back_off() {
        let start = Instant::now();
        let mut kept = Kept {
            answers: VecDeque::new(),
            quiet_until: Some(start + BACK_OFF),
        };
        assert!(!kept.may_ask(start + BACK_OFF / 2));
        assert!(kept.may_ask(start + BACK_OFF));
        kept.quiet_until = None;
        assert!(kept.may_ask(start));
    }
}
