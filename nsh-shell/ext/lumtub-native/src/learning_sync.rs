//! Sync across devices (lib/learning/learning_sync.dart,
//! lib/app/learning_sync_actions.dart, lib/ui/pages/learning_sync_settings.dart):
//! everything learnt, the followed channels, groups and playlists, and the
//! settings every device shares, merged with the other devices' copies in a
//! folder of the user's own storage, encrypted with a sync password Lumtub
//! never sees, with the pictures, sounds and explanations beside them.
//!
//! The merging is the core's (`sync_folder`, `learning_sync`,
//! `shared_sync`, and `synced_storage` for what this app keeps in its
//! storage); this keeps the settings and secrets of the connection
//! (`config/learning-sync.json`, `data/learning-sync.bin`: the files the
//! Flutter app writes), signs in to the storage that asks for it
//! (`cloud_sign_in`), says when a sync is due, and takes the merged copies in.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use lumtub_net::http;
use lumtub_net::oauth::{Client, Failure as SignInFailure, SignIn, Tokens};
use lumtub_settings::cloud_sign_in::{CLOUDS, Cloud};
use lumtub_settings::sync_folder::{self, Failure, Run};
use lumtub_settings::sync_remote::Remote;
use lumtub_settings::synced_storage::{self, LIBRARY_KEYS, SETTINGS_KEYS, Shell, Stored};
use lumtub_settings::{learning_sync, shared_sync};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use serde_json::{Map, Value, json};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::appearance::Appearance;
use crate::explore::{Explore, FLUTTER_NAMES};
use crate::languages::shown;
use crate::learning::{Learning, SHARED, State, state};
use crate::learning_store::{Book, Known, Learner, Schedule, now_ms, read_object, write_atomic};
use crate::looks::Looks;
use crate::phone::SignInHold;
use crate::search::labels;
use crate::translate_store::{read_sealed, write_sealed};
use crate::wander::blocking;
use crate::youtube::message;

/// What was learnt, in backups and syncs: each kind the core merges with the
/// file it is kept in.
const STORES: [(&str, &str, &str); 7] = [
    ("vocabulary", "data", "vocabulary.json"),
    ("review", "data", "review.json"),
    ("known", "data", "known.json"),
    ("log", "data", "learning-log.json"),
    ("learner", "data", "learner.json"),
    ("settings", "config", "learning.json"),
    ("study", "config", "study.json"),
];

/// How soon after start the first sync runs.
const FIRST: Duration = Duration::from_secs(15);
/// How long after a change it is sent, with those that follow it.
const SETTLE: Duration = Duration::from_secs(30);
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

/// When the next sync is due.
struct Pace {
    at: Option<Instant>,
    /// It is for a change: one is made only when something did change.
    for_change: bool,
    /// The [mark] of what the last sync left.
    seen: u64,
}

static PACE: Mutex<Pace> = Mutex::new(Pace {
    at: None,
    for_change: false,
    seen: 0,
});
/// Something shared was saved, or the connection changed.
static TOUCHED: Notify = Notify::const_new();
/// What was saved is not to wait: the app goes out of sight.
static HURRY: AtomicBool = AtomicBool::new(false);

fn pace() -> MutexGuard<'static, Pace> {
    PACE.lock().expect("lock poisoned by a panic")
}

/// Tells that something the devices share was saved here.
pub(crate) fn touched() {
    TOUCHED.notify_one();
}

/// Waits until a sync may be due. Nothing wakes in between but a change.
async fn wait() {
    loop {
        let at = *pace().at.get_or_insert_with(|| Instant::now() + FIRST);
        tokio::select! {
            () = tokio::time::sleep_until(at) => return,
            () = TOUCHED.notified() => {
                let hurry = HURRY.swap(false, Ordering::SeqCst);
                let soon = Instant::now() + if hurry { Duration::ZERO } else { SETTLE };
                if soon < at {
                    let mut pace = pace();
                    pace.at = Some(soon);
                    pace.for_change = true;
                }
            }
        }
    }
}

