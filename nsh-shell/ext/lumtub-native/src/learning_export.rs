//! What the vocabulary book gives out (lib/ui/learning/learning_page.dart
//! `_export`, lib/learning/vocabulary.dart `vocabularyCsv`,
//! anki_package.dart, anki_connect.dart, anki_send.dart): a CSV file, an Anki
//! package with each line's sound and each video's picture, and notes sent
//! straight into Anki through AnkiConnect, which listens on this computer
//! only. Each is noted in the learning log.

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use lumtub_net::http;
use nsh_core::access::Access;
use nsh_core::image::{DEFAULT_DISK_CACHE_SIZE, DiskCache, Lookup};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::learning::state;
use crate::learning_anki_card::{
    BACK, CARD_NAME, DECK_ID, DECK_NAME, Entry, FIELDS, FRONT, MODEL_ID, MODEL_NAME, STYLE_MARKER,
    css, frame_name, guid, note_fields, picture_name, sound_name, tags,
};
use crate::learning_media::{frame_of, sound_of};
use crate::learning_store::Word;
use crate::learning_video::LearningLog;
use crate::youtube::message;

const ADDRESS: &str = "http://127.0.0.1:8765";
/// The notes asked about at a time when reading what a deck holds.
const CHUNK: usize = 200;
/// How much of a studied deck is read.
const STUDIED_LIMIT: usize = 50_000;

/// Why AnkiConnect could not be used.
pub(crate) enum AnkiError {
    NotRunning,
    Said(String),
}

impl AnkiError {
    /// The message for the page; `file` when the Anki file is what to use
    /// instead, else a word list.
    pub fn text(&self, file: bool) -> String {
        match self {
            AnkiError::NotRunning if file => message(
                "Anki did not answer. Open Anki with the AnkiConnect add-on (code 2055492159), or use the Anki file instead.",
                &[],
            ),
            AnkiError::NotRunning => message(
                "Anki did not answer. Open Anki with the AnkiConnect add-on (code 2055492159), or use a word list instead.",
                &[],
            ),
            AnkiError::Said(detail) => message("Anki said: {0}", &[detail]),
        }
    }
}

/// For the log: no words or paths of the learner's.
impl std::fmt::Display for AnkiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnkiError::NotRunning => f.write_str("Anki did not answer"),
            AnkiError::Said(detail) => f.write_str(detail),
        }
    }
}

/// One call of AnkiConnect's API.
pub(crate) async fn call(action: &str, params: Value) -> Result<Value, AnkiError> {
    let response = http::client()
        .post(ADDRESS)
        .header("content-type", "application/json")
        .body(json!({"action": action, "version": 6, "params": params}).to_string())
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|_| AnkiError::NotRunning)?;
    let status = response.status();
    let body = http::read_capped(response)
        .await
        .filter(|b| b.len() <= 4 << 20);
    let Some(body) = body.filter(|_| status.is_success()) else {
        return Err(AnkiError::Said(format!(
            "AnkiConnect HTTP {}",
            status.as_u16()
        )));
    };
    let answer: Value = serde_json::from_slice(&body)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| AnkiError::Said("AnkiConnect answered oddly".into()))?;
    match answer["error"].as_str() {
        Some(error) => Err(AnkiError::Said(error.to_owned())),
        None => Ok(answer["result"].clone()),
    }
}

/// Makes sure the Lumtub note type is in Anki with its fields, and brings
/// its style and templates up to date while the style still starts with
/// the marker line.
async fn note_type() -> Result<(), AnkiError> {
    let names = call("modelNames", json!({})).await?;
    let names = names
        .as_array()
        .ok_or_else(|| AnkiError::Said("No note types".into()))?;
    let style = css();
    if !names.iter().any(|n| n == MODEL_NAME) {
        call(
            "createModel",
            json!({"modelName": MODEL_NAME, "inOrderFields": FIELDS, "css": style, "isCloze": false,
                "cardTemplates": [{"Name": CARD_NAME, "Front": FRONT, "Back": BACK}]}),
        )
        .await?;
        return Ok(());
    }
    let fields = call("modelFieldNames", json!({"modelName": MODEL_NAME})).await?;
    let fields = fields
        .as_array()
        .ok_or_else(|| AnkiError::Said("The Lumtub note type has no fields".into()))?;
    for (i, field) in FIELDS.iter().enumerate() {
        if !fields.iter().any(|f| f == field) {
            call(
                "modelFieldAdd",
                json!({"modelName": MODEL_NAME, "fieldName": field, "index": i}),
            )
            .await?;
        }
    }
    let styling = call("modelStyling", json!({"modelName": MODEL_NAME})).await?;
    let kept = styling["css"].as_str().unwrap_or_default();
    if kept != style && kept.starts_with(&STYLE_MARKER[..21]) {
        call(
            "updateModelStyling",
            json!({"model": {"name": MODEL_NAME, "css": style}}),
        )
        .await?;
        let templates = call("modelTemplates", json!({"modelName": MODEL_NAME})).await?;
        if let Some(only) = templates.as_object().filter(|t| t.len() == 1) {
            let name = only.keys().next().cloned().unwrap_or_default();
            call(
                "updateModelTemplates",
                json!({"model": {"name": MODEL_NAME, "templates": {name: {"Front": FRONT, "Back": BACK}}}}),
            )
            .await?;
        }
    }
    Ok(())
}

