//! Live recordings in the downloads list (lib/downloads/download_manager.dart
//! `_record`, lib/downloads/core_recorder.dart): the core records the
//! live's picture and sound from YouTube's numbered fragments
//! (`lumtub_downloads::record`) until the live ends or the user stops it, new
//! addresses are found when the old ones expire, and the two files are
//! joined into one. A recording left when the app closed is joined at the
//! next start.

use std::ffi::{CStr, c_char};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lumtub_downloads::record::{self, files_of};
use lumtub_ffi::lumtub_string_free;
use lumtub_player::stream_pick::live_split;
use serde_json::{Value, json};

use crate::wander::core;
use crate::youtube::{message, on_core};
use crate::{proxy, stream, ytdlp};

/// How often a recording's state is read.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The longest title in a recording's file name, in characters.
const TITLE_CHARS: usize = 80;

/// The file name a recording of [title] (video [id]) started at local
/// time [local_ms] goes to, without its ending: `title [id] 2026-12-15
/// 21-30` (`_record`'s stem).
pub(crate) fn stem_name(title: &str, id: &str, local_ms: f64) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = clean.chars().take(TITLE_CHARS).collect();
    let minutes = if local_ms.is_finite() {
        (local_ms / 60_000.0).floor() as i64
    } else {
        0
    };
    let (days, minute) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
    let (y, m, d) = crate::downloads::civil(days);
    format!(
        "{} [{id}] {y:04}-{m:02}-{d:02} {:02}-{:02}",
        short.trim(),
        minute / 60,
        minute % 60
    )
}

/// What a running recording reports.
struct Recording(u64);

impl Recording {
    /// `{bytes, running, renew, error?}`.
    fn state(&self) -> Value {
        read(record::lumtub_record_state(self.0))
    }

    /// Gives it new addresses.
    fn renew(&self, video: &str, audio: &str) {
        let ask = json!({"id": self.0, "video": video, "audio": audio}).to_string();
        // SAFETY: `ask` is UTF-8 and outlives the call, which reads exactly
        // `ask.len()` bytes from its start.
        unsafe { record::lumtub_record_renew(ask.as_ptr(), ask.len()) };
    }

    /// Stops it and waits for its files; the error a stream stopped on.
    fn stop(self) -> Option<String> {
        let answer = read(record::lumtub_record_stop(self.0));
        answer
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }
}

/// The core's JSON answer, freed.
fn read(answer: *mut c_char) -> Value {
    if answer.is_null() {
        return Value::Null;
    }
    // SAFETY: A non-null answer is a NUL-terminated string the core made
    // with `CString::into_raw`; it stays valid until freed below.
    let value = serde_json::from_slice(unsafe { CStr::from_ptr(answer) }.to_bytes());
    // SAFETY: `answer` came from the core and is freed once, here.
    unsafe { lumtub_string_free(answer) };
    value.unwrap_or(Value::Null)
}

/// A live's picture address, its sound's and their User-Agent.
type Addresses = (String, String, Option<String>);

