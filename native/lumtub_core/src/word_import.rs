//! Words brought in as known from somewhere else: the word field of an
//! Anki deck's notes, or a word list (one word a line, or a table whose
//! first column is the word, as Anki's "Notes in Plain Text" export
//! writes it). Both are outside data: every step is linear in its length
//! and the number of words is bounded.

use std::collections::HashSet;
use std::ffi::c_char;

use serde::Deserialize;
use serde_json::json;

use crate::taste::{give, text};

/// Longer than this (in characters) is a sentence or a definition, not a word.
pub const MAX_CHARS: usize = 48;

/// Most words one import gives, so a wrong file cannot fill the memory.
pub const MAX_WORDS: usize = 200_000;

/// Articles a noun is often written with in a word list, and `to` before
/// an English verb, by language.
fn articles(language: &str) -> &'static [&'static str] {
    match language {
        "de" => &["der", "die", "das", "den", "dem", "des", "ein", "eine"],
        "fr" => &["le", "la", "les", "un", "une"],
        "es" => &["el", "la", "los", "las", "un", "una"],
        "it" => &["il", "lo", "la", "i", "gli", "le", "un", "uno", "una"],
        "pt" => &["o", "a", "os", "as", "um", "uma"],
        "en" => &["to", "a", "an", "the"],
        _ => &[],
    }
}

/// [text] with Anki's cloze marks (`{{c1::word::hint}}`) replaced by
/// their word.
fn without_cloze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{c") {
        let after = &rest[start + 3..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let Some(body) = after[digits..].strip_prefix("::").filter(|_| digits > 0) else {
            out.push_str(&rest[..start + 3]);
            rest = after;
            continue;
        };
        let Some(end) = body.find("}}") else {
            out.push_str(&rest[..start + 3]);
            rest = after;
            continue;
        };
        out.push_str(&rest[..start]);
        let inner = &body[..end];
        out.push_str(inner.split("::").next().unwrap_or(inner));
        rest = &body[end + 2..];
    }
    out.push_str(rest);
    out
}

/// [text] without what lies between `<` and `>` or `[` and `]` (tags,
/// sounds, furigana readings); a `<br>` or a `<div>` becomes a new line.
fn without_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let Some(start) = rest.find(['<', '[']) else {
            out.push_str(rest);
            break;
        };
        let close = if rest.as_bytes()[start] == b'<' {
            '>'
        } else {
            ']'
        };
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find(close) else {
            // An unclosed mark: the rest is not a word anyway.
            break;
        };
        let mark = &rest[start..start + end + 1];
        let tag = mark.to_ascii_lowercase();
        if tag.starts_with("<br") || tag.starts_with("<div") || tag.starts_with("</div") {
            out.push('\n');
        } else if tag.starts_with("[sound:") {
            out.push(' ');
        }
        rest = &rest[start + end + 1..];
    }
    out
}

fn without_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The word in an Anki field or a list's cell, or None when it holds
/// none: tags, sounds, furigana and cloze marks taken off, the first line
/// only, the part before a comma, slash or semicolon, and an article
/// before a noun (`der Hund`) or `to` before a verb left out.
pub fn word_of(field: &str, language: &str) -> Option<String> {
    // Control characters (a NUL most of all) never reach a word.
    let printable: String = field
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect();
    let clean = without_entities(&without_marks(&without_cloze(&printable)));
    let first = clean
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let cut = first
        .find([',', ';', '/', '，', '；', '、'])
        .filter(|&at| at > 0);
    let head = cut.map_or(first, |at| &first[..at]);
    let parts: Vec<&str> = head.split_whitespace().collect();
    let mut word = parts.join(" ");
    let articles = articles(language);
    if let [article, noun] = parts.as_slice()
        && articles.contains(&article.to_lowercase().as_str())
    {
        word = (*noun).to_string();
    }
    // French and Italian l'homme, un'amica: the word after the apostrophe.
    if !articles.is_empty() {
        let lower = word.to_lowercase();
        for elided in ["l'", "l’", "un'", "un’"] {
            if lower.starts_with(elided) && word.len() > elided.len() {
                word = word[elided.len()..].to_string();
                break;
            }
        }
    }
    let chars = word.chars().count();
    if chars == 0 || chars > MAX_CHARS || !word.chars().any(char::is_alphabetic) {
        return None;
    }
    Some(word)
}

/// The first cell of a list's [line]: before a tab, else before a comma or
/// semicolon outside quotes; quotes taken off.
fn first_cell(line: &str) -> String {
    if let Some(at) = line.find('\t') {
        return unquoted(&line[..at]);
    }
    if let Some(body) = line.strip_prefix('"') {
        // "a ""quoted"" cell",...: doubled quotes stand for one.
        let mut cell = String::new();
        let mut chars = body.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                    continue;
                }
                return cell;
            }
            cell.push(c);
        }
        return cell;
    }
    let end = line.find([',', ';']).unwrap_or(line.len());
    line[..end].trim().to_string()
}

