//! "For you" as it is on the screen (lib/app/home_feed.dart `HomeFeed`):
//! the videos shown, those ranked and waiting, and when to read the sources
//! again. The page shows what these calls give and decides nothing itself.
//! Clocks are passed to [Feed] so its decisions can be tested.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::home::{self, Candidate, Fetch, ForYou, ForYouAsk, Job, Sources};
use crate::search::{self, VideoSummary};
use crate::youtube::{message, on_core, plain, read_source, short_tag};

/// Videos a page of "For you" adds (`HomeFeed.pageSize`).
const PAGE: usize = 24;
/// Videos of the shown feed kept for the next launch.
const KEPT: usize = PAGE * 2;
/// Videos seen before a pull to refresh that stay below the new ones.
const SEEN_KEPT: usize = PAGE * 2;
/// How long a feed is shown again as it was (`HomeFeed.staleAfter`), ms.
const STALE_MS: f64 = 30.0 * 60_000.0;
/// How long the page ranked but not shown opens the next launch, ms.
const NEXT_MS: f64 = 12.0 * 3_600_000.0;
/// Rounds of suggestions one reach of the end asks for at most.
const EXPAND_ROUNDS: usize = 3;
/// Videos whose suggestions one round asks for, and how many at once.
const SEEDS: usize = 4;
const AT_ONCE: usize = 3;
/// How long reaching the end waits after a call that found nothing new.
const DRY_PAUSE: Duration = Duration::from_secs(10);
/// How long to wait before the one more try when every source failed: right
/// after start-up or a network change the first requests can all fail.
const RETRY_AFTER: Duration = Duration::from_secs(4);
/// The most history entries seeds are taken from.
const SEED_HISTORY: usize = 600;
/// The most videos shown; the feed stops growing there.
const ITEMS_MOST: usize = 2400;
/// The most videos remembered as shown before or asked about, and the most
/// candidates a lane keeps.
const REMEMBERED: usize = 5000;
const LANE_KEPT: usize = 300;
/// The lanes suggestions next to shown videos go to (`FeedLane`).
const LANE_RECENT: usize = 1;
const LANE_EXPLORE: usize = 2;
/// How much a suggestion next to a shown video counts, and one next to the
/// video just watched.
const EXPANDED_WEIGHT: f64 = 0.7;
const NEXT_UP_WEIGHT: f64 = 1.2;
/// Suggestions next to the video just watched that are kept, and those that
/// go above the feed.
const NEXT_UP: usize = 15;
const NEXT_UP_SHOWN: usize = 4;

/// How the sources are read: in place of the videos shown, after them, or
/// above them (a pull to refresh).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gather {
    Anew,
    Keep,
    Ahead,
}

impl Gather {
    fn name(self) -> &'static str {
        match self {
            Gather::Anew => "anew",
            Gather::Keep => "keep",
            Gather::Ahead => "ahead",
        }
    }

    fn named(name: &str) -> Gather {
        match name {
            "keep" => Gather::Keep,
            "ahead" => Gather::Ahead,
            _ => Gather::Anew,
        }
    }
}

/// What the page does next: shows `feed`, then, when `gather` is not empty,
/// has the sources read that way ([HomeFeed::gather]).
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct FeedStep {
    pub feed: ForYou,
    pub gather: String,
}

/// The feed kept for the next launch.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct SavedFeed {
    /// When it was last on screen, ms since 1970 (UTC).
    pub shown_at: f64,
    pub videos: Vec<VideoSummary>,
    pub reasons: Vec<String>,
    /// The videos that would have come next, for a launch that starts anew.
    pub next: Vec<VideoSummary>,
    pub next_reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    video: VideoSummary,
    reason: String,
}

fn items_of(feed: ForYou) -> impl Iterator<Item = Item> {
    paired(feed.videos, feed.reasons)
}

fn paired(videos: Vec<VideoSummary>, reasons: Vec<String>) -> impl Iterator<Item = Item> {
    videos
        .into_iter()
        .zip(reasons)
        .map(|(video, reason)| Item { video, reason })
}

/// What the stay at a video says of it (`_finishWatching`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stay {
    /// Left within seconds: counts against its channel.
    Skipped,
    /// Watched for a while: steers what comes next.
    Watched,
}

/// The stay that ended at `position` of `duration` seconds; none when it
/// was too short to say anything.
fn stay(position: f64, duration: f64) -> Option<Stay> {
    let fraction = if duration > 0.0 {
        position / duration
    } else {
        0.0
    };
    if position < 15.0 && fraction < 0.1 {
        Some(Stay::Skipped)
    } else if position < 30.0 && fraction < 0.3 {
        None
    } else {
        Some(Stay::Watched)
    }
}

