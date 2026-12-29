//! The pauses Lumtub takes after YouTube refused this network (a "not a
//! bot" check or a 429), kept across starts (lib/youtube_cooldowns.dart):
//! a restart used to begin asking at once and was refused again within
//! seconds, which keeps the address flagged longer.
//!
//! Each pause has a name and an end, saved as UTC in `youtube-cooldowns.json`
//! in the cache folder, the file the Flutter app uses, written whole and
//! atomically on a change. The file holds wall-clock times, so a pause that
//! ends more than [LONGEST] from now is dropped on reading; in memory a
//! pause is a deadline on the monotonic clock, so a moved wall clock cannot
//! stretch or cut it. A move of less than [MIN_STEP] is not written again.
//! Writes happen under the store's lock, one at a time, so an older one
//! cannot land last.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_settings::learning_backup::write_atomic;
use lumtub_settings::learning_sync::iso_ms;
use serde_json::{Map, Value};

use crate::learning_store::iso_of;

/// No pause Lumtub takes lasts longer (the longest is 30 minutes), in ms.
const LONGEST: i64 = 60 * 60 * 1000;
/// A pause moved by less than this, in ms, is not written again.
const MIN_STEP: i64 = 60_000;
/// The most names kept, against a file someone else filled.
const MOST: usize = 32;
/// The most bytes read; the file is a few hundred.
const MAX_FILE: u64 = 64 << 10;

struct Store {
    file: Option<PathBuf>,
    /// Name to the end of its pause.
    until: BTreeMap<String, Instant>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
    // Tests never touch the user's folder.
    let file = (!cfg!(test))
        .then(crate::ytdlp::app_root)
        .flatten()
        .map(|root| root.join("cache").join("youtube-cooldowns.json"));
    Mutex::new(file.map_or_else(Store::in_memory, |file| {
        Store::open(&file, now_ms(), Instant::now())
    }))
});

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().expect("lock poisoned by a panic")
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// When the pause [name] ends, in ms since 1970, if it runs now.
pub(crate) fn until(name: &str) -> Option<i64> {
    store().until(name, now_ms(), Instant::now())
}

/// Starts, moves or (with none) ends the pause [name].
pub(crate) fn set(name: &str, end: Option<i64>) {
    store().set(name, end, now_ms(), Instant::now());
}

impl Store {
    fn in_memory() -> Self {
        Store {
            file: None,
            until: BTreeMap::new(),
        }
    }

