//! What keeps videos out of lists, as the Flutter app's
//! `AppPreferences.shows` (lib/app_preferences.dart): blocked channels, title
//! keywords, Shorts and a shortest length. Search, Explore, related videos
//! and the Subscriptions feed go through [keep]; a channel's own page does
//! not, as it was opened on purpose. The rules are also kept here as the
//! app stores them, with what each change to them does.

use lumtub_extractor::filter::fold_name;
use lumtub_extractor::filter::{ShortInfo, is_short};
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{OnceLock, RwLock};

use crate::block_lists::BlockLists;
use crate::home;
use crate::search::VideoSummary;

/// The most channels blocked and keywords kept.
const MAX_ITEMS: usize = 5000;
/// The longest channel id, name or keyword kept, in characters.
const MAX_TEXT: usize = 200;
/// The longest shortest length offered, in minutes.
const MAX_MINUTES: f64 = 120.0;
/// The shortest lengths offered, in minutes (`_durations`).
const MIN_LENGTHS: [f64; 6] = [0.0, 1.0, 3.0, 5.0, 10.0, 20.0];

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
            let (name, handle) = channel_of(video);
            !typed.is_empty() && (typed == name.trim() || handle.is_some_and(|h| typed == h.trim()))
        })
}

/// Whether [video] of a followed channel may be in the Subscriptions feed.
pub(crate) fn keep_followed(video: &VideoSummary) -> bool {
    let rules = rules().read().expect("lock poisoned by a panic");
    if rules.followed_too {
        // Block lists leave followed channels in Subscriptions.
        allowed(&rules, video)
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
        || (!rules.typed_names.is_empty() && rules.typed_names.contains(fold_name(author).as_str()))
}

/// The most ids remembered as Shorts; the oldest leave first.
const MAX_SHORTS: usize = 10_000;

/// The videos a list showed as Shorts (a /shorts/ address or #shorts in
/// the description), which their rows do not say.
static SHORTS: std::sync::LazyLock<std::sync::Mutex<(HashSet<String>, VecDeque<String>)>> =
    std::sync::LazyLock::new(Default::default);

pub(crate) fn note_short(id: &str) {
    let mut shorts = SHORTS.lock().expect("lock poisoned by a panic");
    let (ids, order) = &mut *shorts;
    if ids.insert(id.to_owned()) {
        order.push_back(id.to_owned());
        if order.len() > MAX_SHORTS
            && let Some(old) = order.pop_front()
        {
            ids.remove(&old);
        }
    }
}

pub(crate) fn listed_short(id: &str) -> bool {
    let shorts = SHORTS.lock().expect("lock poisoned by a panic");
    shorts.0.contains(id)
}

/// The name of [video]'s channel and, for a channel's own row, its handle:
/// such a row has the name as its title and the handle as its channel.
pub(crate) fn channel_of(video: &VideoSummary) -> (&str, Option<&str>) {
    if video.kind == "channel" {
        let handle = Some(video.channel.as_str()).filter(|h| !h.is_empty());
        (&video.title, handle)
    } else {
        (&video.channel, None)
    }
}

fn blocked(rules: &Rules, video: &VideoSummary) -> bool {
    let (name, _) = channel_of(video);
    rules.channel_ids.contains(&video.channel_id)
        || (video.channel_id.is_empty() && rules.channel_names.contains(name))
        || (!rules.typed_names.is_empty()
            && rules.typed_names.contains(fold_name(name.trim()).as_str()))
}

fn allowed(rules: &Rules, video: &VideoSummary) -> bool {
    if blocked(rules, video) {
        return false;
    }
    if !rules.keywords.is_empty() {
        let title = fold_name(&video.title);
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
            listed: listed_short(&video.id),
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

/// A channel blocked by its id, or by the name typed in when the id is
/// empty.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct BlockedChannel {
    /// The channel's id; empty for one blocked by name.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// The rules as the app stores them.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct FilterPrefs {
    /// Channels blocked.
    pub blocked_channels: Vec<BlockedChannel>,
    /// Channels not recommended (`unrecommendedChannels`).
    pub unrecommended_channels: Vec<BlockedChannel>,
    /// Words that hide a title.
    pub blocked_keywords: Vec<String>,
    /// Shorts are left out.
    pub hide_shorts: bool,
    /// Videos shorter than this many minutes are hidden; 0 for none.
    pub min_length: f64,
    /// Videos watched to the end are left out of lists.
    pub hide_watched: bool,
    /// The Subscriptions feed goes through the rules too.
    pub filter_followed: bool,
    /// Members-only videos are left out.
    pub hide_members: bool,
    /// The block lists of religious groups are on: off for a new install,
    /// on where rules kept before the switch do not say (`blockGroups`).
    pub block_groups: bool,
    /// The block lists of state media are on.
    pub block_state_media: bool,
    /// The other block lists are on.
    pub block_other_lists: bool,
    /// Lists ticked against their default.
    pub enabled_groups: Vec<String>,
    /// Lists of groups unticked.
    pub allowed_groups: Vec<String>,
    /// Lists of state media unticked.
    pub allowed_media: Vec<String>,
    /// Entries unticked one by one (`list/slug`).
    pub allowed_entries: Vec<String>,
    /// Newer signed lists are fetched once a day.
    pub update_block_lists: bool,
}

impl Default for FilterPrefs {
    fn default() -> FilterPrefs {
        FilterPrefs {
            blocked_channels: Vec::new(),
            unrecommended_channels: Vec::new(),
            blocked_keywords: Vec::new(),
            hide_shorts: false,
            min_length: 0.0,
            hide_watched: false,
            filter_followed: true,
            hide_members: false,
            block_groups: false,
            block_state_media: false,
            block_other_lists: true,
            enabled_groups: Vec::new(),
            allowed_groups: Vec::new(),
            allowed_media: Vec::new(),
            allowed_entries: Vec::new(),
            update_block_lists: true,
        }
    }
}

impl FilterPrefs {
    /// The stored rules; values of the wrong kind are left at their default.
    fn parse(raw: &str) -> FilterPrefs {
        let value: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
        let default = FilterPrefs::default();
        let flag = |field: &str, or: bool| value[field].as_bool().unwrap_or(or);
        let channels = |field: &str| -> Vec<BlockedChannel> {
            let list = value[field].as_array().into_iter().flatten();
            list.filter_map(|c| {
                Some(BlockedChannel {
                    id: c["id"].as_str()?.to_owned(),
                    name: c["name"].as_str()?.to_owned(),
                })
            })
            .take(MAX_ITEMS)
            .collect()
        };
        let words = |field: &str| -> Vec<String> {
            let list = value[field].as_array().into_iter().flatten();
            list.filter_map(Value::as_str)
                .filter(|w| fits(w))
                .take(MAX_ITEMS)
                .map(str::to_owned)
                .collect()
        };
        let minutes = value["minDurationMinutes"].as_f64();
        FilterPrefs {
            blocked_channels: channels("blockedChannels"),
            unrecommended_channels: channels("unrecommendedChannels"),
            blocked_keywords: words("blockedKeywords"),
            hide_shorts: flag("hideShorts", default.hide_shorts),
            min_length: minutes
                .filter(|m| MIN_LENGTHS.contains(m))
                .unwrap_or(default.min_length),
            hide_watched: flag("hideWatched", default.hide_watched),
            filter_followed: flag("filterSubscriptions", default.filter_followed),
            hide_members: flag("hideMembersOnly", default.hide_members),
            block_groups: flag("blockGroups", value.is_object()),
            block_state_media: flag("blockStateMedia", default.block_state_media),
            block_other_lists: flag("blockOtherLists", default.block_other_lists),
            enabled_groups: words("enabledGroups"),
            allowed_groups: words("allowedGroups"),
            allowed_media: words("allowedMedia"),
            allowed_entries: words("allowedEntries"),
            update_block_lists: flag("updateBlockLists", default.update_block_lists),
        }
    }

    fn stored(&self) -> String {
        let channels = |list: &[BlockedChannel]| -> Vec<Value> {
            list.iter()
                .map(|c| json!({"id": c.id, "name": c.name}))
                .collect()
        };
        json!({
            "blockedChannels": channels(&self.blocked_channels),
            "unrecommendedChannels": channels(&self.unrecommended_channels),
            "blockedKeywords": self.blocked_keywords,
            "hideShorts": self.hide_shorts,
            "minDurationMinutes": self.min_length as u32,
            "hideWatched": self.hide_watched,
            "filterSubscriptions": self.filter_followed,
            "hideMembersOnly": self.hide_members,
            "blockGroups": self.block_groups,
            "blockStateMedia": self.block_state_media,
            "blockOtherLists": self.block_other_lists,
            "enabledGroups": self.enabled_groups,
            "allowedGroups": self.allowed_groups,
            "allowedMedia": self.allowed_media,
            "allowedEntries": self.allowed_entries,
            "updateBlockLists": self.update_block_lists,
        })
        .to_string()
    }
}

/// The rules [kept] stores with what is missing or wrong put right, as they
/// are stored.
pub(crate) fn checked(kept: &str) -> String {
    FilterPrefs::parse(kept).stored()
}

/// Whether [word] is no longer than a keyword may be.
fn fits(word: &str) -> bool {
    word.chars().count() <= MAX_TEXT
}

fn channel(id: &str, name: &str) -> BlockedChannel {
    BlockedChannel {
        id: id.to_owned(),
        name: name.chars().take(MAX_TEXT).collect(),
    }
}

/// The first channel id (`UC` and 22 more) inside [text].
fn channel_id(text: &str) -> Option<&str> {
    text.match_indices("UC").find_map(|(at, _)| {
        let id = text.as_bytes().get(at..at + 24)?;
        id.iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            .then(|| &text[at..at + 24])
    })
}

/// What blocking the text typed in does.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TypedBlock {
    /// What was blocked: a channel's id or name.
    pub blocked: String,
    /// The id found in the text; empty for a name.
    pub id: String,
    /// The blocked channels now; none when it was there already.
    pub channels: Option<Vec<BlockedChannel>>,
}

/// The most videos of one channel in Explore's mixed "All", and in a zone
/// of Religion & faith (`faithPerChannel`), so that several voices show.
pub(crate) const MIX_PER_CHANNEL: usize = 2;
pub(crate) const FAITH_PER_CHANNEL: usize = 3;

/// The most channels one list counts the videos of.
const CHANNELS_COUNTED: usize = 10_000;

/// Takes a few videos of each channel, the first ones.
#[derive(Default)]
pub(crate) struct FewPerChannel {
    most: usize,
    taken: HashMap<String, usize>,
}

impl FewPerChannel {
    pub(crate) fn new(most: usize) -> Self {
        FewPerChannel {
            most,
            taken: HashMap::new(),
        }
    }

    /// Whether `video` is among its channel's first few; so is one that
    /// names no channel.
    pub(crate) fn takes(&mut self, video: &VideoSummary) -> bool {
        if video.channel_id.is_empty() && video.channel.is_empty() {
            return true;
        }
        let key = home::channel_key(video);
        // A list scrolled for very long remembers no more channels.
        if self.taken.len() >= CHANNELS_COUNTED && !self.taken.contains_key(&key) {
            return true;
        }
        let taken = self.taken.entry(key).or_default();
        *taken += 1;
        *taken <= self.most
    }

    /// Whether `video`'s channel has its few already.
    pub(crate) fn full(&self, video: &VideoSummary) -> bool {
        self.taken
            .get(&home::channel_key(video))
            .is_some_and(|taken| *taken >= self.most)
    }
}

/// The list filters handed over from Settings.
#[module]
pub struct Filters;

/// Whether [video] stays in a list of kind [list]: "search" (for [query]),
/// "followed" (Subscriptions), else one that recommends.
fn stays(video: &VideoSummary, list: &str, query: &str) -> bool {
    match list {
        "search" => keep_searched(video, query),
        "followed" => keep_followed(video),
        _ => keep(video),
    }
}

impl Filters {
    /// Uses these rules from the next list on: channels blocked by
    /// [channel_ids] and, for results without an id, [channel_names];
    /// [keywords] in titles; Shorts with [hide_shorts]; members-only videos
    /// with [hide_members]; videos shorter than [min_minutes]; the
    /// Subscriptions feed too with [followed_too]; channels in
    /// [unrecommended] stay out of recommendations. False,
    /// and nothing changed, for a length not offered.
    #[allow(clippy::too_many_arguments)]
    fn set(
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
            typed_names: texts(typed_names).map(|n| fold_name(&n)).collect(),
            unrecommended: texts(unrecommended).collect(),
            keywords: texts(keywords).map(|k| fold_name(&k)).collect(),
            hide_shorts,
            hide_members,
            min_seconds: min_minutes * 60.0,
            followed_too,
        };
        *rules().write().expect("lock poisoned by a panic") = next;
        true
    }
}