#[derive(Default)]
struct Feed {
    /// A phone or tablet, whose system ends apps in the background.
    mobile: bool,
    /// The videos shown, newest page last.
    items: Vec<Item>,
    /// Ranked and not shown yet.
    queue: VecDeque<Item>,
    seen_from: String,
    /// Shown before and left out of the next rankings.
    taken: HashSet<String>,
    candidates: Vec<Candidate>,
    /// Videos whose suggestions were asked for.
    expanded: HashSet<String>,
    seed: i64,
    /// When the videos were gathered or last on screen, ms since 1970.
    loaded_at: Option<f64>,
    /// The sources were read this run, and for which choice of them.
    gathered: bool,
    source: String,
    /// The browser sign-in was there when they were read.
    account: bool,
    /// The last reach of the end added nothing: no more are asked for
    /// until `dry_until`, and a half row is no longer held back.
    dry: bool,
    dry_until: Option<Instant>,
    /// Counts readings of the sources; an older one's result is dropped.
    generation: u64,
    /// The sources still running behind the first page; true once their
    /// videos topped the page up.
    rest: Option<tokio::task::JoinHandle<bool>>,
}

impl Feed {
    fn stale(&self, now: f64) -> bool {
        self.loaded_at.is_none_or(|at| now - at > STALE_MS)
    }

    /// What opening the home page reads: nothing while the feed shown is
    /// recent, or without Auto-refresh. Else the new ones come after the
    /// videos shown, which nobody asked to take away.
    /// Another choice of sources gathers anew.
    fn on_open(&self, ask: &ForYouAsk, auto_refresh: bool, now: f64) -> Option<Gather> {
        let source = ask.source.as_str();
        if self.items.is_empty() || (self.gathered && self.source != source) {
            return Some(Gather::Anew);
        }
        // Signed in just now: YouTube's own suggestions join the feed.
        if self.gathered && ask.account && !self.account {
            return Some(Gather::Keep);
        }
        if !self.stale(now) && (self.gathered || self.mobile) {
            return None;
        }
        auto_refresh.then_some(Gather::Keep)
    }

    /// Fills the page from what the last launch kept, when none is shown
    /// yet, so that a launch fills it once. A phone restarted within half
    /// an hour shows the videos it showed, and so does every launch without
    /// Auto-refresh; others start with those that would have come next.
    /// With none of these left the page waits for the sources.
    fn restore(&mut self, saved: SavedFeed, auto_refresh: bool, now: f64) {
        if !self.items.is_empty() {
            return;
        }
        let age = now - saved.shown_at;
        self.items = if !auto_refresh || (self.mobile && age <= STALE_MS) {
            paired(saved.videos, saved.reasons).take(KEPT).collect()
        } else if age <= NEXT_MS {
            paired(saved.next, saved.next_reasons).take(KEPT).collect()
        } else {
            Vec::new()
        };
        self.loaded_at = Some(saved.shown_at).filter(|at| at.is_finite());
    }

    /// What to keep for the next launch. A desktop that has read nothing
    /// yet has nothing newer than what is kept.
    fn saved(&self, now: f64) -> Option<SavedFeed> {
        if self.items.is_empty() || !(self.gathered || self.mobile) {
            return None;
        }
        let shown = self.items.iter().take(KEPT);
        // Less than a page would leave the launch with a few rows.
        let next = if self.queue.len() < PAGE { 0 } else { KEPT };
        let next = self.queue.iter().take(next);
        Some(SavedFeed {
            shown_at: now,
            videos: shown.clone().map(|i| i.video.clone()).collect(),
            reasons: shown.map(|i| i.reason.clone()).collect(),
            next: next.clone().map(|i| i.video.clone()).collect(),
            next_reasons: next.map(|i| i.reason.clone()).collect(),
        })
    }

    /// The videos a ranking leaves out when read as `how`.
    fn left_out(&self, how: Gather) -> HashSet<String> {
        if how == Gather::Anew {
            return HashSet::new();
        }
        self.items.iter().map(|i| i.video.id.clone()).collect()
    }

    /// Takes in a reading of the sources, ranked as `ranked`. One that
    /// found nothing new leaves the videos shown.
    fn take_in(&mut self, how: Gather, candidates: Vec<Candidate>, ranked: ForYou, now: f64) {
        let left_out = self.left_out(how);
        self.candidates = candidates;
        self.gathered = true;
        self.loaded_at = Some(now);
        self.seed = 0;
        self.dry = false;
        self.dry_until = None;
        if ranked.videos.is_empty() && !self.items.is_empty() {
            return;
        }
        self.taken = left_out;
        self.queue = items_of(ranked).collect();
        self.seen_from.clear();
        match how {
            Gather::Anew => {
                self.items.clear();
                self.append_page();
            }
            Gather::Keep => {
                self.append_page();
            }
            Gather::Ahead => {
                let before = std::mem::take(&mut self.items);
                self.append_page();
                let fresh: HashSet<&str> = self.items.iter().map(|i| i.video.id.as_str()).collect();
                let rest: Vec<Item> = before
                    .into_iter()
                    .take(SEEN_KEPT)
                    .filter(|i| !fresh.contains(i.video.id.as_str()))
                    .collect();
                if !self.items.is_empty()
                    && let Some(first) = rest.first()
                {
                    self.seen_from.clone_from(&first.video.id);
                }
                self.items.extend(rest);
            }
        }
    }

