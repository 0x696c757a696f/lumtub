//! An Explore search's words in the language its videos are looked for in
//! (lib/app/explore_controller.dart `_searchWordsIn`, lib/search_phrases.dart).
//! The zones' keywords are Chinese, which finds Chinese videos whatever
//! language is picked: they go by their English, and each phrase is put
//! into the language. The built-in zones' phrases come translated with
//! the app (assets/search_phrases.json); only a zone of the user's own
//! asks the translator, a few dozen lines a request, and each answer is
//! kept for good. A phrase that cannot be translated is searched as it is.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumtub_discover::search_words as words;
use lumtub_extractor::filter::Language;
use serde_json::{Map, Value};

/// The phrases in one request to the translator.
const LINES: usize = 30;
/// How long the translator may take before the words are searched as
/// they are.
const ASK_TIMEOUT: Duration = Duration::from_secs(15);
/// The translated phrases kept, `{language: {phrase: translation}}`.
const KEPT_FILE: &str = "search_phrases.json";
/// The phrases one language keeps at most; past it, it starts over.
const KEPT_MOST: usize = 2000;
/// Held while the kept phrases are read and written.
static KEPT: Mutex<()> = Mutex::new(());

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

/// Adds `learned` to the phrases `kept` has for `target`.
fn keep(kept: &mut Map<String, Value>, target: &str, learned: &[(String, String)]) {
    let of = kept
        .entry(target)
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(of) = of else { return };
    if of.len() + learned.len() > KEPT_MOST {
        of.clear();
    }
    for (phrase, line) in learned {
        of.insert(phrase.clone(), Value::String(line.clone()));
    }
}

/// The kept phrases, with `learned` added and saved when there are any.
async fn kept(target: &str, learned: Vec<(String, String)>) -> Map<String, Value> {
    let target = target.to_owned();
    let work = tokio::task::spawn_blocking(move || {
        let _turn = KEPT.lock().expect("lock poisoned by a panic");
        let mut all = match crate::ai_filter::read_json(KEPT_FILE) {
            Some(Value::Object(all)) => all,
            _ => Map::new(),
        };
        if !learned.is_empty() {
            keep(&mut all, &target, &learned);
            crate::ai_filter::write_json(KEPT_FILE, Value::Object(all.clone()));
        }
        match all.remove(&target) {
            Some(Value::Object(of)) => of,
            _ => Map::new(),
        }
    });
    work.await.unwrap_or_default()
}

/// Each of `phrases` in `target`, as far as it is known: the bundled and
/// the kept ones at once, the rest asked of the translator, a line each.
async fn translated(phrases: &[String], target: &str) -> HashMap<String, String> {
    let bundled = bundled(target).await;
    let mut out: HashMap<String, String> = phrases
        .iter()
        .filter_map(|p| Some((p.clone(), bundled.get(p)?.clone())))
        .collect();
    let wanted = |out: &HashMap<String, String>| -> Vec<String> {
        phrases
            .iter()
            .filter(|p| !p.trim().is_empty() && !out.contains_key(*p))
            .cloned()
            .collect()
    };
    if wanted(&out).is_empty() {
        return out;
    }
    let known = kept(target, Vec::new()).await;
    for phrase in wanted(&out) {
        if let Some(line) = known.get(&phrase).and_then(Value::as_str) {
            out.insert(phrase, line.to_owned());
        }
    }
    let mut learned = Vec::new();
    for asked in wanted(&out).chunks(LINES) {
        let text = asked.join("\n");
        let answer = crate::translate::translate_search_words(&text, target);
        let refused = match tokio::time::timeout(ASK_TIMEOUT, answer).await {
            Ok(Ok(answer)) if answer.lines().count() == asked.len() => {
                for (phrase, line) in asked.iter().zip(answer.lines()) {
                    if !line.trim().is_empty() {
                        learned.push((phrase.clone(), line.trim().to_owned()));
                    }
                }
                continue;
            }
            Ok(Ok(_)) => "the answer's lines did not match".to_owned(),
            Ok(Err(e)) => e.message,
            Err(_) => "no answer in time".to_owned(),
        };
        crate::app_info!(
            "Explore: {} search phrases could not be put into {target}; searched as written: {refused}",
            asked.len()
        );
        break;
    }
    if !learned.is_empty() {
        out.extend(learned.iter().cloned());
        kept(target, learned).await;
    }
    out
}

/// `queries` in `language`, or in traditional Chinese characters
/// (`traditional`): the core says which phrases it wants translated, those
/// in English first.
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
    let mut search = words::Search {
        queries,
        language: language as u32,
        traditional,
        ..words::Search::default()
    };
    let mut put = words::put(&search);
    if !put.english.is_empty() {
        search.english = translated(&put.english, "en").await;
        put = words::put(&search);
    }
    if !put.translate.is_empty() {
        search.translated = translated(&put.translate, &target).await;
        put = words::put(&search);
    }
    put.words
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
    fn translated_phrases_are_kept_up_to_a_cap() {
        let mut all = Map::new();
        keep(&mut all, "it", &[("cats".to_owned(), "gatti".to_owned())]);
        keep(&mut all, "it", &[("dogs".to_owned(), "cani".to_owned())]);
        assert_eq!(all["it"]["cats"], "gatti");
        let many: Vec<_> = (0..KEPT_MOST)
            .map(|i| (i.to_string(), i.to_string()))
            .collect();
        keep(&mut all, "it", &many);
        assert_eq!(all["it"].as_object().map(Map::len), Some(KEPT_MOST));
    }

    #[test]
    fn one_languages_bundled_phrases_are_kept() {
        let _ = put(&["基督宗教 Christianity"], Language::Fr);
        let kept = BUNDLED.lock().unwrap().clone().unwrap();
        assert_eq!(kept.0, "fr");
        assert!(kept.1.len() > 500);
    }
}
