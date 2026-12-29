//! Wander (漫游): collections of videos chosen by people, read strictly, and
//! the random picks made from them.
//!
//! A collection is a small JSON file (docs/WANDER-DESIGN.md §3): the ones
//! built into the app, ones the user imported from a file, and ones the
//! user subscribed to on someone's website. Every one is outside data and
//! goes through [parse], with the same limits, before anything else sees
//! it.
//!
//! Picks are uniform over distinct videos: a video several curators chose
//! is not more likely to come up. Only what the user picked (topics,
//! languages, collections, a date range) and the videos the app's block
//! rules hide narrow the pool; nothing about what the user watched, how
//! popular a video is or anything else weighs in. Randomness comes from
//! the operating system ([getrandom]); when it fails the pick fails too,
//! rather than falling back to something predictable.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::c_char;
use std::sync::{LazyLock, Mutex, RwLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use lumtub_ffi::{give_json, text};

/// The format version this library reads and writes.
pub const SCHEMA_VERSION: u64 = 1;

/// The most bytes one collection may have.
pub const MAX_BYTES: usize = 1024 * 1024;
/// The most entries one collection may have.
pub const MAX_ENTRIES: usize = 500;
/// The deepest nesting of arrays and objects.
pub const MAX_DEPTH: usize = 8;
/// The most characters in a title or an author's name.
pub const MAX_NAME: usize = 256;
/// The most characters in a description or a note.
pub const MAX_TEXT: usize = 2048;
/// The most languages or topics on one entry.
pub const MAX_TAGS: usize = 16;
/// The most characters in one language or topic tag.
pub const MAX_TAG: usize = 64;
/// The most related collections one collection may name.
pub const MAX_RELATED: usize = 16;
/// The most characters in an address.
pub const MAX_URL: usize = 2048;
/// The most entries all loaded collections together may have.
pub const MAX_LOADED: usize = 16_000 + 4 * MAX_ENTRIES;
/// The most channels one collection follows.
pub const MAX_CHANNELS: usize = 64;
/// The most videos kept from one followed channel, newest first.
pub const MAX_FOLLOWED: usize = 150;
/// The most sessions kept at once; the oldest goes first.
const MAX_SESSIONS: usize = 8;

/// One collection, as read and checked.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Collection {
    pub schema_version: u64,
    pub title: String,
    pub author: String,
    pub description: String,
    pub entries: Vec<Entry>,
    /// Channels the curator vouches for as a whole: their new uploads join
    /// the collection as the app reads each channel's public feed.
    pub channels: Vec<Channel>,
    pub related: Vec<Related>,
}

/// A channel a collection follows. What it says about the channel applies
/// to every video taken from it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Channel {
    pub channel_id: String,
    pub channel: String,
    pub note: String,
    pub languages: Vec<String>,
    pub topics: Vec<String>,
    pub regions: Vec<String>,
}

/// A video read from a followed channel's feed.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Followed {
    pub video_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
}

/// One video in a collection.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub video_id: String,
    /// The title when the curator saved it; the player shows the real one.
    pub title: String,
    pub note: String,
    /// BCP 47 tags; empty when not known.
    pub languages: Vec<String>,
    /// Lowercase ASCII slugs such as `daily-life`.
    pub topics: Vec<String>,
    /// Where it was filmed or comes from: ISO 3166-1 alpha-2 codes such as
    /// `KE`; empty when not known.
    pub regions: Vec<String>,
    /// When the video was published, `YYYY-MM-DDTHH:MM:SSZ` in UTC; never
    /// the day it was added to the collection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    /// A live stream (a camera, a radio) rather than a recorded video.
    pub live: bool,
    /// The uploading channel, when the curator wrote it down.
    pub channel: String,
    pub channel_id: String,
    /// `hot` or `cold` for a video Wander's own searches found among the
    /// most watched or the little-known ([crate::wander_found::Heat]);
    /// empty for every other. Never read from a collection file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub heat: String,
}

/// Another collection the curator points to (a webring). Nothing follows
/// it by itself: the user sees it and may subscribe.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Related {
    pub url: String,
    pub title: String,
    pub note: String,
}

/// Why a collection was refused.
#[derive(Debug, PartialEq)]
pub struct Problem(pub String);

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn problem(text: impl Into<String>) -> Problem {
    Problem(text.into())
}

// What the file holds before it is checked. Fields of the wrong type fail
// here; a missing optional field is its default; unknown fields are
// ignored, never acted on.
#[derive(Deserialize)]
struct RawCollection {
    schema_version: Option<serde_json::Value>,
    title: Option<String>,
    author: Option<String>,
    #[serde(default)]
    description: Option<String>,
    entries: Option<Vec<RawEntry>>,
    #[serde(default)]
    channels: Option<Vec<RawChannel>>,
    #[serde(default)]
    related: Option<Vec<RawRelated>>,
}

#[derive(Deserialize)]
struct RawChannel {
    channel_id: Option<String>,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    languages: Option<Vec<String>>,
    #[serde(default)]
    topics: Option<Vec<String>>,
    #[serde(default)]
    regions: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct RawEntry {
    video_id: Option<String>,
    title: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    languages: Option<Vec<String>>,
    #[serde(default)]
    topics: Option<Vec<String>>,
    #[serde(default)]
    regions: Option<Vec<String>>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    live: Option<bool>,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    channel_id: Option<String>,
}

#[derive(Deserialize)]
struct RawRelated {
    url: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

/// How deeply [bytes] nest arrays and objects, outside strings. Linear.
fn depth(bytes: &[u8]) -> usize {
    let (mut now, mut most) = (0usize, 0usize);
    let (mut in_string, mut escaped) = (false, false);
    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' | b'{' => {
                now += 1;
                most = most.max(now);
            }
            b']' | b'}' => now = now.saturating_sub(1),
            _ => {}
        }
    }
    most
}

/// Text that is shown as it is: no control characters but line breaks and
/// tabs, and none of the marks that reorder text around them.
fn plain(field: &str, value: &str, most: usize, lines: bool) -> Result<String, Problem> {
    let value = value.trim();
    if value.chars().count() > most {
        return Err(problem(format!("{field} is longer than {most} characters")));
    }
    for c in value.chars() {
        let control = c.is_control() && !(lines && (c == '\n' || c == '\t'));
        let reorders = matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
        if control || reorders {
            return Err(problem(format!("{field} holds a control character")));
        }
    }
    Ok(value.to_string())
}

fn required(field: &str, value: Option<&str>, most: usize) -> Result<String, Problem> {
    let value = plain(field, value.unwrap_or_default(), most, false)?;
    if value.is_empty() {
        return Err(problem(format!("{field} is missing")));
    }
    Ok(value)
}

/// Whether [id] has the shape of a YouTube video id.
pub fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_channel_id(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A BCP 47 tag, by shape: a 2 or 3 letter language, then subtags.
fn is_language(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// A region: two capital ASCII letters (ISO 3166-1 alpha-2).
fn is_region(tag: &str) -> bool {
    tag.len() == 2 && tag.bytes().all(|b| b.is_ascii_uppercase())
}

/// A topic: lowercase ASCII words joined by single hyphens.
fn is_topic(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.starts_with('-')
        && !tag.ends_with('-')
        && !tag.contains("--")
        && tag
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Clone, Copy)]
enum Case {
    Keep,
    Lower,
    Upper,
}

fn tags(
    field: &str,
    values: Option<Vec<String>>,
    valid: fn(&str) -> bool,
    case: Case,
) -> Result<Vec<String>, Problem> {
    let values = values.unwrap_or_default();
    if values.len() > MAX_TAGS {
        return Err(problem(format!("{field} has more than {MAX_TAGS} tags")));
    }
    let mut out: Vec<String> = Vec::new();
    for value in values {
        let value = match case {
            Case::Keep => value.trim().to_string(),
            Case::Lower => value.trim().to_ascii_lowercase(),
            Case::Upper => value.trim().to_ascii_uppercase(),
        };
        if value.len() > MAX_TAG || !valid(&value) {
            return Err(problem(format!("{field} has an invalid tag")));
        }
        if !out.contains(&value) {
            out.push(value);
        }
    }
    Ok(out)
}

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar.
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let of_era = year - era * 400;
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// The date of a day counted from 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn number(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Seconds since 1970 for an ISO 8601 date and time with a time zone
/// (`2009-04-23T20:31:52Z`, `…+02:00`, fractions of a second allowed), or a
/// bare date (`2009-04-23`, read as midnight UTC).
pub fn parse_time(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, rest) = match text.find(['T', 't']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let mut parts = date.split('-');
    let (year, month, day) = (
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    );
    if parts.next().is_some()
        || date.len() != 10
        || !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
    {
        return None;
    }
    let mut seconds = days_from_civil(year, month, day) * 86_400;
    let Some(rest) = rest else {
        return Some(seconds);
    };
    let (clock, offset) = if let Some(clock) = rest.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let at = rest.rfind(['+', '-'])?;
        let (clock, zone) = rest.split_at(at);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let mut zone = zone[1..].split(':');
        let (hours, minutes) = (number(zone.next()?)?, number(zone.next().unwrap_or("00"))?);
        if zone.next().is_some() || hours > 23 || minutes > 59 {
            return None;
        }
        (clock, sign * (hours * 3600 + minutes * 60))
    };
    let clock = clock.split('.').next()?;
    let mut fields = clock.split(':');
    let (hour, minute, second) = (
        number(fields.next()?)?,
        number(fields.next()?)?,
        number(fields.next().unwrap_or("00"))?,
    );
    if fields.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    seconds += hour * 3600 + minute * 60 + second.min(59) - offset;
    Some(seconds)
}

/// [seconds] since 1970 as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn format_time(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let left = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        left / 3600,
        left / 60 % 60,
        left % 60
    )
}

