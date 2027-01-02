//! The orders of the playlists, a list's videos, the subscription groups
//! and the followed channels (lib/list_order.dart): the lists kept as made
//! or arranged, in the order chosen. Entries that tie keep their places.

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

/// The lists' orders. Each returns the places of the entries in the order
/// chosen.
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
            if share < crate::watch_progress::FINISHED {
                found.left += length * (1.0 - share);
            }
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
                let shown: Vec<&str> = ids
                    .iter()
                    .zip(&names)
                    .map(|(id, name)| if name.is_empty() { id } else { name }.as_str())
                    .collect();
                sort_by_name(&mut places, &shown);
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
                sort_by_key(&mut places, key);
            }
            _ => {}
        }
        answer(places)
    }

    /// The playlists with `ids`, called `names`, holding `sizes` videos, in
    /// `order`: `name`, `created` (newest first; copies of YouTube's lists,
    /// whose ids start with `remote`, say no time and go last), `size`;
    /// any other keeps the list as it is.
    pub fn playlists(
        ids: Vec<String>,
        names: Vec<String>,
        sizes: Vec<f64>,
        order: String,
        remote: String,
    ) -> Vec<f64> {
        let mut places: Vec<usize> = (0..ids.len()).collect();
        match order.as_str() {
            "name" => sort_by_name(&mut places, &names),
            "created" => sort_by_key(&mut places, |at| {
                made(&ids[at], &remote).map(std::cmp::Reverse)
            }),
            "size" => sort_by_key(&mut places, |at| {
                sizes.get(at).map(|&n| std::cmp::Reverse(n as i64))
            }),
            _ => {}
        }
        answer(places)
    }

    /// The videos called `titles`, `seconds` long and uploaded at
    /// `published` (epoch seconds), in `order`: `published` (newest first),
    /// `duration` (longest first), both with the unknown last, or `title`;
    /// any other keeps the list as it is.
    pub fn videos(
        titles: Vec<String>,
        seconds: Vec<Option<f64>>,
        published: Vec<Option<f64>>,
        order: String,
    ) -> Vec<f64> {
        let mut places: Vec<usize> = (0..titles.len()).collect();
        let most_first = |of: &[Option<f64>], at: usize| {
            let value = of.get(at).copied().flatten()?;
            Some(std::cmp::Reverse(value as i64))
        };
        match order.as_str() {
            "title" => sort_by_name(&mut places, &titles),
            "duration" => sort_by_key(&mut places, |at| most_first(&seconds, at)),
            "published" => sort_by_key(&mut places, |at| most_first(&published, at)),
            _ => {}
        }
        answer(places)
    }

    /// The subscription groups called `names`, of the channels `members`,
    /// in `order`: `name`, `size` (most channels) or `recent` (newest video
    /// first, `ranked` being the feed's channels, newest first); any other
    /// keeps the list as it is.
    pub fn groups(
        names: Vec<String>,
        members: Vec<Vec<String>>,
        order: String,
        ranked: Vec<String>,
    ) -> Vec<f64> {
        let mut places: Vec<usize> = (0..names.len()).collect();
        match order.as_str() {
            "name" => sort_by_name(&mut places, &names),
            "size" => sort_by_key(&mut places, |at| {
                members.get(at).map(|m| std::cmp::Reverse(m.len()))
            }),
            "recent" => {
                let rank: HashMap<&str, usize> = ranked
                    .iter()
                    .enumerate()
                    .map(|(at, id)| (id.as_str(), at))
                    .collect();
                sort_by_key(&mut places, |at| {
                    let channels = members.get(at)?.iter();
                    channels
                        .filter_map(|id| rank.get(id.as_str()))
                        .min()
                        .copied()
                });
            }
            _ => {}
        }
        answer(places)
    }
}

