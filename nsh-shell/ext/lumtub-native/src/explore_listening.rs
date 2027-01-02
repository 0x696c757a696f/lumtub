//! The language check of an Explore list as it goes on: the videos a search
//! found wait here and are asked about a few at a time, so that a page
//! shows as soon as its first ones are told (`VideoLanguages.only` and
//! `VideoListLoader`'s `showEvery`) and the next page goes on where it
//! stopped. In memory only; a list left asks about no further videos.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tokio::task::JoinSet;

use crate::explore::Heard;
use crate::filters::FewPerChannel;
use crate::learning_level_language::{Checked, PARALLEL};
use crate::search::VideoSummary;

/// How many videos one scroll to the end asks for (`VideoListLoader`'s
/// `pageSize`); they show in several pages as they are told.
pub(crate) const ROUND: usize = 20;
/// How long videos already told wait for others to show with.
const SOON: Duration = Duration::from_millis(500);
/// How long a round goes on once it found a video, and with none
/// (`exploreBudget`, `exploreEmptyBudget`).
pub(crate) const BUDGET: Duration = Duration::from_secs(15);
pub(crate) const EMPTY_BUDGET: Duration = Duration::from_secs(40);
/// The videos let in by their texts alone that show together behind those
/// heard, and how long they wait where none is heard (`heldUpTo`).
const HELD_MOST: usize = 12;
const HELD_FOR: Duration = Duration::from_secs(2);
/// A round that ran out of time with at least this many found goes on when
/// scrolled; with fewer, only Keep looking does.
pub(crate) const GOES_ON: usize = 3;
/// The most lists whose untold videos are kept, the oldest out first.
const LISTS_MOST: usize = 4;
/// The most videos of one list remembered so that none comes twice.
const SEEN_MOST: usize = 20_000;
/// What a continuation that names a list kept here starts with.
const MARK: char = '~';

/// The list shown now: a load that began for another stops.
static SHOWN: AtomicU64 = AtomicU64::new(0);
static NAMES: AtomicU64 = AtomicU64::new(0);
static LISTS: Mutex<VecDeque<(u64, Listening)>> = Mutex::new(VecDeque::new());

/// Which list a load is for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn(u64);

impl Turn {
    /// A load of the list's first page (`first`) or of a later one. The
    /// first page of another list stops the checks of those before it.
    pub(crate) fn of(first: bool) -> Turn {
        if !first {
            return Turn(SHOWN.load(Ordering::Relaxed));
        }
        for (_, list) in lists().iter_mut() {
            list.pause();
        }
        Turn(SHOWN.fetch_add(1, Ordering::Relaxed) + 1)
    }

    /// Whether another list was opened since.
    pub(crate) fn over(self) -> bool {
        SHOWN.load(Ordering::Relaxed) != self.0
    }
}

fn lists() -> std::sync::MutexGuard<'static, VecDeque<(u64, Listening)>> {
    LISTS.lock().expect("lock poisoned by a panic")
}

/// The name of the list `continuation` goes on with, if it names one, and
/// where its search goes on.
pub(crate) fn split(continuation: Option<String>) -> (Option<u64>, Option<String>) {
    let named = continuation.as_deref().and_then(|c| {
        let (name, on) = c.strip_prefix(MARK)?.split_once('\n')?;
        Some((name.parse().ok()?, on.to_owned()))
    });
    match named {
        Some((name, on)) => (Some(name), Some(on).filter(|on| !on.is_empty())),
        None => (None, continuation),
    }
}

/// The list kept as `name`, if it still is.
pub(crate) fn take(name: u64) -> Option<Listening> {
    let mut lists = lists();
    let at = lists.iter().position(|(n, _)| *n == name)?;
    lists.remove(at).map(|(_, list)| list)
}

/// Keeps `list` under `name` again, after a load that brought nothing.
pub(crate) fn put_back(name: u64, mut list: Listening, turn: Turn) {
    if turn.over() {
        list.pause();
    }
    let mut lists = lists();
    lists.push_back((name, list));
    while lists.len() > LISTS_MOST {
        lists.pop_front();
    }
}

/// Keeps `list`, whose search goes on at `on`: the continuation that
/// [split] reads back.
pub(crate) fn keep(list: Listening, on: Option<String>, turn: Turn) -> String {
    let name = NAMES.fetch_add(1, Ordering::Relaxed);
    put_back(name, list, turn);
    format!("{MARK}{name}\n{}", on.unwrap_or_default())
}

