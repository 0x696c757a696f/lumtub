//! The home page's "For you" (lib/app/home_feed.dart `HomeFeed`), worked
//! out on this computer: four lanes (long-term interests, recent
//! interests, exploration, new and popular) gathered from what YouTube
//! suggests next to videos watched or kept, the channels watched most, the
//! followed channels and a few searches, each lane ranked by the core's
//! taste (`taste::recommend`) and mixed in its share (`feed_mix::mix`).

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use lumtub_discover::{feed_mix, taste};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::search::VideoSummary;
use crate::youtube::message;

/// What a reason's kind and its text are joined with (`FeedReason`).
const REASON_MARK: char = '\u{1f}';

/// The most history entries the long-term taste reads.
const TASTE_HISTORY: usize = 600;
/// The most history entries left out of the feed as already seen.
const SEEN: usize = 200;
/// The most videos one lane ranks, and the most one ranking gives.
const LANE_MOST: usize = 200;
const FEED_MOST: usize = 240;
/// The most of the account's YouTube home feed read beside Lumtub's own
/// picks, and as the feed alone (`HomeFeed.youtubeOnlyLimit`).
const YOUTUBE_MIXED: usize = 40;
const YOUTUBE_ALONE: usize = 200;
/// A followed channel's video is new this long, in seconds.
const NEW: f64 = 48.0 * 3600.0;
/// The longest title quoted in a reason, in characters.
const QUOTE: usize = 24;

/// A video in the history, newest first, with how much of it was watched.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Watched {
    pub video: VideoSummary,
    /// 0 to 1, when known.
    pub fraction: Option<f64>,
}

/// What "For you" is worked out from.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ForYouAsk {
    /// The watch history, newest first.
    pub history: Vec<Watched>,
    /// Videos kept in Favorites.
    pub favorites: Vec<VideoSummary>,
    /// The followed channels' ids.
    pub followed: Vec<String>,
    /// The followed channels' newest videos, already loaded.
    pub subscriptions: Vec<VideoSummary>,
    /// Words searched for, newest first.
    pub searches: Vec<String>,
    /// Videos marked "Not interested".
    pub hidden: Vec<String>,
    /// Channels (ids, or `name:` and the name) marked "Not interested",
    /// once for each time.
    pub hidden_channels: Vec<String>,
    /// "Popular" in the interface language, searched for this week's
    /// popular videos.
    pub popular: String,
    /// Shorts in For you (`FeedLevel`): `off` (any), `reduce` (fewer) or
    /// `drop` (don't recommend).
    pub shorts: String,
    /// The browser sign-in is there, whose home page YouTube fills.
    pub account: bool,
    /// Where the videos come from (`FeedSource`): `mixed`, `youtube` or
    /// `local`.
    pub source: String,
}

/// The sources read for an ask: Lumtub's own, the account's YouTube home
/// feed, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Sources {
    #[default]
    Own,
    Mixed,
    Youtube,
}

impl ForYouAsk {
    /// Signed out, "YouTube only" falls back to Lumtub's own picks.
    pub(crate) fn sources(&self) -> Sources {
        match self.source.as_str() {
            _ if !self.account => Sources::Own,
            "local" => Sources::Own,
            "youtube" => Sources::Youtube,
            _ => Sources::Mixed,
        }
    }
}

/// What a Short of a `reduce` level loses in rank (`FeedMix.reducePenalty`).
const REDUCE_PENALTY: f64 = 2.5;

/// The rank [video] loses for being a Short at [level]; none drops it.
pub(crate) fn shorts_penalty(level: &str, video: &VideoSummary) -> Option<f64> {
    if level == "off" || video.live {
        return Some(0.0);
    }
    let info = lumtub_extractor::filter::ShortInfo {
        text: video.title.clone(),
        duration: video.seconds.filter(|s| *s > 0.0).map(|s| s as i64),
        listed: crate::filters::listed_short(&video.id),
        ..Default::default()
    };
    match (lumtub_extractor::filter::is_short(&info), level) {
        (false, _) => Some(0.0),
        (true, "drop") => None,
        (true, _) => Some(REDUCE_PENALTY),
    }
}