#[module]
impl Filters {
    /// The ids of [videos] the rules now leave out, for a list already on
    /// screen when a rule changes. A list read a page after another keeps
    /// to a few videos of a channel as a whole: Explore's mixed "All"
    /// (`mixed`) and Religion & faith (`faith`). Linear in the list.
    pub fn dropped(videos: Vec<VideoSummary>, list: String, query: String) -> Vec<String> {
        let mut few = match list.as_str() {
            "mixed" => Some(FewPerChannel::new(MIX_PER_CHANNEL)),
            "faith" => Some(FewPerChannel::new(FAITH_PER_CHANNEL)),
            _ => None,
        };
        videos
            .into_iter()
            .filter(|video| {
                !stays(video, &list, &query) || few.as_mut().is_some_and(|few| !few.takes(video))
            })
            .map(|video| video.id)
            .collect()
    }

    /// The stored rules.
    pub fn parse(raw: String) -> FilterPrefs {
        FilterPrefs::parse(&raw)
    }

    /// Uses `prefs` from the next list on and returns the text that keeps
    /// them.
    pub fn apply(prefs: FilterPrefs) -> String {
        let stored = prefs.stored();
        let channels = prefs.blocked_channels;
        let (named, typed): (Vec<_>, Vec<_>) = channels.into_iter().partition(|c| !c.id.is_empty());
        let (ids, names) = named.into_iter().map(|c| (c.id, c.name)).unzip();
        Self::set(
            ids,
            names,
            typed.into_iter().map(|c| c.name).collect(),
            prefs
                .unrecommended_channels
                .into_iter()
                .map(|c| c.id)
                .collect(),
            prefs.blocked_keywords,
            prefs.hide_shorts,
            prefs.hide_members,
            prefs.min_length,
            prefs.filter_followed,
        );
        BlockLists::set(
            prefs.block_groups,
            prefs.block_state_media,
            prefs.block_other_lists,
            prefs.enabled_groups,
            prefs.allowed_groups,
            prefs.allowed_media,
            prefs.allowed_entries,
        );
        stored
    }

