//! Video postcards (明信片, W-F13): a moment of a video and a few words,
//! carried whole in a link, so no server keeps them.
//!
//! The link is `https://lumtub.app/postcard/#` followed by the postcard as
//! JSON in base64url. The part after `#` never reaches the website's
//! server: the page reads it in the browser, and Lumtub reads it from a
//! pasted link. A postcard is outside data, read through [read] with
//! limits, and its text is only ever shown as plain text.

use std::ffi::c_char;

use serde::{Deserialize, Serialize};

use crate::taste::{give_json, text};
use crate::wander::is_video_id;

/// Where postcard links point.
pub const BASE: &str = "https://lumtub.app/postcard/#";
/// The most characters in a postcard's message.
pub const MAX_MESSAGE: usize = 280;
/// The most characters in the title and the sender's name.
pub const MAX_NAME: usize = 120;
/// The longest link read.
pub const MAX_LINK: usize = 4096;

/// One postcard.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Postcard {
    /// Format version.
    pub v: u32,
    /// The video.
    pub id: String,
    /// Where in the video, in seconds.
    #[serde(default)]
    pub t: u32,
    /// The message.
    #[serde(default)]
    pub m: String,
    /// The video's title when the card was written.
    #[serde(default)]
    pub n: String,
    /// Who sent it, as they chose to sign.
    #[serde(default)]
    pub f: String,
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// [bytes] in base64url without padding.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let take = chunk.len() + 1;
        for i in 0..take {
            out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

/// base64url (padding allowed) back to bytes; None for anything else.
/// Linear.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in text.bytes() {
        let value = ALPHABET.iter().position(|&c| c == byte)? as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn clean(field: &str, value: &str, most: usize) -> Result<String, String> {
    let value = value.trim();
    if value.chars().count() > most {
        return Err(format!("the {field} is longer than {most} characters"));
    }
    if value.chars().any(|c| {
        (c.is_control() && c != '\n')
            || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
    }) {
        return Err(format!("the {field} holds a control character"));
    }
    Ok(value.to_string())
}

fn checked(card: Postcard) -> Result<Postcard, String> {
    if card.v != 1 {
        return Err("this postcard is from a newer Lumtub".into());
    }
    if !is_video_id(&card.id) {
        return Err("the postcard names no video".into());
    }
    Ok(Postcard {
        v: 1,
        t: card.t.min(7 * 24 * 3600),
        m: clean("message", &card.m, MAX_MESSAGE)?,
        n: clean("title", &card.n, MAX_NAME)?,
        f: clean("signature", &card.f, MAX_NAME)?,
        id: card.id,
    })
}

/// A moment written as `1:23`, `1:02:03` or seconds; None when it does
/// not read or is past a week.
pub fn read_moment(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut seconds = 0u32;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || part.len() > 6 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: u32 = part.parse().ok()?;
        if i > 0 && n >= 60 {
            return None;
        }
        seconds = seconds.checked_mul(60)?.checked_add(n)?;
    }
    (seconds <= 7 * 24 * 3600).then_some(seconds)
}

/// A moment as `m:ss` or `h:mm:ss`.
pub fn write_moment(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The link for [card], after the same checks [read] makes.
pub fn make(card: Postcard) -> Result<String, String> {
    let card = checked(card)?;
    let json = serde_json::to_string(&card).map_err(|e| e.to_string())?;
    Ok(format!("{BASE}{}", encode(json.as_bytes())))
}

/// The postcard in [link]: a whole link, or just the part after `#`.
pub fn read(link: &str) -> Result<Postcard, String> {
    let link = link.trim();
    if link.len() > MAX_LINK {
        return Err("the link is too long".into());
    }
    let payload = match link.split_once('#') {
        Some((before, after)) => {
            if !before.is_empty() && !BASE.starts_with(before) && !before.ends_with("/postcard/") {
                return Err("this is not a postcard link".into());
            }
            after
        }
        None => link,
    };
    let bytes = decode(payload).ok_or("the postcard does not read")?;
    let card: Postcard =
        serde_json::from_slice(&bytes).map_err(|_| "the postcard does not read")?;
    checked(card)
}

/// Makes a link, [json] being `{id, at, m, n, f}`: the moment `at` as the
/// user wrote it (`1:23`), the video's title `n`, cut to [MAX_NAME]
/// characters. Answers `{link}` or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_postcard_make(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        id: String,
        #[serde(default)]
        at: String,
        #[serde(default)]
        m: String,
        #[serde(default)]
        n: String,
        #[serde(default)]
        f: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let made = serde_json::from_str::<Ask>(unsafe { text(json, length) })
        .map_err(|e| e.to_string())
        .and_then(|a| {
            let t = if a.at.trim().is_empty() {
                0
            } else {
                read_moment(&a.at).ok_or("write the moment as minutes:seconds, for example 1:23")?
            };
            make(Postcard {
                v: 1,
                id: a.id,
                t,
                m: a.m,
                n: a.n.trim().chars().take(MAX_NAME).collect(),
                f: a.f,
            })
        });
    match made {
        Ok(link) => give_json(&serde_json::json!({ "link": link })),
        Err(error) => give_json(&serde_json::json!({ "error": error })),
    }
}