/// Whether [url] may be fetched as a collection: https, a host, no
/// credentials, query or fragment, and not this device or its network.
pub fn check_url(url: &str) -> Result<reqwest::Url, Problem> {
    if url.len() > MAX_URL {
        return Err(problem("the address is too long"));
    }
    let parsed =
        reqwest::Url::parse(url.trim()).map_err(|_| problem("the address does not read"))?;
    if parsed.scheme() != "https" {
        return Err(problem("the address is not https"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(problem("the address holds a user name or password"));
    }
    if parsed.query().is_some() {
        return Err(problem("the address has a query"));
    }
    if parsed.fragment().is_some() {
        return Err(problem("the address has a fragment"));
    }
    let host = parsed.host_str().unwrap_or_default();
    if host.is_empty() || lumtub_net::redirect::is_local(host) {
        return Err(problem("the address is on this device or its network"));
    }
    Ok(parsed)
}

fn entry(raw: RawEntry) -> Result<Entry, Problem> {
    let video_id = raw.video_id.unwrap_or_default();
    if !is_video_id(&video_id) {
        return Err(problem("an entry has no valid video_id"));
    }
    let at = |e: Problem| problem(format!("{video_id}: {e}"));
    let title = required("title", raw.title.as_deref(), MAX_NAME).map_err(at)?;
    let note = plain(
        "note",
        raw.note.as_deref().unwrap_or_default(),
        MAX_TEXT,
        true,
    )
    .map_err(at)?;
    let languages = tags("languages", raw.languages, is_language, Case::Keep).map_err(at)?;
    let topics = tags("topics", raw.topics, is_topic, Case::Lower).map_err(at)?;
    let regions = tags("regions", raw.regions, is_region, Case::Upper).map_err(at)?;
    let published_at = match raw.published_at.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => {
            Some(format_time(parse_time(value).ok_or_else(|| {
                at(problem("published_at is not an ISO 8601 time"))
            })?))
        }
    };
    let channel = plain(
        "channel",
        raw.channel.as_deref().unwrap_or_default(),
        MAX_NAME,
        false,
    )
    .map_err(at)?;
    let channel_id = raw.channel_id.unwrap_or_default().trim().to_string();
    if !channel_id.is_empty() && !is_channel_id(&channel_id) {
        return Err(at(problem("channel_id is not a channel id")));
    }
    Ok(Entry {
        video_id,
        title,
        note,
        languages,
        topics,
        regions,
        published_at,
        live: raw.live.unwrap_or(false),
        channel,
        channel_id,
        heat: String::new(),
    })
}

fn channel(raw: RawChannel) -> Result<Channel, Problem> {
    let channel_id = raw.channel_id.unwrap_or_default().trim().to_string();
    if !is_channel_id(&channel_id) {
        return Err(problem("a followed channel has no valid channel_id"));
    }
    let at = |e: Problem| problem(format!("{channel_id}: {e}"));
    let name = plain(
        "channel",
        raw.channel.as_deref().unwrap_or_default(),
        MAX_NAME,
        false,
    )
    .map_err(at)?;
    let note = plain(
        "note",
        raw.note.as_deref().unwrap_or_default(),
        MAX_TEXT,
        true,
    )
    .map_err(at)?;
    Ok(Channel {
        languages: tags("languages", raw.languages, is_language, Case::Keep).map_err(at)?,
        topics: tags("topics", raw.topics, is_topic, Case::Lower).map_err(at)?,
        regions: tags("regions", raw.regions, is_region, Case::Upper).map_err(at)?,
        channel_id,
        channel: name,
        note,
    })
}

/// [collection] with the videos read from the channels it follows, after
/// its own entries. A video it lists itself keeps its own entry; at most
/// [room] videos are added. Linear in the videos added.
pub fn with_followed(
    collection: &Collection,
    followed: &BTreeMap<String, Vec<Followed>>,
    room: usize,
) -> Collection {
    let mut out = collection.clone();
    let mut seen: HashSet<String> = out.entries.iter().map(|e| e.video_id.clone()).collect();
    let mut left = room;
    for channel in &collection.channels {
        let Some(videos) = followed.get(&channel.channel_id) else {
            continue;
        };
        for video in videos.iter().take(MAX_FOLLOWED) {
            if left == 0 {
                return out;
            }
            if !is_video_id(&video.video_id) || !seen.insert(video.video_id.clone()) {
                continue;
            }
            left -= 1;
            out.entries.push(Entry {
                video_id: video.video_id.clone(),
                title: video.title.clone(),
                note: channel.note.clone(),
                languages: channel.languages.clone(),
                topics: channel.topics.clone(),
                regions: channel.regions.clone(),
                published_at: video.published_at.clone(),
                live: false,
                channel: channel.channel.clone(),
                channel_id: channel.channel_id.clone(),
                heat: String::new(),
            });
        }
    }
    out
}

/// Reads and checks one collection. Linear in its size. Anything over a
/// limit, of the wrong type or of an unknown major version refuses the
/// whole collection; unknown fields are ignored.
pub fn parse(bytes: &[u8]) -> Result<Collection, Problem> {
    if bytes.len() > MAX_BYTES {
        return Err(problem(format!(
            "the collection is larger than {MAX_BYTES} bytes"
        )));
    }
    if depth(bytes) > MAX_DEPTH {
        return Err(problem("the collection nests too deeply"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| problem("the collection is not UTF-8"))?;
    let raw: RawCollection = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| problem(format!("the collection does not read: {e}")))?;
    let version = match raw.schema_version {
        None => return Err(problem("schema_version is missing")),
        Some(value) => value
            .as_u64()
            .ok_or_else(|| problem("schema_version is not a whole number"))?,
    };
    if version != SCHEMA_VERSION {
        return Err(problem(format!(
            "schema_version {version} is not supported; this version of Lumtub reads {SCHEMA_VERSION}"
        )));
    }
    let title = required("title", raw.title.as_deref(), MAX_NAME)?;
    let author = required("author", raw.author.as_deref(), MAX_NAME)?;
    let description = plain(
        "description",
        raw.description.as_deref().unwrap_or_default(),
        MAX_TEXT,
        true,
    )?;
    let Some(raw_entries) = raw.entries else {
        return Err(problem("entries is missing"));
    };
    if raw_entries.len() > MAX_ENTRIES {
        return Err(problem(format!(
            "the collection has more than {MAX_ENTRIES} entries"
        )));
    }
    let mut seen = HashSet::new();
    let mut entries = Vec::with_capacity(raw_entries.len());
    for raw_entry in raw_entries {
        let entry = entry(raw_entry)?;
        if !seen.insert(entry.video_id.clone()) {
            return Err(problem(format!(
                "{} is in the collection twice",
                entry.video_id
            )));
        }
        entries.push(entry);
    }
    let raw_channels = raw.channels.unwrap_or_default();
    if raw_channels.len() > MAX_CHANNELS {
        return Err(problem(format!(
            "the collection follows more than {MAX_CHANNELS} channels"
        )));
    }
    let mut followed = HashSet::new();
    let mut channels = Vec::with_capacity(raw_channels.len());
    for raw_channel in raw_channels {
        let channel = channel(raw_channel)?;
        if !followed.insert(channel.channel_id.clone()) {
            return Err(problem(format!("{} is followed twice", channel.channel_id)));
        }
        channels.push(channel);
    }
    let raw_related = raw.related.unwrap_or_default();
    if raw_related.len() > MAX_RELATED {
        return Err(problem(format!(
            "related has more than {MAX_RELATED} collections"
        )));
    }
    let mut related = Vec::new();
    for item in raw_related {
        let url = item.url.unwrap_or_default();
        check_url(&url).map_err(|e| problem(format!("related: {e}")))?;
        related.push(Related {
            url: url.trim().to_string(),
            title: plain(
                "related title",
                item.title.as_deref().unwrap_or_default(),
                MAX_NAME,
                false,
            )?,
            note: plain(
                "related note",
                item.note.as_deref().unwrap_or_default(),
                MAX_TEXT,
                true,
            )?,
        });
    }
    Ok(Collection {
        schema_version: version,
        title,
        author,
        description,
        entries,
        channels,
        related,
    })
}

/// [collection] as the JSON file it is shared as, read back through
/// [parse] so nothing that would be refused is written.
pub fn write(collection: &Collection) -> Result<String, Problem> {
    #[derive(Serialize)]
    struct Out<'a> {
        schema_version: u64,
        title: &'a str,
        author: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        description: &'a str,
        entries: Vec<OutEntry<'a>>,
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        channels: Vec<OutChannel<'a>>,
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        related: &'a [Related],
    }
    #[derive(Serialize)]
    struct OutEntry<'a> {
        video_id: &'a str,
        title: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        note: &'a str,
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        languages: &'a [String],
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        topics: &'a [String],
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        regions: &'a [String],
        #[serde(skip_serializing_if = "Option::is_none")]
        published_at: Option<&'a str>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        live: bool,
        #[serde(skip_serializing_if = "str::is_empty")]
        channel: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        channel_id: &'a str,
    }
    #[derive(Serialize)]
    struct OutChannel<'a> {
        channel_id: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        channel: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        note: &'a str,
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        languages: &'a [String],
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        topics: &'a [String],
        #[serde(skip_serializing_if = "<[_]>::is_empty")]
        regions: &'a [String],
    }
    let channels = collection
        .channels
        .iter()
        .map(|c| OutChannel {
            channel_id: &c.channel_id,
            channel: &c.channel,
            note: &c.note,
            languages: &c.languages,
            topics: &c.topics,
            regions: &c.regions,
        })
        .collect();
    let mut entries = Vec::with_capacity(collection.entries.len());
    for e in &collection.entries {
        entries.push(OutEntry {
            video_id: &e.video_id,
            title: &e.title,
            note: &e.note,
            languages: &e.languages,
            topics: &e.topics,
            regions: &e.regions,
            published_at: e.published_at.as_deref(),
            live: e.live,
            channel: &e.channel,
            channel_id: &e.channel_id,
        });
    }
    let out = Out {
        schema_version: SCHEMA_VERSION,
        title: &collection.title,
        author: &collection.author,
        description: &collection.description,
        entries,
        channels,
        related: &collection.related,
    };
    let text = serde_json::to_string_pretty(&out).map_err(|e| problem(e.to_string()))?;
    parse(text.as_bytes())?;
    Ok(text)
}

/// A collection loaded for picking, under the id the app keeps it by.
#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    /// Built into Lumtub and reviewed in its repository, as against one the
    /// user added.
    pub official: bool,
    pub collection: Collection,
}

