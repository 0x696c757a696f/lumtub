//! The emoji drawn as pictures in chat (lib/emoji_pictures.dart and
//! lib/ui/emoji_text.dart): a message's text cut around the emoji it came
//! with a picture of, and YouTube's own emoji (`:face-red-heart-shape:`)
//! learned from every message that carried them, so a message that has only
//! the shortcut is drawn too. A channel's emoji (`:_name:`) mean something
//! else on each channel and are not kept.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use nsh_core::prelude::*;

use crate::learning_store::{read_object, write_atomic};

/// The most emoji kept.
const MOST_KNOWN: usize = 5_000;
/// How long after the first new picture the file is written.
const SAVE_AFTER: Duration = Duration::from_secs(5);

/// A piece of a chat message: text, or an emoji with its picture.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ChatPart {
    /// The text, or the emoji's name when it has a [picture].
    pub text: String,
    /// The address of the emoji's picture; empty for text.
    pub picture: String,
}

static KNOWN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| {
    let file = file();
    let saved = file.as_deref().map(read_object).unwrap_or_default();
    let known = saved
        .into_iter()
        .filter_map(|(name, url)| Some((name, url.as_str()?.to_owned())))
        .filter(|(name, url)| {
            shortcut_at(name, 0) == Some(name.len()) && url.starts_with("https://")
        })
        .take(MOST_KNOWN)
        .collect();
    Mutex::new(known)
});
static SAVING: AtomicBool = AtomicBool::new(false);

fn file() -> Option<std::path::PathBuf> {
    Some(
        crate::ytdlp::app_root()?
            .join("cache")
            .join("emoji_pictures.json"),
    )
}

/// Where a shortcut (`:` then a letter or digit, then letters, digits and
/// hyphens, then `:`) starting at byte [at] of [text] ends.
fn shortcut_at(text: &str, at: usize) -> Option<usize> {
    let rest = text.get(at..)?.strip_prefix(':')?;
    let body = rest.find(':')?;
    let name = &rest[..body];
    let first = name.bytes().next()?;
    (name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && first != b'-')
        .then_some(at + body + 2)
}

/// Keeps the pictures of YouTube's emoji in [given] for later.
fn learn(given: &BTreeMap<String, String>) {
    let mut known = KNOWN.lock().expect("lock poisoned by a panic");
    let mut added = false;
    for (name, url) in given {
        if shortcut_at(name, 0) == Some(name.len())
            && known.get(name) != Some(url)
            && (known.len() < MOST_KNOWN || known.contains_key(name))
        {
            known.insert(name.clone(), url.clone());
            added = true;
        }
    }
    drop(known);
    if added && !SAVING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            std::thread::sleep(SAVE_AFTER);
            SAVING.store(false, Ordering::Release);
            let known = KNOWN.lock().expect("lock poisoned by a panic").clone();
            if let Some(file) = file() {
                let _ = write_atomic(&file, &serde_json::to_string(&known).unwrap_or_default());
            }
        });
    }
}

/// [text] cut around the emoji of [given], and the learned ones it names;
/// empty when it has no emoji picture to draw.
pub(crate) fn split(text: &str, given: &BTreeMap<String, String>) -> Vec<ChatPart> {
    learn(given);
    let mut emojis: BTreeMap<&str, &str> = given
        .iter()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, url)| (name.as_str(), url.as_str()))
        .collect();
    let known = KNOWN.lock().expect("lock poisoned by a panic");
    let mut at = 0;
    while let Some(start) = text[at..].find(':').map(|i| at + i) {
        match shortcut_at(text, start) {
            Some(end) => {
                let name = &text[start..end];
                if let Some(url) = known.get(name) {
                    emojis.entry(name).or_insert(url);
                }
                at = end - 1;
            }
            None => at = start + 1,
        }
    }
    if emojis.is_empty() {
        return Vec::new();
    }
    // The longest first, so an emoji with a skin tone is found whole.
    let mut names: Vec<&str> = emojis.keys().copied().collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let mut parts = Vec::new();
    let (mut plain, mut at) = (0, 0);
    while at < text.len() {
        match names.iter().find(|name| text[at..].starts_with(**name)) {
            Some(name) => {
                if plain < at {
                    parts.push(ChatPart {
                        text: text[plain..at].to_owned(),
                        picture: String::new(),
                    });
                }
                parts.push(ChatPart {
                    text: (*name).to_owned(),
                    picture: emojis[name].to_owned(),
                });
                at += name.len();
                plain = at;
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    if plain < text.len() {
        parts.push(ChatPart {
            text: text[plain..].to_owned(),
            picture: String::new(),
        });
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(n, u)| ((*n).to_owned(), (*u).to_owned()))
            .collect()
    }

    #[test]
    fn a_message_is_cut_around_its_emoji() {
        let parts = split(
            "hi :_wave: you 😀",
            &given(&[
                (":_wave:", "https://yt3.ggpht.com/a"),
                ("😀", "https://x/b"),
            ]),
        );
        let shown: Vec<(&str, bool)> = parts
            .iter()
            .map(|p| (p.text.as_str(), !p.picture.is_empty()))
            .collect();
        assert_eq!(
            shown,
            [
                ("hi ", false),
                (":_wave:", true),
                (" you ", false),
                ("😀", true)
            ]
        );
    }

    #[test]
    fn a_longer_name_wins_and_text_without_emoji_is_not_cut() {
        let parts = split(
            "👍🏽",
            &given(&[("👍", "https://x/a"), ("👍🏽", "https://x/b")]),
        );
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].picture, "https://x/b");
        assert!(split("plain 10:30 text", &BTreeMap::new()).is_empty());
    }

    #[test]
    fn youtubes_emoji_are_drawn_once_a_picture_of_them_was_seen() {
        split(
            ":test-seen-face:",
            &given(&[(":test-seen-face:", "https://x/face")]),
        );
        let parts = split("so :test-seen-face:!", &BTreeMap::new());
        assert_eq!(parts[1].picture, "https://x/face");
        assert_eq!(parts[2].text, "!");
        assert!(
            split(
                ":_seen-channel:",
                &given(&[(":_seen-channel:", "https://x/c")])
            )
            .len()
                == 1
        );
        assert!(split("x :_seen-channel:", &BTreeMap::new()).is_empty());
    }

    #[test]
    fn shortcuts_are_found_by_their_shape() {
        assert_eq!(shortcut_at(":a-b1:", 0), Some(6));
        assert_eq!(shortcut_at(":_a:", 0), None);
        assert_eq!(shortcut_at("::", 0), None);
    }
}
