//! The follow list in a file exported by another app (see
//! lib/subscription_import.dart for the side that shows and saves it):
//! NewPipe, FreeTube or YouTube JSON, FreeTube's one-object-a-line
//! profiles, a Lumtub settings backup, a Google Takeout or FreeTube CSV, or
//! an OPML file. The kind is told by the content, never by the file name.
//!
//! The file comes from outside: it is read once, in time linear in its
//! size, and never more than [MAX_FILE] of it.

use regex::{Regex, RegexBuilder};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::c_char;
use std::sync::LazyLock;

use crate::taste::give_json;

/// The largest file read; real exports are far smaller.
pub const MAX_FILE: usize = 20 << 20;

/// What a file was taken for; the names match Dart's `SubscriptionFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    NewPipe,
    FreeTube,
    YoutubeJson,
    Csv,
    Opml,
    Lumtub,
}

/// The channels found, each once in file order with the first name given,
/// and how many entries could not be used.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Import {
    pub channels: Vec<(String, String)>,
    pub skipped: usize,
    pub format: Option<Format>,
}

static CHANNEL_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\AUC[A-Za-z0-9_-]{22}\z").expect("a constant pattern compiles"));
static IN_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:/channel/|[?&]channel_id=)(UC[A-Za-z0-9_-]{22})")
        .expect("a constant pattern compiles")
});
static OUTLINE: LazyLock<Regex> = LazyLock::new(|| {
    RegexBuilder::new(r"<outline(?-u:\b)([^>]*?)/?>")
        .case_insensitive(true)
        .dot_matches_new_line(true)
        .build()
        .expect("a constant pattern compiles")
});
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z0-9_:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#)
        .expect("a constant pattern compiles")
});
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&(#x[0-9a-fA-F]+|#[0-9]+|amp|lt|gt|quot|apos);")
        .expect("a constant pattern compiles")
});

/// The channel id [value] is or links to.
fn id_from(value: &str) -> Option<String> {
    let value = value.trim();
    if CHANNEL_ID.is_match(value) {
        return Some(value.to_owned());
    }
    Some(IN_URL.captures(value)?.get(1)?.as_str().to_owned())
}

fn id_of(value: Option<&Value>) -> Option<String> {
    id_from(value?.as_str()?)
}

#[derive(Default)]
struct Collector {
    seen: HashMap<String, usize>,
    channels: Vec<(String, String)>,
    skipped: usize,
}

impl Collector {
    /// Adds a channel once; a later entry only fills in a missing name.
    fn add(&mut self, id: String, name: String) {
        match self.seen.get(&id) {
            None => {
                self.seen.insert(id.clone(), self.channels.len());
                self.channels.push((id, name));
            }
            Some(&at) => {
                if self.channels[at].1.is_empty() && !name.is_empty() {
                    self.channels[at].1 = name;
                }
            }
        }
    }
}

/// Reads [bytes], deciding the kind by the content. Never fails:
/// unreadable input gives no channels.
pub fn parse(bytes: &[u8]) -> Import {
    let bytes = &bytes[..bytes.len().min(MAX_FILE)];
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).trim();
    match text.chars().next() {
        None => Import::default(),
        Some('{' | '[') => json(text),
        Some('<') => opml(text),
        Some(_) => csv(text),
    }
}