    /// The shortest lengths offered, in minutes.
    pub fn min_lengths() -> Vec<f64> {
        MIN_LENGTHS.to_vec()
    }

    /// The longest keyword, in characters.
    pub fn max_keyword() -> u32 {
        MAX_TEXT as u32
    }

    /// Whether the channel with `id` is blocked under the rules in use.
    pub fn is_blocked(id: String) -> bool {
        let rules = rules().read().expect("lock poisoned by a panic");
        rules.channel_ids.contains(&id)
    }

    /// Whether the channel with `id` is not recommended.
    pub fn is_unrecommended(id: String) -> bool {
        let rules = rules().read().expect("lock poisoned by a panic");
        rules.unrecommended.contains(&id)
    }

    /// `channels` with this one blocked too; none without an id or when it
    /// is there already.
    pub fn block(
        channels: Vec<BlockedChannel>,
        id: String,
        name: String,
    ) -> Option<Vec<BlockedChannel>> {
        if id.is_empty() || channels.len() >= MAX_ITEMS || channels.iter().any(|c| c.id == id) {
            return None;
        }
        let mut channels = channels;
        channels.push(channel(&id, &name));
        Some(channels)
    }

    /// `channels` without the one with `id`, or with an empty `id` without
    /// the one blocked by `name`.
    pub fn unblock(channels: Vec<BlockedChannel>, id: String, name: String) -> Vec<BlockedChannel> {
        let mut channels = channels;
        channels.retain(|c| {
            if id.is_empty() {
                !c.id.is_empty() || c.name != name
            } else {
                c.id != id
            }
        });
        channels
    }

