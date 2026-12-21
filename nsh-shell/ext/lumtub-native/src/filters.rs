//! What keeps videos out of lists, as the Flutter app's
//! `AppPreferences.shows` (lib/app_preferences.dart): blocked channels, title
//! keywords, Shorts and a shortest length. Search, Explore, related videos
//! and the Subscriptions feed go through [keep]; a channel's own page does
//! not, as it was opened on purpose.

use lumtub_core::filter::{ShortInfo, is_short};
use nsh_core::prelude::*;
use std::collections::HashSet;
use std::sync::{OnceLock, RwLock};

use crate::search::VideoSummary;

/// The most channels blocked and keywords kept.
const MAX_ITEMS: usize = 5000;
/// The longest channel id, name or keyword kept, in characters.
const MAX_TEXT: usize = 200;
/// The longest shortest length offered, in minutes.
const MAX_MINUTES: f64 = 120.0;

#[derive(Debug, Default)]
struct Rules {
    channel_ids: HashSet<String>,
    /// Names as saved, matched exactly, for results that name no channel id.
    channel_names: HashSet<String>,
    /// Names blocked as typed, matched whatever the channel's id, in lower
    /// case (`isBlockedName`).
    typed_names: HashSet<String>,
    /// Channels not to recommend (`isUnrecommended`): out of lists that
    /// recommend, not out of searches or the Subscriptions feed.
    unrecommended: HashSet<String>,
    /// Lower case.
    keywords: Vec<String>,
    hide_shorts: bool,
    hide_members: bool,
    min_seconds: f64,
    /// The Subscriptions feed goes through the rules too; blocked channels
    /// are left out of it either way.
    followed_too: bool,
}

fn rules() -> &'static RwLock<Rules> {
    static RULES: OnceLock<RwLock<Rules>> = OnceLock::new();
    RULES.get_or_init(|| RwLock::new(Rules::default()))
}

/// Whether [video] may be listed under the rules now.
pub(crate) fn keep(video: &VideoSummary) -> bool {
    let rules = rules().read().expect("lock poisoned by a panic");
    allowed(&rules, video)
        && !rules.unrecommended.contains(&video.channel_id)
        && !crate::block_lists::blocks(video)
        && !crate::ai_filter::hides(video)
}

/// [keep] for a search for [query]: a search for a channel's exact name
/// (letter case included) still finds it and its videos.
pub(crate) fn keep_searched(video: &VideoSummary, query: &str) -> bool {
    allowed(&rules().read().expect("lock poisoned by a panic"), video)
        && !crate::ai_filter::hides(video)
        && (!crate::block_lists::blocks(video) || {
            let typed = query.trim();
            !typed.is_empty() && typed == video.channel.trim()
        })
}

/// Whether [video] of a followed channel may be in the Subscriptions feed.
pub(crate) fn keep_followed(video: &VideoSummary) -> bool {
    let rules = rules().read().expect("lock poisoned by a panic");
    if rules.followed_too {
        allowed(&rules, video) && !crate::block_lists::blocks(video)
    } else {
        !blocked(&rules, video)
    }
}

/// Whether comments by [author] (channel [id]) are shown
/// (`AppPreferences.blocksCommenter`): not by a blocked channel, a name
/// blocked as typed or a channel on a ticked block list.
pub(crate) fn keep_commenter(author: &str, id: Option<&str>) -> bool {
    let author = author.trim();
    !commenter_blocked(
        &rules().read().expect("lock poisoned by a panic"),
        author,
        id,
    ) && !crate::block_lists::blocks_channel(author, id, author.starts_with('@').then_some(author))
}

fn commenter_blocked(rules: &Rules, author: &str, id: Option<&str>) -> bool {
    id.is_some_and(|id| rules.channel_ids.contains(id))
        || (!rules.typed_names.is_empty()
            && rules.typed_names.contains(author.to_lowercase().as_str()))
}

fn blocked(rules: &Rules, video: &VideoSummary) -> bool {
    rules.channel_ids.contains(&video.channel_id)
        || (video.channel_id.is_empty() && rules.channel_names.contains(&video.channel))
        || (!rules.typed_names.is_empty()
            && rules
                .typed_names
                .contains(video.channel.trim().to_lowercase().as_str()))
}

fn allowed(rules: &Rules, video: &VideoSummary) -> bool {
    if blocked(rules, video) {
        return false;
    }
    if !rules.keywords.is_empty() {
        let title = video.title.to_lowercase();
        if rules.keywords.iter().any(|k| title.contains(k.as_str())) {
            return false;
        }
    }
    if rules.hide_members && video.members {
        return false;
    }
    let seconds = video.seconds.filter(|s| *s > 0.0);
    if rules.hide_shorts && !video.live {
        let info = ShortInfo {
            text: video.title.clone(),
            duration: seconds.map(|s| s as i64),
            ..ShortInfo::default()
        };
        if is_short(&info) {
            return false;
        }
    }
    !(rules.min_seconds > 0.0 && seconds.is_some_and(|s| s < rules.min_seconds))
}

/// Up to [MAX_ITEMS] of [items], each cut to [MAX_TEXT] characters, the
/// empty ones left out.
fn texts(items: Vec<String>) -> impl Iterator<Item = String> {
    items
        .into_iter()
        .map(|t| t.trim().chars().take(MAX_TEXT).collect::<String>())
        .filter(|t| !t.is_empty())
        .take(MAX_ITEMS)
}

