//! Words searched for on this device, newest first, as the Flutter app keeps
//! them (lib/search_suggestions.dart `SearchHistory`), and what the search
//! box offers (lib/ui/app_shell.dart `_SearchFieldState._options`).

use nsh_core::prelude::*;
use serde_json::Value;

/// The most searches kept (`SearchHistory.limit`).
const LIMIT: usize = 50;
/// How many of the searches made before show while typing.
const RECENT_TYPING: usize = 3;

/// One line under a search box: a search made before, or YouTube's
/// suggestion.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SearchOption {
    /// The words.
    pub text: String,
    /// Searched for before on this device.
    pub recent: bool,
}

/// The searches made on this device.
#[module]
pub struct Searches;

#[module]
impl Searches {
    /// The stored searches; entries of the wrong shape are dropped.
    pub fn parse(raw: String) -> Vec<String> {
        let value: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        let list = value.as_array().into_iter().flatten();
        list.filter_map(Value::as_str)
            .filter(|q| !q.trim().is_empty())
            .take(LIMIT)
            .map(str::to_owned)
            .collect()
    }

    /// The text that keeps `searches`.
    pub fn stored(searches: Vec<String>) -> String {
        Value::from(searches).to_string()
    }

    /// `searches` with `query` first; none for an empty one.
    pub fn remember(searches: Vec<String>, query: String) -> Option<Vec<String>> {
        let text = query.trim();
        if text.is_empty() {
            return None;
        }
        let others = searches.into_iter().filter(|q| q != text);
        let first = std::iter::once(text.to_owned());
        Some(first.chain(others).take(LIMIT).collect())
    }

    /// `searches` without `query`.
    pub fn forget(searches: Vec<String>, query: String) -> Vec<String> {
        let mut searches = searches;
        searches.retain(|q| *q != query);
        searches
    }

    /// What the box offers for `typed`: the last `empty` searches with
    /// nothing typed; else the first few that start with it, then
    /// `suggested`, at most `most` together.
    pub fn options(
        searches: Vec<String>,
        typed: String,
        suggested: Vec<String>,
        empty: f64,
        most: f64,
    ) -> Vec<SearchOption> {
        let option = |text: String, recent: bool| SearchOption { text, recent };
        let text = typed.trim();
        if text.is_empty() {
            let last = searches.into_iter().take(empty as usize);
            return last.map(|q| option(q, true)).collect();
        }
        let lower = lumtub_extractor::filter::fold_name(text);
        let mine: Vec<String> = searches
            .into_iter()
            .filter(|q| q != text && lumtub_extractor::filter::fold_name(q).starts_with(&lower))
            .take(RECENT_TYPING)
            .collect();
        let theirs: Vec<SearchOption> = suggested
            .into_iter()
            .filter(|q| !mine.contains(q))
            .map(|q| option(q, false))
            .collect();
        let mine = mine.into_iter().map(|q| option(q, true));
        mine.chain(theirs).take(most as usize).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_newest_search_comes_first_and_once() {
        let kept = Searches::remember(list(&["a", "b"]), " b ".into());
        assert_eq!(kept, Some(list(&["b", "a"])));
        assert_eq!(Searches::remember(list(&["a"]), "  ".into()), None);
        assert_eq!(Searches::forget(list(&["a", "b"]), "a".into()), ["b"]);
        let stored = Searches::stored(list(&["a", "b"]));
        assert_eq!(stored, r#"["a","b"]"#);
        assert_eq!(Searches::parse(r#"["a"," ",3,"b"]"#.into()), ["a", "b"]);
        assert!(Searches::parse("{".into()).is_empty());
    }

    #[test]
    fn typing_offers_recent_matches_then_suggestions() {
        let kept = list(&["Cats", "cat food", "cat", "cathedral", "catalog", "dog"]);
        let texts = |typed: &str, suggested: &[&str], most: f64| {
            let found = Searches::options(kept.clone(), typed.into(), list(suggested), 2.0, most);
            found.into_iter().map(|o| o.text).collect::<Vec<_>>()
        };
        assert_eq!(texts(" ", &["x"], 10.0), ["Cats", "cat food"]);
        assert_eq!(
            texts("cat", &["cat food", "caterpillar"], 10.0),
            ["Cats", "cat food", "cathedral", "caterpillar"]
        );
        assert_eq!(texts("cat", &["caterpillar"], 2.0), ["Cats", "cat food"]);
    }
}
