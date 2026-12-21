//! The order of the followed channels (lib/list_order.dart
//! `orderChannels`, lib/library_controller.dart `rankInFeed`): the list
//! kept newest followed first, in the order chosen.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use nsh_core::prelude::*;

/// How long a playlist's videos run (lib/ui/playlist_length.dart).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PlaylistLength {
    /// Seconds in all the videos whose length is known.
    pub total: f64,
    /// Seconds left to watch of them.
    pub left: f64,
    /// Some length is not known, or more of the list is still to load.
    pub unknown: bool,
}

/// The channels' orders.
#[module]
pub struct ListOrder;

#[module]
impl ListOrder {
    /// The length of videos `seconds` long (0 or less for not known) that
    /// were watched as far as `watched` says (0 to 1 each, 1 for finished;
    /// one per video); none when no length is known. [partial] says more of
    /// the list is still to load.
    pub fn length(seconds: Vec<f64>, watched: Vec<f64>, partial: bool) -> Option<PlaylistLength> {
        let mut found = PlaylistLength {
            total: 0.0,
            left: 0.0,
            unknown: partial,
        };
        for (at, length) in seconds.iter().enumerate() {
            if !length.is_finite() || *length <= 0.0 {
                found.unknown = true;
                continue;
            }
            let share = watched.get(at).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            found.total += length;
            found.left += length * (1.0 - share);
        }
        (found.total > 0.0).then_some(found)
    }

    /// Whether a video of `seconds` fits the length filter `length`
    /// (`short`, `medium`, `long`; any other passes everything).
    pub fn admits(length: String, seconds: Option<f64>) -> bool {
        crate::channel_order::admits(&length, seconds)
    }

    /// The channels of the feed's videos (`channel_ids`, newest video
    /// first), each once, newest first: a channel's place is its rank, 0
    /// for the newest. Videos that name no channel are left out.
    pub fn feed_rank(channel_ids: Vec<String>) -> Vec<String> {
        let mut seen = HashSet::new();
        channel_ids
            .into_iter()
            .filter(|id| !id.is_empty() && seen.insert(id.clone()))
            .collect()
    }

    /// The places of the followed channels `ids`, called `names`, in
    /// `order`: `name`, `watched` (most videos in the history, whose
    /// channels are `watched`), `recent` (by the rank of the channel in the
    /// feed, `feed` being its videos' channels; those streaming now, in
    /// `live`, first); any other keeps the list as it is. Channels that tie
    /// keep their places.
    pub fn channels(
        ids: Vec<String>,
        names: Vec<String>,
        order: String,
        feed: Vec<String>,
        watched: Vec<String>,
        live: Vec<String>,
    ) -> Vec<f64> {
        let mut places: Vec<usize> = (0..ids.len()).collect();
        match order.as_str() {
            "name" => {
                let keys: Vec<Vec<char>> = ids
                    .iter()
                    .zip(&names)
                    .map(|(id, name)| {
                        let shown = if name.is_empty() { id } else { name };
                        shown.chars().flat_map(char::to_lowercase).collect()
                    })
                    .collect();
                places.sort_by(|&a, &b| {
                    compare_names(&keys[a], &keys[b]).then_with(|| {
                        let shown = |at: usize| {
                            if names[at].is_empty() {
                                &ids[at]
                            } else {
                                &names[at]
                            }
                        };
                        shown(a).cmp(shown(b))
                    })
                });
            }
            "watched" => {
                let mut counts: HashMap<&str, usize> = HashMap::new();
                for id in watched.iter().filter(|id| !id.is_empty()) {
                    *counts.entry(id).or_default() += 1;
                }
                places.sort_by_key(|&at| {
                    std::cmp::Reverse(counts.get(ids[at].as_str()).copied().unwrap_or(0))
                });
            }
            "recent" => {
                let rank: HashMap<String, usize> = Self::feed_rank(feed)
                    .into_iter()
                    .enumerate()
                    .map(|(at, id)| (id, at))
                    .collect();
                let live: HashSet<&String> = live.iter().collect();
                let count = ids.len() as i64;
                // Streaming channels move below 0, the newest video first.
                let key = |at: usize| -> Option<i64> {
                    let rank = rank.get(&ids[at]).map(|&r| r as i64);
                    if live.contains(&ids[at]) {
                        Some(rank.unwrap_or(count) - count - 1)
                    } else {
                        rank
                    }
                };
                places.sort_by(|&a, &b| match (key(a), key(b)) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                });
            }
            _ => {}
        }
        places.into_iter().map(|at| at as f64).collect()
    }
}

