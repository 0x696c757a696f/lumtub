//! Search results and channel tabs straight from YouTube's web API, read
//! into the same flat entries `yt-dlp --flat-playlist --dump-json` prints,
//! so Lumtub need not start yt-dlp to list them. The renderers and paths
//! follow yt-dlp's extractor/youtube/_tab.py; responses are asked for in
//! English, as yt-dlp asks, so counts and durations read the same way.

use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::os::raw::c_char;

use crate::innertube::{at, days_from_civil, members_only, month_named, seconds};
use lumtub_ffi::{give_json, outside};

/// `simpleText`, or the joined `runs` of [node].
fn get_text(node: Option<&Value>) -> Option<String> {
    let node = node?;
    if let Some(Value::String(simple)) = node.get("simpleText") {
        return Some(simple.clone()).filter(|s| !s.is_empty());
    }
    let runs = node.get("runs")?.as_array()?;
    let text: String = runs
        .iter()
        .filter_map(|r| r.get("text")?.as_str())
        .collect();
    (!text.is_empty()).then_some(text)
}

/// The first of [keys] of [node] that has text.
fn text_of(node: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| get_text(node.get(*key)))
}

/// How long ago YouTube's English time text says, in seconds: "3 days
/// ago", "Streamed 2 weeks ago", "1.2M views • 15 years ago", and the
/// short form beside a video's related ones, "5mo ago", "2y ago".
pub fn ago(text: &str) -> Option<u64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let at = words.iter().position(|w| w.eq_ignore_ascii_case("ago"))?;
    let last = words.get(at.checked_sub(1)?)?;
    let digits = last.bytes().take_while(u8::is_ascii_digit).count();
    let (number, unit) = if digits == 0 {
        (*words.get(at.checked_sub(2)?)?, *last)
    } else {
        last.split_at(digits)
    };
    let n: u64 = number.parse().ok()?;
    let unit = unit.to_ascii_lowercase();
    let unit = unit.trim_end_matches('.');
    let seconds = unit == "s";
    let unit = match unit.trim_end_matches('s') {
        _ if seconds => 1,
        "second" | "sec" => 1,
        "minute" | "min" | "m" => 60,
        "hour" | "hr" | "h" => 3_600,
        "day" | "d" => 86_400,
        "week" | "wk" | "w" => 7 * 86_400,
        "month" | "mo" => 30 * 86_400,
        "year" | "yr" | "y" => 365 * 86_400,
        _ => return None,
    };
    n.checked_mul(unit)
}

/// How many days before [today] (days since 1970) the English day [label] of
/// a watch history's section is: "Today", "Yesterday", a weekday of the last
/// week, or a date such as "Nov 12, 2025" or, for the last such day, "Nov 12".
pub fn days_ago(label: &str, today: i64) -> Option<u32> {
    const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    let text = label.trim().to_ascii_lowercase();
    if text == "today" {
        return Some(0);
    }
    if text == "yesterday" {
        return Some(1);
    }
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '.'))
        .filter(|w| !w.is_empty())
        .collect();
    if let [word] = words[..] {
        let day = WEEKDAYS
            .iter()
            .position(|d| word.starts_with(d) && (word == *d || word.ends_with("day")))?;
        // 1970-01-01 was a Thursday.
        let back = (today + 3 - i64::try_from(day).ok()?).rem_euclid(7);
        return u32::try_from(if back == 0 { 7 } else { back }).ok();
    }
    let (month, day, year) = match words[..] {
        [month, day] => (month, day, None),
        [month, day, year] => (month, day, Some(year.parse::<i64>().ok()?)),
        _ => return None,
    };
    let month = month_named(month)?;
    let day: u32 = day.parse().ok().filter(|d| (1..=31).contains(d))?;
    let on = |year| days_from_civil(year, month, day);
    let that = match year {
        Some(year) => on(year),
        None => {
            // The year today is in, or the one beside it at its ends.
            let near = 1970 + today * 400 / 146_097;
            [near + 1, near, near - 1]
                .into_iter()
                .map(on)
                .find(|d| *d <= today)?
        }
    };
    u32::try_from(today - that).ok()
}

/// Counts such as `1,234 views`, `1.2M subscribers` or `No views`.
pub fn count(text: &str) -> Option<u64> {
    let text = text.trim();
    if text
        .as_bytes()
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"no "))
    {
        return Some(0);
    }
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let rest = &text[start..];
    // A search asked in French, Russian or Swedish groups thousands with
    // a (narrow, no-break) space: "1 234 567 vues".
    let mut end = 0;
    for (at, c) in rest.char_indices() {
        if c.is_ascii_digit() || c == '.' || c == ',' || c == '\'' {
            end = at + c.len_utf8();
            continue;
        }
        let next = &rest.as_bytes()[at + c.len_utf8()..];
        let grouped = matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}')
            && next.len() >= 3
            && next[..3].iter().all(u8::is_ascii_digit)
            && !next.get(3).is_some_and(u8::is_ascii_digit);
        if !grouped {
            break;
        }
    }
    let number = &rest[..end];
    let after = rest[end..].trim_start();
    // What the TV app writes in East Asian languages: "10.9万次观看",
    // "3.4億 回視聴", "1.2만회".
    let east = match after.chars().next() {
        Some('万' | '萬' | '만') => Some(1e4),
        Some('亿' | '億' | '억') => Some(1e8),
        Some('千' | '천') => Some(1e3),
        _ => None,
    };
    if let Some(factor) = east {
        let value: f64 = number.replace(',', "").parse().ok()?;
        return Some((value * factor).round() as u64);
    }
    let unit = after
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or("");
    let factor = match unit {
        "K" | "k" => 1e3,
        "M" | "m" | "KK" | "kk" => 1e6,
        "B" | "b" => 1e9,
        _ => {
            // A plain number: its digits, as yt-dlp's str_to_int reads it.
            let digits: String = number.chars().filter(char::is_ascii_digit).collect();
            return digits.parse().ok();
        }
    };
    let value: f64 = number.replace(',', "").parse().ok()?;
    Some((value * factor).round() as u64)
}

fn is_channel_id(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The `@handle` at the start of a channel address.
fn handle_from_url(url: &str) -> Option<String> {
    let path = url
        .strip_prefix("https://www.youtube.com")
        .or_else(|| url.strip_prefix("http://www.youtube.com"))
        .or_else(|| url.strip_prefix("https://youtube.com"))
        .unwrap_or(url);
    let handle = path.strip_prefix('/')?;
    let end = handle.find(['/', '?', '#']).unwrap_or(handle.len());
    let handle = &handle[..end];
    (handle.starts_with('@') && handle.len() > 1).then(|| handle.to_owned())
}

fn thumbnails(node: Option<&Value>, key: &str) -> Value {
    let list = node
        .and_then(|n| n.get(key))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    Value::Array(
        list.iter()
            .filter_map(|t| t.get("url")?.as_str())
            .map(|url| json!({"url": url}))
            .collect(),
    )
}

fn browse_ids(runs: Option<&Value>) -> impl Iterator<Item = &Value> {
    runs.and_then(|r| r.get("runs"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|run| run.get("navigationEndpoint"))
}

/// An entry with the null fields left out.
fn entry(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

fn opt<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

/// yt-dlp's `_extract_video`, for `videoRenderer` and its relatives.
fn video(renderer: &Value) -> Option<Value> {
    let id = renderer.get("videoId")?.as_str()?;
    let title = text_of(renderer, &["title", "headline"]);
    let description = text_of(renderer, &["descriptionSnippet"]).or_else(|| {
        renderer
            .get("detailedMetadataSnippets")?
            .as_array()?
            .iter()
            .find_map(|s| get_text(s.get("snippetText")))
    });
    let overlays = renderer
        .get("thumbnailOverlays")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let time_status = overlays
        .iter()
        .find_map(|o| o.get("thumbnailOverlayTimeStatusRenderer"));
    let duration = renderer
        .get("lengthSeconds")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| v.as_u64().map(|n| n as u32))
        })
        .or_else(|| text_of(renderer, &["lengthText"]).and_then(|t| seconds(&t)))
        .or_else(|| get_text(time_status.and_then(|t| t.get("text"))).and_then(|t| seconds(&t)));
    let channel_id = browse_ids(renderer.get("shortBylineText"))
        .find_map(|e| at(e, &["browseEndpoint", "browseId"])?.as_str())
        .filter(|id| is_channel_id(id));
    let overlay_style = overlays
        .iter()
        .find_map(|o| at(o, &["thumbnailOverlayTimeStatusRenderer", "style"])?.as_str());
    let badges: Vec<&str> = renderer
        .get("badges")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| at(b, &["metadataBadgeRenderer", "style"])?.as_str())
        .collect();
    let navigation = at(
        renderer,
        &[
            "navigationEndpoint",
            "commandMetadata",
            "webCommandMetadata",
            "url",
        ],
    )
    .and_then(Value::as_str)
    .unwrap_or("");
    let url = if overlay_style == Some("SHORTS") || navigation.contains("/shorts/") {
        format!("https://www.youtube.com/shorts/{id}")
    } else {
        format!("https://www.youtube.com/watch?v={id}")
    };
    let time_text = text_of(renderer, &["publishedTimeText", "videoInfo"]).unwrap_or_default();
    let scheduled = at(renderer, &["upcomingEventData", "startTime"]).and_then(|v| {
        v.as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .or_else(|| v.as_i64())
    });
    let live_status = if scheduled.is_some() {
        Some("is_upcoming")
    } else if time_text.to_lowercase().contains("streamed") {
        Some("was_live")
    } else if overlay_style == Some("LIVE") || badges.contains(&"BADGE_STYLE_TYPE_LIVE_NOW") {
        Some("is_live")
    } else {
        None
    };
    let views_text = text_of(
        renderer,
        &["viewCountText", "shortViewCountText", "videoInfo"],
    )
    .unwrap_or_default();
    let views = count(&views_text);
    let live = matches!(live_status, Some("is_live" | "is_upcoming"));
    // About when it was published, as yt-dlp's approximate_date gives it.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let published = if live {
        None
    } else {
        ago(&time_text).and_then(|seconds| now.checked_sub(seconds))
    };
    // How long ago in the words of another language than English, which
    // are not read: kept as written (not yt-dlp's).
    let age = text_of(renderer, &["publishedTimeText"])
        .map(|text| text.trim().to_owned())
        .filter(|text| !live && published.is_none() && !text.is_empty());
    let channel = text_of(renderer, &["ownerText", "shortBylineText"]);
    let handle = browse_ids(renderer.get("shortBylineText")).find_map(|e| {
        at(e, &["commandMetadata", "webCommandMetadata", "url"])
            .or_else(|| at(e, &["browseEndpoint", "canonicalBaseUrl"]))?
            .as_str()
            .and_then(handle_from_url)
    });
    // A video made by several channels names them all ("A and 3 more")
    // with a link to the list of them; the first is the uploader.
    let collaborator = if channel_id.is_none() {
        browse_ids(renderer.get("shortBylineText"))
            .chain(browse_ids(renderer.get("ownerText")))
            .find_map(|e| e.get("showDialogCommand"))
            .and_then(first_collaborator)
    } else {
        None
    };
    let (channel_id, channel, handle) = match collaborator {
        Some(c) => (Some(c.id), Some(c.name), c.handle),
        None => (channel_id.map(str::to_owned), channel, handle),
    };
    Some(entry(vec![
        ("_type", "url".into()),
        ("ie_key", "Youtube".into()),
        ("id", id.into()),
        ("url", url.into()),
        ("title", opt(title)),
        ("description", opt(description)),
        ("duration", opt(duration)),
        ("channel_id", opt(channel_id)),
        ("channel", opt(channel.clone())),
        ("uploader", opt(channel)),
        ("uploader_id", opt(handle)),
        ("release_timestamp", opt(scheduled)),
        ("timestamp", opt(published)),
        ("age", opt(age)),
        (
            if live {
                "concurrent_view_count"
            } else {
                "view_count"
            },
            opt(views),
        ),
        ("live_status", opt(live_status)),
        (
            "availability",
            opt(members_only(renderer).then_some("subscriber_only")),
        ),
        // The entry's own id in a playlist, which moving it on YouTube needs.
        (
            "playlist_set_id",
            opt(renderer.get("setVideoId").and_then(Value::as_str)),
        ),
    ]))
}

