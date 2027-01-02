//! Downloads with yt-dlp, kept in the Flutter app's own list
//! (`downloads.json` in its data folder, lib/downloads/download_manager.dart)
//! so both apps show and continue the same downloads. Picture and sound
//! come as two files that the core joins (`lumtub_downloads::join`), as the
//! Flutter app does; audio alone is one file. The download dialog's
//! choices lock the streams and the container (`selection`). Lives are
//! recorded (crate::recording), up to [MAX_RECORDINGS] besides the
//! downloads. Subtitles picked in the dialog are the Flutter app's for
//! now: such tasks are listed but not started here.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use lumtub_net::http;
use lumtub_platform::process_tree;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

use crate::search::is_video_id;
use crate::youtube::{message, plain};
use crate::{download_choice, download_extras, proxy, recording, ytdlp};

/// Lives recorded at once (`DownloadManager.maxRecordings`).
const MAX_RECORDINGS: usize = 3;
/// At most this many run at once (`DownloadManager.maxConcurrentLimit`).
const MAX_CONCURRENT: usize = 5;
const DEFAULT_CONCURRENT: usize = 2;
/// The most tasks the list keeps, and the longest list file read.
const MAX_TASKS: usize = 2000;
const MAX_FILE: u64 = 16 * 1024 * 1024;
/// The longest line of yt-dlp's output read.
const MAX_LINE: usize = 64 * 1024;
/// The longest a stopped download is waited for to end.
const STOP_WAIT: Duration = Duration::from_secs(10);
/// How often a running download looks whether it was stopped.
const STOP_CHECK: Duration = Duration::from_millis(250);
/// yt-dlp's progress lines and the line naming each finished file
/// (`DownloadProgress.progressTemplate`, `filePrint`).
const PROGRESS: &str = "download:lumtub|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s";
const FILE_PREFIX: &str = "lumtub-file|";
/// What each stream of a joined download is called, and a single file.
const JOINED_PART: &str = "%(title).80B [%(id)s].f%(format_id)s.%(ext)s";
const SINGLE: &str = "%(title).80B [%(id)s].%(ext)s";

/// A download that ended since the app last asked, for the toast
/// "Downloaded: {title}" with its "Show in folder".
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct FinishedDownload {
    pub title: String,
    /// The finished file.
    pub file: String,
}

/// The most finished downloads kept for the toast.
const MAX_FINISHED: usize = 20;

/// A download as the Downloads page shows it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DownloadItem {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub thumbnail: String,
    /// `best`, `p1080`, `p720` or `audio` (`DownloadQuality`).
    pub quality: String,
    /// `queued`, `downloading`, `paused`, `done`, `failed` or `cancelled`.
    pub status: String,
    /// The finished file; none before.
    pub file: Option<String>,
    /// The formats a dialog chose, as it named them.
    pub label: Option<String>,
    /// The finished file's size.
    pub size: Option<f64>,
    /// Why it failed, to show.
    pub error: Option<String>,
    /// Bytes so far of the stream downloading, and of all of it when known.
    pub downloaded: f64,
    pub total: Option<f64>,
    /// A live recorded as it goes, and whether its recording is being
    /// stopped and saved.
    pub live: bool,
    pub saving: bool,
    /// Bytes a second, and seconds left, while downloading.
    pub speed: Option<f64>,
    pub eta: Option<f64>,
}

/// Where downloads go, as Settings says it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DownloadPlace {
    pub text: String,
    pub can_change: bool,
}

/// The Downloads page's list and where files go.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DownloadList {
    pub directory: String,
    /// How many run at once.
    pub concurrent: f64,
    pub items: Vec<DownloadItem>,
}

/// One task: its saved form, kept whole so the Flutter app's fields stay,
/// and what is known while it runs.
struct Task {
    saved: Map<String, Value>,
    downloaded: f64,
    total: Option<f64>,
    speed: Option<f64>,
    eta: Option<f64>,
    stop: Option<Arc<AtomicBool>>,
    /// The finished file's size, read once.
    size: std::sync::OnceLock<Option<f64>>,
}

impl Task {
    fn text(&self, key: &str) -> Option<&str> {
        self.saved.get(key).and_then(Value::as_str)
    }

    fn item(&self, key: &str) -> String {
        self.saved
            .get("item")
            .and_then(|i| i.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    fn id(&self) -> String {
        self.item("id")
    }

    fn status(&self) -> &str {
        self.text("status").unwrap_or("queued")
    }

    fn set(&mut self, key: &str, value: Option<&str>) {
        match value {
            Some(value) => self.saved.insert(key.to_owned(), json!(value)),
            None => self.saved.remove(key),
        };
    }

    /// Whether it records a live.
    fn live(&self) -> bool {
        self.saved["item"]
            .get("live_status")
            .and_then(Value::as_str)
            == Some("is_live")
    }

    fn size(&self) -> Option<f64> {
        if self.status() != "done" {
            return None;
        }
        *self.size.get_or_init(|| {
            let file = std::fs::metadata(self.text("file")?).ok()?;
            Some(file.len() as f64)
        })
    }

    fn shown(&self) -> DownloadItem {
        let id = self.id();
        DownloadItem {
            thumbnail: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
            id,
            title: self.item("title"),
            channel: self.item("channel"),
            quality: self.text("quality").unwrap_or("best").to_owned(),
            live: self.live(),
            saving: self.live() && self.stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst)),
            status: self.status().to_owned(),
            file: self.text("file").map(str::to_owned),
            label: self.saved.get("selection").and_then(format_label),
            size: self.size(),
            error: self.text("error").map(str::to_owned),
            downloaded: self.downloaded,
            total: self.total,
            speed: self.speed,
            eta: self.eta,
        }
    }
}

/// The formats a download's [selection] locked, as `VP9 · 1080p · MP4`
/// (`DownloadSelection.label`).
fn format_label(selection: &Value) -> Option<String> {
    let text = |key: &str| selection.get(key).and_then(Value::as_str);
    if let Some(label) = text("label") {
        return Some(label.to_owned());
    }
    if selection.get("audioOnly").and_then(Value::as_bool) == Some(true) {
        return Some("Audio only".to_owned());
    }
    let codec = match text("codec")? {
        "av1" => "AV1",
        "vp9" => "VP9",
        "h264" => "H.264",
        _ => "VP8",
    };
    let container = match text("container")? {
        "webm" => "WebM",
        "mkv" => "MKV",
        _ => "MP4",
    };
    let height = selection.get("height").and_then(Value::as_u64)?;
    Some(format!("{codec} \u{b7} {height}p \u{b7} {container}"))
}