/// The feed: the videos in order and, for each, why it is there: its kind
/// (`following`, `related`, ...), [REASON_MARK], then a message
/// (`trMessage`).
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ForYou {
    pub videos: Vec<VideoSummary>,
    pub reasons: Vec<String>,
    /// The first video seen before the last refresh, where "You were here
    /// last time" goes; empty when the feed was not refreshed that way.
    pub seen_from: String,
    /// More videos may still come at the end (`HomeFeed.canGrow`).
    pub can_grow: bool,
}

/// The four lanes (`FeedLane`): their shares and ranking weights
/// (channel, title, fresh, views, novelty).
const LANES: [(f64, [f64; 5]); 4] = [
    (0.35, [0.8, 0.6, 0.3, 0.3, 0.0]),
    (0.30, [0.5, 0.9, 0.3, 0.2, 0.0]),
    (0.20, [0.0, 0.3, 0.2, 0.5, 0.5]),
    (0.15, [0.3, 0.2, 1.2, 0.6, 0.0]),
];
const LONG_TERM: usize = 0;
const RECENT: usize = 1;
const EXPLORE: usize = 2;
const FRESH: usize = 3;

/// How much each source counts (`RecommendSource`).
const RELATED: f64 = 1.0;
const SUBSCRIPTION: f64 = 0.9;
const CHANNEL: f64 = 0.7;
const TOPIC: f64 = 0.5;

/// A video one source suggested, for one lane.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Candidate {
    pub(crate) video: VideoSummary,
    pub(crate) lane: usize,
    /// Its source's weight times its seed's.
    pub(crate) weight: f64,
    pub(crate) reason: String,
}

/// Where a source reads its videos from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fetch {
    /// What YouTube suggests next to a video.
    Related(String),
    /// A channel's newest uploads.
    Uploads(String),
    /// This week's most watched about some words.
    Search(String),
    /// The account's own YouTube home feed, at most so many videos.
    Account(usize),
}

/// One source to read: what it gives goes to [Job::lane], at most
/// [Job::limit] of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Job {
    pub(crate) fetch: Fetch,
    pub(crate) lane: usize,
    pub(crate) weight: f64,
    pub(crate) limit: usize,
    pub(crate) reason: String,
}

impl Job {
    /// The candidates of what [videos] the source gave.
    pub(crate) fn candidates(&self, videos: Vec<VideoSummary>) -> Vec<Candidate> {
        videos
            .into_iter()
            .filter(|v| v.kind == "video")
            .take(self.limit)
            .map(|video| {
                let reason = self.reason.replace("{channel}", &video.channel);
                Candidate {
                    video,
                    lane: self.lane,
                    weight: self.weight,
                    reason,
                }
            })
            .collect()
    }
}

pub(crate) fn reason(kind: &str, text: &str, args: &[&str]) -> String {
    format!("{kind}{REASON_MARK}{}", message(text, args))
}

pub(crate) fn quote(title: &str) -> String {
    let mut short: String = title.chars().take(QUOTE).collect();
    if short.len() < title.len() {
        short.push('…');
    }
    short
}

/// The channel key the taste knows a video by (`TasteProfile.channelKey`).
pub(crate) fn channel_key(video: &VideoSummary) -> String {
    if video.channel_id.is_empty() {
        format!("name:{}", video.channel)
    } else {
        video.channel_id.clone()
    }
}

/// Whether [watched] was left within the first seconds.
fn skipped(watched: &Watched) -> bool {
    watched
        .fraction
        .is_some_and(|f| f < 0.15 && watched.video.seconds.is_some_and(|s| f * s < 45.0))
}

