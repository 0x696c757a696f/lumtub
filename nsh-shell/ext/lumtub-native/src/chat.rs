//! A live chat or chat replay read the way YouTube's website reads it
//! (lib/live_chat_feed.dart `LiveChatFeed`): `next` names the chat, then
//! `live_chat/get_live_chat` (or `get_live_chat_replay`) is followed answer
//! by answer, signed out. The page takes what came in since it last asked.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use lumtub_core::live_chat::{self, Answer, Kind};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::emoji_pictures::ChatPart;
use crate::youtube::{innertube, message, web_headers};

/// The most messages read from one replay.
const MAX_REPLAY_MESSAGES: usize = 200_000;
/// The most messages waiting for the page; older ones go first.
const MAX_WAITING: usize = 5_000;
/// Waits between a live chat's requests, whatever YouTube asks.
const MIN_WAIT_MS: u64 = 1_000;
const MAX_WAIT_MS: u64 = 10_000;
/// Tries of one request before the chat is given up.
const TRIES: u32 = 5;
/// Pages of comments read for the moments they name.
const COMMENT_PAGES: usize = 4;
/// Longest comment line flown, in characters.
const LONGEST_MOMENT: usize = 80;

/// One chat message as the page shows it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ChatLine {
    pub id: String,
    /// `message`, `paidMessage`, `paidSticker`, `membership`, `system` or
    /// `mode`.
    pub kind: String,
    pub text: String,
    pub author: String,
    pub author_id: String,
    pub avatar: String,
    /// Where in a replay it was written, in milliseconds.
    pub offset_ms: Option<f64>,
    /// When a live message was sent, in microseconds since 1970.
    pub sent_usec: Option<f64>,
    /// A Super Chat's or sticker's amount.
    pub amount: String,
    /// Its colour, as ARGB.
    pub color: Option<f64>,
    /// How long a live Super Chat stays pinned over the chat, in seconds.
    pub ticker_seconds: Option<f64>,
    /// The text cut around the emoji drawn as pictures; empty when it has
    /// none.
    pub parts: Vec<ChatPart>,
}

/// What came in since the page last asked.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ChatUpdate {
    pub messages: Vec<ChatLine>,
    /// Messages, and channels' messages, the moderators took down.
    pub removed: Vec<String>,
    pub removed_authors: Vec<String>,
    /// A replay, not a live chat.
    pub replay: bool,
    /// Who may write, when not everyone may.
    pub restricted: Option<String>,
    /// The chat offers Top chat and All messages.
    pub views: bool,
    /// Nothing more comes.
    pub done: bool,
    /// Why the chat could not be read; none when it was.
    pub error: Option<String>,
    /// The video has no public chat.
    pub none: bool,
}

#[derive(Default)]
struct Follow {
    messages: Vec<ChatLine>,
    removed: Vec<String>,
    removed_authors: Vec<String>,
    replay: bool,
    restricted: Option<String>,
    views: bool,
    done: bool,
    error: Option<String>,
    none: bool,
}

struct Open {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<Follow>>,
}

static OPEN: LazyLock<Mutex<HashMap<u32, Open>>> = LazyLock::new(Mutex::default);
static NEXT: AtomicU32 = AtomicU32::new(1);

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Message => "message",
        Kind::PaidMessage => "paidMessage",
        Kind::PaidSticker => "paidSticker",
        Kind::Membership => "membership",
        Kind::System => "system",
        Kind::Mode => "mode",
    }
}

fn line(m: live_chat::Message) -> ChatLine {
    ChatLine {
        parts: crate::emoji_pictures::split(&m.text, &m.emojis),
        id: m.id,
        kind: kind(m.kind).to_owned(),
        text: m.text,
        author: m.author,
        author_id: m.author_channel_id.unwrap_or_default(),
        avatar: m.author_avatar.unwrap_or_default(),
        offset_ms: m.offset_ms.map(|o| o as f64),
        sent_usec: m.timestamp_usec.map(|t| t as f64),
        amount: m.amount.unwrap_or_default(),
        color: m.color.map(f64::from),
        ticker_seconds: m.ticker_seconds.map(f64::from),
    }
}

