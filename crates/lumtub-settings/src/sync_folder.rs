//! One sync with the learner's sync folder: read what the other devices
//! left there, merge it with this device's data, bring over the pictures,
//! sounds and explanations each side lacks, and write the merged state
//! back. Run it as often as wanted: when nothing changed, it reads one
//! file and writes nothing.
//!
//! `state.bin` holds every store's shared part and the list of media
//! files (`folder/name` → content hash, time, size). Media go up as
//! `blobs/<hmac of hash>`, each sealed on its own, so a picture is sent
//! once however many syncs follow. A run moves at most [BUDGET] bytes and
//! [MAX_FILES] files and says when more is left, so a first sync of a big
//! book is spread over a few runs instead of holding the network.

use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::c_char;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::learning_backup::{self, LiveMedia};
use crate::learning_sync::{self, MAX_DOCUMENT, SYNC_KINDS};
use crate::sync_crypto::{self, Keys, Recipe};
use crate::sync_remote::{Condition, Put, Remote, RemoteError};
use lumtub_ffi::{give, text};

/// Bytes of media one run moves at most.
const BUDGET: u64 = 48 << 20;

/// Media files one run moves at most.
const MAX_FILES: usize = 400;

/// Media files sent or fetched at the same time.
const PARALLEL: usize = 4;

/// Explanations the folder keeps, newest first (sentence_explainer.dart
/// keeps as many).
const EXPLANATIONS_KEPT: usize = 2000;

/// Tries at writing the state when another device writes at the same time.
const TRIES: usize = 4;

/// How long a blob no file lists stays before a tidy run removes it.
const ORPHAN_MS: i64 = 24 * 60 * 60 * 1000;

/// A media file as the state lists it.
#[derive(Clone, Debug, PartialEq)]
struct Media {
    hash: String,
    time: i64,
    size: u64,
}

impl Media {
    fn to_json(&self) -> Value {
        json!({ "h": self.hash, "t": self.time, "n": self.size })
    }

    fn from_json(value: &Value) -> Option<Media> {
        let hash = value.get("h")?.as_str()?;
        (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Media {
            hash: hash.to_string(),
            time: value.get("t").and_then(Value::as_i64).unwrap_or(0),
            size: value.get("n").and_then(Value::as_u64).unwrap_or(0),
        })
    }

    /// Whether this is the version to keep of two: the later, and of two
    /// equally late the larger hash, so every device picks the same.
    fn beats(&self, other: &Media) -> bool {
        (self.time, &self.hash) > (other.time, &other.hash)
    }
}

