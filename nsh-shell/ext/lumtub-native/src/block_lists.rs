//! The block lists (lib/blocked_groups.dart, lib/block_list_updates.dart):
//! controversial religious groups, state propaganda media and the other
//! lists, built into the core or a newer signed download. Only channel
//! names, @handles and channel ids are matched, never titles.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{LazyLock, RwLock};
use std::time::{Duration, SystemTime};

use lumtub_extractor::filter::{Blocks, Channel};
use lumtub_extractor::lists::{Action, List};
use lumtub_extractor::lists_update;
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::json;

use crate::search::VideoSummary;
use crate::youtube::on_core;

/// Where the signed lists are published.
const BASE: &str = "https://github.com/0x696c757a696f/lumtub/releases/download/lists";
/// How often a check asks again.
const CHECKED_FOR: Duration = Duration::from_secs(24 * 60 * 60);

const RELIGION: &str = "religion";
const MEDIA: &str = "state-media";

fn folder() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("data"))
}

/// The lists in use this run: read once, a download taken meanwhile is
/// used from the next start.
struct Loaded {
    version: u64,
    lists: Vec<List>,
}

static LOADED: LazyLock<Loaded> = LazyLock::new(|| {
    let (version, _, lists, _) = folder().map_or_else(
        || {
            (
                lists_update::built_version(),
                String::new(),
                lumtub_extractor::lists::built_in().to_vec(),
                false,
            )
        },
        |f| lists_update::current(&f),
    );
    Loaded { version, lists }
});

/// A newer version taken this run, used after a restart.
static WAITING: RwLock<Option<u64>> = RwLock::new(None);

/// What Settings say about the lists.
#[derive(Default)]
struct Choice {
    groups: bool,
    media: bool,
    others: bool,
    enabled: HashSet<String>,
    allowed_groups: HashSet<String>,
    allowed_media: HashSet<String>,
    allowed_entries: HashSet<String>,
}

/// The choice and the matchers built from it.
struct State {
    choice: Choice,
    matchers: Vec<Blocks>,
}

static STATE: LazyLock<RwLock<State>> = LazyLock::new(|| {
    RwLock::new(State {
        choice: Choice::default(),
        matchers: Vec::new(),
    })
});

fn category(list: &List) -> &'static str {
    if list.categories.iter().any(|c| c == RELIGION) {
        RELIGION
    } else if list.categories.iter().any(|c| c == MEDIA) {
        MEDIA
    } else {
        ""
    }
}

/// Whether [list] is ticked (`groupOn`): a choice the user made stands
/// whatever a later version of the lists makes the default.
fn is_on(choice: &Choice, list: &List) -> bool {
    let media = category(list) == MEDIA;
    let ticked = choice.enabled.contains(&list.id);
    let unticked = if media {
        &choice.allowed_media
    } else {
        &choice.allowed_groups
    }
    .contains(&list.id);
    if ticked != unticked {
        return ticked;
    }
    let default = if category(list).is_empty() {
        list.default_on
    } else {
        list.suggested
    };
    if default { !unticked } else { ticked }
}

/// A matcher for the ticked [lists] without the unticked entries.
fn matcher<'a>(lists: impl Iterator<Item = &'a List>, allowed: &HashSet<String>) -> Blocks {
    let (mut channels, mut exact, mut handles, mut ids) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for list in lists {
        for record in &list.records {
            if allowed.contains(&format!("{}/{}", list.id, record.slug)) {
                continue;
            }
            channels.extend(record.prefixes.iter().map(|p| p.to_lowercase()));
            exact.extend(record.names.iter().map(|n| n.to_lowercase()));
            handles.extend(
                record
                    .handles
                    .iter()
                    .map(|h| format!("@{}", h.to_lowercase())),
            );
            ids.extend(record.ids.iter().cloned());
        }
    }
    serde_json::from_value(
        json!({"channels": channels, "exact": exact, "handles": handles, "ids": ids}),
    )
    .unwrap_or_default()
}

