//! Brings the Flutter app's data and settings into this app's storage at the
//! first start. Each step has a mark of its own, so it runs once.

use std::collections::HashMap;

use lumtub_database::flutter_library;
use lumtub_net::http;
use lumtub_settings::flutter_settings;
use nsh_core::prelude::*;
use nsh_core::storage::{QUOTA, Storage};

use crate::search::{clock, format_count};

/// Set once the library was brought over.
const LIBRARY_MARK: &str = "flutterLibrary";
/// Set once the settings were brought over.
const SETTINGS_MARK: &str = "flutterSettings";
/// Left free in storage for what the app keeps afterwards.
const RESERVE: usize = 1 << 20;

/// The library, when it was not brought over yet. A database that cannot be
/// read now is tried again at the next start.
async fn library(language: String) {
    if Storage::get_item(LIBRARY_MARK).is_some() {
        return;
    }
    let Some(root) = crate::ytdlp::app_root() else {
        return;
    };
    let here: HashMap<&'static str, String> = flutter_library::KEYS
        .into_iter()
        .filter_map(|key| Some((key, Storage::get_item(key)?)))
        .collect();
    let used: usize = Storage::get_all_keys()
        .iter()
        .map(|key| key.len() + Storage::get_item(key).map_or(0, |v| v.len()))
        .sum();
    let room = QUOTA.saturating_sub(used + RESERVE);
    let done = http::runtime()
        .spawn_blocking(move || {
            let labels = |seconds: Option<f64>, views: Option<f64>| {
                (
                    seconds.map(clock).unwrap_or_default(),
                    views
                        .map(|v| format_count(v, &language))
                        .unwrap_or_default(),
                )
            };
            flutter_library::import(&root, &here, room, &labels)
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
    let _ = Storage::set_item(LIBRARY_MARK, "1");
    let n = imported.counts;
    if n != flutter_library::Counts::default() {
        crate::app_info!(
            "brought over {} history, {} positions, {} channels, {} groups, {} playlists, {} videos in lists, {} searches",
            n.history,
            n.progress,
            n.channels,
            n.groups,
            n.playlists,
            n.videos,
            n.searches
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
            let explore = flutter_settings::Explore {
                region: &crate::explore::flutter_region,
                language: &crate::explore::flutter_language,
            };
            let config = root.join("config");
            if let Some(cache) = flutter_settings::cache_path(&config) {
                crate::local_files::adopt(cache);
            }
            flutter_settings::import(&config, &explore)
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
