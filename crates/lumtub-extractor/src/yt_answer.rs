//! yt-dlp's JSON answer, made small while it is read. A live stream that has
//! just ended is listed fragment by fragment in every format: hundreds of
//! megabytes for some hours of it, where playback needs the first few and
//! their number, which each of them carries (`fragment_count`).
//!
//! One pass over the bytes as they come, O(n), and no more memory than what
//! is kept.

/// The most entries kept of one `fragments` list: one more than the longest
/// storyboard playback takes, so that a longer one is still seen as such.
const KEPT: usize = 101;
/// The list that is cut off.
const KEY: &[u8] = b"fragments";

/// Takes the pieces of one answer in order; the rest of a list past [KEPT]
/// entries is left out, everything else goes through as it is.
#[derive(Default)]
pub struct Shorten {
    in_string: bool,
    escaped: bool,
    /// The string read last, as far as it may still be [KEY].
    word: Vec<u8>,
    /// What came last outside strings and spaces: [Step::Key] is a
    /// `"fragments":` whose value comes next.
    step: Step,
    /// How deep the brackets are inside the list, and the entries it had.
    list: Option<(usize, usize)>,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Step {
    #[default]
    Other,
    Word,
    Key,
}

impl Shorten {
    /// Adds what is kept of [piece] to [out].
    pub fn push(&mut self, piece: &[u8], out: &mut Vec<u8>) {
        for &byte in piece {
            self.read(byte);
            // The comma before the first entry too many goes with it.
            if self.list.is_none_or(|(_, entries)| entries < KEPT) {
                out.push(byte);
            }
        }
    }

    fn read(&mut self, byte: u8) {
        if self.in_string {
            if self.escaped {
                self.escaped = false;
            } else if byte == b'\\' {
                self.escaped = true;
            } else if byte == b'"' {
                self.in_string = false;
                self.step = Step::Word;
                return;
            }
            if self.word.len() <= KEY.len() {
                self.word.push(byte);
            }
            return;
        }
        match byte {
            b'"' => {
                self.in_string = true;
                self.word.clear();
                self.step = Step::Other;
            }
            b' ' | b'\n' | b'\r' | b'\t' => {}
            b':' if self.step == Step::Word && self.word == KEY => self.step = Step::Key,
            _ => {
                let opens = self.step == Step::Key && byte == b'[';
                self.step = Step::Other;
                match (&mut self.list, byte) {
                    (None, _) if opens => self.list = Some((0, 0)),
                    (Some((depth, _)), b'[' | b'{') => *depth += 1,
                    (Some((0, _)), b']') => self.list = None,
                    (Some((depth, _)), b']' | b'}') => *depth -= 1,
                    (Some((0, entries)), b',') => *entries += 1,
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn shortened(text: &str, piece: usize) -> Value {
        let mut shorten = Shorten::default();
        let mut out = Vec::new();
        for piece in text.as_bytes().chunks(piece) {
            shorten.push(piece, &mut out);
        }
        serde_json::from_slice(&out).expect("JSON")
    }

    #[test]
    fn a_long_fragment_list_keeps_its_first_entries() {
        let list = |count: usize| -> Vec<Value> {
            (0..count)
                .map(|n| json!({"url": format!("https://a/],[\"\\{n}"), "fragment_count": count, "more": [1, {"b": []}]}))
                .collect()
        };
        let answer = |fragments: Vec<Value>| json!({"title": "\"fragments\": [", "formats": [{"fragments": fragments, "after": "fragments"}, {"fragments": [], "x": [1, 2]}], "last": null});
        let text = answer(list(5_000)).to_string();
        for piece in [1, 7, 4_096, text.len()] {
            assert_eq!(
                shortened(&text, piece),
                answer(list(5_000).drain(..KEPT).collect())
            );
        }
        let short = serde_json::to_string_pretty(&answer(list(KEPT))).expect("text");
        assert_eq!(shortened(&short, 13), answer(list(KEPT)));
    }

    #[test]
    fn everything_else_goes_through_as_it_is() {
        let many: Vec<u32> = (0..500).collect();
        for value in [
            json!({"formats": many, "fragments": null, "a": "fragments", "b": ["fragments", many]}),
            json!(["fragments", [many]]),
            json!("fragments"),
        ] {
            assert_eq!(shortened(&value.to_string(), 3), value);
        }
    }
}
