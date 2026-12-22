//! Sync across devices (lib/learning/learning_sync.dart,
//! lib/ui/pages/learning_sync_settings.dart): the vocabulary book, the known
//! words, what the learner model has seen and the learning log, merged with
//! the other devices' copies in a folder of the learner's own storage,
//! encrypted with a sync password Lumtub never sees, with the pictures,
//! sounds and explanations beside them. The merging is the core's
//! (`sync_folder`, `learning_sync`); this keeps the settings and secrets of
//! the connection (`config/learning-sync.json`, `data/learning-sync.bin`:
//! the files the Flutter app writes), runs a sync soon after start, after a
//! change and every ten minutes, and takes the merged copies in. Storage
//! that asks for a sign-in (Google Drive, OneDrive, Dropbox) is the
//! Flutter app's to set up; WebDAV is set up here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lumtub_net::http;
use lumtub_settings::learning_sync;
use lumtub_settings::sync_folder::{self, Failure, Run};
use lumtub_settings::sync_remote::Remote;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::learning::state;
use crate::learning_store::{Book, Known, Learner, now_ms, read_object, write_atomic};
use crate::translate_store::{read_sealed, write_sealed};
use crate::youtube::message;

/// The stores synced, with the file each is kept in under `data`.
const STORES: [(&str, &str); 4] = [
    ("vocabulary", "vocabulary.json"),
    ("known", "known.json"),
    ("log", "learning-log.json"),
    ("learner", "learner.json"),
];

/// How soon after start the first sync runs.
const FIRST: Duration = Duration::from_secs(15);
/// How often a change is looked for, and a sync made for it.
const WATCH: Duration = Duration::from_secs(30);
/// How often a sync is made whatever changed.
const EVERY: Duration = Duration::from_secs(600);
/// How long to wait after the folder was busy, or held more media back.
const RETRY: Duration = Duration::from_secs(120);
const MORE: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Link {
    loaded: bool,
    storage: String,
    service: String,
    url: String,
    user: String,
    last: i64,
    tidied: i64,
    problem: String,
    running: bool,
}

static LINK: Mutex<Link> = Mutex::new(Link {
    loaded: false,
    storage: String::new(),
    service: String::new(),
    url: String::new(),
    user: String::new(),
    last: 0,
    tidied: 0,
    problem: String::new(),
    running: false,
});
static SCHEDULED: AtomicBool = AtomicBool::new(false);
/// When a sync that was held back (the folder busy, more media waiting) runs again.
static RETRY_AT: AtomicI64 = AtomicI64::new(0);

/// Runs what `make` makes to its end on a thread of its own: the core's
/// sync waits on the network with futures that stay on their thread.
async fn apart<F, T>(make: impl FnOnce() -> F + Send + 'static) -> T
where
    F: std::future::Future<Output = T>,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(move || http::runtime().block_on(make()))
        .await
        .expect("the sync thread ended")
}

fn link() -> MutexGuard<'static, Link> {
    let mut link = LINK.lock().unwrap_or_else(PoisonError::into_inner);
    if !link.loaded {
        link.loaded = true;
        let json = read_object(&config_file());
        let text = |name: &str| {
            json.get(name)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        link.storage = text("storage");
        link.service = text("service");
        link.url = text("url");
        link.user = text("user");
        link.last = json.get("last").and_then(Value::as_i64).unwrap_or(0);
        link.tidied = json.get("tidied").and_then(Value::as_i64).unwrap_or(0);
    }
    link
}

fn root() -> PathBuf {
    crate::ytdlp::app_root().unwrap_or_default()
}

fn config_file() -> PathBuf {
    root().join("config").join("learning-sync.json")
}

fn secrets_file() -> PathBuf {
    root().join("data").join("learning-sync.bin")
}

fn index_file() -> PathBuf {
    root().join("config").join("learning-sync-index.json")
}

fn data_file(name: &str) -> PathBuf {
    root().join("data").join(name)
}

fn save_config(link: &Link) {
    let mut json = Map::new();
    for (name, value) in [
        ("storage", &link.storage),
        ("service", &link.service),
        ("url", &link.url),
        ("user", &link.user),
    ] {
        if !value.is_empty() {
            json.insert(name.into(), json!(value));
        }
    }
    for (name, value) in [("last", link.last), ("tidied", link.tidied)] {
        if value > 0 {
            json.insert(name.into(), json!(value));
        }
    }
    if let Err(e) = write_atomic(&config_file(), &Value::Object(json).to_string()) {
        crate::app_warn!("Could not save the learning sync settings: {e}");
    }
}

