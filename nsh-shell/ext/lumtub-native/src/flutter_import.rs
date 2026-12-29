//! Brings the Flutter app's data and settings into this app's storage at the
//! first start: the settings once, the library again whenever the Flutter app
//! added to it, for someone who still uses both. Each has a mark of its own.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lumtub_database::flutter_library::{self, Seen};
use lumtub_net::http;
use lumtub_settings::flutter_settings;
use lumtub_settings::learning_backup::write_atomic;
use nsh_core::prelude::*;
use nsh_core::storage::{QUOTA, Storage};

use crate::explore::FLUTTER_NAMES;
use crate::search::labels;

/// The state of the Flutter app's files as the library was brought over
/// ([flutter_library::stamp]).
const LIBRARY_MARK: &str = "flutterLibrary";
/// Set once the settings were brought over.
const SETTINGS_MARK: &str = "flutterSettings";
/// Left free in storage for what the app keeps afterwards.
const RESERVE: usize = 1 << 20;

/// Where what was brought over is noted ([Seen]), beside the storage's own
/// files so that both go together.
fn seen_file(root: &Path) -> PathBuf {
    root.join("data").join("nsh-library-seen.bin")
}

/// The library, when it was not brought over yet or the Flutter app wrote to
/// it since. A database that cannot be read now is tried again at the next
/// start.
async fn library(language: String) {
    let Some(root) = crate::ytdlp::app_root() else {
        return;
    };
    let mark = Storage::get_item(LIBRARY_MARK);
    let files = root.clone();
    let looked = http::runtime()
        .spawn_blocking(move || flutter_library::stamp(&files))
        .await;
    let Ok(stamp) = looked else {
        return;
    };
    if mark.as_deref() == Some(&stamp) {
        return;
    }
    let here: HashMap<&'static str, String> = flutter_library::KEYS
        .into_iter()
        .filter_map(|key| Some((key, Storage::get_item(key)?)))
        .collect();
    let used: usize = Storage::get_all_keys()
        .iter()
        .map(|key| key.len() + Storage::get_item(key).map_or(0, |v| v.len()))
        .sum();
    let room = QUOTA.saturating_sub(used + RESERVE);
    let file = seen_file(&root);
    let known = mark.map(|_| file.clone());
    let done = http::runtime()
        .spawn_blocking(move || {
            let before = known.and_then(|file| std::fs::read(file).ok());
            let before = Seen::read(&before.unwrap_or_default());
            flutter_library::import(&root, &here, room, &labels(&language), &before)
        })
        .await;
    let Ok(Ok(imported)) = done else {
        crate::app_warn!("the earlier library could not be read, trying again next start");
        return;
    };
    for (key, value) in imported.writes {
        if Storage::set_item(key, value).is_err() {
            crate::app_warn!("the earlier library did not fit in storage");
            return;
        }
    }
    let seen = imported.seen.bytes();
    let kept = http::runtime()
        .spawn_blocking(move || {
            if seen.is_empty() {
                return Ok(());
            }
            write_atomic(&file, &seen, None)
        })
        .await;
    if matches!(kept, Ok(Ok(()))) {
        let _ = Storage::set_item(LIBRARY_MARK, &stamp);
    }
    let n = imported.counts;
    if n != flutter_library::Counts::default() {
        crate::app_info!(
            "brought over {} history, {} positions, {} channels, {} groups, {} playlists, {} videos in lists, {} searches, {} marks, {} channel speeds",
            n.history,
            n.progress,
            n.channels,
            n.groups,
            n.playlists,
            n.videos,
            n.searches,
            n.marks,
            n.playback
        );
    }
}

/// The settings, when they were not brought over yet: each entry this app
/// does not hold is written, so what was chosen here stays.
async fn settings() {
    if Storage::get_item(SETTINGS_MARK).is_some() {
        return;
    }
    let Some(root) = crate::ytdlp::app_root() else {
        return;
    };
    let read = http::runtime()
        .spawn_blocking(move || {
            let config = root.join("config");
            if let Some(cache) = flutter_settings::cache_path(&config) {
                crate::local_files::adopt(cache);
            }
            flutter_settings::import(&config, &FLUTTER_NAMES)
        })
        .await;
    let Ok(writes) = read else {
        return;
    };
    let mut brought = 0;
    for (key, value) in writes {
        if Storage::get_item(key).is_some() {
            continue;
        }
        if Storage::set_item(key, value).is_ok() {
            brought += 1;
        } else {
            crate::app_warn!("an entry of the earlier settings did not fit in storage");
        }
    }
    let _ = Storage::set_item(SETTINGS_MARK, "1");
    if brought > 0 {
        crate::app_info!("brought over {brought} entries of the earlier settings");
    }
}

/// What the Flutter app left on this device.
#[module]
pub struct FlutterImport;

#[module]
impl FlutterImport {
    /// Brings over what was not brought over yet; `language` is the
    /// interface's, for view counts. Ends before the lists are read.
    pub async fn run(language: String) {
        library(language).await;
    }

    /// Brings over the settings that were not brought over yet. Ends before
    /// any setting is read.
    pub async fn settings() {
        settings().await;
    }
}
