//! The artwork of the system's media controls, fetched by Lumtub so the
//! user's proxy, DNS and certificates hold, and handed to the system as a
//! file. One picture is kept.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use lumtub_net::http;

/// The largest picture taken.
const MOST: usize = 2 * 1024 * 1024;

/// The number of the picture asked for last.
static LATEST: AtomicU64 = AtomicU64::new(0);

/// The file name of the picture at [url].
fn name_of(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}.jpg", hasher.finish())
}

/// Writes [bytes] as [name] in [folder], in place of the pictures before,
/// while [ticket] is still the [latest] asked for; none for an older one.
fn keep(
    folder: &Path,
    name: &str,
    bytes: &[u8],
    ticket: u64,
    latest: &AtomicU64,
) -> Option<PathBuf> {
    if latest.load(Ordering::SeqCst) != ticket {
        return None;
    }
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join(name);
    std::fs::write(&path, bytes).ok()?;
    for other in std::fs::read_dir(folder).ok()?.flatten() {
        if other.path() != path {
            let _ = std::fs::remove_file(other.path());
        }
    }
    Some(path)
}

/// Fetches the picture at [url] and gives [done] its file; nothing when it
/// is no https address or cannot be had.
pub(crate) fn fetch(url: &str, done: impl FnOnce(PathBuf) + Send + 'static) {
    // Taken first: a later video's makes this one stale, whatever it is.
    let ticket = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    if !url.starts_with("https://") {
        return;
    }
    let url = url.to_owned();
    http::runtime().spawn(async move {
        let request = http::client().get(&url).timeout(Duration::from_secs(15));
        let Ok(response) = request.send().await else {
            return;
        };
        if !response.status().is_success() {
            return;
        }
        let Some(bytes) = http::read_capped_to(response, MOST).await else {
            return;
        };
        let _ = tokio::task::spawn_blocking(move || {
            // Not `nsh_core::data_dir`, which only the engine's thread has.
            let Some(folder) = crate::ytdlp::app_root().map(|d| d.join("cache/temp/media-art"))
            else {
                return;
            };
            // One write at a time, so an older one cannot remove a newer file.
            static WRITING: Mutex<()> = Mutex::new(());
            let _writing = WRITING.lock().expect("lock poisoned by a panic");
            if let Some(path) = keep(&folder, &name_of(&url), &bytes, ticket, &LATEST) {
                done(path);
            }
        })
        .await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_older_picture_leaves_the_newer_one() {
        let folder = std::env::temp_dir().join(format!("lumtub-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let latest = AtomicU64::new(2);
        let new = keep(&folder, "new.jpg", b"n", 2, &latest).unwrap();
        assert_eq!(keep(&folder, "old.jpg", b"o", 1, &latest), None);
        assert!(new.exists() && !folder.join("old.jpg").exists());
        latest.store(3, Ordering::SeqCst);
        let next = keep(&folder, "next.jpg", b"x", 3, &latest).unwrap();
        assert!(next.exists() && !new.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn each_picture_has_a_name_of_its_own() {
        assert_eq!(name_of("https://a"), name_of("https://a"));
        assert_ne!(name_of("https://a"), name_of("https://b"));
    }
}