/// What narrows a pool. Every field is a choice the user made; an empty
/// list means no narrowing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Filters {
    pub topics: Vec<String>,
    /// Language tags, matched by their primary language; `und` asks for
    /// entries whose language is not known.
    pub languages: Vec<String>,
    pub sources: Vec<String>,
    /// ISO 3166-1 alpha-2 codes; `ZZ` asks for entries whose region is not
    /// known.
    pub regions: Vec<String>,
    /// Only live streams, or only recorded videos.
    pub live: Option<bool>,
    /// Only videos published before this time (ISO 8601).
    pub published_before: Option<String>,
    /// Only videos published on this month and day, in any year before
    /// [Filters::published_before] if it is set.
    pub month_day: Option<(u32, u32)>,
    /// Videos the app's block rules hide; never shown.
    pub exclude: Vec<String>,
}

/// One curator's word on a candidate.
#[derive(Clone, Debug, Serialize)]
pub struct Reference {
    pub source: String,
    pub source_title: String,
    pub author: String,
    pub official: bool,
    pub entry: Entry,
}

/// A video picked, with everyone who chose it.
#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub video_id: String,
    pub references: Vec<Reference>,
}

fn primary(tag: &str) -> String {
    tag.split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn month_day(seconds: i64) -> (u32, u32) {
    let (_, month, day) = civil_from_days(seconds.div_euclid(86_400));
    (month as u32, day as u32)
}

/// Whether [entry] of [source] passes [filters]. Constant work per entry.
fn passes(source: &Source, entry: &Entry, filters: &Filters, before: Option<i64>) -> bool {
    if !filters.sources.is_empty() && !filters.sources.contains(&source.id) {
        return false;
    }
    if let Some(live) = filters.live
        && entry.live != live
    {
        return false;
    }
    if !filters.topics.is_empty() && !entry.topics.iter().any(|t| filters.topics.contains(t)) {
        return false;
    }
    if !filters.languages.is_empty() {
        let unknown = entry.languages.is_empty() && filters.languages.iter().any(|l| l == "und");
        let known = entry.languages.iter().any(|l| {
            let mine = primary(l);
            filters.languages.iter().any(|w| primary(w) == mine)
        });
        if !unknown && !known {
            return false;
        }
    }
    if !filters.regions.is_empty() {
        let unknown = entry.regions.is_empty() && filters.regions.iter().any(|r| r == "ZZ");
        if !unknown && !entry.regions.iter().any(|r| filters.regions.contains(r)) {
            return false;
        }
    }
    // A date filter leaves out what has no date: nothing is guessed.
    if before.is_some() || filters.month_day.is_some() {
        let Some(published) = entry.published_at.as_deref().and_then(parse_time) else {
            return false;
        };
        if before.is_some_and(|b| published >= b) {
            return false;
        }
        if filters
            .month_day
            .is_some_and(|md| md != month_day(published))
        {
            return false;
        }
    }
    true
}

/// The pool [filters] leave of [sources]: every distinct video with all
/// the references to it, by video id. Linear in the number of entries.
pub fn pool(sources: &[Source], filters: &Filters) -> BTreeMap<String, Vec<Reference>> {
    let exclude: HashSet<&str> = filters.exclude.iter().map(String::as_str).collect();
    let before = filters.published_before.as_deref().and_then(parse_time);
    let mut out: BTreeMap<String, Vec<Reference>> = BTreeMap::new();
    for source in sources {
        for entry in &source.collection.entries {
            if exclude.contains(entry.video_id.as_str()) || !passes(source, entry, filters, before)
            {
                continue;
            }
            out.entry(entry.video_id.clone())
                .or_default()
                .push(Reference {
                    source: source.id.clone(),
                    source_title: source.collection.title.clone(),
                    author: source.collection.author.clone(),
                    official: source.official,
                    entry: entry.clone(),
                });
        }
    }
    out
}

/// A way videos are grouped so that no group crowds out the others.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dimension {
    /// The primary language; `und` when not known.
    Language,
    /// The region; `ZZ` when not known.
    Region,
    /// The uploading channel; a video with no channel written down is a
    /// group of its own.
    Creator,
    /// The decade it was published in; `unknown` without a date.
    Decade,
    /// Its topics; `none` without one.
    Topic,
    /// The collection it came from.
    Curator,
    /// How it was found: `hot` or `cold` by Wander's own topic searches,
    /// `other` for everything else (a video a person chose, a followed
    /// channel's upload, a live camera or old video Wander found).
    Heat,
}

impl Dimension {
    pub const ALL: [Dimension; 7] = [
        Dimension::Language,
        Dimension::Region,
        Dimension::Creator,
        Dimension::Decade,
        Dimension::Topic,
        Dimension::Curator,
        Dimension::Heat,
    ];
}

/// The group of [Dimension::Heat] for every video neither `hot` nor `cold`.
pub const OTHER_HEAT: &str = "other";

/// The most weight one heat group may have.
pub const MAX_WEIGHT: u32 = 10;

/// How likely the next pick is to come from each group of
/// [Dimension::Heat]: proportional to these weights, among the groups that
/// still hold a video. A group weighing 0 never comes. All equal (the
/// default) leaves picks exactly as they are without weights.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct HeatWeights {
    pub hot: u32,
    pub cold: u32,
    pub other: u32,
}

impl Default for HeatWeights {
    fn default() -> HeatWeights {
        HeatWeights {
            hot: 1,
            cold: 1,
            other: 1,
        }
    }
}

impl HeatWeights {
    /// The weights when each is at most [MAX_WEIGHT] and not all are 0.
    pub fn checked(self) -> Result<HeatWeights, Problem> {
        if [self.hot, self.cold, self.other]
            .iter()
            .any(|&w| w > MAX_WEIGHT)
        {
            return Err(problem(format!("a weight is above {MAX_WEIGHT}")));
        }
        if self.hot == 0 && self.cold == 0 && self.other == 0 {
            return Err(problem("every weight is 0"));
        }
        Ok(self)
    }

    /// Whether every group weighs the same, so weights change nothing.
    pub fn even(&self) -> bool {
        self.hot == self.cold && self.cold == self.other
    }

    /// The weight of [group] of [Dimension::Heat].
    fn of(&self, group: &str) -> u64 {
        u64::from(match group {
            "hot" => self.hot,
            "cold" => self.cold,
            _ => self.other,
        })
    }
}

/// The groups [references] (one video) belongs to along [dimension]. A
/// video with several languages or topics is in each of their groups.
fn groups(video_id: &str, references: &[Reference], dimension: Dimension) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for r in references {
        let e = &r.entry;
        match dimension {
            Dimension::Language => out.extend(e.languages.iter().map(|l| primary(l))),
            Dimension::Region => out.extend(e.regions.iter().cloned()),
            Dimension::Topic => out.extend(e.topics.iter().cloned()),
            Dimension::Curator => {
                out.insert(r.source.clone());
            }
            Dimension::Heat => {
                if !e.heat.is_empty() {
                    out.insert(e.heat.clone());
                }
            }
            Dimension::Creator => {
                if !e.channel_id.is_empty() {
                    out.insert(e.channel_id.clone());
                } else if !e.channel.is_empty() {
                    out.insert(format!("name:{}", e.channel.to_lowercase()));
                }
            }
            Dimension::Decade => {
                if let Some(seconds) = e.published_at.as_deref().and_then(parse_time) {
                    let (year, _, _) = civil_from_days(seconds.div_euclid(86_400));
                    out.insert(format!("{}s", year - year.rem_euclid(10)));
                }
            }
        }
    }
    // Several curators may name a channel differently; one name is kept so
    // the video is not counted in two creator groups. A video two searches
    // found keeps one heat too.
    if matches!(dimension, Dimension::Creator | Dimension::Heat) {
        let first = out
            .iter()
            .find(|g| g.starts_with("UC"))
            .or(out.iter().next())
            .cloned();
        out = first.into_iter().collect();
    }
    if out.is_empty() {
        out.insert(match dimension {
            Dimension::Language => "und".to_string(),
            Dimension::Region => "ZZ".to_string(),
            Dimension::Creator => format!("video:{video_id}"),
            Dimension::Decade => "unknown".to_string(),
            Dimension::Topic => "none".to_string(),
            Dimension::Curator => String::new(),
            Dimension::Heat => OTHER_HEAT.to_string(),
        });
    }
    out
}

/// How a pool is spread, so the user can see what it holds: distinct
/// videos per group, along every dimension.
#[derive(Debug, Default, Serialize)]
pub struct Spread {
    pub videos: usize,
    pub live: usize,
    pub languages: BTreeMap<String, usize>,
    pub regions: BTreeMap<String, usize>,
    pub creators: usize,
    pub decades: BTreeMap<String, usize>,
    pub topics: BTreeMap<String, usize>,
    pub sources: BTreeMap<String, usize>,
    pub heats: BTreeMap<String, usize>,
}

/// Counts each distinct video once per group it is in. Linear.
pub fn spread(pool: &BTreeMap<String, Vec<Reference>>) -> Spread {
    let mut out = Spread {
        videos: pool.len(),
        ..Spread::default()
    };
    let mut creators = HashSet::new();
    for (id, references) in pool {
        out.live += usize::from(references.iter().any(|r| r.entry.live));
        for (dimension, counts) in [
            (Dimension::Language, &mut out.languages),
            (Dimension::Region, &mut out.regions),
            (Dimension::Decade, &mut out.decades),
            (Dimension::Topic, &mut out.topics),
            (Dimension::Curator, &mut out.sources),
            (Dimension::Heat, &mut out.heats),
        ] {
            for group in groups(id, references, dimension) {
                *counts.entry(group).or_default() += 1;
            }
        }
        creators.extend(groups(id, references, Dimension::Creator));
    }
    out.creators = creators.len();
    out
}

/// Fills bytes with randomness.
pub trait Randomness {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), Problem>;
}

/// The operating system's cryptographically secure source.
pub struct SystemRandom;

impl Randomness for SystemRandom {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), Problem> {
        getrandom::fill(bytes)
            .map_err(|e| problem(format!("the system's random source failed: {e}")))
    }
}

/// A number below [below], every one equally likely: values in the uneven
/// top of the u64 range are drawn again rather than folded in (no modulo
/// bias).
pub fn uniform(random: &mut impl Randomness, below: u64) -> Result<u64, Problem> {
    if below == 0 {
        return Err(problem("nothing to pick from"));
    }
    let zone = u64::MAX - (u64::MAX % below);
    loop {
        let mut bytes = [0u8; 8];
        random.fill(&mut bytes)?;
        let value = u64::from_le_bytes(bytes);
        if value < zone {
            return Ok(value % below);
        }
    }
}