    /// The channels not recommended, with this one left out of them
    /// (`recommend`) or added last.
    pub fn recommend(
        channels: Vec<BlockedChannel>,
        id: String,
        name: String,
        recommend: bool,
    ) -> Vec<BlockedChannel> {
        let mut channels = channels;
        channels.retain(|c| c.id != id);
        if !recommend && channels.len() < MAX_ITEMS {
            channels.push(channel(&id, &name));
        }
        channels
    }

    /// Blocks what was typed (`blockChannelTyped`): a channel id inside a
    /// link or text, else a channel by exactly that name. None for empty
    /// text.
    pub fn block_typed(channels: Vec<BlockedChannel>, text: String) -> Option<TypedBlock> {
        let typed = text.trim();
        if typed.is_empty() {
            return None;
        }
        let id = channel_id(typed).unwrap_or_default();
        let added = if id.is_empty() {
            let lower = fold_name(typed);
            let there = channels
                .iter()
                .any(|c| c.id.is_empty() && fold_name(&c.name) == lower);
            (!there && channels.len() < MAX_ITEMS).then(|| {
                let mut channels = channels;
                channels.push(channel("", typed));
                channels
            })
        } else {
            Self::block(channels, id.to_owned(), String::new())
        };
        Some(TypedBlock {
            blocked: if id.is_empty() { typed } else { id }.to_owned(),
            id: id.to_owned(),
            channels: added,
        })
    }

