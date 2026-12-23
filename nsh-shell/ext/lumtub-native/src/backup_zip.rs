//! The backup file of Export settings and Import settings, a zip as the
//! Flutter app writes it (lib/app/settings_actions.dart `exportBackup`,
//! `importBackup`): the settings document, the library, and everything
//! learnt (the vocabulary book with its pictures and sounds, reviews, known
//! words, AI explanations, where each study stopped), written and merged by
//! the core (`lumtub_settings::learning_backup`). Accounts and keys stay out.
//! The JSON file of older versions is read too; what the settings document
//! adds to the lists here is worked out in backup_merge.rs, and the Flutter
//! app's settings become this app's in `lumtub_settings::flutter_settings`.

use std::path::PathBuf;

use lumtub_settings::learning_backup::{self, Export};
use lumtub_settings::{backup_merge, flutter_settings, synced_storage};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use serde_json::{Map, Value};

use crate::explore::FLUTTER_NAMES;
use crate::languages::shown;
use crate::learning_sync::{absorb, folders, snapshots};
use crate::search::labels;
use crate::settings_rules::object;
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
    /// path. The library in its `storage` is written as the Flutter app's
    /// backups hold it too, so either app finds it.
    pub async fn export(settings: String) -> Result<String, String> {
        let mut settings = serde_json::from_str::<Value>(&settings)
            .ok()
            .filter(Value::is_object)
            .ok_or("the settings are not a document")?;
        blocking(move || {
            let kept = serde_json::from_value(settings["storage"].clone()).unwrap_or_default();
            settings["library"] = synced_storage::library(&kept);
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
        let stored = Storage::get_item("preferences").unwrap_or_default();
        let device = object(&stored).remove(AUDIO_DEVICE);
        blocking(move || {
            let (document, learnt) = if file.starts_with(b"PK") {
                let (settings, learnt) = unzip(&file)?;
                (settings.and_then(backup_merge::document), learnt)
            } else {
                let document = backup_merge::parse(&file).ok_or("not a Lumtub backup")?;
                (Some(document), 0)
            };
            let here: Map<String, Value> = serde_json::from_str(&here).unwrap_or_default();
            let settings = document.as_ref().map_or_else(Vec::new, |document| {
                flutter_settings(document, &kept, device)
            });
            let mut merged = document.map_or_else(Default::default, |document| {
                backup_merge::merge(document, &here, &kept, &untitled, &labels(&shown()))
            });
            merged.writes.extend(settings);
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

/// The sound output, which a backup leaves to each device
/// (`_settingsDocument`).
const AUDIO_DEVICE: &str = "audioDevice";

/// The settings of [document] when the Flutter app wrote it (its `player`,
/// `appearance` and `preferences` rather than this app's `storage`), as the
/// storage entries among [kept]; `preferences` keeps this device's sound
/// output, [device].
fn flutter_settings(
    document: &Map<String, Value>,
    kept: &[String],
    device: Option<Value>,
) -> Vec<(String, String)> {
    if document.contains_key("storage") {
        return Vec::new();
    }
    let part = |key: &str| document.get(key)?.as_object().cloned();
    let entries = flutter_settings::entries(
        part("preferences"),
        part("player"),
        part("appearance"),
        &FLUTTER_NAMES,
    );
    let mut writes = Vec::new();
    for (key, mut value) in entries {
        if !kept.iter().any(|k| k == key) {
            continue;
        }
        if key == "preferences" {
            let mut preferences = object(&value);
            preferences.remove(AUDIO_DEVICE);
            if let Some(device) = &device {
                preferences.insert(AUDIO_DEVICE.to_owned(), device.clone());
            }
            value = Value::Object(preferences).to_string();
        }
        writes.push((key.to_owned(), value));
    }
    writes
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn document(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    fn entry(writes: &[(String, String)], key: &str) -> Option<String> {
        let (_, value) = writes.iter().find(|(k, _)| k == key)?;
        Some(value.clone())
    }

    #[test]
    fn a_flutter_backups_settings_become_the_kept_entries() {
        let backup = document(json!({
            "app": "Lumtub",
            "version": 2,
            "player": {"defaultSpeed": 1.5, "maxHeight": 720},
            "appearance": {"skin": "aero", "layout": "list"},
            "preferences": {"autoPlay": false, "hideShorts": true, "batteryAsked": true},
        }));
        let kept: Vec<String> = ["preferences", "filters", "looks", "skin"]
            .map(str::to_owned)
            .into();
        let writes = flutter_settings(&backup, &kept, Some(json!("alsa/hdmi")));
        assert_eq!(entry(&writes, "skin").as_deref(), Some("aero"));
        assert_eq!(
            object(&entry(&writes, "preferences").unwrap_or_default()),
            document(json!({
                "autoPlay": false,
                "defaultSpeed": 1.5,
                "defaultQuality": 720,
                "audioDevice": "alsa/hdmi",
            }))
        );
        assert_eq!(
            object(&entry(&writes, "filters").unwrap_or_default())["hideShorts"],
            true
        );
        assert_eq!(
            object(&entry(&writes, "looks").unwrap_or_default())["layout"],
            "list"
        );
        // What the caller does not keep whole is left.
        assert!(entry(&writes, "batteryAsked").is_none());
        assert!(entry(&writes, "themeMode").is_none());
    }

    #[test]
    fn this_apps_own_backup_and_one_without_settings_give_none() {
        let kept = vec!["preferences".to_owned(), "skin".to_owned()];
        let own = document(json!({
            "app": "Lumtub",
            "storage": {"preferences": "{}"},
            "preferences": {"autoPlay": false},
        }));
        assert!(flutter_settings(&own, &kept, None).is_empty());
        let bare = document(json!({"app": "Lumtub", "library": {}, "player": 3}));
        assert!(flutter_settings(&bare, &kept, None).is_empty());
    }
}