/// yt-dlp's `_extract_channel_renderer`.
fn channel(renderer: &Value) -> Option<Value> {
    let id = renderer
        .get("channelId")?
        .as_str()
        .filter(|id| is_channel_id(id))?;
    let title = text_of(renderer, &["title"]);
    let handle = at(
        renderer,
        &[
            "navigationEndpoint",
            "commandMetadata",
            "webCommandMetadata",
            "url",
        ],
    )
    .or_else(|| {
        at(
            renderer,
            &["navigationEndpoint", "browseEndpoint", "canonicalBaseUrl"],
        )
    })
    .and_then(Value::as_str)
    .and_then(handle_from_url)
    // Search results carry the handle in subscriberCountText.
    .or_else(|| {
        text_of(renderer, &["subscriberCountText"])
            .filter(|t| t.starts_with('@') && !t.contains(char::is_whitespace))
    });
    let followers = text_of(renderer, &["subscriberCountText"])
        .and_then(|t| count(&t))
        .or_else(|| text_of(renderer, &["videoCountText"]).and_then(|t| count(&t)));
    let url = format!("https://www.youtube.com/channel/{id}");
    Some(entry(vec![
        ("_type", "url".into()),
        ("ie_key", "YoutubeTab".into()),
        ("url", url.clone().into()),
        ("id", id.into()),
        ("channel", opt(title.clone())),
        ("uploader", opt(title.clone())),
        ("channel_id", id.into()),
        ("channel_url", url.into()),
        ("title", opt(title)),
        ("uploader_id", opt(handle)),
        ("channel_follower_count", opt(followers)),
        (
            "thumbnails",
            thumbnails(renderer.get("thumbnail"), "thumbnails"),
        ),
        (
            "description",
            opt(text_of(renderer, &["descriptionSnippet"])),
        ),
    ]))
}

fn playlist(
    id: &str,
    title: Option<String>,
    channel: Option<String>,
    count: Option<u64>,
    thumbnails: Value,
) -> Value {
    entry(vec![
        ("_type", "url".into()),
        ("ie_key", "YoutubeTab".into()),
        ("id", id.into()),
        (
            "url",
            format!("https://www.youtube.com/playlist?list={id}").into(),
        ),
        ("title", opt(title)),
        ("channel", opt(channel.clone())),
        ("uploader", opt(channel)),
        ("playlist_count", opt(count)),
        ("thumbnails", thumbnails),
    ])
}

/// The browse endpoint that the text [text] opens when it opens a channel.
fn channel_link(text: &Value) -> Option<&Value> {
    let command = at(text, &["commandRuns"])?
        .as_array()?
        .first()
        .and_then(|r| at(r, &["onTap", "innertubeCommand", "browseEndpoint"]))?;
    command
        .get("browseId")
        .and_then(Value::as_str)
        .is_some_and(is_channel_id)
        .then_some(command)
}

/// A channel that a video made by several channels credits.
pub struct Collaborator {
    pub name: String,
    pub id: String,
    pub handle: Option<String>,
    /// Its picture's address, as YouTube gave it.
    pub avatar: Option<String>,
    /// Its followers as its row says them ("2.88万位订阅者").
    pub followers: Option<String>,
}

/// The first channel in the list that [dialog] opens: the uploader.
fn first_collaborator(dialog: &Value) -> Option<Collaborator> {
    collaborators(dialog).next()
}

/// The channels in the list that [dialog], the `showDialogCommand` of a
/// video made by several channels, opens, the uploader first. A channel's
/// address is on its row or, in older answers, on its name; its handle may
/// be only in the row's subtitle ("@handle • 2.88万位订阅者").
pub fn collaborators(dialog: &Value) -> impl Iterator<Item = Collaborator> {
    at(
        dialog,
        &[
            "panelLoadingStrategy",
            "inlineContent",
            "dialogViewModel",
            "customContent",
            "listViewModel",
            "listItems",
        ],
    )
    .and_then(Value::as_array)
    .into_iter()
    .flatten()
    .filter_map(|item| item.get("listItemViewModel"))
    .filter_map(|row| {
        let title = row.get("title")?;
        let name = title.get("content")?.as_str()?.trim();
        let command = channel_link(title).or_else(|| {
            at(
                row,
                &[
                    "rendererContext",
                    "commandContext",
                    "onTap",
                    "innertubeCommand",
                    "browseEndpoint",
                ],
            )
        })?;
        let id = command
            .get("browseId")?
            .as_str()
            .filter(|id| is_channel_id(id))?;
        let handle = command
            .get("canonicalBaseUrl")
            .and_then(Value::as_str)
            .and_then(handle_from_url)
            .or_else(|| {
                let subtitle = at(row, &["subtitle", "content"])?.as_str()?;
                let word = subtitle
                    .split_whitespace()
                    .next()?
                    .trim_matches(|c: char| !(c.is_alphanumeric() || "@._-".contains(c)));
                handle_from_url(&format!("/{word}"))
            });
        let avatar = at(
            row,
            &["leadingAccessory", "avatarViewModel", "image", "sources"],
        )
        .and_then(Value::as_array)
        .and_then(|sources| sources.last()?.get("url")?.as_str())
        .map(str::to_owned);
        // After the handle, which may hold digits of its own.
        let followers = at(row, &["subtitle", "content"])
            .and_then(Value::as_str)
            .and_then(|subtitle| subtitle.rsplit_once('•'))
            .map(|(_, said)| {
                said.trim_matches(|c: char| {
                    c.is_whitespace() || ('\u{2066}'..='\u{2069}').contains(&c)
                })
                .to_owned()
            })
            .filter(|said| !said.is_empty());
        (!name.is_empty()).then(|| Collaborator {
            name: name.to_owned(),
            id: id.to_owned(),
            handle,
            avatar,
            followers,
        })
    })
}

