//! A description or comment cut into plain text, times and web links
//! (lib/ui/linked_text.dart `splitLinks`), so the page only draws the parts.
//! Linear in the text's length: nothing looks back further than one
//! character, and a time is at most eight.

/// What a part of a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// A time such as `1:23:45`, this many seconds into the video.
    Time(u32),
    /// An `http` or `https` address.
    Link,
}

/// One part of a text, borrowed from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part<'a> {
    pub kind: Kind,
    pub text: &'a str,
}

/// Where an address starting at the head of `rest` ends, in bytes.
fn link_len(rest: &str) -> Option<usize> {
    let after = rest
        .strip_prefix("https://")
        .or_else(|| rest.strip_prefix("http://"))?;
    let body = after
        .find(|c: char| c.is_whitespace() || c.is_control() || "<>\"）)】」，。".contains(c))
        .unwrap_or(after.len());
    (body > 0).then_some(rest.len() - after.len() + body)
}

/// The number of one or two digits at the head of `b`, and its length.
fn number(b: &[u8]) -> Option<(u32, usize)> {
    let len = b.iter().take(3).take_while(|c| c.is_ascii_digit()).count();
    let value = |sum: u32, c: &u8| sum * 10 + u32::from(c - b'0');
    (1..=2)
        .contains(&len)
        .then(|| (b[..len].iter().fold(0, value), len))
}

/// The time written at the head of `b`: its length and its seconds, none
/// for one that is no time, such as `1:75`.
fn time(b: &[u8]) -> Option<(usize, Option<u32>)> {
    let (first, mut at) = number(b)?;
    let mut fields = vec![first];
    while fields.len() < 3 && b.get(at) == Some(&b':') {
        let Some((value, len)) = number(&b[at + 1..]) else {
            break;
        };
        // Minutes may have one digit after hours; seconds always have two.
        fields.push(value);
        at += 1 + len;
    }
    let seconds_wide = at >= 3 && b[at - 3] == b':';
    if fields.len() < 2
        || !seconds_wide
        || b.get(at).is_some_and(|c| c.is_ascii_digit() || *c == b':')
    {
        return None;
    }
    let (hours, minutes, seconds) = match fields[..] {
        [m, s] => (None, m, s),
        [h, m, s] => (Some(h), m, s),
        _ => return None,
    };
    let valid = seconds < 60 && (hours.is_none() || minutes < 60);
    Some((
        at,
        valid.then(|| hours.unwrap_or(0) * 3600 + minutes * 60 + seconds),
    ))
}

/// `text` cut into its parts, in order; together they are `text`.
pub fn split(text: &str) -> Vec<Part<'_>> {
    let bytes = text.as_bytes();
    let mut parts = Vec::new();
    let (mut plain, mut at) = (0, 0);
    while at < bytes.len() {
        let found = match bytes[at] {
            b'h' => link_len(&text[at..]).map(|len| (len, Some(Kind::Link))),
            b'0'..=b'9' if at == 0 || !matches!(bytes[at - 1], b'0'..=b'9' | b':' | b'.') => {
                time(&bytes[at..]).map(|(len, seconds)| (len, seconds.map(Kind::Time)))
            }
            _ => None,
        };
        match found {
            Some((len, kind)) => {
                if let Some(kind) = kind {
                    if plain < at {
                        parts.push(Part {
                            kind: Kind::Plain,
                            text: &text[plain..at],
                        });
                    }
                    parts.push(Part {
                        kind,
                        text: &text[at..at + len],
                    });
                    plain = at + len;
                }
                at += len;
            }
            None => at += 1,
        }
    }
    if plain < text.len() {
        parts.push(Part {
            kind: Kind::Plain,
            text: &text[plain..],
        });
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(Kind, &str)> {
        split(text)
            .into_iter()
            .filter(|p| p.kind != Kind::Plain)
            .map(|p| (p.kind, p.text))
            .collect()
    }

    #[test]
    fn times_and_links_are_found_among_the_words() {
        let text = "0:05 intro（1:02:03）see https://example.com/a?b=1:30, 章节 12:34。";
        assert_eq!(
            found(text),
            [
                (Kind::Time(5), "0:05"),
                (Kind::Time(3723), "1:02:03"),
                (Kind::Link, "https://example.com/a?b=1:30,"),
                (Kind::Time(754), "12:34"),
            ]
        );
        let whole: String = split(text).iter().map(|p| p.text).collect();
        assert_eq!(whole, text);
    }

    #[test]
    fn what_is_no_time_or_web_address_stays_plain() {
        for text in [
            "1:75",
            "1:75:00",
            "123:45",
            "1:234",
            "3.1:20",
            "1:2",
            "ftp://x javascript://y https:// example.com",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
    }
}
