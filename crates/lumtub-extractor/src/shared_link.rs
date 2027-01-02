//! What another app shares to Lumtub: a link to a YouTube video, often
//! with its title around it.

/// The video a text names, and where it starts, in seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedVideo {
    pub id: String,
    pub seconds: u32,
}

/// The pages of a video whose address holds its id as the next part.
const PAGES: &[&str] = &["shorts", "live", "embed", "v"];

/// The first YouTube video linked in [text]; linear in its length.
pub fn video(text: &str) -> Option<SharedVideo> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '(' | ')'))
        .find_map(linked)
}

fn linked(word: &str) -> Option<SharedVideo> {
    let address = word
        .strip_prefix("https://")
        .or_else(|| word.strip_prefix("http://"))?;
    let address = address.split('#').next()?;
    let (place, query) = address.split_once('?').unwrap_or((address, ""));
    let mut parts = place.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    let asked = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find_map(|(key, value)| (key == name).then_some(value))
    };
    let id = match host.as_str() {
        "youtu.be" => parts.next(),
        "youtube.com"
        | "www.youtube.com"
        | "m.youtube.com"
        | "music.youtube.com"
        | "www.youtube-nocookie.com" => match parts.next()? {
            "watch" => asked("v"),
            page if PAGES.contains(&page) => parts.next(),
            _ => None,
        },
        _ => None,
    }?;
    // A word may end in the sentence's own full stop.
    let id = id.get(..11)?;
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        .then(|| SharedVideo {
            id: id.to_owned(),
            seconds: asked("t")
                .or_else(|| asked("start"))
                .and_then(time)
                .unwrap_or(0),
        })
}

/// `90`, `90s` or `1h2m3s` in seconds.
fn time(text: &str) -> Option<u32> {
    let (mut all, mut number) = (0u32, None::<u32>);
    for c in text.chars() {
        if let Some(digit) = c.to_digit(10) {
            number = Some(number.unwrap_or(0).checked_mul(10)?.checked_add(digit)?);
            continue;
        }
        let unit = match c {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        all = all.checked_add(number.take()?.checked_mul(unit)?)?;
    }
    all.checked_add(number.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<(String, u32)> {
        video(text).map(|v| (v.id, v.seconds))
    }

    #[test]
    fn a_video_is_found_in_what_apps_share() {
        let id = "aB3_-xyz012";
        for (text, seconds) in [
            (format!("https://youtu.be/{id}?si=Zz9"), 0),
            (format!("A title\nhttps://youtu.be/{id}?si=Zz9&t=90"), 90),
            (
                format!("https://www.youtube.com/watch?list=PL1&v={id}&t=1h2m3s"),
                3723,
            ),
            (
                format!("Look (https://m.youtube.com/shorts/{id}?feature=share)."),
                0,
            ),
            (format!("http://youtube.com/live/{id}"), 0),
            (format!("https://music.youtube.com/watch?v={id}#x"), 0),
            (format!("https://www.youtube.com/embed/{id}?start=12"), 12),
        ] {
            assert_eq!(read(&text), Some((id.into(), seconds)), "{text}");
        }
    }

    #[test]
    fn nothing_else_is_taken_for_a_video() {
        for text in [
            "",
            "words only",
            "https://www.youtube.com/@name",
            "https://www.youtube.com/playlist?list=PL1",
            "https://youtu.be/short",
            "https://youtu.be/aB3_-xyz01é",
            "https://youtu.be/aB3_-xyz01/../",
            "https://example.com/watch?v=aB3_-xyz012",
            "https://youtube.com.example.com/watch?v=aB3_-xyz012",
            "javascript:https://youtu.be",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_time_past_all_bounds_is_none() {
        assert_eq!(time("99999999999"), None);
        assert_eq!(time("9999999h"), None);
        assert_eq!(time("abc"), None);
        assert_eq!(time("2m"), Some(120));
    }
}
