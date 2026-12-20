//! The pauses Lumtub takes after YouTube refused this network (a "not a
//! bot" check or a 429), kept across starts (lib/youtube_cooldowns.dart):
//! a restart used to begin asking at once and was refused again within
//! seconds, which keeps the address flagged longer.
//!
//! Each pause has a name and an end, saved as UTC in `youtube-cooldowns.json`
//! in the cache folder, the file the Flutter app uses, written whole and
//! atomically on each change. The ends are wall-clock times, so a pause
//! that ends more than [LONGEST] from now is dropped on reading. Writes
//! happen under the store's lock, one at a time, so an older one cannot
//! land last.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use lumtub_core::learning_backup::write_atomic;
use lumtub_core::learning_sync::iso_ms;
use serde_json::{Map, Value};

use crate::learning_store::iso_of;

/// No pause Lumtub takes lasts longer (the longest is 30 minutes), in ms.
const LONGEST: i64 = 60 * 60 * 1000;
/// The most names kept, against a file someone else filled.
const MOST: usize = 32;
/// The most bytes read; the file is a few hundred.
const MAX_FILE: u64 = 64 << 10;

struct Store {
    file: Option<PathBuf>,
    /// Name to the end of its pause, in ms since 1970.
    until: BTreeMap<String, i64>,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
    // Tests never touch the user's folder.
    let file = (!cfg!(test))
        .then(crate::ytdlp::app_root)
        .flatten()
        .map(|root| root.join("cache").join("youtube-cooldowns.json"));
    let now = now_ms();
    Mutex::new(file.map_or_else(Store::in_memory, |file| Store::open(&file, now)))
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
    store().until(name, now_ms())
}

/// Starts, moves or (with none) ends the pause [name].
pub(crate) fn set(name: &str, end: Option<i64>) {
    store().set(name, end);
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
    fn open(file: &Path, now: i64) -> Self {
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
                    until.insert(name, end);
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

    fn until(&mut self, name: &str, now: i64) -> Option<i64> {
        let end = *self.until.get(name)?;
        if end > now {
            return Some(end);
        }
        self.until.remove(name);
        None
    }

    fn set(&mut self, name: &str, end: Option<i64>) {
        let was = self.until.get(name).copied();
        match end {
            None if was.is_none() => return,
            None => {
                self.until.remove(name);
            }
            Some(end) if was == Some(end) => return,
            Some(end) => {
                self.until.insert(name.to_owned(), end);
            }
        }
        let Some(file) = &self.file else {
            return;
        };
        let saved: Map<String, Value> = self
            .until
            .iter()
            .map(|(name, end)| (name.clone(), Value::String(iso_of(*end))))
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
        let now = 1_800_000_000_000;
        let mut first = Store::open(&file, now);
        first.set("signedInFirst", Some(now + 30 * 60_000));
        first.set("far", Some(now + 3 * 60 * 60_000));
        first.set("past", Some(now - 1));
        assert_eq!(first.until("past", now), None);

        let mut second = Store::open(&file, now + 60_000);
        assert_eq!(
            second.until("signedInFirst", now + 60_000),
            Some(now + 30 * 60_000)
        );
        // Past the longest pause Lumtub takes: a moved clock, not a pause.
        assert_eq!(second.until("far", now), None);
        second.set("signedInFirst", None);
        assert_eq!(Store::open(&file, now).until("signedInFirst", now), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_a_start_without_pauses() {
        let dir = folder("cooldowns-broken");
        let file = dir.join("youtube-cooldowns.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert!(Store::open(&file, 0).until.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
