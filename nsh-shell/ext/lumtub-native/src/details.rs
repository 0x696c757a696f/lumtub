//! What the watch page shows under the picture and beside it: the video's
//! title and description in the interface language, its likes, views and
//! day, and the videos YouTube suggests next. One `/next` request, the one
//! the website's watch page makes (as lib/youtube_related.dart asks it),
//! read by the core in one walk (`lumtub_extractor::innertube::next`).

use lumtub_extractor::innertube::{self, Video};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::channel::{self, ChannelSummary};
use crate::search::{self, VideoSummary, clock, format_count, is_video_id};

/// The longest description kept, in characters; YouTube's own limit is 5000.
const MAX_DESCRIPTION: usize = 5000;
/// The most related videos kept.
const MAX_RELATED: usize = 12;
/// The longest day or age kept as YouTube wrote it, in characters.
const MAX_DATE: usize = 60;
/// The longest title or channel name kept, in characters.
const MAX_TEXT: usize = 300;
/// The most chapters kept.
pub(crate) const MAX_CHAPTERS: usize = 500;

/// A titled part of the video, from the uploader's chapter list
/// (lib/models.dart `Chapter`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Chapter {
    /// Seconds from the start.
    pub start: f64,
    pub title: String,
}

/// The video's own details and what to watch next.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WatchDetails {
    /// The title as YouTube shows it in the interface language; empty when
    /// the answer has none.
    pub title: String,
    pub description: String,
    /// Likes; none when hidden.
    pub likes: Option<f64>,
    /// Views in short ("34M"); empty when not given.
    pub views: String,
    /// Seconds since 1970 of the day it was published; none when unsaid.
    pub published: Option<f64>,
    /// The day as YouTube wrote it in the interface language
    /// ("2009年10月24日"), where [published] could not be read from it;
    /// none otherwise.
    pub date: Option<String>,
    /// The suggested videos, in YouTube's order, each once, not this one.
    pub related: Vec<VideoSummary>,
    /// The video's channel; none when the answer names none.
    pub channel: Option<ChannelSummary>,
    /// The other channels that made the video with it, in YouTube's order.
    pub collaborators: Vec<ChannelSummary>,
    /// The chapters in order of their starts; none unless there are two.
    pub chapters: Vec<Chapter>,
    /// The video has a public chat or chat replay.
    pub chat: bool,
}

/// The `/next` request for video [id] with the interface language [hl].
pub(crate) fn request(id: &str, hl: &str) -> Value {
    let hl = crate::web_session::youtube_hl(hl);
    // The counts in the answer are written in this language.
    lumtub_extractor::counts::set_language(&hl);
    json!({
        "context": {"client": {
            "clientName": "WEB",
            "clientVersion": search::CLIENT_VERSION,
            "hl": hl,
        }},
        "videoId": id,
    })
}

fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// The uploader's chapters on the player bar of [answer], in order, as
/// `Chapter.listFrom` keeps them: none unless there are at least two.
fn chapters(answer: &Value) -> Vec<Chapter> {
    let markers = answer
        .pointer("/playerOverlays/playerOverlayRenderer/decoratedPlayerBarRenderer/decoratedPlayerBarRenderer/playerBar/multiMarkersPlayerBarRenderer/markersMap")
        .and_then(Value::as_array);
    // The uploader's, else YouTube's automatic ones.
    let list = ["DESCRIPTION_CHAPTERS", "AUTO_CHAPTERS"]
        .iter()
        .find_map(|key| {
            markers
                .into_iter()
                .flatten()
                .find(|m| m["key"] == *key)
                .and_then(|m| m["value"]["chapters"].as_array())
        });
    let mut chapters: Vec<Chapter> = list
        .into_iter()
        .flatten()
        .take(MAX_CHAPTERS)
        .filter_map(|c| {
            let c = &c["chapterRenderer"];
            let start = c["timeRangeStartMillis"].as_f64().filter(|s| *s >= 0.0)?;
            let title = c["title"]["simpleText"].as_str().map_or_else(
                || {
                    c["title"]["runs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| r["text"].as_str())
                        .collect()
                },
                str::to_owned,
            );
            Some(Chapter {
                start: start / 1000.0,
                title: cut(title.trim(), MAX_TEXT),
            })
        })
        .collect();
    if chapters.len() < 2 {
        chapters = listed_chapters(answer);
    }
    chapters.sort_by(|a, b| a.start.total_cmp(&b.start));
    if chapters.len() < 2 {
        chapters.clear();
    }
    chapters
}

/// The chapters of the panel beside the video, which YouTube also fills
/// from the timestamps of the description.
fn listed_chapters(answer: &Value) -> Vec<Chapter> {
    answer["engagementPanels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            p.pointer(
                "/engagementPanelSectionListRenderer/content/macroMarkersListRenderer/contents",
            )
            .and_then(Value::as_array)
        })
        .map(|rows| {
            rows.iter()
                .take(MAX_CHAPTERS)
                .filter_map(|row| {
                    let row = &row["macroMarkersListItemRenderer"];
                    let title = row["title"]["simpleText"].as_str()?;
                    let time = row["timeDescription"]["simpleText"].as_str()?;
                    let start = time.split(':').try_fold(0u32, |sum, part| {
                        sum.checked_mul(60)?.checked_add(part.parse().ok()?)
                    })?;
                    Some(Chapter {
                        start: f64::from(start),
                        title: cut(title.trim(), MAX_TEXT),
                    })
                })
                .collect::<Vec<_>>()
        })
        .find(|list| list.len() >= 2)
        .unwrap_or_default()
}