/// [x] and [y], lower-cased names, as people sort them: runs of digits by
/// value ("Part 2" before "Part 10"), the rest by character.
fn compare_names(x: &[char], y: &[char]) -> Ordering {
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            // Leading zeros aside, a longer run of digits is the bigger
            // number; runs of one length compare digit by digit.
            while i + 1 < x.len() && x[i] == '0' && x[i + 1].is_ascii_digit() {
                i += 1;
            }
            while j + 1 < y.len() && y[j] == '0' && y[j + 1].is_ascii_digit() {
                j += 1;
            }
            let ei = i + x[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            let ej = j + y[j..].iter().take_while(|c| c.is_ascii_digit()).count();
            let order = (ei - i)
                .cmp(&(ej - j))
                .then_with(|| x[i..ei].cmp(&y[j..ej]));
            if order != Ordering::Equal {
                return order;
            }
            (i, j) = (ei, ej);
        } else if x[i] != y[j] {
            return x[i].cmp(&y[j]);
        } else {
            i += 1;
            j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_counts_what_is_left() {
        let found = ListOrder::length(vec![600.0, 0.0, 300.0], vec![0.5, 0.0, 1.0], false)
            .expect("two lengths are known");
        assert_eq!(
            (found.total, found.left, found.unknown),
            (900.0, 300.0, true)
        );
        assert_eq!(ListOrder::length(vec![0.0], vec![], false), None);
    }

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    fn order(
        names: &[&str],
        order: &str,
        feed: &[&str],
        watched: &[&str],
        live: &[&str],
    ) -> Vec<usize> {
        // A channel's id is its name in capitals.
        let ids: Vec<String> = names.iter().map(|n| n.to_uppercase()).collect();
        ListOrder::channels(
            ids,
            list(names),
            order.into(),
            list(feed),
            list(watched),
            list(live),
        )
        .into_iter()
        .map(|at| at as usize)
        .collect()
    }

    #[test]
    fn the_feed_ranks_each_channel_by_its_newest_video() {
        assert_eq!(
            ListOrder::feed_rank(list(&["b", "", "a", "b", "c", "a"])),
            list(&["b", "a", "c"])
        );
        assert!(ListOrder::feed_rank(Vec::new()).is_empty());
    }

    #[test]
    fn names_sort_by_number_and_without_regard_to_case() {
        let names = ["part 10", "Part 2", "part 1", "Zed", "alpha"];
        assert_eq!(order(&names, "name", &[], &[], &[]), [4, 2, 1, 0, 3]);
        // Leading zeros tie on value, then the text decides.
        assert_eq!(
            order(&["a1", "a01", "A1"], "name", &[], &[], &[]),
            [2, 1, 0]
        );
    }

    #[test]
    fn a_nameless_channel_sorts_by_its_id() {
        let ids = list(&["UCb", "UCa"]);
        let names = list(&["", ""]);
        let at = ListOrder::channels(ids, names, "name".into(), vec![], vec![], vec![]);
        assert_eq!(at, [1.0, 0.0]);
    }

    #[test]
    fn the_most_watched_come_first_and_ties_keep_their_places() {
        let watched = ["B", "C", "B", "", "C", "B"];
        assert_eq!(
            order(&["a", "b", "c", "d"], "watched", &[], &watched, &[]),
            [1, 2, 0, 3]
        );
    }

    #[test]
    fn recent_channels_follow_the_feed_and_streaming_ones_lead() {
        let names = ["a", "b", "c", "d"];
        let feed = ["C", "A", "C"];
        // d, with no video in the feed, goes last, b before it.
        assert_eq!(order(&names, "recent", &feed, &[], &[]), [2, 0, 1, 3]);
        // A streaming channel leads, those with a video before those without.
        assert_eq!(
            order(&names, "recent", &feed, &[], &["A", "C"]),
            [2, 0, 1, 3]
        );
        assert_eq!(
            order(&names, "recent", &feed, &[], &["D", "B"]),
            [1, 3, 2, 0]
        );
        // A streaming channel with no video in the feed sorts last of them.
        assert_eq!(
            order(&names, "recent", &feed, &[], &["C", "D"]),
            [2, 3, 0, 1]
        );
    }

    #[test]
    fn other_orders_keep_the_list() {
        assert_eq!(order(&["b", "a"], "followed", &["A"], &[], &[]), [0, 1]);
        assert!(order(&[], "name", &[], &[], &[]).is_empty());
    }
}