/// What a code of the core's means to the learner.
fn explain(code: &str) -> String {
    match code {
        "auth" => message(
            "Sign in to the storage again: it no longer accepts the saved sign-in",
            &[],
        ),
        "wrong-password" => message(
            "The sync password does not match the one used on your other devices",
            &[],
        ),
        "short-password" => message("Use a sync password of at least 8 characters", &[]),
        "bad-url" => message(
            "Check the WebDAV address: it starts with https://, or http:// on your home network",
            &[],
        ),
        "full" => message("The storage is full", &[]),
        "busy" => message("The storage is busy; Lumtub tries again in a moment", &[]),
        "not-lumtub" => message("That folder holds data that is not from Lumtub", &[]),
        "no-key" => message("Set up sync again: the key on this device is missing", &[]),
        _ => message("Couldn't reach the storage; Lumtub tries again later", &[]),
    }
}

fn remote_of(link: &Link, secret: &Map<String, Value>) -> Option<Value> {
    if link.storage == "webdav" {
        return Some(json!({"kind": "webdav", "url": link.url, "user": link.user,
            "password": secret.get("password").and_then(Value::as_str).unwrap_or("")}));
    }
    // A sign-in's token is kept while it lasts; renewing it is the Flutter app's.
    let expires = secret.get("expires").and_then(Value::as_i64).unwrap_or(0);
    (now_ms() < expires - 60_000).then(|| json!({"kind": link.storage, "token": secret.get("access").and_then(Value::as_str).unwrap_or("")}))
}

pub(crate) fn folders() -> HashMap<String, PathBuf> {
    HashMap::from([
        (
            "vocabulary-frames".to_owned(),
            data_file("vocabulary-frames"),
        ),
        (
            "vocabulary-sounds".to_owned(),
            data_file("vocabulary-sounds"),
        ),
        (
            "explanations".to_owned(),
            root().join("cache").join("explanations"),
        ),
    ])
}

/// The stores as their files hold them now.
pub(crate) fn snapshots() -> Map<String, Value> {
    STORES
        .iter()
        .filter_map(|(kind, file)| {
            let doc =
                serde_json::from_slice::<Value>(&std::fs::read(data_file(file)).ok()?).ok()?;
            Some(((*kind).to_owned(), doc))
        })
        .collect()
}

/// Takes the merged stores in: each that changed is written and read
/// again; one that changed here while the sync ran is merged once more.
pub(crate) fn absorb(merged: &Map<String, Value>, taken: &Map<String, Value>) {
    let mut changed = false;
    for (kind, file) in STORES {
        let Some(entry) = merged.get(kind) else {
            continue;
        };
        let moved = entry["changed"].as_array().is_some_and(|c| !c.is_empty());
        let now = snapshots().remove(kind);
        if !moved && now.as_ref() == taken.get(kind) {
            continue;
        }
        let mut doc = entry["doc"].clone();
        if let Some(now) = now.filter(|n| Some(n) != taken.get(kind))
            && let Some(again) = learning_sync::merge(kind, &now, &doc)
        {
            doc = again.doc;
        }
        let path = data_file(file);
        if write_atomic(&path, &doc.to_string()).is_err() {
            continue;
        }
        let mut s = state();
        match kind {
            "vocabulary" => s.book = Book::open(path),
            "known" => s.known = Known::open(path),
            "learner" => s.learner = Learner::open(path),
            _ => {}
        }
        changed = true;
    }
    if changed {
        state().changed();
    }
}

async fn run_sync() {
    {
        let mut link = link();
        if link.storage.is_empty() || link.running {
            return;
        }
        link.running = true;
    }
    let (retry, problem) = apart(sync_once).await;
    let mut link = link();
    link.running = false;
    link.problem = problem;
    if link.problem.is_empty() {
        link.last = now_ms();
    }
    save_config(&link);
    if let Some(wait) = retry {
        RETRY_AT.store(now_ms() + wait.as_millis() as i64, Ordering::SeqCst);
    }
}

/// One sync: when to try again, if soon, and what went wrong, if anything.
async fn sync_once() -> (Option<Duration>, String) {
    let secret = read_sealed(&secrets_file());
    let Some(master) = secret
        .as_ref()
        .and_then(|s| s.get("master"))
        .and_then(Value::as_str)
    else {
        return (None, explain("no-key"));
    };
    let secret = secret.as_ref().cloned().unwrap_or_default();
    let remote = remote_of(&link(), &secret);
    let Some(remote) = remote.and_then(|r| Remote::from_json(&r).ok()) else {
        return (None, explain("auth"));
    };
    let taken = snapshots();
    let tidy = now_ms() - link().tidied > 86_400_000;
    let index = index_file();
    let folders = folders();
    let done = sync_folder::run(Run {
        remote,
        master,
        stores: &taken,
        folders: &folders,
        index: Some(&index),
        tidy,
    })
    .await;
    match done {
        Err(f) => {
            crate::app_warn!("Learning sync failed: {} {}", f.code, f.message);
            (
                if f.code == "busy" { Some(RETRY) } else { None },
                explain(f.code),
            )
        }
        Ok(done) => {
            if tidy {
                link().tidied = now_ms();
            }
            absorb(&done.stores, &taken);
            crate::app_info!(
                "Learning sync: {} sent, {} fetched, {} removed{}",
                done.sent,
                done.fetched,
                done.removed,
                if done.wrote { ", folder written" } else { "" }
            );
            (done.more.then_some(MORE), String::new())
        }
    }
}

