//! A live chat or chat replay read the way YouTube's website reads it
//! (lib/live_chat_feed.dart `LiveChatFeed`): `next` names the chat, then
//! `live_chat/get_live_chat` (or `get_live_chat_replay`) is followed answer
//! by answer, signed out. The page takes what came in since it last asked.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_extractor::live_chat::{self, Answer, Kind};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::emoji_pictures::ChatPart;
use crate::web_session::{accept_language, youtube_hl};
use crate::youtube::{innertube, message, web_headers};
use crate::{proxy, ytdlp};

/// The most messages read from one replay.
const MAX_REPLAY_MESSAGES: usize = 200_000;
/// The most messages waiting for the page; older ones go first.
const MAX_WAITING: usize = 5_000;
/// The most messages of a live chat the page keeps; a replay keeps all.
const MAX_LIVE: usize = 2_000;
/// The ids of a replay remembered to drop what comes again; a live chat
/// remembers twice what the page keeps.
const SEEN_REPLAY: usize = 20_000;
/// The most Super Chats pinned over a live chat.
const MAX_PINNED: usize = 50;
/// Waits between a live chat's requests, whatever YouTube asks.
const MIN_WAIT_MS: u64 = 1_000;
const MAX_WAIT_MS: u64 = 10_000;
/// Tries of one request before the chat is given up.
const TRIES: u32 = 5;
/// Pages of comments read for the moments they name.
const COMMENT_PAGES: usize = 4;
/// Longest comment line flown, in characters.
const LONGEST_MOMENT: usize = 80;
/// How often, and how much at once, yt-dlp's chat file is read.
const TAIL_EVERY: Duration = Duration::from_millis(400);
const TAIL_READ: u64 = 1 << 20;
/// Tries of deleting that file, [TAIL_EVERY] apart.
const DELETE_TRIES: u32 = 12;
/// A chat line is a few kilobytes; one longer than this is skipped.
const MAX_LINE: usize = 16 << 20;
/// The longest yt-dlp follows a live chat.
const LONGEST_RUN: Duration = Duration::from_secs(12 * 60 * 60);
/// A replay that brings nothing for this long is taken as hung.
const REPLAY_QUIET: Duration = Duration::from_secs(2 * 60);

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
    /// The picture of a paid sticker; empty for anything else.
    pub sticker: String,
    /// The text cut around the emoji drawn as pictures; empty when it has
    /// none.
    pub parts: Vec<ChatPart>,
}

/// A Super Chat pinned until a time, in milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Pinned {
    pub line: ChatLine,
    pub until: f64,
}

/// The lines one page of comments gives, and where the next one is.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Moments {
    pub lines: Vec<ChatLine>,
    /// What [Chat::moments] takes for the next page; empty after the last.
    pub more: String,
}

/// What came in since the page last asked.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ChatUpdate {
    pub messages: Vec<ChatLine>,
    /// The places the moderators took down, in the messages the page keeps
    /// followed by [ChatUpdate::messages].
    pub gone: Vec<f64>,
    /// How many of the oldest to drop after those.
    pub dropped: f64,
    /// The pinned Super Chats changed to [ChatUpdate::pinned].
    pub repinned: bool,
    /// Newest first.
    pub pinned: Vec<Pinned>,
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
    /// The chat answered, if only with nothing.
    pub answered: bool,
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
    answered: bool,
    /// A message came in.
    received: bool,
    /// The ids taken, the oldest first: an answer may bring one again.
    seen: HashSet<String>,
    seen_order: VecDeque<String>,
    /// How many different messages came in.
    total: usize,
}

struct Open {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<Follow>>,
    shown: Shown,
}

/// What the page keeps of a chat.
#[derive(Default)]
struct Shown {
    /// Each message's id and author.
    messages: VecDeque<(String, String)>,
    pinned: Vec<Pinned>,
}