/// The videos of one list still to be told, and how its check went.
#[derive(Default)]
pub(crate) struct Listening {
    waiting: VecDeque<(usize, VideoSummary)>,
    /// Asked about now, by place.
    asked: BTreeMap<usize, VideoSummary>,
    running: JoinSet<(usize, Checked)>,
    /// Let in by their texts, waiting behind those heard.
    held: BTreeMap<usize, VideoSummary>,
    places: usize,
    seen: HashSet<String>,
    few: Option<FewPerChannel>,
    /// The stage of the load its videos are from.
    pub stage: usize,
    pub heard: Heard,
    /// How many videos each answer told, for the log: "captions fr" 12. At
    /// most one entry for a language and source.
    pub told: BTreeMap<String, usize>,
    /// Videos asked about since a page last said how many.
    pub checked: usize,
    /// How long the check `heard` counts took.
    pub took: Duration,
    /// What the round found so far, and how long it took.
    pub found: usize,
    spent: Duration,
}

impl Listening {
    /// A list with at most `most` videos of each channel, if set.
    pub(crate) fn new(most: Option<usize>) -> Listening {
        Listening {
            few: most.map(FewPerChannel::new),
            ..Listening::default()
        }
    }

    /// Whether every video was told.
    pub(crate) fn done(&self) -> bool {
        self.waiting.is_empty() && self.asked.is_empty() && self.held.is_empty()
    }

    /// Adds what a search of `stage` found, to be told in this order,
    /// without the videos of the list seen before. Linear.
    pub(crate) fn add(&mut self, videos: Vec<VideoSummary>, stage: usize) {
        if stage != self.stage {
            self.stage = stage;
            self.heard = Heard::default();
            self.told.clear();
            self.took = Duration::ZERO;
        }
        for video in videos {
            if self.seen.len() >= SEEN_MOST || self.seen.insert(video.id.clone()) {
                self.waiting.push_back((self.places, video));
                self.places += 1;
            }
        }
    }

    /// All its videos, untold.
    pub(crate) fn all(&mut self) -> Vec<VideoSummary> {
        self.waiting.drain(..).map(|(_, video)| video).collect()
    }

    /// `videos` with at most a few of each channel, counted over the list;
    /// what the round found grows by them.
    pub(crate) fn few_of(&mut self, mut videos: Vec<VideoSummary>) -> Vec<VideoSummary> {
        if let Some(few) = &mut self.few {
            videos.retain(|v| few.takes(v));
        }
        self.found += videos.len();
        videos
    }

    /// Stops asking; the videos asked about wait again.
    fn pause(&mut self) {
        self.running = JoinSet::new();
        while let Some(back) = self.asked.pop_last() {
            self.waiting.push_front(back);
        }
    }

    /// How long the round may still go on.
    fn left(&self) -> Duration {
        let budget = if self.found == 0 {
            EMPTY_BUDGET
        } else {
            BUDGET
        };
        budget.saturating_sub(self.spent)
    }

    /// Whether the round ran out of time.
    pub(crate) fn late(&self) -> bool {
        self.left().is_zero()
    }

    /// Counts `time` as spent on the list.
    pub(crate) fn spend(&mut self, time: Duration) {
        self.spent += time;
        self.took += time;
    }

    /// The next videos count anew: a scroll or Keep looking asked for them.
    pub(crate) fn begin_round(&mut self) {
        self.found = 0;
        self.spent = Duration::ZERO;
    }