/// The list filters handed over from Settings.
#[module]
pub struct Filters;

#[module]
impl Filters {
    /// Uses these rules from the next list on: channels blocked by
    /// [channel_ids] and, for results without an id, [channel_names];
    /// [keywords] in titles; Shorts with [hide_shorts]; members-only videos
    /// with [hide_members]; videos shorter than [min_minutes]; the
    /// Subscriptions feed too with [followed_too]; channels in
    /// [unrecommended] stay out of recommendations. False,
    /// and nothing changed, for a length not offered.
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        channel_ids: Vec<String>,
        channel_names: Vec<String>,
        typed_names: Vec<String>,
        unrecommended: Vec<String>,
        keywords: Vec<String>,
        hide_shorts: bool,
        hide_members: bool,
        min_minutes: f64,
        followed_too: bool,
    ) -> bool {
        if !(0.0..=MAX_MINUTES).contains(&min_minutes) {
            return false;
        }
        let next = Rules {
            channel_ids: texts(channel_ids).collect(),
            channel_names: texts(channel_names).collect(),
            typed_names: texts(typed_names).map(|n| n.to_lowercase()).collect(),
            unrecommended: texts(unrecommended).collect(),
            keywords: texts(keywords).map(|k| k.to_lowercase()).collect(),
            hide_shorts,
            hide_members,
            min_seconds: min_minutes * 60.0,
            followed_too,
        };
        *rules().write().expect("lock poisoned by a panic") = next;
        true
    }

    /// Vertical videos in For You (`FeedLevel`): with `drop`, Explore leaves
    /// out videos whose thumbnails show a vertical frame.
    pub fn set_vertical(level: String) {
        crate::portrait::DROP.store(level == "drop", std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(title: &str, channel: &str, channel_id: &str, seconds: Option<f64>) -> VideoSummary {
        VideoSummary {
            members: false,
            starts: None,
            published: None,
            id: "dQw4w9WgXcQ".into(),
            kind: "video".into(),
            title: title.into(),
            channel: channel.into(),
            channel_id: channel_id.into(),
            seconds,
            views: None,
            live: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    #[test]
    fn blocked_channels_are_matched_by_id_or_by_name_without_one() {
        let rules = Rules {
            channel_ids: HashSet::from(["UCblocked".to_owned()]),
            channel_names: HashSet::from(["Blocked".to_owned()]),
            ..Rules::default()
        };
        assert!(!allowed(&rules, &video("a", "Other", "UCblocked", None)));
        assert!(!allowed(&rules, &video("a", "Blocked", "", None)));
        assert!(allowed(&rules, &video("a", "Blocked", "UCanother", None)));
    }

    #[test]
    fn comments_of_blocked_channels_are_left_out() {
        let rules = Rules {
            channel_ids: HashSet::from(["UCblocked".to_owned()]),
            typed_names: HashSet::from(["@troll".to_owned()]),
            ..Rules::default()
        };
        assert!(commenter_blocked(&rules, "@someone", Some("UCblocked")));
        assert!(commenter_blocked(&rules, "@Troll", Some("UCother")));
        assert!(!commenter_blocked(&rules, "@someone", Some("UCother")));
        assert!(!commenter_blocked(&rules, "@someone", None));
    }

    #[test]
    fn a_name_typed_in_blocks_the_channel_whatever_its_id() {
        let rules = Rules {
            typed_names: HashSet::from(["some channel".to_owned()]),
            ..Rules::default()
        };
        assert!(!allowed(&rules, &video("a", " Some Channel ", "UC1", None)));
        assert!(allowed(&rules, &video("a", "Some Channels", "UC1", None)));
    }

    #[test]
    fn keywords_shorts_and_length_hide_videos() {
        let rules = Rules {
            keywords: vec!["spoiler".into()],
            hide_shorts: true,
            min_seconds: 300.0,
            ..Rules::default()
        };
        assert!(!allowed(
            &rules,
            &video("Big SPOILER inside", "c", "UC1", Some(900.0))
        ));
        assert!(!allowed(
            &rules,
            &video("Quick one", "c", "UC1", Some(45.0))
        ));
        assert!(!allowed(&rules, &video("Talk", "c", "UC1", Some(200.0))));
        assert!(allowed(&rules, &video("Talk", "c", "UC1", Some(900.0))));
        assert!(allowed(&rules, &video("Unknown length", "c", "UC1", None)));
        let members = VideoSummary {
            members: true,
            starts: None,
            published: None,
            ..video("Talk", "c", "UC1", Some(900.0))
        };
        assert!(allowed(&rules, &members));
        let rules = Rules {
            hide_members: true,
            ..rules
        };
        assert!(!allowed(&rules, &members));
    }

    #[test]
    fn the_followed_feed_keeps_blocking_without_the_rest() {
        let rules = Rules {
            channel_ids: HashSet::from(["UCblocked".to_owned()]),
            hide_shorts: true,
            ..Rules::default()
        };
        let short = video("Quick", "c", "UC1", Some(30.0));
        assert!(!allowed(&rules, &short));
        assert!(!blocked(&rules, &short));
        assert!(blocked(&rules, &video("a", "c", "UCblocked", None)));
    }

    #[test]
    fn a_length_not_offered_is_refused() {
        assert!(!Filters::set(
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            false,
            false,
            500.0,
            true
        ));
        assert!(!Filters::set(
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            false,
            false,
            -1.0,
            true
        ));
    }
}
