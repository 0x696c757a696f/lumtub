//! The Explore lists shown lately, so going back to one shows it again
//! instead of searching anew (`_recentExplore` in
//! lib/app/explore_controller.dart). In memory only.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::explore::ExplorePage;

/// The most pages kept, the oldest leaving first: about four lists, a page
/// checked for its language coming in several parts.
const PAGES_MOST: usize = 48;

/// How long a list can be shown again; streams start and end all the time.
const KEEP: Duration = Duration::from_secs(15 * 60);
const KEEP_LIVE: Duration = Duration::from_secs(2 * 60);

struct Kept {
    list: String,
    /// Where in the list the page starts; none for its first.
    place: Option<String>,
    at: Instant,
    page: ExplorePage,
}

static PAGES: Mutex<VecDeque<Kept>> = Mutex::new(VecDeque::new());

/// The page of `list` at `place`, if it was shown lately. Linear in the
/// pages kept.
pub(crate) fn find(list: &str, place: Option<&str>, live: bool) -> Option<ExplorePage> {
    let keep = if live { KEEP_LIVE } else { KEEP };
    PAGES
        .lock()
        .expect("lock poisoned by a panic")
        .iter()
        .find(|k| k.list == list && k.place.as_deref() == place && k.at.elapsed() < keep)
        .map(|k| k.page.clone())
}

/// Keeps `page`. One without videos is looked for again next time, and so
/// is one whose videos could not be asked what they are spoken in.
pub(crate) fn keep(list: String, place: Option<String>, page: &ExplorePage) {
    if page.videos.is_empty() || page.refused {
        return;
    }
    let mut pages = PAGES.lock().expect("lock poisoned by a panic");
    pages.retain(|k| k.list != list || k.place != place);
    pages.push_back(Kept {
        list,
        place,
        at: Instant::now(),
        page: page.clone(),
    });
    while pages.len() > PAGES_MOST {
        pages.pop_front();
    }
}

/// Forgets `list`, which was asked for anew.
pub(crate) fn forget(list: &str) {
    PAGES
        .lock()
        .expect("lock poisoned by a panic")
        .retain(|k| k.list != list);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::VideoSummary;

    #[test]
    fn a_list_shown_lately_is_kept_until_it_is_asked_for_anew() {
        let page = |videos| ExplorePage {
            videos,
            continuation: Some("next".into()),
            stopped: false,
            read: 20.0,
            refused: false,
            partial: false,
        };
        let full = page(vec![VideoSummary::default()]);
        keep("empty".into(), None, &page(Vec::new()));
        assert_eq!(find("empty", None, false), None);
        keep("science".into(), None, &full);
        keep("science".into(), Some("next".into()), &full);
        assert_eq!(find("science", None, false), Some(full.clone()));
        assert_eq!(find("science", Some("next"), true), Some(full.clone()));
        forget("science");
        assert_eq!(find("science", Some("next"), false), None);
        for at in 0..PAGES_MOST {
            keep(format!("list {at}"), None, &full);
        }
        keep("last".into(), None, &full);
        assert_eq!(find("list 0", None, false), None);
        assert_eq!(find("last", None, false), Some(full));
        for at in 1..PAGES_MOST {
            forget(&format!("list {at}"));
        }
        forget("last");
    }
}