#[derive(Default)]
struct State {
    loaded: bool,
    /// The list file's other fields (the dialog's defaults), kept.
    rest: Map<String, Value>,
    directory: String,
    concurrent: usize,
    tasks: Vec<Task>,
    /// The downloads that ended since [Downloads::take_finished].
    finished: Vec<FinishedDownload>,
    /// The tasks whose run has not ended, and for one cancelled or deleted
    /// meanwhile the folder to clear of its files once it has.
    running: std::collections::HashMap<String, Option<PathBuf>>,
    /// What the service that keeps the app awake shows, and since when.
    #[cfg(target_os = "android")]
    told: Option<(Ongoing, std::time::Instant)>,
}

/// What Android's notification says of the downloads running
/// (DownloadService.java).
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone, Default, PartialEq)]
struct Ongoing {
    count: i32,
    /// The one that runs alone.
    title: String,
    /// How much is done; -1: unknown, as for a recording.
    percent: i32,
}

#[cfg(any(target_os = "android", test))]
impl Ongoing {
    fn of(tasks: &[Task]) -> Ongoing {
        let mut ongoing = Ongoing::default();
        let (mut done, mut total) = (0.0, Some(0.0));
        for task in tasks.iter().filter(|task| task.stop.is_some()) {
            ongoing.count += 1;
            ongoing.title = task.item("title");
            done += task.downloaded;
            total = total.zip(task.total).map(|(all, one)| all + one);
        }
        if ongoing.count != 1 {
            ongoing.title.clear();
        }
        ongoing.percent = match total {
            Some(total) if total > 0.0 => (done * 100.0 / total).clamp(0.0, 100.0) as i32,
            _ => -1,
        };
        ongoing
    }
}

/// Keeps the app awake while downloads run, and shows how far they are: a
/// new percentage at most once a second.
#[cfg(target_os = "android")]
fn keep_awake(state: &mut State) {
    let now = Ongoing::of(&state.tasks);
    let same = match &state.told {
        None => now.count == 0,
        Some((told, at)) => {
            *told == now
                || (told.count == now.count
                    && told.title == now.title
                    && at.elapsed() < std::time::Duration::from_secs(1))
        }
    };
    if !same {
        crate::android_phone::downloading(now.count, &now.title, now.percent);
        state.told = Some((now, std::time::Instant::now()));
    }
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(Mutex::default)
}

/// The Flutter app's list.
fn list_file() -> Option<PathBuf> {
    ytdlp::app_root().map(|root| root.join("data").join("downloads.json"))
}

/// Where this app kept a list of its own before 0.3.0.
fn early_list_file() -> Option<PathBuf> {
    ytdlp::app_root().map(|root| root.join("downloads.json"))
}

fn read_list(file: &Path) -> Option<Map<String, Value>> {
    let mut text = String::new();
    let opened = std::fs::File::open(file).ok()?;
    std::io::Read::read_to_string(&mut std::io::Read::take(opened, MAX_FILE), &mut text).ok()?;
    serde_json::from_str(&text)
        .inspect_err(|_| set_aside(file))
        .ok()
}

/// Keeps a damaged data file as `<name>.broken`, for it to be recovered,
/// before the next save writes over it.
pub(crate) fn set_aside(file: &Path) {
    let mut broken = file.as_os_str().to_owned();
    broken.push(".broken");
    if std::fs::rename(file, broken).is_ok() {
        crate::app_warn!("a damaged data file was set aside as .broken");
    }
}

/// The tasks saved in [list], then those of [early] whose video it lacks.
fn saved_tasks(
    list: &mut Map<String, Value>,
    early: Option<Map<String, Value>>,
) -> Vec<Map<String, Value>> {
    let tasks = |list: &mut Map<String, Value>| match list.remove("tasks") {
        Some(Value::Array(tasks)) => tasks,
        _ => Vec::new(),
    };
    let id = |task: &Value| task["item"]["id"].as_str().unwrap_or_default().to_owned();
    let mut all = tasks(list);
    if let Some(mut early) = early {
        let known: HashSet<String> = all.iter().map(id).collect();
        all.extend(
            tasks(&mut early)
                .into_iter()
                .filter(|task| !known.contains(&id(task))),
        );
    }
    all.into_iter()
        .filter(|task| is_video_id(&id(task)))
        .filter_map(|task| match task {
            Value::Object(saved) => Some(saved),
            _ => None,
        })
        .take(MAX_TASKS)
        .collect()
}

/// Moves a saved task to [directory], its finished file with it.
fn move_to(saved: &mut Map<String, Value>, directory: &str) {
    let text = |key: &str| saved.get(key).and_then(Value::as_str);
    let file = text("directory")
        .zip(text("file"))
        .and_then(|(was, file)| file.strip_prefix(was))
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("{directory}{rest}"));
    if let Some(file) = file {
        saved.insert("file".into(), json!(file));
    }
    saved.insert("directory".into(), json!(directory));
}