/// The long-term taste (the whole history, favourites, follows and
/// searches) and the recent one (the last few videos and searches), as
/// `HomeFeed._learnTastes` makes them.
pub(crate) fn tastes(ask: &ForYouAsk) -> Option<(taste::Taste, taste::Taste)> {
    let watched = |items: &[Watched]| -> Vec<Value> {
        items
            .iter()
            .map(|w| {
                json!({"k": channel_key(&w.video), "t": w.video.title, "f": w.fraction,
                    "skip": skipped(w)})
            })
            .collect()
    };
    let kept: Vec<Value> = ask
        .favorites
        .iter()
        .map(|v| json!({"k": channel_key(v), "t": v.title}))
        .collect();
    let long = taste::taste_of(json!({
        "history": watched(&ask.history[..ask.history.len().min(TASTE_HISTORY)]),
        "favorites": kept,
        "followed": ask.followed,
        "searches": ask.searches,
        "decay": 0.97,
    }))?;
    let recent = taste::taste_of(json!({
        "history": watched(&ask.history[..ask.history.len().min(10)]),
        "searches": &ask.searches[..ask.searches.len().min(3)],
        "decay": 0.7,
    }))?;
    Some((long, recent))
}

/// The followed channels' videos as candidates, and the sources to read at
/// `now`, in seconds since 1970 (`HomeFeed._refresh`, `_gatherOwn`).
pub(crate) fn plan(ask: &ForYouAsk, long: &taste::Taste, now: f64) -> (Vec<Candidate>, Vec<Job>) {
    let account = |limit| Job {
        fetch: Fetch::Account(limit),
        lane: LONG_TERM,
        weight: RELATED,
        limit,
        reason: reason("youtube", "Recommended by YouTube", &[]),
    };
    let mut jobs = match ask.sources() {
        Sources::Youtube => return (Vec::new(), vec![account(YOUTUBE_ALONE)]),
        Sources::Mixed => vec![account(YOUTUBE_MIXED)],
        Sources::Own => Vec::new(),
    };
    let candidates = ask
        .subscriptions
        .iter()
        .take(80)
        .map(|video| {
            let new = video.published.is_some_and(|at| now - at < NEW);
            let (lane, kind, text) = if new {
                (FRESH, "justPosted", "{0} you follow just posted")
            } else {
                (LONG_TERM, "following", "{0} you follow")
            };
            Candidate {
                video: video.clone(),
                lane,
                weight: SUBSCRIPTION,
                reason: reason(kind, text, &[&video.channel]),
            }
        })
        .collect();
    let mut asked: HashSet<&str> = HashSet::new();
    // Recent: what the last few videos were about.
    for (i, seed) in ask.history.iter().take(3).enumerate() {
        asked.insert(&seed.video.id);
        jobs.push(Job {
            fetch: Fetch::Related(seed.video.id.clone()),
            lane: RECENT,
            weight: RELATED * (1.0 - i as f64 * 0.1),
            limit: 15,
            reason: reason(
                "related",
                "Viewers of \"{0}\" also watched",
                &[&quote(&seed.video.title)],
            ),
        });
    }
    // Long-term: older favourites and the channels watched most.
    let older = ask.history.iter().skip(3).take(3).map(|w| &w.video);
    for seed in ask.favorites.iter().take(3).chain(older) {
        if !asked.insert(&seed.id) {
            continue;
        }
        jobs.push(Job {
            fetch: Fetch::Related(seed.id.clone()),
            lane: LONG_TERM,
            weight: RELATED * 0.8,
            limit: 10,
            reason: reason(
                "similar",
                "Similar to \"{0}\", which you liked",
                &[&quote(&seed.title)],
            ),
        });
    }
    let followed: HashSet<&str> = ask.followed.iter().map(String::as_str).collect();
    for key in long
        .top_channels(10)
        .into_iter()
        .filter(|k| crate::channel::is_channel_id(k) && !followed.contains(k))
        .take(3)
    {
        jobs.push(Job {
            fetch: Fetch::Uploads(key.to_owned()),
            lane: LONG_TERM,
            weight: CHANNEL,
            limit: 8,
            reason: reason("oftenWatched", "You often watch {0}", &["{channel}"]),
        });
    }
    if let Some(query) = ask.searches.first() {
        jobs.push(Job {
            fetch: Fetch::Search(query.clone()),
            lane: RECENT,
            weight: TOPIC * 0.9,
            limit: 10,
            reason: reason("searched", "You recently searched \"{0}\"", &[query]),
        });
    }
    // Explore: the interests past the strongest few.
    let words = long.top_words(10);
    for pair in words
        .get(4..words.len().min(8))
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
    {
        let query = pair.join(" ");
        jobs.push(Job {
            reason: reason("explore", "Explore: \"{0}\"", &[&query]),
            fetch: Fetch::Search(query),
            lane: EXPLORE,
            weight: TOPIC,
            limit: 10,
        });
    }
    // New and popular: this week's most watched about the main interest,
    // and in general.
    if words.len() >= 2 {
        let query = words[..2].join(" ");
        jobs.push(Job {
            reason: reason("popular", "Popular this week: \"{0}\"", &[&query]),
            fetch: Fetch::Search(query),
            lane: FRESH,
            weight: TOPIC,
            limit: 10,
        });
    }
    if !ask.popular.is_empty() {
        jobs.push(Job {
            fetch: Fetch::Search(ask.popular.clone()),
            lane: FRESH,
            weight: TOPIC * 0.8,
            limit: 12,
            reason: reason("popular", "Popular this week", &[]),
        });
    }
    (candidates, jobs)
}

