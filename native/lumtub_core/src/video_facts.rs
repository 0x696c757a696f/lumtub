//! What a video card shows that a listing may leave out (length, views,
//! publish day, live state), read from a YouTube `/player` answer or a
//! yt-dlp listing line (see lib/video_facts_lookup.dart for the side that
//! asks and keeps them).
//!
//! A `/player` answer runs to a megabyte; the few fields are found by
//! linear scans instead of decoding all of it.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::ffi::c_char;
use std::sync::LazyLock;

use crate::taste::{give, give_json, outside};

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("a constant pattern compiles")
}

static LENGTH: LazyLock<Regex> = LazyLock::new(|| pattern(r#""lengthSeconds"\s*:\s*"([0-9]+)""#));
static VIEWS: LazyLock<Regex> = LazyLock::new(|| pattern(r#""viewCount"\s*:\s*"([0-9]+)""#));
static PUBLISHED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#""(?:publishDate|uploadDate)"\s*:\s*"([^"]+)""#));
static LIVE: LazyLock<Regex> = LazyLock::new(|| pattern(r#""isLive"\s*:\s*true"#));
static UPCOMING: LazyLock<Regex> = LazyLock::new(|| pattern(r#""isUpcoming"\s*:\s*true"#));
static STREAM_LENGTH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#""approxDurationMs"\s*:\s*"([0-9]+)""#));
static STATUS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r#""playabilityStatus"\s*:\s*\{\s*"status"\s*:\s*"([A-Z_]+)""#,
        r#"(?:\s*,\s*"reason"\s*:\s*"([^"]{0,120}))?"#,
    ))
});

/// The facts of one video. [Facts::published] is the text YouTube gave
/// (an ISO 8601 day or time) for a [Facts::from_player]; a Unix time in
/// seconds as text for a [Facts::from_listing].
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Facts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<i64>,
    /// `is_live` or `is_upcoming`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<&'static str>,
}

fn number(regex: &Regex, text: &str) -> Option<i64> {
    regex.captures(text)?.get(1)?.as_str().parse().ok()
}

impl Facts {
    /// The facts of a `/player` [answer]. A live has no length; a live
    /// that has just ended says 0 until YouTube has processed it, so its
    /// length is then the longest of its streams. Each field is the first
    /// one in the answer, as YouTube puts the video's own first.
    pub fn from_player(answer: &str) -> Facts {
        let mut length = number(&LENGTH, answer);
        let live = if LIVE.is_match(answer) {
            Some("is_live")
        } else if UPCOMING.is_match(answer) {
            Some("is_upcoming")
        } else {
            None
        };
        if live.is_some() {
            length = None;
        } else if length.is_none_or(|l| l == 0) {
            length = STREAM_LENGTH
                .captures_iter(answer)
                .filter_map(|c| c.get(1)?.as_str().parse::<i64>().ok())
                .max()
                .map(|ms| ms / 1000);
        }
        Facts {
            length: length.filter(|&l| l != 0),
            views: number(&VIEWS, answer),
            published: PUBLISHED
                .captures(answer)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_owned()),
            stamp: None,
            live,
        }
    }

    /// The facts in a yt-dlp listing [line] when it is video [id]'s; none
    /// when it is another's or not JSON.
    pub fn from_listing(line: &str, id: &str) -> Option<Facts> {
        #[derive(Deserialize)]
        struct Entry {
            id: Option<String>,
            duration: Option<f64>,
            view_count: Option<f64>,
            timestamp: Option<f64>,
            live_status: Option<String>,
        }
        let entry: Entry = serde_json::from_str(line).ok()?;
        if entry.id.as_deref() != Some(id) {
            return None;
        }
        let live = match entry.live_status.as_deref() {
            Some("is_live") => Some("is_live"),
            Some("is_upcoming") => Some("is_upcoming"),
            _ => None,
        };
        // As Dart's `round` and `toInt` would: halves away from zero, the
        // rest cut toward zero.
        let length = entry.duration.map(|d| d.round() as i64);
        Some(Facts {
            length: if live.is_some() || length == Some(0) {
                None
            } else {
                length
            },
            views: entry.view_count.map(|v| v as i64),
            published: None,
            stamp: entry.timestamp.map(|t| t as i64),
            live,
        })
        .filter(|f| length.is_some() || f.views.is_some() || f.stamp.is_some() || f.live.is_some())
    }
}

/// Why a `/player` [answer] had nothing, in a few words for the log.
pub fn player_why(answer: &str) -> String {
    if answer.starts_with("HTTP ") {
        return answer.to_owned();
    }
    let Some(status) = STATUS.captures(answer) else {
        return "no playability status".to_owned();
    };
    let mut why = status.get(1).map_or("", |m| m.as_str()).to_owned();
    if let Some(reason) = status.get(2) {
        why.push_str(": ");
        why.push_str(reason.as_str());
    }
    why
}

/// [Facts::from_player] for Dart: `{length?, views?, published?, live?}`.
/// Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [answer] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_player_facts(answer: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `answer` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&Facts::from_player(unsafe { outside(answer, length) }))
}

/// [player_why] for Dart. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [answer] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_player_why(answer: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `answer` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give(player_why(unsafe { outside(answer, length) }))
}

