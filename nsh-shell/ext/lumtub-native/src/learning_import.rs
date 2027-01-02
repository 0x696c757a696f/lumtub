//! Words the learner already knows, brought in so the subtitles stop
//! marking them and a video's difficulty counts them (lib/ui/learning/
//! known_import.dart, lib/learning/word_import.dart): from a deck of Anki
//! they studied, read through AnkiConnect, or from a word list; and exam
//! word lists with their levels. Only words come in; nothing goes to Anki.
//! The files are outside data: sizes and word counts are bounded by the
//! core's reader.

use lumtub_learning::word_import;
use lumtub_net::http;
use nsh_core::prelude::*;

use crate::learning::state;
use crate::learning_export::{AnkiError, decks, fields_of, studied_fields};
use crate::learning_store::write_atomic;
use crate::learning_text::{WordLevels, level_scale};
use crate::learning_video::LearningLog;
use crate::youtube::message;

/// How many words a list had and how many of them were new.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Imported {
    pub read: f64,
    pub added: f64,
}

/// Bringing in what is already known.
#[module]
pub struct KnownImport;

#[module]
impl KnownImport {
    /// The names of Anki's decks.
    pub async fn decks() -> Result<Vec<String>, String> {
        decks()
            .await
            .map_err(|e| failed("read the decks of Anki", e))
    }

    /// The field names of the first note of `deck`.
    pub async fn fields(deck: String) -> Result<Vec<String>, String> {
        fields_of(&deck)
            .await
            .map_err(|e| failed("read the decks of Anki", e))
    }

    /// Marks the words of `field` of the studied notes of `deck` as known
    /// in `language`.
    pub async fn from_anki(
        deck: String,
        field: String,
        mature: bool,
        language: String,
    ) -> Result<Imported, String> {
        let texts = studied_fields(&deck, &field, mature)
            .await
            .map_err(|e| failed("read the words from Anki", e))?;
        let words = word_import::words_of_fields(&texts, &language);
        if words.is_empty() {
            return Err(message("No studied words were found in this deck.", &[]));
        }
        Ok(keep(&language, &words, format!("Anki · {deck}")))
    }

    /// Marks the words of a word list as known in `language`.
    pub async fn from_list(text: String, language: String) -> Result<Imported, String> {
        apart(move || from_list(&text, language)).await
    }

    /// Keeps an exam word list (a word, then its level) as the learner's
    /// own for `language`; how many words it holds.
    pub async fn levels_from_list(text: String, language: String) -> Result<f64, String> {
        apart(move || levels_from_list(&text, language)).await
    }

    /// How many words the learner's own exam list for `language` holds, or
    /// -1 when that language's levels are an exam's own and take none.
    pub fn own_levels(language: String) -> f64 {
        match level_scale(&language) {
            Some((_, false)) => state()
                .own_levels
                .get(&language)
                .map_or(0.0, |l| l.len() as f64),
            _ => -1.0,
        }
    }

    /// Takes the learner's own exam list for `language` out; the estimate
    /// is back.
    pub fn forget_levels(language: String) {
        let mut s = state();
        if s.own_levels.remove(&language).is_some() {
            let _ = std::fs::remove_file(s.folder_of(&language).join("levels-mine.tsv"));
            s.changed();
        }
    }

    /// How many known words were brought in.
    pub fn imported() -> f64 {
        state().known.imported_len() as f64
    }

    /// Takes out every word brought in, leaving those marked by hand.
    pub fn forget() {
        let mut s = state();
        if s.known.forget_imported() {
            let _ = s.known.save();
            s.changed();
        }
    }
}

/// Logs why Anki could not be used; the sentence to show.
fn failed(what: &str, error: AnkiError) -> String {
    crate::app_warn!("Could not {what}: {error}");
    error.text(false)
}

/// Runs an import on a thread of its own: a list can hold many thousands
/// of words.
async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let done = http::runtime().spawn_blocking(work).await;
    let done = done.unwrap_or_else(|e| {
        crate::app_warn!("The import stopped: {e}");
        Err(message("No words were found in this file.", &[]))
    });
    if done.is_err() {
        crate::app_warn!("Could not import the words of a list");
    }
    done
}

/// Marks the words of a word list as known in `language`.
fn from_list(text: &str, language: String) -> Result<Imported, String> {
    let words = word_import::words_of_list(text, &language);
    if words.is_empty() {
        return Err(message("No words were found in this file.", &[]));
    }
    let detail = language.clone();
    Ok(keep(&language, &words, detail))
}

/// Keeps an exam word list (a word, then its level) as the learner's
/// own for `language`; how many words it holds.
fn levels_from_list(text: &str, language: String) -> Result<f64, String> {
    let levels = word_import::levels_of_list(text, &language);
    let none = || {
        message(
            "No words with a level were found. Each line needs the word, then a level such as B1.",
            &[],
        )
    };
    if levels.is_empty() {
        return Err(none());
    }
    let Some((names, _)) = level_scale(&language) else {
        return Err(none());
    };
    let kept: std::collections::BTreeMap<&str, u8> = levels
        .iter()
        .filter(|(w, l)| {
            !w.contains(['\t', '\r', '\n']) && *l >= 1 && usize::from(*l) <= names.len()
        })
        .map(|(w, l)| (w.as_str(), *l))
        .collect();
    if kept.is_empty() {
        return Err(none());
    }
    let tsv: Vec<String> = kept.iter().map(|(w, l)| format!("{w}\t{l}")).collect();
    let tsv = tsv.join("\n");
    let count = {
        let mut s = state();
        let file = s.folder_of(&language).join("levels-mine.tsv");
        write_atomic(&file, &tsv).map_err(|e| e.to_string())?;
        s.own_levels
            .insert(language.clone(), WordLevels::parse(&tsv));
        s.changed();
        kept.len()
    };
    LearningLog::add("levelList".into(), levels.len() as f64, language);
    Ok(count as f64)
}

fn keep(language: &str, words: &[String], detail: String) -> Imported {
    let added = {
        let mut s = state();
        let added = s.known.import_words(language, words);
        if added > 0 {
            let _ = s.known.save();
            s.changed();
        }
        added
    };
    LearningLog::add("knownWords".into(), words.len() as f64, detail);
    Imported {
        read: words.len() as f64,
        added: added as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_list_is_read_by_the_core() {
        assert_eq!(
            word_import::words_of_list("apple\nbanana\napple\n", "en"),
            ["apple", "banana"]
        );
    }
}