/// The part of a store every device shares; what belongs to one device
/// (review pace, study unit length) stays out of the folder.
fn shared(kind: &str, doc: &Value) -> Value {
    let keep: &[&str] = match kind {
        "vocabulary" => &["version", "words", "removed"],
        "review" => &["words", "dayCounts", "revlog"],
        "learner" => &["events"],
        "study" => &["videos", "forgotten"],
        _ => return doc.clone(),
    };
    let Some(doc) = doc.as_object() else {
        return Value::Null;
    };
    Value::Object(
        doc.iter()
            .filter(|(k, _)| keep.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

fn gzip(data: &[u8]) -> Option<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).ok()?;
    encoder.finish().ok()
}

fn gunzip(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(data)
        .take(MAX_DOCUMENT as u64 * 4 + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() <= MAX_DOCUMENT * 4).then_some(out)
}

/// What a run failed on, with the code the app shows a message for.
#[derive(Debug)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

impl From<RemoteError> for Failure {
    fn from(e: RemoteError) -> Self {
        Failure {
            code: e.code(),
            message: e.message(),
        }
    }
}

fn failure(code: &'static str, message: impl Into<String>) -> Failure {
    Failure {
        code,
        message: message.into(),
    }
}

/// Takes everything Lumtub keeps in the folder on [remote] away.
async fn wipe(remote: &Remote) -> Result<(), RemoteError> {
    for blob in remote.blobs().await? {
        remote.delete(&format!("blobs/{blob}")).await?;
    }
    remote.delete("state.bin").await?;
    remote.delete("key.json").await
}

/// The master key for the folder on [remote] with [password]: from its
/// `key.json`, or a new folder when there is none. A folder of the first
/// format is replaced by a new one once [password] proves to be its own;
/// every device then sends its data again.
pub async fn master_key(remote: &Remote, password: &str) -> Result<String, Failure> {
    if password.chars().count() < 8 {
        return Err(failure("short-password", "the password is too short"));
    }
    remote.prepare().await?;
    for _ in 0..TRIES {
        if let Some(got) = remote.get("key.json").await? {
            let value = serde_json::from_slice::<Value>(&got.body).unwrap_or_default();
            if Recipe::is_older(&value) {
                let password = password.to_string();
                let matches = tokio::task::spawn_blocking(move || {
                    sync_crypto::older_password_matches(&password, &value)
                })
                .await
                .map_err(|e| failure("internal", e.to_string()))?
                .map_err(|e| failure("internal", e))?;
                if !matches {
                    return Err(failure(
                        "wrong-password",
                        "the password does not open this folder",
                    ));
                }
                wipe(remote).await?;
                continue;
            }
            let recipe = Recipe::from_json(&value)
                .ok_or_else(|| failure("not-lumtub", "key.json is not Lumtub's"))?;
            let password = password.to_string();
            let master = tokio::task::spawn_blocking(move || {
                Keys::master(&password, &recipe).map(|m| (m, recipe))
            })
            .await
            .map_err(|e| failure("internal", e.to_string()))?
            .map_err(|e| failure("internal", e))?;
            let (master, recipe) = master;
            if !Keys::from_master(&master).matches(&recipe) {
                return Err(failure(
                    "wrong-password",
                    "the password does not open this folder",
                ));
            }
            return Ok(sync_crypto::hex(master.as_ref()));
        }
        let mut recipe = Recipe::new().ok_or_else(|| failure("internal", "no random numbers"))?;
        let password = password.to_string();
        let (master, recipe) = tokio::task::spawn_blocking(move || {
            let master = Keys::master(&password, &recipe)?;
            recipe.check = Keys::from_master(&master).check();
            Ok::<_, String>((master, recipe))
        })
        .await
        .map_err(|e| failure("internal", e.to_string()))?
        .map_err(|e| failure("internal", e))?;
        let body = recipe.to_json().to_string().into_bytes();
        if remote.put("key.json", body, Condition::Absent).await? == Put::Done {
            return Ok(sync_crypto::hex(master.as_ref()));
        }
        // Another device made the folder at the same moment: use its key.
    }
    Err(failure("busy", "the folder keeps changing"))
}

fn keys_of(master: &str) -> Result<Keys, Failure> {
    let bytes = sync_crypto::unhex(master)
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| failure("no-key", "no sync key"))?;
    Ok(Keys::from_master(&bytes))
}

/// This device's media with their hashes; files unchanged since the
/// last run keep the hash [index] remembered, so only new ones are read.
fn scan(
    folders: &HashMap<String, PathBuf>,
    index: &Map<String, Value>,
) -> (HashMap<String, (Media, PathBuf)>, Map<String, Value>) {
    let mut found = HashMap::new();
    let mut next = Map::new();
    for (name, path, size, time) in learning_backup::local_media(folders) {
        let known = index.get(&name).filter(|e| {
            e.get("n").and_then(Value::as_u64) == Some(size)
                && e.get("t").and_then(Value::as_i64) == Some(time)
        });
        let hash = match known.and_then(|e| e.get("h")?.as_str()) {
            Some(hash) => hash.to_string(),
            None => match fs::read(&path) {
                Ok(data) => sync_crypto::content_hash(&data),
                Err(_) => continue,
            },
        };
        let media = Media { hash, time, size };
        next.insert(name.clone(), media.to_json());
        found.insert(name, (media, path));
    }
    (found, next)
}

/// What one run asks.
pub struct Run<'a> {
    pub remote: Remote,
    pub master: &'a str,
    pub stores: &'a Map<String, Value>,
    pub folders: &'a HashMap<String, PathBuf>,
    /// A small file of this device's own, so media are not hashed again.
    pub index: Option<&'a Path>,
    /// Also look for blobs no file lists any more (one listing request);
    /// once a day or so is plenty.
    pub tidy: bool,
}

/// What a run did: the merged stores to take in, and what moved.
pub struct Done {
    pub stores: Map<String, Value>,
    pub sent: usize,
    pub fetched: usize,
    pub removed: usize,
    /// More media wait for the next run.
    pub more: bool,
    /// The folder was written.
    pub wrote: bool,
}