impl Shown {
    /// Adds `update`'s messages and takes down `removed` and `authors`,
    /// saying in `update` what the page has to do the same, at `now`.
    fn take(&mut self, update: &mut ChatUpdate, removed: &[String], authors: &[String], now: f64) {
        if update.messages.is_empty() && removed.is_empty() && authors.is_empty() {
            return;
        }
        let gone: HashSet<&str> = removed.iter().map(String::as_str).collect();
        let gone_authors: HashSet<&str> = authors.iter().map(String::as_str).collect();
        let kept = |id: &str, author: &str| !gone.contains(id) && !gone_authors.contains(author);
        if !gone.is_empty() || !gone_authors.is_empty() {
            let mut at = 0;
            self.messages.retain(|(id, author)| {
                let keep = kept(id, author);
                if !keep {
                    update.gone.push(f64::from(at));
                }
                at += 1;
                keep
            });
        }
        let held = self.messages.len() + update.gone.len();
        for (at, m) in update.messages.iter().enumerate() {
            if kept(&m.id, &m.author_id) {
                self.messages.push_back((m.id.clone(), m.author_id.clone()));
            } else {
                update.gone.push((held + at) as f64);
            }
        }
        if update.replay {
            return;
        }
        let over = self.messages.len().saturating_sub(MAX_LIVE);
        self.messages.drain(..over);
        update.dropped = over as f64;
        let new = update.messages.iter().rev().filter_map(|m| {
            let seconds = m.ticker_seconds?;
            kept(&m.id, &m.author_id).then(|| Pinned {
                line: m.clone(),
                until: now + seconds * 1000.0,
            })
        });
        let pinned: Vec<Pinned> = new
            .chain(
                std::mem::take(&mut self.pinned)
                    .into_iter()
                    .filter(|p| p.until > now && kept(&p.line.id, &p.line.author_id)),
            )
            .take(MAX_PINNED)
            .collect();
        self.pinned = pinned;
        update.repinned = true;
        update.pinned.clone_from(&self.pinned);
    }
}

fn nothing() -> ChatUpdate {
    ChatUpdate {
        messages: Vec::new(),
        gone: Vec::new(),
        dropped: 0.0,
        repinned: false,
        pinned: Vec::new(),
        replay: false,
        restricted: None,
        views: false,
        done: true,
        error: None,
        none: false,
        answered: false,
    }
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
        sticker: m.sticker_url.unwrap_or_default(),
    }
}

/// Posts [body] to [endpoint] as the website, with the visitor id YouTube
/// gave, and reads the answer.
async fn post(
    endpoint: &str,
    language: &str,
    visitor: &mut Option<String>,
    body: Value,
) -> Result<Answer, String> {
    // What YouTube writes into a chat itself comes in this language.
    let mut headers = web_headers();
    for (name, value) in &mut headers {
        if name == "Accept-Language" {
            *value = accept_language(language);
        }
    }
    if let Some(v) = visitor.as_deref() {
        headers.push(("X-Goog-Visitor-Id".to_owned(), v.to_owned()));
    }
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": crate::search::CLIENT_VERSION,
        "hl": youtube_hl(language),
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
    language: &str,
    visitor: &mut Option<String>,
    body: &Value,
    stop: &AtomicBool,
) -> Result<Answer, String> {
    let mut attempt = 1;
    loop {
        match post(endpoint, language, visitor, body.clone()).await {
            Ok(answer) => return Ok(answer),
            Err(e) if attempt >= TRIES || stop.load(Ordering::Relaxed) => return Err(e),
            Err(_) => {
                tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                attempt += 1;
            }
        }
    }
}

impl Follow {
    /// Adds [messages] for the page, the oldest going first past the cap.
    fn add(&mut self, messages: &[ChatLine]) {
        self.received |= !messages.is_empty();
        let cap = if self.replay {
            SEEN_REPLAY
        } else {
            2 * MAX_LIVE
        };
        for m in messages {
            if !m.id.is_empty() {
                if !self.seen.insert(m.id.clone()) {
                    continue;
                }
                self.seen_order.push_back(m.id.clone());
                if self.seen_order.len() > cap
                    && let Some(old) = self.seen_order.pop_front()
                {
                    self.seen.remove(&old);
                }
            }
            self.messages.push(m.clone());
            self.total += 1;
        }
        let over = self.messages.len().saturating_sub(MAX_WAITING);
        self.messages.drain(..over);
    }
}

/// The new whole lines of a file another program is writing.
#[derive(Default)]
struct Tail {
    offset: u64,
    pending: Vec<u8>,
    /// Inside a line too long to keep.
    skipping: bool,
}

impl Tail {
    /// The next lines of [path], at most about [TAIL_READ] bytes of them at
    /// a time, the last one whole or not with [all]; and whether anything
    /// was read.
    fn read(&mut self, path: &Path, all: bool) -> (String, bool) {
        let mut piece = Vec::new();
        if let Ok(mut file) = std::fs::File::open(path)
            && file.seek(SeekFrom::Start(self.offset)).is_ok()
        {
            let _ = file.take(TAIL_READ).read_to_end(&mut piece);
        }
        let read = !piece.is_empty();
        self.offset += piece.len() as u64;
        let mut rest = piece.as_slice();
        if self.skipping {
            let end = rest.iter().position(|b| *b == b'\n');
            rest = end.map_or(&[], |end| &rest[end + 1..]);
            // Only the line's end ends the skip: a poll that reads nothing
            // says nothing about it.
            self.skipping &= end.is_none();
        }
        self.pending.extend_from_slice(rest);
        let end = if all && !read {
            self.pending.len()
        } else {
            self.pending
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |at| at + 1)
        };
        let lines = String::from_utf8_lossy(&self.pending[..end]).into_owned();
        self.pending.drain(..end);
        if self.pending.len() > MAX_LINE {
            self.pending.clear();
            self.skipping = true;
        }
        (lines, read)
    }
}

