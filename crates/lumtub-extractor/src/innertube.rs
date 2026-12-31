//! Reading YouTube's own web responses (InnerTube). They decode to megabytes
//! of nested objects of which a few fields are used, so they are read here
//! and Dart gets only the result.

use serde::Serialize;
use serde_json::{Map, Value};
use std::os::raw::c_char;

use crate::counts::count_in;
use crate::filter::{Language, alike, is_latin, reading};
use lumtub_ffi::{give_json, outside};

/// The value at [path] of nested objects.
pub(crate) fn at<'a>(node: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter()
        .try_fold(node, |current, key| current.as_object()?.get(*key))
}

/// Text from YouTube's `simpleText`, `runs` or `content` shapes, or an
/// accessibility label.
pub(crate) fn text_of(node: Option<&Value>) -> String {
    match node {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(map)) => {
            if let Some(Value::String(simple)) =
                map.get("simpleText").or_else(|| map.get("content"))
            {
                return simple.clone();
            }
            if let Some(Value::Array(runs)) = map.get("runs") {
                return runs
                    .iter()
                    .map(|run| match run.get("text") {
                        Some(Value::String(s)) => s.clone(),
                        Some(Value::Null) | None => String::new(),
                        Some(other) => other.to_string(),
                    })
                    .collect();
            }
            match map
                .get("accessibility")
                .and_then(|a| at(a, &["accessibilityData", "label"]))
            {
                Some(Value::String(label)) => label.clone(),
                _ => String::new(),
            }
        }
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| text_of(Some(v)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// The first `UC…` channel id under [node].
pub(crate) fn browse_id(node: Option<&Value>) -> Option<String> {
    match node? {
        Value::Object(map) => {
            if let Some(Value::String(id)) = map.get("browseId")
                && id.starts_with("UC")
            {
                return Some(id.clone());
            }
            map.values().find_map(|value| browse_id(Some(value)))
        }
        Value::Array(list) => list.iter().find_map(|value| browse_id(Some(value))),
        _ => None,
    }
}

/// `1:02:03` or `4:05` as seconds.
pub(crate) fn seconds(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    let digits = |s: &str, max: usize| {
        (!s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    let (hours, minutes, secs) = match parts.as_slice() {
        [m, s] => (0, digits(m, 2)?, *s),
        [h, m, s] => (digits(h, 9)?, digits(m, 2)?, *s),
        _ => return None,
    };
    if secs.len() != 2 {
        return None;
    }
    hours
        .checked_mul(3600)?
        .checked_add(minutes * 60 + digits(secs, 2)?)
}

fn contains_ignore_case(text: &str, words: &[&str]) -> bool {
    let lower = text.to_lowercase();
    words.iter().any(|word| lower.contains(word))
}

/// View counts such as `1,234 次观看`, `12万次观看`, `3.4亿`, `12萬次觀看` or
/// `1.2M views`.
pub(crate) fn count(text: &str) -> Option<u64> {
    if !contains_ignore_case(text, &["观看", "觀看", "views", "次"]) {
        return None;
    }
    let start = text.find(|c: char| c.is_ascii_digit() || c == '.' || c == ',')?;
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(rest.len());
    let number: f64 = rest[..end].replace(',', "").parse().ok()?;
    let factor = match rest[end..]
        .trim_start()
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
    {
        Some('万' | '萬') => 1e4,
        Some('亿' | '億') => 1e8,
        Some('K') => 1e3,
        Some('M') => 1e6,
        Some('B') => 1e9,
        _ => 1.0,
    };
    Some((number * factor).round() as u64)
}

/// A number standing alone, as "2.9万", "25亿" or "1.2K": a view count
/// written without the word for views.
pub(crate) fn bare_count(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits = text.trim_end_matches(['万', '萬', '亿', '億', 'K', 'M', 'B', 'k']);
    if digits.is_empty()
        || text.chars().count() - digits.chars().count() > 1
        || !digits.starts_with(|c: char| c.is_ascii_digit())
        || !digits
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    count(&format!("{text} views"))
}

/// A video as Dart's VideoItem takes it.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_count: Option<u64>,
    pub live: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub members_only: bool,
    /// How long ago it was published, as YouTube wrote it in the language
    /// asked for ("3 days ago").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age: Option<String>,
}

/// Whether a listed video carries YouTube's members-only badge, whose style
/// is `BADGE_STYLE_TYPE_MEMBERS_ONLY` (or `BADGE_MEMBERS_ONLY` in the newer
/// view models) whatever the interface language says on it.
pub(crate) fn members_only(node: &Value) -> bool {
    match node {
        Value::String(text) => text.contains("MEMBERS_ONLY"),
        Value::Object(map) => members_only_in(map),
        Value::Array(list) => list.iter().any(members_only),
        _ => false,
    }
}

/// [members_only] for an object, skipping what the uploader writes.
fn members_only_in(map: &Map<String, Value>) -> bool {
    map.iter().any(|(key, value)| match key.as_str() {
        "title"
        | "headline"
        | "descriptionSnippet"
        | "detailedMetadataSnippets"
        | "navigationEndpoint" => false,
        _ => members_only(value),
    })
}

/// Whether a `style` or `badgeStyle` under [node] is [style].
fn has_style(node: Option<&Value>, style: &str) -> bool {
    match node {
        Some(Value::Object(map)) => map.iter().any(|(key, value)| {
            (matches!(key.as_str(), "style" | "badgeStyle") && value.as_str() == Some(style))
                || has_style(Some(value), style)
        }),
        Some(Value::Array(list)) => list.iter().any(|v| has_style(Some(v), style)),
        _ => false,
    }
}

fn video_id(node: &Map<String, Value>, key: &str) -> Option<String> {
    node.get(key)
        .and_then(Value::as_str)
        .filter(|id| id.chars().count() == 11)
        .map(str::to_owned)
}

fn compact(node: &Map<String, Value>, hl: &str) -> Option<Video> {
    let id = video_id(node, "videoId")?;
    let byline = node
        .get("longBylineText")
        .filter(|v| !v.is_null())
        .or_else(|| node.get("shortBylineText"));
    let badges = text_of(node.get("badges"));
    let watching = matches!(node.get("viewCountText"), Some(Value::Object(_)))
        && contains_ignore_case(
            &text_of(node.get("viewCountText")),
            &["正在观看", "正在觀看", "watching"],
        );
    Some(Video {
        id,
        title: text_of(node.get("title")),
        channel: text_of(byline),
        channel_id: browse_id(byline),
        duration: seconds(&text_of(node.get("lengthText"))),
        view_count: count(&text_of(node.get("viewCountText")))
            .or_else(|| count_in(&text_of(node.get("viewCountText")), hl)),
        // The badge's style says live whatever the language.
        live: badges.contains("直播")
            || badges.to_uppercase().contains("LIVE")
            || watching
            || has_style(node.get("badges"), "BADGE_STYLE_TYPE_LIVE_NOW")
            || has_style(node.get("thumbnailOverlays"), "LIVE"),
        members_only: members_only_in(node),
        age: Some(text_of(node.get("publishedTimeText"))).filter(|t| !t.is_empty()),
    })
}

fn lockup(value: &Value, hl: &str) -> Option<Video> {
    let node = value.as_object()?;
    let id = video_id(node, "contentId")?;
    if let Some(Value::String(kind)) = node.get("contentType")
        && kind != "LOCKUP_CONTENT_TYPE_VIDEO"
    {
        return None;
    }
    let metadata = at(value, &["metadata", "lockupMetadataViewModel"]);
    let title = text_of(metadata.and_then(|m| at(m, &["title"])));
    let mut parts = Vec::new();
    if let Some(Value::Array(rows)) =
        metadata.and_then(|m| at(m, &["metadata", "contentMetadataViewModel", "metadataRows"]))
    {
        for row in rows {
            if let Some(Value::Array(list)) = at(row, &["metadataParts"]) {
                parts.extend(list.iter().map(|part| text_of(at(part, &["text"]))));
            }
        }
    }
    parts.retain(|part| !part.is_empty());
    // The first row names the channel; the next holds views and age.
    let channel = parts.first().cloned().unwrap_or_default();
    // YouTube may write the views as a bare number ("2.9万") here.
    let views = |part: &String| count(part).or_else(|| bare_count(part));
    // In other languages ("1,2 Mio. Aufrufe") the views are the second
    // part with a number, before the age.
    let view_count = parts.iter().skip(1).find_map(views).or_else(|| {
        parts
            .get(1)
            .filter(|_| parts.len() >= 3)
            .filter(|p| p.chars().any(|c| c.is_ascii_digit()))
            .and_then(|p| count_in(p, hl))
    });
    // After the views comes the age, which holds no count of its own.
    let age = parts
        .iter()
        .skip(1)
        .skip_while(|part| views(part).is_none())
        .skip(1)
        .find(|part| views(part).is_none())
        .cloned()
        .or_else(|| {
            parts
                .get(2)
                .filter(|_| {
                    view_count.is_some() && !parts.iter().skip(1).any(|p| views(p).is_some())
                })
                .cloned()
        });
    let mut badges = Vec::new();
    fn badges_in(node: &Value, out: &mut Vec<String>) {
        match node {
            Value::Object(map) => {
                if let Some(badge @ Value::Object(_)) = map.get("thumbnailBadgeViewModel") {
                    out.push(text_of(badge.get("text")));
                }
                for value in map.values() {
                    badges_in(value, out);
                }
            }
            Value::Array(list) => {
                for value in list {
                    badges_in(value, out);
                }
            }
            _ => {}
        }
    }
    if let Some(image) = node.get("contentImage") {
        badges_in(image, &mut badges);
    }
    Some(Video {
        id,
        title,
        channel,
        channel_id: browse_id(metadata.and_then(|m| at(m, &["image"]))),
        duration: badges.iter().find_map(|badge| seconds(badge)),
        view_count,
        live: badges
            .iter()
            .any(|b| b.contains("直播") || b.to_uppercase() == "LIVE")
            || has_style(
                node.get("contentImage"),
                "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE",
            ),
        members_only: members_only(value),
        age,
    })
}

/// What one pass over a `/next` response finds: the related videos and the
/// first (depth first, as [find]) object under each of the renderers read.
#[derive(Default)]
struct Parts<'a> {
    /// The `hl` the response was asked in, which its counts are written for.
    hl: &'a str,
    related: Vec<Video>,
    primary: Option<&'a Map<String, Value>>,
    secondary: Option<&'a Map<String, Value>>,
    like: Option<&'a Map<String, Value>>,
    viewer: Viewer,
}

/// What a signed-in `/next` response says of the viewer; the first of each
/// kind found wins.
#[derive(Default)]
struct Viewer {
    rating: Option<&'static str>,
    like_toggled: Option<bool>,
    dislike_toggled: Option<bool>,
    subscribed: Option<bool>,
    subscribe_params: Option<String>,
    unsubscribe_params: Option<String>,
}

fn rating_of(status: &str) -> Option<&'static str> {
    match status {
        "LIKE" => Some("like"),
        "DISLIKE" => Some("dislike"),
        "INDIFFERENT" => Some("none"),
        _ => None,
    }
}

impl Viewer {
    /// Reads whatever of the viewer's state [map] holds in its own keys.
    fn read(&mut self, map: &Map<String, Value>) {
        let toggled = |node: &Value| {
            at(
                node,
                &[
                    "toggleButtonViewModel",
                    "toggleButtonViewModel",
                    "isToggled",
                ],
            )
            .and_then(Value::as_bool)
        };
        if self.rating.is_none() {
            let status = map
                .get("likeStatusEntity")
                .and_then(|e| e.get("likeStatus"))
                .or_else(|| {
                    map.get("likeButtonRenderer")
                        .and_then(|b| b.get("likeStatus"))
                })
                .and_then(Value::as_str);
            self.rating = status.and_then(rating_of);
        }
        if self.like_toggled.is_none() {
            self.like_toggled = map.get("likeButtonViewModel").and_then(toggled);
        }
        if self.dislike_toggled.is_none() {
            self.dislike_toggled = map.get("dislikeButtonViewModel").and_then(toggled);
        }
        if self.subscribed.is_none() {
            self.subscribed = map
                .get("subscribeButtonRenderer")
                .and_then(|b| b.get("subscribed"))
                .or_else(|| {
                    map.get("subscriptionStateEntity")
                        .and_then(|e| e.get("subscribed"))
                })
                .and_then(Value::as_bool);
        }
        for (slot, key) in [
            (&mut self.subscribe_params, "subscribeEndpoint"),
            (&mut self.unsubscribe_params, "unsubscribeEndpoint"),
        ] {
            if slot.is_none()
                && let Some(Value::String(params)) =
                    at(map.get(key).unwrap_or(&Value::Null), &["params"])
            {
                *slot = Some(params.clone());
            }
        }
    }

    fn rating(&self) -> Option<&'static str> {
        self.rating
            .or(match (self.like_toggled, self.dislike_toggled) {
                (Some(true), _) => Some("like"),
                (_, Some(true)) => Some("dislike"),
                (Some(false), Some(false)) => Some("none"),
                _ => None,
            })
    }

    fn wants_more(&self) -> bool {
        self.rating().is_none()
            || self.subscribed.is_none()
            || (self.subscribed.is_some()
                && (self.subscribe_params.is_none() || self.unsubscribe_params.is_none()))
    }
}

