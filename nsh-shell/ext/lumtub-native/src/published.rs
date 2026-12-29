//! What Lumtub's repository publishes between releases, signed like a
//! package and checked before use: the stream settings, what YouTube is
//! asked as (lib/stream_config.dart, streams.yml), and the trust policy,
//! what connections trust (lib/trust_policy.dart, trust-policy.yml). Both
//! are kept in the data folder and read before the first connection.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_extractor::stream_config;
use lumtub_net::{http, signing, trust_policy};
use nsh_core::prelude::*;

use crate::youtube::on_core;

const RELEASES: &str = "https://github.com/0x696c757a696f/lumtub/releases/download";
/// How long one published file may take.
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// How often the trust policy is asked for.
const POLICY_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How soon after one look a failed video may ask for another.
const SOONEST: Duration = Duration::from_secs(60 * 60);

fn folder() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("data"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The kept trust policy and its signature in [folder].
fn policy_files(folder: &Path) -> (PathBuf, PathBuf) {
    let policy = folder.join(trust_policy::NAME);
    let signature = folder.join(format!("{}.sig", trust_policy::NAME));
    (policy, signature)
}

/// Uses what an earlier run kept, once, before the first connection.
pub(crate) fn load() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::proxy::carry_pictures();
        let Some(folder) = folder() else { return };
        stream_config::load(&folder);
        let (policy, signature) = policy_files(&folder);
        // The Flutter app kept its signature under a name ending `.sig3`.
        let kept =
            std::fs::read(&signature).or_else(|_| std::fs::read(signature.with_extension("sig3")));
        if let (Ok(policy), Ok(signature)) = (std::fs::read(policy), kept) {
            let taken = trust_policy::take(&policy, &signature, now());
            if let Some(error) = taken.error {
                crate::app_warn!("the kept trust policy was not taken: {error}");
            }
        }
    });
}

/// The published file [path] (`release/name`), at most [most] bytes; none
/// when there is none.
async fn get(path: &str, most: usize) -> Result<Option<Vec<u8>>, String> {
    let read = async {
        let response = http::client()
            .get(format!("{RELEASES}/{path}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        match response.status().as_u16() {
            200 => http::read_capped_to(response, most)
                .await
                .map(Some)
                .ok_or_else(|| format!("{path} was cut off or is too large")),
            404 => Ok(None),
            status => Err(format!("HTTP {status} for {path}")),
        }
    };
    tokio::time::timeout(TIME_LIMIT, read)
        .await
        .map_err(|_| "timed out".to_owned())?
}

/// Takes the published stream settings; whether they are newer than those
/// in use, which the next request then follows.
async fn stream_settings() -> Result<bool, String> {
    let folder = folder().ok_or("no data folder")?;
    let (json, signature) = tokio::try_join!(
        get("streams/streams.json", stream_config::MAX_FILE),
        get("streams/streams.json.sig", signing::SIGNATURE_LENGTH * 2),
    )?;
    let (Some(json), Some(signature)) = (json, signature) else {
        return Ok(false);
    };
    let taken = stream_config::take(&json, &signature, &folder)?;
    if taken.newer {
        crate::app_info!(
            "stream settings version {} in use from now on",
            taken.version
        );
    }
    Ok(taken.newer)
}

/// [stream_settings], a failure only logged.
async fn newer_stream_settings() -> bool {
    stream_settings().await.unwrap_or_else(|e| {
        crate::app_warn!("could not update the stream settings: {e}");
        false
    })
}

/// Takes the published trust policy, asked for at most once a day.
async fn policy() -> Result<(), String> {
    let folder = folder().ok_or("no data folder")?;
    let checked = folder.join("trust-policy-checked");
    let fresh = std::fs::metadata(&checked)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < POLICY_EVERY);
    if fresh {
        return Ok(());
    }
    let path = format!("trust-policy/{}", trust_policy::NAME);
    let signature_path = format!("{path}.sig");
    let (json, signature) = tokio::try_join!(
        get(&path, trust_policy::MAX_BYTES),
        get(&signature_path, signing::SIGNATURE_LENGTH * 2),
    )?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    if let (Some(json), Some(signature)) = (json, signature) {
        let taken = trust_policy::take(&json, &signature, now());
        if let Some(error) = taken.error {
            return Err(error);
        }
        if taken.newer {
            let (policy_file, signature_file) = policy_files(&folder);
            keep(&policy_file, &json)?;
            keep(&signature_file, &signature)?;
            crate::app_info!("trust policy version {} taken", taken.version);
        }
    }
    std::fs::write(checked, b"").map_err(|e| e.to_string())
}

/// Writes [bytes] beside [file], then moves them over it.
fn keep(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let next = file.with_extension("new");
    std::fs::write(&next, bytes)
        .and_then(|()| std::fs::rename(&next, file))
        .map_err(|e| e.to_string())
}

/// Whether a look at [now] is due after the one at [last], which it then
/// becomes.
fn due(last: &mut Option<Instant>, now: Instant) -> bool {
    let due = last.is_none_or(|last| now.duration_since(last) >= SOONEST);
    if due {
        *last = Some(now);
    }
    due
}

/// Looks for a newer yt-dlp and newer stream settings after a video failed
/// in a way they may fix (`_retryWithNewerYtDlp`): YouTube's changes reach
/// both within hours. At most once in [SOONEST]; whether either came.
pub(crate) async fn newer() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if !due(
        &mut LAST.lock().expect("lock poisoned by a panic"),
        Instant::now(),
    ) {
        return false;
    }
    crate::app_info!("looking for a newer yt-dlp and newer stream settings");
    let (ytdlp, settings) = tokio::join!(crate::components::newer_ytdlp(), newer_stream_settings());
    ytdlp || settings
}

/// What the repository publishes between releases.
#[module]
pub struct Published;

#[module]
impl Published {
    /// With [updates] (the updates are checked by themselves), looks for
    /// newer stream settings and a newer trust policy.
    pub async fn check(updates: bool) -> Result<(), String> {
        on_core(async move {
            if updates {
                newer_stream_settings().await;
                if let Err(e) = policy().await {
                    crate::app_warn!("could not update the trust policy: {e}");
                }
            }
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_video_looks_again_only_after_an_hour() {
        let (mut last, start) = (None, Instant::now());
        assert!(due(&mut last, start));
        assert!(!due(&mut last, start + SOONEST / 2));
        assert!(due(&mut last, start + SOONEST));
    }

    #[test]
    fn a_file_is_replaced_whole() {
        let folder = std::env::temp_dir().join(format!("lumtub-published-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (policy, signature) = policy_files(&folder);
        keep(&policy, b"old").unwrap();
        keep(&policy, b"new").unwrap();
        keep(&signature, b"signed").unwrap();
        assert_eq!(std::fs::read(&policy).unwrap(), b"new");
        assert_eq!(std::fs::read(&signature).unwrap(), b"signed");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
