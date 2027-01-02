//! YouTube extras, as the Flutter app's (lib/sponsor_block.dart,
//! lib/return_dislike.dart): SponsorBlock's skip segments, asked by the
//! first four hex digits of the id's hash so the server cannot tell which
//! video is watched, and Return YouTube Dislike's estimated dislikes, which
//! needs the whole id and so is off unless turned on, and DeArrow's titles
//! and thumbnails (lib/dearrow.dart), asked by the hash prefix too.

use lumtub_net::{hashes, http};
use nsh_core::prelude::*;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;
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

/// The most answers of SponsorBlock kept, the oldest out first.
const KNOWN: usize = 200;

/// SponsorBlock's answers of this session, so replaying or going back to a
/// video, or downloading it, asks once.
static KNOWN_SEGMENTS: Mutex<VecDeque<(String, Vec<SkipSegment>)>> = Mutex::new(VecDeque::new());

fn known(key: &str) -> Option<Vec<SkipSegment>> {
    KNOWN_SEGMENTS
        .lock()
        .expect("lock poisoned by a panic")
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, segments)| segments.clone())
}

fn keep(key: String, segments: Vec<SkipSegment>) {
    let mut kept = KNOWN_SEGMENTS.lock().expect("lock poisoned by a panic");
    kept.retain(|(k, _)| *k != key);
    if kept.len() >= KNOWN {
        kept.pop_front();
    }
    kept.push_back((key, segments));
}

/// A part of a video to skip, in seconds.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SkipSegment {
    pub start: f64,
    pub end: f64,
    pub category: String,
}

/// A video's likes and dislikes as Return YouTube Dislike estimates them.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VideoVotes {
    pub likes: Option<f64>,
    pub dislikes: f64,
}

/// The votes in answer [data]; none when it has no dislikes.
fn read_votes(data: &Value) -> Option<VideoVotes> {
    let count = |key: &str| data.get(key)?.as_f64().filter(|n| *n >= 0.0);
    Some(VideoVotes {
        likes: count("likes"),
        dislikes: count("dislikes")?,
    })
}

/// What DeArrow's users put in place of a video's title and thumbnail;
/// empty keeps YouTube's.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct VideoBranding {
    pub title: String,
    /// The address of the frame DeArrow's server renders.
    pub thumbnail: String,
}

/// The branding of [id] in DeArrow answer [body]: the title when
/// [titles], the frame's address when [thumbnails].
fn read_branding(body: &[u8], id: &str, titles: bool, thumbnails: bool) -> VideoBranding {
    let Ok(answer) = serde_json::from_slice::<Value>(body) else {
        return VideoBranding::default();
    };
    let found = hashes::branding(&answer, id);
    VideoBranding {
        title: found
            .title
            .filter(|t| titles && !t.is_empty())
            .map(|t| t.chars().take(MAX_TITLE).collect())
            .unwrap_or_default(),
        thumbnail: found
            .thumbnail_time
            .filter(|t| thumbnails && t.is_finite() && *t >= 0.0)
            .map(|time| {
                format!(
                    "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID={id}&time={time}"
                )
            })
            .unwrap_or_default(),
    }
}

/// The longest DeArrow title kept.
const MAX_TITLE: usize = 300;