impl<'a> Parts<'a> {
    fn of(data: &'a Value, hl: &'a str) -> Parts<'a> {
        let mut parts = Parts {
            hl,
            ..Parts::default()
        };
        parts.walk(data, true);
        parts
    }

    fn walk(&mut self, node: &'a Value, collect: bool) {
        match node {
            Value::Object(map) => {
                for (slot, key) in [
                    (&mut self.primary, "videoPrimaryInfoRenderer"),
                    (&mut self.secondary, "videoSecondaryInfoRenderer"),
                    (&mut self.like, "likeCountEntity"),
                ] {
                    // The button's own entry only names the count.
                    if slot.is_none()
                        && let Some(Value::Object(found)) = map.get(key)
                        && (key != "likeCountEntity" || found.contains_key(LIKES))
                    {
                        *slot = Some(found);
                    }
                }
                self.viewer.read(map);
                let mut collect = collect;
                if collect {
                    let found = if let Some(Value::Object(c)) = map.get("compactVideoRenderer") {
                        Some(compact(c, self.hl))
                    } else if let Some(l @ Value::Object(_)) = map.get("lockupViewModel") {
                        Some(lockup(l, self.hl))
                    } else {
                        None
                    };
                    if let Some(found) = found {
                        collect = false;
                        if let Some(video) = found
                            && !self.related.iter().any(|v| v.id == video.id)
                        {
                            self.related.push(video);
                        }
                    }
                }
                if collect || self.wants_more() {
                    for value in map.values() {
                        self.walk(value, collect);
                    }
                }
            }
            Value::Array(list) if collect || self.wants_more() => {
                for value in list {
                    self.walk(value, collect);
                }
            }
            _ => {}
        }
    }

    fn wants_more(&self) -> bool {
        self.primary.is_none()
            || self.secondary.is_none()
            || self.like.is_none()
            || self.viewer.wants_more()
    }

    /// The number YouTube gives beside the page, else the one the like
    /// button says to screen readers, which is whole ("576,816 other
    /// people"), else the short one on it ("576K").
    fn likes(&self) -> Option<i64> {
        let told = self.like.and_then(|like| match like.get(LIKES)? {
            Value::Number(n) => n.as_f64().map(|n| n as i64),
            Value::String(s) => s.parse().ok(),
            _ => None,
        });
        told.or_else(|| {
            let button = self
                .primary?
                .get("videoActions")?
                .pointer("/menuRenderer/topLevelButtons")?
                .as_array()?
                .iter()
                .find_map(|button| button.pointer(LIKE_BUTTON))?;
            let text = |key: &str| button.get(key).and_then(Value::as_str);
            let read = |key| text(key).and_then(|said| count_in(said, self.hl));
            read("accessibilityText")
                .or_else(|| read("title"))
                .and_then(|likes| i64::try_from(likes).ok())
        })
    }

    fn facts(&self, now: u64) -> Facts {
        let viewer = Facts {
            rating: self.viewer.rating(),
            subscribed: self.viewer.subscribed,
            subscribe_params: self.viewer.subscribe_params.clone(),
            unsubscribe_params: self.viewer.unsubscribe_params.clone(),
            ..Facts::default()
        };
        let Some(primary) = self.primary else {
            return viewer;
        };
        let counter = primary
            .get("viewCount")
            .and_then(|v| v.get("videoViewCountRenderer"));
        let views = counter
            .and_then(|c| c.get("originalViewCount"))
            .and_then(|v| match v {
                Value::String(s) => s.parse().ok(),
                Value::Number(n) => n.as_u64(),
                _ => None,
            })
            // Only a livestream says it there: any other video says 0.
            .filter(|views| *views > 0)
            .or_else(|| count_in(&text_of(counter.and_then(|c| c.get("viewCount"))), self.hl));
        let published = english_date(&text_of(primary.get("dateText")), now)
            .or_else(|| english_date(&text_of(primary.get("relativeDateText")), now));
        Facts {
            views,
            published,
            ..viewer
        }
    }

    fn date(&self) -> Option<String> {
        let primary = self.primary?;
        ["dateText", "relativeDateText"]
            .iter()
            .map(|key| text_of(primary.get(*key)).trim().to_owned())
            .find(|text| !text.is_empty())
    }

    fn localized(&self) -> Option<Localized> {
        let title = text_of(self.primary.and_then(|p| p.get("title")))
            .trim()
            .to_owned();
        if title.is_empty() {
            return None;
        }
        let description = text_of(self.secondary.and_then(|s| {
            s.get("attributedDescription")
                .filter(|v| !v.is_null())
                .or_else(|| s.get("description"))
        }));
        Some(Localized {
            title,
            description,
            likes: self.likes(),
        })
    }
}