/// [candidates] ranked lane by lane by [tastes] and mixed in the lanes'
/// shares, without the videos watched, marked "Not interested" or in
/// `shown`; [seed] changes the chance mixed in (Shuffle).
pub(crate) fn rank(
    ask: &ForYouAsk,
    tastes: &(taste::Taste, taste::Taste),
    candidates: &[Candidate],
    seed: i64,
    shown: &HashSet<String>,
) -> ForYou {
    let mut taken: HashSet<&str> = ask
        .history
        .iter()
        .take(SEEN)
        .map(|w| w.video.id.as_str())
        .collect();
    taken.extend(ask.hidden.iter().map(String::as_str));
    taken.extend(shown.iter().map(String::as_str));
    // YouTube's picks alone keep YouTube's order: only what was shown,
    // dismissed or set to be dropped is left out.
    if ask.sources() == Sources::Youtube {
        let (videos, reasons) = candidates
            .iter()
            .filter(|c| {
                !taken.contains(c.video.id.as_str())
                    && c.video.starts.is_none()
                    && shorts_penalty(&ask.shorts, &c.video).is_some()
                    && crate::filters::keep(&c.video)
            })
            .map(|c| (c.video.clone(), c.reason.clone()))
            .unzip();
        return ForYou {
            videos,
            reasons,
            ..ForYou::default()
        };
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    // Each lane's picks: the video, and the reason of the candidate the
    // core chose to explain it (the same video from another source).
    let mut lanes: Vec<Vec<(&Candidate, &str)>> = vec![Vec::new(); LANES.len()];
    for (lane, (_, weights)) in LANES.iter().enumerate() {
        let (kept, penalties): (Vec<&Candidate>, Vec<f64>) = candidates
            .iter()
            .filter(|c| c.lane == lane && !taken.contains(c.video.id.as_str()))
            // A stream not started yet has nothing to watch.
            .filter(|c| c.video.starts.is_none())
            .filter_map(|c| Some((c, shorts_penalty(&ask.shorts, &c.video)?)))
            .unzip();
        let rows: Vec<Value> = kept
            .iter()
            .zip(&penalties)
            .map(|(c, penalty)| {
                let key = channel_key(&c.video);
                let hidden = ask.hidden_channels.iter().filter(|k| **k == key).count();
                json!({"id": c.video.id, "k": key, "t": c.video.title, "s": c.weight,
                    "p": 0.6 * hidden as f64 + penalty, "v": c.video.views, "d": c.video.seconds,
                    "a": c.video.published.map(|at| ((now - at) / 3600.0).max(0.0))})
            })
            .collect();
        let taste = if lane == RECENT { &tastes.1 } else { &tastes.0 };
        let [channel, title, fresh, views, novelty] = *weights;
        let ranking = json!({
            "candidates": rows,
            "weights": {"channel": channel, "title": title, "fresh": fresh, "views": views, "novelty": novelty},
            "count": LANE_MOST,
            "seed": seed * 31 + lane as i64,
        });
        lanes[lane] = taste::recommend(taste, ranking)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(video, why)| {
                let pick = *kept.get(video)?;
                let reason = kept.get(why).map_or(&pick.reason, |c| &c.reason);
                Some((pick, reason.as_str()))
            })
            .collect();
    }
    let page = feed_mix::mix(&feed_mix::Mix {
        shares: LANES.iter().map(|(share, _)| *share).collect(),
        lanes: lanes
            .iter()
            .map(|l| l.iter().map(|(c, _)| c.video.id.clone()).collect())
            .collect(),
        count: FEED_MOST,
        taken: Vec::new(),
        placed: Vec::new(),
    });
    let mut feed = ForYou::default();
    for (lane, at) in page.picks {
        let Some((pick, reason)) = lanes.get(lane).and_then(|l| l.get(at)) else {
            continue;
        };
        if !crate::filters::keep(&pick.video) {
            continue;
        }
        feed.videos.push(pick.video.clone());
        feed.reasons.push((*reason).to_owned());
    }
    feed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(id: &str, title: &str, channel_id: &str) -> VideoSummary {
        VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: id.into(),
            kind: "video".into(),
            title: title.into(),
            channel: "Channel".into(),
            channel_id: channel_id.into(),
            seconds: Some(600.0),
            views: Some(1000.0),
            live: false,
            length: "10:00".into(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    const CHANNEL: &str = "UCaaaaaaaaaaaaaaaaaaaaaa";

    fn ask() -> ForYouAsk {
        ForYouAsk {
            history: (0..8)
                .map(|i| Watched {
                    video: video(
                        &format!("watched{i:04}"),
                        "Gregorian chant in Latin",
                        CHANNEL,
                    ),
                    fraction: Some(0.9),
                })
                .collect(),
            searches: vec!["byzantine liturgy".into()],
            popular: "Popular".into(),
            shorts: "reduce".into(),
            ..ForYouAsk::default()
        }
    }

    #[test]
    fn the_history_and_searches_plan_the_sources() {
        let ask = ask();
        let tastes = tastes(&ask).expect("tastes");
        let (_, jobs) = plan(&ask, &tastes.0, 0.0);
        let related: Vec<_> = jobs
            .iter()
            .filter(|j| matches!(j.fetch, Fetch::Related(_)))
            .collect();
        assert_eq!(related.len(), 6);
        assert_eq!(related[0].lane, RECENT);
        assert!(
            jobs.iter()
                .any(|j| j.fetch == Fetch::Uploads(CHANNEL.into()))
        );
        assert!(
            jobs.iter()
                .any(|j| j.fetch == Fetch::Search("byzantine liturgy".into()))
        );
        assert!(
            jobs.iter()
                .any(|j| j.fetch == Fetch::Search("Popular".into()) && j.lane == FRESH)
        );
    }

    #[test]
    fn the_account_is_a_source_where_the_setting_and_the_sign_in_say_so() {
        let mut ask = ask();
        let read = |ask: &ForYouAsk| {
            let tastes = tastes(ask).expect("tastes");
            plan(ask, &tastes.0, 0.0).1
        };
        let account = |jobs: &[Job]| {
            jobs.iter().find_map(|j| match j.fetch {
                Fetch::Account(limit) => Some(limit),
                _ => None,
            })
        };
        ask.source = "youtube".into();
        assert_eq!(account(&read(&ask)), None);
        ask.account = true;
        let alone = read(&ask);
        assert_eq!((account(&alone), alone.len()), (Some(YOUTUBE_ALONE), 1));
        ask.source = "mixed".into();
        let mixed = read(&ask);
        assert_eq!(account(&mixed), Some(YOUTUBE_MIXED));
        assert!(mixed.len() > 1);
        ask.source = "local".into();
        assert_eq!(account(&read(&ask)), None);
    }

    #[test]
    fn youtube_alone_keeps_its_order() {
        let mut ask = ask();
        ask.account = true;
        ask.source = "youtube".into();
        ask.hidden = vec!["hidden00000".into()];
        let tastes = tastes(&ask).expect("tastes");
        let job = plan(&ask, &tastes.0, 0.0).1.remove(0);
        let candidates = job.candidates(vec![
            video("zebra000000", "Cooking", "c"),
            video("hidden00000", "Gregorian chant", CHANNEL),
            video("chant000000", "Gregorian chant", CHANNEL),
        ]);
        let feed = rank(&ask, &tastes, &candidates, 0, &HashSet::new());
        let ids: Vec<_> = feed.videos.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["zebra000000", "chant000000"]);
    }

    #[test]
    fn a_followed_channels_new_video_is_told_apart() {
        let mut ask = ask();
        let mut new = video("new00000000", "Vespers", CHANNEL);
        new.published = Some(1_000_000.0);
        let mut old = video("old00000000", "Lauds", CHANNEL);
        old.published = Some(1_000_000.0 - NEW);
        ask.subscriptions = vec![new, old];
        let tastes = tastes(&ask).expect("tastes");
        let (followed, _) = plan(&ask, &tastes.0, 1_000_000.0 + 60.0);
        assert_eq!((followed[0].lane, followed[1].lane), (FRESH, LONG_TERM));
        assert!(followed[0].reason.starts_with("justPosted"));
    }

    #[test]
    fn the_feed_leaves_out_what_was_watched_or_hidden_and_says_why() {
        let mut ask = ask();
        ask.hidden = vec!["hidden00000".into()];
        let tastes = tastes(&ask).expect("tastes");
        let job = Job {
            fetch: Fetch::Related("watched0000".into()),
            lane: RECENT,
            weight: 1.0,
            limit: 15,
            reason: reason("related", "Viewers of \"{0}\" also watched", &["x"]),
        };
        let candidates = job.candidates(vec![
            video("watched0001", "Gregorian chant", CHANNEL),
            video("hidden00000", "Gregorian chant", CHANNEL),
            video("fresh000001", "Gregorian chant at Solesmes", CHANNEL),
        ]);
        let feed = rank(&ask, &tastes, &candidates, 0, &HashSet::new());
        let ids: Vec<_> = feed.videos.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["fresh000001"]);
        assert!(feed.reasons[0].starts_with("related\u{1f}Viewers of"));
    }

    #[test]
    fn shorts_rank_lower_or_go_by_the_level() {
        let mut short = video("s", "Quick tip #shorts", "c");
        short.seconds = Some(40.0);
        let long = video("l", "A whole lecture", "c");
        assert_eq!(shorts_penalty("reduce", &short), Some(REDUCE_PENALTY));
        assert_eq!(shorts_penalty("drop", &short), None);
        assert_eq!(shorts_penalty("off", &short), Some(0.0));
        assert_eq!(shorts_penalty("drop", &long), Some(0.0));
    }

    #[test]
    fn long_titles_are_cut_in_reasons() {
        assert_eq!(quote("short"), "short");
        assert_eq!(quote(&"a".repeat(50)).chars().count(), QUOTE + 1);
    }

    #[test]
    fn streams_not_started_are_left_out() {
        let mut ask = ask();
        let mut soon = video("soon0000000", "Vespers", CHANNEL);
        soon.starts = Some(2e12);
        ask.subscriptions = vec![soon];
        let tastes = tastes(&ask).expect("tastes");
        let (candidates, _) = plan(&ask, &tastes.0, 0.0);
        let feed = rank(&ask, &tastes, &candidates, 1, &HashSet::new());
        assert!(feed.videos.is_empty());
    }

    #[test]
    fn a_video_left_at_once_counts_as_skipped() {
        let left = |fraction, seconds| {
            skipped(&Watched {
                video: VideoSummary {
                    seconds: Some(seconds),
                    ..Default::default()
                },
                fraction: Some(fraction),
            })
        };
        assert!(left(0.05, 600.0));
        assert!(!left(0.1, 6000.0));
        assert!(!left(0.5, 30.0));
    }
}