/// Videos/Lumtub in the user's folders (lib/user_folders.dart), else
/// downloads in the data folder.
fn default_directory() -> String {
    let name = if cfg!(target_os = "macos") {
        "Movies"
    } else {
        "Videos"
    };
    match user_folder("VIDEOS", name) {
        Some(videos) => Path::new(&videos)
            .join("Lumtub")
            .to_string_lossy()
            .into_owned(),
        None => ytdlp::app_root()
            .map(|root| root.join("data").join("downloads"))
            .map(|folder| folder.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// The user's folder of [kind] (`VIDEOS`, `PICTURES`): on Windows
/// [name] in the profile, elsewhere XDG_[kind]_DIR from user-dirs.dirs,
/// else [name] in the home folder (lib/user_folders.dart).
pub(crate) fn user_folder(kind: &str, name: &str) -> Option<String> {
    let var = |key: &str| std::env::var(key).ok().filter(|v| !v.trim().is_empty());
    // Android's shared folders are reached through MediaStore, not paths.
    if cfg!(target_os = "android") {
        return None;
    }
    // iOS: [name] in the app's Documents, which the Files app shows; the
    // app may write nowhere else in its container that it shows.
    if cfg!(target_os = "ios") {
        return var("HOME").map(|home| format!("{home}/Documents/{name}"));
    }
    if cfg!(windows) {
        return var("USERPROFILE").map(|home| format!("{home}\\{name}"));
    }
    var("HOME").map(|home| {
        let config = var("XDG_CONFIG_HOME").unwrap_or_else(|| format!("{home}/.config"));
        std::fs::read_to_string(format!("{config}/user-dirs.dirs"))
            .ok()
            .and_then(|file| xdg_dir(&file, kind, &home))
            .unwrap_or_else(|| format!("{home}/{name}"))
    })
}

/// XDG_[kind]_DIR from user-dirs.dirs, `$HOME` filled in; none when it is
/// not there, not absolute or the home folder itself.
fn xdg_dir(file: &str, kind: &str, home: &str) -> Option<String> {
    let key = format!("XDG_{kind}_DIR=\"");
    let line = file.lines().find_map(|l| l.strip_prefix(key.as_str()))?;
    let path = line.split('"').next()?.replacen("$HOME", home, 1);
    let path = path.trim_end_matches('/');
    (path.starts_with('/') && path != home).then(|| path.to_owned())
}

/// Where new downloads go now.
pub(crate) fn directory() -> String {
    ready().directory.clone()
}

/// The list, read and its queued tasks started the first time.
fn ready() -> MutexGuard<'static, State> {
    let mut state = state().lock().expect("lock poisoned by a panic");
    if !state.loaded {
        load(&mut state);
        pump(&mut state);
    }
    state
}

/// The file of video [id]'s finished download; it may be gone since.
pub(crate) fn finished_file(id: &str) -> Option<PathBuf> {
    let state = ready();
    let task = state.tasks.iter().find(|t| t.id() == id)?;
    let file = task.text("file").filter(|_| task.status() == "done")?;
    Some(PathBuf::from(file))
}

/// Deletes what task [id] left in [folder]: now, or once its run has ended.
fn wipe(state: &mut State, id: &str, folder: PathBuf) {
    match state.running.get_mut(id) {
        Some(slot) => *slot = Some(folder),
        None => {
            let id = id.to_owned();
            http::runtime().spawn_blocking(move || delete_files(&folder, &id));
        }
    }
}

/// Whether a video listed with [status] may be queued anew: one that failed
/// or was cancelled, or whose finished [file] is gone.
fn replaceable(status: &str, file: Option<&str>) -> bool {
    match status {
        "failed" | "cancelled" => true,
        "done" => !file.is_some_and(|f| Path::new(f).exists()),
        _ => false,
    }
}

/// Deletes every file Lumtub wrote for video [id] in [folder]: the video,
/// partial data, the offline info and the subtitles, which all carry its
/// id in their name (`_deleteFiles`).
fn delete_files(folder: &Path, id: &str) {
    let named = format!("[{id}]");
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().contains(&named)
            && entry.file_type().is_ok_and(|t| t.is_file());
        // One still in use is left for the user.
        if ours {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether a download or recording runs now.
pub(crate) fn working() -> bool {
    let state = state().lock().expect("lock poisoned by a panic");
    state.tasks.iter().any(|t| t.stop.is_some())
}

/// Reads the list once; a task left downloading by the last run is queued.
fn load(state: &mut State) {
    if state.loaded {
        return;
    }
    state.loaded = true;
    state.concurrent = DEFAULT_CONCURRENT;
    state.directory = default_directory();
    // The Files app lists an app's folder only once it holds something, so
    // it is there before the first download.
    if cfg!(target_os = "ios")
        && let Err(e) = std::fs::create_dir_all(&state.directory)
    {
        crate::app_warn!("Could not create the downloads folder: {}", e.kind());
    }
    // Off the caller's thread; it takes the lock once this is done.
    #[cfg(target_os = "android")]
    http::runtime().spawn(async {
        adopt_shared_folder(false).await;
    });
    let early_file = early_list_file();
    let early = early_file.as_deref().and_then(read_list);
    let merges = early.is_some();
    let (mut data, early) = match (list_file().as_deref().and_then(read_list), early) {
        (Some(data), early) => (data, early),
        (None, Some(data)) => (data, None),
        (None, None) => return,
    };
    // On iOS the folder is the app's own, in a container whose path changes
    // when the app is updated.
    let moves = cfg!(target_os = "ios");
    if let Some(directory) = data
        .get("directory")
        .and_then(Value::as_str)
        .filter(|d| !d.is_empty() && !moves)
    {
        state.directory = directory.to_owned();
    }
    if let Some(concurrent) = data.get("concurrent").and_then(Value::as_u64) {
        state.concurrent = (concurrent as usize).clamp(1, MAX_CONCURRENT);
    }
    for mut saved in saved_tasks(&mut data, early) {
        if moves {
            move_to(&mut saved, &state.directory);
        }
        let mut task = Task {
            saved,
            downloaded: 0.0,
            total: None,
            speed: None,
            eta: None,
            stop: None,
            size: Default::default(),
        };
        if task.status() == "downloading" {
            task.set("status", Some("queued"));
        }
        state.tasks.push(task);
    }
    data.remove("directory");
    data.remove("concurrent");
    state.rest = data;
    if merges
        && save(state)
        && let Some(early) = early_file
    {
        let _ = std::fs::remove_file(early);
    }
}

/// Writes the list beside and renames it over the old one; whether it is
/// saved.
fn save(state: &State) -> bool {
    let Some(file) = list_file() else {
        return false;
    };
    let mut data = state.rest.clone();
    data.insert("directory".into(), json!(state.directory));
    data.insert("concurrent".into(), json!(state.concurrent));
    data.insert(
        "tasks".into(),
        Value::Array(
            state
                .tasks
                .iter()
                .map(|t| Value::Object(t.saved.clone()))
                .collect(),
        ),
    );
    let part = file.with_extension("json.part");
    let written = std::fs::create_dir_all(file.parent().unwrap_or(Path::new("")))
        .and_then(|()| std::fs::write(&part, Value::Object(data).to_string()))
        .and_then(|()| std::fs::rename(&part, &file));
    if let Err(e) = &written {
        crate::app_warn!("downloads: the list could not be saved: {e}");
    }
    written.is_ok()
}

/// Starts queued tasks while fewer than the limit run.
fn pump(state: &mut State) {
    let running = |live: bool| {
        state
            .tasks
            .iter()
            .filter(|t| t.stop.is_some() && t.live() == live)
            .count()
    };
    let mut free = state.concurrent.saturating_sub(running(false));
    let mut free_live = MAX_RECORDINGS.saturating_sub(running(true));
    // New ones are listed first: the oldest starts first.
    for task in state.tasks.iter_mut().rev() {
        if task.status() != "queued" || state.running.contains_key(&task.id()) {
            continue;
        }
        let room = if task.live() {
            &mut free_live
        } else {
            &mut free
        };
        if *room == 0 {
            continue;
        }
        *room -= 1;
        state.running.insert(task.id(), None);
        let stop = Arc::new(AtomicBool::new(false));
        task.stop = Some(Arc::clone(&stop));
        task.set("status", Some("downloading"));
        task.set("error", None);
        let (id, saved) = (task.id(), task.saved.clone());
        crate::app_info!("Downloading {id}");
        http::runtime().spawn(async move {
            #[cfg(target_os = "android")]
            let saved = begin_in_shared_folder(&id, saved).await;
            let result =
                if saved["item"].get("live_status").and_then(Value::as_str) == Some("is_live") {
                    let stem = saved
                        .get("file")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    recording::run(
                        &id,
                        &stem,
                        saved["item"]["title"].as_str().unwrap_or_default(),
                        &stop,
                        |bytes, speed| recorded(&id, bytes, speed),
                        || downloading(&id),
                    )
                    .await
                } else {
                    crate::account::download(&id, |cookies| run(&id, &saved, &stop, cookies)).await
                };
            finished(&id, result);
        });
    }
    #[cfg(target_os = "android")]
    keep_awake(state);
}

/// Android's downloads go to the public Download/Lumtub once the app may
/// write there; asked for only with [ask].
#[cfg(target_os = "android")]
async fn adopt_shared_folder(ask: bool) -> Option<String> {
    let shared = crate::android_phone::shared_downloads(ask).await?;
    let mut state = state().lock().expect("lock poisoned by a panic");
    if state.directory != shared {
        state.directory.clone_from(&shared);
        save(&state);
    }
    Some(shared)
}

#[cfg(target_os = "android")]
async fn pick_directory() -> Result<Option<String>, String> {
    crate::youtube::on_core(async { Ok(adopt_shared_folder(true).await) }).await
}

#[cfg(not(target_os = "android"))]
async fn pick_directory() -> Result<Option<String>, String> {
    if cfg!(target_os = "ios") {
        return Ok(None);
    }
    let Some(folder) = nsh_core::file_dialog::FileDialog::new()
        .open_folder()
        .await?
    else {
        return Ok(None);
    };
    let folder = folder.to_string_lossy().into_owned();
    let mut state = state().lock().expect("lock poisoned by a panic");
    load(&mut state);
    state.directory.clone_from(&folder);
    save(&state);
    Ok(Some(folder))
}

/// Before [id] runs: a task not begun in the app's own folder moves to the
/// public one.
#[cfg(target_os = "android")]
async fn begin_in_shared_folder(id: &str, mut saved: Map<String, Value>) -> Map<String, Value> {
    let shared = adopt_shared_folder(true).await;
    // A recording's file is named before it runs.
    let started = saved.contains_key("started") || saved.contains_key("file");
    let current = saved
        .get("directory")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let folder = lumtub_platform::folders::download_folder(
        current,
        &default_directory(),
        shared.as_deref(),
        started,
    )
    .to_owned();
    saved.insert("directory".into(), json!(folder));
    saved.insert("started".into(), json!(true));
    let mut state = state().lock().expect("lock poisoned by a panic");
    if let Some(task) = state.tasks.iter_mut().find(|t| t.id() == id) {
        task.saved.insert("directory".into(), json!(folder));
        task.saved.insert("started".into(), json!(true));
        save(&state);
    }
    saved
}

/// Records how [id]'s run ended and starts the next; a run paused or
/// cancelled meanwhile keeps that state.
fn finished(id: &str, result: Result<String, String>) {
    #[cfg(target_os = "android")]
    let file = result.as_ref().ok().cloned();
    let mut guard = state().lock().expect("lock poisoned by a panic");
    let state = &mut *guard;
    let wiped = state.running.remove(id).flatten();
    if let Some(task) = state.tasks.iter_mut().find(|t| t.id() == id) {
        task.stop = None;
        task.speed = None;
        task.eta = None;
        if task.status() == "downloading" {
            match result {
                Ok(file) => {
                    crate::app_info!("Downloaded {id}");
                    task.set("status", Some("done"));
                    task.set("file", Some(&file));
                    if state.finished.len() < MAX_FINISHED {
                        state.finished.push(FinishedDownload {
                            title: task.item("title"),
                            file: file.clone(),
                        });
                    }
                    if task.live() {
                        // Played from the file now, not as the live it was.
                        if let Some(Value::Object(item)) = task.saved.get_mut("item") {
                            item.insert("live_status".into(), json!("was_live"));
                        }
                        sidecar(task, &file);
                    }
                }
                Err(error) => {
                    crate::app_warn!("Download failed: {id}: {}", plain(&error));
                    task.set("status", Some("failed"));
                    task.set("error", Some(&plain(&error)));
                }
            }
        }
    }
    // Before a new run of the same video can start.
    if let Some(folder) = wiped {
        delete_files(&folder, id);
    }
    pump(state);
    save(state);
    #[cfg(target_os = "android")]
    {
        drop(guard);
        if let Some(file) = file {
            crate::android_phone::scan_file(&file);
        }
    }
}

/// Whether task [id] still runs, not paused or cancelled.
fn downloading(id: &str) -> bool {
    let state = state().lock().expect("lock poisoned by a panic");
    state
        .tasks
        .iter()
        .any(|t| t.id() == id && t.status() == "downloading")
}

/// A recording's bytes so far and speed.
fn recorded(id: &str, bytes: f64, speed: Option<f64>) {
    let mut state = state().lock().expect("lock poisoned by a panic");
    if let Some(task) = state.tasks.iter_mut().find(|t| t.id() == id) {
        (task.downloaded, task.speed) = (bytes, speed);
    }
    #[cfg(target_os = "android")]
    keep_awake(&mut state);
}

/// The offline info beside a recording's file, which tells players it was
/// a live (`_finishRecording`).
fn sidecar(task: &Task, file: &str) {
    let path = std::path::Path::new(file).with_extension("info.json");
    let info = json!({"id": task.id(), "title": task.item("title"), "channel": task.item("channel"), "webpage_url": task.item("url"), "was_live": true});
    if let Err(e) = std::fs::write(&path, info.to_string()) {
        crate::app_warn!(
            "downloads: the offline info of {} could not be saved: {e}",
            task.id()
        );
    }
}

fn progress(id: &str, line: &str) {
    let Some(parts) = parse_progress(line) else {
        return;
    };
    let mut state = state().lock().expect("lock poisoned by a panic");
    if let Some(task) = state.tasks.iter_mut().find(|t| t.id() == id) {
        (task.downloaded, task.total, task.speed, task.eta) = parts;
    }
    #[cfg(target_os = "android")]
    keep_awake(&mut state);
}

type Progress = (f64, Option<f64>, Option<f64>, Option<f64>);

/// A progress line of [PROGRESS]: bytes, total (or its estimate), speed
/// and seconds left.
fn parse_progress(line: &str) -> Option<Progress> {
    let parts: Vec<&str> = line.trim().strip_prefix("lumtub|")?.split('|').collect();
    if parts.len() < 6 {
        return None;
    }
    let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0);
    Some((
        number(parts[1]).unwrap_or(0.0),
        number(parts[2]).or_else(|| number(parts[3])),
        number(parts[4]),
        number(parts[5]),
    ))
}

/// yt-dlp's format for [quality] (`DownloadQuality.format`, `joinFormat`).
fn format(quality: &str) -> (String, bool) {
    let height = match quality {
        "p1080" => "[height<=1080]",
        "p720" => "[height<=720]",
        "audio" => return ("ba[ext=m4a]/ba".to_owned(), false),
        _ => "",
    };
    let video = if height.is_empty() {
        "bv[dynamic_range=SDR]/bv".to_owned()
    } else {
        format!("bv{height}[dynamic_range=SDR]/bv{height}/bv")
    };
    (
        format!("{video},ba[acodec~='^(opus|mp4a|ac-3|ec-3)']/ba[ext=m4a]"),
        true,
    )
}

/// yt-dlp's `--format` for the streams a dialog locked
/// (`DownloadSelection.format`, `joinFormat`), and whether two are joined.
fn chosen(selection: &Value) -> Option<(String, bool)> {
    let field = |key: &str| {
        selection
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let (video, audio) = (field("video"), field("audio"));
    if selection.get("audioOnly").and_then(Value::as_bool) == Some(true) {
        return Some((audio.unwrap_or_else(|| "ba".to_owned()), false));
    }
    match (video?, audio) {
        (video, Some(audio)) => Some((format!("{video},{audio}"), true)),
        (video, None) => Some((video, false)),
    }
}

/// yt-dlp's arguments for a task (`DownloadManager.arguments`).
fn arguments(
    id: &str,
    (format, joins): (String, bool),
    directory: &str,
    tools: &ytdlp::Tools,
    subtitles: Vec<String>,
    cookies: Option<&Path>,
    private: &Path,
) -> Vec<String> {
    let mut args: Vec<String> = [
        "--no-warnings",
        "--newline",
        "--progress",
        "--no-simulate",
        "--no-playlist",
        "--windows-filenames",
        "--extractor-retries",
        "3",
        "--retries",
        "10",
        "--fragment-retries",
        "10",
        "--concurrent-fragments",
        "4",
        "--cache-dir",
    ]
    .map(str::to_owned)
    .into();
    args.push(tools.cache.to_string_lossy().into_owned());
    if let Some(deno) = &tools.deno {
        args.push("--js-runtimes".into());
        args.push(format!("deno:{}", deno.display()));
    }
    args.extend(["--paths".into(), directory.to_owned(), "-o".into()]);
    args.push(if joins { JOINED_PART } else { SINGLE }.to_owned());
    if joins {
        // One set of subtitles for the joined file.
        args.extend(["-o".into(), format!("subtitle:{SINGLE}")]);
    }
    args.extend([
        "--progress-template".into(),
        PROGRESS.into(),
        "--print".into(),
        format!("after_move:{FILE_PREFIX}%(filepath)s"),
        "--write-info-json".into(),
        // It holds the request's cookies: written apart, in a folder of the
        // app's own that is removed after the run.
        "--paths".into(),
        format!("infojson:{}", private.display()),
        "-o".into(),
        "infojson:info".into(),
        "--format".into(),
        format,
        "--fixup".into(),
        "never".into(),
    ]);
    args.extend(subtitles);
    if let Some(cookies) = cookies {
        args.extend(["--cookies".into(), cookies.to_string_lossy().into_owned()]);
    }
    args.extend(["--".into(), format!("https://www.youtube.com/watch?v={id}")]);
    args
}

/// The folder yt-dlp writes a video's full info into; removed when dropped.
struct Private(PathBuf);

impl Private {
    fn new(folder: PathBuf) -> Result<Self, String> {
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(|e| format!("Could not save: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700));
        }
        Ok(Self(folder))
    }

    /// The info yt-dlp wrote here. It holds cookies and stream addresses,
    /// so it is only read; `finish` saves what of it may stay.
    fn info(&self) -> Value {
        std::fs::read_dir(&self.0)
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().ends_with(".json"))
            .and_then(|e| std::fs::read(e.path()).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A joined download's name without the stream's `.f<format>.<ext>`.
fn stem(part: &str) -> Option<&str> {
    let (rest, _ext) = part.rsplit_once('.')?;
    let (stem, format) = rest.rsplit_once(".f")?;
    (!format.is_empty() && !format.contains(['/', '\\', '.'])).then_some(stem)
}

/// Downloads one task, with the browser sign-in's cookies in the file
/// [cookies] when the download goes signed in past a bot check; the
/// finished file's path, or why it failed.
async fn run(
    id: &str,
    saved: &Map<String, Value>,
    stop: &AtomicBool,
    cookies: Option<PathBuf>,
) -> Result<String, String> {
    let quality = saved
        .get("quality")
        .and_then(Value::as_str)
        .unwrap_or("best");
    let directory = saved
        .get("directory")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if directory.is_empty() {
        return Err("No downloads folder.".to_owned());
    }
    std::fs::create_dir_all(directory).map_err(|e| format!("Could not save: {e}"))?;
    let tools = ytdlp::tools().await?;
    let route = proxy::route().await;
    let selection = saved.get("selection");
    let picked = selection
        .and_then(chosen)
        .unwrap_or_else(|| format(quality));
    let joins = picked.1;
    let audio = quality == "audio"
        || selection
            .and_then(|s| s.get("audioOnly"))
            .and_then(Value::as_bool)
            == Some(true);
    let subtitle_args = download_extras::subtitle_arguments(
        audio,
        selection.and_then(|s| s.get("subtitles")).is_some(),
    );
    let container = selection
        .and_then(|s| s.get("container"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let private = Private::new(tools.cache.with_file_name("yt-dlp-info").join(id))?;
    let mut command = tools.command(route.ytdlp.as_deref());
    command
        .args(arguments(
            id,
            picked,
            directory,
            &tools,
            subtitle_args,
            cookies.as_deref(),
            &private.0,
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|_| message("Component installation ran into a problem", &[]))?;
    let tree = ytdlp::Tree(match child.id() {
        Some(pid) => process_tree::lumtub_tree_adopt(pid),
        None => 0,
    });
    if let Some(pid) = child.id() {
        process_tree::lumtub_tree_background(tree.0, pid);
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| message("Component installation ran into a problem", &[]))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| message("Component installation ran into a problem", &[]))?;
    let errors = tokio::spawn(async move {
        let mut errors = Vec::new();
        let _ = (&mut stderr).take(64 * 1024).read_to_end(&mut errors).await;
        errors
    });
    let reader = {
        let id = id.to_owned();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout);
            let mut files = Vec::new();
            let mut line = Vec::new();
            loop {
                line.clear();
                match (&mut lines)
                    .take(MAX_LINE as u64)
                    .read_until(b'\n', &mut line)
                    .await
                {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let text = String::from_utf8_lossy(&line);
                match text.trim().strip_prefix(FILE_PREFIX) {
                    Some(path) => files.push(path.to_owned()),
                    None => progress(&id, &text),
                }
            }
            files
        })
    };
    let reading = async {
        tokio::pin!(reader);
        loop {
            tokio::select! {
                files = &mut reader => return Some(files.unwrap_or_default()),
                () = tokio::time::sleep(STOP_CHECK) => {
                    if stop.load(Ordering::SeqCst) {
                        return None;
                    }
                }
            }
        }
    };
    let Some(files) = reading.await else {
        let _ = child.start_kill();
        // Its files are deleted next, and Windows keeps those a live process
        // holds: the whole tree ends, and yt-dlp is waited for.
        drop(tree);
        let _ = tokio::time::timeout(STOP_WAIT, child.wait()).await;
        return Err(String::new());
    };
    let status = child.wait().await.map_err(|_| message("No answer", &[]))?;
    let errors = errors.await.unwrap_or_default();
    if !status.success() {
        // Marked as yt-dlp's own words, which the page does not show as is.
        return Err(format!("ERROR: {}", ytdlp::reason(&errors)));
    }
    let title = saved
        .get("item")
        .and_then(|i| i.get("title"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let info = private.info();
    drop(private);
    download_extras::finish(id, title, selection, files, joins, &container, stem, info).await
}

/// Stops [task]'s run, if any.
fn halt(task: &mut Task) {
    if let Some(stop) = task.stop.take() {
        stop.store(true, Ordering::SeqCst);
    }
    task.speed = None;
    task.eta = None;
}

/// Pauses or queues again all [tasks] it concerns ([Downloads::pause_all]);
/// whether there was one.
fn set_all(tasks: &mut [Task], pause: bool) -> bool {
    let mut changed = false;
    for task in tasks.iter_mut().filter(|task| !task.live()) {
        match task.status() {
            "queued" | "downloading" if pause => {
                halt(task);
                task.set("status", Some("paused"));
            }
            "paused" if !pause => task.set("status", Some("queued")),
            _ => continue,
        }
        changed = true;
    }
    changed
}

/// Downloads, shared with the Flutter app.
#[module]
pub struct Downloads;

#[module]
impl Downloads {
    /// The list, newest first, and where new downloads go.
    pub fn list() -> DownloadList {
        let state = ready();
        DownloadList {
            directory: state.directory.clone(),
            concurrent: state.concurrent as f64,
            items: state.tasks.iter().map(Task::shown).collect(),
        }
    }

    /// The downloads that ended since this was last called, oldest first,
    /// for the toast that says so.
    pub fn take_finished() -> Vec<FinishedDownload> {
        std::mem::take(&mut state().lock().expect("lock poisoned by a panic").finished)
    }

    /// Adds video [id] at [quality] (`best`, `p1080`, `p720`, `audio`);
    /// false when it is listed already or is not a video.
    pub fn add(id: String, title: String, channel: String, quality: String) -> bool {
        if !matches!(quality.as_str(), "best" | "p1080" | "p720" | "audio") {
            return false;
        }
        queue(&id, &title, &channel, &quality, None)
    }

    /// Adds video [id] as the download dialog chose it: [codec] (`auto`,
    /// `audio` or a codec), [height] and [container] from the streams
    /// `DownloadFormats.read` read, remembered for next time with the
    /// [height] picked; false when they were not read or give nothing.
    pub fn add_chosen(
        id: String,
        title: String,
        channel: String,
        codec: String,
        height: Option<f64>,
        container: String,
        subtitles: String,
    ) -> bool {
        let Some(mut selection) = download_choice::plan_of(&id, &codec, height, &container)
            .as_ref()
            .and_then(download_choice::selection_json)
        else {
            return false;
        };
        let subtitles = serde_json::from_str::<Value>(&subtitles)
            .ok()
            .filter(Value::is_object);
        if let (Some(subtitles), Some(locked)) = (&subtitles, selection.as_object_mut())
            && locked.get("audioOnly").and_then(Value::as_bool) != Some(true)
        {
            let any = ["tracks", "bilingual"].iter().any(|k| {
                subtitles
                    .get(k)
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
            });
            // WebM cannot hold subtitles, so the video is saved as MKV.
            if any && locked.get("container").and_then(Value::as_str) == Some("webm") {
                locked.insert("container".into(), json!("mkv"));
            }
            locked.insert("subtitles".into(), subtitles.clone());
        }
        {
            let mut state = state().lock().expect("lock poisoned by a panic");
            load(&mut state);
            let mut defaults = state
                .rest
                .get("defaults")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            defaults.insert("codec".into(), json!(codec));
            defaults.insert("container".into(), json!(container));
            if let Some(subtitles) = subtitles {
                defaults.insert("subtitles".into(), subtitles);
            }
            match height.filter(|h| h.is_finite() && *h > 0.0) {
                Some(h) => defaults.insert("height".into(), json!(h as u64)),
                None => defaults.remove("height"),
            };
            state
                .rest
                .insert("defaults".into(), Value::Object(defaults));
            save(&state);
        }
        let quality = if codec == "audio" { "audio" } else { "best" };
        queue(&id, &title, &channel, quality, Some(selection))
    }

    /// Records live [id] from now until it ends or is stopped, into a file
    /// named with local time [local_ms]; false when it is listed already.
    pub fn record(id: String, title: String, channel: String, local_ms: f64) -> bool {
        let directory = {
            let mut state = state().lock().expect("lock poisoned by a panic");
            load(&mut state);
            state.directory.clone()
        };
        let stem = Path::new(&directory).join(recording::stem_name(&title, &id, local_ms));
        let live = json!({"live_status": "is_live", "file": stem.to_string_lossy()});
        queue(&id, &title, &channel, "best", Some(live))
    }

    /// What the settings ask of downloads: subtitles in [subtitle_language]
    /// (none when empty) saved beside, automatic captions too when
    /// [auto_subtitles]; SponsorBlock's [sponsor] categories (empty while
    /// it is off) cut out when [cut]; tracks named in interface language
    /// [ui] with [automatic] and [translated] (`{0} (auto-generated)`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_options(
        subtitle_language: String,
        auto_subtitles: bool,
        sponsor: Vec<String>,
        cut: bool,
        ui: String,
        automatic: String,
        translated: String,
    ) {
        download_extras::set_options(download_extras::Options {
            sub_langs: (!subtitle_language.is_empty())
                .then(|| download_extras::sub_langs(&subtitle_language)),
            auto_subs: auto_subtitles,
            sponsor,
            cut,
            ui,
            automatic,
            translated,
        });
    }

    /// The download dialog's last choices.
    pub fn defaults() -> download_choice::DownloadDefaults {
        let mut state = state().lock().expect("lock poisoned by a panic");
        load(&mut state);
        download_choice::defaults_of(state.rest.get("defaults"))
    }

    /// Lets up to [count] videos download at a time (1 to 5); false for
    /// another number.
    pub fn set_concurrent(count: f64) -> bool {
        if !(1.0..=MAX_CONCURRENT as f64).contains(&count) || count.fract() != 0.0 {
            return false;
        }
        let mut state = state().lock().expect("lock poisoned by a panic");
        load(&mut state);
        state.concurrent = count as usize;
        pump(&mut state);
        save(&state);
        true
    }

    /// Shows the system's folder dialog and sends new downloads to the
    /// folder picked; the folder now, none when cancelled. Android asks to
    /// use its Download folder instead; iOS has the app's folder alone.
    pub async fn change_directory() -> Result<Option<String>, String> {
        pick_directory().await
    }

    /// Where downloads go, to read, and whether it can be changed.
    pub fn location() -> DownloadPlace {
        let folder = directory();
        // Android's shared storage, where other apps see the file.
        let shared = cfg!(target_os = "android") && folder.starts_with("/storage/");
        let text = if cfg!(target_os = "ios") {
            message(
                "In the Files app: On My iPad (or iPhone) › Lumtub › Videos › Lumtub",
                &[],
            )
        } else if shared {
            message(
                "{0}\nNew downloads are saved here, where the gallery and file managers see them",
                &[&folder],
            )
        } else if cfg!(target_os = "android") {
            message(
                "Inside Lumtub, where other apps cannot see them; tap to save to the Download folder",
                &[],
            )
        } else {
            message(
                "{0}\nNew downloads are saved here; click to change",
                &[&folder],
            )
        };
        DownloadPlace {
            text,
            can_change: !shared && !cfg!(target_os = "ios"),
        }
    }

    /// Pause, resume (or retry), cancel: [action] on task [id].
    pub fn act(id: String, action: String) -> bool {
        let mut state = state().lock().expect("lock poisoned by a panic");
        load(&mut state);
        let Some(task) = state.tasks.iter_mut().find(|t| t.id() == id) else {
            return false;
        };
        match action.as_str() {
            // "Stop recording and save": the run joins what it recorded.
            "pause" if task.live() && task.status() == "downloading" => {
                if let Some(stop) = &task.stop {
                    stop.store(true, Ordering::SeqCst);
                }
            }
            "pause" if matches!(task.status(), "queued" | "downloading") => {
                halt(task);
                task.set("status", Some("paused"));
            }
            "resume" if matches!(task.status(), "paused" | "failed" | "cancelled") => {
                task.set("status", Some("queued"));
                task.set("error", None);
            }
            "cancel" if matches!(task.status(), "queued" | "downloading" | "paused") => {
                halt(task);
                task.set("status", Some("cancelled"));
                (task.downloaded, task.total) = (0.0, None);
                if let Some(folder) = task.text("directory").map(PathBuf::from) {
                    wipe(&mut state, &id, folder);
                }
            }
            _ => return false,
        }
        pump(&mut state);
        save(&state);
        true
    }

    /// Pauses every download, or goes on with every paused one, oldest
    /// first. A recording goes on: pausing would end it.
    pub fn pause_all(pause: bool) -> bool {
        let mut state = state().lock().expect("lock poisoned by a panic");
        load(&mut state);
        let changed = set_all(&mut state.tasks, pause);
        if changed {
            pump(&mut state);
            save(&state);
        }
        changed
    }

    /// Takes task [id] off the list, and deletes its files with
    /// [delete_file].
    pub fn remove(id: String, delete_file: bool) -> bool {
        let mut state = state().lock().expect("lock poisoned by a panic");
        load(&mut state);
        let Some(at) = state.tasks.iter().position(|t| t.id() == id) else {
            return false;
        };
        let mut task = state.tasks.remove(at);
        halt(&mut task);
        if delete_file && let Some(folder) = task.text("directory").map(PathBuf::from) {
            wipe(&mut state, &id, folder);
        }
        pump(&mut state);
        save(&state);
        true
    }

    /// Shows [file] in the file manager, or the downloads folder.
    pub fn reveal(file: Option<String>) -> bool {
        let folder = list().directory;
        let target = file.filter(|f| Path::new(f).is_file());
        reveal(target.as_deref(), &folder)
    }
}

/// What the download dialog remembers under [key].
pub(crate) fn remembered(key: &str) -> Option<Value> {
    let state = ready();
    state.rest.get("defaults")?.get(key).cloned()
}

/// Lists video [id] at [quality], as [selection] locked it when given, or
/// as a live recorded into `file` when it says `live_status`.
fn queue(id: &str, title: &str, channel: &str, quality: &str, selection: Option<Value>) -> bool {
    if !is_video_id(id) {
        return false;
    }
    let id = id.to_owned();
    let mut state = state().lock().expect("lock poisoned by a panic");
    load(&mut state);
    if let Some(at) = state.tasks.iter().position(|t| t.id() == id) {
        let old = &state.tasks[at];
        if !replaceable(old.status(), old.text("file")) {
            return false;
        }
        state.tasks.remove(at);
    }
    let title: String = title.chars().take(300).collect();
    let channel: String = channel.chars().take(200).collect();
    let mut saved = Map::new();
    saved.insert(
        "item".into(),
        json!({"id": id, "title": title, "channel": channel, "duration": "", "url": format!("https://www.youtube.com/watch?v={id}")}),
    );
    saved.insert("quality".into(), json!(quality));
    match selection {
        Some(Value::Object(live)) if live.contains_key("live_status") => {
            if let Some(Value::Object(item)) = saved.get_mut("item") {
                item.insert("live_status".into(), live["live_status"].clone());
            }
            saved.insert("file".into(), live["file"].clone());
        }
        Some(selection) => {
            saved.insert("selection".into(), selection);
        }
        None => {}
    }
    saved.insert("directory".into(), json!(state.directory));
    saved.insert("status".into(), json!("queued"));
    saved.insert("added".into(), json!(iso_now()));
    state.tasks.insert(
        0,
        Task {
            saved,
            downloaded: 0.0,
            total: None,
            speed: None,
            eta: None,
            stop: None,
            size: Default::default(),
        },
    );
    state.tasks.truncate(MAX_TASKS);
    pump(&mut state);
    save(&state);
    true
}

fn list() -> DownloadList {
    Downloads::list()
}

#[cfg(windows)]
pub(crate) fn reveal(file: Option<&str>, folder: &str) -> bool {
    let _ = std::fs::create_dir_all(folder);
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("explorer.exe");
    // Explorer reads `/select,"path"` itself, not as quoted arguments; a
    // path cannot hold a quote on Windows.
    match file.filter(|f| !f.contains('"')) {
        Some(file) => command.raw_arg(format!("/select,\"{file}\"")),
        None => command.arg(folder),
    };
    command.spawn().is_ok()
}

/// Android and iOS have no file manager to show a folder in.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) fn reveal(_file: Option<&str>, _folder: &str) -> bool {
    false
}

#[cfg(not(any(windows, target_os = "android", target_os = "ios")))]
pub(crate) fn reveal(file: Option<&str>, folder: &str) -> bool {
    let _ = std::fs::create_dir_all(folder);
    let target = file
        .and_then(|f| Path::new(f).parent())
        .map_or_else(|| folder.to_owned(), |p| p.to_string_lossy().into_owned());
    std::process::Command::new("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

/// Now in UTC as `2026-12-15T10:20:30.000Z`, which Dart's
/// `DateTime.tryParse` reads.
fn iso_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (y, m, d) = civil(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Today in UTC as `20261215`, for file names.
pub(crate) fn today() -> String {
    iso_now().get(..10).unwrap_or_default().replace('-', "")
}

/// The calendar day [days] after 1970-01-01 (Howard Hinnant's algorithm).
pub(crate) fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_progress_lines() {
        assert_eq!(
            parse_progress("lumtub|downloading|1024|4096|NA|512.5|6\n"),
            Some((1024.0, Some(4096.0), Some(512.5), Some(6.0)))
        );
        assert_eq!(
            parse_progress("lumtub|downloading|10|NA|200|NA|NA"),
            Some((10.0, Some(200.0), None, None))
        );
        assert_eq!(parse_progress("[download] 5%"), None);
    }

    fn task(id: &str, status: &str, live: &str) -> Task {
        let Value::Object(saved) = json!({
            "item": {"id": id, "title": id, "live_status": live},
            "status": status,
        }) else {
            unreachable!()
        };
        Task {
            saved,
            downloaded: 0.0,
            total: None,
            speed: None,
            eta: None,
            stop: (status == "downloading").then(Arc::default),
            size: std::sync::OnceLock::new(),
        }
    }

    #[test]
    fn all_downloads_pause_and_go_on_but_not_recordings() {
        let mut tasks = [
            task("a", "downloading", "not_live"),
            task("b", "queued", "not_live"),
            task("c", "failed", "not_live"),
            task("d", "downloading", "is_live"),
        ];
        let statuses = |tasks: &[Task]| {
            tasks
                .iter()
                .map(|task| task.status().to_owned())
                .collect::<Vec<_>>()
        };
        let stop = tasks[0].stop.clone().unwrap();
        assert!(set_all(&mut tasks, true));
        assert_eq!(
            statuses(&tasks),
            ["paused", "paused", "failed", "downloading"]
        );
        assert!(stop.load(Ordering::SeqCst) && tasks[3].stop.is_some());
        assert!(!set_all(&mut tasks, true));
        assert!(set_all(&mut tasks, false));
        assert_eq!(
            statuses(&tasks),
            ["queued", "queued", "failed", "downloading"]
        );
    }

    #[test]
    fn the_notification_says_how_far_the_downloads_are() {
        assert_eq!(Ongoing::of(&[task("a", "queued", "")]).count, 0);
        let mut tasks = [
            task("a", "downloading", ""),
            task("b", "paused", ""),
            task("c", "downloading", ""),
        ];
        (tasks[0].downloaded, tasks[0].total) = (30.0, Some(100.0));
        let alone = Ongoing::of(&tasks[..2]);
        assert_eq!((alone.title.as_str(), alone.percent), ("a", 30));
        // The size of one is not known yet.
        let both = Ongoing::of(&tasks);
        assert_eq!((both.count, both.title.as_str(), both.percent), (2, "", -1));
        (tasks[2].downloaded, tasks[2].total) = (0.0, Some(100.0));
        assert_eq!(Ongoing::of(&tasks).percent, 15);
    }

    #[test]
    fn a_selection_locks_its_streams() {
        let pair = json!({"video": "248", "audio": "251", "container": "webm"});
        assert_eq!(chosen(&pair), Some(("248,251".to_owned(), true)));
        let audio = json!({"audioOnly": true, "audio": "140", "container": "mkv"});
        assert_eq!(chosen(&audio), Some(("140".to_owned(), false)));
        assert_eq!(chosen(&json!({"container": "mkv"})), None);
    }

    #[test]
    fn formats_follow_the_flutter_app() {
        assert_eq!(format("audio"), ("ba[ext=m4a]/ba".to_owned(), false));
        let (p720, joins) = format("p720");
        assert!(joins);
        assert!(p720.starts_with("bv[height<=720][dynamic_range=SDR]/bv[height<=720]/bv,"));
    }

    #[test]
    fn a_joined_part_names_its_stem() {
        assert_eq!(stem("/v/A b [x].f137.mp4"), Some("/v/A b [x]"));
        assert_eq!(stem("/v/plain.mp4"), None);
    }

    #[test]
    fn an_early_list_joins_the_flutter_apps() {
        let task = |id: &str, at: &str| json!({"item": {"id": id}, "status": at});
        let list = |tasks: Value| match json!({"directory": "/v", "tasks": tasks}) {
            Value::Object(list) => list,
            _ => unreachable!(),
        };
        let mut theirs = list(json!([
            task("aaaaaaaaaaa", "done"),
            task("no id", "done"),
            1
        ]));
        let early = list(json!([
            task("aaaaaaaaaaa", "queued"),
            task("bbbbbbbbbbb", "done")
        ]));
        let tasks = saved_tasks(&mut theirs, Some(early));
        assert_eq!(
            tasks.into_iter().map(Value::Object).collect::<Vec<_>>(),
            [task("aaaaaaaaaaa", "done"), task("bbbbbbbbbbb", "done")]
        );
        assert_eq!(theirs["directory"], "/v");
    }

    #[test]
    fn a_saved_task_follows_its_folder() {
        let moved = |file: &str| {
            let mut saved = Map::new();
            saved.insert("directory".into(), json!("/old/Lumtub"));
            saved.insert("file".into(), json!(file));
            move_to(&mut saved, "/new/Lumtub");
            assert_eq!(saved["directory"], "/new/Lumtub");
            saved["file"].clone()
        };
        assert_eq!(moved("/old/Lumtub/a.mp4"), "/new/Lumtub/a.mp4");
        assert_eq!(moved("/old/Lumtub 2/a.mp4"), "/old/Lumtub 2/a.mp4");
    }

    #[test]
    fn deletes_every_file_that_names_the_video() {
        let folder = std::env::temp_dir().join("lumtub-delete-files");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["A [x].mp4", "A [x].en.vtt", "A [x].info.json", "B [y].mp4"] {
            std::fs::write(folder.join(name), b"1").unwrap();
        }
        delete_files(&folder, "x");
        let left: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["B [y].mp4"]);
    }

    #[test]
    fn finds_the_videos_folder() {
        let file = "# comment\nXDG_VIDEOS_DIR=\"$HOME/Vidéos\"\n";
        assert_eq!(
            xdg_dir(file, "VIDEOS", "/home/a"),
            Some("/home/a/Vidéos".to_owned())
        );
        assert_eq!(
            xdg_dir("XDG_VIDEOS_DIR=\"$HOME/\"", "VIDEOS", "/home/a"),
            None
        );
    }

    #[test]
    fn days_become_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_437), (2025, 12, 15));
    }

    #[test]
    fn a_failed_video_is_queued_anew() {
        assert!(replaceable("failed", None) && replaceable("done", Some("/no/such/file")));
        assert!(!replaceable("paused", None));
    }

    #[test]
    fn a_download_names_its_locked_formats() {
        let selection = json!({"codec": "vp9", "height": 1080, "container": "mp4"});
        let label = format_label(&selection).unwrap();
        assert_eq!(label, "VP9 \u{b7} 1080p \u{b7} MP4");
        assert_eq!(format_label(&json!({})), None);
    }
}