/// What a `/next` response asked in English says of its video under the
/// player: the views and the day it came out, for a card whose listing
/// left them out.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views: Option<u64>,
    /// Seconds since 1970 (UTC), at midnight of the day shown, or as long
    /// ago as a fresh video's "3 hours ago" says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<u64>,
    /// The viewer's own rating: "like", "dislike" or "none"; null when the
    /// answer does not say (signed out).
    pub rating: Option<&'static str>,
    /// Whether the viewer subscribes to the channel; null when unsaid.
    pub subscribed: Option<bool>,
    /// The `params` of the channel's subscribe endpoint, null when absent.
    pub subscribe_params: Option<String>,
    /// The `params` of the channel's unsubscribe endpoint, null when absent.
    pub unsubscribe_params: Option<String>,
}

/// Days from 1970-01-01 to [year]-[month]-[day] (proleptic Gregorian).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The month an English word such as "Nov" or "November" begins to name, 1 to
/// 12.
pub(crate) fn month_named(word: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let lower = word.to_ascii_lowercase();
    let at = MONTHS.iter().position(|m| lower.starts_with(m))?;
    u32::try_from(at + 1).ok()
}

/// "Nov 3, 2026", "Premiered Nov 3, 2026", "Streamed live on Mar 1, 2025"
/// as seconds since 1970; relative ones ("Streamed live 5 hours ago") as
/// that long before [now].
fn english_date(text: &str, now: u64) -> Option<u64> {
    if let Some(ago) = crate::listing::ago(text) {
        return now.checked_sub(ago);
    }
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(3).find_map(|w| {
        let month = month_named(w[0])?;
        let day: u32 = w[1].parse().ok().filter(|d| (1..=31).contains(d))?;
        let year: i64 = w[2].parse().ok().filter(|y| (2005..=2100).contains(y))?;
        u64::try_from(days_from_civil(year, month, day) * 86_400).ok()
    })
}

/// The views and the day of a `/next` response asked in [hl]; see [Facts].
pub fn facts(data: &Value, now: u64, hl: &str) -> Facts {
    Parts::of(data, hl).facts(now)
}

/// The videos in a `/next` response, in YouTube's order: the older
/// `compactVideoRenderer` and the newer `lockupViewModel` shapes.
pub fn related(data: &Value, hl: &str) -> Vec<Video> {
    Parts::of(data, hl).related
}

/// The likes without the viewer's own, in a `likeCountEntity`.
const LIKES: &str = "likeCountIfIndifferentNumber";
/// The like button as it looks before it is pressed.
const LIKE_BUTTON: &str = "/segmentedLikeDislikeButtonViewModel/likeButtonViewModel/likeButtonViewModel/toggleButtonViewModel/toggleButtonViewModel/defaultButtonViewModel/buttonViewModel";

/// A video's title and description in the interface language, and its likes.
#[derive(Serialize, Debug, PartialEq)]
pub struct Localized {
    pub title: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likes: Option<i64>,
}

/// The like count of a `/next` response: the like button's own number.
pub fn likes(data: &Value, hl: &str) -> Option<i64> {
    Parts::of(data, hl).likes()
}

/// The title and description of a `/next` response as YouTube shows them.
pub fn localized(data: &Value) -> Option<Localized> {
    Parts::of(data, "").localized()
}

/// What Lumtub reads from a `/next` response, in one walk of it.
#[derive(Serialize)]
pub struct Next {
    pub related: Vec<Video>,
    pub text: Option<Localized>,
    pub facts: Facts,
    /// The day it came out as the response writes it, in the language it
    /// was asked in ("2009年10月24日"); none when it writes none.
    pub date: Option<String>,
}

/// The related videos, the localized text and the facts of a `/next`
/// response, [now] being seconds since 1970 for "3 hours ago" and [hl]
/// what the response was asked in.
pub fn next(data: &Value, now: u64, hl: &str) -> Next {
    let parts = Parts::of(data, hl);
    let text = parts.localized();
    let facts = parts.facts(now);
    Next {
        date: parts.date(),
        related: parts.related,
        text,
        facts,
    }
}

/// What Lumtub reads from a `/next` response, as JSON `{related, text}`;
/// null when [body] is not JSON.
///
/// # Safety
/// [body] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_youtube_next(body: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(data) = serde_json::from_str::<Value>(unsafe { outside(body, length) }) else {
        return std::ptr::null_mut();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    give_json(&next(&data, now, &crate::counts::language()))
}