/// Posts [body] to [endpoint] as the website, with the visitor id YouTube
/// gave, and reads the answer.
async fn post(endpoint: &str, visitor: &mut Option<String>, body: Value) -> Result<Answer, String> {
    let mut headers = web_headers();
    if let Some(v) = visitor.as_deref() {
        headers.push(("X-Goog-Visitor-Id".to_owned(), v.to_owned()));
    }
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": crate::search::CLIENT_VERSION,
        "hl": "en",
    });
    if let Some(v) = visitor.as_deref() {
        client["visitorData"] = json!(v);
    }
    let mut request = json!({"context": {"client": client}});
    if let (Some(into), Value::Object(fields)) = (request.as_object_mut(), body) {
        into.extend(fields);
    }
    let answer = live_chat::answer(&innertube(endpoint, &headers, &request).await?);
    if answer.visitor.is_some() {
        visitor.clone_from(&answer.visitor);
    }
    Ok(answer)
}

/// [post], tried again a few times, waiting longer each time.
async fn post_trying(
    endpoint: &str,
    visitor: &mut Option<String>,
    body: &Value,
    stop: &AtomicBool,
) -> Result<Answer, String> {
    let mut attempt = 1;
    loop {
        match post(endpoint, visitor, body.clone()).await {
            Ok(answer) => return Ok(answer),
            Err(e) if attempt >= TRIES || stop.load(Ordering::Relaxed) => return Err(e),
            Err(_) => {
                tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                attempt += 1;
            }
        }
    }
}

/// Follows video [id]'s chat into [state] until [stop] or its end.
async fn follow(id: String, all: bool, stop: Arc<AtomicBool>, state: Arc<Mutex<Follow>>) {
    let with =
        |f: &mut dyn FnMut(&mut Follow)| f(&mut state.lock().expect("lock poisoned by a panic"));
    let mut visitor = None;
    let result: Result<(), String> = async {
        let opened = post("next", &mut visitor, json!({"videoId": id})).await?;
        let Some(start) = opened.start.clone() else {
            with(&mut |f| f.none = true);
            return Ok(());
        };
        let replay = opened.replay;
        let endpoint = if replay {
            "live_chat/get_live_chat_replay"
        } else {
            "live_chat/get_live_chat"
        };
        let ask = |continuation: &str, offset: i64| {
            let mut body = json!({"continuation": continuation});
            if replay {
                body["currentPlayerState"] =
                    json!({"playerOffsetMs": (offset - 5000).max(0).to_string()});
            }
            body
        };
        let mut answer = post(endpoint, &mut visitor, ask(&start, 0)).await?;
        let restricted = answer.restricted.clone();
        let views = if answer.views.is_empty() {
            opened.views
        } else {
            std::mem::take(&mut answer.views)
        };
        // Top chat first, every message second, as yt-dlp reads them too.
        let want = usize::from(all);
        if views.len() >= 2 && !views[want].selected {
            answer = post(endpoint, &mut visitor, ask(&views[want].continuation, 0)).await?;
        }
        with(&mut |f| {
            f.replay = replay;
            f.views = views.len() >= 2;
        });
        let (mut count, mut offset) = (0usize, 0i64);
        let (mut last, mut repeats) = (None::<String>, 0);
        while !stop.load(Ordering::Relaxed) {
            count += answer.messages.len();
            let empty = answer.messages.is_empty();
            for m in &answer.messages {
                offset = offset.max(m.offset_ms.unwrap_or(0));
            }
            let messages: Vec<ChatLine> = std::mem::take(&mut answer.messages)
                .into_iter()
                .map(line)
                .collect();
            let removed = std::mem::take(&mut answer.removed);
            let authors = std::mem::take(&mut answer.removed_authors);
            let restricted = answer.restricted.clone().or_else(|| restricted.clone());
            with(&mut |f| {
                f.messages.extend(messages.iter().cloned());
                let over = f.messages.len().saturating_sub(MAX_WAITING);
                f.messages.drain(..over);
                f.removed.extend(removed.iter().cloned());
                f.removed_authors.extend(authors.iter().cloned());
                f.restricted.clone_from(&restricted);
            });
            let Some(next) = answer.next.clone() else {
                break;
            };
            if replay && count >= MAX_REPLAY_MESSAGES {
                break;
            }
            // The same request answered without anything new, again and
            // again: the chat is not moving on.
            repeats = if last.as_deref() == Some(next.as_str()) && empty {
                repeats + 1
            } else {
                0
            };
            if repeats >= 3 {
                break;
            }
            last = Some(next.clone());
            if !replay {
                let wait = answer
                    .timeout_ms
                    .unwrap_or(5000)
                    .clamp(MIN_WAIT_MS, MAX_WAIT_MS);
                tokio::time::sleep(Duration::from_millis(wait)).await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
            }
            answer = post_trying(endpoint, &mut visitor, &ask(&next, offset), &stop).await?;
        }
        Ok(())
    }
    .await;
    with(&mut |f| {
        f.done = true;
        if let Err(e) = &result {
            f.error = Some(e.clone());
        }
    });
}