/// A related video as a row of the lists.
fn summary(video: &Video, language: &str, now: u64) -> Option<VideoSummary> {
    if !is_video_id(&video.id) {
        return None;
    }
    let seconds = video.duration.filter(|_| !video.live).map(f64::from);
    let views = video.view_count.map(|v| v as f64);
    let age = video.age.as_deref().filter(|_| !video.live);
    let published = age
        .and_then(lumtub_extractor::listing::ago)
        .and_then(|ago| now.checked_sub(ago))
        .map(|at| at as f64);
    Some(VideoSummary {
        // Only English says how long ago in words that are read.
        age: age
            .filter(|_| published.is_none())
            .map(|age| cut(age.trim(), MAX_DATE))
            .filter(|age| !age.is_empty()),
        members: video.members_only,
        starts: None,
        published,
        id: video.id.clone(),
        kind: "video".to_owned(),
        title: cut(&video.title, MAX_TEXT),
        channel: cut(&video.channel, MAX_TEXT),
        channel_id: video
            .channel_id
            .clone()
            .filter(|id| crate::channel::is_channel_id(id))
            .unwrap_or_default(),
        seconds,
        views,
        live: video.live,
        length: seconds.map(clock).unwrap_or_default(),
        count: views.map(|v| format_count(v, language)).unwrap_or_default(),
        thumbnail: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", video.id),
    })
}

/// The details in YouTube's `/next` answer [answer] for video [id], counts
/// written for [language], [now] being seconds since 1970.
pub(crate) fn read(answer: &Value, id: &str, language: &str, now: u64) -> WatchDetails {
    let next = innertube::next(answer, now);
    let mut related: Vec<VideoSummary> = Vec::new();
    for video in &next.related {
        if related.len() >= MAX_RELATED {
            break;
        }
        if video.id != id
            && related.iter().all(|r| r.id != video.id)
            && let Some(row) = summary(video, language, now)
            && crate::filters::keep(&row)
        {
            related.push(row);
        }
    }
    let (title, description, likes) = next.text.map_or_else(Default::default, |text| {
        (text.title, text.description, text.likes)
    });
    let mut owners = channel::owners(answer, language).into_iter();
    WatchDetails {
        title: cut(&title, MAX_TEXT),
        description: cut(&description, MAX_DESCRIPTION),
        likes: likes.filter(|l| *l >= 0).map(|l| l as f64),
        views: next
            .facts
            .views
            .map(|v| format_count(v as f64, language))
            .unwrap_or_default(),
        published: next.facts.published.map(|p| p as f64),
        date: next
            .date
            .filter(|_| next.facts.published.is_none())
            .map(|date| cut(&date, MAX_DATE)),
        related,
        channel: owners.next(),
        collaborators: owners.collect(),
        chapters: chapters(answer),
        chat: lumtub_extractor::live_chat::answer(answer).start.is_some(),
    }
}

