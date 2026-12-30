//! What plays next (lib/play_queue.dart, lib/app/queue_actions.dart): the
//! play queue of videos lined up by hand, and Up next, the list the playing
//! video came from. The page keeps both lists; these work out their changes
//! over ids and counts. A list that changes comes back as the places in the
//! old one its new entries came from.

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

use nsh_core::prelude::*;

use crate::search::VideoSummary;

/// The most videos the play queue holds; the Flutter app has no limit.
const MOST_QUEUED: usize = 500;
/// How many videos played before the playing one are kept.
const PLAYED: usize = 50;

/// The videos played before the playing one, the latest last.
static HISTORY: Mutex<VecDeque<VideoSummary>> = Mutex::new(VecDeque::new());

/// A play queue with one more video, or without room for it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Enqueued {
    /// The new queue, as places in the old one; the place after its last is
    /// the new video.
    pub order: Vec<f64>,
    /// `added`, `present` when the queue held the video already, or `full`.
    pub status: String,
}

/// The play queue and Up next.
#[module]
pub struct Queue;

#[module]
impl Queue {
    /// Keeps `video`, left for another one, for [Queue::previous].
    pub fn played(video: VideoSummary) {
        let mut history = HISTORY.lock().expect("lock poisoned by a panic");
        history.push_back(video);
        if history.len() > PLAYED {
            history.pop_front();
        }
    }

    /// Takes back the video played before this one (`playPrevious`).
    pub fn previous() -> Option<VideoSummary> {
        HISTORY.lock().expect("lock poisoned by a panic").pop_back()
    }

    /// Whether a video was played before this one ([Queue::previous]).
    pub fn has_previous() -> bool {
        !HISTORY.lock().expect("lock poisoned by a panic").is_empty()
    }

    /// The place before `current` in `ids`, the list it came from.
    pub fn before(ids: Vec<String>, current: String) -> Option<f64> {
        let at = ids.iter().position(|id| *id == current)?;
        at.checked_sub(1).map(|at| at as f64)
    }

    /// Where Up next starts in `ids`, the list the playing video `current`
    /// (empty for none) came from: after it, or at the first when it is not
    /// in the list; nothing plays next when none plays.
    pub fn up_next(ids: Vec<String>, current: String) -> f64 {
        if current.is_empty() {
            return ids.len() as f64;
        }
        ids.iter()
            .position(|id| *id == current)
            .map_or(0, |at| at + 1) as f64
    }

    /// The places in `ids` left after taking `leaving` off Up next; the
    /// video playing now, `current`, stays.
    pub fn leave(ids: Vec<String>, leaving: Vec<String>, current: String) -> Vec<f64> {
        let leaving: HashSet<_> = leaving.iter().collect();
        (0..ids.len())
            .filter(|&at| !leaving.contains(&ids[at]) || ids[at] == current)
            .map(|at| at as f64)
            .collect()
    }

    /// The ids of the videos of the channel `id` called `name`: a video
    /// that names no channel id is the channel's by its name.
    pub fn of_channel(videos: Vec<VideoSummary>, id: String, name: String) -> Vec<String> {
        videos
            .into_iter()
            .filter(|v| {
                if v.channel_id.is_empty() {
                    !name.is_empty() && v.channel == name
                } else {
                    v.channel_id == id
                }
            })
            .map(|v| v.id)
            .collect()
    }

    /// The list `ids` Up next with `next` taken off the play queue put
    /// after the video playing now, `current`, so the list carries on
    /// after it; none when the list does not hold `current`. The place
    /// after the last is `next`.
    pub fn taken(ids: Vec<String>, current: String, next: String) -> Option<Vec<f64>> {
        let mut order: Vec<f64> = (0..ids.len())
            .filter(|&i| ids[i] != next)
            .map(|i| i as f64)
            .collect();
        let at = order.iter().position(|&i| ids[i as usize] == current)?;
        order.insert(at + 1, ids.len() as f64);
        Some(order)
    }

    /// The play queue `ids` with the video `id` put first, or last unless
    /// it is queued already; none is added to a full queue.
    pub fn enqueue(ids: Vec<String>, id: String, first: bool) -> Enqueued {
        let held = ids.iter().position(|other| *other == id);
        let same: Vec<f64> = (0..ids.len()).map(|at| at as f64).collect();
        if held.is_none() && ids.len() >= MOST_QUEUED {
            return Enqueued {
                order: same,
                status: "full".into(),
            };
        }
        let status = if held.is_some() { "present" } else { "added" };
        let mut order = same;
        match (first, held) {
            (true, Some(at)) => {
                order.remove(at);
                order.insert(0, at as f64);
            }
            (true, None) => order.insert(0, ids.len() as f64),
            (false, None) => order.push(ids.len() as f64),
            (false, Some(_)) => {}
        }
        Enqueued {
            order,
            status: status.into(),
        }
    }

