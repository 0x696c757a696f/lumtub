//! The candidates for a list of videos at the learner's level
//! (lib/app/level_video_actions.dart, `VideoRepository.searchMix`,
//! `searchAndChannels`): several searches, and for graded listening the
//! uploads of the seed channels (assets/learning/seed_channels.json), taken
//! a few at a time from each in turn, one step after another when a step
//! runs out. Each source is read page by page, at most [PAGES] pages, and
//! up to [AT_ONCE] pages are asked at once.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{LazyLock, Mutex};

use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::channel;
use crate::search::{self, Filters, SearchPage, VideoSummary};
use crate::youtube::{innertube, web_headers};

/// Videos taken from one source before the next gets its turn.
const RUN: usize = 3;
/// Pages asked at once.
const AT_ONCE: usize = 4;
/// The most pages read of one source.
const PAGES: usize = 10;
/// The most seed channel handles resolved to channel ids this run.
const HANDLES_KEPT: usize = 500;

/// Where a source reads its videos.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Source {
    /// A search for these words.
    Search(String),
    /// The uploads of a channel: its id when known, else its handle.
    Channel { handle: String, id: Option<String> },
}

/// One source, read page by page.
struct Feed {
    source: Source,
    buffer: VecDeque<VideoSummary>,
    next: Option<String>,
    pages: usize,
    done: bool,
}

/// How the listing asks YouTube: the language and country it is shown in,
/// and the language counts are written in.
#[derive(Debug, Clone)]
pub(crate) struct Ask {
    pub hl: String,
    pub gl: Option<String>,
    pub counts: String,
}

/// The sources of each step; [Listing::next] reads them in turn.
pub(crate) struct Listing {
    steps: Vec<Vec<Feed>>,
    at: usize,
    ask: Ask,
    seen: HashSet<String>,
    error: Option<String>,
    yielded: bool,
}

static ASKS: Semaphore = Semaphore::const_new(AT_ONCE);
static HANDLES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

fn is_handle(handle: &str) -> bool {
    (3..=30).contains(&handle.len())
        && handle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The seed channels for graded listening in `language` at `tier`: a handle
/// and a channel id when checked, none twice; those the monthly check turned
/// down are left out.
pub(crate) fn seed_channels(language: &str, tier: u32) -> Vec<Source> {
    static FILE: LazyLock<Value> = LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../assets/learning/seed_channels.json"
        ))
        .unwrap_or_default()
    });
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for entry in FILE
        .get("channels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        let usable = matches!(text("status").unwrap_or("unchecked"), "unchecked" | "ok");
        let (Some(handle), true) = (text("handle"), usable) else {
            continue;
        };
        if text("language") != Some(language)
            || entry.get("tier").and_then(Value::as_u64) != Some(u64::from(tier.min(2)))
            || !is_handle(handle)
            || !seen.insert(handle.to_lowercase())
        {
            continue;
        }
        out.push(Source::Channel {
            handle: handle.to_owned(),
            id: text("id")
                .filter(|id| channel::is_channel_id(id))
                .map(str::to_owned),
        });
    }
    out
}

impl Listing {
    /// A listing of `steps`, each a list of searches, with the uploads of
    /// `channels` alternating with the searches of each (a channel, then a
    /// search, as `searchAndChannels` does).
    pub fn new(steps: Vec<Vec<String>>, channels: &[Source], ask: Ask) -> Listing {
        let feed = |source| Feed {
            source,
            buffer: VecDeque::new(),
            next: None,
            pages: 0,
            done: false,
        };
        let steps = steps
            .into_iter()
            .map(|queries| {
                let mut feeds = Vec::new();
                let mut uploads = channels.iter();
                let mut searches = queries.into_iter();
                loop {
                    let (upload, search) = (uploads.next(), searches.next());
                    if upload.is_none() && search.is_none() {
                        break;
                    }
                    feeds.extend(upload.cloned().map(feed));
                    feeds.extend(search.map(|q| feed(Source::Search(q))));
                }
                feeds
            })
            .collect();
        Listing {
            steps,
            at: 0,
            ask,
            seen: HashSet::new(),
            error: None,
            yielded: false,
        }
    }

    /// Whether every source has been read to its end.
    pub fn ended(&self) -> bool {
        self.at >= self.steps.len()
    }

    /// The next videos, a few of each source in turn, none seen before; none
    /// at the end. Rejects only when nothing was ever found and a source
    /// failed.
    pub async fn next(&mut self) -> Result<Vec<VideoSummary>, String> {
        while let Some(feeds) = self.steps.get_mut(self.at) {
            let ask = self.ask.clone();
            let waiting: Vec<_> = feeds
                .iter_mut()
                .filter(|f| f.buffer.is_empty() && !f.done)
                .collect();
            let pages = read_pages(waiting, &ask).await;
            if let Some(e) = pages {
                self.error = Some(e);
            }
            let mut batch = Vec::new();
            for feed in feeds.iter_mut() {
                for _ in 0..RUN {
                    let Some(video) = feed.buffer.pop_front() else {
                        break;
                    };
                    if self.seen.insert(video.id.clone()) {
                        batch.push(video);
                    }
                }
            }
            let ran_out = feeds.iter().all(|f| f.buffer.is_empty() && f.done);
            if !batch.is_empty() {
                self.yielded = true;
                if ran_out {
                    self.at += 1;
                }
                return Ok(batch);
            }
            if ran_out {
                self.at += 1;
                crate::app_info!("Level videos: ran out, searching the next words");
            }
        }
        match (&self.error, self.yielded) {
            (Some(e), false) => Err(e.clone()),
            _ => Ok(Vec::new()),
        }
    }
}