fn rebuild(state: &mut State) {
    let choice = &state.choice;
    let on = |wanted: &'static str, switch: bool| {
        LOADED.lists.iter().filter(move |l| {
            switch
                && category(l) == wanted
                && is_on(choice, l)
                && (!wanted.is_empty() || matches!(l.action, Action::Hide | Action::Quiet))
        })
    };
    state.matchers = vec![
        matcher(on(RELIGION, choice.groups), &choice.allowed_entries),
        matcher(on(MEDIA, choice.media), &choice.allowed_entries),
        matcher(on("", choice.others), &choice.allowed_entries),
    ];
}

/// Whether [video]'s channel is on a ticked list.
pub(crate) fn blocks(video: &VideoSummary) -> bool {
    let (name, handle) = crate::filters::channel_of(video);
    blocks_channel(name, Some(&video.channel_id), handle)
}

/// Whether the channel [name], [id] or [handle] names is on a ticked list.
pub(crate) fn blocks_channel(name: &str, id: Option<&str>, handle: Option<&str>) -> bool {
    let state = STATE.read().expect("lock poisoned by a panic");
    if state.matchers.iter().all(Blocks::is_empty) {
        return false;
    }
    let channel = Channel {
        name: name.to_owned(),
        id: id.filter(|i| !i.is_empty()).map(str::to_owned),
        handle: handle.map(str::to_owned),
    };
    state.matchers.iter().any(|m| m.matches(&channel))
}

/// One entry of a list, for its page.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BlockEntry {
    /// `list/slug`, what an unticked entry is kept as.
    pub key: String,
    /// `channel` (names a channel's name starts with), `exact`, `handle`
    /// or `id`.
    pub kind: String,
    /// What it is shown as, then its other forms.
    pub forms: Vec<String>,
}

/// A list Settings offer.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BlockGroup {
    pub id: String,
    /// The name in the asked language, else in English.
    pub label: String,
    /// In English, a key of assets/l10n.
    pub note: Option<String>,
    /// Off unless ticked.
    pub not_by_default: bool,
    pub on: bool,
    pub entries: Vec<BlockEntry>,
}

/// The lists in use.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BlockListVersion {
    /// Seconds since 1970 of the lists' commit.
    pub version: f64,
    /// A newer version taken, used after a restart.
    pub waiting: Option<f64>,
}

fn entries(list: &List) -> Vec<BlockEntry> {
    list.records
        .iter()
        .map(|r| {
            let handles: Vec<String> = r.handles.iter().map(|h| format!("@{h}")).collect();
            let (kind, first) = if !r.prefixes.is_empty() {
                ("channel", &r.prefixes)
            } else if !r.names.is_empty() {
                ("exact", &r.names)
            } else if !handles.is_empty() {
                ("handle", &handles)
            } else {
                ("id", &r.ids)
            };
            let mut forms = first.clone();
            for (other, list) in [("exact", &r.names), ("handle", &handles), ("id", &r.ids)] {
                if other != kind {
                    forms.extend(list.iter().cloned());
                }
            }
            BlockEntry {
                key: format!("{}/{}", list.id, r.slug),
                kind: kind.to_owned(),
                forms,
            }
        })
        .collect()
}

/// Downloads the published lists when a day has passed since the last
/// check (or [force]) and keeps them when newer and signed.
async fn update(force: bool) -> Result<(), String> {
    let folder = folder().ok_or("no data folder")?;
    let checked = folder.join("lists-checked");
    let fresh = std::fs::metadata(&checked)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < CHECKED_FOR);
    if fresh && !force {
        return Ok(());
    }
    let get = |name: &'static str| async move {
        let response = http::client()
            .get(format!("{BASE}/{name}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("HTTP {} for {name}", response.status().as_u16()));
        }
        http::read_capped(response)
            .await
            .ok_or_else(|| format!("{name} was cut off"))
    };
    let signature = tokio::time::timeout(Duration::from_secs(30), get("lists.json.sig"))
        .await
        .map_err(|_| "timed out".to_owned())??;
    if lists_update::kept_signature(&folder).as_ref() == Some(&signature) {
        crate::app_info!("block lists are up to date");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        return std::fs::write(checked, b"").map_err(|e| e.to_string());
    }
    let json = tokio::time::timeout(Duration::from_secs(120), get("lists.json"))
        .await
        .map_err(|_| "timed out".to_owned())??;
    let taken = lists_update::take(&json, &signature, &folder)?;
    if taken.newer {
        *WAITING.write().expect("lock poisoned by a panic") = Some(taken.version);
        crate::app_info!(
            "block lists version {} downloaded ({} lists, {} records); used from the next start",
            taken.version,
            taken.lists,
            taken.records
        );
    } else {
        crate::app_info!("block lists are up to date");
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::fs::write(checked, b"").map_err(|e| e.to_string())
}