/// [code], a YouTube language code such as `zh-Hant` or `en-US`, as one of
/// explore's languages; [Language::Any] for one explore does not offer.
pub(crate) fn language_of_code(code: &str) -> Option<Language> {
    let base = code
        .split(['-', '_', '.'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    Some(match base.as_str() {
        "zh" | "yue" | "cmn" => Language::Zh,
        "ja" => Language::Ja,
        "ko" => Language::Ko,
        "en" => Language::En,
        "es" => Language::Es,
        "fr" => Language::Fr,
        "de" => Language::De,
        "pt" => Language::Pt,
        "ru" => Language::Ru,
        "ar" => Language::Ar,
        "hi" => Language::Hi,
        "th" => Language::Th,
        "vi" => Language::Vi,
        "it" => Language::It,
        "nl" => Language::Nl,
        "tr" => Language::Tr,
        "id" | "in" => Language::Id,
        "ms" => Language::Ms,
        "tl" | "fil" => Language::Tl,
        "pl" => Language::Pl,
        "uk" => Language::Uk,
        "cs" => Language::Cs,
        "ro" => Language::Ro,
        "hu" => Language::Hu,
        "el" => Language::El,
        "sv" => Language::Sv,
        "no" | "nb" | "nn" => Language::No,
        "da" => Language::Da,
        "fi" => Language::Fi,
        "he" | "iw" => Language::He,
        "fa" => Language::Fa,
        "ur" => Language::Ur,
        "bn" => Language::Bn,
        "ta" => Language::Ta,
        "te" => Language::Te,
        "af" => Language::Af,
        "am" => Language::Am,
        "az" => Language::Az,
        "be" => Language::Be,
        "bg" => Language::Bg,
        "eo" => Language::Eo,
        "et" => Language::Et,
        "eu" => Language::Eu,
        "gl" => Language::Gl,
        "gu" => Language::Gu,
        "hy" => Language::Hy,
        "is" => Language::Is,
        "jv" => Language::Jv,
        "ka" => Language::Ka,
        "km" => Language::Km,
        "kn" => Language::Kn,
        "la" => Language::La,
        "lo" => Language::Lo,
        "lt" => Language::Lt,
        "lv" => Language::Lv,
        "mk" => Language::Mk,
        "ml" => Language::Ml,
        "mn" => Language::Mn,
        "mr" => Language::Mr,
        "my" => Language::My,
        "ne" => Language::Ne,
        "pa" => Language::Pa,
        "si" => Language::Si,
        "sk" => Language::Sk,
        "sq" => Language::Sq,
        "su" => Language::Su,
        "sw" => Language::Sw,
        "ti" => Language::Ti,
        "tk" => Language::Tk,
        "uz" => Language::Uz,
        "" => return None,
        _ => Language::Any,
    })
}

/// What a `/player` response tells of the language a video is spoken in.
#[derive(Debug, PartialEq, Eq)]
pub struct Spoken {
    /// None when nothing tells.
    pub language: Option<Language>,
    /// The uploader's own title.
    pub title: String,
    /// What told: "audio", "captions", "text", "guess" (a text read
    /// without being sure: any language of its script may have written it)
    /// or "none".
    pub source: &'static str,
    /// Whether YouTube would play the video to this client; an answer it
    /// would not play, such as one asking to sign in, has no captions.
    pub playable: bool,
    /// For a guess: the languages that may have written the text.
    pub alike: Vec<Language>,
}

/// The language a video is spoken in and its own title, from a `/player`
/// response. Listings show titles machine-translated into the listing's
/// language, so they cannot tell. In order: the original audio track, the
/// automatic captions (which are made in the spoken language), then the
/// uploader's own title and description.
pub fn spoken_language(data: &Value) -> Option<Spoken> {
    let details = at(data, &["videoDetails"])?;
    let title = details
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let playable = at(data, &["playabilityStatus", "status"])
        .and_then(Value::as_str)
        .is_none_or(|status| status == "OK");
    let tracks = at(data, &["streamingData", "adaptiveFormats"]).and_then(Value::as_array);
    if let Some(language) = tracks
        .and_then(|formats| original_audio(formats))
        .and_then(language_of_code)
    {
        return Some(Spoken {
            language: Some(language),
            title,
            source: "audio",
            playable,
            alike: Vec::new(),
        });
    }
    let captions = at(
        data,
        &[
            "captions",
            "playerCaptionsTracklistRenderer",
            "captionTracks",
        ],
    )
    .and_then(Value::as_array);
    // Automatic captions in two languages (seen on videos that also have
    // a dub) do not say which one is spoken.
    let heard: Vec<Language> = captions
        .into_iter()
        .flatten()
        .filter(|track| track.get("kind").and_then(Value::as_str) == Some("asr"))
        .filter_map(|track| track.get("languageCode").and_then(Value::as_str))
        .filter_map(language_of_code)
        .collect();
    let from_captions = heard
        .first()
        .copied()
        .filter(|first| heard.iter().all(|l| l == first));
    let description: String = details
        .get("shortDescription")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect();
    let (by_text, sure) = text_language(&title, &description);
    if let Some(language) = from_captions
        && !captions_mislabelled(language, by_text, sure)
    {
        return Some(Spoken {
            language: Some(language),
            title,
            source: "captions",
            playable,
            alike: Vec::new(),
        });
    }
    let source = match by_text {
        None => "none",
        Some(_) if sure => "text",
        Some(_) => "guess",
    };
    let alike = match by_text {
        Some(guessed) if source == "guess" => alike(&format!("{title}\n{description}"), guessed),
        _ => Vec::new(),
    };
    Some(Spoken {
        language: by_text,
        title,
        source,
        playable,
        alike,
    })
}

/// Whether automatic captions labelled [captions] are a guess YouTube
/// made for a language it has no speech recognition for: it labels them
/// as a neighbour (Urdu, Gujarati and Punjabi news as Hindi, Tamil or
/// Telugu news as English, Lao as Thai, Azerbaijani as Turkish, Estonian
/// as Finnish). Then the video's own text, when it surely reads as one of
/// those languages, decides. Captions in a language YouTube recognises
/// stand against any text: a Japanese talk keeps its English title.
fn captions_mislabelled(captions: Language, text: Option<Language>, sure: bool) -> bool {
    use Language::*;
    const UNHEARD: [Language; 27] = [
        Ur, Gu, Pa, Ta, Te, Ml, Bn, Kn, Mr, Ne, Si, Lo, My, Km, Am, Ti, Hy, Ka, Mn, Az, Et, Sq, Uz,
        Is, Eu, Sw, Tk,
    ];
    text.is_some_and(|text| sure && text != captions && UNHEARD.contains(&text))
}

/// The language a video's [title] and [description] read as, and
/// whether surely; None when neither gives anything to go by.
pub(crate) fn text_language(title: &str, description: &str) -> (Option<Language>, bool) {
    let (by_title, title_sure) = reading(title);
    let (by_description, description_sure) = reading(description);
    match (by_title, by_description) {
        (Language::Any, Language::Any) => (None, false),
        (Language::Any, other) => (Some(other), description_sure),
        // A Latin title over a description in another script, such as an
        // English title for a Chinese video, goes by the description.
        (title_says, description_says)
            if is_latin(title_says)
                && !is_latin(description_says)
                && description_says != Language::Any =>
        {
            (Some(description_says), description_sure)
        }
        // Both Latin: a title sure of itself decides, as descriptions
        // carry English links and sponsor lines ("Jännittää!! |
        // MATKAVLOGI" was read as English with its description). Else the
        // two together give the most text to go by, surely only when the
        // title or a description sure of itself reads the same.
        (title_says, _) if is_latin(title_says) && title_sure => (Some(title_says), true),
        (title_says, description_says) if is_latin(title_says) && is_latin(description_says) => {
            let (both, sure) = reading(&format!("{title}\n{description}"));
            (
                Some(both),
                sure && (both == title_says || (description_sure && description_says == both)),
            )
        }
        (title_says, _) => (Some(title_says), title_sure),
    }
}

/// Words for "original" in the languages track names are shown in.
const ORIGINAL: [&str; 16] = [
    "original",
    "オリジナル",
    "原声",
    "原聲",
    "原始",
    "원본",
    "оригинал",
    "orijinal",
    "oryginał",
    "asli",
    "gốc",
    "ต้นฉบับ",
    "मूल",
    "أصلي",
    "מקורי",
    "πρωτότυπ",
];

/// Whether the track name [name] (`English (United States) original`)
/// says the track is the original sound.
pub(crate) fn says_original(name: &str) -> bool {
    let name = name.to_lowercase();
    !name.contains("descriptive") && ORIGINAL.iter().any(|word| name.contains(word))
}

/// The language code of the original audio track among [formats], when
/// the video has tracks in several languages: the one whose `xtags` say
/// `acont=original`, else the one whose name says so, else the only
/// language there is. Names are in the language asked in, so "original"
/// is looked for in a few; a default track is not taken for the original,
/// as YouTube makes a dub in the viewer's language the default.
fn original_audio(formats: &[Value]) -> Option<&str> {
    let tracks: Vec<(&str, &Value, &Value)> = formats
        .iter()
        .filter_map(|format| {
            let track = format.get("audioTrack")?;
            Some((track.get("id")?.as_str()?.split('.').next()?, track, format))
        })
        .filter(|(code, _, _)| !code.is_empty())
        .collect();
    let tagged = tracks.iter().find(|(_, _, format)| {
        format
            .get("xtags")
            .and_then(Value::as_str)
            .and_then(audio_content)
            .as_deref()
            == Some("original")
    });
    let named = || {
        tracks.iter().find(|(_, track, _)| {
            let name = track
                .get("displayName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();
            says_original(&name)
        })
    };
    if let Some((code, _, _)) = tagged.or_else(named) {
        return Some(code);
    }
    let first = tracks.first()?.0;
    tracks
        .iter()
        .all(|(code, _, _)| *code == first)
        .then_some(first)
}

/// The first part (`en`) of the language tag of the captions that are in
/// the language a `/player` answer's video is spoken in: that of its
/// original sound, else of its automatic captions when they agree, else of
/// the captions its title and description surely read as. None when nothing
/// tells. A video with automatic dubs has automatic captions in each of
/// their languages, so the first one listed (often Arabic) does not tell.
pub fn spoken_caption_code(data: &Value) -> Option<String> {
    let base = |code: &str| {
        let first = code.split(['-', '_', '.']).next().unwrap_or_default();
        (!first.is_empty()).then(|| first.to_ascii_lowercase())
    };
    let tracks = at(data, &["streamingData", "adaptiveFormats"]).and_then(Value::as_array);
    if let Some(code) = tracks.and_then(|formats| original_audio(formats)) {
        return base(code);
    }
    let captions = at(
        data,
        &[
            "captions",
            "playerCaptionsTracklistRenderer",
            "captionTracks",
        ],
    )
    .and_then(Value::as_array)?;
    let heard: Vec<String> = captions
        .iter()
        .filter(|track| track.get("kind").and_then(Value::as_str) == Some("asr"))
        .filter_map(|track| base(track.get("languageCode")?.as_str()?))
        .collect();
    if let Some(first) = heard.first()
        && heard.iter().all(|code| code == first)
    {
        return Some(first.clone());
    }
    let spoken = spoken_language(data).filter(|s| s.source == "text")?;
    let language = spoken.language.filter(|l| *l != Language::Any)?;
    captions
        .iter()
        .filter_map(|track| track.get("languageCode")?.as_str())
        .find(|code| language_of_code(code) == Some(language))
        .and_then(base)
}

/// The `acont` of a format's `xtags`: original, dubbed, dubbed-auto or
/// descriptive. They come as `key=value:key=value` text, or as base64 of
/// a protobuf list of key and value strings.
pub(crate) fn audio_content(xtags: &str) -> Option<String> {
    if let Some(value) = xtags
        .split(':')
        .find_map(|pair| pair.strip_prefix("acont="))
    {
        return Some(value.to_string());
    }
    let bytes = base64_any(xtags)?;
    let at = bytes.windows(5).position(|w| w == b"acont")? + 5;
    let rest = bytes.get(at..)?;
    if rest.first() != Some(&0x12) {
        return None;
    }
    let length = *rest.get(1)? as usize;
    String::from_utf8(rest.get(2..2 + length)?.to_vec()).ok()
}

/// [text] decoded from base64, standard or URL-safe, padded or not.
pub(crate) fn base64_any(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for c in text.trim_end_matches('=').bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// What [spoken_language] finds in a `/player` response, as JSON
/// `{language, title, source, playable, alike}`: `language` is explore's index, 0
/// when nothing tells, and -1 for a language explore does not offer. Null
/// when [body] is not a player response.
///
/// # Safety
/// [body] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_spoken_language(body: *const u8, length: usize) -> *mut c_char {
    #[derive(Serialize)]
    struct Out {
        language: i64,
        title: String,
        source: &'static str,
        playable: bool,
        /// For a guess: the languages that write its script, any of
        /// which may have written the text.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        alike: Vec<u32>,
    }
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(data) = serde_json::from_str::<Value>(unsafe { outside(body, length) }) else {
        return std::ptr::null_mut();
    };
    let Some(spoken) = spoken_language(&data) else {
        return std::ptr::null_mut();
    };
    let language = match spoken.language {
        None => 0,
        Some(Language::Any) => -1,
        Some(other) => other as i64,
    };
    let alike = spoken.alike.iter().map(|l| *l as u32).collect();
    give_json(&Out {
        language,
        title: spoken.title,
        source: spoken.source,
        playable: spoken.playable,
        alike,
    })
}

/// Whether YouTube labels a video as made with AI, from its `/next`
/// answer: a badge under the player in `videoPrimaryInfoRenderer`. The
/// "How this content was made" section alone is not enough, as dubbed
/// videos have it too. None when the answer has no primary info to tell.
pub fn ai_label(data: &Value) -> Option<bool> {
    let contents = at(
        data,
        &[
            "contents",
            "twoColumnWatchNextResults",
            "results",
            "results",
            "contents",
        ],
    )?
    .as_array()?;
    let primary = contents
        .iter()
        .find_map(|c| c.get("videoPrimaryInfoRenderer"))?;
    let badges = primary.get("badges").and_then(Value::as_array);
    Some(badges.is_some_and(|badges| {
        badges
            .iter()
            .filter_map(|b| b.get("metadataBadgeRenderer"))
            .any(|badge| {
                let style = badge
                    .get("style")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let icon = at(badge, &["icon", "iconType"])
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let words = format!(
                    "{} {} {}",
                    text_of(badge.get("label")),
                    text_of(badge.get("tooltip")),
                    at(badge, &["accessibilityData", "label"])
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                )
                .to_lowercase();
                (style.contains("SIMPLE") && icon.contains("INFO"))
                    || words.contains("made with ai")
                    || words.contains("synthetic")
                    || words.starts_with("ai:")
            })
    }))
}

/// `{"ai": true | false | null}` for a `/next` answer; see [`ai_label`].
///
/// # Safety
/// `body` must point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_ai_label(body: *const u8, length: usize) -> *mut c_char {
    #[derive(Serialize)]
    struct Label {
        ai: Option<bool>,
    }
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let ai = serde_json::from_str::<Value>(unsafe { outside(body, length) })
        .ok()
        .and_then(|data| ai_label(&data));
    give_json(&Label { ai })
}

/// The channels of KillSlop's list of AI channels (CC BY-SA 4.0,
/// https://killslop.app): channel ids and lower-case @handles. Entries
/// with a score above zero are left out; they read as disputed.
pub fn ai_channels(data: &Value) -> Vec<String> {
    let Some(channels) = data.get("channels").and_then(Value::as_array) else {
        return Vec::new();
    };
    channels
        .iter()
        .filter(|c| c.get("score").and_then(Value::as_f64).unwrap_or(0.0) <= 0.0)
        .filter_map(|c| c.get("id").and_then(Value::as_str))
        .map(|id| {
            if id.starts_with('@') {
                id.to_lowercase()
            } else {
                id.to_string()
            }
        })
        .filter(|id| id.starts_with("UC") || id.starts_with('@'))
        .collect()
}

/// The channel ids of an AiSList channel id list: one id per line,
/// comments starting with `!`.
pub fn listed_channel_ids(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| {
            line.len() == 24
                && line.starts_with("UC")
                && line
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        .map(str::to_string)
        .collect()
}

/// A JSON array of [`ai_channels`] for KillSlop's JSON list, or of
/// [`listed_channel_ids`] for a plain id list.
///
/// # Safety
/// `body` must point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_ai_channels(body: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let body = unsafe { outside(body, length) };
    let channels = match serde_json::from_str::<Value>(body) {
        Ok(data) => ai_channels(&data),
        Err(_) => listed_channel_ids(body),
    };
    give_json(&channels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tells_the_ai_label() {
        fn next(badges: Value) -> Value {
            json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
                {"videoPrimaryInfoRenderer": {"title": {"runs": [{"text": "A"}]}, "badges": badges}}
            ]}}}}})
        }
        let ai = next(
            json!([{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_SIMPLE", "icon": {"iconType": "INFO"}, "label": "AI"}}]),
        );
        assert_eq!(ai_label(&ai), Some(true));
        let worded = next(
            json!([{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_COLLECTION", "accessibilityData": {"label": "AI: Content was made with AI"}}}]),
        );
        assert_eq!(ai_label(&worded), Some(true));
        let plain = next(
            json!([{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_SIMPLE", "label": "4K"}}]),
        );
        assert_eq!(ai_label(&plain), Some(false));
        let none = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [{"videoPrimaryInfoRenderer": {}}]}}}}});
        assert_eq!(ai_label(&none), Some(false));
        assert_eq!(ai_label(&json!({"responseContext": {}})), None);
    }

    #[test]
    fn reads_the_ai_channel_list() {
        let list = json!({"license": "CC-BY-SA-4.0", "channels": [
            {"id": "UCs8kQREN6lwSKNgGUF9LYsA", "score": 0},
            {"id": "@SeaPop", "score": 0},
            {"id": "@wsj", "score": 1},
            {"id": "nonsense"}
        ]});
        assert_eq!(
            ai_channels(&list),
            vec![
                "UCs8kQREN6lwSKNgGUF9LYsA".to_string(),
                "@seapop".to_string()
            ]
        );
    }

    #[test]
    fn reads_a_channel_id_list() {
        let list = "! AiSList blocklist by YouTube channel ID\n! Channels: 2\nUC---VSS6clgbT9mXRPqzzZA\r\nUC--1M2MGDAWI1EBcEzWbKJQ\n\nnot an id\nUC--1M2MGDAWI1EBcEzWbKJ\n";
        assert_eq!(
            listed_channel_ids(list),
            vec![
                "UC---VSS6clgbT9mXRPqzzZA".to_string(),
                "UC--1M2MGDAWI1EBcEzWbKJQ".to_string()
            ]
        );
    }

    #[test]
    fn automatic_captions_in_two_languages_leave_it_to_the_audio() {
        // As YouTube answered for an Italian video with an English dub.
        let two = |audio: bool| {
            json!({
                "videoDetails": {"title": "Ho seguito la routine perfetta", "shortDescription": ""},
                "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [
                    {"languageCode": "en", "kind": "asr"},
                    {"languageCode": "it", "kind": "asr"}
                ]}},
                "streamingData": {"adaptiveFormats": if audio { json!([
                    {"itag": 140, "audioTrack": {"id": "en-US.10", "displayName": "English (United States)"}, "xtags": "acont=dubbed-auto"},
                    {"itag": 140, "audioTrack": {"id": "it.4", "displayName": "Italiano originale"}, "xtags": "acont=original"}
                ]) } else { json!([]) }}
            })
        };
        let with_audio = spoken_language(&two(true)).unwrap();
        assert_eq!(
            (with_audio.language, with_audio.source),
            (Some(Language::It), "audio")
        );
        let without = spoken_language(&two(false)).unwrap();
        assert_ne!(without.source, "captions");
    }

    #[test]
    fn an_automatic_dub_listed_first_is_not_the_spoken_language() {
        // As YouTube answered visionOS for an Italian news video, 2026-11-20.
        let answer = json!({
            "videoDetails": {"title": "TG La7", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"itag": 140, "audioTrack": {"displayName": "English (US)", "id": "en-US.10", "audioIsDefault": false, "isAutoDubbed": true}, "xtags": "ChQKBWFjb250EgtkdWJiZWQtYXV0bwoNCgRsYW5nEgVlbi1VUw"},
                {"itag": 140, "audioTrack": {"displayName": "Italian original", "id": "it.4", "audioIsDefault": true}, "xtags": "ChEKBWFjb250EghvcmlnaW5hbAoKCgRsYW5nEgJpdA"}
            ]}
        });
        let spoken = spoken_language(&answer).unwrap();
        assert_eq!(
            (spoken.language, spoken.source),
            (Some(Language::It), "audio")
        );
    }

    #[test]
    fn the_original_sound_names_the_captions_among_many_dubs() {
        let asr = |code: &str| json!({"languageCode": code, "kind": "asr"});
        let mut answer = json!({
            "videoDetails": {"title": "Full walkthrough", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "ar.3", "displayName": "Arabic"}, "xtags": "acont=dubbed-auto"},
                {"audioTrack": {"id": "en-US.4", "displayName": "English original"}, "xtags": "acont=original"}
            ]},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [asr("ar"), asr("en")]}}
        });
        assert_eq!(spoken_caption_code(&answer).as_deref(), Some("en"));
        // One automatic caption track needs no sound tracks.
        answer["streamingData"] = json!({});
        answer["captions"]["playerCaptionsTracklistRenderer"]["captionTracks"] = json!([asr("de")]);
        assert_eq!(spoken_caption_code(&answer).as_deref(), Some("de"));
    }

    #[test]
    fn captions_youtube_guessed_give_way_to_the_text() {
        let answer = |title: &str, asr: &str| {
            json!({
                "videoDetails": {"title": title, "shortDescription": ""},
                "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [
                    {"languageCode": asr, "kind": "asr"}
                ]}}
            })
        };
        // Urdu news YouTube labelled Hindi, Tamil news labelled English.
        let urdu = spoken_language(&answer(
            "پاکستان میں آج کی بڑی خبریں اور تازہ ترین صورتحال",
            "hi",
        ))
        .unwrap();
        assert_eq!((urdu.language, urdu.source), (Some(Language::Ur), "text"));
        let tamil = spoken_language(&answer("இன்றைய முக்கிய செய்திகள்", "en")).unwrap();
        assert_eq!((tamil.language, tamil.source), (Some(Language::Ta), "text"));
        let lao = spoken_language(&answer("ຂ່າວມື້ນີ້", "th")).unwrap();
        assert_eq!(lao.language, Some(Language::Lo));
        // Captions in a language YouTube hears stand against the text.
        let japanese =
            spoken_language(&answer("The best ramen in the city of Tokyo", "ja")).unwrap();
        assert_eq!(
            (japanese.language, japanese.source),
            (Some(Language::Ja), "captions")
        );
        let hindi = spoken_language(&answer("आज की बड़ी खबरें", "hi")).unwrap();
        assert_eq!(hindi.source, "captions");
    }

    #[test]
    fn a_short_title_is_only_a_guess() {
        let answer =
            |title: &str| json!({"videoDetails": {"title": title, "shortDescription": ""}});
        let short = spoken_language(&answer("Dagsrevyen 21")).unwrap();
        assert_eq!(short.source, "guess");
        assert!(short.alike.contains(&Language::No));
        assert!(!short.alike.contains(&Language::En) || short.language == Some(Language::En));
        // A Norwegian title with English small words, and its ø and å.
        let norwegian = spoken_language(&answer("Reiser for første gang på over 2 år!!")).unwrap();
        assert_eq!(norwegian.source, "guess");
        assert!(norwegian.alike.contains(&Language::No));
        assert!(!norwegian.alike.contains(&Language::Pt));
        // English words only English writes: an English title is not
        // passed to every Latin language as a guess (Indian tech videos
        // were shown for German, 2026-11-26).
        for title in [
            "₹500/- Smart Watch | Is It Worth.? | Tech Unboxing 🔥",
            "Budget LED Projector | YG-300 LCD LED Projector Unboxing & Review | Tech Unboxing 🔥",
        ] {
            let english = spoken_language(&answer(title)).unwrap();
            assert_eq!(
                (english.language, english.source),
                (Some(Language::En), "guess")
            );
            assert_eq!(english.alike, vec![Language::En], "{title}");
        }
        for (title, language) in [
            ("Tagesschau 20:00 Uhr", Language::De),
            ("Telegiornale ore 20", Language::It),
            ("Ciao amore (Official Video)", Language::It),
        ] {
            let guess = spoken_language(&answer(title)).unwrap();
            assert!(guess.alike.contains(&language), "{title}");
        }
        // A sign of the language guessed that another does not share
        // keeps that other out, in every script.
        for (title, guessed) in [
            ("Kochen mit Thomas", Language::De),
            ("Noticias Telemundo", Language::Es),
            ("أخبار اليوم", Language::Ar),
        ] {
            let guess = spoken_language(&answer(title)).unwrap();
            assert_eq!(guess.alike, vec![guessed], "{title}");
        }
        let russian = spoken_language(&answer("Новости дня")).unwrap();
        assert_eq!(russian.alike, vec![Language::Ru, Language::Bg]);
        // Umlauts are not German's alone.
        let turkish = spoken_language(&answer("Haber bülteni")).unwrap();
        assert_eq!(turkish.source, "guess");
        assert!(turkish.alike.contains(&Language::Tr));
        assert!(!turkish.alike.contains(&Language::It));
        let polish = spoken_language(&answer("Wiadomości z kraju")).unwrap();
        assert!(!polish.alike.contains(&Language::Jv) || polish.source == "text");
        let icelandic = spoken_language(&answer("Fréttir kvöldsins í þættinum")).unwrap();
        assert_eq!(
            (icelandic.language, icelandic.source),
            (Some(Language::Is), "text")
        );
        let english = spoken_language(&answer("How to make the best bread at home")).unwrap();
        assert_eq!(
            (english.language, english.source),
            (Some(Language::En), "text")
        );
        let uzbek = spoken_language(&answer("Ўзбекистон янгиликлари: қишлоқ хўжалиги")).unwrap();
        assert_eq!(uzbek.language, Some(Language::Uz));
        let finnish = json!({"videoDetails": {"title": "Jännittää!! | MATKAVLOGI",
            "shortDescription": "Thanks for watching! Follow me on Instagram and check out the links below for the best deals"}});
        assert_eq!(
            spoken_language(&finnish).unwrap().language,
            Some(Language::Fi)
        );
    }

    #[test]
    fn tells_the_spoken_language() {
        let asr = json!({
            "videoDetails": {"title": "How to cook rice", "shortDescription": ""},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [
                {"languageCode": "en", "kind": "standard"},
                {"languageCode": "ja", "kind": "asr"}
            ]}}
        });
        assert_eq!(
            spoken_language(&asr),
            Some(Spoken {
                language: Some(Language::Ja),
                title: "How to cook rice".into(),
                source: "captions",
                playable: true,
                alike: Vec::new()
            })
        );
        let original = json!({
            "videoDetails": {"title": "Voyage", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "en.3", "displayName": "English"}},
                {"audioTrack": {"id": "fr.4", "displayName": "French original"}}
            ]},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{"languageCode": "en", "kind": "asr"}]}}
        });
        assert_eq!(
            spoken_language(&original).unwrap().language,
            Some(Language::Fr)
        );
        assert_eq!(spoken_language(&original).unwrap().source, "audio");
        // Asked in Japanese, with the Italian dub as the default track.
        let tagged = json!({
            "videoDetails": {"title": "Viaggio", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "it.3", "displayName": "イタリア語", "audioIsDefault": true}, "xtags": "acont=dubbed-auto:lang=it"},
                {"audioTrack": {"id": "en.4", "displayName": "英語"}, "xtags": "acont=original:lang=en"}
            ]}
        });
        assert_eq!(
            spoken_language(&tagged).unwrap().language,
            Some(Language::En)
        );
        let protobuf = |pairs: &[(&str, &str)]| {
            let mut bytes = Vec::new();
            for (key, value) in pairs {
                let entry = [
                    &[0x0a, key.len() as u8][..],
                    key.as_bytes(),
                    &[0x12, value.len() as u8],
                    value.as_bytes(),
                ]
                .concat();
                bytes.extend([0x0a, entry.len() as u8]);
                bytes.extend(entry);
            }
            const ALPHABET: &[u8] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let mut text = String::new();
            for chunk in bytes.chunks(3) {
                let n = chunk
                    .iter()
                    .enumerate()
                    .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
                for i in 0..=chunk.len() {
                    text.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
                }
            }
            text
        };
        assert_eq!(
            audio_content(&protobuf(&[("acont", "original"), ("lang", "en")])).as_deref(),
            Some("original")
        );
        assert_eq!(
            audio_content(&protobuf(&[("lang", "it"), ("acont", "dubbed-auto")])).as_deref(),
            Some("dubbed-auto")
        );
        let named = json!({
            "videoDetails": {"title": "Viaggio", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "it.3", "displayName": "意大利语", "audioIsDefault": true}},
                {"audioTrack": {"id": "en.4", "displayName": "英语（原声）"}}
            ]}
        });
        assert_eq!(
            spoken_language(&named).unwrap().language,
            Some(Language::En)
        );
        // A dub made the default, and nothing says which is the original:
        // the captions tell.
        let untold = json!({
            "videoDetails": {"title": "Viaggio", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "it.3", "displayName": "Italiano", "audioIsDefault": true}},
                {"audioTrack": {"id": "en.4", "displayName": "Inglese"}}
            ]},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{"languageCode": "en", "kind": "asr"}]}}
        });
        assert_eq!(
            (
                spoken_language(&untold).unwrap().language,
                spoken_language(&untold).unwrap().source
            ),
            (Some(Language::En), "captions")
        );
        let chinese = json!({"videoDetails": {"title": "My trip to Chengdu", "shortDescription": "这次去成都吃了很多好吃的"}});
        assert_eq!(
            spoken_language(&chinese).unwrap().language,
            Some(Language::Zh)
        );
        let own = json!({"videoDetails": {"title": "成都旅行", "shortDescription": ""}});
        let own = spoken_language(&own).unwrap();
        assert_eq!(
            (own.language, own.title.as_str(), own.source),
            (Some(Language::Zh), "成都旅行", "text")
        );
        let italian = json!({"videoDetails": {"title": "Ciao", "shortDescription": ""}, "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{"languageCode": "it", "kind": "asr"}]}}});
        assert_eq!(
            spoken_language(&italian).unwrap().language,
            Some(Language::It)
        );
        let zulu = json!({"videoDetails": {"title": "Sawubona", "shortDescription": ""}, "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{"languageCode": "zu", "kind": "asr"}]}}});
        assert_eq!(
            spoken_language(&zulu).unwrap().language,
            Some(Language::Any)
        );
        assert_eq!(spoken_language(&json!({"playabilityStatus": {}})), None);
        let signed_out = json!({
            "playabilityStatus": {"status": "LOGIN_REQUIRED"},
            "videoDetails": {"title": "Giardinaggio", "shortDescription": "Oggi vi mostro come coltivare i pomodori sul balcone di casa, passo dopo passo."}
        });
        let signed_out = spoken_language(&signed_out).unwrap();
        assert_eq!(
            (signed_out.language, signed_out.source, signed_out.playable),
            (Some(Language::It), "text", false)
        );
    }

    #[test]
    fn reads_text_shapes() {
        assert_eq!(text_of(Some(&json!({"simpleText": "a"}))), "a");
        assert_eq!(
            text_of(Some(&json!({"runs": [{"text": "a"}, {"text": "b"}, {}]}))),
            "ab"
        );
        assert_eq!(
            text_of(Some(
                &json!({"accessibility": {"accessibilityData": {"label": "c"}}})
            )),
            "c"
        );
        assert_eq!(text_of(Some(&json!([{"simpleText": "a"}, "b"]))), "a b");
        assert_eq!(text_of(None), "");
    }

    #[test]
    fn reads_durations_and_counts() {
        assert_eq!(seconds("4:05"), Some(245));
        assert_eq!(seconds(" 1:02:03 "), Some(3723));
        assert_eq!(seconds("4:5"), None);
        assert_eq!(seconds("123:45"), None);
        assert_eq!(seconds("直播"), None);
        assert_eq!(seconds("999999999:00:00"), None);
        assert_eq!(count("1,234 次观看"), Some(1234));
        assert_eq!(count("12万次观看"), Some(120_000));
        assert_eq!(count("3.4亿次"), Some(340_000_000));
        assert_eq!(count("12萬次觀看"), Some(120_000));
        assert_eq!(count("1.2M views"), Some(1_200_000));
        assert_eq!(count("7k Views"), Some(7000));
        assert_eq!(count("3 years ago"), None);
        assert_eq!(bare_count("2.9万"), Some(29_000));
        assert_eq!(bare_count("25亿"), Some(2_500_000_000));
        assert_eq!(bare_count("1.2K"), Some(1200));
        assert_eq!(bare_count("4737"), Some(4737));
        assert_eq!(bare_count("1天前"), None);
        assert_eq!(bare_count("16年前"), None);
        assert_eq!(bare_count("a-ha"), None);
        assert_eq!(bare_count("2026"), Some(2026));
    }

    #[test]
    fn reads_views_written_as_a_bare_number() {
        // As YouTube sent them on 2026-11-11 (hl zh-CN).
        let v = lockup(&json!({
            "contentId": "-9INVa5i1KQ", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "metadata": {"lockupMetadataViewModel": {"title": {"content": "T"}, "metadata": {"contentMetadataViewModel": {"metadataRows": [
                {"metadataParts": [{"text": {"content": "新聞大白話"}}]},
                {"metadataParts": [{"text": {"content": "2.9万"}}, {"text": {"content": "1天前"}}]},
                {}
            ]}}}}
        }), "")
        .unwrap();
        assert_eq!(v.channel, "新聞大白話");
        assert_eq!(v.view_count, Some(29_000));
        assert_eq!(v.age.as_deref(), Some("1天前"));
    }

    #[test]
    fn reads_both_related_shapes_in_order() {
        let data = json!({"contents": [
            {"compactVideoRenderer": {
                "videoId": "aaaaaaaaaaa", "title": {"simpleText": "Old"},
                "longBylineText": {"runs": [{"text": "Chan", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCabc"}}}]},
                "lengthText": {"simpleText": "10:00"}, "viewCountText": {"simpleText": "1,000 views"},
                "publishedTimeText": {"simpleText": "2 weeks ago"}
            }},
            {"lockupViewModel": {
                "contentId": "bbbbbbbbbbb", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                "contentImage": {"thumbnailViewModel": {"overlays": [{"thumbnailBadgeViewModel": {"text": "1:02:03"}}]}},
                "metadata": {"lockupMetadataViewModel": {
                    "title": {"content": "New"},
                    "image": {"decoratedAvatarViewModel": {"rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCdef"}}}}}}},
                    "metadata": {"contentMetadataViewModel": {"metadataRows": [
                        {"metadataParts": [{"text": {"content": "Other"}}]},
                        {"metadataParts": [{"text": {"content": "12万次观看"}}, {"text": {"content": "3天前"}}]}
                    ]}}
                }}
            }},
            {"lockupViewModel": {"contentId": "ccccccccccc", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST"}},
            {"compactVideoRenderer": {"videoId": "aaaaaaaaaaa", "title": {"simpleText": "Again"}}},
            {"compactVideoRenderer": {"videoId": "short", "title": {"simpleText": "Bad id"}}},
            {"compactVideoRenderer": {"videoId": "ddddddddddd", "title": {"simpleText": "Live"}, "viewCountText": {"runs": [{"text": "123"}, {"text": " watching"}]}}}
        ]});
        let videos = related(&data, "");
        assert_eq!(
            videos.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["aaaaaaaaaaa", "bbbbbbbbbbb", "ddddddddddd"]
        );
        assert_eq!(
            videos[0],
            Video {
                id: "aaaaaaaaaaa".into(),
                title: "Old".into(),
                channel: "Chan".into(),
                channel_id: Some("UCabc".into()),
                duration: Some(600),
                view_count: Some(1000),
                live: false,
                members_only: false,
                age: Some("2 weeks ago".into())
            }
        );
        assert_eq!(
            videos[1],
            Video {
                id: "bbbbbbbbbbb".into(),
                title: "New".into(),
                channel: "Other".into(),
                channel_id: Some("UCdef".into()),
                duration: Some(3723),
                view_count: Some(120_000),
                live: false,
                members_only: false,
                age: Some("3天前".into())
            }
        );
        assert!(videos[2].live);
        assert_eq!(videos[2].age, None);
        assert!(videos.iter().all(|v| !v.members_only));
    }

    #[test]
    fn marks_members_only_videos_by_badge_style() {
        let data = json!({"contents": [
            {"compactVideoRenderer": {
                "videoId": "aaaaaaaaaaa", "title": {"simpleText": "BADGE_STYLE_TYPE_MEMBERS_ONLY in a title"},
                "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_MEMBERS_ONLY", "label": "会员专享"}}]
            }},
            {"lockupViewModel": {
                "contentId": "bbbbbbbbbbb", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                "metadata": {"lockupMetadataViewModel": {"title": {"content": "New"}, "metadata": {"contentMetadataViewModel": {"metadataRows": [
                    {"badges": [{"badgeViewModel": {"badgeText": "Members only", "badgeStyle": "BADGE_MEMBERS_ONLY"}}]}
                ]}}}}
            }},
            {"compactVideoRenderer": {"videoId": "ccccccccccc", "title": {"simpleText": "BADGE_STYLE_TYPE_MEMBERS_ONLY"}}}
        ]});
        let videos = related(&data, "");
        assert_eq!(
            videos.iter().map(|v| v.members_only).collect::<Vec<_>>(),
            [true, true, false]
        );
    }

    #[test]
    fn takes_the_first_renderers_depth_first() {
        let data = json!({
            "a": [{"x": {"videoPrimaryInfoRenderer": {"title": {"simpleText": "first"}}}}, {"videoPrimaryInfoRenderer": {"title": {"simpleText": "second"}}}],
            "compactVideoRenderer": {"videoId": "v", "likeCountEntity": {"likeCountIfIndifferentNumber": 7}},
            "b": {"likeCountEntity": {"likeCountIfIndifferentNumber": 9}}
        });
        let parts = Parts::of(&data, "");
        assert_eq!(parts.localized().map(|l| l.title), Some("first".to_owned()));
        assert_eq!(parts.likes(), Some(7));
    }

    #[test]
    fn reads_the_localized_text_and_likes() {
        let data = json!({"contents": {
            "videoPrimaryInfoRenderer": {"title": {"runs": [{"text": " 标题 "}]}},
            "videoSecondaryInfoRenderer": {"attributedDescription": {"content": "说明"}},
        }, "frameworkUpdates": {"likeCountEntity": {"likeCountIfIndifferentNumber": "42"}}});
        assert_eq!(
            localized(&data),
            Some(Localized {
                title: "标题".into(),
                description: "说明".into(),
                likes: Some(42)
            })
        );
        assert_eq!(localized(&json!({})), None);
    }

    #[test]
    fn a_page_without_the_like_count_beside_it_is_read_from_its_button() {
        let page = |title: &str, said: &str| {
            json!({"videoPrimaryInfoRenderer": {
                "title": {"simpleText": "A"},
                "viewCount": {"videoViewCountRenderer": {"viewCount": {"simpleText": "25,961,364次观看"}, "originalViewCount": "0"}},
                "videoActions": {"menuRenderer": {"topLevelButtons": [{"segmentedLikeDislikeButtonViewModel": {
                    "likeCountEntity": {"key": "unset_like_count_entity_key"},
                    "likeButtonViewModel": {"likeButtonViewModel": {"toggleButtonViewModel": {"toggleButtonViewModel": {
                        "defaultButtonViewModel": {"buttonViewModel": {"title": title, "accessibilityText": said}}
                    }}}}
                }}]}}
            }})
        };
        assert_eq!(
            likes(&page("57万", "与另外 576,816 人一起顶此视频"), ""),
            Some(576_816)
        );
        assert_eq!(
            likes(&page("576K", "like this video along with others"), ""),
            Some(576_000)
        );
        assert_eq!(
            likes(
                &page("57 Tsd.", "Mit 576.816 anderen Personen positiv bewerten"),
                ""
            ),
            Some(576_816)
        );
        // The likes are hidden.
        assert_eq!(likes(&page("Like", "Like"), ""), None);
        assert_eq!(facts(&page("", ""), 0, "").views, Some(25_961_364));
    }

    #[test]
    fn reads_the_views_and_the_day_under_the_player() {
        let data = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [{"videoPrimaryInfoRenderer": {
            "title": {"runs": [{"text": "A"}]},
            "viewCount": {"videoViewCountRenderer": {"viewCount": {"simpleText": "109,123 views"}, "originalViewCount": "109123"}},
            "dateText": {"simpleText": "Premiered Nov 3, 2026"},
            "relativeDateText": {"simpleText": "2 weeks ago"}
        }}]}}}}});
        let f = facts(&data, 1_800_000_000, "");
        assert_eq!(f.views, Some(109_123));
        assert_eq!(f.published, Some(1_793_664_000));
        let fresh = json!({"videoPrimaryInfoRenderer": {
            "viewCount": {"videoViewCountRenderer": {"viewCount": {"simpleText": "1,234 views"}}},
            "dateText": {"simpleText": "Streamed live 5 hours ago"}
        }});
        let f = facts(&fresh, 1_800_000_000, "");
        assert_eq!(f.views, Some(1234));
        assert_eq!(f.published, Some(1_800_000_000 - 5 * 3600));
        assert_eq!(english_date("Mar 1, 2025", 0), Some(1_740_787_200));
        assert_eq!(english_date("yesterday", 0), None);
    }

    #[test]
    fn reads_related_views_in_other_languages() {
        let data = json!({"lockupViewModel": {
            "contentId": "abcdefghijk", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "metadata": {"lockupMetadataViewModel": {
                "title": {"content": "T"},
                "metadata": {"contentMetadataViewModel": {"metadataRows": [
                    {"metadataParts": [{"text": {"content": "Kanal"}}]},
                    {"metadataParts": [{"text": {"content": "1,2 Mio. Aufrufe"}}, {"text": {"content": "vor 3 Tagen"}}]}
                ]}}
            }}
        }});
        let video = lockup(&data["lockupViewModel"], "").unwrap();
        assert_eq!(video.view_count, Some(1_200_000));
        assert_eq!(video.age.as_deref(), Some("vor 3 Tagen"));
    }

    #[test]
    fn counts_are_read_in_the_language_of_the_call() {
        let data = json!({"results": [{"compactVideoRenderer": {
            "videoId": "aaaaaaaaaaa",
            "viewCountText": {"simpleText": "35 B görüntüleme"}
        }}]});
        assert_eq!(next(&data, 0, "tr").related[0].view_count, Some(35_000));
        assert_eq!(
            next(&data, 0, "en").related[0].view_count,
            Some(35_000_000_000)
        );
    }

    #[test]
    fn knows_a_live_by_its_badge_style_in_any_language() {
        let compact_live = json!({"videoId": "abcdefghijk", "title": {"simpleText": "T"},
            "viewCountText": {"simpleText": "1.234 Zuschauer"},
            "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_LIVE_NOW", "label": "Live jetzt"}}]});
        let video = compact(compact_live.as_object().unwrap(), "").unwrap();
        assert!(video.live);
        assert_eq!(video.view_count, Some(1234));
        let lockup_live = json!({"contentId": "abcdefghijk", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "contentImage": {"thumbnailViewModel": {"overlays": [{"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [
                {"thumbnailBadgeViewModel": {"text": "EN DIRECT", "badgeStyle": "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE"}}]}}]}}});
        assert!(lockup(&lockup_live, "").unwrap().live);
    }

    #[test]
    fn reads_the_viewers_rating_and_subscription() {
        let entity = json!({"frameworkUpdates": {"entityBatchUpdate": {"mutations": [
            {"payload": {"likeStatusEntity": {"key": "k", "likeStatus": "DISLIKE"}}},
            {"payload": {"subscriptionStateEntity": {"key": "s", "subscribed": true}}}
        ]}}});
        let f = facts(&entity, 0, "");
        assert_eq!(f.rating, Some("dislike"));
        assert_eq!(f.subscribed, Some(true));
        assert_eq!(f.subscribe_params, None);

        let old = json!({"a": [
            {"likeButtonRenderer": {"likeStatus": "LIKE"}},
            {"subscribeButtonRenderer": {"subscribed": false,
                "onSubscribeEndpoints": [{"subscribeEndpoint": {"params": "sub"}}],
                "onUnsubscribeEndpoints": [{"signalServiceEndpoint": {"actions": [{"x": {"unsubscribeEndpoint": {"params": "unsub"}}}]}}]}}
        ]});
        let f = facts(&old, 0, "");
        assert_eq!(f.rating, Some("like"));
        assert_eq!(f.subscribed, Some(false));
        assert_eq!(f.subscribe_params.as_deref(), Some("sub"));
        assert_eq!(f.unsubscribe_params.as_deref(), Some("unsub"));

        let toggles = json!({"likeButtonViewModel": {"toggleButtonViewModel": {"toggleButtonViewModel": {"isToggled": false}}},
            "dislikeButtonViewModel": {"toggleButtonViewModel": {"toggleButtonViewModel": {"isToggled": true}}}});
        assert_eq!(facts(&toggles, 0, "").rating, Some("dislike"));
        let off = json!({"likeStatusEntity": {"likeStatus": "INDIFFERENT"}});
        assert_eq!(facts(&off, 0, "").rating, Some("none"));
    }

    #[test]
    fn leaves_the_viewer_null_when_signed_out() {
        let data =
            json!({"contents": {"videoPrimaryInfoRenderer": {"title": {"simpleText": "T"}}}});
        let f = facts(&data, 0, "");
        assert_eq!(f.rating, None);
        assert_eq!(f.subscribed, None);
        assert_eq!(f.unsubscribe_params, None);
        assert_eq!(serde_json::to_value(&f).unwrap()["rating"], Value::Null);
    }
}