/// When the list with `id` was made, in milliseconds: this app's ids are
/// `list-<time in base 36>-<random>`, the Flutter app's (brought in from a
/// backup) the time in microseconds alone.
fn made(id: &str, remote: &str) -> Option<i64> {
    if !remote.is_empty() && id.starts_with(remote) {
        return None;
    }
    match id.strip_prefix("list-") {
        Some(rest) => i64::from_str_radix(rest.split('-').next()?, 36).ok(),
        None => i64::from_str_radix(id, 36).ok().map(|t| t / 1000),
    }
}

fn answer(places: Vec<usize>) -> Vec<f64> {
    places.into_iter().map(|at| at as f64).collect()
}

/// Sorts `places` by the key each has, those without one last.
fn sort_by_key<K: Ord>(places: &mut [usize], key: impl Fn(usize) -> Option<K>) {
    places.sort_by_cached_key(|&at| {
        let key = key(at);
        (key.is_none(), key)
    });
}

/// Sorts `places` by their names as people sort them (`NameKey`): letter
/// case aside, each name lower-cased once.
fn sort_by_name<T: AsRef<str>>(places: &mut [usize], names: &[T]) {
    let name = |at: usize| names.get(at).map_or("", AsRef::as_ref);
    let keys: Vec<Vec<char>> = (0..names.len())
        .map(|at| name(at).chars().flat_map(char::to_lowercase).collect())
        .collect();
    places.sort_by(|&a, &b| {
        let (x, y) = (keys.get(a), keys.get(b));
        let order = x.zip(y).map(|(x, y)| compare_names(x, y));
        order
            .unwrap_or(Ordering::Equal)
            .then_with(|| name(a).cmp(name(b)))
    });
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
        let seen = ListOrder::length(vec![600.0], vec![0.95], false).expect("known");
        assert_eq!(seen.left, 0.0);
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
    fn playlists_go_by_name_time_and_size() {
        let ids = list(&["list-a-zz", "yt:x", "list-b-1", "list-9-q"]);
        let names = list(&["b 10", "a", "B 2", "c"]);
        let order = |order: &str| {
            ListOrder::playlists(
                ids.clone(),
                names.clone(),
                vec![1.0, 5.0, 3.0, 3.0],
                order.into(),
                "yt:".into(),
            )
        };
        assert_eq!(order("name"), [1.0, 2.0, 0.0, 3.0]);
        assert_eq!(order("created"), [2.0, 0.0, 3.0, 1.0]);
        assert_eq!(order("size"), [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(order("manual"), [0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn videos_go_by_upload_length_or_title() {
        let titles = list(&["b", "A", "c"]);
        let seconds = vec![None, Some(10.0), Some(20.0)];
        let published = vec![Some(5.0), Some(9.0), None];
        let order = |order: &str| {
            ListOrder::videos(
                titles.clone(),
                seconds.clone(),
                published.clone(),
                order.into(),
            )
        };
        assert_eq!(order("published"), [1.0, 0.0, 2.0]);
        assert_eq!(order("duration"), [2.0, 1.0, 0.0]);
        assert_eq!(order("title"), [1.0, 0.0, 2.0]);
        assert_eq!(order("added"), [0.0, 1.0, 2.0]);
    }

    #[test]
    fn groups_go_by_their_newest_channel() {
        let members = vec![list(&[]), list(&["c"]), list(&["b", "a"])];
        let order = |order: &str| {
            ListOrder::groups(
                list(&["z", "y", "x"]),
                members.clone(),
                order.into(),
                list(&["a", "c"]),
            )
        };
        assert_eq!(order("recent"), [2.0, 1.0, 0.0]);
        assert_eq!(order("size"), [2.0, 1.0, 0.0]);
        assert_eq!(order("name"), [2.0, 1.0, 0.0]);
        assert_eq!(order("manual"), [0.0, 1.0, 2.0]);
    }

    #[test]
    fn other_orders_keep_the_list() {
        assert_eq!(order(&["b", "a"], "followed", &["A"], &[], &[]), [0, 1]);
        assert!(order(&[], "name", &[], &[], &[]).is_empty());
    }
}
