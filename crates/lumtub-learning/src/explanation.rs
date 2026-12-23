//! An AI explanation of a subtitle line as plain text, for copying and notes
//! (lib/learning/sentence_explainer.dart `SentenceExplanation.plain`).

use serde_json::Value;

/// Words of a line lit at most.
const MOST_LIT: usize = 64;

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map_or(&[], Vec::as_slice)
}

fn joined<const N: usize>(parts: [&str; N], with: &str) -> String {
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(with)
}

/// The explanation `reply` (the model's JSON) as text. `headings` name its
/// parts, how it is built, why, other ways, mistakes and words, in the
/// interface's language. A reply that is no such object is kept as it is.
pub fn plain(reply: &str, headings: &[String]) -> String {
    let Ok(e @ Value::Object(_)) = serde_json::from_str::<Value>(reply) else {
        return reply.to_owned();
    };
    if !text(&e, "text").is_empty() {
        return text(&e, "text").to_owned();
    }
    let mut out: Vec<String> = [text(&e, "translation"), text(&e, "meaning")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let mut section = |heading: usize, lines: Vec<String>| {
        if !lines.is_empty() {
            let title = headings.get(heading).map_or("", String::as_str);
            out.push(format!("{title}\n{}", lines.join("\n")));
        }
    };
    let bullets = |name: &str, line: &dyn Fn(&Value) -> String| -> Vec<String> {
        list(&e, name)
            .iter()
            .map(|item| format!("- {}", line(item)))
            .collect()
    };
    section(
        0,
        bullets("parts", &|p| {
            let role = text(p, "role");
            let role = if role.is_empty() {
                String::new()
            } else {
                format!("({role})")
            };
            joined([text(p, "text"), &role, text(p, "meaning")], " ")
        }),
    );
    section(
        1,
        bullets("grammar", &|g| g.as_str().unwrap_or_default().to_owned()),
    );
    let why = text(&e, "why");
    section(
        2,
        (!why.is_empty())
            .then(|| why.to_owned())
            .into_iter()
            .collect(),
    );
    section(
        3,
        bullets("alternatives", &|a| {
            joined([text(a, "text"), text(a, "note")], ": ")
        }),
    );
    section(
        4,
        bullets("mistakes", &|m| {
            let mark = |sign: &str, s: &str| {
                if s.is_empty() {
                    String::new()
                } else {
                    format!("{sign} {s}")
                }
            };
            let wrong = mark("✗", text(m, "wrong"));
            let right = mark("✓", text(m, "right"));
            joined([&wrong, &right, text(m, "note")], "  ")
        }),
    );
    section(
        5,
        bullets("words", &|w| {
            let reading = text(w, "reading");
            let reading = if reading.is_empty() {
                String::new()
            } else {
                format!(" [{reading}]")
            };
            format!("{}{reading} {}", text(w, "word"), text(w, "meaning"))
                .trim()
                .to_owned()
        }),
    );
    out.join("\n\n")
}

/// `line` cut where it says one of `words`, whatever the case: every second
/// piece, from the second on, is such a word. A word counts once, where it
/// stands first, unless another took its place.
pub fn lit(line: &str, words: &[String]) -> Vec<String> {
    let folded = |text: &str| -> Vec<char> {
        // One for each character, so places in it are places in the line.
        text.chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
            .collect()
    };
    let (chars, lower) = (line.chars().collect::<Vec<_>>(), folded(line));
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for word in words.iter().take(MOST_LIT) {
        let word = folded(word.trim());
        if word.is_empty() {
            continue;
        }
        let Some(from) = lower.windows(word.len()).position(|w| w == word) else {
            continue;
        };
        let to = from + word.len();
        if marks.iter().all(|&(a, b)| to <= a || from >= b) {
            marks.push((from, to));
        }
    }
    marks.sort_unstable();
    let piece = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let mut pieces = Vec::with_capacity(2 * marks.len() + 1);
    let mut at = 0;
    for (from, to) in marks {
        pieces.push(piece(at, from));
        pieces.push(piece(from, to));
        at = to;
    }
    pieces.push(piece(at, chars.len()));
    pieces
}

#[cfg(test)]
mod tests {
    use super::{lit, plain};

    #[test]
    fn the_words_to_learn_are_every_second_piece_of_the_line() {
        let cut = |line: &str, words: &[&str]| {
            lit(
                line,
                &words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            cut(
                "Break a leg, my friend",
                &["friend", "break a leg", "leg", ""]
            ),
            ["", "Break a leg", ", my ", "friend", ""]
        );
        assert_eq!(cut("元気ですか", &["です"]), ["元気", "です", "か"]);
        assert_eq!(
            cut("İstanbul güzel", &["GÜZEL"]),
            ["İstanbul ", "güzel", ""]
        );
        assert_eq!(cut("plain", &["other"]), ["plain"]);
        assert_eq!(cut("", &["x"]), [""]);
    }

    #[test]
    fn the_parts_given_are_listed_under_their_headings() {
        let headings: Vec<String> = ["Parts", "Built", "Why", "Other", "Mistakes", "Words"]
            .map(str::to_owned)
            .into();
        let reply = r#"{"translation":"T","meaning":"M",
            "parts":[{"text":"a","role":"subject","meaning":"one"}],
            "grammar":[],"why":"because",
            "mistakes":[{"wrong":"x","right":"y","note":""}],
            "words":[{"word":"w","reading":"r","meaning":"m"}]}"#;
        assert_eq!(
            plain(reply, &headings),
            "T\n\nM\n\nParts\n- a (subject) one\n\nWhy\nbecause\n\nMistakes\n- ✗ x  ✓ y\n\nWords\n- w [r] m"
        );
        assert_eq!(plain("just words", &headings), "just words");
        assert_eq!(plain(r#"{"text":"raw"}"#, &headings), "raw");
    }
}