/// Reads video [id]'s chat into [state] through yt-dlp, which appends each
/// message to a file as it gets it (lib/live_chat_repository.dart).
async fn through_ytdlp(id: &str, stop: &AtomicBool, state: &Mutex<Follow>) -> Result<(), String> {
    let tools = ytdlp::tools().await?;
    let route = proxy::route().await;
    let runs = tools.cache.with_file_name("chat-run");
    // What an earlier start left: its numbers come again in this one.
    static CLEARED: Once = Once::new();
    CLEARED.call_once(|| {
        let _ = std::fs::remove_dir_all(&runs);
    });
    let folder = runs.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    std::fs::create_dir_all(&folder).map_err(|e| e.kind().to_string())?;
    let mut command = tools.command(route.ytdlp.as_deref());
    command.args([
        "--quiet",
        "--no-warnings",
        "--no-progress",
        "--skip-download",
    ]);
    command.args(["--no-playlist", "--write-subs", "--no-part"]);
    command.args(["--sub-langs", "live_chat", "--sub-format", "json"]);
    command.arg("--cache-dir").arg(&tools.cache);
    if let Some(deno) = tools.deno.as_deref() {
        command
            .arg("--js-runtimes")
            .arg(format!("deno:{}", deno.display()));
    }
    command.arg("--output").arg(folder.join("%(id)s.%(ext)s"));
    command
        .arg("--")
        .arg(format!("https://www.youtube.com/watch?v={id}"));
    let file = folder.join(format!("{id}.live_chat.json"));
    let mut run = Box::pin(ytdlp::output(command, LONGEST_RUN));
    let (mut tail, mut ended, mut count) = (Tail::default(), None, 0);
    let (mut replay, mut heard) = (false, Instant::now());
    while !stop.load(Ordering::Relaxed) && count < MAX_REPLAY_MESSAGES {
        let wait = tokio::time::sleep(TAIL_EVERY);
        if ended.is_none() {
            tokio::select! {
                done = &mut run => ended = Some(done),
                () = wait => {}
            }
        } else {
            wait.await;
        }
        let (lines, read) = tail.read(&file, ended.is_some());
        let messages: Vec<ChatLine> = live_chat::lines(&lines).into_iter().map(line).collect();
        count += messages.len();
        if !messages.is_empty() {
            let mut f = state.lock().expect("lock poisoned by a panic");
            if !f.received {
                f.replay =
                    !lines.contains(r#""isLive":true"#) && !lines.contains(r#""isLive": true"#);
            }
            replay = f.replay;
            f.add(&messages);
            heard = Instant::now();
        }
        if ended.is_some() && !read && lines.is_empty() {
            break;
        }
        if replay && heard.elapsed() > REPLAY_QUIET {
            crate::app_warn!("the chat replay brought nothing more and is ended");
            break;
        }
    }
    // Stops yt-dlp if it still runs; Windows deletes its file only once it
    // is gone.
    drop(run);
    for _ in 0..DELETE_TRIES {
        match std::fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                tokio::time::sleep(TAIL_EVERY).await;
            }
            _ => break,
        }
    }
    let received = count > 0;
    match ended {
        Some(Err(e)) if !received => Err(e),
        Some(Ok((status, _, _))) if !status.success() && !received => Err("yt-dlp".to_owned()),
        _ => {
            if !received {
                state.lock().expect("lock poisoned by a panic").none = true;
            }
            Ok(())
        }
    }
}