fn json(text: &str) -> Import {
    let documents: Vec<Value> = match serde_json::from_str(text) {
        Ok(document) => vec![document],
        // FreeTube's profiles.db holds one JSON object per line.
        Err(_) => dart_lines(text)
            .into_iter()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_str(line).unwrap_or(Value::Null))
            .collect(),
    };
    let mut out = Collector::default();
    let mut format = None;
    let mut bad = 0;
    let mut entry = |raw: &Value, kind: Format, out: &mut Collector| {
        let Some(raw) = raw.as_object() else {
            out.skipped += 1;
            return;
        };
        let other_service = match raw.get("service_id") {
            None | Some(Value::Null) => false,
            Some(Value::Number(n)) => n.as_f64() != Some(0.0),
            Some(Value::String(s)) => s != "0",
            Some(_) => true,
        };
        if other_service {
            out.skipped += 1;
            return;
        }
        let snippet = raw.get("snippet").and_then(Value::as_object);
        let resource = snippet.and_then(|s| s.get("resourceId"));
        let id = id_of(raw.get("id"))
            .or_else(|| id_of(raw.get("channelId")))
            .or_else(|| id_of(raw.get("url")))
            .or_else(|| id_of(raw.get("channelUrl")))
            .or_else(|| id_of(resource.and_then(|r| r.as_object()?.get("channelId"))));
        let Some(id) = id else {
            out.skipped += 1;
            return;
        };
        // The first of these present, as Dart's `??` takes it.
        let name = [
            raw.get("name"),
            raw.get("title"),
            snippet.and_then(|s| s.get("title")),
        ]
        .into_iter()
        .flatten()
        .find(|v| !v.is_null());
        format.get_or_insert(kind);
        out.add(
            id,
            name.and_then(Value::as_str)
                .map(|n| n.trim().to_owned())
                .unwrap_or_default(),
        );
    };
    for document in &documents {
        match document {
            Value::Object(map) => {
                if let Some(subscriptions) = map.get("subscriptions").and_then(Value::as_array) {
                    let new_pipe = map.contains_key("app_version")
                        || subscriptions
                            .first()
                            .and_then(Value::as_object)
                            .is_some_and(|first| first.contains_key("service_id"));
                    let kind = if new_pipe {
                        Format::NewPipe
                    } else {
                        Format::FreeTube
                    };
                    for item in subscriptions {
                        entry(item, kind, &mut out);
                    }
                } else if let Some(channels) = map
                    .get("library")
                    .and_then(Value::as_object)
                    .and_then(|library| library.get("channels"))
                    .and_then(Value::as_array)
                {
                    // A Lumtub settings backup.
                    for item in channels {
                        entry(item, Format::Lumtub, &mut out);
                    }
                } else if let Some(items) = map.get("items").and_then(Value::as_array) {
                    for item in items {
                        entry(item, Format::YoutubeJson, &mut out);
                    }
                } else {
                    bad += 1;
                }
            }
            Value::Array(items) => {
                for item in items {
                    entry(item, Format::YoutubeJson, &mut out);
                }
            }
            _ => bad += 1,
        }
    }
    let usable = !out.channels.is_empty() || out.skipped > 0;
    Import {
        skipped: out.skipped + if out.channels.is_empty() { 0 } else { bad },
        format: usable.then(|| format.unwrap_or(Format::FreeTube)),
        channels: out.channels,
    }
}

/// Lines as Dart's `LineSplitter` cuts them: at `\n`, `\r\n` and `\r`.
fn dart_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\n', '\r']) {
        lines.push(&rest[..at]);
        let skip = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[at + skip..];
    }
    if !rest.is_empty() {
        lines.push(rest);
    }
    lines
}

fn opml(text: &str) -> Import {
    let mut out = Collector::default();
    let mut found = false;
    for tag in OUTLINE.captures_iter(text) {
        let mut attributes: HashMap<String, String> = HashMap::new();
        let inside = tag.get(1).map_or("", |m| m.as_str());
        for attribute in ATTRIBUTE.captures_iter(inside) {
            let value = attribute
                .get(2)
                .or_else(|| attribute.get(3))
                .map_or("", |m| m.as_str());
            attributes.insert(attribute[1].to_lowercase(), unescape(value));
        }
        let Some(feed) = attributes.get("xmlurl").filter(|f| !f.is_empty()) else {
            continue;
        };
        found = true;
        let Some(id) = id_from(feed) else {
            out.skipped += 1;
            continue;
        };
        let name = attributes
            .get("title")
            .or_else(|| attributes.get("text"))
            .map(|n| n.trim().to_owned())
            .unwrap_or_default();
        out.add(id, name);
    }
    Import {
        channels: out.channels,
        skipped: out.skipped,
        format: found.then_some(Format::Opml),
    }
}

/// [value] with XML's named and numeric character references decoded;
/// one that names no character stays as written.
fn unescape(value: &str) -> String {
    REFERENCE
        .replace_all(value, |c: &regex::Captures| {
            let name = &c[1];
            let decoded = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => {
                    let code = match name.strip_prefix("#x") {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => name[1..].parse().ok(),
                    };
                    code.and_then(char::from_u32)
                }
            };
            decoded.map_or_else(|| c[0].to_owned(), String::from)
        })
        .into_owned()
}