/// Where to jump from [position], and the category skipped: the end of the
/// segment [segments] (in order of their starts) [position] is in, none
/// outside them. Segments that overlap or follow within [END_MARGIN] are
/// one jump, and no jump goes past [duration], the video's real length
/// (0 when not known): SponsorBlock's times can be of another cut of the
/// video. One pass over the segments.
pub(crate) fn skip_from(
    segments: &[(f64, f64, String)],
    position: f64,
    duration: f64,
) -> Option<(f64, &str)> {
    let first = segments
        .iter()
        .position(|(start, end, _)| position >= *start && position < *end)?;
    let (_, end, category) = &segments[first];
    let mut end = *end;
    for (start, other, _) in &segments[first + 1..] {
        if *start > end + END_MARGIN {
            break;
        }
        end = end.max(*other);
    }
    if duration > 0.0 {
        end = end.min(duration);
    }
    (position < end - END_MARGIN).then_some((end, category.as_str()))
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
        let mut categories: Vec<String> = categories
            .into_iter()
            .filter(|c| CATEGORIES.contains(&c.as_str()))
            .collect();
        categories.sort_unstable();
        if !crate::search::is_video_id(&id) || categories.is_empty() {
            return Vec::new();
        }
        if let Some(mut saved) = crate::local_video::segments(&id).await {
            saved.retain(|s| categories.contains(&s.category));
            return saved;
        }
        let key = format!("{id} {}", categories.join(","));
        if let Some(segments) = known(&key) {
            return segments;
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
            // 404: no video with this prefix has segments, which is an
            // answer too; a failure is asked again.
            let found = if response.status().as_u16() == 404 {
                Vec::new()
            } else if response.status().is_success() {
                read(&http::read_capped(response).await?, &id, &categories)
            } else {
                return None;
            };
            keep(key, found.clone());
            Some(found)
        };
        http::runtime()
            .spawn(work)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Video [id]'s DeArrow title (when [titles]) and thumbnail (when
    /// [thumbnails]); empty when it has none or the server cannot be
    /// reached.
    pub async fn branding(id: String, titles: bool, thumbnails: bool) -> VideoBranding {
        if !crate::search::is_video_id(&id) || !(titles || thumbnails) {
            return VideoBranding::default();
        }
        let work = async move {
            let response = http::client()
                .get(format!(
                    "https://sponsor.ajay.app/api/branding/{}",
                    hashes::hash_prefix(&id)
                ))
                .timeout(TIMEOUT)
                .send()
                .await
                .ok()?;
            // 404: no video with this prefix has submissions.
            if !response.status().is_success() {
                return None;
            }
            let body = http::read_capped(response).await?;
            Some(read_branding(&body, &id, titles, thumbnails))
        };
        http::runtime()
            .spawn(work)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Video [id]'s estimated votes; none when unknown.
    pub async fn votes(id: String) -> Option<VideoVotes> {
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
            read_votes(&serde_json::from_slice(&body).ok()?)
        };
        http::runtime().spawn(work).await.ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn votes_need_the_dislikes() {
        let votes = read_votes(&serde_json::json!({"likes": 12, "dislikes": 3}));
        assert_eq!(
            votes,
            Some(VideoVotes {
                likes: Some(12.0),
                dislikes: 3.0
            })
        );
        assert_eq!(read_votes(&serde_json::json!({"likes": 12})), None);
    }

    #[test]
    fn dearrow_answers_give_a_title_and_a_frame() {
        let body = br#"{"dQw4w9WgXcQ": {"titles": [{"title": "> A plain title", "votes": 1, "locked": false, "original": false}], "thumbnails": [{"timestamp": 12.5, "votes": 0, "locked": false, "original": false}]}}"#;
        let both = read_branding(body, "dQw4w9WgXcQ", true, true);
        assert_eq!(both.title, "A plain title");
        assert_eq!(
            both.thumbnail,
            "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=dQw4w9WgXcQ&time=12.5"
        );
        let titles = read_branding(body, "dQw4w9WgXcQ", true, false);
        assert!(titles.thumbnail.is_empty());
        assert_eq!(
            read_branding(body, "other", true, true),
            VideoBranding::default()
        );
    }

    #[test]
    fn a_position_inside_a_segment_jumps_to_its_end() {
        let segments = vec![
            (10.0, 20.0, "sponsor".to_owned()),
            (50.0, 60.0, "outro".to_owned()),
        ];
        assert_eq!(skip_from(&segments, 12.0, 0.0), Some((20.0, "sponsor")));
        assert_eq!(skip_from(&segments, 19.8, 0.0), None);
        assert_eq!(skip_from(&segments, 30.0, 0.0), None);
        assert_eq!(skip_from(&segments, 50.0, 0.0), Some((60.0, "outro")));
    }

    #[test]
    fn segments_that_touch_are_one_jump_and_none_goes_past_the_end() {
        let segments = vec![
            (10.0, 20.0, "sponsor".to_owned()),
            (15.0, 18.0, "selfpromo".to_owned()),
            (19.0, 30.0, "interaction".to_owned()),
            (30.3, 40.0, "sponsor".to_owned()),
            (45.0, 50.0, "intro".to_owned()),
            (590.0, 603.0, "outro".to_owned()),
        ];
        // Overlapping, inside one another and following at once.
        assert_eq!(skip_from(&segments, 12.0, 600.0), Some((40.0, "sponsor")));
        assert_eq!(
            skip_from(&segments, 25.0, 600.0),
            Some((40.0, "interaction"))
        );
        // The next one stands apart.
        assert_eq!(skip_from(&segments, 46.0, 600.0), Some((50.0, "intro")));
        // Marked on a longer cut: the jump ends with the video, and at its
        // end there is nothing left to skip.
        assert_eq!(skip_from(&segments, 591.0, 600.0), Some((600.0, "outro")));
        assert_eq!(skip_from(&segments, 599.9, 600.0), None);
        assert_eq!(skip_from(&segments, 599.9, 0.0), Some((603.0, "outro")));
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

    #[test]
    fn a_sessions_answers_are_kept_up_to_a_cap() {
        for i in 0..=KNOWN {
            keep(format!("kept-{i}"), Vec::new());
        }
        assert_eq!(known("kept-0"), None);
        assert_eq!(known(&format!("kept-{KNOWN}")), Some(Vec::new()));
    }
}
