//! YouTube extras, as the Flutter app's (lib/sponsor_block.dart,
//! lib/return_dislike.dart): SponsorBlock's skip segments, asked by the
//! first four hex digits of the id's hash so the server cannot tell which
//! video is watched, and Return YouTube Dislike's estimated dislikes, which
//! needs the whole id and so is off unless turned on.

use lumtub_core::{hashes, http};
use nsh_core::prelude::*;
use serde_json::Value;
use std::time::Duration;

/// The categories that may be skipped (`sponsorCategoryNames`).
pub(crate) const CATEGORIES: [&str; 8] = [
    "sponsor",
    "selfpromo",
    "interaction",
    "intro",
    "outro",
    "preview",
    "music_offtopic",
    "filler",
];
/// The most segments kept for one video.
pub(crate) const MAX_SEGMENTS: usize = 200;
/// Within this many seconds of a segment's end it is not skipped: the jump
/// would land where playing on lands anyway.
const END_MARGIN: f64 = 0.5;
const TIMEOUT: Duration = Duration::from_secs(10);

/// A part of a video to skip, in seconds.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SkipSegment {
    pub start: f64,
    pub end: f64,
    pub category: String,
}

/// Where to jump from [position], and the category skipped: the end of the
/// segment [segments] (in order) [position] is in, none outside them.
pub(crate) fn skip_from(segments: &[(f64, f64, String)], position: f64) -> Option<(f64, &str)> {
    segments
        .iter()
        .find(|(start, end, _)| position >= *start && position < end - END_MARGIN)
        .map(|(_, end, category)| (*end, category.as_str()))
}

/// The segments of SponsorBlock answer [body] for [id] in [categories].
fn read(body: &[u8], id: &str, categories: &[String]) -> Vec<SkipSegment> {
    let Ok(answer) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    hashes::segments(&answer, id, categories)
        .into_iter()
        .take(MAX_SEGMENTS)
        .map(|s| SkipSegment {
            start: s.start as f64 / 1000.0,
            end: s.end as f64 / 1000.0,
            category: s.category,
        })
        .collect()
}

/// SponsorBlock and Return YouTube Dislike.
#[module]
pub struct Extras;

#[module]
impl Extras {
    /// Video [id]'s SponsorBlock segments in [categories] (of
    /// [CATEGORIES]); none when nothing is marked or the server cannot be
    /// reached, so playing never waits on it.
    pub async fn skip_segments(id: String, categories: Vec<String>) -> Vec<SkipSegment> {
        let categories: Vec<String> = categories
            .into_iter()
            .filter(|c| CATEGORIES.contains(&c.as_str()))
            .collect();
        if !crate::search::is_video_id(&id) || categories.is_empty() {
            return Vec::new();
        }
        // The names are of [CATEGORIES]: letters and `_`, so only the JSON
        // around them needs escaping in the address.
        let asked = format!(
            "%5B{}%5D",
            categories
                .iter()
                .map(|c| format!("%22{c}%22"))
                .collect::<Vec<_>>()
                .join("%2C")
        );
        let work = async move {
            let response = http::client()
                .get(format!(
                    "https://sponsor.ajay.app/api/skipSegments/{}?categories={asked}",
                    hashes::hash_prefix(&id)
                ))
                .timeout(TIMEOUT)
                .send()
                .await
                .ok()?;
            if !response.status().is_success() {
                return None;
            }
            let body = http::read_capped(response).await?;
            Some(read(&body, &id, &categories))
        };
        http::runtime()
            .spawn(work)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Video [id]'s estimated dislikes in short in [language] ("1.2K",
    /// "1.2万"), for `Dislike {0}`; none when unknown.
    pub async fn dislikes(id: String, language: String) -> Option<String> {
        let language = crate::youtube::short_tag(language);
        if !crate::search::is_video_id(&id) {
            return None;
        }
        let work = async move {
            let response = http::client()
                .get(format!(
                    "https://returnyoutubedislikeapi.com/votes?videoId={id}"
                ))
                .timeout(TIMEOUT)
                .send()
                .await
                .ok()?;
            if !response.status().is_success() {
                return None;
            }
            let body = http::read_capped(response).await?;
            let data: Value = serde_json::from_slice(&body).ok()?;
            data.get("dislikes")?.as_f64().filter(|d| *d >= 0.0)
        };
        let count = http::runtime().spawn(work).await.ok().flatten()?;
        Some(crate::search::format_count(count, &language))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_inside_a_segment_jumps_to_its_end() {
        let segments = vec![
            (10.0, 20.0, "sponsor".to_owned()),
            (50.0, 60.0, "outro".to_owned()),
        ];
        assert_eq!(skip_from(&segments, 12.0), Some((20.0, "sponsor")));
        assert_eq!(skip_from(&segments, 19.8), None);
        assert_eq!(skip_from(&segments, 30.0), None);
        assert_eq!(skip_from(&segments, 50.0), Some((60.0, "outro")));
    }

    #[test]
    fn only_the_videos_own_skips_are_read() {
        let body = br#"[{"videoID":"dQw4w9WgXcQ","segments":[{"segment":[1.5,9],"category":"sponsor","actionType":"skip"},{"segment":[20,30],"category":"sponsor","actionType":"mute"}]},{"videoID":"aaaaaaaaaaa","segments":[{"segment":[1,2],"category":"sponsor","actionType":"skip"}]}]"#;
        let found = read(body, "dQw4w9WgXcQ", &["sponsor".to_owned()]);
        assert_eq!(
            found,
            vec![SkipSegment {
                start: 1.5,
                end: 9.0,
                category: "sponsor".into()
            }]
        );
        assert!(read(b"not json", "dQw4w9WgXcQ", &["sponsor".to_owned()]).is_empty());
    }
}