fn csv(text: &str) -> Import {
    let mut out = Collector::default();
    let mut found = false;
    for (i, row) in csv_rows(text).iter().enumerate() {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let Some(id) = row.iter().find_map(|cell| id_from(cell)) else {
            // The header line, in whatever language, is not a channel.
            if i > 0 {
                out.skipped += 1;
            }
            continue;
        };
        found = true;
        // Takeout and FreeTube both put the title in the third column.
        let mut name = row.get(2).map(|n| n.trim().to_owned()).unwrap_or_default();
        if name.is_empty() || id_from(&name).is_some() {
            name = match row.get(1) {
                Some(second) if id_from(second).is_none() => second.trim().to_owned(),
                _ => String::new(),
            };
        }
        out.add(id, name);
    }
    Import {
        channels: out.channels,
        skipped: if found { out.skipped } else { 0 },
        format: found.then_some(Format::Csv),
    }
}

/// The rows of a CSV [text]: cells split at commas outside quotes, `""`
/// inside quotes for one quote, rows ending at `\n`, `\r\n` or `\r`.
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else {
            cell.push(c);
        }
    }
    row.push(cell);
    rows.push(row);
    rows
}

/// [parse] for Dart: the file's bytes in, `{channels: [[id, name]],
/// skipped, format}` out. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [bytes] must be null or point to [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_subscription_import(
    bytes: *const u8,
    length: usize,
) -> *mut c_char {
    let bytes = if bytes.is_null() || length == 0 {
        &[][..]
    } else {
        // SAFETY: `bytes` is non-null and the caller guarantees `length` readable bytes; only the
        // first [MAX_FILE] are looked at.
        unsafe { std::slice::from_raw_parts(bytes, length.min(MAX_FILE)) }
    };
    give_json(&parse(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "UCaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "UCbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn new_pipe_and_other_services() {
        let file = format!(
            r#"{{"app_version":"0.27","subscriptions":[{{"service_id":0,"url":"https://www.youtube.com/channel/{A}","name":" A "}},{{"service_id":1,"url":"x","name":"S"}}]}}"#
        );
        let import = parse(file.as_bytes());
        assert_eq!(import.channels, vec![(A.to_owned(), "A".to_owned())]);
        assert_eq!((import.skipped, import.format), (1, Some(Format::NewPipe)));
    }

    #[test]
    fn free_tube_lines_and_youtube_json() {
        let lines = format!(
            "{{\"subscriptions\":[{{\"id\":\"{A}\",\"name\":\"A\"}}]}}\n{{broken\n[{{\"snippet\":{{\"title\":\"B\",\"resourceId\":{{\"channelId\":\"{B}\"}}}}}}]"
        );
        let import = parse(lines.as_bytes());
        assert_eq!(import.channels.len(), 2);
        assert_eq!((import.skipped, import.format), (1, Some(Format::FreeTube)));
        let youtube = format!("\u{feff}[{{\"channelId\":\"{B}\",\"title\":\"B\"}}]");
        assert_eq!(parse(youtube.as_bytes()).format, Some(Format::YoutubeJson));
        assert_eq!(parse(b"{}").format, None);
    }

    #[test]
    fn opml_with_references() {
        let file = format!(
            r#"<opml><body><OUTLINE text="Tom &amp; &#x4E2D;&#25991;" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id={A}"/><outline xmlUrl="https://other/feed" /></body></opml>"#
        );
        let import = parse(file.as_bytes());
        assert_eq!(
            import.channels,
            vec![(A.to_owned(), "Tom & 中文".to_owned())]
        );
        assert_eq!((import.skipped, import.format), (1, Some(Format::Opml)));
        assert_eq!(
            unescape("&#99999999999; &#xD800;"),
            "&#99999999999; &#xD800;"
        );
    }

    #[test]
    fn csv_takeout() {
        let file = format!(
            "Channel Id,Channel Url,Channel Title\r\n{A},http://www.youtube.com/channel/{A},\"A, \"\"the\"\" one\"\n,,\nnot,a,channel\n{A},,again"
        );
        let import = parse(file.as_bytes());
        assert_eq!(
            import.channels,
            vec![(A.to_owned(), "A, \"the\" one".to_owned())]
        );
        assert_eq!((import.skipped, import.format), (1, Some(Format::Csv)));
        assert_eq!(parse(b"just text").format, None);
        assert_eq!(parse(b"   ").format, None);
    }
}