/// The names of Anki's decks, sorted.
pub(crate) async fn decks() -> Result<Vec<String>, AnkiError> {
    call("version", json!({})).await?;
    let names = call("deckNames", json!({})).await?;
    let mut names: Vec<String> = names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect();
    names.sort();
    Ok(names)
}

/// A deck as a search term, its special characters escaped.
fn deck_term(deck: &str) -> String {
    let mut out = String::from("deck:\"");
    for c in deck.chars() {
        if matches!(c, '"' | '*' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The names of the fields of a deck's first note, in order.
pub(crate) async fn fields_of(deck: &str) -> Result<Vec<String>, AnkiError> {
    let ids = call("findNotes", json!({"query": deck_term(deck)})).await?;
    let Some(first) = ids.as_array().and_then(|i| i.first()) else {
        return Ok(Vec::new());
    };
    let notes = call("notesInfo", json!({"notes": [first]})).await?;
    let mut named: Vec<(String, i64)> = notes[0]["fields"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, v)| (name.clone(), v["order"].as_i64().unwrap_or(0)))
        .collect();
    named.sort_by_key(|n| n.1);
    Ok(named.into_iter().map(|n| n.0).collect())
}

/// The `field` of each note of `deck` that was studied (not new), or only
/// the mature ones; the first field when the note has none of that name.
pub(crate) async fn studied_fields(
    deck: &str,
    field: &str,
    mature: bool,
) -> Result<Vec<String>, AnkiError> {
    call("version", json!({})).await?;
    let query = format!(
        "{} {}",
        deck_term(deck),
        if mature { "prop:ivl>=21" } else { "-is:new" }
    );
    let ids = call("findNotes", json!({"query": query})).await?;
    let wanted: Vec<&Value> = ids
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i.is_i64() || i.is_u64())
        .take(STUDIED_LIMIT)
        .collect();
    let mut out = Vec::new();
    for chunk in wanted.chunks(CHUNK) {
        let notes = call("notesInfo", json!({"notes": chunk})).await?;
        for note in notes.as_array().into_iter().flatten() {
            let Some(fields) = note["fields"].as_object() else {
                continue;
            };
            let chosen = fields
                .get(field)
                .or_else(|| fields.values().find(|f| f["order"] == 0));
            if let Some(value) = chosen.and_then(|c| c["value"].as_str()) {
                out.push(value.to_owned());
            }
        }
    }
    Ok(out)
}

/// The words of the book to give out: the ones named, or all of them.
fn chosen(keys: &[String]) -> Vec<Word> {
    let s = state();
    s.book
        .words()
        .iter()
        .filter(|w| keys.is_empty() || keys.contains(&crate::learning_store::word_key(w)))
        .cloned()
        .collect()
}

/// Where NSH keeps the pictures it has shown. Only on the engine's thread.
fn picture_cache() -> Option<DiskCache> {
    let folder = nsh_core::cache_dir()?.join("images");
    DiskCache::open(folder, DEFAULT_DISK_CACHE_SIZE)
}

/// The picture at `url` as `cache` holds it, however old: a video's cover
/// hardly changes.
fn cached_picture(cache: &DiskCache, url: &str) -> Option<Vec<u8>> {
    let access = Access::all();
    let data = match cache.lookup(url, &access) {
        Lookup::Fresh(data) => data,
        Lookup::Stale(_) => cache.complete(url, &access, Err(String::new())).ok()?,
        Lookup::Miss => return None,
    };
    Some(data.bytes().to_vec())
}

/// The picture of a video for its notes, from the cache of pictures shown
/// first: the bytes and whether they are WebP; none when it cannot be had.
async fn picture_of(video: &str, cache: Option<&DiskCache>) -> Option<(Vec<u8>, bool)> {
    let url = format!("https://i.ytimg.com/vi/{video}/mqdefault.jpg");
    let kept = match cache {
        Some(cache) => {
            let (cache, url) = (cache.clone(), url.clone());
            let work = move || cached_picture(&cache, &url);
            http::runtime().spawn_blocking(work).await.ok().flatten()
        }
        None => None,
    };
    if let Some(bytes) = kept {
        return Some(with_format(bytes));
    }
    let response = http::client()
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()
        .filter(|r| r.status().is_success())?;
    let bytes = http::read_capped(response)
        .await
        .filter(|b| !b.is_empty())?;
    Some(with_format(bytes))
}

/// `bytes` with whether they are WebP.
fn with_format(bytes: Vec<u8>) -> (Vec<u8>, bool) {
    let webp = bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    (bytes, webp)
}

/// A field as CSV holds it: quoted when it has a comma, quote or line
/// break or spaces at its ends.
fn csv_field(text: &str) -> String {
    let clean = text.replace("\r\n", "\n");
    if clean.contains(['"', ',', '\n', '\r']) || clean != clean.trim() {
        format!("\"{}\"", clean.replace('"', "\"\""))
    } else {
        clean
    }
}

/// The words as CSV with a header row, for spreadsheets; it starts with a
/// byte order mark so they read it as UTF-8.
fn csv_of(words: &[Word]) -> String {
    let mut out =
        String::from("\u{feff}word,reading,meaning,sentence,translation,video,time,link\r\n");
    for word in words {
        let e = Entry(word);
        let row = [
            e.word().to_owned(),
            word.get("reading")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            e.meaning().to_owned(),
            if e.is_sentence() {
                String::new()
            } else {
                e.sentence().to_owned()
            },
            e.translation().to_owned(),
            e.title().to_owned(),
            e.clock(),
            e.link(),
        ];
        out.push_str(&row.map(|f| csv_field(&f)).join(","));
        out.push_str("\r\n");
    }
    out
}

fn download(name: &str) -> Result<std::path::PathBuf, String> {
    crate::local_files::export_staging(name)
}

/// Giving the book out.
#[module]
pub struct LearningExport;

#[module]
impl LearningExport {
    /// Writes the words as a CSV file to hand out; its path.
    pub fn csv() -> Result<String, String> {
        let words = chosen(&[]);
        let path = download("lumtub-vocabulary.csv")?;
        std::fs::write(&path, csv_of(&words)).map_err(|e| e.to_string())?;
        LearningLog::add("csv".into(), words.len() as f64, String::new());
        Ok(path.display().to_string())
    }

    /// Writes the words as an Anki package to hand out, with the
    /// sound of each line and the picture of each video; its path.
    pub async fn anki_file() -> Result<String, String> {
        let cache = picture_cache();
        let words = chosen(&[]);
        let scratch = std::env::temp_dir().join(format!("lumtub-apkg-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
        let made = anki_package(&words, &scratch, cache).await;
        let _ = std::fs::remove_dir_all(&scratch);
        if let Err(e) = &made {
            crate::app_warn!("Could not write the Anki file: {e}");
        }
        let path = made?;
        LearningLog::add("ankiFile".into(), words.len() as f64, String::new());
        Ok(path)
    }

    /// Sends the words named (all, when none) into Anki through
    /// AnkiConnect; how many were new there.
    pub async fn anki_send(keys: Vec<String>) -> Result<f64, String> {
        let cache = picture_cache();
        let words = chosen(&keys);
        let added = send(&words, cache).await.map_err(|e| {
            crate::app_warn!("Could not send words to Anki: {e}");
            e.text(true)
        })?;
        if added > 0 {
            LearningLog::add("ankiSend".into(), added as f64, String::new());
        }
        Ok(added as f64)
    }
}

async fn anki_package(
    words: &[Word],
    scratch: &std::path::Path,
    cache: Option<DiskCache>,
) -> Result<String, String> {
    let out = download("lumtub-vocabulary.apkg")?;
    let folder = state().data();
    let mut media: Vec<Value> = Vec::new();
    let mut pictures: HashMap<String, String> = HashMap::new();
    let mut notes: Vec<Value> = Vec::new();
    for word in words {
        let e = Entry(word);
        let key = e.key();
        let mut audio = String::new();
        let sound = sound_of(&folder, &key);
        if sound.exists() {
            audio = sound_name(&e);
            media.push(json!({"name": audio, "path": sound.display().to_string()}));
        }
        let mut image = String::new();
        let frame = frame_of(&folder, &key);
        if frame.exists() {
            image = frame_name(&e);
            media.push(json!({"name": image, "path": frame.display().to_string()}));
        } else if !e.video().is_empty() {
            if !pictures.contains_key(e.video()) {
                let mut name = String::new();
                if let Some((bytes, webp)) = picture_of(e.video(), cache.as_ref()).await {
                    name = picture_name(e.video(), webp);
                    let path = scratch.join(&name);
                    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                    media.push(json!({"name": name, "path": path.display().to_string()}));
                }
                pictures.insert(e.video().to_owned(), name);
            }
            image = pictures[e.video()].clone();
        }
        notes.push(
            json!({"guid": guid(&e), "fields": note_fields(&e, &audio, &image),
            "tags": tags(&e), "modified": e.added()}),
        );
    }
    let package = json!({"out": out.display().to_string(),
        "model": {"id": MODEL_ID, "name": MODEL_NAME, "fields": FIELDS,
            "templates": [{"name": CARD_NAME, "front": FRONT, "back": BACK}], "css": css()},
        "deck": {"id": DECK_ID, "name": DECK_NAME}, "notes": notes, "media": media});
    let package = serde_json::from_value(package).map_err(|e| e.to_string())?;
    // It reads every sound and picture and packs them: off this thread.
    lumtub_net::http::runtime()
        .spawn_blocking(move || lumtub_learning::anki::write(&package))
        .await
        .map_err(|e| e.to_string())??;
    Ok(out.display().to_string())
}

/// Sends `words` as new notes to the Lumtub deck; how many Anki took.
async fn send(words: &[Word], cache: Option<DiskCache>) -> Result<usize, AnkiError> {
    if words.is_empty() {
        return Ok(0);
    }
    call("version", json!({})).await?;
    call("createDeck", json!({"deck": DECK_NAME})).await?;
    note_type().await?;
    let mut notes: Vec<Value> = words
        .iter()
        .map(|w| {
            let e = Entry(w);
            let fields: serde_json::Map<String, Value> = FIELDS
                .iter()
                .zip(note_fields(&e, "", ""))
                .map(|(name, value)| ((*name).to_owned(), json!(value)))
                .collect();
            json!({"deckName": DECK_NAME, "modelName": MODEL_NAME, "fields": fields, "tags": tags(&e),
                "options": {"allowDuplicate": false, "duplicateScope": "deck"}})
        })
        .collect();
    let can = call("canAddNotes", json!({"notes": notes})).await?;
    let fresh: Vec<usize> = (0..notes.len())
        .filter(|i| can.get(*i) == Some(&Value::Bool(true)))
        .collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    let folder = state().data();
    let data = |path: &std::path::Path| {
        std::fs::read(path).map(|b| base64::engine::general_purpose::STANDARD.encode(b))
    };
    let mut pictures: HashMap<String, Option<(String, String)>> = HashMap::new();
    for &i in &fresh {
        let e = Entry(&words[i]);
        let key = e.key();
        // Sounds are read only for the words Anki does not have yet.
        if let Ok(sound) = data(&sound_of(&folder, &key)) {
            notes[i]["audio"] =
                json!([{"data": sound, "filename": sound_name(&e), "fields": ["Audio"]}]);
        }
        // The frame the word was seen in, else the video's picture, shared
        // by the words of one video.
        if let Ok(frame) = data(&frame_of(&folder, &key)) {
            notes[i]["picture"] =
                json!([{"data": frame, "filename": frame_name(&e), "fields": ["Picture"]}]);
            continue;
        }
        if e.video().is_empty() {
            continue;
        }
        if !pictures.contains_key(e.video()) {
            let file = picture_of(e.video(), cache.as_ref())
                .await
                .map(|(bytes, webp)| {
                    (
                        base64::engine::general_purpose::STANDARD.encode(bytes),
                        picture_name(e.video(), webp),
                    )
                });
            pictures.insert(e.video().to_owned(), file);
        }
        if let Some((bytes, name)) = &pictures[e.video()] {
            notes[i]["picture"] = json!([{"data": bytes, "filename": name, "fields": ["Picture"]}]);
        }
    }
    let ask: Vec<&Value> = fresh.iter().map(|i| &notes[*i]).collect();
    let added = call("addNotes", json!({"notes": ask})).await?;
    Ok(added
        .as_array()
        .map_or(0, |a| a.iter().filter(|id| !id.is_null()).count()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_what_needs_it_and_starts_with_a_byte_order_mark() {
        let word = json!({"word": "a,b", "meaning": "say \"hi\"", "ms": 61_000, "video": "abcdefghijk", "title": "T"});
        let csv = csv_of(&[word.as_object().cloned().unwrap_or_default()]);
        assert!(csv.starts_with("\u{feff}word,reading,"));
        assert!(csv.ends_with("\"a,b\",,\"say \"\"hi\"\"\",,,T,1:01,https://www.youtube.com/watch?v=abcdefghijk&t=60s\r\n"));
    }

    #[test]
    fn deck_terms_escape_the_search_characters() {
        assert_eq!(deck_term("a_b\"c"), "deck:\"a\\_b\\\"c\"");
    }
}