/// A cheap mark of what the stores hold, to see that one changed.
fn mark() -> Vec<(u64, u64)> {
    STORES
        .iter()
        .map(|(_, file)| {
            let meta = std::fs::metadata(data_file(file)).ok();
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            (modified, meta.map_or(0, |m| m.len()))
        })
        .collect()
}

/// How the connection stands, for the settings page.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SyncView {
    pub on: bool,
    /// `webdav`, `googledrive`, `onedrive` or `dropbox`.
    pub storage: String,
    /// The service picked, such as `jianguoyun`.
    pub service: String,
    pub url: String,
    /// When the last sync was, in ms since 1970; 0 before one.
    pub last: f64,
    pub syncing: bool,
    pub problem: String,
}

/// Sync of the learning data across the learner's devices.
#[module]
pub struct LearningSync;

#[module]
impl LearningSync {
    /// How the connection stands.
    pub fn view() -> SyncView {
        let link = link();
        SyncView {
            on: !link.storage.is_empty(),
            storage: link.storage.clone(),
            service: link.service.clone(),
            url: link.url.clone(),
            last: link.last as f64,
            syncing: link.running,
            problem: link.problem.clone(),
        }
    }

    /// Starts syncing soon after start, after changes and on a timer, while
    /// sync is on. Once.
    pub fn start() {
        if SCHEDULED.swap(true, Ordering::SeqCst) {
            return;
        }
        http::runtime().spawn(async {
            tokio::time::sleep(FIRST).await;
            let (mut seen, mut since) = (mark(), 0);
            loop {
                if !link().storage.is_empty() && since == 0 {
                    run_sync().await;
                    seen = mark();
                }
                tokio::time::sleep(WATCH).await;
                since += WATCH.as_secs();
                let now = mark();
                let due = RETRY_AT.load(Ordering::SeqCst);
                if now != seen || since >= EVERY.as_secs() || (due > 0 && due <= now_ms()) {
                    RETRY_AT.store(0, Ordering::SeqCst);
                    seen = now;
                    since = 0;
                    if !link().storage.is_empty() {
                        run_sync().await;
                    }
                }
            }
        });
    }

    /// Sets sync up with a WebDAV folder under `password` and syncs.
    pub async fn connect(
        service: String,
        url: String,
        user: String,
        dav_password: String,
        password: String,
    ) -> Result<(), String> {
        let remote = json!({"kind": "webdav", "url": url.trim(), "user": user.trim(), "password": dav_password});
        let remote = Remote::from_json(&remote).map_err(|_| explain("bad-url"))?;
        let master = sync_folder::master_key(&remote, &password)
            .await
            .map_err(|Failure { code, .. }| explain(code))?;
        let secret = json!({"password": dav_password, "master": master});
        write_sealed(&secrets_file(), secret.to_string().as_bytes())?;
        {
            let mut link = link();
            link.storage = "webdav".into();
            link.service = service;
            link.url = url.trim().to_owned();
            link.user = user.trim().to_owned();
            link.problem.clear();
            save_config(&link);
        }
        Self::start();
        run_sync().await;
        Ok(())
    }

    /// Syncs now.
    pub async fn sync_now() {
        run_sync().await;
    }

    /// Stops syncing on this device; with `everywhere`, takes the synced
    /// copy away from the storage first, which stops it on every device.
    pub async fn disconnect(everywhere: bool) -> Result<(), String> {
        if everywhere {
            let secret = read_sealed(&secrets_file()).unwrap_or_default();
            let remote = remote_of(&link(), &secret).and_then(|r| Remote::from_json(&r).ok());
            if let Some(remote) = remote {
                let wiped = async move {
                    for blob in remote.blobs().await? {
                        remote.delete(&format!("blobs/{blob}")).await?;
                    }
                    remote.delete("state.bin").await?;
                    remote.delete("key.json").await
                };
                apart(move || wiped).await.map_err(|e| explain(e.code()))?;
            }
        }
        *link() = Link {
            loaded: true,
            ..Link::default()
        };
        for file in [secrets_file(), config_file(), index_file()] {
            let _ = std::fs::remove_file(file);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_explained_by_its_code() {
        assert_eq!(
            explain("short-password"),
            "Use a sync password of at least 8 characters"
        );
        assert!(explain("whatever").starts_with("Couldn't reach"));
    }

    #[test]
    fn a_webdav_remote_needs_a_secure_address() {
        assert!(
            Remote::from_json(&json!({"kind": "webdav", "url": "http://example.com/dav/"}))
                .is_err()
        );
        assert!(
            Remote::from_json(&json!({"kind": "webdav", "url": "https://example.com/dav/"}))
                .is_ok()
        );
    }
}