    /// A list of `len` entries with the one at `from` moved to `to`, the
    /// place it has after the move, as places in the old list.
    pub fn moved(len: f64, from: f64, to: f64) -> Vec<f64> {
        let mut order: Vec<f64> = (0..len as usize).map(|at| at as f64).collect();
        if from >= 0.0 && from < len {
            let moving = order.remove(from as usize);
            let at = to.clamp(0.0, len - 1.0);
            order.insert(at as usize, moving);
        }
        order
    }

    /// Whether something plays after the playing video: a queued video, one
    /// Up next, or a related one (`hasNext`).
    pub fn has_next(queued: f64, up_next: f64, related: f64) -> bool {
        queued > 0.0 || up_next > 0.0 || related > 0.0
    }

    /// Whether another video plays once this one ends, by the play `order`
    /// (`stopsAfterEnd`).
    pub fn goes_on(order: String, queued: f64, up_next: f64, related: f64) -> bool {
        if queued > 0.0 {
            return true;
        }
        match order.as_str() {
            "pause" => false,
            "listOrder" => up_next > 0.0,
            "autoPlayRelated" => Self::has_next(queued, up_next, related),
            _ => true,
        }
    }

    /// Where the Next button goes (`playNext`): `queued`, the first of the
    /// play queue; `next`, the first Up next; `related`, the first related
    /// video, which becomes the list; else `none`.
    pub fn next(queued: f64, up_next: f64, related: f64) -> String {
        let source = if queued > 0.0 {
            "queued"
        } else if up_next > 0.0 {
            "next"
        } else if related > 0.0 {
            "related"
        } else {
            "none"
        };
        source.into()
    }