fn unquoted(cell: &str) -> String {
    let trimmed = cell.trim();
    match trimmed.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(inner) => inner.replace("\"\"", "\""),
        None => trimmed.to_string(),
    }
}

/// The words of a word list [text], each once (ignoring case), in order;
/// lines starting with `#` (Anki's export header) left out. At most
/// [MAX_WORDS].
pub fn words_of_list(text: &str, language: &str) -> Vec<String> {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    unique(lines.filter_map(|line| word_of(&first_cell(line), language)))
}

/// The words in Anki [fields], each once (ignoring case), at most [MAX_WORDS].
pub fn words_of_fields(fields: &[String], language: &str) -> Vec<String> {
    unique(fields.iter().filter_map(|field| word_of(field, language)))
}

fn unique(words: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for word in words {
        if out.len() >= MAX_WORDS {
            break;
        }
        if seen.insert(word.to_lowercase()) {
            out.push(word);
        }
    }
    out
}

#[derive(Deserialize)]
struct Request {
    language: String,
    /// A word list's text.
    #[serde(default)]
    list: Option<String>,
    /// Anki fields, as AnkiConnect gives them (HTML).
    #[serde(default)]
    fields: Vec<String>,
}

/// The words of a word list or of Anki fields, from JSON
/// `{language, list}` or `{language, fields}`; answers `{"words"}` or
/// `{"error"}`. Free it with [crate::taste::lumtub_string_free].
///
/// # Safety
/// [json] points at [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_known_words(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: the caller passes [length] readable bytes at [json].
    let request = unsafe { text(json, length) };
    give(match serde_json::from_str::<Request>(request) {
        Ok(Request {
            language,
            list: Some(list),
            ..
        }) => json!({ "words": words_of_list(&list, &language) }).to_string(),
        Ok(Request {
            language, fields, ..
        }) => json!({ "words": words_of_fields(&fields, &language) }).to_string(),
        Err(error) => json!({ "error": error.to_string() }).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anki_fields_give_their_word() {
        assert_eq!(word_of("<b>Hund</b>", "de").as_deref(), Some("Hund"));
        assert_eq!(word_of("der Hund", "de").as_deref(), Some("Hund"));
        assert_eq!(word_of("to run", "en").as_deref(), Some("run"));
        assert_eq!(word_of(" 食[た]べる", "ja").as_deref(), Some("食べる"));
        assert_eq!(
            word_of("[sound:x.mp3]hablar", "es").as_deref(),
            Some("hablar")
        );
        assert_eq!(
            word_of("{{c1::parler::verb}} bien", "fr").as_deref(),
            Some("parler bien")
        );
        assert_eq!(word_of("l'homme", "fr").as_deref(), Some("homme"));
        assert_eq!(word_of("casa<br>house", "it").as_deref(), Some("casa"));
        assert_eq!(
            word_of("<div>chien</div><div>dog</div>", "fr").as_deref(),
            Some("chien")
        );
        assert_eq!(word_of("run, ran, run", "en").as_deref(), Some("run"));
        assert_eq!(word_of("学习、学", "zh").as_deref(), Some("学习"));
        assert_eq!(
            word_of("&nbsp;caf&amp;e&nbsp;", "fr").as_deref(),
            Some("caf&e")
        );
    }

    #[test]
    fn what_is_not_a_word_is_left_out() {
        assert_eq!(word_of("", "en"), None);
        assert_eq!(word_of("<img src=a.jpg>", "en"), None);
        assert_eq!(word_of("123", "en"), None);
        assert_eq!(word_of(&"a".repeat(MAX_CHARS + 1), "en"), None);
        assert_eq!(word_of("<b unclosed", "en"), None);
    }

    #[test]
    fn lists_give_the_first_cell_once() {
        let list =
            "#separator:tab\n#html:true\nHund\tdog\n\"Katze, die\",cat\nhund\n\ndas Haus;house\n";
        assert_eq!(words_of_list(list, "de"), ["Hund", "Katze", "Haus"]);
        assert_eq!(words_of_list("\"say \"\"hi\"\"\",x", "en"), ["say \"hi\""]);
    }

    #[test]
    fn a_long_list_is_cut() {
        let list: String = (0..MAX_WORDS + 10).map(|i| format!("w{i}\n")).collect();
        assert_eq!(words_of_list(&list, "en").len(), MAX_WORDS);
    }
}