    /// Moves the next page from the queue to the videos shown; whether any
    /// came.
    fn append_page(&mut self) -> bool {
        let count = PAGE
            .min(self.queue.len())
            .min(ITEMS_MOST.saturating_sub(self.items.len()));
        self.items.extend(self.queue.drain(..count));
        count > 0
    }

    /// A page that came out short, its first sources giving little, is
    /// filled from what is ranked once all answered; whether any came.
    fn top_up(&mut self) -> bool {
        self.items.len() < PAGE && self.append_page()
    }

    /// 换一批: a new page from the videos already gathered, without those
    /// just shown; `rank` ranks them again. Says what is read behind it:
    /// nothing unless few are left or they are old.
    fn shuffle(
        &mut self,
        now: f64,
        rank: impl Fn(&[Candidate], i64, &HashSet<String>) -> ForYou,
    ) -> Option<Gather> {
        if !self.gathered {
            return Some(Gather::Anew);
        }
        self.taken
            .extend(self.items.iter().map(|i| i.video.id.clone()));
        if self.taken.len() > REMEMBERED {
            self.taken = self.left_out(Gather::Keep);
        }
        self.seed += 1;
        let mut ranked = rank(&self.candidates, self.seed, &self.taken);
        if ranked.videos.is_empty() {
            // Out of new videos: start over with all of them.
            self.taken.clear();
            ranked = rank(&self.candidates, self.seed, &self.taken);
        }
        if !ranked.videos.is_empty() {
            self.items.clear();
            self.seen_from.clear();
            self.queue = items_of(ranked).collect();
            self.append_page();
            self.dry = false;
            self.dry_until = None;
        }
        (self.stale(now) || self.running_low()).then_some(Gather::Keep)
    }

    /// Whether fewer than two pages are ranked and not shown.
    fn running_low(&self) -> bool {
        self.queue.len() < PAGE * 2
    }

    /// The videos whose suggestions were not asked for: the newest shown
    /// and the watch history in turn. Linear in the two lists.
    fn seeds<'a>(&'a self, ask: &'a ForYouAsk) -> impl Iterator<Item = &'a VideoSummary> {
        let mut shown = self.items.iter().rev().map(|i| &i.video);
        let mut watched = ask.history.iter().take(SEED_HISTORY).map(|w| &w.video);
        let mut pair = VecDeque::new();
        std::iter::from_fn(move || {
            if pair.is_empty() {
                pair.extend(shown.next());
                pair.extend(watched.next());
            }
            pair.pop_front()
        })
        .filter(|v| !self.expanded.contains(&v.id))
    }

    /// The next videos to ask suggestions for, marked as asked.
    fn take_seeds(&mut self, ask: &ForYouAsk) -> Vec<VideoSummary> {
        let mut picked: Vec<VideoSummary> = Vec::new();
        for video in self.seeds(ask) {
            if picked.iter().all(|p| p.id != video.id) {
                picked.push(video.clone());
                if picked.len() == SEEDS {
                    break;
                }
            }
        }
        if self.expanded.len() > REMEMBERED {
            self.expanded.clear();
        }
        self.expanded.extend(picked.iter().map(|v| v.id.clone()));
        picked
    }

    /// Adds `found` to the candidates, keeping each lane within
    /// [LANE_KEPT]: the oldest found go first.
    fn add_candidates(&mut self, found: Vec<Candidate>) {
        self.candidates.extend(found);
        let mut kept = [0usize; 4];
        let mut keep: Vec<bool> = self
            .candidates
            .iter()
            .rev()
            .map(|c| {
                let n = &mut kept[c.lane % 4];
                *n += 1;
                *n <= LANE_KEPT
            })
            .collect();
        keep.reverse();
        let mut keep = keep.into_iter();
        self.candidates.retain(|_| keep.next() == Some(true));
    }

    /// Ranks what is not shown again, as candidates came in.
    fn rerank(&mut self, ask: &ForYouAsk) {
        let mut taken = self.taken.clone();
        taken.extend(self.left_out(Gather::Keep));
        self.queue = items_of(ranked(ask, &self.candidates, self.seed, &taken)).collect();
    }

    /// Puts the first of the videos ranked that `recent` holds above those
    /// shown.
    fn show_next_up(&mut self, recent: &HashSet<String>) {
        let mut next = Vec::new();
        let queue = std::mem::take(&mut self.queue);
        for item in queue {
            if next.len() < NEXT_UP_SHOWN && recent.contains(&item.video.id) {
                next.push(item);
            } else {
                self.queue.push_back(item);
            }
        }
        self.items.splice(0..0, next);
    }

    /// Whether reaching the end may ask for more now.
    fn may_load(&self, now: Instant) -> bool {
        self.dry_until.is_none_or(|until| now >= until)
    }

    /// Ends a reach of the end: the next page, or a pause.
    fn end_load(&mut self, now: Instant) {
        let added = self.append_page();
        self.dry = !added;
        self.dry_until = (!added).then(|| now + DRY_PAUSE);
    }