/// yt-dlp's `_extract_lockup_view_model`: videos, playlists and podcasts.
fn lockup(model: &Value) -> Option<Value> {
    let id = model.get("contentId")?.as_str()?;
    let kind = model
        .get("contentType")
        .and_then(Value::as_str)
        .unwrap_or("");
    let metadata = at(model, &["metadata", "lockupMetadataViewModel"]);
    let content = metadata.and_then(|m| at(m, &["metadata", "contentMetadataViewModel"]));
    let rows = content
        .and_then(|c| c.get("metadataRows"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let title = metadata
        .and_then(|m| at(m, &["title", "content"]))
        .and_then(Value::as_str)
        .map(str::to_owned);
    // The part of a row that links to a channel names it.
    let linked = rows
        .iter()
        .filter_map(|r| r.get("metadataParts")?.as_array())
        .flatten()
        // A channel's own playlists link "Playlist" or "View full podcast"
        // to the list itself, which is no channel; or, since 2026-12, write
        // "Playlist" linked to the channel, which is no channel's name.
        .filter(|p| {
            !matches!(
                at(p, &["text", "content"]).and_then(Value::as_str),
                Some("Playlist" | "Podcast")
            )
        })
        .filter_map(|p| p.get("text"))
        .find(|text| channel_link(text).is_some());
    // A video made by several channels names them all in one part that
    // opens a list of them instead of a channel; the first in that list is
    // the uploader, as in yt-dlp.
    let collaborator = if linked.is_none() {
        metadata
            .and_then(|m| {
                at(
                    m,
                    &[
                        "image",
                        "avatarStackViewModel",
                        "rendererContext",
                        "commandContext",
                        "onTap",
                        "innertubeCommand",
                        "showDialogCommand",
                    ],
                )
            })
            .and_then(first_collaborator)
    } else {
        None
    };
    let command = linked.and_then(channel_link);
    let channel = linked
        .and_then(|t| t.get("content")?.as_str())
        .map(str::to_owned)
        .or_else(|| collaborator.as_ref().map(|c| c.name.clone()));
    let channel_id = command
        .and_then(|c| c.get("browseId")?.as_str())
        .filter(|id| is_channel_id(id))
        .map(str::to_owned)
        .or_else(|| collaborator.as_ref().map(|c| c.id.clone()));
    let handle = command
        .and_then(|c| c.get("canonicalBaseUrl")?.as_str())
        .and_then(handle_from_url)
        .or_else(|| collaborator.and_then(|c| c.handle));
    match kind {
        "LOCKUP_CONTENT_TYPE_VIDEO" => {}
        // An album, single or EP is a playlist of its songs (OLAK5uy…).
        "LOCKUP_CONTENT_TYPE_PLAYLIST"
        | "LOCKUP_CONTENT_TYPE_PODCAST"
        | "LOCKUP_CONTENT_TYPE_ALBUM" => {
            let image = at(
                model,
                &[
                    "contentImage",
                    "collectionThumbnailViewModel",
                    "primaryThumbnail",
                    "thumbnailViewModel",
                    "image",
                ],
            );
            // Its length is the picture's badge ("6 videos", "5 episodes").
            let count = at(
                model,
                &[
                    "contentImage",
                    "collectionThumbnailViewModel",
                    "primaryThumbnail",
                    "thumbnailViewModel",
                    "overlays",
                ],
            )
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|o| {
                at(o, &["thumbnailOverlayBadgeViewModel", "thumbnailBadges"])?
                    .as_array()?
                    .first()?
                    .pointer("/thumbnailBadgeViewModel/text")?
                    .as_str()
            })
            .find_map(count);
            return Some(playlist(
                id,
                title,
                channel,
                count,
                thumbnails(image, "sources"),
            ));
        }
        _ => return None,
    }
    let mut badges = Vec::new();
    for overlay in at(model, &["contentImage", "thumbnailViewModel", "overlays"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for list in [
            at(overlay, &["thumbnailBottomOverlayViewModel", "badges"]),
            at(
                overlay,
                &["thumbnailOverlayBadgeViewModel", "thumbnailBadges"],
            ),
        ] {
            badges.extend(
                list.and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|b| b.get("thumbnailBadgeViewModel")),
            );
        }
    }
    let duration_text = badges
        .iter()
        .find_map(|b| b.get("text")?.as_str())
        .map(str::to_lowercase);
    let styles: Vec<&str> = badges
        .iter()
        .filter_map(|b| b.get("badgeStyle")?.as_str())
        .collect();
    let views_and_time: Vec<&Value> = rows
        .iter()
        .filter_map(|r| r.get("metadataParts")?.as_array())
        .find(|parts| {
            parts
                .last()
                .is_some_and(|p| p.get("accessibilityLabel").is_some())
        })
        .map(|parts| parts.iter().collect())
        .unwrap_or_default();
    let relative = views_and_time
        .last()
        .and_then(|p| at(p, &["text", "content"])?.as_str())
        .map(str::to_lowercase);
    let views = if views_and_time.len() == 2 {
        views_and_time[0]
            .get("text")
            .and_then(|t| t.get("content")?.as_str())
            .and_then(count)
    } else {
        None
    };
    let live_status = if duration_text.as_deref() == Some("upcoming") {
        Some("is_upcoming")
    } else if styles.contains(&"THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE") {
        Some("is_live")
    } else if relative.as_deref().is_some_and(|r| r.contains("streamed")) {
        Some("was_live")
    } else {
        None
    };
    // About when it was published, as for a videoRenderer.
    let published = if matches!(live_status, Some("is_live" | "is_upcoming")) {
        None
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        relative
            .as_deref()
            .and_then(ago)
            .and_then(|seconds| now.checked_sub(seconds))
    };
    Some(entry(vec![
        ("_type", "url".into()),
        ("ie_key", "Youtube".into()),
        ("id", id.into()),
        (
            "url",
            format!("https://www.youtube.com/watch?v={id}").into(),
        ),
        ("timestamp", opt(published)),
        ("title", opt(title)),
        ("duration", opt(duration_text.as_deref().and_then(seconds))),
        ("view_count", opt(views)),
        ("live_status", opt(live_status)),
        ("channel", opt(channel.clone())),
        ("uploader", opt(channel)),
        ("channel_id", opt(channel_id)),
        ("uploader_id", opt(handle)),
        (
            "availability",
            opt(members_only(model).then_some("subscriber_only")),
        ),
    ]))
}

/// yt-dlp's `_rich_entries`: a channel tab's grid item.
fn rich(item: &Value) -> Option<Value> {
    let content = item.get("content")?;
    if let Some(model @ Value::Object(_)) = content.get("lockupViewModel") {
        return lockup(model);
    }
    let renderer = [
        "videoRenderer",
        "reelItemRenderer",
        "playlistRenderer",
        "shortsLockupViewModel",
    ]
    .iter()
    .find_map(|k| content.get(*k).filter(|v| v.is_object()))?;
    if renderer.get("videoId").and_then(Value::as_str).is_some() {
        return video(renderer);
    }
    if renderer.get("playlistId").is_some() {
        // A channel's releases (albums and singles) and podcasts.
        return playlist_of(renderer);
    }
    renderer.get("entityId")?;
    let id = at(
        renderer,
        &["onTap", "innertubeCommand", "reelWatchEndpoint", "videoId"],
    )?
    .as_str()?;
    let title = at(renderer, &["overlayMetadata", "primaryText", "content"])
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            let label = renderer.get("accessibilityText")?.as_str()?;
            let cut = label
                .rfind(" views - play Short")
                .or_else(|| label.rfind(" view - play Short"))?;
            let comma = label[..cut].rfind(", ")?;
            Some(label[..comma].to_owned())
        });
    let views = at(renderer, &["overlayMetadata", "secondaryText", "content"])
        .and_then(Value::as_str)
        .and_then(count);
    Some(entry(vec![
        ("_type", "url".into()),
        ("ie_key", "Youtube".into()),
        ("id", id.into()),
        ("url", format!("https://www.youtube.com/shorts/{id}").into()),
        ("title", opt(title)),
        ("view_count", opt(views)),
    ]))
}

/// A flat item that names one video, channel or playlist.
fn basic(item: &Value) -> Option<Value> {
    let item = item.as_object()?;
    if let Some(model @ Value::Object(_)) = item.get("lockupViewModel") {
        return lockup(model);
    }
    let renderer = item
        .iter()
        .find(|(key, value)| {
            value.is_object()
                && ([
                    "playlistRenderer",
                    "videoRenderer",
                    "channelRenderer",
                    "showRenderer",
                    "reelItemRenderer",
                ]
                .contains(&key.as_str())
                    || key.starts_with("grid") && key.ends_with("Renderer"))
        })
        .map(|(_, v)| v)?;
    if renderer.get("playlistId").is_some() {
        return playlist_of(renderer);
    }
    if renderer.get("videoId").is_some() {
        return video(renderer);
    }
    if renderer.get("channelId").is_some() {
        return channel(renderer);
    }
    None
}

/// A `playlistRenderer` or `gridPlaylistRenderer`.
fn playlist_of(renderer: &Value) -> Option<Value> {
    let id = renderer.get("playlistId")?.as_str()?;
    let count = text_of(
        renderer,
        &["videoCount", "videoCountText", "videoCountShortText"],
    )
    .and_then(|t| count(&t))
    .or_else(|| {
        renderer
            .get("videoCount")
            .and_then(|v| v.as_str()?.parse().ok())
    });
    let channel = text_of(
        renderer,
        &["shortBylineText", "longBylineText", "ownerText"],
    );
    let thumbs = renderer
        .get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|t| t.first())
        .map_or(Value::Array(Vec::new()), |t| {
            thumbnails(Some(t), "thumbnails")
        });
    Some(playlist(
        id,
        text_of(renderer, &["title"]),
        channel,
        count,
        thumbs,
    ))
}