/// [Facts::from_listing] for Dart: `{line, id}` in, `{length?, views?,
/// stamp?, live?}` or `null` out. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_listing_facts(request: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Request {
        line: String,
        id: String,
    }
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    let request = serde_json::from_str::<Request>(unsafe { outside(request, length) });
    give_json(
        &request
            .ok()
            .and_then(|r| Facts::from_listing(&r.line, &r.id)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_player_answer() {
        let facts = Facts::from_player(
            r#"{"videoDetails":{"lengthSeconds":"754","viewCount":"12345"},"microformat":{"playerMicroformatRenderer":{"publishDate":"2026-10-30T05:00:00-07:00"}}}"#,
        );
        assert_eq!(facts.length, Some(754));
        assert_eq!(facts.views, Some(12345));
        assert_eq!(
            facts.published.as_deref(),
            Some("2026-10-30T05:00:00-07:00")
        );
        assert_eq!(
            Facts::from_player(r#"{"lengthSeconds":"0","viewCount":"9"}"#).length,
            None
        );
        assert_eq!(
            Facts::from_player(r#"{"status":"ERROR"}"#),
            Facts::default()
        );
    }

    #[test]
    fn lives_and_ended_lives() {
        let live = Facts::from_player(r#"{"lengthSeconds":"0","isLive":true,"viewCount":"40"}"#);
        assert_eq!((live.length, live.live), (None, Some("is_live")));
        let ended = Facts::from_player(
            r#"{"adaptiveFormats":[{"approxDurationMs":"3605120"},{"approxDurationMs":"3605201"}],"lengthSeconds":"0"}"#,
        );
        assert_eq!((ended.length, ended.live), (Some(3605), None));
        let huge = Facts::from_player(r#"{"lengthSeconds":"99999999999999999999999"}"#);
        assert_eq!(huge.length, None);
    }

    #[test]
    fn says_why() {
        assert_eq!(
            player_why(
                r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Sign in to confirm you’re not a bot"}}"#
            ),
            "LOGIN_REQUIRED: Sign in to confirm you’re not a bot"
        );
        assert_eq!(player_why("HTTP 403"), "HTTP 403");
        assert_eq!(player_why("{}"), "no playability status");
    }

    #[test]
    fn reads_a_listing_line() {
        let facts = Facts::from_listing(
            r#"{"id":"abc","duration":61.6,"view_count":5,"timestamp":1700000000}"#,
            "abc",
        )
        .expect("facts");
        assert_eq!(
            (facts.length, facts.views, facts.stamp),
            (Some(62), Some(5), Some(1700000000))
        );
        assert_eq!(
            Facts::from_listing(r#"{"id":"other","duration":3}"#, "abc"),
            None
        );
        assert_eq!(Facts::from_listing("not json", "abc"), None);
        assert_eq!(Facts::from_listing(r#"{"id":"abc"}"#, "abc"), None);
        let live = Facts::from_listing(
            r#"{"id":"abc","duration":0,"live_status":"is_live"}"#,
            "abc",
        )
        .expect("facts");
        assert_eq!((live.length, live.live), (None, Some("is_live")));
    }
}
