//! Lumtub's own folders (lib/cache_manager.dart): the data folder, and the
//! cache folders it made, which Clear cache empties. A chosen parent folder
//! is never deleted or scanned as if it belonged to Lumtub.

use std::path::PathBuf;
use std::sync::{LazyLock, RwLock};

use lumtub_platform::atomic::write_atomic;
use lumtub_platform::cache_folders::{self, CHOSEN_NAME, MANAGED};
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::youtube::{message, on_core};

/// The folders yt-dlp downloads and recordings use while they run.
const FOR_DOWNLOADS: [&str; 2] = ["temp", "yt-dlp"];
/// What Lumtub learned about videos and channels, kept beside the cache
/// folders: languages heard, facts, pictures, AI labels.
const LOOKUPS: [&str; 9] = [
    "heard_languages_2.json",
    "text_languages.json",
    "video_facts.json",
    "channel_avatars.json",
    "portrait_thumbnails.json",
    "emoji_pictures.json",
    "ai_labels.json",
    "ai_channels.json",
    "catholic_channels.json",
];

/// The most of the saved cache location read.
const MAX_PATH: u64 = 0xffff;

/// The cache folder the user chose, none for the one in the data folder.
static CHOSEN: LazyLock<RwLock<Option<PathBuf>>> = LazyLock::new(|| {
    let read = || {
        let file = std::fs::File::open(chosen_file()?).ok()?;
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::Read::take(file, MAX_PATH), &mut text).ok()?;
        let path = PathBuf::from(text.trim());
        path.is_absolute().then_some(path)
    };
    RwLock::new(read())
});

/// Where the chosen cache folder is written down: a path of this device, so
/// neither a backup nor resetting the settings touches it.
fn chosen_file() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("cache-location.txt"))
}

/// Where the cache folders ([MANAGED]) are: the chosen folder while it can
/// be used, else the one in the data folder. What Lumtub learned
/// ([LOOKUPS]) and anything private stays in the data folder's.
pub(crate) fn cache_root() -> Option<PathBuf> {
    let chosen = CHOSEN.read().expect("lock poisoned by a panic").clone();
    chosen
        .filter(|root| std::fs::create_dir_all(root).is_ok())
        .or_else(own_cache)
}

fn own_cache() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("cache"))
}

/// Writes down that the cache is in [target] from now on.
fn choose(target: PathBuf) -> std::io::Result<()> {
    let file = chosen_file().ok_or(std::io::ErrorKind::NotFound)?;
    write_atomic(&file, target.to_string_lossy().as_bytes(), None)?;
    *CHOSEN.write().expect("lock poisoned by a panic") = Some(target);
    Ok(())
}

/// What Clear cache did.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CacheCleared {
    /// Bytes freed.
    pub freed: f64,
    /// Files in use, left for next time.
    pub skipped: f64,
    /// yt-dlp's folders were kept while downloads run.
    pub kept_for_downloads: bool,
}

/// Takes over the cache folder [target] the Flutter app used, unless one
/// was chosen here.
pub(crate) fn adopt(target: PathBuf) {
    let chosen = CHOSEN.read().expect("lock poisoned by a panic").is_some();
    if !chosen && choose(target).is_err() {
        crate::app_warn!("the earlier cache location was not taken over");
    }
}

/// Lumtub's folders.
#[module]
pub struct LocalFiles;

#[module]
impl LocalFiles {
    /// "1.2 MB" (lib/models.dart `formatBytes`).
    pub fn format_bytes(bytes: f64) -> String {
        const KB: f64 = 1024.0;
        // The sum of no files is minus zero.
        let bytes = bytes + 0.0;
        if bytes < KB * KB {
            format!("{:.1} KB", bytes / KB)
        } else if bytes < KB * KB * KB {
            format!("{:.1} MB", bytes / (KB * KB))
        } else {
            format!("{:.2} GB", bytes / (KB * KB * KB))
        }
    }

    /// The data folder: settings, watch history, favorites and components.
    pub fn data_root() -> String {
        crate::ytdlp::app_root().map_or_else(String::new, |p| p.display().to_string())
    }

    /// Shows the data folder in the file manager.
    pub fn reveal_data() -> bool {
        let root = Self::data_root();
        !root.is_empty() && crate::downloads::reveal(None, &root)
    }

    /// The cache folder: thumbnails, temporary files, yt-dlp's and mpv's.
    pub fn cache_root() -> String {
        cache_root().map_or_else(String::new, |p| p.display().to_string())
    }