/// The block lists.
#[module]
pub struct BlockLists;

#[module]
impl BlockLists {
    /// Uses these choices from the next list on: the religious groups,
    /// state media and other lists switched on; lists ticked (`enabled`)
    /// or unticked (`allowed_groups`, `allowed_media`) against their
    /// default; entries unticked one by one (`list/slug`).
    pub fn set(
        groups: bool,
        media: bool,
        others: bool,
        enabled: Vec<String>,
        allowed_groups: Vec<String>,
        allowed_media: Vec<String>,
        allowed_entries: Vec<String>,
    ) {
        let mut state = STATE.write().expect("lock poisoned by a panic");
        state.choice = Choice {
            groups,
            media,
            others,
            enabled: enabled.into_iter().collect(),
            allowed_groups: allowed_groups.into_iter().collect(),
            allowed_media: allowed_media.into_iter().collect(),
            allowed_entries: allowed_entries.into_iter().collect(),
        };
        rebuild(&mut state);
    }

    /// The lists of `kind` (`religion` or `state-media`), named in
    /// `language` where the list has the name, each with whether it is
    /// ticked now.
    pub fn groups(kind: String, language: String) -> Vec<BlockGroup> {
        let base = language.split('-').next().unwrap_or_default().to_owned();
        let state = STATE.read().expect("lock poisoned by a panic");
        LOADED
            .lists
            .iter()
            .filter(|l| category(l) == kind && !kind.is_empty())
            .map(|l| BlockGroup {
                id: l.id.clone(),
                label: l
                    .names
                    .iter()
                    .find(|(tag, _)| *tag == language)
                    .or_else(|| l.names.iter().find(|(tag, _)| *tag == base))
                    .map_or_else(|| l.name.clone(), |(_, name)| name.clone()),
                note: l.note.clone(),
                not_by_default: !l.suggested,
                on: is_on(&state.choice, l),
                entries: entries(l),
            })
            .collect()
    }

    /// The version in use and one waiting for a restart.
    pub fn version() -> BlockListVersion {
        BlockListVersion {
            version: LOADED.version as f64,
            waiting: WAITING
                .read()
                .expect("lock poisoned by a panic")
                .map(|v| v as f64),
        }
    }

    /// Checks for newer lists, at most once a day unless `force`.
    pub async fn update(force: bool) -> Result<BlockListVersion, String> {
        on_core(async move {
            if let Err(e) = update(force).await {
                crate::app_warn!("could not update the block lists: {e}");
            }
            Ok(Self::version())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(channel: &str, id: &str) -> VideoSummary {
        VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: "dQw4w9WgXcQ".into(),
            kind: "video".into(),
            title: String::new(),
            channel: channel.into(),
            channel_id: id.into(),
            seconds: None,
            views: None,
            live: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    #[test]
    fn ticked_lists_block_their_channels_and_unticked_entries_do_not() {
        let religion = LOADED
            .lists
            .iter()
            .find(|l| category(l) == RELIGION && l.suggested)
            .expect("a suggested religion list is built in");
        let name = religion
            .records
            .iter()
            .find_map(|r| r.names.first().or(r.prefixes.first()))
            .expect("a record with a name")
            .clone();
        BlockLists::set(true, false, false, vec![], vec![], vec![], vec![]);
        assert!(blocks(&video(&name, "")));
        assert!(!blocks(&video("Some cooking channel", "")));
        let every: Vec<String> = BlockLists::groups(RELIGION.into(), "en".into())
            .into_iter()
            .flat_map(|g| g.entries.into_iter().map(|e| e.key))
            .collect();
        BlockLists::set(true, false, false, vec![], vec![], vec![], every);
        assert!(!blocks(&video(&name, "")));
        BlockLists::set(false, false, false, vec![], vec![], vec![], vec![]);
        assert!(!blocks(&video(&name, "")));
        assert!(
            BlockLists::groups(RELIGION.into(), "en".into())
                .iter()
                .any(|g| g.id == religion.id && g.on)
        );
    }
}
