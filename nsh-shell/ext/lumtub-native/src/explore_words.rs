//! An Explore search's words in the language its videos are looked for in
//! (lib/app/explore_controller.dart `_searchWordsIn`, lib/search_phrases.dart).
//! The zones' keywords are Chinese, which finds Chinese videos whatever
//! language is picked: they go by their English, and each phrase is put
//! into the language. The built-in zones' phrases come translated with
//! the app (assets/search_phrases.json); only a zone of the user's own
//! asks the translator, in one request a load, and its answers are kept
//! by the translations' store. A phrase that cannot be translated is
//! searched as it is.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumtub_discover::search_words as words;
use lumtub_extractor::filter::{self, Language};

/// The phrases one load asks the translator for at most.
const ASKED_MOST: usize = 30;
/// How long the translator may take before the words are searched as
/// they are.
const ASK_TIMEOUT: Duration = Duration::from_secs(8);

type Phrases = Arc<HashMap<String, String>>;

/// The bundled phrases of the language asked for last: one language's
/// stay in memory (about 60 KiB of the file's 2.4 MiB).
static BUNDLED: Mutex<Option<(String, Phrases)>> = Mutex::new(None);

/// How `language` is named in the bundled file and to the translator.
fn code(language: Language) -> String {
    format!("{language:?}").to_ascii_lowercase()
}

/// The bundled phrases in `target`, read off the runtime's threads the
/// first time.
async fn bundled(target: &str) -> Phrases {
    let known = BUNDLED.lock().expect("lock poisoned by a panic").clone();
    if let Some((_, phrases)) = known.filter(|(of, _)| of == target) {
        return phrases;
    }
    let wanted = target.to_owned();
    let read = tokio::task::spawn_blocking(move || {
        words::bundled_in(crate::youtube::SEARCH_PHRASES, &wanted)
    });
    let phrases = Arc::new(read.await.unwrap_or_default());
    *BUNDLED.lock().expect("lock poisoned by a panic") = Some((target.to_owned(), phrases.clone()));
    phrases
}

/// Each of `phrases` in `target`, as far as it is known: the bundled
/// ones at once, the rest asked of the translator together, a line each.
async fn translated(phrases: &[String], target: &str) -> HashMap<String, String> {
    let bundled = bundled(target).await;
    let mut out: HashMap<String, String> = phrases
        .iter()
        .filter_map(|p| Some((p.clone(), bundled.get(p)?.clone())))
        .collect();
    let missing: Vec<&String> = phrases
        .iter()
        .filter(|p| !p.trim().is_empty() && !out.contains_key(*p))
        .take(ASKED_MOST)
        .collect();
    if missing.is_empty() {
        return out;
    }
    let text = missing
        .iter()
        .map(|p| p.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let asked = crate::translate::translate_title(&text, target);
    match tokio::time::timeout(ASK_TIMEOUT, asked).await {
        Ok(Ok(answer)) if answer.lines().count() == missing.len() => {
            for (phrase, line) in missing.into_iter().zip(answer.lines()) {
                if !line.trim().is_empty() {
                    out.insert(phrase.clone(), line.trim().to_owned());
                }
            }
        }
        _ => crate::app_info!(
            "Explore: {} search phrases could not be put into {target}; searched as written",
            missing.len()
        ),
    }
    out
}

/// `queries` in `language`, or in traditional Chinese characters
/// (`traditional`); a query already in the language stays as it is.
pub(crate) async fn in_language(
    queries: Vec<String>,
    language: Language,
    traditional: bool,
) -> Vec<String> {
    let target = if traditional {
        "zh-TW".to_owned()
    } else {
        code(language)
    };
    let as_is: Vec<bool> = queries
        .iter()
        .map(|q| q.trim().is_empty() || (!traditional && filter::title_language(q) == language))
        .collect();
    let mut sources: Vec<String> = queries
        .iter()
        .zip(&as_is)
        .map(|(q, same)| {
            if *same || traditional {
                q.clone()
            } else {
                words::english_of(q)
            }
        })
        .collect();
    if !traditional && words::pivots_through_english(language) {
        let own = |source: &str, same: bool| {
            if same {
                Vec::new()
            } else {
                words::unpivoted_phrases_of(source)
            }
        };
        let unpivoted: Vec<String> = sources
            .iter()
            .zip(&as_is)
            .flat_map(|(s, same)| own(s, *same))
            .collect();
        if !unpivoted.is_empty() {
            let english = translated(&unpivoted, "en").await;
            for (source, same) in sources.iter_mut().zip(&as_is) {
                let own = own(source, *same);
                let put: Vec<String> = own.iter().filter_map(|p| english.get(p).cloned()).collect();
                if !own.is_empty() && put.len() == own.len() {
                    *source = words::with_english_of(source, &put);
                }
            }
        }
    }
    let asks = |phrase: &str| {
        words::translates_into(phrase, language) && words::glossary(phrase).is_none()
    };
    let phrases: Vec<Vec<String>> = sources.iter().map(|s| words::phrases_of(s)).collect();
    let mut wanted: Vec<String> = Vec::new();
    for phrase in phrases
        .iter()
        .zip(&as_is)
        .filter(|(_, same)| !**same)
        .flat_map(|(p, _)| p)
        .filter(|p| asks(p))
    {
        if !wanted.contains(phrase) {
            wanted.push(phrase.clone());
        }
    }
    let known = if wanted.is_empty() {
        HashMap::new()
    } else {
        translated(&wanted, &target).await
    };
    queries
        .into_iter()
        .enumerate()
        .map(|(i, query)| {
            if as_is[i] || (!phrases[i].iter().any(|p| asks(p)) && sources[i] == query) {
                return query;
            }
            let put: Vec<&str> = phrases[i]
                .iter()
                .map(|phrase| {
                    words::glossary(phrase)
                        .or_else(|| {
                            known
                                .get(phrase)
                                .filter(|_| asks(phrase))
                                .map(String::as_str)
                        })
                        .unwrap_or(phrase)
                })
                .collect();
            let result = words::words_of(&put);
            if result.is_empty() { query } else { result }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(queries: &[&str], language: Language) -> Vec<String> {
        let queries = queries.iter().map(|q| (*q).to_owned()).collect();
        lumtub_net::http::runtime().block_on(in_language(queries, language, false))
    }

    #[test]
    fn a_zones_chinese_keywords_are_searched_in_the_language_picked() {
        assert_eq!(
            put(&["基督宗教 Christianity"], Language::En),
            ["christianity"]
        );
        assert_eq!(
            put(&["基督宗教 Christianity"], Language::It),
            ["cristianesimo"]
        );
        assert_eq!(put(&["天主教 Catholic"], Language::En), ["catholic"]);
    }

    #[test]
    fn words_every_language_writes_alike_and_names_stay() {
        assert_eq!(put(&["Minecraft"], Language::It), ["Minecraft"]);
        assert_eq!(put(&[""], Language::It), [""]);
        let live = put(&["体育 直播"], Language::En);
        assert_eq!(live, ["sports live"]);
    }

    #[test]
    fn one_languages_bundled_phrases_are_kept() {
        let _ = put(&["基督宗教 Christianity"], Language::Fr);
        let kept = BUNDLED.lock().unwrap().clone().unwrap();
        assert_eq!(kept.0, "fr");
        assert!(kept.1.len() > 500);
    }
}
