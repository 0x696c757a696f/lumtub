//! How the home feed's lanes share a page: each slot goes to the lane
//! furthest behind its share, skipping empty lanes and videos already
//! shown. See `mixLanes` in lib/recommendations.dart, which hands over
//! each lane's video ids once a page.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ffi::c_char;

use crate::taste::{give_json, outside};

/// The most lanes, and the most ids in one request.
const MAX_LANES: usize = 16;
const MAX_IDS: usize = 200_000;

/// What one page is mixed from.
#[derive(Deserialize)]
pub struct Mix {
    /// Each lane's share of the feed.
    pub shares: Vec<f64>,
    /// Each lane's video ids in its order; an absent lane is empty.
    pub lanes: Vec<Vec<String>>,
    /// The most videos the page takes.
    pub count: usize,
    /// Ids shown already.
    #[serde(default)]
    pub taken: Vec<String>,
    /// How many each lane has placed so far.
    #[serde(default)]
    pub placed: Vec<u64>,
}

/// The page: `(lane, index into that lane)` in order, and how far each lane
/// was read (what was read is consumed).
#[derive(Debug, PartialEq)]
pub struct Page {
    pub picks: Vec<(usize, usize)>,
    pub heads: Vec<usize>,
}

/// One page of [mix]. Each slot looks at every lane once, and each lane's
/// head only moves on: O(count × lanes + ids).
pub fn mix(mix: &Mix) -> Page {
    let lanes = mix.lanes.len().min(mix.shares.len());
    let mut seen: HashSet<&str> = mix.taken.iter().map(String::as_str).collect();
    let mut counts: Vec<u64> = (0..lanes)
        .map(|l| mix.placed.get(l).copied().unwrap_or(0))
        .collect();
    let mut placed_so_far: u64 = counts.iter().sum();
    let mut heads = vec![0usize; lanes];
    let mut picks = Vec::new();
    while picks.len() < mix.count {
        #[allow(clippy::cast_precision_loss)]
        let total = (placed_so_far + 1) as f64;
        let mut next: Option<usize> = None;
        let mut behind = f64::NEG_INFINITY;
        for lane in 0..lanes {
            let queue = &mix.lanes[lane];
            let mut at = heads[lane];
            while at < queue.len() && seen.contains(queue[at].as_str()) {
                at += 1;
            }
            heads[lane] = at;
            if at >= queue.len() {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let gap = mix.shares[lane] * total - counts[lane] as f64;
            if gap > behind {
                behind = gap;
                next = Some(lane);
            }
        }
        let Some(lane) = next else { break };
        let at = heads[lane];
        heads[lane] = at + 1;
        seen.insert(mix.lanes[lane][at].as_str());
        counts[lane] += 1;
        placed_so_far += 1;
        picks.push((lane, at));
    }
    Page { picks, heads }
}

/// The answer to one JSON [request] from Dart, a [Mix]: `{"picks": [[lane,
/// index], …], "heads": [read, …]}`. `{}` for anything else, more than
/// [MAX_LANES] lanes or [MAX_IDS] ids.
pub fn answer(request: &str) -> Value {
    let Ok(request) = serde_json::from_str::<Mix>(request) else {
        return json!({});
    };
    let ids: usize = request.lanes.iter().map(Vec::len).sum::<usize>() + request.taken.len();
    if request.lanes.len() > MAX_LANES || ids > MAX_IDS {
        return json!({});
    }
    let page = mix(&request);
    json!({ "picks": page.picks, "heads": page.heads })
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_feed_mix(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(prefix: &str, n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{prefix}{i}")).collect()
    }

    #[test]
    fn lanes_keep_their_shares_and_skip_repeats() {
        let mut lanes = vec![lane("a", 40), lane("b", 40), lane("c", 40), lane("d", 40)];
        lanes[1][0] = "a0".to_owned();
        let page = mix(&Mix {
            shares: vec![0.35, 0.30, 0.20, 0.15],
            lanes,
            count: 20,
            taken: Vec::new(),
            placed: Vec::new(),
        });
        let per_lane = |l: usize| page.picks.iter().filter(|p| p.0 == l).count();
        assert_eq!(page.picks.len(), 20);
        assert_eq!(
            (per_lane(0), per_lane(1), per_lane(2), per_lane(3)),
            (7, 6, 4, 3)
        );
        // b's first video was a0, taken already: skipped.
        assert!(!page.picks.contains(&(1, 0)));
    }

    #[test]
    fn empty_lanes_leave_their_share_to_the_others() {
        let page = mix(&Mix {
            shares: vec![0.35, 0.30, 0.20, 0.15],
            lanes: vec![lane("a", 2), Vec::new(), Vec::new(), lane("b", 10)],
            count: 8,
            taken: Vec::new(),
            placed: Vec::new(),
        });
        assert_eq!(page.picks.len(), 8);
        assert_eq!(page.heads, vec![2, 0, 0, 6]);
    }
}