/// The continuation token of a `continuationItemRenderer`, or of the
/// `continuationItemViewModel` playlists end with since November 2026.
fn continuation(item: &Value) -> Option<String> {
    if let Some(model) = item.get("continuationItemViewModel") {
        return at(
            model,
            &[
                "continuationCommand",
                "innertubeCommand",
                "continuationCommand",
                "token",
            ],
        )
        .or_else(|| at(model, &["continuationCommand", "token"]))?
        .as_str()
        .map(str::to_owned);
    }
    let renderer = item.get("continuationItemRenderer")?;
    let endpoint = renderer
        .get("continuationEndpoint")
        .or_else(|| at(renderer, &["button", "buttonRenderer", "command"]))?;
    let mut commands: Vec<&Value> = at(endpoint, &["commandExecutorCommand", "commands"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    commands.push(endpoint);
    commands
        .iter()
        .find_map(|c| at(c, &["continuationCommand", "token"])?.as_str())
        .map(str::to_owned)
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Page {
    pub entries: Vec<Value>,
    pub continuation: Option<String>,
    /// Browse requests (`browseId`, `params`) for the whole of each row a
    /// channel tab shows only the start of.
    pub shelves: Vec<Value>,
    /// The tabs a channel's `/browse` answer offers, as Lumtub names them
    /// (`videos`, `shorts`, `live`, `releases`, `playlists`, `podcasts`,
    /// `posts`); tabs Lumtub has no page for are left out. None when the
    /// answer names no tab Lumtub knows, so nothing can be told from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<ChannelTab>>,
    /// The tab the answer shows, named as in [Page::tabs], or `other` for
    /// one Lumtub has no page for (such as Home). A channel without the
    /// tab asked for answers with another one selected.
    #[serde(rename = "selectedTab", skip_serializing_if = "Option::is_none")]
    pub selected_tab: Option<ChannelTab>,
    /// The orders the shown tab offers, by their English names ("Popular",
    /// "Last video added"): each a `continuation` token or a `browseId`
    /// and `params` to ask for instead.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sorts: BTreeMap<String, Value>,
}

/// A channel tab, named as Lumtub's pages are.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChannelTab {
    Videos,
    Shorts,
    Live,
    /// A music channel's albums, singles and EPs.
    Releases,
    Playlists,
    Podcasts,
    Posts,
    /// A tab Lumtub has no page for, such as Home.
    Other,
}

impl ChannelTab {
    /// The tab whose URL ends in [path], or whose English title is [path].
    fn named(path: &str) -> Self {
        match path.to_lowercase().as_str() {
            "videos" => Self::Videos,
            "shorts" => Self::Shorts,
            "streams" | "live" => Self::Live,
            "releases" => Self::Releases,
            "playlists" => Self::Playlists,
            "podcasts" => Self::Podcasts,
            "posts" | "community" => Self::Posts,
            _ => Self::Other,
        }
    }
}

/// Which tab channel tab [renderer] is, from the last part of its URL
/// (`/@name/streams`), else from its English title.
fn tab_kind(renderer: &Value) -> ChannelTab {
    let url = renderer
        .get("endpoint")
        .and_then(|e| {
            at(e, &["commandMetadata", "webCommandMetadata", "url"])
                .or_else(|| at(e, &["browseEndpoint", "canonicalBaseUrl"]))
        })
        .and_then(Value::as_str)
        .unwrap_or_default();
    let path = url.split(['?', '#']).next().unwrap_or_default();
    if let Some(last) = path.rsplit('/').next().filter(|l| !l.is_empty()) {
        return ChannelTab::named(last);
    }
    let title = renderer.get("title");
    let title = get_text(title).or_else(|| title.and_then(Value::as_str).map(str::to_owned));
    ChannelTab::named(&title.unwrap_or_default())
}

fn json_shelf(endpoint: &Value) -> Option<Value> {
    let id = endpoint.get("browseId")?.as_str()?;
    let params = endpoint.get("params")?.as_str()?;
    Some(serde_json::json!({"browseId": id, "params": params}))
}

fn contents(list: &[Value], page: &mut Page) {
    for content in list {
        if let Some(token) = continuation(content) {
            page.continuation = Some(token);
        } else if let Some(item) = content.get("richItemRenderer") {
            page.entries.extend(rich(item));
        } else if let Some(renderer) = content.get("playlistVideoRenderer") {
            page.entries.extend(video(renderer));
        } else if let Some(section) = content.get("itemSectionRenderer").or_else(|| {
            content
                .get("richSectionRenderer")
                .and_then(|s| s.get("content"))
        }) {
            // The watch history's sections are its days ("Today").
            let day = section.get("header").and_then(|h| {
                text_of(h.get("itemSectionHeaderRenderer")?, &["title", "text"]).or_else(|| {
                    at(h, &["sectionHeaderViewModel", "headline", "content"])
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
            });
            let before = page.entries.len();
            for item in section
                .get("contents")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|v| v.is_object())
            {
                if let Some(grid) = item
                    .get("gridRenderer")
                    .or_else(|| item.get("reelShelfRenderer"))
                {
                    contents(
                        grid.get("items")
                            .and_then(Value::as_array)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        page,
                    );
                } else if let Some(shelf) = item.get("shelfRenderer") {
                    let inner = [
                        "verticalListRenderer",
                        "expandedShelfContentsRenderer",
                        "gridRenderer",
                        "horizontalListRenderer",
                    ]
                    .iter()
                    .find_map(|k| at(shelf, &["content", k, "items"]));
                    page.entries.extend(
                        inner
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(basic),
                    );
                    // A row shows only its first items; its title links to
                    // the whole list.
                    if let Some(endpoint) = at(shelf, &["endpoint", "browseEndpoint"]).filter(|e| {
                        e.get("params")
                            .and_then(Value::as_str)
                            .is_some_and(|p| !p.is_empty())
                    }) {
                        page.shelves.extend(json_shelf(endpoint));
                    }
                } else if let Some(grid) = item
                    .get("richGridRenderer")
                    .or_else(|| item.get("playlistVideoListRenderer"))
                {
                    contents(
                        grid.get("contents")
                            .and_then(Value::as_array)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        page,
                    );
                } else if let Some(entry) = basic(item) {
                    page.entries.push(entry);
                } else if let Some(token) = continuation(item) {
                    page.continuation = Some(token);
                }
            }
            if let Some(day) = day {
                for entry in &mut page.entries[before..] {
                    if let Some(entry) = entry.as_object_mut() {
                        entry
                            .entry("shelf")
                            .or_insert_with(|| Value::String(day.clone()));
                    }
                }
            }
        } else if let Some(grid) = content.get("richGridRenderer") {
            contents(
                grid.get("contents")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                page,
            );
        } else if let Some(entry) = basic(content) {
            // Grid items, and the grid's continuation pages.
            page.entries.push(entry);
        }
    }
}

/// Every item under [node] that [basic] reads, or a playlist's
/// `playlistVideoRenderer`, and the last continuation token, at any depth.
fn anywhere(node: &Value, page: &mut Page, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    match node {
        Value::Object(map) => {
            if let Some(token) = continuation(node) {
                page.continuation = Some(token);
            } else if let Some(renderer) = map.get("playlistVideoRenderer") {
                page.entries.extend(video(renderer));
            } else if let Some(entry) = basic(node) {
                page.entries.push(entry);
            } else {
                for value in map.values() {
                    anywhere(value, page, depth + 1);
                }
            }
        }
        Value::Array(list) => {
            for value in list {
                anywhere(value, page, depth + 1);
            }
        }
        _ => {}
    }
}

/// The entries and next token of a `/search` or `/browse` response, first
/// page or continuation.
pub fn page(response: &Value) -> Page {
    let mut page = Page::default();
    let mut lists: Vec<&Value> = Vec::new();
    let mut shown: Option<&Value> = None;
    lists.extend(at(
        response,
        &[
            "contents",
            "twoColumnSearchResultsRenderer",
            "primaryContents",
            "sectionListRenderer",
            "contents",
        ],
    ));
    for tab in at(
        response,
        &["contents", "twoColumnBrowseResultsRenderer", "tabs"],
    )
    .and_then(Value::as_array)
    .into_iter()
    .flatten()
    {
        // The search box is an `expandableTabRenderer`, not a tab.
        let Some(renderer) = tab.get("tabRenderer") else {
            continue;
        };
        let kind = tab_kind(renderer);
        let selected = renderer.get("selected") == Some(&Value::Bool(true));
        let known = page.tabs.get_or_insert_with(Vec::new);
        if kind != ChannelTab::Other && !known.contains(&kind) {
            known.push(kind);
        }
        if !selected {
            continue;
        }
        page.selected_tab = Some(kind);
        shown = renderer.get("content");
        lists.extend(at(renderer, &["content", "richGridRenderer", "contents"]));
        lists.extend(at(
            renderer,
            &["content", "sectionListRenderer", "contents"],
        ));
    }
    if let Some(content) = shown {
        sort_options(content, &mut page.sorts, 0);
        // An artist's own music channel (the one "- Topic" channels lead
        // to) has only Home, whose "Albums & Singles" row and the panel it
        // opens hold every release: they are its Releases tab.
        let has_releases = page
            .tabs
            .as_ref()
            .is_some_and(|t| t.contains(&ChannelTab::Releases));
        if page.selected_tab == Some(ChannelTab::Other) && !has_releases {
            let mut found = Vec::new();
            albums(content, &mut found, 0);
            if !found.is_empty() {
                page.tabs
                    .get_or_insert_with(Vec::new)
                    .push(ChannelTab::Releases);
                page.selected_tab = Some(ChannelTab::Releases);
                page.entries = found;
                dedupe(&mut page.entries);
                return page;
            }
        }
    }
    if page.tabs.as_ref().is_some_and(Vec::is_empty) {
        page.tabs = None;
    }
    for key in ["onResponseReceivedCommands", "onResponseReceivedActions"] {
        for command in response
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            lists.extend(at(
                command,
                &["appendContinuationItemsAction", "continuationItems"],
            ));
            lists.extend(at(
                command,
                &["reloadContinuationItemsCommand", "continuationItems"],
            ));
        }
    }
    for list in lists.iter().filter_map(|l| l.as_array()) {
        contents(list, &mut page);
    }
    // A page laid out in a way [contents] does not know yet: its items are
    // still the same kinds, wherever they sit.
    if page.entries.is_empty() {
        let roots = [
            "contents",
            "onResponseReceivedCommands",
            "onResponseReceivedActions",
        ];
        for root in roots.iter().filter_map(|key| response.get(*key)) {
            anywhere(root, &mut page, 0);
        }
    }
    dedupe(&mut page.entries);
    page
}

/// Leaves the first entry of each id. O(n).
fn dedupe(entries: &mut Vec<Value>) {
    let mut seen = std::collections::HashSet::new();
    entries.retain(|e| {
        e.get("id")
            .and_then(Value::as_str)
            .is_none_or(|id| seen.insert(id.to_owned()))
    });
}

/// Every album, single and EP under [node], in order; the same one may
/// come twice (a row and the panel it opens). Linear in the size of
/// [node], at most [MAX_DEPTH] deep.
fn albums(node: &Value, out: &mut Vec<Value>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    match node {
        Value::Object(map) => {
            if let Some(model) = map.get("lockupViewModel") {
                if model.get("contentType").and_then(Value::as_str)
                    == Some("LOCKUP_CONTENT_TYPE_ALBUM")
                {
                    out.extend(lockup(model));
                }
                return;
            }
            for value in map.values() {
                albums(value, out, depth + 1);
            }
        }
        Value::Array(list) => {
            for value in list {
                albums(value, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// How deep the walks over a whole tab go; YouTube's answers nest about
/// 30 levels.
const MAX_DEPTH: usize = 64;

/// The orders a tab offers, into [out] by English name, first one kept:
/// the sort chips of a videos, Shorts or live tab (`chipCloudChipRenderer`,
/// and `chipViewModel`, which on a channel with members-only videos is a
/// drop-down whose list holds Latest, Popular and Oldest) and the "Sort
/// by" menu of a playlists tab. Linear in the size of [node].
fn sort_options(node: &Value, out: &mut BTreeMap<String, Value>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut add = |name: Option<&str>, how: Option<Value>| {
        if let (Some(name), Some(how)) = (name.filter(|n| !n.is_empty()), how) {
            out.entry(name.to_owned()).or_insert(how);
        }
    };
    match node {
        Value::Object(map) => {
            if let Some(chip) = map.get("chipCloudChipRenderer") {
                add(
                    get_text(chip.get("text")).as_deref(),
                    first_token(chip, 0).map(|t| json!({"continuation": t})),
                );
                return;
            }
            if let Some(chip) = map.get("chipViewModel") {
                let items = at(
                    chip,
                    &[
                        "tapCommand",
                        "innertubeCommand",
                        "showSheetCommand",
                        "panelLoadingStrategy",
                        "inlineContent",
                        "sheetViewModel",
                        "content",
                        "listViewModel",
                        "listItems",
                    ],
                )
                .and_then(Value::as_array);
                match items {
                    Some(items) => {
                        for item in items {
                            add(
                                at(item, &["listItemViewModel", "title", "content"])
                                    .and_then(Value::as_str),
                                first_token(item, 0).map(|t| json!({"continuation": t})),
                            );
                        }
                    }
                    None => add(
                        chip.get("text").and_then(Value::as_str),
                        first_token(chip, 0).map(|t| json!({"continuation": t})),
                    ),
                }
                return;
            }
            if let Some(menu) = map.get("sortFilterSubMenuRenderer") {
                for item in menu
                    .get("subMenuItems")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let how = at(item, &["navigationEndpoint", "browseEndpoint"])
                        .and_then(json_shelf)
                        .or_else(|| first_token(item, 0).map(|t| json!({"continuation": t})));
                    add(item.get("title").and_then(Value::as_str), how);
                }
                return;
            }
            for value in map.values() {
                sort_options(value, out, depth + 1);
            }
        }
        Value::Array(list) => {
            for value in list {
                sort_options(value, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The first `continuationCommand` token under [node].
fn first_token(node: &Value, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    match node {
        Value::Object(map) => {
            if let Some(token) = at(node, &["continuationCommand", "token"]).and_then(Value::as_str)
            {
                return Some(token.to_owned());
            }
            map.values().find_map(|v| first_token(v, depth + 1))
        }
        Value::Array(list) => list.iter().find_map(|v| first_token(v, depth + 1)),
        _ => None,
    }
}

/// [page] of a `/search` or `/browse` response [body] as JSON; null when it
/// is not JSON.
///
/// # Safety
/// [body] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_youtube_listing(body: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(data) = serde_json::from_str::<Value>(unsafe { outside(body, length) }) else {
        return std::ptr::null_mut();
    };
    give_json(&page(&data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_in_another_language_s_words_is_kept_as_written() {
        let renderer = |age: &str| {
            json!({
                "videoId": "aaaaaaaaaaa",
                "title": {"runs": [{"text": "A video"}]},
                "publishedTimeText": {"simpleText": age}
            })
        };
        let chinese = video(&renderer("2年前")).unwrap();
        assert_eq!(chinese["age"], "2年前");
        assert!(chinese.get("timestamp").is_none());
        let english = video(&renderer("2 years ago")).unwrap();
        assert!(english.get("age").is_none());
        assert!(english["timestamp"].is_number());
    }

    #[test]
    fn reads_how_long_ago() {
        assert_eq!(ago("3 days ago"), Some(3 * 86_400));
        assert_eq!(ago("Streamed 2 weeks ago"), Some(14 * 86_400));
        assert_eq!(ago("1.7B views • 15 years ago"), Some(15 * 365 * 86_400));
        assert_eq!(ago("1 hour ago"), Some(3_600));
        assert_eq!(ago("Premiered Jan 3, 2020"), None);
        assert_eq!(ago("ago"), None);
        // The short form of a video's related ones.
        assert_eq!(ago("5mo ago"), Some(5 * 30 * 86_400));
        assert_eq!(ago("2y ago"), Some(2 * 365 * 86_400));
        assert_eq!(ago("Streamed 3h ago"), Some(3 * 3_600));
        assert_eq!(ago("6d ago"), Some(6 * 86_400));
        assert_eq!(ago("2w ago"), Some(14 * 86_400));
        assert_eq!(ago("10min ago"), Some(600));
        assert_eq!(ago("30s ago"), Some(30));
        assert_eq!(ago("3 hr. ago"), Some(3 * 3_600));
        assert_eq!(ago("5x ago"), None);
        assert_eq!(ago("mo ago"), None);
        assert_eq!(ago("5 ago"), None);
    }

    #[test]
    fn reads_counts_as_yt_dlp_does() {
        assert_eq!(count("1,234,567 views"), Some(1_234_567));
        assert_eq!(count("1.2M views"), Some(1_200_000));
        assert_eq!(count("12K subscribers"), Some(12_000));
        assert_eq!(count("3.4B views"), Some(3_400_000_000));
        assert_eq!(count("No views"), Some(0));
        assert_eq!(count("1 234 567 vues"), Some(1_234_567));
        assert_eq!(count("1\u{a0}234\u{a0}567 просмотров"), Some(1_234_567));
        assert_eq!(count("1.234.567 visualizzazioni"), Some(1_234_567));
        assert_eq!(count("1'234 Aufrufe"), Some(1_234));
        assert_eq!(count("12 videos 3 views"), Some(12));
        assert_eq!(count("1.5K watching"), Some(1500));
        assert_eq!(count("@handle"), None);
        assert_eq!(count("10.9万次观看"), Some(109_000));
        assert_eq!(count("5.1万次观看"), Some(51_000));
        assert_eq!(count("12萬次觀看"), Some(120_000));
        assert_eq!(count("3.4億 回視聴"), Some(340_000_000));
        assert_eq!(count("1.2만회"), Some(12_000));
        assert_eq!(count("1,234次观看"), Some(1234));
    }

    fn search_response() -> Value {
        json!({
            "contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {"sectionListRenderer": {"contents": [
                {"itemSectionRenderer": {"contents": [
                    {"channelRenderer": {
                        "channelId": "UCxxxxxxxxxxxxxxxxxxxxxx", "title": {"simpleText": "Chan"},
                        "subscriberCountText": {"simpleText": "@chan"}, "videoCountText": {"simpleText": "1.2M subscribers"},
                        "navigationEndpoint": {"browseEndpoint": {"canonicalBaseUrl": "/@chan"}},
                        "thumbnail": {"thumbnails": [{"url": "//yt3.ggpht.com/s"}, {"url": "//yt3.ggpht.com/l"}]},
                        "descriptionSnippet": {"runs": [{"text": "About"}]}
                    }},
                    {"videoRenderer": {
                        "videoId": "abcdefghijk", "title": {"runs": [{"text": "A video"}]},
                        "ownerText": {"runs": [{"text": "Chan"}]},
                        "shortBylineText": {"runs": [{"text": "Chan", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCxxxxxxxxxxxxxxxxxxxxxx", "canonicalBaseUrl": "/@chan"}}}]},
                        "lengthText": {"simpleText": "12:34"}, "viewCountText": {"simpleText": "1,234 views"},
                        "publishedTimeText": {"simpleText": "3 days ago"},
                        "detailedMetadataSnippets": [{"snippetText": {"runs": [{"text": "Snippet"}]}}]
                    }},
                    {"videoRenderer": {
                        "videoId": "livevideo01", "title": {"runs": [{"text": "Live"}]},
                        "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_LIVE_NOW"}}],
                        "viewCountText": {"runs": [{"text": "1.5K"}, {"text": " watching"}]}
                    }},
                    {"videoRenderer": {
                        "videoId": "shortvideo1", "title": {"runs": [{"text": "Short"}]},
                        "navigationEndpoint": {"commandMetadata": {"webCommandMetadata": {"url": "/shorts/shortvideo1"}}},
                        "thumbnailOverlays": [{"thumbnailOverlayTimeStatusRenderer": {"style": "SHORTS", "text": {"simpleText": "0:45"}}}]
                    }},
                    {"lockupViewModel": {
                        "contentId": "PLxxxxxxxxxxxx", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {"image": {"sources": [{"url": "https://i.ytimg.com/p.jpg"}]}}}}},
                        "metadata": {"lockupMetadataViewModel": {"title": {"content": "A playlist"}}}
                    }},
                    {"shelfRenderer": {"content": {"verticalListRenderer": {"items": [
                        {"videoRenderer": {"videoId": "shelfvideo1", "title": {"simpleText": "From a shelf"}}},
                        {"videoRenderer": {"videoId": "abcdefghijk", "title": {"simpleText": "Again"}}}
                    ]}}}},
                    {"adSlotRenderer": {}}
                ]}},
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
            ]}}}}
        })
    }

    #[test]
    fn reads_search_results() {
        let page = page(&search_response());
        assert_eq!(page.continuation.as_deref(), Some("NEXT"));
        let ids: Vec<&str> = page
            .entries
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "UCxxxxxxxxxxxxxxxxxxxxxx",
                "abcdefghijk",
                "livevideo01",
                "shortvideo1",
                "PLxxxxxxxxxxxx",
                "shelfvideo1"
            ]
        );
        let channel = &page.entries[0];
        assert_eq!(channel["ie_key"], "YoutubeTab");
        assert_eq!(channel["uploader_id"], "@chan");
        assert_eq!(channel["channel_follower_count"], 1_200_000);
        assert_eq!(channel["thumbnails"][1]["url"], "//yt3.ggpht.com/l");
        let mut video = page.entries[1].clone();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let published = video
            .as_object_mut()
            .unwrap()
            .remove("timestamp")
            .and_then(|t| t.as_u64())
            .unwrap();
        assert!(now - published >= 3 * 86_400 && now - published < 3 * 86_400 + 60);
        assert_eq!(
            &video,
            &json!({
                "_type": "url", "ie_key": "Youtube", "id": "abcdefghijk", "url": "https://www.youtube.com/watch?v=abcdefghijk",
                "title": "A video", "description": "Snippet", "duration": 754, "channel_id": "UCxxxxxxxxxxxxxxxxxxxxxx",
                "channel": "Chan", "uploader": "Chan", "uploader_id": "@chan", "view_count": 1234
            })
        );
        assert_eq!(page.entries[2]["live_status"], "is_live");
        assert!(page.entries.iter().all(|e| e.get("availability").is_none()));
        assert_eq!(page.entries[2]["concurrent_view_count"], 1500);
        assert!(page.entries[2].get("view_count").is_none());
        assert_eq!(
            page.entries[3]["url"],
            "https://www.youtube.com/shorts/shortvideo1"
        );
        assert_eq!(page.entries[3]["duration"], 45);
        assert_eq!(
            page.entries[4]["url"],
            "https://www.youtube.com/playlist?list=PLxxxxxxxxxxxx"
        );
        assert_eq!(page.entries[4]["ie_key"], "YoutubeTab");
    }

    #[test]
    fn reads_channel_tabs_and_continuations() {
        let tab = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Home"}},
            {"tabRenderer": {"selected": true, "content": {"richGridRenderer": {"contents": [
                {"richItemRenderer": {"content": {"lockupViewModel": {
                    "contentId": "lockupvid01", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                    "contentImage": {"thumbnailViewModel": {"overlays": [{"thumbnailBottomOverlayViewModel": {"badges": [{"thumbnailBadgeViewModel": {"text": "1:02:03"}}]}}]}},
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "Lockup"}, "metadata": {"contentMetadataViewModel": {"metadataRows": [
                        {"metadataParts": [{"text": {"content": "12K views"}}, {"text": {"content": "Streamed 2 days ago"}, "accessibilityLabel": "Streamed 2 days ago"}]}
                    ]}}}}
                }}}},
                {"richItemRenderer": {"content": {"shortsLockupViewModel": {
                    "entityId": "shorts-shelf-item-x", "onTap": {"innertubeCommand": {"reelWatchEndpoint": {"videoId": "shortsvid01"}}},
                    "accessibilityText": "Funny cat, 1.2 million views - play Short",
                    "overlayMetadata": {"secondaryText": {"content": "1.2M views"}}
                }}}},
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "MORE"}}}}
            ]}}}}
        ]}}});
        let first = page(&tab);
        assert_eq!(first.continuation.as_deref(), Some("MORE"));
        assert_eq!(first.entries[0]["duration"], 3723);
        assert_eq!(first.entries[0]["view_count"], 12_000);
        assert_eq!(first.entries[0]["live_status"], "was_live");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let published = first.entries[0]["timestamp"].as_u64().unwrap();
        assert!(now - published >= 2 * 86_400 && now - published < 2 * 86_400 + 60);
        assert_eq!(
            first.entries[1]["url"],
            "https://www.youtube.com/shorts/shortsvid01"
        );
        assert_eq!(first.entries[1]["title"], "Funny cat");
        assert_eq!(first.entries[1]["view_count"], 1_200_000);

        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
            {"richItemRenderer": {"content": {"videoRenderer": {"videoId": "nextvideo01", "title": {"simpleText": "Next"}}}}}
        ]}}]});
        let next = page(&more);
        assert_eq!(next.entries.len(), 1);
        assert_eq!(next.continuation, None);
    }

    #[test]
    fn names_the_channel_tabs_and_the_one_shown() {
        let tab = |url: &str, title: &str, selected: bool| {
            json!({"tabRenderer": {"title": title, "selected": selected, "endpoint": {
                "browseEndpoint": {"browseId": "UCxxxxxxxxxxxxxxxxxxxxxx", "canonicalBaseUrl": "/@name"},
                "commandMetadata": {"webCommandMetadata": {"url": url}}}}})
        };
        // Asked for playlists, a channel without any answers with Home.
        let response = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            tab("/@name/featured", "Home", true),
            tab("/@name/videos", "Videos", false),
            tab("/@name/shorts", "Shorts", false),
            tab("/@name/streams", "Live", false),
            tab("/@name/releases", "Releases", false),
            tab("/@name/posts", "Posts", false),
            {"expandableTabRenderer": {"title": "Search"}}
        ]}}});
        let read = page(&response);
        assert_eq!(
            read.tabs,
            Some(vec![
                ChannelTab::Videos,
                ChannelTab::Shorts,
                ChannelTab::Live,
                ChannelTab::Releases,
                ChannelTab::Posts
            ])
        );
        assert_eq!(read.selected_tab, Some(ChannelTab::Other));
        let json = serde_json::to_value(&read).unwrap();
        assert_eq!(json["selectedTab"], "other");

        // Without URLs the English titles tell them apart.
        let titled = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Home"}},
            {"tabRenderer": {"title": "Videos"}},
            {"tabRenderer": {"title": "Playlists", "selected": true}},
            {"tabRenderer": {"title": "Podcasts"}},
            {"tabRenderer": {"title": "Community"}}
        ]}}});
        let read = page(&titled);
        assert_eq!(
            read.tabs,
            Some(vec![
                ChannelTab::Videos,
                ChannelTab::Playlists,
                ChannelTab::Podcasts,
                ChannelTab::Posts
            ])
        );
        assert_eq!(read.selected_tab, Some(ChannelTab::Playlists));
        assert_eq!(serde_json::to_value(&read).unwrap()["tabs"][0], "videos");

        // A continuation names no tabs at all.
        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": []}}]});
        let read = page(&more);
        assert_eq!((read.tabs, read.selected_tab), (None, None));
        let json = serde_json::to_value(page(&more)).unwrap();
        assert!(json.get("tabs").is_none() && json.get("selectedTab").is_none());
    }

    #[test]
    fn reads_a_releases_tab() {
        // As a channel's Releases tab answered in December 2026.
        let response = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Videos", "endpoint": {"commandMetadata": {"webCommandMetadata": {"url": "/@band/videos"}}}}},
            {"tabRenderer": {"title": "Releases", "selected": true,
                "endpoint": {"commandMetadata": {"webCommandMetadata": {"url": "/@band/releases"}}},
                "content": {"richGridRenderer": {"contents": [
                    {"richItemRenderer": {"content": {"playlistRenderer": {
                        "playlistId": "OLAK5uy_nlLN3UPzX97__AeYWNqJz6Pl7jfQFSKN4",
                        "title": {"simpleText": "Ma Meilleure Ennemie ft. Coldplay"},
                        "thumbnails": [{"thumbnails": [{"url": "https://i.ytimg.com/vi/34O4TxvuEKE/hqdefault.jpg", "width": 480, "height": 270}]}],
                        "videoCount": "2",
                        "videoCountText": {"runs": [{"text": "2"}, {"text": " videos"}]},
                        "shortBylineText": {"runs": [{"text": "Stromae"}, {"text": ", "}, {"text": "Pomme"}]}
                    }}}},
                    {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
                ]}}}}
        ]}}});
        let read = page(&response);
        assert_eq!(read.selected_tab, Some(ChannelTab::Releases));
        assert_eq!(read.continuation.as_deref(), Some("NEXT"));
        let album = &read.entries[0];
        assert_eq!(album["ie_key"], "YoutubeTab");
        assert_eq!(
            album["url"],
            "https://www.youtube.com/playlist?list=OLAK5uy_nlLN3UPzX97__AeYWNqJz6Pl7jfQFSKN4"
        );
        assert_eq!(album["title"], "Ma Meilleure Ennemie ft. Coldplay");
        assert_eq!(album["playlist_count"], 2);
        assert_eq!(album["channel"], "Stromae, Pomme");
        assert_eq!(
            album["thumbnails"][0]["url"],
            "https://i.ytimg.com/vi/34O4TxvuEKE/hqdefault.jpg"
        );
        assert_eq!(serde_json::to_value(&read).unwrap()["tabs"][1], "releases");
    }

    #[test]
    fn an_artist_channel_with_only_home_has_its_albums_as_releases() {
        let album = |id: &str, title: &str| {
            json!({"lockupViewModel": {"contentId": id, "contentType": "LOCKUP_CONTENT_TYPE_ALBUM",
            "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {"image": {"sources": [{"url": "https://i9.ytimg.com/s_p/x"}]}}}}},
            "metadata": {"lockupMetadataViewModel": {"title": {"content": title}, "metadata": {"contentMetadataViewModel": {"metadataRows": [
                {"metadataParts": [{"text": {"content": "Album"}}]}
            ]}}}}}})
        };
        let video = json!({"lockupViewModel": {"contentId": "homevideo01", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO"}});
        // The row shows the first albums; its title opens a panel with all.
        let all = json!({"itemSectionRenderer": {"contents": [{"gridRenderer": {"items": [
            album("OLAK5uy_one", "One"), album("OLAK5uy_two", "Two"), album("OLAK5uy_three", "Three")
        ]}}]}});
        let panel = json!({"showEngagementPanelEndpoint": {"engagementPanel": {
            "engagementPanelSectionListRenderer": {"content": {"sectionListRenderer": {"contents": [all]}}}}}});
        let row = json!({"itemSectionRenderer": {"contents": [{"shelfRenderer": {
            "title": {"runs": [{"text": "Albums & Singles", "navigationEndpoint": panel}]},
            "content": {"horizontalListRenderer": {"items": [album("OLAK5uy_one", "One"), album("OLAK5uy_two", "Two")]}}
        }}]}});
        let videos = json!({"itemSectionRenderer": {"contents": [{"shelfRenderer": {"title": {"runs": [{"text": "Videos"}]},
            "content": {"horizontalListRenderer": {"items": [video]}}}}]}});
        let response = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Home", "selected": true, "content": {"sectionListRenderer": {"contents": [videos, row]}}}}
        ]}}});
        let read = page(&response);
        assert_eq!(read.tabs, Some(vec![ChannelTab::Releases]));
        assert_eq!(read.selected_tab, Some(ChannelTab::Releases));
        let ids: Vec<&str> = read
            .entries
            .iter()
            .filter_map(|e| e["id"].as_str())
            .collect();
        assert_eq!(ids, ["OLAK5uy_one", "OLAK5uy_two", "OLAK5uy_three"]);
        assert_eq!(read.entries[2]["title"], "Three");

        // A channel with a Releases tab of its own keeps its Home as Home.
        let mut own = response;
        own["contents"]["twoColumnBrowseResultsRenderer"]["tabs"]
            .as_array_mut()
            .unwrap()
            .push(json!({"tabRenderer": {"title": "Releases"}}));
        let read = page(&own);
        assert_eq!(read.selected_tab, Some(ChannelTab::Other));
        assert_eq!(read.tabs, Some(vec![ChannelTab::Releases]));
    }

    #[test]
    fn reads_the_orders_a_tab_offers() {
        let token = |t: &str| json!({"continuationCommand": {"token": t}});
        let item = |title: &str, t: &str| {
            json!({"listItemViewModel": {"title": {"content": title}, "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"commandExecutorCommand": {"commands": [
                {"entityUpdateCommand": {}}, token(t)
            ]}}}}}}})
        };
        // A channel with members-only videos: the orders are a drop-down,
        // beside filter chips.
        let sheet = json!({"showSheetCommand": {"panelLoadingStrategy": {"inlineContent": {"sheetViewModel": {
        "content": {"listViewModel": {"listItems": [
            item("Latest", "L"), item("Popular", "P"), item("Oldest", "O")
        ]}}}}}}});
        let chips = json!({"chipBarViewModel": {"chips": [
            {"chipViewModel": {"text": "Latest", "displayType": "CHIP_VIEW_MODEL_DISPLAY_TYPE_DROP_DOWN",
                "tapCommand": {"innertubeCommand": sheet}}},
            {"chipViewModel": {"text": "Members only", "tapCommand": {"innertubeCommand": token("M")}}}
        ]}});
        let dropdown = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Videos", "selected": true, "content": {"richGridRenderer": {
                "contents": [], "header": chips}}}}
        ]}}});
        let sorts = page(&dropdown).sorts;
        assert_eq!(sorts["Popular"], json!({"continuation": "P"}));
        assert_eq!(sorts["Oldest"], json!({"continuation": "O"}));
        assert_eq!(sorts["Latest"], json!({"continuation": "L"}));
        assert_eq!(sorts["Members only"], json!({"continuation": "M"}));

        let cloud = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"selected": true, "content": {"richGridRenderer": {"header": {"feedFilterChipBarRenderer": {"contents": [
                {"chipCloudChipRenderer": {"text": {"simpleText": "Popular"}, "navigationEndpoint": token("CP")}}
            ]}}}}}}
        ]}}});
        assert_eq!(page(&cloud).sorts["Popular"], json!({"continuation": "CP"}));

        // A playlists tab's "Sort by" menu asks for another browse.
        let sort_by = json!({"channelSubMenuRenderer": {"sortSetting": {"sortFilterSubMenuRenderer": {"subMenuItems": [
            {"title": "Date added (newest)", "selected": true, "navigationEndpoint": {"browseEndpoint": {"browseId": "UCx", "params": "DD"}}},
            {"title": "Last video added", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCx", "params": "LAD"}}}
        ]}}}});
        let menu = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"title": "Playlists", "selected": true, "content": {"sectionListRenderer": {
                "contents": [], "subMenu": sort_by}}}}
        ]}}});
        let sorts = page(&menu).sorts;
        assert_eq!(
            sorts["Last video added"],
            json!({"browseId": "UCx", "params": "LAD"})
        );
        // None offered: nothing is written out.
        assert!(
            serde_json::to_value(page(&json!({})))
                .unwrap()
                .get("sorts")
                .is_none()
        );
    }

    #[test]
    fn reads_playlist_rows_and_links_to_each_whole_row() {
        let tab = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"shelfRenderer": {
                "endpoint": {"browseEndpoint": {"browseId": "UCxxxxxxxxxxxxxxxxxxxxxx", "params": "SHELF"}},
                "content": {"horizontalListRenderer": {"items": [
                    {"lockupViewModel": {"contentId": "PLrowrowrow1", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST", "metadata": {"lockupMetadataViewModel": {"title": {"content": "Genesis"}}}}},
                    {"gridPlaylistRenderer": {"playlistId": "PLrowrowrow2", "title": {"simpleText": "Exodus"}}}
                ]}}
            }}]}},
            {"itemSectionRenderer": {"contents": [{"shelfRenderer": {"content": {"horizontalListRenderer": {"items": [
                {"lockupViewModel": {"contentId": "PLrowrowrow3", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST"}}
            ]}}}}]}}
        ]}}}}]}}});
        let read = page(&tab);
        let ids: Vec<&str> = read
            .entries
            .iter()
            .filter_map(|e| e["id"].as_str())
            .collect();
        assert_eq!(ids, ["PLrowrowrow1", "PLrowrowrow2", "PLrowrowrow3"]);
        assert_eq!(read.entries[0]["title"], "Genesis");
        assert_eq!(
            read.shelves,
            [json!({"browseId": "UCxxxxxxxxxxxxxxxxxxxxxx", "params": "SHELF"})]
        );

        let grid = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"gridRenderer": {"items": [
                {"lockupViewModel": {"contentId": "PLgridgrid01", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST"}},
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "GRID"}}}}
            ]}}]}}
        ]}}}}]}}});
        let first = page(&grid);
        assert_eq!(first.entries[0]["id"], "PLgridgrid01");
        assert_eq!(first.continuation.as_deref(), Some("GRID"));
        let more = page(
            &json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
                {"lockupViewModel": {"contentId": "PLgridgrid02", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST"}}
            ]}}]}),
        );
        assert_eq!(more.entries[0]["id"], "PLgridgrid02");
    }

    #[test]
    fn keeps_the_day_of_each_history_section() {
        let response = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {
                "header": {"itemSectionHeaderRenderer": {"title": {"runs": [{"text": "Today"}]}}},
                "contents": [{"videoRenderer": {"videoId": "historyvid1", "title": {"simpleText": "One"}}}]
            }},
            {"itemSectionRenderer": {
                "header": {"itemSectionHeaderRenderer": {"title": {"simpleText": "Yesterday"}}},
                "contents": [{"videoRenderer": {"videoId": "historyvid2", "title": {"simpleText": "Two"}}}]
            }},
            {"itemSectionRenderer": {"contents": [{"videoRenderer": {"videoId": "historyvid3", "title": {"simpleText": "Three"}}}]}}
        ]}}}}]}}});
        let page = page(&response);
        let days: Vec<_> = page
            .entries
            .iter()
            .map(|e| e.get("shelf").and_then(Value::as_str))
            .collect();
        assert_eq!(days, [Some("Today"), Some("Yesterday"), None]);
    }

    #[test]
    fn a_history_days_name_is_so_many_days_ago() {
        // Thursday, 24 December 2026.
        let today = days_from_civil(2026, 12, 24);
        let cases = [
            ("Today", Some(0)),
            ("Yesterday", Some(1)),
            ("Tuesday", Some(2)),
            ("Fri", Some(6)),
            ("Thursday", Some(7)),
            ("Dec 12", Some(12)),
            ("Dec 25", Some(364)),
            ("Nov 12, 2025", Some(407)),
            ("Jan 2, 2027", None),
            ("Monkeys", None),
            ("This week", None),
            ("", None),
        ];
        for (label, days) in cases {
            assert_eq!(days_ago(label, today), days, "{label}");
        }
        let new_year = days_from_civil(2027, 1, 1);
        assert_eq!(days_ago("Dec 31", new_year), Some(1));
        assert_eq!(days_ago("Jan 1", new_year), Some(0));
    }

    #[test]
    fn reads_nothing_from_other_responses() {
        assert_eq!(page(&json!({"error": {"code": 400}})), Page::default());
    }

    #[test]
    fn reads_playlist_pages() {
        let first = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"playlistVideoListRenderer": {"contents": [
                {"playlistVideoRenderer": {
                    "videoId": "dQw4w9WgXcQ",
                    "title": {"runs": [{"text": "Never Gonna Give You Up"}]},
                    "shortBylineText": {"runs": [{"text": "Rick Astley", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCuAXFkgsw1L7xaCfnd5JJOw", "canonicalBaseUrl": "/@RickAstleyYT"}}}]},
                    "lengthSeconds": "213",
                    "videoInfo": {"runs": [{"text": "1.7B views"}, {"text": " • "}, {"text": "15 years ago"}]}
                }},
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
            ]}}]}}
        ]}}}}]}}});
        let page = page(&first);
        assert_eq!(page.continuation.as_deref(), Some("NEXT"));
        assert_eq!(page.entries.len(), 1);
        let video = &page.entries[0];
        assert_eq!(video["id"], "dQw4w9WgXcQ");
        assert_eq!(video["title"], "Never Gonna Give You Up");
        assert_eq!(video["duration"], 213);
        assert_eq!(video["channel"], "Rick Astley");
        assert_eq!(video["channel_id"], "UCuAXFkgsw1L7xaCfnd5JJOw");
        assert_eq!(video["view_count"], 1_700_000_000u64);
        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
            {"playlistVideoRenderer": {"videoId": "aaaaaaaaaaa", "title": {"runs": [{"text": "Next"}]}}}
        ]}}]});
        assert_eq!(super::page(&more).entries[0]["id"], "aaaaaaaaaaa");
    }

    #[test]
    fn marks_members_only_entries() {
        let renderer = json!({"videoId": "aaaaaaaaaaa", "title": {"runs": [{"text": "Members"}]},
            "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_MEMBERS_ONLY", "label": "Members only"}}]});
        assert_eq!(video(&renderer).unwrap()["availability"], "subscriber_only");
        let model = json!({"contentId": "bbbbbbbbbbb", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "metadata": {"lockupMetadataViewModel": {"title": {"content": "Members"}, "metadata": {"contentMetadataViewModel": {"metadataRows": [
            {"badges": [{"badgeViewModel": {"badgeText": "Members only", "badgeStyle": "BADGE_MEMBERS_ONLY"}}]}
        ]}}}}});
        assert_eq!(lockup(&model).unwrap()["availability"], "subscriber_only");
    }

    #[test]
    fn reads_a_playlist_of_lockups_and_its_next_page() {
        // A playlist's page as YouTube sends it since November 2026.
        let channel = json!({"text": {"content": "Discerning Hearts®", "commandRuns": [{"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCo1v9xcpaPVoyQ-uqsyoP-w", "canonicalBaseUrl": "/@DiscerningHearts"}}}}]}});
        let response = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [
                {"lockupViewModel": {"contentId": "vu0AE3yf96I", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "How to Carry Sorrow with Faith"},
                        "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [channel]}]}}}}}}
            ]}},
            {"continuationItemViewModel": {"trigger": "CONTINUATION_TRIGGER_ON_ITEM_SHOWN", "continuationCommand": {"innertubeCommand": {"continuationCommand": {"token": "NEXTPAGE", "request": "CONTINUATION_REQUEST_TYPE_BROWSE"}}}}}
        ]}}}}]}}});
        let read = page(&response);
        assert_eq!(read.entries.len(), 1);
        assert_eq!(read.entries[0]["id"], "vu0AE3yf96I");
        assert_eq!(read.entries[0]["channel"], "Discerning Hearts®");
        assert_eq!(read.continuation.as_deref(), Some("NEXTPAGE"));
    }

    #[test]
    fn reads_items_of_a_layout_it_does_not_know() {
        let response = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            {"somethingNewRenderer": {"contents": [
                {"lockupViewModel": {"contentId": "newlayout01", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "One"}}}}},
                {"playlistVideoRenderer": {"videoId": "newlayout02", "title": {"runs": [{"text": "Two"}]}}},
                {"continuationItemViewModel": {"continuationCommand": {"innertubeCommand": {"continuationCommand": {"token": "AFTER"}}}}}
            ]}}
        ]}}}}]}}});
        let read = page(&response);
        let ids: Vec<&str> = read
            .entries
            .iter()
            .filter_map(|e| e["id"].as_str())
            .collect();
        assert_eq!(ids, ["newlayout01", "newlayout02"]);
        assert_eq!(read.continuation.as_deref(), Some("AFTER"));
    }

    #[test]
    fn a_channels_playlist_is_not_by_a_channel_called_playlist() {
        let model = json!({"contentId": "PLRmlKJWQxo1o", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
        "metadata": {"lockupMetadataViewModel": {"title": {"content": "The Spiritual Journey"},
            "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [
                {"text": {"content": "Playlist", "commandRuns": [{"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "VLPLRmlKJWQxo1o"}}}}]}}
            ]}]}}}}});
        let read = lockup(&model).unwrap();
        assert_eq!(read["id"], "PLRmlKJWQxo1o");
        assert!(read["channel"].is_null());
        // Since 2026-12 the word links to the channel; the badge counts.
        let model = json!({"contentId": "PLRmlKJWQxo1o", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
        "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {"overlays": [
            {"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [{"thumbnailBadgeViewModel": {"text": "6 videos"}}]}}]}}}},
        "metadata": {"lockupMetadataViewModel": {"title": {"content": "Retro Tech"},
            "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [
                {"text": {"content": "Playlist", "commandRuns": [{"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCBJycsmduvYEL83R_U4JriQ"}}}}]}}
            ]}]}}}}});
        let read = lockup(&model).unwrap();
        assert!(read["channel"].is_null());
        assert_eq!(read["playlist_count"], 6);
    }

    #[test]
    fn a_video_by_several_channels_names_the_first() {
        let name = |name: &str, id: &str| {
            json!({"listItemViewModel": {"title": {"content": name, "commandRuns": [
                {"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": id, "canonicalBaseUrl": "/@first"}}}}]}}})
        };
        let model = json!({"contentId": "collab00001", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "metadata": {"lockupMetadataViewModel": {"title": {"content": "Together"},
            "image": {"avatarStackViewModel": {"rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {
                "showDialogCommand": {"panelLoadingStrategy": {"inlineContent": {"dialogViewModel": {"customContent": {
                    "listViewModel": {"listItems": [
                        name("First", "UCBJycsmduvYEL83R_U4JriQ"),
                        name("Second", "UCXuqSBlHAE6Xw-yeJA0Tunw")
                    ]}}}}}}}}}}}},
            "metadata": {"contentMetadataViewModel": {"metadataRows": [
                {"metadataParts": [{"text": {"content": "First 和 Second", "commandRuns": [
                    {"onTap": {"innertubeCommand": {"showDialogCommand": {}}}}]}}]},
                {"metadataParts": [{"text": {"content": "240万次观看"}}, {"text": {"content": "1个月前"}}]}
            ]}}}}});
        let read = lockup(&model).unwrap();
        assert_eq!(read["channel"], "First");
        assert_eq!(read["channel_id"], "UCBJycsmduvYEL83R_U4JriQ");
        assert_eq!(read["uploader_id"], "@first");
    }

    #[test]
    fn a_search_result_by_several_channels_names_the_first() {
        // As YouTube answered a search on 2026-12-18 (hl zh-CN): the
        // channel's address is on the row, its handle only in the subtitle.
        let row = |name: &str, handle: &str, id: &str| {
            json!({"listItemViewModel": {"title": {"content": name},
                "subtitle": {"content": format!("\u{200e}\u{2068}{handle}\u{2069} • \u{2068}2.88万位订阅者\u{2069}")},
                "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {
                    "browseEndpoint": {"browseId": id}}}}}}})
        };
        let byline = json!({"runs": [{"text": "MuMu in China以及另外 3 位联合创作者",
        "navigationEndpoint": {"showDialogCommand": {"panelLoadingStrategy": {"inlineContent": {
            "dialogViewModel": {"header": {"dialogHeaderViewModel": {"headline": {"content": "联合创作者"}}},
            "customContent": {"listViewModel": {"listItems": [
                row("MuMu in China", "@ChinaAtNight", "UCKDAyRIpLfb_XzvNMobpfrw"),
                row("MuMu and BingBing", "@MuMua-BingBing", "UCeImxGuqQATmTCdr_NwACJA")
            ]}}}}}}}}]});
        let renderer = json!({"videoId": "KWGhxyu5osA", "title": {"runs": [{"text": "T"}]},
            "lengthText": {"simpleText": "25:31"}, "ownerText": byline, "shortBylineText": byline});
        let read = video(&renderer).unwrap();
        assert_eq!(read["channel"], "MuMu in China");
        assert_eq!(read["channel_id"], "UCKDAyRIpLfb_XzvNMobpfrw");
        assert_eq!(read["uploader_id"], "@ChinaAtNight");
    }
}
