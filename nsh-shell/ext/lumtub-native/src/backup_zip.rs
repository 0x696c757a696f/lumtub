//! The backup file of Export settings and Import settings, a zip as the
//! Flutter app writes it (lib/app/settings_actions.dart `exportBackup`,
//! `importBackup`): the settings document, the library, and everything
//! learnt (the vocabulary book with its pictures and sounds, reviews, known
//! words, AI explanations, where each study stopped), written and merged by
//! the core (`lumtub_settings::learning_backup`). Accounts and keys stay out.
//! The JSON file of older versions is read too; what the settings document
//! adds here is worked out in backup_merge.rs.

use std::path::PathBuf;

use lumtub_settings::learning_backup::{self, Export};
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::backup_merge;
use crate::learning_sync::{absorb, folders, snapshots};
use crate::wander::blocking;

/// The largest backup read, in bytes.
const MAX_BACKUP: usize = 512 << 20;

/// A storage key and the text to keep under it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BackupWrite {
    pub key: String,
    pub value: String,
}

/// What a backup brought in.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BackupImported {
    /// The storage to write, settings and merged lists.
    pub writes: Vec<BackupWrite>,
    /// How many followed channels, videos and playlists that adds.
    pub channels: f64,
    pub videos: f64,
    pub playlists: f64,
    /// How many learning entries were added.
    pub learnt: f64,
}

/// The backup files.
#[module]
pub struct BackupZip;

#[module]
impl BackupZip {
    /// Writes [settings], the settings document (JSON text), with everything
    /// learnt into the download folder as `Lumtub_backup_YYYYMMDD.zip`; its
    /// path.
    pub async fn export(settings: String) -> Result<String, String> {
        let settings = serde_json::from_str::<Value>(&settings)
            .ok()
            .filter(Value::is_object)
            .ok_or("the settings are not a document")?;
        blocking(move || {
            let folder = PathBuf::from(crate::downloads::directory());
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let out = folder.join(format!("Lumtub_backup_{}.zip", crate::downloads::today()));
            learning_backup::export(&Export {
                out: &out,
                settings: Some(&settings),
                stores: &snapshots(),
                folders: &folders(),
            })?;
            Ok(out.display().to_string())
        })
        .await
        .unwrap_or_else(|| Err("stopped".to_owned()))
    }

    /// Reads the backup [file] (the bytes of a zip, or of the JSON file of
    /// older versions), adds what it learnt that this device lacks and
    /// answers the storage to write; the reason when it is not a backup.
    /// [here] holds this device's `follows`, `playlists` and `groups` (a
    /// JSON object of the stored texts), [kept] the settings keys taken
    /// whole, [untitled] the name of a playlist that has none.
    pub async fn import(
        file: Vec<u8>,
        here: String,
        kept: Vec<String>,
        untitled: String,
    ) -> Result<BackupImported, String> {
        if file.len() > MAX_BACKUP {
            return Err("too big".to_owned());
        }
        blocking(move || {
            let (document, learnt) = if file.starts_with(b"PK") {
                let (settings, learnt) = unzip(&file)?;
                (settings.and_then(backup_merge::document), learnt)
            } else {
                let document = backup_merge::parse(&file).ok_or("not a Lumtub backup")?;
                (Some(document), 0)
            };
            let here: Map<String, Value> = serde_json::from_str(&here).unwrap_or_default();
            let merged = document.map_or_else(Default::default, |document| {
                backup_merge::merge(document, &here, &kept, &untitled)
            });
            Ok(BackupImported {
                writes: merged
                    .writes
                    .into_iter()
                    .map(|(key, value)| BackupWrite { key, value })
                    .collect(),
                channels: merged.channels as f64,
                videos: merged.videos as f64,
                playlists: merged.playlists as f64,
                learnt: learnt as f64,
            })
        })
        .await
        .unwrap_or_else(|| Err("stopped".to_owned()))
    }
}

/// Takes in the learning data of the zip [file]; its settings document and
/// how many entries were added.
fn unzip(file: &[u8]) -> Result<(Option<Value>, usize), String> {
    // The app's own folder, not the shared temporary one, where others could
    // read the learning data or plant a link.
    let folder = crate::ytdlp::app_root()
        .ok_or("No data folder.")?
        .join("cache")
        .join("temp");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(format!("import-{}.zip", std::process::id()));
    lumtub_platform::vault::write_private(&path, file).map_err(|e| e.to_string())?;
    let taken = snapshots();
    let read = learning_backup::import(&path, &taken, &folders());
    let _ = std::fs::remove_file(&path);
    let imported = read?;
    absorb(&imported.stores, &taken);
    let learnt = imported
        .stores
        .values()
        .filter_map(|entry| entry["changed"].as_array())
        .map(Vec::len)
        .sum();
    Ok((imported.settings, learnt))
}
