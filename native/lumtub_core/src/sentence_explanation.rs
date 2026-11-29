//! AI 讲这句: a model's explanation of one subtitle line, read into a fixed
//! shape. The answer comes from an AI service, so it is outside data: it may
//! think aloud first, wrap its JSON in a code fence, write prose instead, or
//! send far more than asked. Every list and text is cut to a bound here, so
//! what reaches the interface is small and of known types.

use std::ffi::c_char;

use serde_json::{Map, Value, json};

use crate::taste::{give, text};

/// Most characters of a reply read at all.
const MAX_REPLY: usize = 64 * 1024;

/// Most items kept in each list.
const MAX_ITEMS: usize = 8;

/// The reply without what reasoning models write before answering.
fn without_thinking(reply: &str) -> String {
    let mut out = String::with_capacity(reply.len());
    let mut rest = reply;
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        match rest[start..].find("</think>") {
            Some(end) => rest = &rest[start + end + "</think>".len()..],
            // Thinking that never ended holds no answer.
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// [text] trimmed and cut to [most] characters, with an ellipsis when cut.
fn capped(text: &str, most: usize) -> String {
    let trimmed = text.trim();
    match trimmed.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &trimmed[..at]),
        None => trimmed.to_string(),
    }
}

fn string(object: &Map<String, Value>, name: &str, most: usize) -> String {
    object
        .get(name)
        .and_then(Value::as_str)
        .map_or_else(String::new, |s| capped(s, most))
}

fn strings(object: &Map<String, Value>, name: &str, most: usize) -> Vec<String> {
    let Some(Value::Array(items)) = object.get(name) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(|s| capped(s, most))
        .filter(|s| !s.is_empty())
        .take(MAX_ITEMS)
        .collect()
}

/// The objects of the list [name], each with the string [fields] (name,
/// most characters); an item whose first field is empty is left out.
fn objects(object: &Map<String, Value>, name: &str, fields: &[(&str, usize)]) -> Vec<Value> {
    let Some(Value::Array(items)) = object.get(name) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_object)
        .map(|item| {
            fields
                .iter()
                .map(|(field, most)| {
                    (
                        (*field).to_string(),
                        Value::String(string(item, field, *most)),
                    )
                })
                .collect::<Map<String, Value>>()
        })
        .filter(|item| {
            item.get(fields[0].0)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
        })
        .take(MAX_ITEMS)
        .map(Value::Object)
        .collect()
}

/// The mistakes learners make: objects with the wrong and the right way
/// and why; a plain string, as an older prompt asked for, is kept as the
/// note alone. An item with none of the three is left out.
fn mistakes(object: &Map<String, Value>) -> Vec<Value> {
    let Some(Value::Array(items)) = object.get("mistakes") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::String(note) => Some((String::new(), String::new(), capped(note, 600))),
            Value::Object(fields) => Some((
                string(fields, "wrong", 300),
                string(fields, "right", 300),
                string(fields, "note", 600),
            )),
            _ => None,
        })
        .filter(|(wrong, right, note)| !(wrong.is_empty() && right.is_empty() && note.is_empty()))
        .take(MAX_ITEMS)
        .map(|(wrong, right, note)| json!({ "wrong": wrong, "right": right, "note": note }))
        .collect()
}

/// The explanation in a JSON object the model wrote, or None when it has
/// none of the parts asked for.
fn from_object(object: &Map<String, Value>) -> Option<Value> {
    let translation = string(object, "translation", 1200);
    let meaning = string(object, "meaning", 1200);
    let parts = objects(
        object,
        "parts",
        &[("text", 200), ("role", 40), ("meaning", 300), ("note", 300)],
    );
    let grammar = strings(object, "grammar", 600);
    let why = string(object, "why", 1200);
    let alternatives = objects(object, "alternatives", &[("text", 300), ("note", 400)]);
    let mistakes = mistakes(object);
    let words = objects(
        object,
        "words",
        &[
            ("word", 80),
            ("reading", 120),
            ("meaning", 300),
            ("pos", 30),
        ],
    );
    let empty = translation.is_empty()
        && meaning.is_empty()
        && parts.is_empty()
        && grammar.is_empty()
        && why.is_empty()
        && alternatives.is_empty()
        && mistakes.is_empty()
        && words.is_empty();
    (!empty).then(|| {
        json!({
            "translation": translation,
            "meaning": meaning,
            "parts": parts,
            "grammar": grammar,
            "why": why,
            "alternatives": alternatives,
            "mistakes": mistakes,
            "words": words,
            "text": "",
        })
    })
}