/// Follows video [id]'s chat into [state] until [stop] or its end.
async fn follow(
    id: String,
    all: bool,
    language: String,
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<Follow>>,
) {
    let with =
        |f: &mut dyn FnMut(&mut Follow)| f(&mut state.lock().expect("lock poisoned by a panic"));
    let mut visitor = None;
    let result: Result<(), String> = async {
        let opened = post("next", &language, &mut visitor, json!({"videoId": id})).await?;
        let Some(start) = opened.start.clone() else {
            with(&mut |f| f.none = true);
            return Ok(());
        };
        let replay = opened.replay;
        crate::app_info!(
            "chat: reading the chat of {id} ({}, {})",
            if replay { "replay" } else { "live" },
            if all { "all messages" } else { "top chat" }
        );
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
        let mut answer = post(endpoint, &language, &mut visitor, ask(&start, 0)).await?;
        let restricted = answer.restricted.clone();
        let views = if answer.views.is_empty() {
            opened.views
        } else {
            std::mem::take(&mut answer.views)
        };
        // Top chat first, every message second, as yt-dlp reads them too.
        let want = usize::from(all);
        if views.len() >= 2 && !views[want].selected {
            answer = post(
                endpoint,
                &language,
                &mut visitor,
                ask(&views[want].continuation, 0),
            )
            .await?;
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
                f.answered = true;
                f.add(&messages);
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
            answer = post_trying(
                endpoint,
                &language,
                &mut visitor,
                &ask(&next, offset),
                &stop,
            )
            .await?;
        }
        Ok(())
    }
    .await;
    let unread = result.is_err() && {
        let f = state.lock().expect("lock poisoned by a panic");
        !f.received
    };
    // The website's way failed before anything came: yt-dlp's.
    let result = match result {
        Err(e) if unread && !stop.load(Ordering::Relaxed) => {
            crate::app_warn!("chat: not read directly; reading it through yt-dlp");
            through_ytdlp(&id, &stop, &state).await.map_err(|_| e)
        }
        result => result,
    };
    with(&mut |f| {
        f.done = true;
        match &result {
            Err(e) => {
                crate::app_warn!("chat: the chat of {id} stopped: {e}");
                f.error = Some(e.clone());
            }
            Ok(()) if f.replay && !stop.load(Ordering::Relaxed) => {
                crate::app_info!("chat: replay of {id}: {} messages", f.total);
            }
            Ok(()) => {}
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
    pub fn open(id: String, all: bool, language: String) -> Result<f64, String> {
        if !crate::search::is_video_id(&id) {
            return Err(message("This video isn't available", &[]));
        }
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(Follow::default()));
        lumtub_net::http::runtime().spawn(follow(id, all, language, stop.clone(), state.clone()));
        OPEN.lock().expect("lock poisoned by a panic").insert(
            number,
            Open {
                stop,
                state,
                shown: Shown::default(),
            },
        );
        Ok(f64::from(number))
    }

    /// What chat [number] brought since the last call.
    pub fn take(number: f64) -> ChatUpdate {
        let mut open = OPEN.lock().expect("lock poisoned by a panic");
        let Some(open) = open.get_mut(&(number as u32)) else {
            return nothing();
        };
        let mut f = open.state.lock().expect("lock poisoned by a panic");
        let removed = std::mem::take(&mut f.removed);
        let authors = std::mem::take(&mut f.removed_authors);
        let mut update = ChatUpdate {
            messages: std::mem::take(&mut f.messages),
            replay: f.replay,
            restricted: f.restricted.clone(),
            views: f.views,
            done: f.done,
            error: f.error.clone(),
            none: f.none,
            answered: f.answered,
            ..nothing()
        };
        drop(f);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as f64;
        open.shown.take(&mut update, &removed, &authors, now);
        update
    }

    /// The lines of a page of video [id]'s first comments that name a moment
    /// of it, as bullet chat flying at that moment, for a video [seconds]
    /// long (0 when unknown) without a chat (lib/comment_danmaku.dart).
    /// [more] is the last page's [Moments::more], empty for the first.
    pub async fn moments(
        id: String,
        seconds: f64,
        language: String,
        more: String,
    ) -> Result<Moments, String> {
        // `<pages read>:<YouTube's own mark>`.
        let (read, page) = match more.split_once(':') {
            Some((read, next)) => (
                read.parse().unwrap_or(COMMENT_PAGES),
                crate::youtube::YouTube::more_comments(next.to_owned(), false, language).await?,
            ),
            None => (
                0,
                crate::youtube::YouTube::comments(id, false, language).await?,
            ),
        };
        Ok(Moments {
            lines: timed_comments(&page.comments, seconds),
            more: page
                .continuation
                .filter(|_| read + 1 < COMMENT_PAGES)
                .map(|next| format!("{}:{next}", read + 1))
                .unwrap_or_default(),
        })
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
        let emojis: BTreeMap<String, String> = comment
            .emojis
            .iter()
            .map(|e| (e.text.clone(), e.picture.clone()))
            .collect();
        for (i, (at, text)) in lines.into_iter().enumerate() {
            found.push(ChatLine {
                parts: crate::emoji_pictures::split(&text, &emojis),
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
                sticker: String::new(),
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

    fn said(id: usize, author: &str, pinned: Option<f64>) -> ChatLine {
        ChatLine {
            id: id.to_string(),
            kind: "message".into(),
            text: String::new(),
            author: String::new(),
            author_id: author.into(),
            avatar: String::new(),
            offset_ms: None,
            sent_usec: None,
            amount: String::new(),
            color: None,
            ticker_seconds: pinned,
            sticker: String::new(),
            parts: Vec::new(),
        }
    }

    fn update(replay: bool, messages: Vec<ChatLine>) -> ChatUpdate {
        ChatUpdate {
            messages,
            replay,
            ..nothing()
        }
    }

    #[test]
    fn removals_and_the_live_limit_name_places() {
        let mut shown = Shown::default();
        let mut first = update(false, vec![said(0, "a", Some(10.0)), said(1, "b", None)]);
        shown.take(&mut first, &[], &[], 0.0);
        assert_eq!((first.gone.len(), first.pinned.len()), (0, 1));
        let mut next = update(false, vec![said(2, "c", Some(1.0)), said(3, "c", None)]);
        shown.take(&mut next, &["3".into()], &["a".into()], 500.0);
        assert_eq!(next.gone, [0.0, 3.0]);
        assert_eq!(next.pinned.len(), 1);
        assert_eq!(next.pinned[0].line.id, "2");
        let mut later = update(false, vec![said(4, "d", None)]);
        shown.take(&mut later, &[], &[], 2000.0);
        assert!(later.repinned && later.pinned.is_empty());
        let mut many = update(
            false,
            (5..MAX_LIVE + 5).map(|n| said(n, "e", None)).collect(),
        );
        shown.take(&mut many, &[], &[], 0.0);
        assert_eq!(many.dropped, 3.0);
        assert_eq!(shown.messages.len(), MAX_LIVE);
        let mut replay = update(true, vec![said(0, "a", None)]);
        shown.take(&mut replay, &[], &[], 0.0);
        assert_eq!((replay.dropped, replay.repinned), (0.0, false));
    }

    #[test]
    fn a_message_that_comes_again_is_taken_once() {
        let mut follow = Follow::default();
        follow.add(&[said(1, "a", None), said(2, "b", None)]);
        follow.add(&[said(2, "b", None), said(3, "c", None)]);
        let ids: Vec<&str> = follow.messages.iter().map(|m| m.id.as_str()).collect();
        assert_eq!((ids, follow.total), (vec!["1", "2", "3"], 3));
        let many: Vec<ChatLine> = (10..10 + 2 * MAX_LIVE)
            .map(|n| said(n, "d", None))
            .collect();
        follow.add(&many);
        assert_eq!(follow.seen.len(), 2 * MAX_LIVE);
        assert_eq!(follow.seen_order.len(), 2 * MAX_LIVE);
    }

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
            emojis: Vec::new(),
            avatar: String::new(),
            channel_id: String::new(),
            heart_avatar: String::new(),
            heart_tooltip: String::new(),
            published: String::new(),
            likes: String::new(),
            replies: 0.0,
            replies_token: None,
            pinned: false,
            hearted: false,
            by_uploader: false,
            reply_params: None,
            rating: None,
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

    #[test]
    fn a_written_file_is_read_line_by_line() {
        let path = std::env::temp_dir().join(format!("lumtub-tail-{}", std::process::id()));
        std::fs::write(&path, "one\ntw").unwrap();
        let mut tail = Tail::default();
        assert_eq!(tail.read(&path, false).0, "one\n");
        std::fs::write(&path, "one\ntwo").unwrap();
        assert_eq!(tail.read(&path, false), (String::new(), true));
        assert_eq!(tail.read(&path, true), ("two".to_owned(), false));
        // The end of a line too long to keep may be the last thing read:
        // the line after it is whole.
        let mut tail = Tail {
            skipping: true,
            ..Tail::default()
        };
        for (written, lines) in [("x", ""), ("xx\n", ""), ("xx\nnext\n", "next\n")] {
            std::fs::write(&path, written).unwrap();
            assert_eq!(tail.read(&path, false), (lines.to_owned(), true));
        }
        // A poll that finds nothing new leaves the rest of that line out.
        let mut tail = Tail {
            skipping: true,
            ..Tail::default()
        };
        std::fs::write(&path, "x").unwrap();
        assert_eq!(tail.read(&path, false), (String::new(), true));
        assert_eq!(tail.read(&path, false), (String::new(), false));
        std::fs::write(&path, "xrest\nnext\n").unwrap();
        assert_eq!(tail.read(&path, false), ("next\n".to_owned(), true));
        let _ = std::fs::remove_file(&path);
    }
}