/// How a session picks; the rules are shown in the app as they are here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Mode {
    /// 纯粹随机: every video equally likely at every pick; one may come
    /// again.
    Pure,
    /// 多元漫游: a language first, every language equally likely; then a
    /// topic among that language's; then a channel among those; then a
    /// video. Each video comes once in a session.
    #[default]
    Diverse,
    /// 自由漫游: as [Mode::Diverse], along the dimensions the user chose, in
    /// their order; with none, every video equally likely. Each video comes
    /// once in a session.
    Free { balance: Vec<Dimension> },
}

impl Mode {
    /// The dimensions balanced, in order.
    pub fn balance(&self) -> Vec<Dimension> {
        match self {
            Mode::Pure => Vec::new(),
            Mode::Diverse => vec![Dimension::Language, Dimension::Topic, Dimension::Creator],
            Mode::Free { balance } => {
                let mut seen = Vec::new();
                for d in balance {
                    if !seen.contains(d) {
                        seen.push(*d);
                    }
                }
                seen
            }
        }
    }

    fn repeats(&self) -> bool {
        matches!(self, Mode::Pure)
    }
}

/// The videos of a pool with their groups along each dimension, worked out
/// once.
struct Strata {
    ids: Vec<String>,
    /// For each video, its groups along each dimension in [Mode::balance]
    /// order.
    groups: Vec<Vec<BTreeSet<String>>>,
    /// When set, the first dimension is [Dimension::Heat] and its groups
    /// are weighed by these rather than equally likely.
    weights: Option<HeatWeights>,
}

impl Strata {
    fn new(
        pool: &BTreeMap<String, Vec<Reference>>,
        balance: &[Dimension],
        weights: Option<HeatWeights>,
    ) -> Strata {
        let mut ids = Vec::with_capacity(pool.len());
        let mut all = Vec::with_capacity(pool.len());
        for (id, references) in pool {
            ids.push(id.clone());
            all.push(balance.iter().map(|d| groups(id, references, *d)).collect());
        }
        Strata {
            ids,
            groups: all,
            weights,
        }
    }

    /// Splits [videos] (indexes) into the groups of dimension [level], in a
    /// fixed order, each with its weight: the group's [HeatWeights] at the
    /// first level when they are set, 1 everywhere else.
    fn split(&self, videos: &[usize], level: usize) -> Vec<(u64, Vec<usize>)> {
        let mut by: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for &v in videos {
            for group in &self.groups[v][level] {
                by.entry(group.as_str()).or_default().push(v);
            }
        }
        by.into_iter()
            .map(|(group, part)| {
                let weight = match self.weights {
                    Some(w) if level == 0 => w.of(group),
                    _ => 1,
                };
                (weight, part)
            })
            .collect()
    }

    /// The exact chance of each of [videos] at the next pick. O(n × levels).
    fn chances(&self, videos: &[usize]) -> Vec<f64> {
        let mut out = vec![0.0; self.ids.len()];
        self.share(videos, 0, 1.0, &mut out);
        out
    }

    fn share(&self, videos: &[usize], level: usize, mass: f64, out: &mut [f64]) {
        if videos.is_empty() {
            return;
        }
        if level == self.groups.first().map_or(0, Vec::len) {
            let each = mass / videos.len() as f64;
            for &v in videos {
                out[v] += each;
            }
            return;
        }
        let parts = self.split(videos, level);
        let total: u64 = parts.iter().map(|(w, _)| w).sum();
        if total == 0 {
            return;
        }
        for (weight, part) in &parts {
            self.share(part, level + 1, mass * *weight as f64 / total as f64, out);
        }
    }
}

/// The strata of a wander built once, so that a pick walks down one path
/// and a given video leaves in constant time.
///
/// Node 0 is the root. A node at depth `d < levels` holds the groups of
/// dimension `d` among its videos as children; a node at depth `levels`
/// holds videos. Empty nodes are cut off their parent at once, so every
/// child and every video in the tree is still to come. A pick is O(levels)
/// and a removal amortized O(groups the video is in); building is
/// O(n × levels × log groups).
struct Tree {
    nodes: Vec<Node>,
    /// For each video, every (leaf, position) it sits at.
    at: Vec<Vec<(usize, usize)>>,
}

struct Node {
    /// Parent node and this node's position among its children.
    parent: Option<(usize, usize)>,
    children: Vec<usize>,
    videos: Vec<usize>,
    /// How likely this node is against its siblings; 1 unless weighed.
    weight: u64,
    /// Whether its children are picked by weight rather than equally.
    weighed: bool,
}

impl Tree {
    fn new(strata: &Strata) -> Tree {
        let levels = strata.groups.first().map_or(0, Vec::len);
        let mut tree = Tree {
            nodes: vec![Node {
                parent: None,
                children: Vec::new(),
                videos: Vec::new(),
                weight: 1,
                weighed: strata.weights.is_some(),
            }],
            at: vec![Vec::new(); strata.ids.len()],
        };
        let all: Vec<usize> = (0..strata.ids.len()).collect();
        tree.grow(strata, 0, &all, 0, levels);
        tree
    }

    fn grow(
        &mut self,
        strata: &Strata,
        node: usize,
        videos: &[usize],
        level: usize,
        levels: usize,
    ) {
        if level == levels {
            for &v in videos {
                self.at[v].push((node, self.nodes[node].videos.len()));
                self.nodes[node].videos.push(v);
            }
            return;
        }
        for (weight, part) in strata.split(videos, level) {
            // A group weighing nothing never comes, so it is left out.
            if weight == 0 {
                continue;
            }
            let child = self.nodes.len();
            let position = self.nodes[node].children.len();
            self.nodes.push(Node {
                parent: Some((node, position)),
                children: Vec::new(),
                videos: Vec::new(),
                weight,
                weighed: false,
            });
            self.nodes[node].children.push(child);
            self.grow(strata, child, &part, level + 1, levels);
        }
    }

    fn is_empty(&self) -> bool {
        let root = &self.nodes[0];
        root.children.is_empty() && root.videos.is_empty()
    }

    /// One pick: a group at each level, every group still holding a video
    /// equally likely (or as likely as its weight, at a weighed level),
    /// then a video. O(levels), plus the few heat groups when weighed.
    fn pick(&self, random: &mut impl Randomness) -> Result<usize, Problem> {
        let mut node = 0;
        while !self.nodes[node].children.is_empty() {
            let children = &self.nodes[node].children;
            node = if self.nodes[node].weighed {
                self.weighed(children, random)?
            } else {
                children[uniform(random, children.len() as u64)? as usize]
            };
        }
        let videos = &self.nodes[node].videos;
        if videos.is_empty() {
            return Err(Problem("the wander has no videos left".into()));
        }
        Ok(videos[uniform(random, videos.len() as u64)? as usize])
    }

    /// One of [children], each as likely as its weight. O(children).
    fn weighed(&self, children: &[usize], random: &mut impl Randomness) -> Result<usize, Problem> {
        let total: u64 = children.iter().map(|&c| self.nodes[c].weight).sum();
        let mut left = uniform(random, total)?;
        for &child in children {
            let weight = self.nodes[child].weight;
            if left < weight {
                return Ok(child);
            }
            left -= weight;
        }
        Err(problem("the weights do not add up"))
    }

    /// Takes [video] out of every leaf it is in, and cuts off the nodes
    /// left empty.
    fn remove(&mut self, video: usize) {
        for (leaf, position) in std::mem::take(&mut self.at[video]) {
            let videos = &mut self.nodes[leaf].videos;
            videos.swap_remove(position);
            if let Some(&moved) = videos.get(position)
                && let Some(entry) = self.at[moved].iter_mut().find(|(l, _)| *l == leaf)
            {
                entry.1 = position;
            }
            if self.nodes[leaf].videos.is_empty() {
                self.cut(leaf);
            }
        }
    }

    fn cut(&mut self, mut node: usize) {
        while let Some((parent, position)) = self.nodes[node].parent {
            let children = &mut self.nodes[parent].children;
            children.swap_remove(position);
            if let Some(&moved) = children.get(position)
                && let Some(parent_of) = self.nodes[moved].parent.as_mut()
            {
                parent_of.1 = position;
            }
            self.nodes[node].parent = None;
            if !self.nodes[parent].children.is_empty() {
                return;
            }
            node = parent;
        }
    }
}

/// One wander: its pool, the rule it picks by and the videos still to
/// come. Kept in memory only.
pub struct Session {
    strata: Strata,
    tree: Tree,
    pool: BTreeMap<String, Vec<Reference>>,
    mode: Mode,
    /// Whether each video has been given ([Mode::Pure] gives none away).
    given: Vec<bool>,
    left: usize,
}

/// What [Session::next] gives.
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Next {
    Candidate(Candidate),
    /// Every video in the pool has come once.
    Exhausted,
}

impl Session {
    pub fn new(pool: BTreeMap<String, Vec<Reference>>, mode: Mode) -> Session {
        Session::new_with_weights(pool, mode, HeatWeights::default())
    }

    /// A session whose picks first choose a [Dimension::Heat] group by
    /// [weights], then follow [mode] inside it. Videos of a group weighing
    /// 0 are left out of the pool. Even weights change nothing.
    pub fn new_with_weights(
        pool: BTreeMap<String, Vec<Reference>>,
        mode: Mode,
        weights: HeatWeights,
    ) -> Session {
        let weights = (!weights.even()).then_some(weights);
        let mut balance = mode.balance();
        let pool = match weights {
            None => pool,
            Some(w) => {
                balance.retain(|d| *d != Dimension::Heat);
                balance.insert(0, Dimension::Heat);
                pool.into_iter()
                    .filter(|(id, references)| {
                        groups(id, references, Dimension::Heat)
                            .iter()
                            .any(|g| w.of(g) > 0)
                    })
                    .collect()
            }
        };
        let strata = Strata::new(&pool, &balance, weights);
        let tree = Tree::new(&strata);
        let left = strata.ids.len();
        Session {
            given: vec![false; left],
            strata,
            tree,
            pool,
            mode,
            left,
        }
    }

    pub fn len(&self) -> usize {
        self.strata.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strata.ids.is_empty()
    }