    /// Shows the system's folder dialog for a new place of the cache; the
    /// folder it would be in, none when cancelled.
    pub async fn pick_cache_folder() -> Result<Option<String>, String> {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            return Ok(None);
        }
        let picked = nsh_core::element::pick_paths(OpenDialog::folders()).await?;
        let Some(folder) = picked.and_then(|paths| paths.into_iter().next()) else {
            return Ok(None);
        };
        let target = folder.join(CHOSEN_NAME);
        if cache_root().is_some_and(|root| cache_folders::nested(&root, &target)) {
            return Err(message(
                "The new cache location can't be inside the current cache folders.",
                &[],
            ));
        }
        Ok(Some(target.to_string_lossy().into_owned()))
    }

    /// Puts the cache in [target] from now on, with [migrate] what is in it
    /// too. yt-dlp's folders stay behind while a download uses them.
    pub async fn move_cache(target: String, migrate: bool) -> Result<(), String> {
        let work = move || {
            let target = PathBuf::from(target);
            let moved = match cache_root() {
                Some(from) if migrate => {
                    let busy = crate::downloads::working();
                    let names: Vec<&str> = MANAGED
                        .into_iter()
                        .filter(|name| !(busy && FOR_DOWNLOADS.contains(name)))
                        .collect();
                    cache_folders::migrate(&from, &target, &names, || choose(target.clone()))
                }
                _ => cache_folders::prepare(&target).and_then(|()| choose(target)),
            };
            moved.map_err(|error| {
                message(
                    "New cache location unavailable, still using the original: {0}",
                    &[&error.to_string()],
                )
            })
        };
        on_core(async {
            tokio::task::spawn_blocking(work)
                .await
                .map_err(|error| error.to_string())?
        })
        .await
    }

    /// Writes [text], a settings backup, into the download folder as
    /// `Lumtub_backup_YYYYMMDD.json`; its path.
    pub async fn save_backup(text: String) -> Result<String, String> {
        on_core(async move {
            let folder = PathBuf::from(crate::downloads::directory());
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let path = folder.join(format!("Lumtub_backup_{}.json", crate::downloads::today()));
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        })
        .await
    }

    /// The bytes in Lumtub's cache folders.
    pub async fn cache_size() -> Result<f64, String> {
        on_core(async {
            let Some(root) = cache_root() else {
                return Ok(0.0);
            };
            let sizes = MANAGED.map(|name| {
                let (files, _) = cache_folders::list(&root.join(name));
                files.iter().map(|(_, size)| *size as f64).sum::<f64>()
            });
            Ok(sizes.iter().sum())
        })
        .await
    }

    /// Empties Lumtub's cache folders, keeping the folders; with
    /// [lookups], also what it learned about videos and channels. A file in
    /// use is skipped; yt-dlp's folders are left alone while downloads run.
    pub async fn clear_cache(lookups: bool) -> Result<CacheCleared, String> {
        on_core(async move {
            let Some(root) = cache_root() else {
                return Err("no cache folder".to_owned());
            };
            let busy = crate::downloads::working();
            let (mut freed, mut skipped) = (0u64, 0u64);
            for name in MANAGED {
                if busy && FOR_DOWNLOADS.contains(&name) {
                    continue;
                }
                let (files, mut folders) = cache_folders::list(&root.join(name));
                for (file, size) in files {
                    if std::fs::remove_file(file).is_ok() {
                        freed += size;
                    } else {
                        skipped += 1;
                    }
                }
                folders.sort_by_key(|f| std::cmp::Reverse(f.as_os_str().len()));
                for folder in folders {
                    let _ = std::fs::remove_dir(folder);
                }
            }
            if let Some(own) = own_cache().filter(|_| lookups) {
                for name in LOOKUPS {
                    let _ = std::fs::remove_file(own.join(name));
                }
            }
            crate::app_info!("cleared {freed} bytes of cache, {skipped} files in use left");
            Ok(CacheCleared {
                freed: freed as f64,
                skipped: skipped as f64,
                kept_for_downloads: busy,
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_the_flutter_app_writes_them() {
        assert_eq!(LocalFiles::format_bytes([].iter().sum()), "0.0 KB");
        assert_eq!(LocalFiles::format_bytes(1536.0), "1.5 KB");
        assert_eq!(LocalFiles::format_bytes(3.0 * 1048576.0), "3.0 MB");
        assert_eq!(LocalFiles::format_bytes(1.5 * 1073741824.0), "1.50 GB");
    }
}
