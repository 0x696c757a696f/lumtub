//! Which videos of the Subscriptions feed are asked whether they are live
//! (lib/app/library_controller.dart `_markLive`): channel feeds do not
//! say, so those live at the last look are asked first, then the newest.

use std::collections::HashSet;

/// How recent a video has to be to be asked about: a stream is in the feed
/// from when it is scheduled.
const WINDOW: i64 = 2 * 24 * 60 * 60;
/// The most videos one refresh asks about.
pub const LOOKS_AT_MOST: usize = 120;

/// The videos to ask about at [now] (seconds since 1970), each once and at
/// most [`LOOKS_AT_MOST`]: `was`, live at the last look, then those of
/// `feed` (an id with when it was published, the newest first) of the last
/// two days. O(n) in both.
pub fn to_look<'a>(
    feed: impl Iterator<Item = (&'a str, Option<f64>)>,
    was: &'a [String],
    now: i64,
) -> Vec<String> {
    let mut seen = HashSet::new();
    let recent = feed
        .filter(|(_, at)| at.is_some_and(|at| at as i64 > now - WINDOW))
        .map(|(id, _)| id);
    was.iter()
        .map(String::as_str)
        .chain(recent)
        .filter(|id| seen.insert(*id))
        .take(LOOKS_AT_MOST)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_live_before_come_first_then_the_newest_each_once() {
        let now = 1_000_000;
        let feed = [
            ("new", Some((now - 60) as f64)),
            ("was", Some((now - 90) as f64)),
            ("old", Some((now - WINDOW - 1) as f64)),
            ("undated", None),
        ];
        let was = ["was".to_owned(), "gone".to_owned()];
        assert_eq!(to_look(feed.into_iter(), &was, now), ["was", "gone", "new"]);
    }

    #[test]
    fn a_long_feed_is_cut() {
        let ids: Vec<String> = (0..LOOKS_AT_MOST + 5).map(|i| i.to_string()).collect();
        let feed = ids.iter().map(|id| (id.as_str(), Some(10.0)));
        assert_eq!(to_look(feed, &[], 0).len(), LOOKS_AT_MOST);
    }
}
