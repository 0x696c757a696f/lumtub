//! YouTube's search suggestions for what has been typed so far, from the
//! completion service the website uses (lib/search_suggestions.dart
//! `SearchSuggestions`); the core reads the answer.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use lumtub_core::{http, suggestions};
use reqwest::Url;

/// How many texts' answers are kept, the least recently asked out first.
const CACHE: usize = 200;
/// How long the service is waited for.
const WAIT: Duration = Duration::from_secs(4);

static ANSWERS: Mutex<VecDeque<(String, Vec<String>)>> = Mutex::new(VecDeque::new());

fn answers() -> std::sync::MutexGuard<'static, VecDeque<(String, Vec<String>)>> {
    ANSWERS.lock().unwrap_or_else(|e| e.into_inner())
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
pub(crate) async fn for_query(query: &str, language: &str) -> Vec<String> {
    let text = query.trim();
    let key = format!("{language}\u{1f}{text}");
    if text.is_empty() {
        return Vec::new();
    }
    {
        let mut kept = answers();
        if let Some(at) = kept.iter().position(|(k, _)| *k == key)
            && let Some(hit) = kept.remove(at)
        {
            let list = hit.1.clone();
            kept.push_back(hit);
            return list;
        }
    }
    let Some(url) = address(text, language) else {
        return Vec::new();
    };
    let asked = async {
        let response = http::client().get(url).send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        http::read_capped(response).await
    };
    let Ok(Some(body)) = tokio::time::timeout(WAIT, asked).await else {
        return Vec::new();
    };
    let list = suggestions::suggestions(&body);
    let mut kept = answers();
    kept.push_back((key, list.clone()));
    while kept.len() > CACHE {
        kept.pop_front();
    }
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
}