    /// How many have not come yet.
    pub fn left(&self) -> usize {
        self.left
    }

    fn still_to_come(&self) -> Vec<usize> {
        (0..self.given.len()).filter(|&v| !self.given[v]).collect()
    }

    /// The exact chance of each video at the next pick, by id. O(n ×
    /// levels).
    pub fn chances(&self) -> BTreeMap<String, f64> {
        let left = self.still_to_come();
        let chances = self.strata.chances(&left);
        let mut out = BTreeMap::new();
        for v in left {
            out.insert(self.strata.ids[v].clone(), chances[v]);
        }
        out
    }

    /// Takes [video_id] out of the wander, so it never comes (a video the
    /// app found it must hide after it was picked). Repeating modes too.
    pub fn drop_video(&mut self, video_id: &str) {
        let Ok(v) = self
            .strata
            .ids
            .binary_search_by(|id| id.as_str().cmp(video_id))
        else {
            return;
        };
        if !self.given[v] {
            self.left -= 1;
        }
        self.given[v] = true;
        self.tree.remove(v);
    }

    /// The next pick by the session's rule. O(levels), plus the removal of
    /// the video given.
    pub fn next(&mut self, random: &mut impl Randomness) -> Result<Next, Problem> {
        if self.left == 0 || self.tree.is_empty() {
            return Ok(Next::Exhausted);
        }
        let chosen = self.tree.pick(random)?;
        if !self.mode.repeats() {
            self.tree.remove(chosen);
            self.given[chosen] = true;
            self.left -= 1;
        }
        let video_id = self.strata.ids[chosen].clone();
        let references = self.pool.get(&video_id).cloned().unwrap_or_default();
        Ok(Next::Candidate(Candidate {
            video_id,
            references,
        }))
    }
}

/// The chance the next pick of [mode] lands in each group of [dimension],
/// for the pool statistics page. Exact, not sampled.
pub fn chances_by(
    pool: &BTreeMap<String, Vec<Reference>>,
    mode: &Mode,
    weights: HeatWeights,
    dimension: Dimension,
) -> BTreeMap<String, f64> {
    let session = Session::new_with_weights(pool.clone(), mode.clone(), weights);
    let mut out = BTreeMap::new();
    for (id, chance) in session.chances() {
        let Some(references) = pool.get(&id) else {
            continue;
        };
        let in_groups = groups(&id, references, dimension);
        // A video in several groups shares its chance between them.
        let each = chance / in_groups.len() as f64;
        for group in in_groups {
            *out.entry(group).or_default() += each;
        }
    }
    out
}

/// The pick of the day from [source], the same for everyone with the same
/// collection: the date and the collection's id are hashed, and the hash
/// read as a uniform number over its videos in id order (W-F12). Changes
/// only when the date or the collection does.
pub fn daily(
    source: &Source,
    date: &str,
    kind: &str,
    exclude: &BTreeSet<String>,
) -> Option<Candidate> {
    let mut ids: Vec<&Entry> = source
        .collection
        .entries
        .iter()
        .filter(|e| !exclude.contains(&e.video_id))
        .collect();
    if ids.is_empty() {
        return None;
    }
    ids.sort_by(|a, b| a.video_id.cmp(&b.video_id));
    let below = ids.len() as u64;
    let zone = u64::MAX - (u64::MAX % below);
    for round in 0u32.. {
        let digest = Sha256::digest(format!(
            "lumtub-wander-daily-v1\n{kind}\n{}\n{date}\n{round}",
            source.id
        ));
        let (chunks, _) = digest.as_chunks::<8>();
        for chunk in chunks {
            let value = u64::from_le_bytes(*chunk);
            if value < zone {
                let entry = ids[(value % below) as usize];
                return Some(Candidate {
                    video_id: entry.video_id.clone(),
                    references: vec![Reference {
                        source: source.id.clone(),
                        source_title: source.collection.title.clone(),
                        author: source.collection.author.clone(),
                        official: source.official,
                        entry: entry.clone(),
                    }],
                });
            }
        }
    }
    None
}

/// The collections loaded for picking, and the sessions open on them.
#[derive(Default)]
struct Catalog {
    sources: Vec<Source>,
    sessions: HashMap<u64, Session>,
    order: Vec<u64>,
}

static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(|| RwLock::new(Catalog::default()));
/// Sessions are opened from several isolates; their ids come from here.
static SESSION_IDS: Mutex<u64> = Mutex::new(0);

#[derive(Serialize)]
struct Failed {
    error: String,
}

fn fail(error: impl std::fmt::Display) -> *mut c_char {
    give_json(&Failed {
        error: error.to_string(),
    })
}

/// Reads [json] passed from Dart.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
unsafe fn ask<'a, T: Deserialize<'a>>(json: *const u8, length: usize) -> Result<T, String> {
    // SAFETY: Upheld by the caller, per this function's `# Safety`.
    serde_json::from_str(unsafe { text(json, length) }).map_err(|e| e.to_string())
}

/// Checks a collection, [json] being `{"text": "…"}`. Answers `{collection,
/// spread}` with the collection as read, or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_check(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        text: String,
    }
    #[derive(Serialize)]
    struct Checked {
        collection: Collection,
        spread: Spread,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    match parse(asked.text.as_bytes()) {
        Ok(collection) => {
            let source = Source {
                id: String::new(),
                official: false,
                collection,
            };
            let spread = spread(&pool(std::slice::from_ref(&source), &Filters::default()));
            give_json(&Checked {
                collection: source.collection,
                spread,
            })
        }
        Err(e) => fail(e),
    }
}

/// Makes [sources] the collections picks come from; open sessions end.
pub(crate) fn set_sources(sources: Vec<Source>) {
    let mut catalog = CATALOG.write().expect("lock poisoned by a panic");
    catalog.sources = sources;
    catalog.sessions.clear();
    catalog.order.clear();
}

/// Every video of the loaded collections once, as the first collection
/// listing it has it, for the app to apply its block rules to. Linear.
pub(crate) fn videos() -> Vec<Entry> {
    let catalog = CATALOG.read().expect("lock poisoned by a panic");
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for source in &catalog.sources {
        for entry in &source.collection.entries {
            if seen.insert(entry.video_id.as_str()) {
                out.push(entry.clone());
            }
        }
    }
    out
}

/// How the loaded collections are spread under [filters], and the chance
/// the next pick of [mode] lands in each group of each dimension. Exact,
/// O(n × levels) per dimension.
pub(crate) fn spread_under(filters: &Filters, mode: &Mode, weights: HeatWeights) -> Spreading {
    let catalog = CATALOG.read().expect("lock poisoned by a panic");
    let pool = pool(&catalog.sources, filters);
    drop(catalog);
    let mut chances = BTreeMap::new();
    for (name, dimension) in [
        ("languages", Dimension::Language),
        ("regions", Dimension::Region),
        ("topics", Dimension::Topic),
        ("decades", Dimension::Decade),
        ("sources", Dimension::Curator),
        ("heats", Dimension::Heat),
    ] {
        chances.insert(name, chances_by(&pool, mode, weights, dimension));
    }
    Spreading {
        spread: spread(&pool),
        chances,
        balance: mode.balance(),
    }
}

/// What [spread_under] answers.
#[derive(Serialize)]
pub(crate) struct Spreading {
    spread: Spread,
    chances: BTreeMap<&'static str, BTreeMap<String, f64>>,
    balance: Vec<Dimension>,
}

/// While at least this many videos under the user's choices have not been
/// shown lately, a wander leaves out the ones that were.
pub const MIN_UNSHOWN: usize = 50;

/// [pool] without the videos in [shown], when at least [MIN_UNSHOWN] are
/// left; else the whole pool, so a narrow choice still finds something.
/// Linear.
pub fn unshown(
    pool: BTreeMap<String, Vec<Reference>>,
    shown: &HashSet<String>,
) -> BTreeMap<String, Vec<Reference>> {
    let fresh = pool.keys().filter(|id| !shown.contains(*id)).count();
    if fresh < MIN_UNSHOWN || fresh == pool.len() {
        return pool;
    }
    pool.into_iter()
        .filter(|(id, _)| !shown.contains(id))
        .collect()
}

/// Opens a session over the loaded collections under [filters], picking
/// by [mode] and [weights], and leaving out the videos [shown] lately
/// while enough others are left ([unshown]). Answers its id and how many
/// videos its pool holds. At most [MAX_SESSIONS] stay open; the oldest
/// goes first.
pub(crate) fn open_session(
    filters: &Filters,
    mode: Mode,
    weights: HeatWeights,
    shown: &HashSet<String>,
) -> (u64, usize) {
    let id = {
        let mut last = SESSION_IDS.lock().expect("lock poisoned by a panic");
        *last += 1;
        *last
    };
    let mut catalog = CATALOG.write().expect("lock poisoned by a panic");
    let session = Session::new_with_weights(
        unshown(pool(&catalog.sources, filters), shown),
        mode,
        weights,
    );
    let videos = session.len();
    catalog.sessions.insert(id, session);
    catalog.order.push(id);
    while catalog.order.len() > MAX_SESSIONS {
        let oldest = catalog.order.remove(0);
        catalog.sessions.remove(&oldest);
    }
    (id, videos)
}

/// The next pick of session `{"session"}`: a [Next] with `left`, or
/// `{error}` when the session is gone or randomness failed.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_next(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        session: u64,
    }
    #[derive(Serialize)]
    struct Picked {
        #[serde(flatten)]
        next: Next,
        left: usize,
        videos: usize,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut catalog = CATALOG.write().expect("lock poisoned by a panic");
    let Some(session) = catalog.sessions.get_mut(&asked.session) else {
        return fail("the session has ended");
    };
    match session.next(&mut SystemRandom) {
        Ok(next) => give_json(&Picked {
            next,
            left: session.left(),
            videos: session.len(),
        }),
        Err(e) => fail(e),
    }
}

/// Closes session `{"session"}`. Answers `{}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_close(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        session: u64,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    if let Ok(asked) = unsafe { ask::<Ask>(json, length) } {
        let mut catalog = CATALOG.write().expect("lock poisoned by a panic");
        catalog.sessions.remove(&asked.session);
        catalog.order.retain(|id| *id != asked.session);
    }
    give_json(&serde_json::json!({}))
}