    /// Whether more videos may still come: a list shows only whole rows
    /// while they may.
    fn can_grow(&self, ask: &ForYouAsk) -> bool {
        // Kept from the last launch: reaching its end gathers more.
        if !self.gathered {
            return !self.items.is_empty();
        }
        if self.dry || self.items.len() >= ITEMS_MOST {
            return false;
        }
        !self.queue.is_empty()
            || (ask.sources() != Sources::Youtube && self.seeds(ask).next().is_some())
    }

    /// The videos shown, without those hidden or blocked since.
    fn view(&self, ask: &ForYouAsk) -> ForYou {
        let hidden: HashSet<&str> = ask.hidden.iter().map(String::as_str).collect();
        let (videos, reasons) = self
            .items
            .iter()
            .filter(|i| !hidden.contains(i.video.id.as_str()) && crate::filters::keep(&i.video))
            .map(|i| (i.video.clone(), i.reason.clone()))
            .unzip();
        ForYou {
            videos,
            reasons,
            seen_from: self.seen_from.clone(),
            can_grow: self.can_grow(ask),
        }
    }

    fn step(&self, ask: &ForYouAsk, gather: Option<Gather>) -> FeedStep {
        FeedStep {
            feed: self.view(ask),
            gather: gather.map_or_else(String::new, |g| g.name().to_owned()),
        }
    }
}

fn feed() -> MutexGuard<'static, Feed> {
    static FEED: OnceLock<Mutex<Feed>> = OnceLock::new();
    FEED.get_or_init(Mutex::default)
        .lock()
        .expect("lock poisoned by a panic")
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Ranks `candidates` by what `ask` says.
fn ranked(ask: &ForYouAsk, candidates: &[Candidate], seed: i64, taken: &HashSet<String>) -> ForYou {
    match home::tastes(ask) {
        Some(tastes) => home::rank(ask, &tastes, candidates, seed, taken),
        None => ForYou::default(),
    }
}

/// The sources that answered before a first page shows, and how long it
/// waits for them (`firstPageSources`, `firstPageWait`).
const FIRST_SOURCES: usize = 4;
const FIRST_WAIT: Duration = Duration::from_secs(3);

type Reads = JoinSet<Result<Vec<Candidate>, String>>;

/// Starts reading `jobs`, at most [AT_ONCE] at a time.
fn start_jobs(jobs: Vec<Job>, language: &str) -> Reads {
    let weekly = search::Filters {
        kind: 1,
        sort: 3,
        date: 3,
        duration: 0,
        quality: 0,
    }
    .params();
    let gate = Arc::new(Semaphore::new(AT_ONCE));
    let mut reads = Reads::new();
    for job in jobs {
        let language = language.to_owned();
        let weekly = weekly.clone();
        let gate = gate.clone();
        reads.spawn(async move {
            let _turn = gate.acquire_owned().await;
            let videos = read_source(&job.fetch, weekly.as_deref(), &language).await;
            videos.map(|v| job.candidates(v))
        });
    }
    reads
}

/// Takes what the next of `reads` to answer gave; false when none is left.
async fn read_next(
    reads: &mut Reads,
    candidates: &mut Vec<Candidate>,
    failure: &mut Option<String>,
) -> bool {
    match reads.join_next().await {
        None => return false,
        Some(Ok(Ok(found))) => candidates.extend(found),
        Some(Ok(Err(e))) => {
            crate::app_warn!("Recommendation source failed: {}", plain(&e));
            *failure = Some(e);
        }
        Some(Err(e)) => crate::app_warn!("Recommendation source failed: {e}"),
    }
    true
}

/// Reads all of `jobs`; what they gave and the last failure.
async fn read_jobs(jobs: Vec<Job>, language: &str) -> (Vec<Candidate>, Option<String>) {
    let mut reads = start_jobs(jobs, language);
    let (mut candidates, mut failure) = (Vec::new(), None);
    while read_next(&mut reads, &mut candidates, &mut failure).await {}
    (candidates, failure)
}