    /// What plays once the video ends, by the play `order` (`_playAfterEnd`),
    /// named as [Queue::next] does, or `first`, the first of the `listed`
    /// list, to go round again, or `replay`, the video from its start.
    pub fn after_end(
        order: String,
        queued: f64,
        up_next: f64,
        listed: f64,
        related: f64,
    ) -> String {
        if queued > 0.0 {
            return "queued".into();
        }
        match order.as_str() {
            "listOrder" if up_next > 0.0 => "next".into(),
            "listCycle" if up_next > 0.0 => "next".into(),
            "listCycle" if listed > 1.0 => "first".into(),
            // Alone, or in no list: the video itself goes round.
            "listCycle" => "replay".into(),
            "autoPlayRelated" => Self::next(queued, up_next, related),
            _ => "none".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &str) -> Vec<String> {
        list.split_whitespace().map(str::to_owned).collect()
    }

    fn places(order: &[f64]) -> Vec<usize> {
        order.iter().map(|&at| at as usize).collect()
    }

    #[test]
    fn the_last_videos_played_come_back_latest_first() {
        let video = |id: usize| VideoSummary {
            age: None,
            id: id.to_string(),
            kind: "video".into(),
            title: String::new(),
            channel: String::new(),
            channel_id: String::new(),
            seconds: None,
            views: None,
            live: false,
            starts: None,
            published: None,
            members: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        };
        for id in 0..PLAYED + 1 {
            Queue::played(video(id));
        }
        let back: Vec<String> = std::iter::from_fn(Queue::previous).map(|v| v.id).collect();
        assert_eq!((back.len(), back[0].as_str()), (PLAYED, "50"));
        assert_eq!(Queue::before(ids("a b"), "b".into()), Some(0.0));
        assert_eq!(Queue::before(ids("a b"), "a".into()), None);
        assert_eq!(Queue::before(ids("a b"), "z".into()), None);
    }

    #[test]
    fn up_next_starts_after_the_playing_video() {
        assert_eq!(Queue::up_next(ids("a b c"), "b".into()), 2.0);
        assert_eq!(Queue::up_next(ids("a b c"), "c".into()), 3.0);
        assert_eq!(Queue::up_next(ids("a b c"), "z".into()), 0.0);
        assert_eq!(Queue::up_next(ids("a b c"), String::new()), 3.0);
    }

    #[test]
    fn leaving_keeps_the_video_playing() {
        let kept = Queue::leave(ids("a b c d"), ids("a b d"), "b".into());
        assert_eq!(places(&kept), [1, 2]);
        assert_eq!(Queue::leave(ids("a b"), ids(""), "z".into()).len(), 2);
    }

    #[test]
    fn a_channel_is_found_by_its_id_or_else_its_name() {
        let video = |id: &str, channel_id: &str, channel: &str| VideoSummary {
            age: None,
            id: id.into(),
            kind: "video".into(),
            title: String::new(),
            channel: channel.into(),
            channel_id: channel_id.into(),
            seconds: None,
            views: None,
            live: false,
            starts: None,
            published: None,
            members: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        };
        let list = vec![
            video("a", "UC1", "One"),
            video("b", "UC2", "One"),
            video("c", "", "One"),
            video("d", "", ""),
        ];
        assert_eq!(
            Queue::of_channel(list.clone(), "UC1".into(), "One".into()),
            ids("a c")
        );
        assert_eq!(
            Queue::of_channel(list, "UC9".into(), String::new()),
            ids("")
        );
    }

    #[test]
    fn a_taken_video_goes_after_the_playing_one() {
        let order = Queue::taken(ids("a b c d"), "b".into(), "d".into()).unwrap();
        assert_eq!(places(&order), [0, 1, 4, 2]);
        // A video already ahead in the list moves, not repeats.
        let order = Queue::taken(ids("a b c d"), "c".into(), "a".into()).unwrap();
        assert_eq!(places(&order), [1, 2, 4, 3]);
        assert_eq!(Queue::taken(ids("a b"), "z".into(), "c".into()), None);
    }

    #[test]
    fn queueing_puts_a_video_first_or_last() {
        let first = Queue::enqueue(ids("a b c"), "c".into(), true);
        assert_eq!(
            (places(&first.order), first.status.as_str()),
            (vec![2, 0, 1], "present")
        );
        let first = Queue::enqueue(ids("a b"), "n".into(), true);
        assert_eq!(
            (places(&first.order), first.status.as_str()),
            (vec![2, 0, 1], "added")
        );
        let last = Queue::enqueue(ids("a b"), "n".into(), false);
        assert_eq!(
            (places(&last.order), last.status.as_str()),
            (vec![0, 1, 2], "added")
        );
        let last = Queue::enqueue(ids("a b"), "a".into(), false);
        assert_eq!(
            (places(&last.order), last.status.as_str()),
            (vec![0, 1], "present")
        );
    }

    #[test]
    fn the_queue_stops_at_its_limit() {
        let full: Vec<String> = (0..MOST_QUEUED).map(|n| n.to_string()).collect();
        for first in [true, false] {
            let added = Queue::enqueue(full.clone(), "new".into(), first);
            assert_eq!(added.status, "full");
            assert_eq!(added.order.len(), MOST_QUEUED);
        }
        // One already queued still moves up.
        let moved = Queue::enqueue(full.clone(), "7".into(), true);
        assert_eq!((moved.order[0], moved.status.as_str()), (7.0, "present"));
        let room = Queue::enqueue(full[1..].to_vec(), "new".into(), false);
        assert_eq!(
            (room.order.len(), room.status.as_str()),
            (MOST_QUEUED, "added")
        );
    }

    #[test]
    fn moving_clamps_and_ignores_a_missing_entry() {
        assert_eq!(places(&Queue::moved(4.0, 0.0, 2.0)), [1, 2, 0, 3]);
        assert_eq!(places(&Queue::moved(4.0, 3.0, -5.0)), [3, 0, 1, 2]);
        assert_eq!(places(&Queue::moved(3.0, 1.0, 9.0)), [0, 2, 1]);
        assert_eq!(places(&Queue::moved(3.0, 3.0, 0.0)), [0, 1, 2]);
        assert_eq!(places(&Queue::moved(3.0, -1.0, 0.0)), [0, 1, 2]);
        assert!(Queue::moved(0.0, 0.0, 0.0).is_empty());
    }

    #[test]
    fn what_goes_on_follows_the_order() {
        let goes = |order: &str, q, u, r| Queue::goes_on(order.into(), q, u, r);
        assert!(goes("pause", 1.0, 0.0, 0.0));
        assert!(!goes("pause", 0.0, 3.0, 3.0));
        assert!(!goes("listOrder", 0.0, 0.0, 3.0));
        assert!(goes("listOrder", 0.0, 1.0, 0.0));
        assert!(!goes("autoPlayRelated", 0.0, 0.0, 0.0));
        assert!(goes("autoPlayRelated", 0.0, 0.0, 1.0));
        assert!(goes("singleCycle", 0.0, 0.0, 0.0));
    }

    #[test]
    fn the_next_video_comes_from_the_queue_then_the_list_then_related() {
        assert_eq!(Queue::next(1.0, 2.0, 3.0), "queued");
        assert_eq!(Queue::next(0.0, 2.0, 3.0), "next");
        assert_eq!(Queue::next(0.0, 0.0, 3.0), "related");
        assert_eq!(Queue::next(0.0, 0.0, 0.0), "none");
    }

    #[test]
    fn after_the_end_the_order_decides() {
        let after = |order: &str, q, u, l, r| Queue::after_end(order.into(), q, u, l, r);
        assert_eq!(after("pause", 1.0, 1.0, 1.0, 1.0), "queued");
        assert_eq!(after("pause", 0.0, 1.0, 1.0, 1.0), "none");
        assert_eq!(after("singleCycle", 0.0, 1.0, 1.0, 1.0), "none");
        assert_eq!(after("listOrder", 0.0, 1.0, 5.0, 1.0), "next");
        assert_eq!(after("listOrder", 0.0, 0.0, 5.0, 1.0), "none");
        assert_eq!(after("listCycle", 0.0, 0.0, 5.0, 1.0), "first");
        assert_eq!(after("listCycle", 0.0, 0.0, 0.0, 1.0), "replay");
        assert_eq!(after("listCycle", 0.0, 0.0, 1.0, 1.0), "replay");
        assert_eq!(after("autoPlayRelated", 0.0, 0.0, 5.0, 2.0), "related");
        assert_eq!(after("autoPlayRelated", 0.0, 2.0, 5.0, 2.0), "next");
    }
}