    /// The next videos told to be kept, in their order: what `ask` told by
    /// the time the first of them waited [SOON], as many as the round still
    /// takes. Those told by their texts alone come behind, once
    /// [HELD_MOST] are together, the videos or the time end or none was
    /// heard for [HELD_FOR]. None when the videos or the time ran out or
    /// another list was opened. `listed` decides on a video that is not
    /// answered. One `ask` a video, [PARALLEL] at once; a slow one holds
    /// back no other.
    pub(crate) async fn hear<F>(
        &mut self,
        turn: Turn,
        ask: impl Fn(VideoSummary) -> F,
        listed: impl Fn(&VideoSummary) -> bool,
    ) -> Vec<VideoSummary>
    where
        F: Future<Output = Checked> + Send + 'static,
    {
        let started = Instant::now();
        let end = started + self.left();
        let wanted = ROUND.saturating_sub(self.found).max(1);
        let mut kept: BTreeMap<usize, VideoSummary> = BTreeMap::new();
        while kept.len() < wanted && self.held.len() < HELD_MOST && !turn.over() {
            while self.asked.len() < PARALLEL
                && let Some((at, video)) = self.waiting.pop_front()
            {
                if self.few.as_ref().is_some_and(|few| few.full(&video)) {
                    continue;
                }
                let answer = ask(video.clone());
                self.running.spawn(async move { (at, answer.await) });
                self.asked.insert(at, video);
            }
            let until = match (kept.is_empty(), self.held.is_empty()) {
                (true, true) => end,
                (true, false) => end.min(started + HELD_FOR),
                (false, _) => end.min(started + SOON),
            };
            let told = tokio::time::timeout_at(until.into(), self.running.join_next()).await;
            match told {
                Ok(Some(Ok((at, checked)))) => {
                    let Some(video) = self.asked.remove(&at) else {
                        continue;
                    };
                    let heard = checked.heard || video.kind != "video";
                    if !self.tally(checked, || listed(&video)) {
                        continue;
                    }
                    if heard {
                        kept.insert(at, video);
                    } else {
                        self.held.insert(at, video);
                    }
                }
                // A check that panicked leaves its video out.
                Ok(Some(Err(_))) => {}
                Ok(None) => {
                    self.asked.clear();
                    break;
                }
                Err(_) => break,
            }
        }
        self.spend(started.elapsed());
        let all_told = self.waiting.is_empty() && self.asked.is_empty();
        let due = kept.is_empty() || all_told || self.late() || self.held.len() >= HELD_MOST;
        let held = if due {
            std::mem::take(&mut self.held)
        } else {
            BTreeMap::new()
        };
        kept.into_values().chain(held.into_values()).collect()
    }

    /// Counts an answer and says whether its video is kept.
    fn tally(&mut self, checked: Checked, listed: impl Fn() -> bool) -> bool {
        let kept = if checked.unanswered {
            listed()
        } else {
            checked.kept
        };
        if !checked.by.is_empty() {
            *self.told.entry(checked.by).or_default() += 1;
        }
        self.checked += 1;
        self.heard.asked += 1;
        self.heard.kept += usize::from(kept);
        self.heard.heard += usize::from(checked.heard);
        self.heard.by_channel += usize::from(checked.by_channel);
        self.heard.unanswered += usize::from(checked.unanswered);
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lists and the turn are the app's: one test at a time.
    static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn video(id: usize) -> VideoSummary {
        VideoSummary {
            id: format!("v{id}"),
            kind: "video".into(),
            channel: format!("c{}", id / 2),
            ..VideoSummary::default()
        }
    }

    fn list(count: usize) -> Listening {
        let mut list = Listening::new(None);
        list.add((0..count).map(video).collect(), 0);
        list
    }

    /// Tells every other video to be kept, `slow` after a minute.
    async fn every_other(video: VideoSummary, slow: &'static str) -> Checked {
        let wait = if video.id == slow { 60_000 } else { 2 };
        tokio::time::sleep(Duration::from_millis(wait)).await;
        let id: usize = video.id[1..].parse().expect("a number");
        Checked {
            kept: id.is_multiple_of(2),
            heard: true,
            ..Checked::default()
        }
    }

    fn ids(videos: &[VideoSummary]) -> Vec<&str> {
        videos.iter().map(|v| v.id.as_str()).collect()
    }

    #[tokio::test]
    async fn a_slow_answer_holds_back_no_other_and_the_next_page_goes_on() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        let mut list = list(200);
        let first = list.hear(turn, |v| every_other(v, "v2"), |_| false).await;
        assert_eq!(first.len(), ROUND);
        assert_eq!(ids(&first)[..3], ["v0", "v4", "v6"]);
        // It stops once the round is full: nothing near all of them.
        assert!(list.heard.asked < 60);
        list.few_of(first);
        list.begin_round();
        let next = list.hear(turn, |v| every_other(v, "v2"), |_| false).await;
        assert_eq!(next.len(), ROUND);
        assert!(!list.done());
    }