/// Runs what `make` makes to its end on a thread of its own: the core's
/// sync waits on the network with futures that stay on their thread.
async fn apart<F, T>(make: impl FnOnce() -> F + Send + 'static) -> T
where
    F: std::future::Future<Output = T>,
    T: Send + 'static,
{
    http::runtime()
        .spawn_blocking(move || http::runtime().block_on(make()))
        .await
        .expect("the sync thread ended")
}

fn link() -> MutexGuard<'static, Link> {
    let mut link = LINK.lock().expect("lock poisoned by a panic");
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

/// The merged library and settings taken in last (`StampBase`), so that the
/// next sync can tell what was added, removed or changed here since. This
/// app's own: the Flutter app on this device keeps lists of its own.
fn base_file() -> PathBuf {
    root().join("config").join("learning-sync-base.json")
}

/// The storage entry with the id of the base file that belongs to what the
/// storage holds. Storage that was lost, replaced or not saved in time has
/// another one, and then nothing missing from it counts as removed here.
const BASE_KEY: &str = "syncBase";

#[derive(Default, PartialEq)]
struct Base {
    library: Value,
    prefs: Value,
}

impl Base {
    fn read(id: &str) -> Base {
        let mut doc = read_object(&base_file());
        if id.is_empty() || doc.get("id").and_then(Value::as_str) != Some(id) {
            return Base::default();
        }
        let mut part = |name: &str| doc.remove(name).unwrap_or_default();
        Base {
            library: part("library"),
            prefs: part("prefs"),
        }
    }

    fn save(&self, id: &str) {
        let doc = json!({"id": id, "library": self.library, "prefs": self.prefs});
        if let Err(e) = write_atomic(&base_file(), &doc.to_string()) {
            crate::app_warn!("Could not save what was synced: {e}");
        }
    }
}

/// How this app reads the settings it stores.
const SHELL: Shell = Shell {
    explore: FLUTTER_NAMES,
    read: &checked,
};

/// The storage entry [key] kept as [text] with what is missing or wrong put
/// right.
fn checked(key: &str, text: &str) -> String {
    match key {
        "preferences" => crate::preferences::checked(text),
        "filters" => crate::filters::checked(text),
        "looks" => Looks::read(text.to_owned()),
        "warmLight" => Appearance::warm(text.to_owned()),
        "themeMode" => Appearance::dark(text.to_owned()),
        "accent" => Appearance::accent(text.to_owned()),
        "exploreZones" => crate::explore_zones::checked(text),
        "exploreFilters" => {
            let kept = Explore::kept(text.to_owned());
            Explore::stored(kept.region, kept.language)
        }
        _ => text.to_owned(),
    }
}

/// The library and the settings as the storage holds them now; on the
/// engine's thread only.
fn stored() -> Stored {
    let keys = LIBRARY_KEYS.into_iter().chain(SETTINGS_KEYS);
    keys.filter_map(|key| Some((key.to_owned(), Storage::get_item(key)?)))
        .collect()
}

impl Link {
    /// The settings of the connection as they are kept.
    fn config(&self) -> String {
        let mut json = Map::new();
        for (name, value) in [
            ("storage", &self.storage),
            ("service", &self.service),
            ("url", &self.url),
            ("user", &self.user),
        ] {
            if !value.is_empty() {
                json.insert(name.into(), json!(value));
            }
        }
        for (name, value) in [("last", self.last), ("tidied", self.tidied)] {
            if value > 0 {
                json.insert(name.into(), json!(value));
            }
        }
        Value::Object(json).to_string()
    }
}

fn save_config(config: &str) {
    if let Err(e) = write_atomic(&config_file(), config) {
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

/// The app's own registration with [cloud], set at build time: Google's
/// sign-in client, `LUMTUB_ONEDRIVE_CLIENT_ID` or `LUMTUB_DROPBOX_APP_KEY`;
/// none when the build has none.
fn client_of(cloud: &Cloud) -> Option<Client> {
    let id = match cloud.kind {
        "googledrive" => return crate::google_auth::built_in(),
        "onedrive" => option_env!("LUMTUB_ONEDRIVE_CLIENT_ID"),
        _ => option_env!("LUMTUB_DROPBOX_APP_KEY"),
    };
    let id = id.filter(|id| !id.is_empty())?.to_owned();
    let secret = String::new();
    Some(Client { id, secret })
}

/// The service [kind] as it calls itself.
fn name_of(kind: &str) -> &str {
    match kind {
        "googledrive" => "Google Drive",
        "onedrive" => "OneDrive",
        "dropbox" => "Dropbox",
        _ => kind,
    }
}

/// What a failed sign-in to the storage [kind] means to the learner.
fn explain_sign_in(kind: &str, failure: &SignInFailure) -> String {
    match failure {
        SignInFailure::Canceled => message("Sign-in canceled", &[]),
        SignInFailure::TimedOut => message("Sign-in timed out. Please try again", &[]),
        SignInFailure::Unreachable => {
            message("Couldn't connect. Check your network or proxy.", &[])
        }
        failure if failure.revoked() => explain("auth"),
        _ => message("{0} sign-in failed", &[name_of(kind)]),
    }
}

/// Puts [tokens] into the kept [secret].
fn keep_tokens(secret: &mut Map<String, Value>, tokens: Tokens) {
    let left = tokens
        .expires_at
        .saturating_duration_since(Instant::now().into_std());
    let left = i64::try_from(left.as_millis()).unwrap_or(0);
    secret.insert("access".to_owned(), tokens.access.into());
    secret.insert("expires".to_owned(), (now_ms() + left).into());
    if let Some(refresh) = tokens.refresh {
        secret.insert("refresh".to_owned(), refresh.into());
    }
}

/// The storage as it is reached now, its sign-in renewed when it ran out or
/// was turned away ([again]); the reason when it cannot be.
async fn remote_now(secret: &mut Map<String, Value>, again: bool) -> Result<Remote, String> {
    let (kind, url, user) = {
        let link = link();
        (link.storage.clone(), link.url.clone(), link.user.clone())
    };
    let text = |secret: &Map<String, Value>, key: &str| {
        let text = secret.get(key).and_then(Value::as_str);
        text.unwrap_or_default().to_owned()
    };
    let remote = if let Some(cloud) = Cloud::named(&kind) {
        let expires = secret.get("expires").and_then(Value::as_i64).unwrap_or(0);
        if again || now_ms() > expires - 60_000 {
            let refresh = text(secret, "refresh");
            let client = client_of(cloud).filter(|_| !refresh.is_empty());
            let client = client.ok_or_else(|| explain("auth"))?;
            let tokens = cloud.refresh(&client, &refresh).await;
            keep_tokens(secret, tokens.map_err(|e| explain_sign_in(&kind, &e))?);
            write_sealed(&secrets_file(), json!(secret).to_string().as_bytes())?;
        }
        json!({"kind": kind, "token": text(secret, "access")})
    } else {
        let password = text(secret, "password");
        json!({"kind": kind, "url": url, "user": user, "password": password})
    };
    Remote::from_json(&remote).map_err(|_| explain("auth"))
}

/// A sign-in to a storage whose page is open.
struct Signing {
    cloud: &'static Cloud,
    client: Client,
    sign_in: SignIn,
    stop: Arc<AtomicBool>,
}

static SIGNING: Mutex<Option<Signing>> = Mutex::new(None);
/// Ends the wait for the page of the last sign-in begun.
static STOP: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// Turns sync on with [on] once the folder has a key for [password], kept
/// with the [secret] of [remote], and syncs; the storage entries that changed.
async fn turn_on(
    remote: &Value,
    mut secret: Map<String, Value>,
    password: String,
    on: Link,
) -> Result<Vec<String>, String> {
    let remote = Remote::from_json(remote).map_err(|_| explain("bad-url"))?;
    let master = apart(move || async move { sync_folder::master_key(&remote, &password).await })
        .await
        .map_err(|Failure { code, .. }| explain(code))?;
    secret.insert("master".to_owned(), master.into());
    write_sealed(&secrets_file(), json!(secret).to_string().as_bytes())?;
    save_config(&on.config());
    *link() = on;
    Ok(sync().await)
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

/// What was learnt of [kind], as its file holds it now.
fn snapshot(kind: &str) -> Option<Value> {
    let (_, folder, file) = STORES.iter().find(|(k, ..)| *k == kind)?;
    let bytes = std::fs::read(root().join(folder).join(file)).ok()?;
    let doc = serde_json::from_slice::<Value>(&bytes).ok()?;
    if kind != "settings" {
        return Some(doc);
    }
    // The choices every device shares, and when one last changed
    // (`Learning.syncedSettings`).
    let shared = SHARED.iter().filter_map(|key| Some((*key, doc.get(key)?)));
    let changed = doc.get("settingsChanged").map(|at| ("changed", at));
    let shared = shared.chain(changed);
    Some(Value::Object(
        shared.map(|(k, v)| (k.to_owned(), v.clone())).collect(),
    ))
}

/// Everything learnt, as the files hold it now.
pub(crate) fn snapshots() -> Map<String, Value> {
    crate::learning_review::flush_schedule();
    let kinds = STORES.iter().map(|(kind, ..)| *kind);
    kinds
        .filter_map(|kind| Some((kind.to_owned(), snapshot(kind)?)))
        .collect()
}

/// Keeps [doc] as what was learnt of [kind] and reads it again; [s] is held
/// so that nothing is saved in between.
fn keep(kind: &str, file: PathBuf, doc: &Value, s: &mut State) -> std::io::Result<()> {
    match kind {
        "settings" => {
            let mut all = read_object(&file);
            for key in SHARED.into_iter().filter(|key| *key != "license") {
                if let Some(value) = doc.get(key) {
                    all.insert(key.to_owned(), value.clone());
                }
            }
            all.insert("settingsChanged".to_owned(), doc["changed"].clone());
            // Not started yet: the code waits in the file, where the start
            // checks it; a device's own code stays.
            if !s.started
                && all
                    .get("license")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
                && let Some(code) = doc["license"].as_str().filter(|c| !c.is_empty())
            {
                all.insert("license".to_owned(), code.into());
            }
            write_atomic(&file, &Value::Object(all).to_string())?;
            if s.started {
                s.read_settings();
                let code = doc["license"].as_str().unwrap_or_default().to_owned();
                if s.license.is_none() && !code.is_empty() {
                    http::runtime().spawn(async {
                        let result = Learning::enter_license(code).await;
                        crate::app_info!("A license from another device: {result}");
                    });
                }
            }
        }
        // The unit length and the slow speed stay this device's.
        "study" => {
            let mut all = read_object(&file);
            for key in ["videos", "forgotten"] {
                if let Some(value) = doc.get(key) {
                    all.insert(key.to_owned(), value.clone());
                }
            }
            write_atomic(&file, &Value::Object(all).to_string())?;
        }
        _ => {
            write_atomic(&file, &doc.to_string())?;
            match kind {
                "vocabulary" => s.book = Book::open(file),
                "known" => s.known = Known::open(file),
                "learner" => s.learner = Learner::open(file),
                "review" => {
                    s.schedule = Schedule::open(&file, &s.device);
                    s.schedule.replay();
                    s.schedule.save()?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Takes what was learnt elsewhere in, from the stores [merged] with those
/// [taken] here; whether it changed something, and whether something was
/// learnt here since they were taken.
pub(crate) fn absorb(merged: &Map<String, Value>, taken: &Map<String, Value>) -> (bool, bool) {
    let (mut changed, mut meanwhile) = (false, false);
    for (kind, folder, file) in STORES {
        let Some(entry) = merged.get(kind) else {
            continue;
        };
        let mut s = state();
        // A grade still on its way to disk is merged, not overwritten.
        crate::learning_review::write(s.schedule.unwritten());
        let now = snapshot(kind).filter(|now| Some(now) != taken.get(kind));
        meanwhile |= now.is_some();
        if entry["changed"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        let doc = &entry["doc"];
        let again = now.and_then(|now| learning_sync::merge(kind, &now, doc));
        let doc = again.as_ref().map_or(doc, |again| &again.doc);
        match keep(kind, root().join(folder).join(file), doc, &mut s) {
            Ok(()) => changed = true,
            Err(e) => crate::app_warn!("Could not keep the synced {kind}: {e}"),
        }
    }
    if changed {
        state().changed();
    }
    (changed, meanwhile)
}

/// The library and the settings in [stored] as a sync sends them: with the
/// document taken in last, so that the core stamps what changed since. A
/// device new to the folder takes the settings that are there over its own.
fn documents(stored: &Stored, base: &Base) -> (Value, Value) {
    let now = now_ms();
    let library = json!({
        "base": base.library,
        "current": synced_storage::library_since(stored, &base.library),
        "now": now,
    });
    let prefs = json!({
        "base": base.prefs,
        "current": synced_storage::settings_since(stored, &base.prefs, &SHELL),
        "joining": base.prefs.is_null(),
        "now": now,
    });
    (library, prefs)
}

/// The merged library and settings, with what they were made from.
struct Shared {
    stored: Stored,
    base: Base,
    library: Value,
    prefs: Value,
}

impl Shared {
    /// What the storage, which holds [now], is to take in: the entries to
    /// write, and the base for the next sync.
    fn take(&self, now: &Stored) -> (Vec<(String, String)>, Base) {
        let (mut library, mut prefs) = (self.library.clone(), self.prefs.clone());
        // What changed here while the sync ran is merged in.
        if *now != self.stored {
            let (a, b) = documents(now, &self.base);
            library = shared_sync::library(&a, &library).doc;
            prefs = shared_sync::prefs(&b, &prefs).doc;
        }
        let taken = synced_storage::take_library(now, library, &labels(&shown()));
        let mut writes = taken.writes;
        writes.extend(synced_storage::take_settings(now, &prefs, &SHELL));
        let library = taken.base;
        (writes, Base { library, prefs })
    }
}

/// Puts what the other devices changed into the storage: the entries that
/// changed, and whether some changed here since the sync began.
async fn settle(shared: Shared) -> (Vec<String>, bool) {
    let shared = Arc::new(shared);
    loop {
        let now = stored();
        let (from, held) = (Arc::clone(&shared), now.clone());
        let Some((writes, base)) = blocking(move || from.take(&held)).await else {
            return (Vec::new(), true);
        };
        if stored() != now {
            continue;
        }
        let meanwhile = now != shared.stored;
        let mut keys = Vec::with_capacity(writes.len());
        for (key, text) in writes {
            if let Err(e) = Storage::set_item(key.as_str(), text) {
                // Without a new base, what was kept so far counts as added
                // here, and what was not as unknown.
                crate::app_warn!("Could not keep what was synced: {e}");
                return (keys, meanwhile);
            }
            keys.push(key);
        }
        if !keys.is_empty() || base != shared.base {
            let id = now_ms().to_string();
            // The lists first: a base ahead of them would read as removals.
            if Storage::set_item(BASE_KEY, id.as_str()).is_ok() {
                blocking(move || base.save(&id)).await;
            }
        }
        return (keys, meanwhile);
    }
}

/// One sync, unless one runs: the storage entries it changed, and
/// `learning` when something was learnt elsewhere.
async fn sync() -> Vec<String> {
    {
        let mut link = link();
        if link.storage.is_empty() || link.running {
            return Vec::new();
        }
        link.running = true;
    }
    let (now, id) = (stored(), Storage::get_item(BASE_KEY).unwrap_or_default());
    let round = apart(move || exchange(now, id)).await;
    let (mut again, mut keys) = (round.again, Vec::new());
    if let Some(shared) = round.shared {
        let meanwhile;
        (keys, meanwhile) = settle(shared).await;
        if meanwhile {
            again = Some(again.map_or(SETTLE, |wait| wait.min(SETTLE)));
        }
    }
    if round.learnt {
        keys.push("learning".to_owned());
    }
    let now = stored();
    let seen = blocking(move || mark(&now)).await.unwrap_or(0);
    *pace() = Pace {
        at: Some(Instant::now() + again.unwrap_or(EVERY)),
        for_change: false,
        seen,
    };
    let kept = {
        let mut link = link();
        link.running = false;
        link.problem = round.problem;
        if link.problem.is_empty() {
            link.last = now_ms();
        }
        // Turned off while it ran.
        (!link.storage.is_empty()).then(|| link.config())
    };
    if let Some(config) = kept {
        blocking(move || save_config(&config)).await;
    }
    keys
}

/// What an exchange with the folder came to.
#[derive(Default)]
struct Round {
    /// When to sync again, if soon.
    again: Option<Duration>,
    /// What went wrong, if anything.
    problem: String,
    /// Something was learnt elsewhere.
    learnt: bool,
    /// What the storage is to take in.
    shared: Option<Shared>,
}

/// Merges what is here, [stored] with the base [id] names, with the folder,
/// and takes in what was learnt.
async fn exchange(stored: Stored, id: String) -> Round {
    let failed = |problem: String, again: Option<Duration>| Round {
        problem,
        again,
        ..Round::default()
    };
    let mut secret = read_sealed(&secrets_file()).unwrap_or_default();
    let Some(master) = secret.get("master").and_then(Value::as_str) else {
        return failed(explain("no-key"), None);
    };
    let master = master.to_owned();
    let base = Base::read(&id);
    let taken = snapshots();
    let mut stores = taken.clone();
    let (library, prefs) = documents(&stored, &base);
    stores.insert("library".to_owned(), library);
    stores.insert("prefs".to_owned(), prefs);
    let tidy = now_ms() - link().tidied > 86_400_000;
    let index = index_file();
    let folders = folders();
    let mut signed_again = false;
    let mut done = loop {
        let remote = match remote_now(&mut secret, signed_again).await {
            Ok(remote) => remote,
            Err(problem) => return failed(problem, None),
        };
        let done = sync_folder::run(Run {
            remote,
            master: &master,
            stores: &stores,
            folders: &folders,
            index: Some(&index),
            tidy,
        })
        .await;
        match done {
            Ok(done) => break done,
            // A token can be turned away before it ran out.
            Err(f) if f.code == "auth" && !signed_again && secret.contains_key("refresh") => {
                signed_again = true;
            }
            Err(f) => {
                crate::app_warn!("Learning sync failed: {} {}", f.code, f.message);
                return failed(explain(f.code), (f.code == "busy").then_some(RETRY));
            }
        }
    };
    if tidy {
        link().tidied = now_ms();
    }
    let (learnt, meanwhile) = absorb(&done.stores, &taken);
    crate::app_info!(
        "Learning sync: {} sent, {} fetched, {} removed{}",
        done.sent,
        done.fetched,
        done.removed,
        if done.wrote { ", folder written" } else { "" }
    );
    let mut merged = |kind: &str| done.stores[kind]["doc"].take();
    Round {
        again: (done.more.then_some(MORE)).or(meanwhile.then_some(SETTLE)),
        problem: String::new(),
        learnt,
        shared: Some(Shared {
            library: merged("library"),
            prefs: merged("prefs"),
            stored,
            base,
        }),
    }
}

/// A cheap mark of what is shared, to see that something changed.
fn mark(stored: &Stored) -> u64 {
    let mut mark = DefaultHasher::new();
    stored.hash(&mut mark);
    for (_, folder, file) in STORES {
        let meta = std::fs::metadata(root().join(folder).join(file)).ok();
        let saved = meta.map(|m| (m.modified().ok(), m.len()));
        saved.hash(&mut mark);
    }
    mark.finish()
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

    /// Waits until a sync is due (soon after start, a while after a change,
    /// and on a slow timer) and makes it, until one changed storage entries:
    /// these, to be read again. None once sync is off.
    pub async fn next() -> Vec<String> {
        while !link().storage.is_empty() {
            let _ = http::runtime().spawn(wait()).await;
            let now = stored();
            let mark = blocking(move || mark(&now)).await.unwrap_or(0);
            {
                let mut pace = pace();
                if pace.for_change && pace.seen == mark {
                    pace.for_change = false;
                    pace.at = Some(Instant::now() + EVERY);
                    continue;
                }
            }
            let keys = sync().await;
            if !keys.is_empty() {
                return keys;
            }
        }
        Vec::new()
    }

    /// Whether something was changed here since the last sync.
    pub async fn unsent() -> bool {
        crate::learning_review::flush_schedule();
        if link().storage.is_empty() {
            return false;
        }
        let now = stored();
        let mark = blocking(move || mark(&now)).await;
        mark.is_some_and(|mark| pace().seen != mark)
    }

    /// Something the devices share was put in storage.
    pub fn touched() {
        touched();
    }

    /// Sends what changed now, for the app goes out of sight.
    pub fn flush() {
        crate::learning_review::flush_schedule();
        HURRY.store(true, Ordering::SeqCst);
        touched();
    }

    /// Sets sync up with a WebDAV folder under `password` and syncs; the
    /// storage entries that changed.
    pub async fn connect(
        service: String,
        url: String,
        user: String,
        dav_password: String,
        password: String,
    ) -> Result<Vec<String>, String> {
        let on = Link {
            loaded: true,
            storage: "webdav".to_owned(),
            service,
            url: url.trim().to_owned(),
            user: user.trim().to_owned(),
            ..Link::default()
        };
        let remote =
            json!({"kind": on.storage, "url": on.url, "user": on.user, "password": dav_password});
        let secret = Map::from_iter([("password".to_owned(), dav_password.into())]);
        turn_on(&remote, secret, password, on).await
    }

    /// The services with a sign-in this copy can use: `googledrive`,
    /// `onedrive`, `dropbox`.
    pub fn clouds() -> Vec<String> {
        let usable = CLOUDS.iter().filter(|cloud| client_of(cloud).is_some());
        usable.map(|cloud| cloud.kind.to_owned()).collect()
    }

    /// Begins the sign-in to `kind`: the page to open.
    /// [`Self::connect_cloud`] takes it from there.
    pub fn sign_in_page(kind: String) -> Result<String, String> {
        Self::cancel_sign_in();
        let started = Cloud::named(&kind).and_then(|cloud| {
            let client = client_of(cloud)?;
            let (sign_in, page) = cloud.start(&client)?;
            let stop = Arc::new(AtomicBool::new(false));
            Some((
                page,
                Signing {
                    cloud,
                    client,
                    sign_in,
                    stop,
                },
            ))
        });
        let (page, signing) =
            started.ok_or_else(|| message("{0} sign-in failed", &[name_of(&kind)]))?;
        *STOP.lock().expect("lock poisoned by a panic") = Some(signing.stop.clone());
        *SIGNING.lock().expect("lock poisoned by a panic") = Some(signing);
        Ok(page)
    }

    /// Stops waiting for the sign-in's page.
    pub fn cancel_sign_in() {
        SIGNING.lock().expect("lock poisoned by a panic").take();
        if let Some(stop) = STOP.lock().expect("lock poisoned by a panic").take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Waits for the sign-in begun with [`Self::sign_in_page`], sets sync up
    /// under `password` and syncs; the storage entries that changed.
    /// `pages` are what the browser is told when it comes back: the title
    /// and line of success, then of failure.
    pub async fn connect_cloud(
        password: String,
        pages: Vec<String>,
    ) -> Result<Vec<String>, String> {
        let signing = SIGNING.lock().expect("lock poisoned by a panic").take();
        let Some(Signing {
            cloud,
            client,
            sign_in,
            stop,
        }) = signing
        else {
            return Err(message("Sign-in canceled", &[]));
        };
        let hold = SignInHold::new();
        let got = http::runtime().spawn(async move {
            let _hold = hold;
            let from = cloud.tokens();
            sign_in.finish(from, &client, pages, stop).await
        });
        let got = got.await.unwrap_or(Err(SignInFailure::Canceled));
        let tokens = got.map_err(|e| {
            crate::app_warn!("Signing in to {} failed: {e:?}", cloud.kind);
            explain_sign_in(cloud.kind, &e)
        })?;
        let on = Link {
            loaded: true,
            storage: cloud.kind.to_owned(),
            service: cloud.kind.to_owned(),
            ..Link::default()
        };
        let remote = json!({"kind": cloud.kind, "token": tokens.access});
        let mut secret = Map::new();
        keep_tokens(&mut secret, tokens);
        turn_on(&remote, secret, password, on).await
    }

    /// Syncs now; the storage entries that changed.
    pub async fn sync_now() -> Vec<String> {
        sync().await
    }

    /// Stops syncing on this device; with `everywhere`, takes the synced
    /// copy away from the storage first, which stops it on every device.
    pub async fn disconnect(everywhere: bool) -> Result<(), String> {
        if everywhere {
            apart(|| async {
                let mut secret = read_sealed(&secrets_file()).unwrap_or_default();
                let remote = remote_now(&mut secret, false).await?;
                let wiped = async {
                    for blob in remote.blobs().await? {
                        remote.delete(&format!("blobs/{blob}")).await?;
                    }
                    remote.delete("state.bin").await?;
                    remote.delete("key.json").await
                };
                wiped.await.map_err(|e| explain(e.code()))
            })
            .await?;
        }
        *link() = Link {
            loaded: true,
            ..Link::default()
        };
        for file in [secrets_file(), config_file(), index_file(), base_file()] {
            let _ = std::fs::remove_file(file);
        }
        Storage::remove_item(BASE_KEY);
        Self::flush();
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

    /// The three settings files as the Flutter app writes them untouched.
    const FLUTTER_DEFAULTS: [(&str, &str); 3] = [
        (
            "player",
            include_str!("../testdata/flutter-defaults/player_settings.json"),
        ),
        (
            "appearance",
            include_str!("../testdata/flutter-defaults/appearance.json"),
        ),
        (
            "preferences",
            include_str!("../testdata/flutter-defaults/preferences.json"),
        ),
    ];

    #[test]
    fn the_shared_settings_are_the_flutter_apps_with_its_values() {
        let ours = synced_storage::settings_since(&Stored::new(), &Value::Null, &SHELL);
        let mut theirs = Map::new();
        for (section, text) in FLUTTER_DEFAULTS {
            let file: Map<String, Value> = serde_json::from_str(text).unwrap();
            theirs.extend(file.into_iter().map(|(k, v)| (format!("{section}.{k}"), v)));
        }
        // The one setting the Flutter app never had.
        theirs.insert("preferences.exploreCustomSubs".into(), json!([]));
        for (name, value) in &ours {
            let theirs = theirs
                .get(name)
                .unwrap_or_else(|| panic!("{name} is not theirs"));
            let same = theirs == value || (theirs.is_number() && theirs.as_f64() == value.as_f64());
            // A preset is kept with its own form of the same defaults.
            assert!(
                same || name == "preferences.translation",
                "{name}: {theirs} {value}"
            );
        }
        // Their untouched settings change nothing here, and none of them
        // counts as changed here once taken in.
        let values = theirs
            .into_iter()
            .map(|(name, v)| (name, json!({"at": 5, "v": v})));
        let doc = json!({"values": values.collect::<Map<_, _>>()});
        let writes = synced_storage::take_settings(&Stored::new(), &doc, &SHELL);
        assert_eq!(writes, []);
        let again = synced_storage::settings_since(&Stored::new(), &doc, &SHELL);
        for (name, value) in again {
            assert_eq!(doc["values"][&name]["v"], value, "{name}");
        }
    }

    #[test]
    fn what_changed_while_a_sync_ran_is_not_lost() {
        let kept = |ids: &[&str]| {
            let list: Vec<Value> = ids.iter().map(|id| json!({"id": id, "name": id})).collect();
            Stored::from([("follows".to_owned(), Value::Array(list).to_string())])
        };
        let before = kept(&["a", "b"]);
        let (library, prefs) = documents(&before, &Base::default());
        let elsewhere = json!({"current": {"channels": [{"id": "c", "name": "c"}]}, "now": 5});
        let shared = Shared {
            library: shared_sync::library(&library, &elsewhere).doc,
            prefs: shared_sync::prefs(&prefs, &Value::Null).doc,
            stored: before.clone(),
            base: Base {
                library: shared_sync::library(&library, &Value::Null).doc,
                prefs: Value::Null,
            },
        };
        let follows = |(writes, _): (Vec<(String, String)>, Base)| -> Vec<String> {
            let (_, text) = writes.into_iter().find(|(k, _)| k == "follows").unwrap();
            let list: Vec<Value> = serde_json::from_str(&text).unwrap();
            let ids = list.iter().map(|c| c["id"].as_str().unwrap().to_owned());
            ids.collect()
        };
        assert_eq!(follows(shared.take(&before)), ["c", "a", "b"]);
        // Unfollowed and followed meanwhile.
        assert_eq!(follows(shared.take(&kept(&["d", "b"]))), ["c", "d", "b"]);
    }

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("lumtub-sync-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_devices_own_choices_stay_when_the_learning_is_taken_in() {
        let dir = folder("keep");
        let mut s = State::default();
        let study = dir.join("study.json");
        std::fs::write(&study, r#"{"unitSeconds": 90, "videos": {}}"#).unwrap();
        let video = json!({"unitStart": 0, "step": 1, "at": "2026-12-01T00:00:00.000Z"});
        let doc = json!({"unitSeconds": 180, "videos": {"x": video}});
        keep("study", study.clone(), &doc, &mut s).unwrap();
        let kept = Value::Object(read_object(&study));
        assert_eq!(kept, json!({"unitSeconds": 90, "videos": {"x": video}}));

        let choices = dir.join("learning.json");
        std::fs::write(&choices, r#"{"trial": {"taken": 3}, "pinyin": true}"#).unwrap();
        let doc = json!({"pinyin": false, "license": "code", "changed": 7});
        keep("settings", choices.clone(), &doc, &mut s).unwrap();
        let kept = Value::Object(read_object(&choices));
        // The pack's code waits there until the next start takes it in.
        let taken = json!({
            "trial": {"taken": 3}, "pinyin": false, "settingsChanged": 7, "license": "code"
        });
        assert_eq!(kept, taken);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_word_reviewed_elsewhere_gets_the_state_its_log_leads_to() {
        let file = folder("replay").join("review.json");
        let row = |t: i64| json!({"k": "en:cat", "t": t, "g": 3, "v": "fsrs7", "type": "review"});
        let doc = json!({"version": 2, "words": {}, "revlog": [row(1000), row(86_400_500)]});
        let mut s = State::default();
        keep("review", file.clone(), &doc, &mut s).unwrap();
        let state = s.schedule.of("en:cat").unwrap();
        assert_eq!((state.reps, state.last), (2, 86_400_500));
        let kept = Schedule::open(&file, "here").of("en:cat").unwrap();
        assert_eq!((kept.reps, kept.last), (2, 86_400_500));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