/// Reads the sources as `how` says and takes in what they give.
async fn read_sources(ask: ForYouAsk, how: Gather, language: String) -> Result<ForYou, String> {
    let tastes = home::tastes(&ask).ok_or_else(|| message("Nothing found", &[]))?;
    let generation = {
        let mut feed = feed();
        feed.generation += 1;
        feed.generation
    };
    let mut tried = false;
    let (candidates, asked, mut reads) = loop {
        let (mut candidates, jobs) = home::plan(&ask, &tastes.0, now_ms() / 1000.0);
        let asked: Vec<String> = jobs
            .iter()
            .filter_map(|j| match &j.fetch {
                Fetch::Related(id) => Some(id.clone()),
                _ => None,
            })
            .collect();
        let mut reads = start_jobs(jobs, &language);
        let mut failure = None;
        let early = async {
            for _ in 0..FIRST_SOURCES {
                if !read_next(&mut reads, &mut candidates, &mut failure).await {
                    break;
                }
            }
        };
        let _ = tokio::time::timeout(FIRST_WAIT, early).await;
        // Nothing for a page yet: the others are waited for.
        while candidates.is_empty() && read_next(&mut reads, &mut candidates, &mut failure).await {}
        if !candidates.is_empty() {
            break (candidates, asked, reads);
        }
        let failure = failure.ok_or_else(|| message("Nothing found", &[]))?;
        if tried || feed().generation != generation {
            return Err(failure);
        }
        crate::app_info!("Every recommendation source failed; trying once more");
        tried = true;
        tokio::time::sleep(RETRY_AFTER).await;
    };
    let mut feed = feed();
    if feed.generation != generation {
        return Ok(feed.view(&ask));
    }
    feed.expanded.extend(asked);
    feed.source.clone_from(&ask.source);
    feed.account = ask.account;
    let left_out = feed.left_out(how);
    let ranked = home::rank(&ask, &tastes, &candidates, 0, &left_out);
    if ranked.videos.is_empty() {
        let mut lanes = [0; 4];
        for candidate in &candidates {
            lanes[candidate.lane % 4] += 1;
        }
        crate::app_warn!(
            "The home feed came out empty: {} candidates ({lanes:?} by lane), {} watched",
            candidates.len(),
            ask.history.len()
        );
    }
    feed.take_in(how, candidates, ranked, now_ms());
    let view = feed.view(&ask);
    // The sources still running are ranked into the pages after this one.
    feed.rest = (!reads.is_empty()).then(|| {
        tokio::spawn(async move {
            let (mut found, mut failure) = (Vec::new(), None);
            while read_next(&mut reads, &mut found, &mut failure).await {}
            let mut feed = self::feed();
            if feed.generation != generation {
                return false;
            }
            feed.add_candidates(found);
            feed.rerank(&ask);
            feed.top_up()
        })
    });
    Ok(view)
}

/// Asks for more next to videos shown and watched until a page is ranked,
/// at most [EXPAND_ROUNDS] times.
async fn expand(ask: ForYouAsk, language: String) -> Result<ForYou, String> {
    let recent = home::tastes(&ask).map(|t| t.1);
    let generation = feed().generation;
    for _ in 0..EXPAND_ROUNDS {
        let seeds = {
            let mut feed = feed();
            // A feed of YouTube's picks alone takes in none of Lumtub's.
            if feed.generation != generation
                || feed.queue.len() >= PAGE
                || ask.sources() == Sources::Youtube
            {
                break;
            }
            feed.take_seeds(&ask)
        };
        if seeds.is_empty() {
            break;
        }
        let jobs = seeds
            .iter()
            .map(|seed| {
                let close = recent
                    .as_ref()
                    .is_some_and(|t| t.title_match(&seed.title) > 0.3);
                Job {
                    fetch: Fetch::Related(seed.id.clone()),
                    lane: if close { LANE_RECENT } else { LANE_EXPLORE },
                    weight: EXPANDED_WEIGHT,
                    limit: 12,
                    reason: home::reason(
                        "related",
                        "More like \"{0}\"",
                        &[&home::quote(&seed.title)],
                    ),
                }
            })
            .collect();
        let (found, _) = read_jobs(jobs, &language).await;
        let mut feed = feed();
        if feed.generation != generation {
            break;
        }
        feed.add_candidates(found);
        let mut taken = feed.taken.clone();
        taken.extend(feed.left_out(Gather::Keep));
        feed.queue = items_of(ranked(&ask, &feed.candidates, feed.seed, &taken)).collect();
    }
    let mut feed = feed();
    if feed.generation == generation {
        feed.end_load(Instant::now());
    }
    Ok(feed.view(&ask))
}

/// Learns from the video `id`, just left at `position` of `duration`
/// seconds: watched a while, the suggestions next to it go above the feed
/// (`HomeFeed.learn`).
async fn learn(
    ask: ForYouAsk,
    id: String,
    position: f64,
    duration: f64,
    language: String,
) -> Result<ForYou, String> {
    let title = ask
        .history
        .iter()
        .find(|w| w.video.id == id)
        .map(|w| w.video.title.clone());
    let (stay, generation) = {
        let mut feed = feed();
        let (Some(stay), true) = (stay(position, duration), feed.gathered) else {
            return Ok(feed.view(&ask));
        };
        feed.taken.insert(id.clone());
        (stay, feed.generation)
    };
    let next_up = stay == Stay::Watched && ask.sources() != Sources::Youtube;
    let mut found = Vec::new();
    if let Some(title) = title.filter(|_| next_up)
        && feed().expanded.insert(id.clone())
    {
        let job = Job {
            fetch: Fetch::Related(id),
            lane: LANE_RECENT,
            weight: NEXT_UP_WEIGHT,
            limit: NEXT_UP,
            reason: home::reason(
                "nextUp",
                "Just watched \"{0}\", up next",
                &[&home::quote(&title)],
            ),
        };
        found = read_jobs(vec![job], &language).await.0;
    }
    let mut feed = feed();
    if feed.generation != generation {
        return Ok(feed.view(&ask));
    }
    feed.add_candidates(found);
    let mut taken = feed.taken.clone();
    taken.extend(feed.left_out(Gather::Keep));
    feed.queue = items_of(ranked(&ask, &feed.candidates, feed.seed, &taken)).collect();
    if next_up {
        let recent = feed
            .candidates
            .iter()
            .filter(|c| c.lane == LANE_RECENT)
            .map(|c| c.video.id.clone())
            .collect();
        feed.show_next_up(&recent);
    }
    Ok(feed.view(&ask))
}