/// Live chats and chat replays.
#[module]
pub struct Chat;

#[module]
impl Chat {
    /// Starts reading video [id]'s chat, every message with [all], else
    /// Top chat; the number to ask [take] and [close] with.
    pub fn open(id: String, all: bool) -> Result<f64, String> {
        if !crate::search::is_video_id(&id) {
            return Err(message("That is not a YouTube video.", &[]));
        }
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(Follow::default()));
        lumtub_core::http::runtime().spawn(follow(id, all, stop.clone(), state.clone()));
        OPEN.lock()
            .expect("lock poisoned by a panic")
            .insert(number, Open { stop, state });
        Ok(f64::from(number))
    }

    /// What chat [number] brought since the last call.
    pub fn take(number: f64) -> ChatUpdate {
        let open = OPEN.lock().expect("lock poisoned by a panic");
        let Some(open) = open.get(&(number as u32)) else {
            return ChatUpdate {
                messages: Vec::new(),
                removed: Vec::new(),
                removed_authors: Vec::new(),
                replay: false,
                restricted: None,
                views: false,
                done: true,
                error: None,
                none: false,
            };
        };
        let mut f = open.state.lock().expect("lock poisoned by a panic");
        ChatUpdate {
            messages: std::mem::take(&mut f.messages),
            removed: std::mem::take(&mut f.removed),
            removed_authors: std::mem::take(&mut f.removed_authors),
            replay: f.replay,
            restricted: f.restricted.clone(),
            views: f.views,
            done: f.done,
            error: f.error.clone(),
            none: f.none,
        }
    }

    /// The lines of video [id]'s first comments that name a moment of it,
    /// as bullet chat flying at that moment, for a video [seconds] long
    /// (0 when unknown) without a chat (lib/comment_danmaku.dart).
    pub async fn moments(
        id: String,
        seconds: f64,
        language: String,
    ) -> Result<Vec<ChatLine>, String> {
        let mut read = Vec::new();
        let mut page = crate::youtube::YouTube::comments(id, false, language.clone()).await?;
        for i in 0..COMMENT_PAGES {
            read.append(&mut page.comments);
            let Some(next) = page.continuation.take().filter(|_| i + 1 < COMMENT_PAGES) else {
                break;
            };
            match crate::youtube::YouTube::more_comments(next, false, language.clone()).await {
                Ok(more) => page = more,
                Err(_) => break,
            }
        }
        Ok(timed_comments(&read, seconds))
    }

    /// Stops reading chat [number].
    pub fn close(number: f64) {
        if let Some(open) = OPEN
            .lock()
            .expect("lock poisoned by a panic")
            .remove(&(number as u32))
        {
            open.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Where the first moment of [line] (`1:23` or `1:02:03`, not inside a
/// longer run of digits, colons or a decimal point) starts and ends, and
/// the seconds it names; none when its first is no real time (`25:99`).
fn moment(line: &str) -> Option<(usize, usize, f64)> {
    let b = line.as_bytes();
    let digits = |at: usize, len: usize| {
        at + len <= b.len() && b[at..at + len].iter().all(u8::is_ascii_digit)
    };
    let number = |at: usize, len: usize| line[at..at + len].parse::<u32>().unwrap_or(0);
    for start in 0..b.len() {
        if !b[start].is_ascii_digit()
            || (start > 0 && matches!(b[start - 1], b'0'..=b'9' | b':' | b'.'))
        {
            continue;
        }
        let ends = |end: usize| end >= b.len() || !matches!(b[end], b'0'..=b'9' | b':');
        let shapes = [(2, 2), (2, 1), (1, 2), (1, 1), (0, 2), (0, 1)];
        for (h, m) in shapes {
            let at = if h == 0 { start } else { start + h + 1 };
            if h > 0 && !(digits(start, h) && b.get(start + h) == Some(&b':')) {
                continue;
            }
            if !(digits(at, m) && b.get(at + m) == Some(&b':') && digits(at + m + 1, 2)) {
                continue;
            }
            let end = at + m + 3;
            if !ends(end) {
                continue;
            }
            let (hours, minutes, secs) = (
                if h == 0 { 0 } else { number(start, h) },
                number(at, m),
                number(at + m + 1, 2),
            );
            if secs >= 60 || (h > 0 && minutes >= 60) {
                return None;
            }
            return Some((start, end, f64::from(hours * 3600 + minutes * 60 + secs)));
        }
    }
    None
}

/// The lines of [comments] that name a moment, as `timedComments`: a line
/// starting with its moment flies without it; a comment naming more than
/// three moments is a list of chapters and is left out, as is a moment
/// past [length] seconds.
fn timed_comments(comments: &[crate::comments::CommentRow], length: f64) -> Vec<ChatLine> {
    let lead = |c: char| c.is_whitespace() || "-–—:|·•.)]".contains(c);
    let mut found = Vec::new();
    for comment in comments {
        let mut lines = Vec::new();
        for line in comment.text.split('\n') {
            let Some((start, end, at)) = moment(line) else {
                continue;
            };
            if length > 0.0 && at > length {
                continue;
            }
            let mut text = if line[..start].trim().is_empty() {
                line[end..].trim_start_matches(lead).trim().to_owned()
            } else {
                line.trim().to_owned()
            };
            if text.is_empty() {
                continue;
            }
            if text.chars().count() > LONGEST_MOMENT {
                text = text.chars().take(LONGEST_MOMENT - 1).chain(['…']).collect();
            }
            lines.push((at, text));
        }
        if lines.is_empty() || lines.len() > 3 {
            continue;
        }
        for (i, (at, text)) in lines.into_iter().enumerate() {
            found.push(ChatLine {
                id: format!("comment:{}:{i}", comment.id),
                kind: "message".to_owned(),
                text,
                author: comment.author.clone(),
                author_id: String::new(),
                avatar: comment.avatar.clone(),
                offset_ms: Some(at * 1000.0),
                sent_usec: None,
                amount: String::new(),
                color: None,
                ticker_seconds: None,
                parts: Vec::new(),
            });
        }
    }
    found.sort_by(|a, b| {
        a.offset_ms
            .partial_cmp(&b.offset_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_moments_as_the_flutter_app() {
        assert_eq!(moment("1:23 the best"), Some((0, 4, 83.0)));
        assert_eq!(moment("at 1:02:03!"), Some((3, 10, 3723.0)));
        assert_eq!(moment("123:45"), None);
        assert_eq!(moment("1.2:30"), None);
        assert_eq!(moment("25:99 no"), None);
        assert_eq!(moment("1:234"), None);
        let row = |id: &str, text: &str| crate::comments::CommentRow {
            id: id.into(),
            author: "a".into(),
            text: text.into(),
            avatar: String::new(),
            published: String::new(),
            likes: String::new(),
            replies: 0.0,
            replies_token: None,
            pinned: false,
            hearted: false,
            by_uploader: false,
            reply_params: None,
        };
        let lines = timed_comments(
            &[
                row("x", "2:00 - the drop\nlol at 0:30 here"),
                row("y", "0:00 a\n1:00 b\n2:00 c\n3:00 d"),
                row("z", "9:00 too late"),
            ],
            300.0,
        );
        let texts: Vec<_> = lines
            .iter()
            .map(|l| (l.offset_ms, l.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                (Some(30_000.0), "lol at 0:30 here"),
                (Some(120_000.0), "the drop")
            ]
        );
    }
}
