//! The artwork of the system's media controls, fetched by Lumtub so the
//! user's proxy, DNS and certificates hold, and handed to the system as a
//! file. One picture is kept.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::time::Duration;

use lumtub_net::http;

/// The largest picture taken.
const MOST: usize = 2 * 1024 * 1024;

/// The file name of the picture at [url].
fn name_of(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}.jpg", hasher.finish())
}

/// Fetches the picture at [url] and gives [done] its file; nothing when it
/// is no https address or cannot be had.
pub(crate) fn fetch(url: &str, done: impl FnOnce(PathBuf) + Send + 'static) {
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
            let _ = std::fs::remove_dir_all(&folder);
            let path = folder.join(name_of(&url));
            if std::fs::create_dir_all(&folder).is_ok() && std::fs::write(&path, bytes).is_ok() {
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
    fn each_picture_has_a_name_of_its_own() {
        assert_eq!(name_of("https://a"), name_of("https://a"));
        assert_ne!(name_of("https://a"), name_of("https://b"));
    }
}