/// Reads the next page of each of `feeds` at once, [AT_ONCE] at a time;
/// the first failure's message, if any. A feed that fails ends.
async fn read_pages(feeds: Vec<&mut Feed>, ask: &Ask) -> Option<String> {
    let mut tasks = tokio::task::JoinSet::new();
    let mut failed = None;
    let count = feeds.len();
    for (at, feed) in feeds.iter().enumerate() {
        let (source, next) = (feed.source.clone(), feed.next.clone());
        let ask = ask.clone();
        tasks.spawn(async move {
            let Ok(_turn) = ASKS.acquire().await else {
                return (at, Err("stopped".to_owned()));
            };
            (at, page(&source, next.as_deref(), &ask).await)
        });
    }
    let mut answers: Vec<Option<Result<SearchPage, String>>> = (0..count).map(|_| None).collect();
    while let Some(done) = tasks.join_next().await {
        if let Ok((at, answer)) = done {
            answers[at] = Some(answer);
        }
    }
    for (feed, answer) in feeds.into_iter().zip(answers) {
        feed.pages += 1;
        match answer {
            Some(Ok(page)) => {
                feed.buffer.extend(page.videos);
                feed.done = page.continuation.is_none() || feed.pages >= PAGES;
                feed.next = page.continuation;
            }
            Some(Err(e)) => {
                feed.done = true;
                failed = Some(e);
            }
            None => feed.done = true,
        }
    }
    failed
}

/// One page of `source`, the one after `next` when given.
async fn page(source: &Source, next: Option<&str>, ask: &Ask) -> Result<SearchPage, String> {
    match source {
        Source::Search(words) => {
            let words: String = words.chars().take(search::MAX_QUERY).collect();
            let params = Filters {
                kind: 1,
                ..Filters::default()
            }
            .params();
            let body =
                search::request_in(&words, next, params.as_deref(), &ask.hl, ask.gl.as_deref());
            let answer = innertube("search", &web_headers(), &body).await?;
            Ok(search::filtered(search::page(&answer, &ask.counts)))
        }
        Source::Channel { handle, id } => {
            let id = match id {
                Some(id) => id.clone(),
                None => resolve(handle).await?,
            };
            let body = channel::request(&id, "videos", "", next);
            let answer = innertube("browse", &web_headers(), &body).await?;
            let page = channel::page(&answer, &id, "videos", &ask.counts).named(&id, handle);
            Ok(search::filtered(SearchPage {
                videos: page.videos,
                continuation: page.continuation,
            }))
        }
    }
}

/// The channel id of the channel with YouTube handle `handle`, asked of
/// YouTube once a run.
async fn resolve(handle: &str) -> Result<String, String> {
    let key = handle.to_lowercase();
    if let Some(id) = HANDLES.lock().expect("lock poisoned by a panic").get(&key) {
        return Ok(id.clone());
    }
    let body = json!({
        "context": {"client": {"clientName": "WEB", "clientVersion": search::CLIENT_VERSION, "hl": "en"}},
        "url": format!("https://www.youtube.com/@{handle}"),
    });
    let answer = innertube("navigation/resolve_url", &web_headers(), &body).await?;
    let id = answer
        .pointer("/endpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| channel::is_channel_id(id))
        .ok_or_else(|| "The channel could not be found.".to_owned())?;
    let mut known = HANDLES.lock().expect("lock poisoned by a panic");
    if known.len() >= HANDLES_KEPT {
        known.clear();
    }
    known.insert(key, id.to_owned());
    Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_channels_are_those_of_the_language_and_tier_once() {
        let beginners = seed_channels("en", 0);
        assert!(!beginners.is_empty());
        let handles: Vec<String> = beginners
            .iter()
            .filter_map(|s| match s {
                Source::Channel { handle, .. } => Some(handle.to_lowercase()),
                Source::Search(_) => None,
            })
            .collect();
        let unique: HashSet<&String> = handles.iter().collect();
        assert_eq!(unique.len(), handles.len());
        assert!(seed_channels("xx", 0).is_empty());
    }

    #[test]
    fn channels_alternate_with_searches() {
        let ask = Ask {
            hl: "en".into(),
            gl: None,
            counts: "en".into(),
        };
        let channels = [Source::Channel {
            handle: "abc".into(),
            id: None,
        }];
        let listing = Listing::new(vec![vec!["a".into(), "b".into()]], &channels, ask);
        let order: Vec<&Source> = listing.steps[0].iter().map(|f| &f.source).collect();
        assert_eq!(order[0], &channels[0]);
        assert_eq!(order[1], &Source::Search("a".into()));
        assert_eq!(order[2], &Source::Search("b".into()));
        assert!(!listing.ended());
    }
}