    #[tokio::test]
    async fn what_is_told_shows_soon() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        let mut list = list(3);
        let started = Instant::now();
        let first = list.hear(turn, |v| every_other(v, "v2"), |_| false).await;
        assert_eq!(ids(&first), ["v0"]);
        assert!(started.elapsed() < SOON * 4);
        assert!(!list.done());
    }

    #[tokio::test]
    async fn another_list_stops_the_checks_and_coming_back_goes_on() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        let mut left = list(30);
        let first = left.hear(turn, |v| every_other(v, "v2"), |_| false).await;
        assert!(!first.is_empty());
        assert!(!left.running.is_empty());
        let on = keep(left, Some("token".into()), turn);
        let other = Turn::of(true);
        assert!(turn.over() && !other.over());
        let (name, search) = split(Some(on));
        assert_eq!(search.as_deref(), Some("token"));
        let mut back = take(name.expect("a name")).expect("still kept");
        assert_eq!(back.running.len(), 0);
        assert_eq!(back.waiting.front().map(|(at, _)| *at), Some(2));
        assert!(
            back.hear(turn, |v| every_other(v, ""), |_| false)
                .await
                .is_empty()
        );
        let rest = back.hear(other, |v| every_other(v, ""), |_| false).await;
        assert_eq!(rest[0].id, "v2");
        assert!(take(name.expect("a name")).is_none());
    }

    #[tokio::test]
    async fn a_channel_that_filled_its_share_is_not_asked_about() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        let mut list = Listening::new(Some(1));
        let of = |id: usize, channel: &str| VideoSummary {
            channel: channel.into(),
            ..video(id)
        };
        list.add(vec![of(0, "a"), of(0, "a"), of(2, "b")], 0);
        let kept = list.hear(turn, |v| every_other(v, ""), |_| false).await;
        let kept = list.few_of(kept);
        assert_eq!(ids(&kept), ["v0", "v2"]);
        list.add(vec![of(4, "a"), of(6, "c")], 0);
        let kept = list.hear(turn, |v| every_other(v, ""), |_| false).await;
        assert_eq!(ids(&kept), ["v6"]);
        assert_eq!(list.heard.asked, 3);
        assert!(list.done());
    }

    #[test]
    fn a_continuation_of_youtube_is_left_as_it_is() {
        assert_eq!(split(None), (None, None));
        assert_eq!(split(Some("1:abc".into())), (None, Some("1:abc".into())));
        assert_eq!(split(Some("~7\n".into())), (Some(7), None));
        assert_eq!(
            split(Some("~7\n0:x\ny".into())),
            (Some(7), Some("0:x\ny".into()))
        );
    }

    #[test]
    fn only_a_few_lists_are_kept() {
        let _alone = ALONE.blocking_lock();
        let turn = Turn::of(true);
        let on: Vec<_> = (0..=LISTS_MOST)
            .map(|_| {
                split(Some(keep(Listening::new(None), None, turn)))
                    .0
                    .expect("a name")
            })
            .collect();
        assert!(take(on[0]).is_none());
        assert!(on[1..].iter().all(|name| take(*name).is_some()));
    }

    #[tokio::test]
    async fn videos_told_by_their_texts_come_behind_those_heard() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        // Every fourth is heard, the rest told by their texts.
        let ask = |v: VideoSummary| async move {
            let id: usize = v.id[1..].parse().expect("a number");
            tokio::time::sleep(Duration::from_millis(2)).await;
            Checked {
                kept: true,
                heard: id.is_multiple_of(4),
                by: if id.is_multiple_of(4) {
                    "audio fr"
                } else {
                    "text fr"
                }
                .into(),
                ..Checked::default()
            }
        };
        let text_told = |v: &VideoSummary| {
            let id: usize = v.id[1..].parse().expect("a number");
            !id.is_multiple_of(4)
        };
        let mut list = list(40);
        let first = list.hear(turn, ask, |_| false).await;
        assert!(first.len() >= HELD_MOST && !list.done());
        assert!(first.is_sorted_by_key(text_told));
        let mut all = first.len();
        while !list.done() {
            all += list.hear(turn, ask, |_| false).await.len();
        }
        assert_eq!(all, 40);
        assert_eq!(list.checked, 40);
        assert_eq!(list.told["audio fr"], 10);
        assert_eq!(list.told["text fr"], 30);
    }

    #[tokio::test]
    async fn texts_alone_do_not_wait_for_a_slow_answer() {
        let _alone = ALONE.lock().await;
        let turn = Turn::of(true);
        let mut list = list(2);
        let ask = |v: VideoSummary| async move {
            let wait = if v.id == "v1" { 60_000 } else { 2 };
            tokio::time::sleep(Duration::from_millis(wait)).await;
            Checked {
                kept: true,
                ..Checked::default()
            }
        };
        let started = Instant::now();
        assert_eq!(ids(&list.hear(turn, ask, |_| false).await), ["v0"]);
        assert!(started.elapsed() < HELD_FOR * 2);
    }
}
