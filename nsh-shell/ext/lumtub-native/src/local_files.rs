//! Lumtub's own folders (lib/cache_manager.dart): the data folder, and the
//! cache folders it made, which Clear cache empties. A chosen parent folder
//! is never deleted or scanned as if it belonged to Lumtub.

use std::path::PathBuf;
use std::sync::{LazyLock, RwLock};
use std::time::{Duration, SystemTime};

use lumtub_platform::atomic::write_atomic;
use lumtub_platform::cache_folders::{self, CHOSEN_NAME, MANAGED};
use nsh_core::file_dialog::FileDialog;
use nsh_core::prelude::*;

use crate::youtube::{message, on_core};

/// Where an export is written before the user says where it goes: one file
/// at a time, in the folder the share sheet may read.
pub(crate) fn export_staging(name: &str) -> Result<PathBuf, String> {
    let folder = nsh_core::data_dir()
        .or_else(crate::ytdlp::app_root)
        .ok_or("No data folder.")?
        .join("exports");
    if let Ok(old) = std::fs::read_dir(&folder) {
        for entry in old.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder.join(name))
}

/// Copies [from] to [to] through a temporary file beside it.
fn copy_whole(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let mut temp = to.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    // The download folder may not be there before the first download.
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::copy(from, &temp)
        .and_then(|_| std::fs::rename(&temp, to))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })
}