/// Takes a picked video out of a wander, [json] being `{"session",
/// "video_id"}`: for a video the app hides after all (an AI label learned
/// late, a block rule changed). Answers `{left}` or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_drop(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        session: u64,
        video_id: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match unsafe { ask::<Ask>(json, length) } {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut catalog = CATALOG.write().expect("lock poisoned by a panic");
    let Some(session) = catalog.sessions.get_mut(&asked.session) else {
        return fail("the session has ended");
    };
    session.drop_video(&asked.video_id);
    give_json(&serde_json::json!({"left": session.left()}))
}

/// The pick of the day of [kind] from the loaded collection [source_id];
/// see [daily]. None when it is not loaded, empty or all hidden.
pub(crate) fn daily_from(
    source_id: &str,
    date: &str,
    kind: &str,
    exclude: &BTreeSet<String>,
) -> Option<Candidate> {
    let catalog = CATALOG.read().expect("lock poisoned by a panic");
    let source = catalog.sources.iter().find(|s| s.id == source_id)?;
    daily(source, date, kind, exclude)
}

/// Writes a collection to share, [json] being the collection's fields as
/// [parse] reads them. Answers `{text}`, checked by [parse], or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_export(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let given = unsafe { text(json, length) };
    match parse(given.as_bytes()).and_then(|c| write(&c)) {
        Ok(text) => give_json(&serde_json::json!({ "text": text })),
        Err(e) => fail(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collection(entries: &str) -> String {
        format!(r#"{{"schema_version":1,"title":"T","author":"A","entries":[{entries}]}}"#)
    }

    fn one(id: &str, extra: &str) -> String {
        format!(r#"{{"video_id":"{id}","title":"Title {id}"{extra}}}"#)
    }

    fn source(id: &str, text: &str) -> Source {
        Source {
            id: id.into(),
            official: false,
            collection: parse(text.as_bytes()).unwrap(),
        }
    }

    /// A fixed sequence, so picks can be checked.
    struct Counter(u64);

    impl Randomness for Counter {
        fn fill(&mut self, bytes: &mut [u8]) -> Result<(), Problem> {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            bytes.copy_from_slice(&self.0.to_le_bytes()[..bytes.len()]);
            Ok(())
        }
    }

    struct Broken;

    impl Randomness for Broken {
        fn fill(&mut self, _: &mut [u8]) -> Result<(), Problem> {
            Err(problem("broken"))
        }
    }

    /// A pool of [hot], [cold] and [other] videos, as Wander's own
    /// searches and a curated collection give them.
    fn heated(hot: usize, cold: usize, other: usize) -> BTreeMap<String, Vec<Reference>> {
        let mut found = crate::wander_found::Found::default();
        let mut videos = Vec::new();
        for (heat, count, views, prefix) in [
            (crate::wander_found::Heat::Hot, hot, 5_000_000, "HOT"),
            (crate::wander_found::Heat::Cold, cold, 9_000, "CLD"),
        ] {
            for i in 0..count {
                videos.push(crate::wander_found::FoundVideo {
                    video_id: format!("{prefix}{i:08}"),
                    title: "T".into(),
                    published_at: Some("2010-01-01T00:00:00Z".into()),
                    topic: "nature".into(),
                    language: "en".into(),
                    views: Some(views),
                    seconds: Some(600),
                    heat,
                    ..Default::default()
                });
            }
        }
        // One search adds at most PER_SEARCH: take them in turns.
        for chunk in videos.chunks(crate::wander_found::PER_SEARCH) {
            found.take(chunk.to_vec(), 1_800_000_000);
        }
        let ids: Vec<String> = (0..other).map(|i| format!("OTH{i:08}")).collect();
        let entries: Vec<String> = ids
            .iter()
            .map(|id| {
                format!(
                    r#"{{"video_id":"{id}","title":"T","languages":["en"],"topics":["nature"]}}"#
                )
            })
            .collect();
        let curated = format!(
            r#"{{"schema_version":1,"title":"C","author":"A","entries":[{}]}}"#,
            entries.join(",")
        );
        pool(
            &[
                Source {
                    id: "found".into(),
                    official: true,
                    collection: found.collection(),
                },
                source("curated", &curated),
            ],
            &Filters::default(),
        )
    }

    #[test]
    fn heat_weights_set_how_likely_each_heat_is() {
        let pool = heated(40, 40, 40);
        assert_eq!(pool.len(), 120);
        let even = chances_by(
            &pool,
            &Mode::Diverse,
            HeatWeights::default(),
            Dimension::Heat,
        );
        for group in ["hot", "cold", OTHER_HEAT] {
            assert!((even[group] - 1.0 / 3.0).abs() < 1e-9, "{even:?}");
        }
        let weights = HeatWeights {
            hot: 1,
            cold: 3,
            other: 0,
        };
        let weighed = chances_by(&pool, &Mode::Diverse, weights, Dimension::Heat);
        assert!((weighed["hot"] - 0.25).abs() < 1e-9, "{weighed:?}");
        assert!((weighed["cold"] - 0.75).abs() < 1e-9);
        assert!(!weighed.contains_key(OTHER_HEAT), "weight 0 never comes");
        // The sampler agrees with the exact chances.
        let mut session = Session::new_with_weights(pool.clone(), Mode::Pure, weights);
        assert_eq!(session.len(), 80);
        let mut cold = 0;
        let draws = 4000;
        for _ in 0..draws {
            let Next::Candidate(c) = session.next(&mut SystemRandom).unwrap() else {
                panic!("pure picks never run out");
            };
            cold += usize::from(c.video_id.starts_with("CLD"));
        }
        let share = cold as f64 / draws as f64;
        assert!((share - 0.75).abs() < 0.04, "{share}");
        // Once a heat runs out the others share its chance.
        let mut diverse = Session::new_with_weights(pool, Mode::Diverse, weights);
        let mut given = 0;
        while let Next::Candidate(_) = diverse.next(&mut SystemRandom).unwrap() {
            given += 1;
        }
        assert_eq!(given, 80, "every hot and cold video comes once");
    }

    #[test]
    fn weights_are_checked() {
        assert!(HeatWeights::default().checked().is_ok());
        assert!(
            HeatWeights {
                hot: MAX_WEIGHT + 1,
                cold: 1,
                other: 1
            }
            .checked()
            .is_err()
        );
        assert!(
            HeatWeights {
                hot: 0,
                cold: 0,
                other: 0
            }
            .checked()
            .is_err()
        );
    }

    #[test]
    fn videos_shown_lately_wait_while_enough_others_are_left() {
        let pool = heated(0, 0, MIN_UNSHOWN + 10);
        let shown: HashSet<String> = (0..10).map(|i| format!("OTH{i:08}")).collect();
        let fresh = unshown(pool.clone(), &shown);
        assert_eq!(fresh.len(), MIN_UNSHOWN);
        assert!(fresh.keys().all(|id| !shown.contains(id)));
        let most: HashSet<String> = (0..20).map(|i| format!("OTH{i:08}")).collect();
        assert_eq!(
            unshown(pool.clone(), &most).len(),
            pool.len(),
            "too few left: everything may come again"
        );
    }

    #[test]
    fn reads_the_example() {
        let text = r#"{
          "schema_version": 1, "title": "Small wonders", "author": "Example curator",
          "description": "Short films and ordinary life",
          "unknown": {"is": "ignored"},
          "entries": [{"video_id": "EXAMPLE0001", "title": "Example title",
            "note": "A small moment worth noticing", "languages": ["it"],
            "topics": ["Daily-Life", "culture"], "published_at": "2020-05-01T12:00:00+02:00"}]
        }"#;
        let c = parse(text.as_bytes()).unwrap();
        assert_eq!(c.entries[0].topics, ["daily-life", "culture"]);
        assert_eq!(
            c.entries[0].published_at.as_deref(),
            Some("2020-05-01T10:00:00Z")
        );
        assert_eq!(parse(write(&c).unwrap().as_bytes()).unwrap(), c);
    }

    #[test]
    fn missing_and_wrong_fields_are_told_apart() {
        assert!(
            parse(br#"{"title":"T","author":"A","entries":[]}"#)
                .unwrap_err()
                .0
                .contains("missing")
        );
        assert!(
            parse(br#"{"schema_version":"1","title":"T","author":"A","entries":[]}"#)
                .unwrap_err()
                .0
                .contains("whole number")
        );
        assert!(
            parse(br#"{"schema_version":2,"title":"T","author":"A","entries":[]}"#)
                .unwrap_err()
                .0
                .contains("not supported")
        );
        assert!(parse(br#"{"schema_version":1,"title":5,"author":"A","entries":[]}"#).is_err());
        assert!(
            parse(
                collection("")
                    .replace("\"entries\":[]", "\"x\":1")
                    .as_bytes()
            )
            .is_err()
        );
    }

    #[test]
    fn entries_are_checked() {
        for bad in [
            one("short", ""),
            one("EXAMPLE0001", r#","languages":["not a tag"]"#),
            one("EXAMPLE0001", r#","topics":["Two  words"]"#),
            one("EXAMPLE0001", r#","published_at":"2020-02-30"}"#).replace("}}", "}"),
            one("EXAMPLE0001", r#","published_at":"yesterday""#),
            one("EXAMPLE0001", r#","channel_id":"UCshort""#),
            one("EXAMPLE0001", r#","note":"a\u0000b""#),
            one("EXAMPLE0001", r#","note":"a\u202eb""#),
            r#"{"video_id":"EXAMPLE0001","title":"   "}"#.to_string(),
        ] {
            assert!(parse(collection(&bad).as_bytes()).is_err(), "{bad}");
        }
        let twice = format!("{},{}", one("EXAMPLE0001", ""), one("EXAMPLE0001", ""));
        assert!(
            parse(collection(&twice).as_bytes())
                .unwrap_err()
                .0
                .contains("twice")
        );
    }

    #[test]
    fn limits_hold() {
        let many: Vec<String> = (0..=MAX_ENTRIES)
            .map(|i| one(&format!("EXAMPLE{i:04}"), ""))
            .collect();
        assert!(parse(collection(&many.join(",")).as_bytes()).is_err());
        let deep = format!("{}{}", "[".repeat(9), "]".repeat(9));
        let nested = collection(&one("EXAMPLE0001", &format!(r#","extra":{deep}"#)));
        assert!(parse(nested.as_bytes()).unwrap_err().0.contains("nests"));
        let long = "x".repeat(MAX_NAME + 1);
        assert!(
            parse(
                collection(&one("EXAMPLE0001", ""))
                    .replace("\"T\"", &format!("\"{long}\""))
                    .as_bytes()
            )
            .is_err()
        );
        assert!(parse(&vec![b' '; MAX_BYTES + 1]).is_err());
        // Brackets inside strings do not count.
        let quoted = collection(&one("EXAMPLE0001", r#","note":"[[[[[[[[[[[[""#));
        assert!(parse(quoted.as_bytes()).is_ok());
    }

    #[test]
    fn related_addresses_must_be_public_https() {
        for url in [
            "http://example.org/c.json",
            "https://user:pw@example.org/c.json",
            "https://example.org/c.json?token=1",
            "https://127.0.0.1/c.json",
            "https://localhost/c.json",
            "https://192.168.1.2/c.json",
            "https://[::1]/c.json",
            "file:///etc/passwd",
        ] {
            let text = format!(
                r#"{{"schema_version":1,"title":"T","author":"A","entries":[],"related":[{{"url":"{url}"}}]}}"#
            );
            assert!(parse(text.as_bytes()).is_err(), "{url}");
        }
        assert!(check_url("https://example.org/lumtub/collection.json").is_ok());
    }

    #[test]
    fn times_read_and_write() {
        assert_eq!(parse_time("1970-01-01"), Some(0));
        assert_eq!(parse_time("2000-02-29T00:00:00Z"), Some(951_782_400));
        assert_eq!(parse_time("2000-02-29T01:30:00+01:30"), Some(951_782_400));
        assert_eq!(
            parse_time("2000-02-29T00:00:00.123-00:00"),
            Some(951_782_400)
        );
        assert_eq!(parse_time("2001-02-29"), None);
        assert_eq!(parse_time("2001-13-01"), None);
        assert_eq!(parse_time("2001-1-01"), None);
        assert_eq!(format_time(951_782_400), "2000-02-29T00:00:00Z");
        for days in [-1000i64, 0, 11_016, 20_000, 60_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
    }

    #[test]
    fn a_video_chosen_twice_counts_once() {
        let a = source(
            "a",
            &collection(&format!(
                "{},{}",
                one("AAAAAAAAAAA", ""),
                one("BBBBBBBBBBB", "")
            )),
        );
        let b = source(
            "b",
            &collection(&one("AAAAAAAAAAA", r#","note":"mine too""#)),
        );
        let pool = pool(&[a, b], &Filters::default());
        assert_eq!(pool.len(), 2);
        assert_eq!(pool["AAAAAAAAAAA"].len(), 2);
    }

    #[test]
    fn filters_narrow_and_never_guess() {
        let text = collection(
            &[
                one(
                    "AAAAAAAAAAA",
                    r#","languages":["it-IT"],"topics":["craft"],"published_at":"2009-11-29"}"#,
                )
                .replace("}}", "}"),
                one("BBBBBBBBBBB", r#","topics":["music"],"live":true"#),
                one(
                    "CCCCCCCCCCC",
                    r#","languages":["en"],"published_at":"2020-11-29""#,
                ),
            ]
            .join(","),
        );
        let s = [source("x", &text)];
        let keys = |f: Filters| pool(&s, &f).into_keys().collect::<Vec<_>>();
        assert_eq!(
            keys(Filters {
                languages: vec!["it".into()],
                ..Default::default()
            }),
            ["AAAAAAAAAAA"]
        );
        assert_eq!(
            keys(Filters {
                languages: vec!["und".into()],
                ..Default::default()
            }),
            ["BBBBBBBBBBB"]
        );
        assert_eq!(
            keys(Filters {
                live: Some(true),
                ..Default::default()
            }),
            ["BBBBBBBBBBB"]
        );
        assert_eq!(
            keys(Filters {
                topics: vec!["craft".into()],
                ..Default::default()
            }),
            ["AAAAAAAAAAA"]
        );
        // No date, no place in a date filter.
        assert_eq!(
            keys(Filters {
                published_before: Some("2015-01-01".into()),
                ..Default::default()
            }),
            ["AAAAAAAAAAA"]
        );
        assert_eq!(
            keys(Filters {
                month_day: Some((11, 29)),
                ..Default::default()
            }),
            ["AAAAAAAAAAA", "CCCCCCCCCCC"]
        );
        assert_eq!(
            keys(Filters {
                exclude: vec!["AAAAAAAAAAA".into()],
                sources: vec!["x".into()],
                topics: vec!["craft".into()],
                ..Default::default()
            }),
            Vec::<String>::new()
        );
        assert!(
            keys(Filters {
                sources: vec!["other".into()],
                ..Default::default()
            })
            .is_empty()
        );
    }

    #[test]
    fn shuffle_gives_each_once_then_ends() {
        let ids: Vec<String> = (0..12)
            .map(|i| one(&format!("EXAMPLE{i:04}"), ""))
            .collect();
        let s = [source("x", &collection(&ids.join(",")))];
        let mut session = Session::new(
            pool(&s, &Filters::default()),
            Mode::Free {
                balance: Vec::new(),
            },
        );
        let mut random = Counter(7);
        let mut seen = HashSet::new();
        for _ in 0..12 {
            let Next::Candidate(c) = session.next(&mut random).unwrap() else {
                panic!("ended early")
            };
            assert!(seen.insert(c.video_id));
        }
        assert!(matches!(
            session.next(&mut random).unwrap(),
            Next::Exhausted
        ));
        let mut empty = Session::new(BTreeMap::new(), Mode::Pure);
        assert!(matches!(empty.next(&mut random).unwrap(), Next::Exhausted));
    }

    #[test]
    fn a_failing_random_source_fails_the_pick() {
        let s = [source("x", &collection(&one("AAAAAAAAAAA", "")))];
        let mut session = Session::new(
            pool(&s, &Filters::default()),
            Mode::Free {
                balance: Vec::new(),
            },
        );
        assert!(session.next(&mut Broken).is_err());
        assert!(uniform(&mut Broken, 3).is_err());
        assert!(uniform(&mut Counter(1), 0).is_err());
    }

    #[test]
    fn picks_are_uniform() {
        // 6 videos, 60,000 pure picks: each should come up about 10,000
        // times. The bound is loose (about 7 standard deviations), so the
        // test does not flake.
        let ids: Vec<String> = (0..6).map(|i| one(&format!("EXAMPLE{i:04}"), "")).collect();
        let s = [source("x", &collection(&ids.join(",")))];
        let mut session = Session::new(pool(&s, &Filters::default()), Mode::Pure);
        let mut counts: HashMap<String, u32> = HashMap::new();
        let mut random = SystemRandom;
        for _ in 0..60_000 {
            if let Next::Candidate(c) = session.next(&mut random).unwrap() {
                *counts.entry(c.video_id).or_default() += 1;
            }
        }
        assert_eq!(counts.len(), 6);
        assert!(
            counts.values().all(|n| (9_400..=10_600).contains(n)),
            "{counts:?}"
        );
    }

    /// Pearson's chi-square statistic of [counts] against [expected]
    /// chances over [n] picks.
    fn chi_square(counts: &HashMap<String, u32>, expected: &BTreeMap<String, f64>, n: u32) -> f64 {
        expected
            .iter()
            .map(|(id, p)| {
                let e = p * f64::from(n);
                let o = f64::from(*counts.get(id).unwrap_or(&0));
                (o - e) * (o - e) / e
            })
            .sum()
    }

    fn languages_pool() -> Vec<Source> {
        // The user's example: 900 English, 50 Italian, 30 Chinese, 15
        // Polish, 5 other videos.
        let mut entries = Vec::new();
        let mut n = 0;
        for (language, count) in [("en", 900), ("it", 50), ("zh", 30), ("pl", 15), ("eu", 5)] {
            for _ in 0..count {
                let topic = ["nature", "music", "science"][n % 3];
                entries.push(one(
                    &format!("V{n:010}"),
                    &format!(r#","languages":["{language}"],"topics":["{topic}"],"channel_id":"UC{:022}""#, n % 40),
                ));
                n += 1;
            }
        }
        let mut sources = Vec::new();
        for (i, chunk) in entries.chunks(MAX_ENTRIES).enumerate() {
            sources.push(source(&format!("s{i}"), &collection(&chunk.join(","))));
        }
        sources
    }

    #[test]
    fn diverse_wander_gives_each_language_an_equal_chance() {
        let pool = pool(&languages_pool(), &Filters::default());
        let by_language = chances_by(
            &pool,
            &Mode::Diverse,
            HeatWeights::default(),
            Dimension::Language,
        );
        assert_eq!(by_language.len(), 5);
        for chance in by_language.values() {
            assert!((chance - 0.2).abs() < 1e-9, "{by_language:?}");
        }
        let pure = chances_by(
            &pool,
            &Mode::Pure,
            HeatWeights::default(),
            Dimension::Language,
        );
        assert!((pure["en"] - 0.9).abs() < 1e-9);
        let total: f64 = Session::new(pool, Mode::Diverse).chances().values().sum();
        assert!((total - 1.0).abs() < 1e-9);
    }

    #[test]
    fn picks_follow_the_published_chances() {
        // Monte Carlo with the system's random source, checked with a
        // chi-square test per mode. The limit is far in the tail (p < 1e-6
        // for these degrees of freedom), so the test does not flake.
        let sources = languages_pool();
        let pool = pool(&sources, &Filters::default());
        for mode in [
            Mode::Pure,
            Mode::Diverse,
            Mode::Free {
                balance: vec![Dimension::Topic, Dimension::Language],
            },
        ] {
            let session = Session::new(pool.clone(), mode.clone());
            let expected = session.chances();
            // Group by language so every cell expects plenty of picks.
            let mut expected_by: BTreeMap<String, f64> = BTreeMap::new();
            for (id, p) in &expected {
                *expected_by
                    .entry(
                        groups(id, &pool[id], Dimension::Language)
                            .into_iter()
                            .next()
                            .unwrap(),
                    )
                    .or_default() += p;
            }
            let n = 40_000;
            let mut counts: HashMap<String, u32> = HashMap::new();
            let mut random = SystemRandom;
            for _ in 0..n {
                let id = session.strata.ids[session.tree.pick(&mut random).unwrap()].clone();
                let language = groups(&id, &pool[&id], Dimension::Language)
                    .into_iter()
                    .next()
                    .unwrap();
                *counts.entry(language).or_default() += 1;
            }
            let statistic = chi_square(&counts, &expected_by, n);
            assert!(
                statistic < 40.0,
                "{mode:?}: chi-square {statistic}, {counts:?} vs {expected_by:?}"
            );
        }
    }

    #[test]
    fn diverse_wander_comes_to_an_end() {
        let ids: Vec<String> = (0..20)
            .map(|i| {
                one(
                    &format!("EXAMPLE{i:04}"),
                    &format!(
                        r#","languages":["{}"],"topics":["t{}"]"#,
                        ["en", "it"][i % 2],
                        i % 3
                    ),
                )
            })
            .collect();
        let s = [source("x", &collection(&ids.join(",")))];
        let mut session = Session::new(pool(&s, &Filters::default()), Mode::Diverse);
        let mut seen = HashSet::new();
        while let Next::Candidate(c) = session.next(&mut SystemRandom).unwrap() {
            assert!(seen.insert(c.video_id));
        }
        assert_eq!(seen.len(), 20);
    }

    #[test]
    fn a_full_pool_is_quick_to_wander() {
        let tag = |n: usize| {
            format!(
                "{}{}",
                char::from(b'a' + (n / 26) as u8),
                char::from(b'a' + (n % 26) as u8)
            )
        };
        // As many videos as can be loaded, some in two languages, from as
        // many collections as that takes.
        let mut sources = Vec::new();
        for c in 0..(MAX_LOADED / MAX_ENTRIES) {
            let entries: Vec<String> = (0..MAX_ENTRIES)
                .map(|i| {
                    let n = c * MAX_ENTRIES + i;
                    let languages = if n.is_multiple_of(7) {
                        format!(r#""{}","{}""#, tag(n % 30), tag((n + 1) % 30))
                    } else {
                        format!(r#""{}""#, tag(n % 30))
                    };
                    one(
                        &format!("V{n:010}"),
                        &format!(
                            r#","languages":[{languages}],"topics":["t{}"],"channel_id":"UC{:022}""#,
                            n % 11,
                            n % 400
                        ),
                    )
                })
                .collect();
            sources.push(source(&format!("c{c}"), &collection(&entries.join(","))));
        }
        let pool = pool(&sources, &Filters::default());
        assert_eq!(pool.len(), MAX_LOADED);
        for mode in [Mode::Pure, Mode::Diverse] {
            let started = std::time::Instant::now();
            let mut session = Session::new(pool.clone(), mode.clone());
            let built = started.elapsed();
            let mut picks = 0;
            let mut seen = HashSet::new();
            let started = std::time::Instant::now();
            while picks < MAX_LOADED {
                match session.next(&mut SystemRandom).unwrap() {
                    Next::Candidate(c) => {
                        assert!(mode.repeats() || seen.insert(c.video_id));
                        picks += 1;
                    }
                    Next::Exhausted => break,
                }
            }
            let each = started.elapsed() / picks as u32;
            assert_eq!(picks, MAX_LOADED);
            assert!(
                matches!(session.next(&mut SystemRandom).unwrap(), Next::Exhausted)
                    || mode.repeats()
            );
            // Generous bounds: unoptimized test builds on a slow runner.
            assert!(built.as_millis() < 3000, "{mode:?}: built in {built:?}");
            assert!(each.as_micros() < 1000, "{mode:?}: {each:?} a pick");
        }
    }

    #[test]
    fn picks_after_removals_follow_the_published_chances() {
        let ids: Vec<String> = (0..60)
            .map(|i| {
                one(
                    &format!("EXAMPLE{i:04}"),
                    &format!(
                        r#","languages":["{}"],"topics":["t{}"]"#,
                        ["en", "it", "ja", "sw"][i % 4 * (i % 5).min(1)],
                        i % 3
                    ),
                )
            })
            .collect();
        let s = [source("x", &collection(&ids.join(",")))];
        let mut session = Session::new(pool(&s, &Filters::default()), Mode::Diverse);
        for _ in 0..25 {
            session.next(&mut SystemRandom).unwrap();
        }
        let expected = session.chances();
        let n = 60_000;
        let mut counts: HashMap<String, u32> = HashMap::new();
        for _ in 0..n {
            let id = session.strata.ids[session.tree.pick(&mut SystemRandom).unwrap()].clone();
            *counts.entry(id).or_default() += 1;
        }
        assert!(counts.keys().all(|id| expected.contains_key(id)));
        let statistic = chi_square(&counts, &expected, n);
        // 35 cells; the 0.999 quantile of chi-square with 34 degrees is ~65.
        assert!(statistic < 65.0, "chi-square {statistic}");
    }

    #[test]
    fn hidden_videos_never_come() {
        let ids: Vec<String> = (0..10)
            .map(|i| one(&format!("EXAMPLE{i:04}"), r#","languages":["en"]"#))
            .collect();
        let s = [source("x", &collection(&ids.join(",")))];
        for mode in [Mode::Pure, Mode::Diverse] {
            let mut session = Session::new(pool(&s, &Filters::default()), mode);
            for i in 0..9 {
                session.drop_video(&format!("EXAMPLE{i:04}"));
            }
            session.drop_video("EXAMPLE0003");
            session.drop_video("NOTINPOOL00");
            assert_eq!(session.left(), 1);
            for _ in 0..20 {
                match session.next(&mut SystemRandom).unwrap() {
                    Next::Candidate(c) => assert_eq!(c.video_id, "EXAMPLE0009"),
                    Next::Exhausted => break,
                }
            }
            session.drop_video("EXAMPLE0009");
            assert!(matches!(
                session.next(&mut SystemRandom).unwrap(),
                Next::Exhausted
            ));
        }
        // The day's pick passes over what the user hides.
        let first = daily(&s[0], "2026-11-29", "poem", &BTreeSet::new())
            .unwrap()
            .video_id;
        let hidden = BTreeSet::from([first.clone()]);
        let other = daily(&s[0], "2026-11-29", "poem", &hidden)
            .unwrap()
            .video_id;
        assert_ne!(other, first);
        let all: BTreeSet<String> = (0..10).map(|i| format!("EXAMPLE{i:04}")).collect();
        assert!(daily(&s[0], "2026-11-29", "poem", &all).is_none());
    }

    #[test]
    fn the_daily_pick_depends_on_the_date_only() {
        let none = BTreeSet::new();
        let ids: Vec<String> = (0..30)
            .map(|i| one(&format!("EXAMPLE{i:04}"), ""))
            .collect();
        let s = source("poems", &collection(&ids.join(",")));
        let first = daily(&s, "2026-11-29", "poem", &none).unwrap().video_id;
        assert_eq!(
            daily(&s, "2026-11-29", "poem", &none).unwrap().video_id,
            first
        );
        let days: HashSet<String> = (1..=28)
            .map(|d| {
                daily(&s, &format!("2026-02-{d:02}"), "poem", &none)
                    .unwrap()
                    .video_id
            })
            .collect();
        assert!(days.len() > 10);
        // The order entries are listed in does not matter.
        let mut reversed = ids;
        reversed.reverse();
        let r = source("poems", &collection(&reversed.join(",")));
        assert_eq!(
            daily(&r, "2026-11-29", "poem", &none).unwrap().video_id,
            first
        );
    }

    #[test]
    fn the_spread_counts_videos() {
        let text = collection(
            &[
                one(
                    "AAAAAAAAAAA",
                    r#","languages":["it"],"published_at":"2009-01-01""#,
                ),
                one("BBBBBBBBBBB", ""),
            ]
            .join(","),
        );
        let s = [source("x", &text)];
        let spread = spread(&pool(&s, &Filters::default()));
        assert_eq!(spread.videos, 2);
        assert_eq!(spread.languages["it"], 1);
        assert_eq!(spread.languages["und"], 1);
        assert_eq!(spread.decades["2000s"], 1);
        assert_eq!(spread.decades["unknown"], 1);
    }

    #[test]
    fn followed_videos_take_the_channel_facts() {
        let text = r#"{"schema_version":1,"title":"T","author":"A","entries":[],
          "channels":[{"channel_id":"UCabcdefghijklmnopqrstuv","topics":["Walk"],"regions":["jp"]}]}"#;
        let collection = parse(text.as_bytes()).unwrap();
        assert_eq!(
            parse(write(&collection).unwrap().as_bytes()).unwrap(),
            collection
        );
        let followed: BTreeMap<String, Vec<Followed>> = [(
            "UCabcdefghijklmnopqrstuv".to_string(),
            (1..=3)
                .map(|i| Followed {
                    video_id: format!("EXAMPLE000{i}"),
                    title: "W".into(),
                    published_at: None,
                })
                .collect(),
        )]
        .into();
        let merged = with_followed(&collection, &followed, 2);
        assert_eq!(merged.entries.len(), 2);
        assert_eq!(merged.entries[0].topics, ["walk"]);
        assert_eq!(merged.entries[0].regions, ["JP"]);
        assert_eq!(merged.entries[0].channel_id, "UCabcdefghijklmnopqrstuv");
        let twice = r#"{"schema_version":1,"title":"T","author":"A","entries":[],
          "channels":[{"channel_id":"UCabcdefghijklmnopqrstuv"},{"channel_id":"UCabcdefghijklmnopqrstuv"}]}"#;
        assert!(parse(twice.as_bytes()).is_err());
        let bad = r#"{"schema_version":1,"title":"T","author":"A","entries":[],"channels":[{"channel_id":"x"}]}"#;
        assert!(parse(bad.as_bytes()).is_err());
    }

    #[test]
    fn the_built_in_collections_are_valid() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wander");
        let Ok(files) = std::fs::read_dir(&folder) else {
            return;
        };
        let mut ids = HashMap::new();
        for file in files {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "json")
                || path.file_name().is_some_and(|n| n == "schema.json")
            {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let c = parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            for e in &c.entries {
                assert!(
                    !e.topics.is_empty(),
                    "{}: {} has no topic",
                    path.display(),
                    e.video_id
                );
                if let Some(other) = ids.insert(e.video_id.clone(), path.clone()) {
                    panic!(
                        "{} is in {} and {}",
                        e.video_id,
                        other.display(),
                        path.display()
                    );
                }
            }
        }
    }
}