pub async fn run(run: Run<'_>) -> Result<Done, Failure> {
    let keys = Arc::new(keys_of(run.master)?);
    let remote = Arc::new(run.remote);
    let index = run
        .index
        .and_then(|p| fs::read(p).ok())
        .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
        .and_then(|v| v.get("files")?.as_object().cloned())
        .unwrap_or_default();
    let (mut mine, mut next_index) = scan(run.folders, &index);
    let (mut sent, mut fetched, mut removed) = (0, 0, 0);
    let mut more = false;
    let null = Value::Null;

    let mut unreadable = 0;
    for _ in 0..TRIES * 2 {
        let got = remote.get("state.bin").await?;
        let version = got.as_ref().and_then(|g| g.version.clone());
        let theirs = match &got {
            None => Value::Null,
            // The first format's folder: set up sync again to replace it.
            Some(got) if got.body.starts_with(sync_crypto::OLDER_MAGIC) => {
                return Err(failure(
                    "no-key",
                    "the folder is of the first format; set up sync again",
                ));
            }
            Some(got) => {
                let opened = keys
                    .open("state", &got.body)
                    .and_then(|d| gunzip(&d))
                    .and_then(|d| serde_json::from_slice::<Value>(&d).ok());
                match opened {
                    Some(state) => state,
                    // A server that writes in place can be read halfway
                    // through another device's write: read it again soon.
                    None if unreadable < 2 => {
                        unreadable += 1;
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        continue;
                    }
                    None => {
                        return Err(failure(
                            "wrong-password",
                            "the folder's state does not open",
                        ));
                    }
                }
            }
        };
        let their_stores = theirs.get("stores").and_then(Value::as_object);
        let mut merged = Map::new();
        let mut shared_now = Map::new();
        for kind in SYNC_KINDS {
            let ours = run.stores.get(kind);
            let other = their_stores.and_then(|s| s.get(kind));
            if ours.is_none() && other.is_none() {
                continue;
            }
            let Some(m) = learning_sync::merge(kind, ours.unwrap_or(&null), other.unwrap_or(&null))
            else {
                continue;
            };
            shared_now.insert(kind.to_string(), shared(kind, &m.doc));
            merged.insert(
                kind.to_string(),
                json!({ "doc": m.doc, "changed": m.changed }),
            );
        }
        // Stores a newer version keeps there go back as they were.
        for (kind, doc) in their_stores.into_iter().flatten() {
            if !SYNC_KINDS.contains(&kind.as_str()) {
                shared_now.insert(kind.clone(), doc.clone());
            }
        }
        let live = merged
            .get("vocabulary")
            .and_then(|v| v.get("doc"))
            .map(LiveMedia::from_book);

        // Media: the later version of each file, of the words still kept.
        let their_media = theirs
            .get("media")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(name, _)| learning_backup::media_path(run.folders, name).is_some())
            .filter_map(|(name, m)| Some((name.clone(), Media::from_json(m)?)))
            .collect::<HashMap<_, _>>();
        let mut up_there = their_media
            .values()
            .map(|m| m.hash.clone())
            .collect::<HashSet<_>>();
        let mut want = HashMap::<String, Media>::new();
        for (name, media) in mine
            .iter()
            .map(|(n, (m, _))| (n, m))
            .chain(their_media.iter())
        {
            if live.as_ref().is_some_and(|l| !l.allows(name)) {
                continue;
            }
            match want.get(name) {
                Some(kept) if !media.beats(kept) => {}
                _ => {
                    want.insert(name.clone(), media.clone());
                }
            }
        }
        let mut explanations = want
            .iter()
            .filter(|(n, _)| n.starts_with("explanations/"))
            .map(|(n, m)| (m.time, n.clone()))
            .collect::<Vec<_>>();
        if explanations.len() > EXPLANATIONS_KEPT {
            explanations.sort_unstable_by(|a, b| b.cmp(a));
            for (_, name) in explanations.drain(EXPLANATIONS_KEPT..) {
                want.remove(&name);
            }
        }

        // Fetch what is newer there, send what is newer here.
        let mut budget = BUDGET;
        let mut files = MAX_FILES;
        let mut fetch = Vec::new();
        let mut send = Vec::new();
        let mut names = want.keys().cloned().collect::<Vec<_>>();
        names.sort_unstable();
        for name in names {
            let media = &want[&name];
            let here = mine.get(&name).map(|(m, _)| m);
            if here.is_some_and(|h| h.hash == media.hash) {
                if !up_there.contains(&media.hash) {
                    send.push(name);
                }
            } else if up_there.contains(&media.hash) {
                fetch.push(name);
            }
        }
        let mut take = |size: u64| {
            if files == 0 || (size > budget && budget < BUDGET) {
                return false;
            }
            files -= 1;
            budget = budget.saturating_sub(size);
            true
        };
        let fetch = fetch
            .into_iter()
            .filter(|n| {
                let ok = take(want[n].size);
                more |= !ok;
                ok
            })
            .collect::<Vec<_>>();
        let send = send
            .into_iter()
            .filter(|n| {
                let ok = take(want[n].size);
                more |= !ok;
                ok
            })
            .collect::<Vec<_>>();

        for chunk in fetch.chunks(PARALLEL) {
            let mut tasks = tokio::task::JoinSet::new();
            for name in chunk {
                let (remote, keys, media) = (remote.clone(), keys.clone(), want[name].clone());
                let Some(path) = learning_backup::media_path(run.folders, name) else {
                    continue;
                };
                let name = name.clone();
                tasks.spawn(async move {
                    let blob = keys.blob_name(&media.hash);
                    let got = remote.get(&format!("blobs/{blob}")).await?;
                    let data = got
                        .and_then(|g| keys.open(&blob, &g.body))
                        .filter(|d| sync_crypto::content_hash(d) == media.hash);
                    let Some(data) = data else {
                        return Ok::<_, RemoteError>(Err(media.hash));
                    };
                    let written = tokio::task::spawn_blocking(move || {
                        lumtub_platform::atomic::write_atomic(&path, &data, Some(media.time))
                            .map(|_| path)
                    })
                    .await
                    .map_err(|e| RemoteError::Other(e.to_string()))?
                    .map_err(|e| RemoteError::Other(e.to_string()))?;
                    Ok(Ok((name, media, written)))
                });
            }
            while let Some(result) = tasks.join_next().await {
                let result = result.map_err(|e| failure("internal", e.to_string()))?;
                match result? {
                    Ok((name, media, path)) => {
                        next_index.insert(name.clone(), media.to_json());
                        mine.insert(name, (media, path));
                        fetched += 1;
                    }
                    // A blob missing or damaged there: it is dropped from
                    // the state below, and the device that has it sends it
                    // again.
                    Err(hash) => {
                        up_there.remove(&hash);
                    }
                }
            }
        }
        for chunk in send.chunks(PARALLEL) {
            let mut tasks = tokio::task::JoinSet::new();
            for name in chunk {
                let Some((media, path)) = mine.get(name).cloned() else {
                    continue;
                };
                let (remote, keys) = (remote.clone(), keys.clone());
                tasks.spawn(async move {
                    let blob = keys.blob_name(&media.hash);
                    let data = tokio::fs::read(&path).await.ok();
                    let sealed = data
                        .filter(|d| sync_crypto::content_hash(d) == media.hash)
                        .and_then(|d| keys.seal(&blob, &d));
                    let Some(sealed) = sealed else {
                        return Ok::<_, RemoteError>(None);
                    };
                    remote
                        .put(&format!("blobs/{blob}"), sealed, Condition::Always)
                        .await?;
                    Ok(Some(media.hash))
                });
            }
            while let Some(result) = tasks.join_next().await {
                let result = result.map_err(|e| failure("internal", e.to_string()))?;
                if let Some(hash) = result? {
                    up_there.insert(hash);
                    sent += 1;
                }
            }
        }

        // Pictures and sounds of words removed on another device go here too.
        if let Some(live) = &live {
            let gone = mine
                .keys()
                .filter(|n| !n.starts_with("explanations/") && !live.allows(n))
                .cloned()
                .collect::<Vec<_>>();
            for name in gone {
                if let Some((_, path)) = mine.remove(&name) {
                    if fs::remove_file(path).is_ok() {
                        removed += 1;
                    }
                    next_index.remove(&name);
                }
            }
        }

        let listed = want
            .into_iter()
            .filter(|(_, m)| up_there.contains(&m.hash))
            .collect::<HashMap<_, _>>();
        let media_now = {
            let mut rows = listed.iter().collect::<Vec<_>>();
            rows.sort_unstable_by(|a, b| a.0.cmp(b.0));
            rows.into_iter()
                .map(|(n, m)| (n.clone(), m.to_json()))
                .collect::<Map<_, _>>()
        };
        let same_stores = their_stores.is_some_and(|s| {
            s.len() == shared_now.len() && shared_now.iter().all(|(k, v)| s.get(k) == Some(v))
        });
        let same_media = listed == their_media;
        // Blobs no file lists any more go after a day, so one sent by a
        // device that has not written its state yet is not taken away.
        let mut orphans = theirs
            .get("orphans")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut gone_blobs = Vec::new();
        if run.tidy {
            let listed_blobs = listed
                .values()
                .map(|m| keys.blob_name(&m.hash))
                .collect::<HashSet<_>>();
            let now = learning_backup::epoch_ms(std::time::SystemTime::now());
            let mut next = Map::new();
            for blob in remote.blobs().await? {
                if listed_blobs.contains(&blob) {
                    continue;
                }
                let since = orphans.get(&blob).and_then(Value::as_i64).unwrap_or(now);
                if now - since > ORPHAN_MS {
                    gone_blobs.push(blob);
                } else {
                    next.insert(blob, Value::from(since));
                }
            }
            orphans = next;
        }
        let same_orphans = theirs
            .get("orphans")
            .and_then(Value::as_object)
            .map_or(orphans.is_empty(), |o| *o == orphans);
        let mut wrote = false;
        if !(same_stores && same_media && same_orphans && got.is_some()) {
            let mut state = json!({ "v": 1, "stores": shared_now, "media": media_now });
            if !orphans.is_empty() {
                state["orphans"] = Value::Object(orphans);
            }
            let sealed = serde_json::to_vec(&state)
                .ok()
                .and_then(|d| gzip(&d))
                .and_then(|d| keys.seal("state", &d))
                .ok_or_else(|| failure("internal", "the state could not be sealed"))?;
            let condition = match &version {
                Some(tag) => Condition::Unchanged(tag),
                None if got.is_some() => Condition::Always,
                None => Condition::Absent,
            };
            if remote.put("state.bin", sealed, condition).await? == Put::Conflict {
                // Another device wrote in between: merge with that.
                continue;
            }
            wrote = true;
        }
        for blob in gone_blobs {
            if remote.delete(&format!("blobs/{blob}")).await.is_ok() {
                removed += 1;
            }
        }
        if let Some(path) = run.index {
            let text = json!({ "v": 1, "files": next_index }).to_string();
            let _ = lumtub_platform::atomic::write_atomic(path, text.as_bytes(), None);
        }
        return Ok(Done {
            stores: merged,
            sent,
            fetched,
            removed,
            more,
            wrote,
        });
    }
    Err(failure("busy", "the folder keeps changing"))
}