/// The model's [reply] as an explanation: its JSON object (from the first
/// `{` to the last `}`, code fence or not) when it wrote one with the
/// parts asked for, else its words as `text`. Linear in the reply's
/// length, read up to [MAX_REPLY] characters.
pub fn explanation(reply: &str) -> Value {
    let reply = capped(reply, MAX_REPLY);
    let clean = without_thinking(&reply);
    let clean = clean.trim();
    if let (Some(start), Some(end)) = (clean.find('{'), clean.rfind('}'))
        && start < end
        && let Ok(Value::Object(object)) = serde_json::from_str::<Value>(&clean[start..=end])
        && let Some(found) = from_object(&object)
    {
        return found;
    }
    json!({ "text": capped(clean, 6000) })
}

/// [explanation] of the model's reply, given as UTF-8 text; answers the
/// explanation as JSON. Free it with [crate::taste::lumtub_string_free].
///
/// # Safety
/// [reply] points at [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_sentence_explanation(
    reply: *const u8,
    length: usize,
) -> *mut c_char {
    // SAFETY: the caller passes [length] readable bytes at [reply].
    let reply = unsafe { text(reply, length) };
    give(explanation(reply).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_in_a_fence_after_thinking_is_read() {
        let reply = "<think>hmm {\"meaning\": \"no\"}</think>```json\n{\"translation\": \"我们走吧\", \
                     \"grammar\": [\"Let's + verb: a suggestion\", 3, \"\"], \"why\": \"casual\", \
                     \"alternatives\": [{\"text\": \"Shall we go?\", \"note\": \"politer\"}, {\"note\": \"no text\"}], \
                     \"words\": [{\"word\": \"go\", \"meaning\": \"走\"}]}\n```";
        let found = explanation(reply);
        assert_eq!(found["translation"], "我们走吧");
        assert_eq!(found["meaning"], "");
        assert_eq!(found["grammar"], json!(["Let's + verb: a suggestion"]));
        assert_eq!(
            found["alternatives"],
            json!([{ "text": "Shall we go?", "note": "politer" }])
        );
        assert_eq!(
            found["words"],
            json!([{ "word": "go", "reading": "", "meaning": "走", "pos": "" }])
        );
        assert_eq!(found["text"], "");
    }

    #[test]
    fn parts_and_mistakes_are_read_in_either_shape() {
        let reply = json!({
            "parts": [
                { "text": "Curiosity", "role": "主语", "meaning": "好奇心" },
                { "role": "no text" },
                { "text": "is the engine", "role": "谓语", "meaning": 5 }
            ],
            "mistakes": [
                { "wrong": "Curiosity is engine", "right": "Curiosity is the engine", "note": "要加 the" },
                "an older plain mistake",
                {},
                7
            ]
        })
        .to_string();
        let found = explanation(&reply);
        assert_eq!(
            found["parts"],
            json!([
                { "text": "Curiosity", "role": "主语", "meaning": "好奇心", "note": "" },
                { "text": "is the engine", "role": "谓语", "meaning": "", "note": "" }
            ])
        );
        assert_eq!(
            found["mistakes"],
            json!([
                { "wrong": "Curiosity is engine", "right": "Curiosity is the engine", "note": "要加 the" },
                { "wrong": "", "right": "", "note": "an older plain mistake" }
            ])
        );
    }

    #[test]
    fn prose_stays_prose() {
        assert_eq!(explanation("It means hello.")["text"], "It means hello.");
        // JSON without any part asked for is not an explanation.
        assert_eq!(explanation("{\"a\": 1}")["text"], "{\"a\": 1}");
        assert_eq!(
            explanation("<think>never ends {\"meaning\": \"x\"}")["text"],
            ""
        );
    }

    #[test]
    fn long_answers_are_cut() {
        let many: Vec<String> = (0..50).map(|i| format!("point {i}")).collect();
        let reply = json!({ "meaning": "m".repeat(5000), "mistakes": many }).to_string();
        let found = explanation(&reply);
        assert_eq!(
            found["meaning"].as_str().map(|s| s.chars().count()),
            Some(1201)
        );
        assert_eq!(found["mistakes"].as_array().map(Vec::len), Some(MAX_ITEMS));
        let prose = "word ".repeat(10_000);
        assert_eq!(
            explanation(&prose)["text"]
                .as_str()
                .map(|s| s.chars().count()),
            Some(6001)
        );
    }
}