    /// Reads the pauses saved in [file]; a missing or broken file is a
    /// start without pauses.
    fn open(file: &Path, now: i64, at: Instant) -> Self {
        let mut until = BTreeMap::new();
        let read = std::fs::metadata(file)
            .ok()
            .filter(|m| m.len() <= MAX_FILE)
            .and_then(|_| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        if let Some(Value::Object(saved)) = read {
            for (name, value) in saved {
                if until.len() >= MOST {
                    break;
                }
                let end = value.as_str().and_then(iso_ms);
                if let Some(end) = end.filter(|end| *end > now && end - now <= LONGEST) {
                    until.insert(name, at + Duration::from_millis((end - now) as u64));
                }
            }
        }
        if !until.is_empty() {
            let names: Vec<&str> = until.keys().map(String::as_str).collect();
            crate::app_info!(
                "Pauses after YouTube refusals still running: {}",
                names.join(", ")
            );
        }
        Store {
            file: Some(file.to_owned()),
            until,
        }
    }

    /// The end of the pause [name] in ms since 1970 as of [now] (ms) and
    /// [at], never more than [LONGEST] on.
    fn until(&mut self, name: &str, now: i64, at: Instant) -> Option<i64> {
        let deadline = *self.until.get(name)?;
        if deadline > at {
            return Some(now + Self::left(deadline, at));
        }
        self.until.remove(name);
        None
    }

    /// Ms from [at] to [deadline], at most [LONGEST].
    fn left(deadline: Instant, at: Instant) -> i64 {
        deadline
            .saturating_duration_since(at)
            .as_millis()
            .min(LONGEST as u128) as i64
    }

    fn set(&mut self, name: &str, end: Option<i64>, now: i64, at: Instant) {
        let was = self.until(name, now, at);
        match end.map(|end| end - now).filter(|left| *left > 0) {
            None if was.is_none() => return,
            None => {
                self.until.remove(name);
            }
            Some(left) if was.is_some_and(|was| (was - now - left).abs() < MIN_STEP) => return,
            Some(left) => {
                let left = left.min(LONGEST) as u64;
                self.until
                    .insert(name.to_owned(), at + Duration::from_millis(left));
            }
        }
        let Some(file) = &self.file else {
            return;
        };
        let saved: Map<String, Value> = self
            .until
            .iter()
            .map(|(name, deadline)| {
                let end = now + Self::left(*deadline, at);
                (name.clone(), Value::String(iso_of(end)))
            })
            .collect();
        if let Err(e) = write_atomic(file, Value::Object(saved).to_string().as_bytes(), None) {
            crate::app_warn!("Could not save the pauses after YouTube refusals: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumtub-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_pause_survives_a_restart_and_a_late_one_is_dropped() {
        let dir = folder("cooldowns");
        let file = dir.join("youtube-cooldowns.json");
        let (now, at) = (1_800_000_000_000, Instant::now());
        let mut first = Store::open(&file, now, at);
        first.set("signedInFirst", Some(now + 30 * 60_000), now, at);
        first.set("past", Some(now - 1), now, at);
        assert_eq!(first.until("past", now, at), None);

        let later = at + Duration::from_secs(60);
        let mut second = Store::open(&file, now + 60_000, later);
        assert_eq!(
            second.until("signedInFirst", now + 60_000, later),
            Some(now + 30 * 60_000)
        );
        second.set("signedInFirst", None, now, at);
        assert_eq!(
            Store::open(&file, now, at).until("signedInFirst", now, at),
            None
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_pause_is_capped_and_a_small_move_is_not_written() {
        let dir = folder("cooldowns-caps");
        let file = dir.join("youtube-cooldowns.json");
        let (now, at) = (1_800_000_000_000, Instant::now());
        let mut store = Store::open(&file, now, at);
        // A clock set far ahead cannot make a pause longer than the longest.
        store.set("a", Some(now + 10 * LONGEST), now, at);
        assert_eq!(store.until("a", now, at), Some(now + LONGEST));
        // A moved wall clock does not change the deadline.
        assert_eq!(
            store.until("a", now + 5 * LONGEST, at),
            Some(now + 5 * LONGEST + LONGEST)
        );
        // A file with an end past the longest pause Lumtub takes holds a
        // moved clock, not a pause.
        let far = serde_json::json!({"far": iso_of(now + 3 * LONGEST)});
        std::fs::write(&file, far.to_string()).unwrap();
        assert!(Store::open(&file, now, at).until.is_empty());
        // Names are not unbounded on reading.
        let many: Map<String, Value> = (0..2 * MOST)
            .map(|i| (format!("n{i}"), Value::String(iso_of(now + 60_000))))
            .collect();
        std::fs::write(&file, Value::Object(many).to_string()).unwrap();
        assert_eq!(Store::open(&file, now, at).until.len(), MOST);

        let mut moved = Store::open(&dir.join("moved.json"), now, at);
        moved.set("b", Some(now + 600_000), now, at);
        let written = std::fs::metadata(dir.join("moved.json"))
            .unwrap()
            .modified()
            .unwrap();
        moved.set("b", Some(now + 600_000 + MIN_STEP - 1), now, at);
        assert_eq!(
            std::fs::metadata(dir.join("moved.json"))
                .unwrap()
                .modified()
                .unwrap(),
            written
        );
        assert_eq!(moved.until("b", now, at), Some(now + 600_000));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_pause_that_cannot_be_saved_still_holds_in_memory() {
        let dir = folder("cooldowns-unwritable");
        let (now, at) = (1_800_000_000_000, Instant::now());
        // The file's folder is a file, so the write fails.
        std::fs::write(dir.join("blocker"), "x").unwrap();
        let mut store = Store::open(&dir.join("blocker").join("c.json"), now, at);
        store.set("a", Some(now + 60_000), now, at);
        assert_eq!(store.until("a", now, at), Some(now + 60_000));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_a_start_without_pauses() {
        let dir = folder("cooldowns-broken");
        let file = dir.join("youtube-cooldowns.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert!(Store::open(&file, 0, Instant::now()).until.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