/// The home page's "For you".
#[module]
pub struct HomeFeed;

#[module]
impl HomeFeed {
    /// Forgets the feed: the app has started, or its data was cleared.
    /// `mobile` is a phone or tablet.
    pub fn start(mobile: bool) {
        let mut feed = feed();
        let generation = feed.generation + 1;
        *feed = Feed {
            mobile,
            generation,
            ..Feed::default()
        };
    }

    /// Takes the feed the last launch kept, when none is shown yet.
    pub fn restore(saved: SavedFeed, auto_refresh: bool) {
        feed().restore(saved, auto_refresh, now_ms());
    }

    /// The feed to keep for the next launch; none while nothing is shown.
    pub fn saved() -> Option<SavedFeed> {
        feed().saved(now_ms())
    }

    /// The home page was opened: what to show and whether to read the
    /// sources.
    pub fn open(ask: ForYouAsk, auto_refresh: bool) -> FeedStep {
        let feed = feed();
        let gather = feed.on_open(&ask, auto_refresh, now_ms());
        feed.step(&ask, gather)
    }

    /// Shuffle: a new page at once from the videos gathered.
    pub async fn shuffle(ask: ForYouAsk) -> Result<FeedStep, String> {
        on_core(async move {
            let mut feed = feed();
            let gather = feed.shuffle(now_ms(), |candidates, seed, taken| {
                ranked(&ask, candidates, seed, taken)
            });
            Ok(feed.step(&ask, gather))
        })
        .await
    }

    /// Reads the sources: `how` is `anew` (in place of the videos shown),
    /// `keep` (new ones after them) or `ahead` (new ones above them),
    /// counts written for `language`. Rejects with a sentence to show when
    /// every source failed.
    pub async fn gather(ask: ForYouAsk, how: String, language: String) -> Result<ForYou, String> {
        let language = short_tag(language);
        on_core(read_sources(ask, Gather::named(&how), language)).await
    }

    /// Waits for the sources still running behind the page [HomeFeed::gather]
    /// gave; the feed again when they topped up a short page, else none.
    pub async fn settled(ask: ForYouAsk) -> Option<ForYou> {
        let rest = feed().rest.take()?;
        on_core(async move { Ok(rest.await.unwrap_or(false).then(|| feed().view(&ask))) })
            .await
            .ok()
            .flatten()
    }

    /// The video `id` was left at `position` of `duration` seconds: what the
    /// feed shows after learning from it.
    pub async fn learn(
        ask: ForYouAsk,
        id: String,
        position: f64,
        duration: f64,
        language: String,
    ) -> Result<ForYou, String> {
        let language = short_tag(language);
        on_core(learn(ask, id, position, duration, language)).await
    }