/// The folders yt-dlp downloads and recordings use while they run.
const FOR_DOWNLOADS: [&str; 2] = ["temp", "yt-dlp"];
/// What Lumtub learned about videos and channels, kept beside the cache
/// folders: languages heard, facts, pictures, AI labels.
const LOOKUPS: [&str; 10] = [
    "heard_languages_2.json",
    "heard_languages_text.json",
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

/// How long a picture nobody looked at stays.
const PICTURE_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Where NSH keeps the pictures it downloads (at most 256 MiB, the least
/// recently shown out first). Only on the engine's thread.
fn pictures() -> Option<PathBuf> {
    Some(nsh_core::cache_dir()?.join("images"))
}

/// Removes the pictures of [folder] not shown for [PICTURE_AGE] at [now]; a
/// picture's time is renewed when it is shown.
fn drop_old(folder: &std::path::Path, now: SystemTime) {
    let (files, _) = cache_folders::list(folder);
    for (file, _) in files {
        let old = std::fs::metadata(&file)
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > PICTURE_AGE));
        if old {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// Removes the shaders the Flutter app on Windows kept in [folder], now
/// libmpv's: files named by 64 hexadecimal digits and `.bin`.
fn drop_flutter_shaders(folder: &std::path::Path) {
    let (files, _) = cache_folders::list(folder);
    for (file, _) in files {
        let name = file.file_name().and_then(|n| n.to_str());
        let digits = name.and_then(|n| n.strip_suffix(".bin"));
        if digits.is_some_and(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())) {
            let _ = std::fs::remove_file(file);
        }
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

    /// Once a start: old pictures go, and so does the picture folder the
    /// Flutter app filled, which nothing reads any more, and its shaders.
    pub fn tidy_pictures() {
        let pictures = pictures();
        lumtub_net::http::runtime().spawn_blocking(move || {
            if let Some(folder) = pictures {
                drop_old(&folder, SystemTime::now());
            }
            if let Some(root) = cache_root() {
                let _ = std::fs::remove_dir_all(root.join("thumbnails"));
            }
            if let Some(own) = own_cache() {
                drop_flutter_shaders(&own.join("shaders"));
            }
        });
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
        let Some(folder) = FileDialog::new().open_folder().await? else {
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

    /// Puts the export written at [from] where the user chose, [to], or
    /// in the download folder when that is empty; the file's path. It goes
    /// through a temporary file, so a failed write never leaves half of it.
    pub async fn save_export(from: String, to: String) -> Result<String, String> {
        on_core(async move {
            tokio::task::spawn_blocking(move || {
                let to = match to.is_empty() {
                    false => PathBuf::from(to),
                    true => PathBuf::from(crate::downloads::directory())
                        .join(PathBuf::from(&from).file_name().ok_or("No file.")?),
                };
                copy_whole(&PathBuf::from(from), &to).map_err(|e| e.to_string())?;
                Ok(to.display().to_string())
            })
            .await
            .map_err(|e| e.to_string())?
        })
        .await
    }

    /// Saves the export at [from] where the user chooses in Android's
    /// document picker; false when it was closed without a place. Other
    /// systems have a save dialog or a share sheet instead.
    pub async fn save_document(from: String) -> Result<bool, String> {
        #[cfg(target_os = "android")]
        {
            let name = PathBuf::from(&from)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or("No file.")?;
            let mime = mime_of(&name);
            on_core(crate::android_phone::save_document(from, name, mime)).await
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = from;
            Err("No document picker.".to_owned())
        }
    }

    /// The bytes in Lumtub's cache folders.
    pub async fn cache_size() -> Result<f64, String> {
        let pictures = pictures();
        on_core(async move {
            let Some(root) = cache_root() else {
                return Ok(0.0);
            };
            let sizes = MANAGED.map(|name| {
                let (files, _) = cache_folders::list(&root.join(name));
                files.iter().map(|(_, size)| *size as f64).sum::<f64>()
            });
            let pictures = pictures.map_or(0.0, |folder| {
                let (files, _) = cache_folders::list(&folder);
                files.iter().map(|(_, size)| *size as f64).sum()
            });
            Ok(sizes.iter().sum::<f64>() + pictures)
        })
        .await
    }

    /// Empties Lumtub's cache folders, keeping the folders; with
    /// [lookups], also what it learned about videos and channels. A file in
    /// use is skipped; yt-dlp's folders are left alone while downloads run.
    pub async fn clear_cache(lookups: bool) -> Result<CacheCleared, String> {
        let pictures = pictures();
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
            if let Some(folder) = pictures {
                let (files, _) = cache_folders::list(&folder);
                for (file, size) in files {
                    if std::fs::remove_file(file).is_ok() {
                        freed += size;
                    } else {
                        skipped += 1;
                    }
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

/// The type of an export named [name], for Android's document picker, which
/// adds an extension of its own to a name that does not fit its type.
#[cfg(any(target_os = "android", test))]
fn mime_of(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, extension)| extension) {
        Some("zip") => "application/zip",
        Some("json") => "application/json",
        Some("csv") => "text/csv",
        Some("txt") => "text/plain",
        Some("wav") => "audio/wav",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_flutter_apps_shaders_are_removed() {
        let dir = std::env::temp_dir().join(format!("lumtub-shaders-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let names = [
            format!("{}.bin", "a1".repeat(32)),
            "a1".repeat(32),
            "my.bin".to_owned(),
        ];
        for name in &names {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        drop_flutter_shaders(&dir);
        assert_eq!(names.map(|n| dir.join(n).exists()), [false, true, true]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_export_is_offered_under_its_type() {
        assert_eq!(
            super::mime_of("Lumtub_backup_20270102.zip"),
            "application/zip"
        );
        assert_eq!(
            super::mime_of("lumtub-vocabulary.apkg"),
            "application/octet-stream"
        );
        assert_eq!(super::mime_of("notes"), "application/octet-stream");
    }

    #[test]
    fn sizes_read_as_the_flutter_app_writes_them() {
        assert_eq!(LocalFiles::format_bytes([].iter().sum()), "0.0 KB");
        assert_eq!(LocalFiles::format_bytes(1536.0), "1.5 KB");
        assert_eq!(LocalFiles::format_bytes(3.0 * 1048576.0), "3.0 MB");
        assert_eq!(LocalFiles::format_bytes(1.5 * 1073741824.0), "1.50 GB");
    }

    #[test]
    fn an_export_is_copied_whole_where_it_was_asked_for() {
        let folder = std::env::temp_dir().join(format!("lumtub-export-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("from.csv"), folder.join("to.csv"));
        std::fs::write(&from, "a,b").unwrap();
        super::copy_whole(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "a,b");
        assert!(!folder.join("to.csv.tmp").exists());
        let _ = std::fs::remove_dir_all(folder);
    }
}