/// The live's picture and sound addresses and the User-Agent they were
/// issued for, the tallest picture the settings allow (`LiveSplit.pick`
/// with `above: 0`).
async fn addresses(id: &str) -> Result<Addresses, String> {
    let settings = stream::settings(0, 0, 0);
    let asked = id.to_owned();
    let info = on_core(async move {
        let route = proxy::route().await;
        ytdlp::live_info(&asked, &settings, route.ytdlp.as_deref()).await
    })
    .await?;
    let settings = stream::settings(0, 0, 0);
    let none = || message("No downloadable formats found", &[]);
    let (video, audio) = live_split(&info, &settings, 0).ok_or_else(none)?;
    let formats = info
        .get("formats")
        .and_then(Value::as_array)
        .ok_or_else(none)?;
    let url = |at: usize| {
        formats
            .get(at)
            .and_then(|f| f.get("url"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let agent = formats
        .get(video)
        .and_then(|f| f.pointer("/http_headers/User-Agent"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok((
        url(video).ok_or_else(none)?,
        url(audio).ok_or_else(none)?,
        agent,
    ))
}

/// Records live [id] into [stem] until it ends or [stop], telling
/// [progress] the bytes written and the speed, then joins the two files
/// unless [kept] says the recording was cancelled; the joined file. Files a
/// recording left before are joined at once.
pub(crate) async fn run(
    id: &str,
    stem: &str,
    title: &str,
    stop: &AtomicBool,
    progress: impl Fn(f64, Option<f64>),
    kept: impl Fn() -> bool,
) -> Result<String, String> {
    let files = files_of(stem);
    let mut ended = None;
    if !std::path::Path::new(&files[0]).exists() {
        if let Some(folder) = std::path::Path::new(stem).parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("Could not save: {e}"))?;
        }
        let (video, audio, agent) = addresses(id).await?;
        let route = proxy::route().await;
        let target = |url: &str| json!({"url": url, "size": 0, "user_agent": agent, "proxy": route.mpv, "live": "record"});
        let answer = core(
            record::lumtub_record_start,
            &json!({"video": target(&video), "audio": target(&audio), "stem": stem}),
        );
        let recording = match answer.get("id").and_then(Value::as_u64) {
            Some(n) => Recording(n),
            None => {
                let why = answer
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("the recording could not start");
                return Err(why.to_owned());
            }
        };
        crate::app_info!("recording {id}");
        let mut last = (0.0, Instant::now());
        let mut renewing: Option<tokio::task::JoinHandle<Result<Addresses, String>>> = None;
        while !stop.load(Ordering::SeqCst) {
            tokio::time::sleep(LOOK_EVERY).await;
            let state = recording.state();
            let bytes = state.get("bytes").and_then(Value::as_f64).unwrap_or(0.0);
            let seconds = last.1.elapsed().as_secs_f64();
            progress(bytes, (seconds > 0.0).then_some((bytes - last.0) / seconds));
            last = (bytes, Instant::now());
            for line in state
                .get("log")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                crate::app_info!("recording {id}: {}", line.as_str().unwrap_or_default());
            }
            if state.get("running").and_then(Value::as_bool) != Some(true) {
                ended = state
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                break;
            }
            if let Some(task) = renewing.take_if(|t| t.is_finished()) {
                match task.await {
                    Ok(Ok((video, audio, _))) => recording.renew(&video, &audio),
                    Ok(Err(e)) => crate::app_warn!("recording {id}: no new address: {e}"),
                    Err(_) => {}
                }
            }
            if renewing.is_none() && state.get("renew").and_then(Value::as_bool) == Some(true) {
                let asked = id.to_owned();
                renewing = Some(tokio::spawn(async move { addresses(&asked).await }));
            }
        }
        if let Some(task) = renewing {
            task.abort();
        }
        ended = tokio::task::spawn_blocking(move || recording.stop())
            .await
            .ok()
            .flatten()
            .or(ended);
    }
    if !kept() {
        return Err(String::new());
    }
    let recorded = files
        .iter()
        .all(|f| std::fs::metadata(f).is_ok_and(|m| m.len() > 0));
    if !recorded {
        return Err(ended.unwrap_or_else(|| message("The downloaded file was not found", &[])));
    }
    if let Some(why) = ended {
        crate::app_warn!("recording {id} stopped: {why}");
    }
    // A live that ended by itself reads "saving" while it is joined.
    stop.store(true, Ordering::SeqCst);
    let cover = crate::download_choice::cover_bytes(id).await.ok();
    let [video, audio] = files;
    let stem = stem.to_owned();
    let title = title.to_owned();
    let joined = tokio::task::spawn_blocking(move || {
        let picture = format!("{stem}.cover.jpg");
        let extra = lumtub_downloads::join::Extra {
            title: Some(title),
            cover: cover
                .filter(|bytes| std::fs::write(&picture, bytes).is_ok())
                .map(|_| picture.clone()),
            ..Default::default()
        };
        let joined = lumtub_downloads::join::join(&video, &audio, &stem, "", &extra);
        let _ = std::fs::remove_file(&picture);
        if joined.is_ok() {
            let _ = std::fs::remove_file(&video);
            let _ = std::fs::remove_file(&audio);
        }
        joined
    })
    .await
    .map_err(|_| "The files could not be joined.".to_owned())?
    .map_err(|e| format!("The files could not be joined: {e}"))?;
    Ok(joined.path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_named_by_its_title_and_start() {
        // 2026-12-15 21:30 local time.
        let at = 1_797_370_200_000.0;
        assert_eq!(
            stem_name("Live: a/b  now", "abcdefghijk", at),
            "Live_ a_b now [abcdefghijk] 2026-12-15 21-30"
        );
    }
}