fn sync(request: &Value) -> Result<Value, Failure> {
    let remote = Remote::from_json(request.get("remote").unwrap_or(&Value::Null))
        .map_err(|e| failure("bad-url", e))?;
    let runtime = lumtub_net::http::runtime();
    match request.get("op").and_then(Value::as_str) {
        Some("key") => {
            let password = request
                .get("password")
                .and_then(Value::as_str)
                .unwrap_or("");
            let master = runtime.block_on(master_key(&remote, password))?;
            Ok(json!({ "master": master }))
        }
        Some("sync") => {
            let empty = Map::new();
            let stores = request
                .get("stores")
                .and_then(Value::as_object)
                .unwrap_or(&empty);
            let folders = learning_backup::folders_of(request);
            let index = request
                .get("index")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map(Path::new);
            let master = request.get("master").and_then(Value::as_str).unwrap_or("");
            let done = runtime.block_on(run(Run {
                remote,
                master,
                stores,
                folders: &folders,
                index,
                tidy: request.get("tidy") == Some(&Value::Bool(true)),
            }))?;
            Ok(json!({
                "stores": done.stores,
                "sent": done.sent,
                "fetched": done.fetched,
                "removed": done.removed,
                "more": done.more,
                "wrote": done.wrote,
            }))
        }
        Some("forget") => {
            // Takes the folder's data away, for a learner who stops syncing
            // everywhere; the blobs go with it.
            runtime.block_on(wipe(&remote))?;
            Ok(json!({}))
        }
        _ => Err(failure("internal", "no such sync step")),
    }
}

/// One sync step: `{op: "key", remote, password}` answers `{master}`;
/// `{op: "sync", remote, master, stores, folders, index, tidy}` answers
/// `{stores: {kind: {doc, changed}}, sent, fetched, removed, more,
/// wrote}`; `{op: "forget", remote}` answers `{}`; any may answer
/// `{error, code}`. It waits on the network, so call it away from the UI.
///
/// # Safety
/// [json] points at [length] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_learning_sync(json: *const u8, length: usize) -> *mut c_char {
    if length > MAX_DOCUMENT * 4 {
        return give(json!({ "error": "too big", "code": "internal" }).to_string());
    }
    // SAFETY: the caller passes [length] readable bytes at [json].
    let request = unsafe { text(json, length) };
    let answer = match serde_json::from_str::<Value>(request) {
        Ok(request) => sync(&request),
        Err(e) => Err(failure("internal", e.to_string())),
    };
    give(
        match answer {
            Ok(answer) => answer,
            Err(f) => json!({ "error": f.message, "code": f.code }),
        }
        .to_string(),
    )
}