    /// `keywords` with `word` added; none when it is empty, too long or
    /// there already.
    pub fn add_keyword(keywords: Vec<String>, word: String) -> Option<Vec<String>> {
        let kept = word.trim();
        let lower = fold_name(kept);
        if kept.is_empty()
            || !fits(kept)
            || keywords.len() >= MAX_ITEMS
            || keywords.iter().any(|k| fold_name(k) == lower)
        {
            return None;
        }
        let mut keywords = keywords;
        keywords.push(kept.to_owned());
        Some(keywords)
    }

    /// `list` with `item` last (`on`) or left out.
    pub fn toggled(list: Vec<String>, item: String, on: bool) -> Vec<String> {
        let mut list = list;
        list.retain(|n| *n != item);
        if on && list.len() < MAX_ITEMS {
            list.push(item);
        }
        list
    }

    /// The entries unticked, with `keys` ticked or unticked.
    pub fn entries(allowed: Vec<String>, keys: Vec<String>, ticked: bool) -> Vec<String> {
        let named: HashSet<&String> = keys.iter().collect();
        let mut allowed = allowed;
        allowed.retain(|k| !named.contains(k));
        if !ticked {
            allowed.extend(keys.iter().cloned());
            allowed.truncate(MAX_ITEMS);
        }
        allowed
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
            age: None,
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
    fn a_mixed_or_a_faith_list_shows_few_videos_of_one_channel() {
        let list = |channel: &str| -> Vec<VideoSummary> {
            (0..4)
                .map(|at| VideoSummary {
                    id: format!("{channel}{at}"),
                    ..video("A talk", "", channel, Some(600.0))
                })
                .collect()
        };
        let dropped = |kind: &str| Filters::dropped(list("UCa"), kind.into(), String::new());
        assert_eq!(dropped("mixed"), ["UCa2", "UCa3"]);
        assert_eq!(dropped("faith"), ["UCa3"]);
        assert!(dropped("feed").is_empty());
        // Videos that name no channel are not one channel's.
        assert!(Filters::dropped(list(""), "mixed".into(), String::new()).is_empty());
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
    fn a_channels_row_is_matched_by_its_name_and_handle() {
        let row = VideoSummary {
            kind: "channel".into(),
            ..video("Blocked Name", "@handle", "UCanother", None)
        };
        assert_eq!(channel_of(&row), ("Blocked Name", Some("@handle")));
        let rules = Rules {
            typed_names: HashSet::from([fold_name("Blocked Name")]),
            ..Rules::default()
        };
        assert!(!allowed(&rules, &row));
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

    #[test]
    fn stored_rules_read_back_and_bad_values_keep_their_defaults() {
        let prefs = FilterPrefs {
            blocked_channels: vec![channel("UC1", "One")],
            min_length: 5.0,
            filter_followed: false,
            ..FilterPrefs::default()
        };
        assert_eq!(FilterPrefs::parse(&prefs.stored()), prefs);
        let bad = FilterPrefs::parse(
            r#"{"blockedChannels":[{"id":1},3],"minDurationMinutes":7,"hideShorts":"yes"}"#,
        );
        let before_the_switch = FilterPrefs {
            block_groups: true,
            ..FilterPrefs::default()
        };
        assert_eq!(bad, before_the_switch);
        assert_eq!(FilterPrefs::parse("{"), FilterPrefs::default());
        assert!(!FilterPrefs::parse("").block_groups);
    }

    #[test]
    fn a_channel_is_blocked_by_the_id_typed_or_the_name() {
        let id = "UCabcdefghijklmnopqrstuv";
        let link = format!("https://youtube.com/channel/{id}/videos");
        let typed = Filters::block_typed(Vec::new(), link).expect("not empty");
        assert_eq!(typed.blocked, id);
        let channels = typed.channels.expect("new");
        assert_eq!(channels, [channel(id, "")]);
        assert_eq!(
            Filters::block(channels.clone(), id.into(), "n".into()),
            None
        );
        let named = Filters::block_typed(channels, " Some One ".into()).expect("not empty");
        let channels = named.channels.expect("new");
        let again = Filters::block_typed(channels.clone(), "some one".into()).expect("not empty");
        assert_eq!(again.channels, None);
        let left = Filters::unblock(channels, String::new(), "Some One".into());
        assert_eq!(left.len(), 1);
        assert_eq!(Filters::block_typed(Vec::new(), "  ".into()), None);
        assert_eq!(channel_id("UC短"), None);
    }

    #[test]
    fn lists_change_by_one_item() {
        let list = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(Filters::add_keyword(list(&["Ab"]), " aB ".into()), None);
        assert_eq!(
            Filters::add_keyword(list(&["a"]), " b ".into()),
            Some(list(&["a", "b"]))
        );
        assert_eq!(
            Filters::toggled(list(&["a", "b"]), "a".into(), true),
            list(&["b", "a"])
        );
        assert_eq!(
            Filters::entries(list(&["a", "b"]), list(&["a", "c"]), false),
            list(&["b", "a", "c"])
        );
        assert_eq!(
            Filters::entries(list(&["a", "b"]), list(&["a"]), true),
            list(&["b"])
        );
    }
}
