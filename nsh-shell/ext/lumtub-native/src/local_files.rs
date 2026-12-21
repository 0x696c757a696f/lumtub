//! Lumtub's own folders (lib/cache_manager.dart): the data folder, and the
//! cache folders it made, which Clear cache empties. A chosen parent folder
//! is never deleted or scanned as if it belonged to Lumtub.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;

use crate::youtube::on_core;

/// The folders Lumtub makes in its cache folder.
const MANAGED: [&str; 5] = ["thumbnails", "temp", "yt-dlp", "mpv", "channels"];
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

fn cache_root() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("cache"))
}

/// The files under [dir], links not followed.
fn files(dir: &Path, found: &mut Vec<(PathBuf, u64)>, folders: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            folders.push(entry.path());
            files(&entry.path(), found, folders);
        } else if kind.is_file() {
            found.push((entry.path(), entry.metadata().map_or(0, |m| m.len())));
        }
    }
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

/// Lumtub's folders.
#[module]
pub struct LocalFiles;

#[module]
impl LocalFiles {
    /// "1.2 MB" (lib/models.dart `formatBytes`).
    pub fn format_bytes(bytes: f64) -> String {
        const KB: f64 = 1024.0;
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

    /// Shows the cache folder in the file manager.
    pub fn reveal_cache() -> bool {
        let root = Self::cache_root();
        !root.is_empty() && crate::downloads::reveal(None, &root)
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
            let mut found = Vec::new();
            for name in MANAGED {
                files(&root.join(name), &mut found, &mut Vec::new());
            }
            Ok(found.iter().map(|(_, size)| *size as f64).sum())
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
                let (mut found, mut folders) = (Vec::new(), Vec::new());
                files(&root.join(name), &mut found, &mut folders);
                for (file, size) in found {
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
            if lookups {
                for name in LOOKUPS {
                    let _ = std::fs::remove_file(root.join(name));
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
        assert_eq!(LocalFiles::format_bytes(1536.0), "1.5 KB");
        assert_eq!(LocalFiles::format_bytes(3.0 * 1048576.0), "3.0 MB");
        assert_eq!(LocalFiles::format_bytes(1.5 * 1073741824.0), "1.50 GB");
    }

    #[test]
    fn lists_the_files_under_a_folder_and_its_folders() {
        let dir = std::env::temp_dir().join(format!("lumtub-local-files-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/b/c"), b"12345").unwrap();
        std::fs::write(dir.join("d"), b"1").unwrap();
        let (mut found, mut folders) = (Vec::new(), Vec::new());
        files(&dir, &mut found, &mut folders);
        assert_eq!(found.iter().map(|(_, s)| s).sum::<u64>(), 6);
        assert_eq!(folders.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
