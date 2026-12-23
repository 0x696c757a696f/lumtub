//! A description or comment as the page draws it: its times and links
//! (`lumtub_extractor::linked_text`) and the emoji drawn as pictures.

use std::collections::BTreeMap;

use lumtub_extractor::linked_text::{self, Kind};
use nsh_core::prelude::*;

use crate::emoji_pictures::{self, ChatPart};

/// One part of a linked text.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TextSpan {
    /// `text`, `time` or `link`.
    pub kind: String,
    pub text: String,
    /// Where a time seeks to, in seconds.
    pub seconds: f64,
    /// The address of an emoji's picture; empty for the rest.
    pub picture: String,
}

fn span(kind: &str, text: &str, seconds: u32, picture: String) -> TextSpan {
    TextSpan {
        kind: kind.to_owned(),
        text: text.to_owned(),
        seconds: f64::from(seconds),
        picture,
    }
}

/// Cutting texts into spans for TSX.
#[module]
pub struct LinkedSpans;

#[module]
impl LinkedSpans {
    /// `text` cut around its times, its `http`/`https` links and the emoji
    /// of `emojis` (each a name and its picture). Together the spans are
    /// `text`.
    pub fn split(text: String, emojis: Vec<ChatPart>) -> Vec<TextSpan> {
        let given: BTreeMap<String, String> =
            emojis.into_iter().map(|e| (e.text, e.picture)).collect();
        let mut spans = Vec::new();
        for part in linked_text::split(&text) {
            match part.kind {
                Kind::Time(seconds) => spans.push(span("time", part.text, seconds, String::new())),
                Kind::Link => spans.push(span("link", part.text, 0, String::new())),
                Kind::Plain => {
                    let cut = emoji_pictures::split(part.text, &given);
                    if cut.is_empty() {
                        spans.push(span("text", part.text, 0, String::new()));
                    }
                    spans.extend(cut.into_iter().map(|c| span("text", &c.text, 0, c.picture)));
                }
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_hold_times_links_and_emoji() {
        let emoji = ChatPart {
            text: ":_hi:".into(),
            picture: "https://yt3.ggpht.com/hi".into(),
        };
        let spans = LinkedSpans::split(":_hi: at 1:05 https://a.example".into(), vec![emoji]);
        let shown: Vec<(&str, &str, f64, bool)> = spans
            .iter()
            .map(|s| {
                (
                    s.kind.as_str(),
                    s.text.as_str(),
                    s.seconds,
                    !s.picture.is_empty(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("text", ":_hi:", 0.0, true),
                ("text", " at ", 0.0, false),
                ("time", "1:05", 65.0, false),
                ("text", " ", 0.0, false),
                ("link", "https://a.example", 0.0, false),
            ]
        );
    }
}
