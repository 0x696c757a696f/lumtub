//! The backup file of Export settings and Import settings, a zip as the
//! Flutter app writes it (lib/app/settings_actions.dart `exportBackup`,
//! `importBackup`): the settings document, the library, and everything
//! learnt (the vocabulary book with its pictures and sounds, reviews, known
//! words, AI explanations, where each study stopped), written and merged by
//! the core (`lumtub_core::learning_backup`). Accounts and keys stay out.

use std::path::PathBuf;

use lumtub_core::learning_backup::{self, Export};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::learning_sync::{absorb, folders, snapshots};
use crate::wander::blocking;

/// The largest backup read, in bytes.
const MAX_BACKUP: usize = 512 << 20;

/// What a backup brought in.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BackupImported {
    /// The settings document the backup holds, as JSON text; empty when it
    /// holds none.
    pub settings: String,
    /// How many learning entries were added.
    pub learnt: f64,
    /// How many pictures, sounds and explanations were added.
    pub media: f64,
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

    /// Reads the backup [file] (the bytes of a zip), adds what it learnt that
    /// this device lacks and answers its settings; the reason when it is
    /// not a backup.
    pub async fn import(file: Vec<u8>) -> Result<BackupImported, String> {
        if file.len() > MAX_BACKUP {
            return Err("too big".to_owned());
        }
        blocking(move || {
            // The app's own folder, not the shared temporary one, where others
            // could read the learning data or plant a link.
            let folder = crate::ytdlp::app_root()
                .ok_or("No data folder.")?
                .join("cache")
                .join("temp");
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let path = folder.join(format!("import-{}.zip", std::process::id()));
            lumtub_core::vault::write_private(&path, &file).map_err(|e| e.to_string())?;
            let taken = snapshots();
            let read = learning_backup::import(&path, &taken, &folders());
            let _ = std::fs::remove_file(&path);
            let imported = read?;
            absorb(&imported.stores, &taken);
            let learnt: usize = imported
                .stores
                .values()
                .filter_map(|entry| entry["changed"].as_array())
                .map(Vec::len)
                .sum();
            Ok(BackupImported {
                settings: imported
                    .settings
                    .map_or_else(String::new, |settings| settings.to_string()),
                learnt: learnt as f64,
                media: imported.media as f64,
            })
        })
        .await
        .unwrap_or_else(|| Err("stopped".to_owned()))
    }
}