/// The details saved with a download (yt-dlp's [info]), for when YouTube
/// cannot be reached: nothing to watch next.
pub(crate) fn saved(info: &Map<String, Value>, language: &str) -> WatchDetails {
    let text = |key: &str| info.get(key).and_then(Value::as_str).unwrap_or_default();
    let count = |key: &str| info.get(key).and_then(Value::as_f64).filter(|n| *n >= 0.0);
    let channel_id = text("channel_id");
    WatchDetails {
        title: cut(text("title"), MAX_TEXT),
        description: cut(text("description"), MAX_DESCRIPTION),
        likes: count("like_count"),
        views: count("view_count")
            .map(|n| format_count(n, language))
            .unwrap_or_default(),
        published: day(text("upload_date")),
        date: None,
        related: Vec::new(),
        channel: channel::is_channel_id(channel_id).then(|| ChannelSummary {
            id: channel_id.to_owned(),
            name: cut(text("channel"), MAX_TEXT),
            avatar: String::new(),
            subscribers: String::new(),
        }),
        collaborators: Vec::new(),
        chapters: Vec::new(),
        chat: false,
    }
}

/// yt-dlp's `YYYYMMDD` as seconds since 1970.
fn day(date: &str) -> Option<f64> {
    if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (month, day) = (date[4..6].parse().ok()?, date[6..].parse().ok()?);
    let fine = (1..=12).contains(&month) && (1..=31).contains(&day);
    let year = date[..4].parse().ok()?;
    fine.then(|| (innertube::days_from_civil(year, month, day) * 86_400) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact(id: &str, title: &str) -> Value {
        json!({"compactVideoRenderer": {
            "videoId": id,
            "title": {"simpleText": title},
            "shortBylineText": {"runs": [{"text": "A channel"}]},
            "lengthText": {"simpleText": "4:05"},
            "viewCountText": {"simpleText": "1,234 views"}
        }})
    }

    #[test]
    fn saved_details_are_read_from_the_offline_info() {
        let info = json!({
            "title": "Saved",
            "description": "About it",
            "view_count": 1234,
            "upload_date": "20250103",
            "channel": "A channel",
            "channel_id": "UCabcdefghijklmnopqrstuv"
        });
        let details = saved(info.as_object().unwrap(), "en");
        assert_eq!(details.title, "Saved");
        assert_eq!(details.views, "1.2K");
        assert_eq!(details.likes, None);
        assert_eq!(details.published, Some(1_735_862_400.0));
        assert_eq!(
            details.channel.map(|c| c.name).as_deref(),
            Some("A channel")
        );
        assert_eq!(day("2025"), None);
        assert_eq!(day("20251301"), None);
    }

    #[test]
    fn related_videos_leave_out_this_one_and_repeats() {
        let answer = json!({"contents": {"twoColumnWatchNextResults": {
            "secondaryResults": {"secondaryResults": {"results": [
                compact("AAAAAAAAAAA", "This one"),
                compact("BBBBBBBBBBB", "Next"),
                compact("BBBBBBBBBBB", "Next again"),
                compact("bad", "Not an id"),
            ]}}
        }}});
        let details = read(&answer, "AAAAAAAAAAA", "en", 0);
        let ids: Vec<&str> = details.related.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["BBBBBBBBBBB"]);
        assert_eq!(details.related[0].title, "Next");
        assert_eq!(details.related[0].length, "4:05");
        assert_eq!(details.related[0].count, "1.2K");
    }

    #[test]
    fn a_related_video_s_age_is_counted_back_from_now() {
        let mut video = compact("BBBBBBBBBBB", "Next");
        video["compactVideoRenderer"]["publishedTimeText"] = json!({"simpleText": "2 days ago"});
        let answer = json!({"contents": {"twoColumnWatchNextResults": {
            "secondaryResults": {"secondaryResults": {"results": [video]}}
        }}});
        let now = 1_800_000_000;
        let details = read(&answer, "AAAAAAAAAAA", "en", now);
        assert_eq!(
            details.related[0].published,
            Some((now - 2 * 86_400) as f64)
        );
    }

    #[test]
    fn a_day_and_an_age_in_another_language_s_words_are_kept_as_written() {
        let related = json!({"lockupViewModel": {
            "contentId": "BBBBBBBBBBB",
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "metadata": {"lockupMetadataViewModel": {
                "title": {"content": "Next"},
                "metadata": {"contentMetadataViewModel": {"metadataRows": [
                    {"metadataParts": [{"text": {"content": "A channel"}}]},
                    {"metadataParts": [
                        {"text": {"content": "91万"}, "accessibilityLabel": "91万次观看"},
                        {"text": {"content": "2年前"}, "accessibilityLabel": "2年前"}
                    ]}
                ]}}
            }}
        }});
        let answer = |date: &str| {
            json!({"contents": {"twoColumnWatchNextResults": {
                "results": {"results": {"contents": [{"videoPrimaryInfoRenderer": {
                    "title": {"runs": [{"text": "Shown"}]},
                    "dateText": {"simpleText": date}
                }}]}},
                "secondaryResults": {"secondaryResults": {"results": [related.clone()]}}
            }}})
        };
        let chinese = read(
            &answer("2009年10月24日"),
            "AAAAAAAAAAA",
            "zh",
            1_800_000_000,
        );
        assert_eq!(chinese.published, None);
        assert_eq!(chinese.date.as_deref(), Some("2009年10月24日"));
        assert_eq!(chinese.related[0].published, None);
        assert_eq!(chinese.related[0].age.as_deref(), Some("2年前"));
        // What is read as a day is shown in the app's own words.
        let english = read(&answer("Oct 24, 2009"), "AAAAAAAAAAA", "en", 1_800_000_000);
        assert_eq!(english.published, Some(1_256_342_400.0));
        assert_eq!(english.date, None);
    }

    #[test]
    fn chapters_come_in_order_and_only_two_or_more() {
        let chapter = |title: &str, ms: i64| json!({"chapterRenderer": {"title": {"simpleText": title}, "timeRangeStartMillis": ms}});
        let answer = |list: Vec<Value>| {
            json!({"playerOverlays": {"playerOverlayRenderer": {"decoratedPlayerBarRenderer": {"decoratedPlayerBarRenderer": {"playerBar": {"multiMarkersPlayerBarRenderer": {"markersMap": [
                {"key": "QUIZ_MARKERS", "value": {"chapters": [chapter("Quiz", 5)]}},
                {"key": "DESCRIPTION_CHAPTERS", "value": {"chapters": list}}
            ]}}}}}}})
        };
        let read_back = read(
            &answer(vec![
                chapter("Two", 67_000),
                chapter(" One ", 0),
                chapter("Bad", -1),
            ]),
            "AAAAAAAAAAA",
            "en",
            0,
        );
        assert_eq!(
            read_back.chapters,
            [
                Chapter {
                    start: 0.0,
                    title: "One".into()
                },
                Chapter {
                    start: 67.0,
                    title: "Two".into()
                }
            ]
        );
        assert!(
            read(&answer(vec![chapter("Only", 0)]), "AAAAAAAAAAA", "en", 0)
                .chapters
                .is_empty()
        );
    }

    #[test]
    fn an_empty_answer_reads_as_nothing() {
        let details = read(&json!({}), "AAAAAAAAAAA", "en", 0);
        assert!(details.related.is_empty());
        assert!(details.title.is_empty() && details.likes.is_none());
        assert_eq!(details.published, None);
    }

    #[test]
    fn the_request_asks_in_the_interface_language() {
        let body = request("AAAAAAAAAAA", "zh-Hans");
        assert_eq!(body["context"]["client"]["hl"], "zh-CN");
        assert_eq!(body["videoId"], "AAAAAAAAAAA");
    }

    #[test]
    fn the_panels_timestamps_are_chapters() {
        let row = |time: &str| {
            json!({"macroMarkersListItemRenderer": {
                "title": {"simpleText": time}, "timeDescription": {"simpleText": time}}})
        };
        let answer = json!({"engagementPanels": [{"engagementPanelSectionListRenderer": {
            "content": {"macroMarkersListRenderer": {"contents": [row("0:00"), row("1:02:03")]}}}}]});
        let starts: Vec<f64> = chapters(&answer).iter().map(|c| c.start).collect();
        assert_eq!(starts, [0.0, 3723.0]);
    }
}