/// Reads the postcard in `{"link"}`. Answers the [Postcard] or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_postcard_read(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        link: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let card = serde_json::from_str::<Ask>(unsafe { text(json, length) })
        .map_err(|e| e.to_string())
        .and_then(|a| read(&a.link));
    match card {
        Ok(card) => {
            let at = write_moment(card.t);
            give_json(&serde_json::json!({ "card": card, "at": at }))
        }
        Err(error) => give_json(&serde_json::json!({ "error": error })),
    }
}

/// Writes the moment `{"t": seconds}` as `m:ss` or `h:mm:ss`: `{at}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_postcard_moment(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        t: u32,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    match serde_json::from_str::<Ask>(unsafe { text(json, length) }) {
        Ok(a) => give_json(&serde_json::json!({ "at": write_moment(a.t) })),
        Err(error) => give_json(&serde_json::json!({ "error": error.to_string() })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Postcard {
        Postcard {
            v: 1,
            id: "EXAMPLE0001".into(),
            t: 83,
            m: "第 1 分 23 秒那句，我听了很多遍。".into(),
            n: "Example".into(),
            f: String::new(),
        }
    }

    #[test]
    fn base64url_round_trips() {
        for n in 0..40u8 {
            let bytes: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(decode(&encode(&bytes)).unwrap(), bytes);
        }
        assert_eq!(encode(b"hi?"), "aGk_");
        assert!(decode("a").is_none());
        assert!(decode("a+b/").is_none());
    }

    #[test]
    fn a_postcard_travels_in_its_link() {
        let link = make(card()).unwrap();
        assert!(link.starts_with(BASE));
        assert_eq!(read(&link).unwrap(), card());
        assert_eq!(read(link.split_once('#').unwrap().1).unwrap(), card());
    }

    #[test]
    fn moments_read_and_write() {
        assert_eq!(read_moment("1:23"), Some(83));
        assert_eq!(read_moment(" 1:02:03 "), Some(3723));
        assert_eq!(read_moment("90"), Some(90));
        assert_eq!(read_moment("1:75"), None);
        assert_eq!(read_moment("-1"), None);
        assert_eq!(read_moment("1::2"), None);
        assert_eq!(read_moment("999999:00:00"), None);
        assert_eq!(write_moment(83), "1:23");
        assert_eq!(write_moment(3723), "1:02:03");
        assert_eq!(write_moment(0), "0:00");
    }

    #[test]
    fn bad_postcards_are_refused() {
        let mut long = card();
        long.m = "x".repeat(MAX_MESSAGE + 1);
        assert!(make(long).is_err());
        let mut bidi = card();
        bidi.m = "a\u{202e}b".into();
        assert!(make(bidi).is_err());
        let mut no_video = card();
        no_video.id = "../../etc".into();
        assert!(make(no_video).is_err());
        assert!(read("https://evil.example/#e30").is_err());
        assert!(
            read(&format!(
                "{BASE}{}",
                encode(br#"{"v":2,"id":"EXAMPLE0001"}"#)
            ))
            .is_err()
        );
        assert!(read(&format!("{BASE}{}", "A".repeat(MAX_LINK))).is_err());
    }
}