    /// The end of the feed came near: the next page, asking for more first
    /// when few are left. A feed kept from the last launch has nothing
    /// gathered to go on from: the step says to read the sources.
    pub async fn load_more(ask: ForYouAsk, language: String) -> Result<FeedStep, String> {
        let language = short_tag(language);
        on_core(async move {
            {
                let feed = feed();
                if !feed.may_load(Instant::now()) || feed.items.is_empty() {
                    return Ok(feed.step(&ask, None));
                }
                if !feed.gathered {
                    return Ok(feed.step(&ask, Some(Gather::Keep)));
                }
            }
            let view = expand(ask, language).await?;
            Ok(FeedStep {
                feed: view,
                gather: String::new(),
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::Watched;

    const NOW: f64 = 1_800_000_000_000.0;
    const MINUTE: f64 = 60_000.0;

    fn video(id: &str) -> VideoSummary {
        VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: id.into(),
            kind: "video".into(),
            title: format!("Gregorian chant {id}"),
            channel: "Channel".into(),
            channel_id: format!("UC{id}"),
            seconds: Some(600.0),
            views: Some(1000.0),
            live: false,
            length: "10:00".into(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    fn ranking(prefix: &str, count: usize) -> ForYou {
        ForYou {
            videos: (0..count).map(|i| video(&format!("{prefix}{i}"))).collect(),
            reasons: vec!["why".into(); count],
            ..ForYou::default()
        }
    }

    fn saved(count: usize, at: f64) -> SavedFeed {
        let r = ranking("k", count);
        SavedFeed {
            shown_at: at,
            videos: r.videos,
            reasons: r.reasons,
            ..SavedFeed::default()
        }
    }

    fn gathered(count: usize) -> Feed {
        let mut feed = Feed::default();
        feed.take_in(Gather::Anew, Vec::new(), ranking("a", count), NOW);
        feed
    }

    fn from_source(source: &str) -> ForYouAsk {
        ForYouAsk {
            source: source.into(),
            ..ForYouAsk::default()
        }
    }

    fn ids(feed: &Feed) -> Vec<String> {
        feed.items.iter().map(|i| i.video.id.clone()).collect()
    }

    fn watched(count: usize) -> ForYouAsk {
        ForYouAsk {
            history: (0..count)
                .map(|i| Watched {
                    video: video(&format!("h{i}")),
                    fraction: None,
                })
                .collect(),
            ..ForYouAsk::default()
        }
    }

    #[test]
    fn a_short_page_is_topped_up_once_and_a_full_one_left() {
        let mut feed = gathered(3);
        feed.queue = items_of(ranking("b", PAGE)).collect();
        assert!(feed.top_up());
        assert_eq!(feed.items.len(), 3 + PAGE);
        feed.queue = items_of(ranking("c", 2)).collect();
        assert!(!feed.top_up());
    }

    #[test]
    fn a_stay_is_skipped_watched_or_says_nothing() {
        assert_eq!(stay(5.0, 600.0), Some(Stay::Skipped));
        assert_eq!(stay(20.0, 600.0), None);
        assert_eq!(stay(20.0, 40.0), Some(Stay::Watched));
        assert_eq!(stay(45.0, 0.0), Some(Stay::Watched));
    }

    #[test]
    fn what_is_next_to_the_video_watched_goes_above_the_feed() {
        let mut feed = gathered(30);
        let recent: HashSet<String> = (24..30).map(|i| format!("a{i}")).collect();
        feed.show_next_up(&recent);
        assert_eq!(ids(&feed)[..5], ["a24", "a25", "a26", "a27", "a0"]);
        assert_eq!(feed.queue.len(), 2);
    }

    #[test]
    fn another_choice_of_sources_gathers_anew() {
        let feed = gathered(30);
        assert_eq!(feed.on_open(&from_source(""), true, NOW), None);
        assert_eq!(
            feed.on_open(&from_source("youtube"), true, NOW),
            Some(Gather::Anew)
        );
    }

    #[test]
    fn a_phone_restarted_within_half_an_hour_shows_the_saved_feed() {
        let mut phone = Feed {
            mobile: true,
            ..Feed::default()
        };
        assert_eq!(
            phone.on_open(&from_source(""), true, NOW),
            Some(Gather::Anew)
        );
        phone.restore(saved(60, NOW - 29.0 * MINUTE), true, NOW);
        assert_eq!(phone.items.len(), KEPT);
        assert_eq!(phone.on_open(&from_source(""), true, NOW), None);
        assert!(phone.can_grow(&ForYouAsk::default()));
        assert_eq!(
            phone.on_open(&from_source(""), true, NOW + 2.0 * MINUTE),
            Some(Gather::Keep)
        );
        assert_eq!(
            phone.on_open(&from_source(""), false, NOW + 2.0 * MINUTE),
            None
        );
    }

    #[test]
    fn a_launch_fills_the_page_once() {
        let last = gathered(100);
        let kept = last.saved(NOW).expect("saved");
        assert_eq!(kept.next.len(), KEPT);
        let mut desktop = Feed::default();
        desktop.restore(kept.clone(), true, NOW + MINUTE);
        let shown = ids(&desktop);
        assert!(shown.iter().all(|id| !ids(&last).contains(id)));
        // Nothing newer to keep until the sources were read.
        assert_eq!(desktop.saved(NOW + MINUTE), None);
        assert_eq!(
            desktop.on_open(&from_source(""), true, NOW + MINUTE),
            Some(Gather::Keep)
        );
        desktop.take_in(Gather::Keep, Vec::new(), ranking("b", 40), NOW + MINUTE);
        assert_eq!(ids(&desktop)[..KEPT], shown);
        // Too old, or with less than a page to come: the page waits.
        for (kept, now) in [
            (kept.clone(), NOW + NEXT_MS + MINUTE),
            (gathered(PAGE * 2 - 1).saved(NOW).expect("saved"), NOW),
        ] {
            let mut late = Feed::default();
            late.restore(kept, true, now);
            assert!(late.items.is_empty());
            assert_eq!(
                late.on_open(&from_source(""), true, now),
                Some(Gather::Anew)
            );
        }
        let mut still = Feed::default();
        still.restore(kept, false, NOW + NEXT_MS + MINUTE);
        assert_eq!(ids(&still), ids(&last));
        assert_eq!(
            still.on_open(&from_source(""), false, NOW + NEXT_MS + MINUTE),
            None
        );
    }

    #[test]
    fn what_is_saved_says_when_it_was_shown() {
        assert_eq!(Feed::default().saved(NOW), None);
        let feed = gathered(100);
        let kept = feed.saved(NOW + MINUTE).expect("saved");
        assert_eq!(kept.shown_at, NOW + MINUTE);
        assert_eq!(kept.videos.len(), PAGE);
    }

    #[test]
    fn an_old_feed_of_this_run_keeps_its_videos_and_adds_after() {
        let mut feed = gathered(100);
        let before = ids(&feed);
        let late = NOW + 31.0 * MINUTE;
        assert_eq!(feed.on_open(&from_source(""), true, NOW + MINUTE), None);
        assert_eq!(
            feed.on_open(&from_source(""), true, late),
            Some(Gather::Keep)
        );
        feed.take_in(Gather::Keep, Vec::new(), ranking("b", 40), late);
        assert_eq!(ids(&feed)[..PAGE], before);
        assert_eq!(feed.items.len(), PAGE * 2);
        // Nothing new leaves them on the page.
        feed.take_in(Gather::Anew, Vec::new(), ForYou::default(), late);
        assert_eq!(feed.items.len(), PAGE * 2);
    }

    #[test]
    fn a_pull_to_refresh_puts_the_new_videos_above_those_seen() {
        let mut feed = gathered(3);
        feed.take_in(Gather::Ahead, Vec::new(), ranking("b", 2), NOW);
        assert_eq!(ids(&feed), ["b0", "b1", "a0", "a1", "a2"]);
        assert_eq!(feed.seen_from, "a0");
    }

    #[test]
    fn shuffle_turns_the_page_and_reads_again_only_when_low_or_old() {
        let pool = |candidates: &[Candidate], _: i64, taken: &HashSet<String>| {
            let mut all = ranking("s", 200);
            assert!(candidates.is_empty());
            all.videos.retain(|v| !taken.contains(&v.id));
            all.reasons.truncate(all.videos.len());
            all
        };
        let mut feed = gathered(24);
        let first = ids(&feed);
        assert_eq!(feed.shuffle(NOW, pool), None);
        assert!(ids(&feed).iter().all(|id| !first.contains(id)));
        assert_eq!(feed.shuffle(NOW + 31.0 * MINUTE, pool), Some(Gather::Keep));
        for _ in 0..3 {
            assert_eq!(feed.shuffle(NOW, pool), None);
        }
        for _ in 0..2 {
            feed.shuffle(NOW, pool);
        }
        assert_eq!(feed.shuffle(NOW, pool), Some(Gather::Keep));
        assert_eq!(feed.items.len(), PAGE);
        let mut kept = Feed::default();
        kept.restore(saved(5, NOW), false, NOW);
        assert_eq!(kept.shuffle(NOW, pool), Some(Gather::Anew));
        assert_eq!(kept.items.len(), 5);
    }

    #[test]
    fn seeds_take_the_newest_shown_and_the_history_in_turn() {
        let mut feed = gathered(3);
        let ask = watched(8);
        let picked: Vec<_> = feed.take_seeds(&ask).into_iter().map(|v| v.id).collect();
        assert_eq!(picked, ["a2", "h0", "a1", "h1"]);
        let next: Vec<_> = feed.take_seeds(&ask).into_iter().map(|v| v.id).collect();
        assert_eq!(next, ["a0", "h2", "h3", "h4"]);
        assert!(feed.can_grow(&ask));
        feed.take_seeds(&ask);
        assert!(!feed.can_grow(&ask));
    }

    #[test]
    fn a_reach_of_the_end_that_finds_nothing_pauses_and_lets_the_half_row_show() {
        let mut feed = gathered(PAGE);
        let ask = watched(8);
        let now = Instant::now();
        assert!(feed.can_grow(&ask));
        feed.end_load(now);
        assert!(!feed.may_load(now + Duration::from_secs(9)));
        assert!(feed.may_load(now + DRY_PAUSE));
        assert!(!feed.can_grow(&ask));
        feed.queue = items_of(ranking("m", 5)).collect();
        feed.end_load(now + DRY_PAUSE);
        assert!(feed.may_load(now + DRY_PAUSE));
        assert!(feed.can_grow(&ask));
        assert_eq!(feed.items.len(), PAGE + 5);
    }

    #[test]
    fn each_lane_keeps_the_newest_candidates() {
        let job = Job {
            fetch: Fetch::Related("x".into()),
            lane: LANE_EXPLORE,
            weight: 1.0,
            limit: 1000,
            reason: String::new(),
        };
        let mut feed = Feed::default();
        feed.add_candidates(job.candidates(ranking("c", LANE_KEPT + 5).videos));
        assert_eq!(feed.candidates.len(), LANE_KEPT);
        assert_eq!(feed.candidates[0].video.id, "c5");
    }

    #[test]
    fn signing_in_gathers_again_and_keeps_the_videos_shown() {
        let mut feed = gathered(3);
        feed.source = "mixed".into();
        let mut ask = from_source("mixed");
        ask.account = true;
        assert_eq!(feed.on_open(&ask, false, NOW), Some(Gather::Keep));
    }
}
