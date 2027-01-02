//! yt-dlp, when the core's quick start cannot open a video: the copy the
//! Flutter app keeps up to date in its components folder (with the Deno it
//! runs YouTube's JavaScript in), asked as lib/stream_resolver.dart asks it
//! (`--dump-single-json` with the format the playback rules build). Its
//! answer is yt-dlp's own JSON, which `stream::pick` reads as it reads the
//! quick start's. On Android it is the zip app, run by the APK's Python
//! (`android_python.rs`); on iOS the same zip app runs inside the app, in
//! the Python it carries (`ios_python.rs`), which [Command] stands for.
//!
//! Each run is in a process tree of its own (`lumtub_platform::process_tree`,
//! a job object on Windows), closed when it ends, is cancelled or times
//! out, so neither yt-dlp nor the Deno it starts outlives the request.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use lumtub_extractor::ytdlp_tls;
use lumtub_platform::process_tree;
use lumtub_player::format_policy::Settings;
use lumtub_player::resolve_order::{Lane, Situation, Way, next};
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::proxy;

use crate::youtube::{message, plain};

/// The longest a run may take before it is stopped
/// (`StreamResolver.ytDlpTimeout`); yt-dlp's own retries fit in it, as its
/// requests give up after [SOCKET_TIMEOUT].
const TIMEOUT: Duration = Duration::from_secs(45);
/// Seconds a stalled request waits before yt-dlp's retry takes it.
const SOCKET_TIMEOUT: &str = "10";
/// The client a computer asks a live stream as first: android_vr gives the
/// HLS address without JavaScript, where the default clients wait for
/// Deno to solve the player's challenge (`StreamResolver.liveFirstClient`).
const LIVE_FIRST_CLIENT: &str = "android_vr";
/// The clients a phone asks a live stream as (`StreamResolver.liveClients`).
const PHONE_LIVE_CLIENTS: &str = "default,android_vr";
/// How long yt-dlp asks its default clients after visionOS alone gave
/// nothing (`StreamResolver.tvNeededFor`).
const TV_NEEDED_FOR: Duration = Duration::from_secs(30 * 60);
/// The wait before a run that hit a network error is made again.
const RETRY_AFTER: Duration = Duration::from_secs(2);
/// Its name among the pauses kept across starts.
const TV_PAUSE: &str = "tvClients";

/// Asks yt-dlp's default clients, not visionOS alone, for `period`.
pub(crate) fn ask_default_clients(period: Option<Duration>) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    crate::cooldowns::set(TV_PAUSE, period.map(|p| (now + p).as_millis() as i64));
}

fn avoiding_tv() -> bool {
    crate::cooldowns::until(TV_PAUSE).is_none()
}

/// Keeps a run to the one client a quick start asks as: with its default
/// clients yt-dlp takes three times as long and some TV addresses answer 403.
fn vision_only(args: &mut Vec<String>) {
    let clients = &lumtub_extractor::stream_config::current().yt_dlp_clients;
    let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
    args.splice(
        at..at,
        [
            "--extractor-args".to_owned(),
            format!("youtube:player_client={clients}"),
        ],
    );
}

/// Whether `way` is what `resolve_order` tries next after `error`.
fn follows(way: Way, lane: Lane, tried: &[Way], error: &str, both_families: bool) -> bool {
    next(&Situation {
        lane,
        tried: tried.to_vec(),
        error: plain(error),
        avoiding_tv: avoiding_tv(),
        both_families,
        ..Situation::default()
    }) == Some(way)
}

/// The last lines of a stalled run's error output that are logged.
const STALLED_LINES: usize = 8;
/// The most JSON read from it; an answer is a few hundred kilobytes.
const MAX_ANSWER: u64 = 32 * 1024 * 1024;
/// How deep a version folder is searched for the program.
const MAX_DEPTH: usize = 4;
/// The most of yt-dlp's error output kept; the rest is read and dropped.
const MAX_ERRORS: u64 = 1024 * 1024;
/// A version folder an install gave up on (lib/tool_manager.dart).
pub(crate) const FAILED_MARKER: &str = "failed";

/// `userdata` beside the program when a `portable.txt` is there and the
/// folder can be written: Lumtub's own files then stay with the copy of
/// the program that was unpacked (`windows/runner/data_root.cpp`). The
/// interface's own settings file is NSH's, which keeps it there as well
/// (`ci/nsh-portable.patch`, run before this).
fn portable_in(program_folder: &Path) -> Option<PathBuf> {
    if !program_folder.join("portable.txt").is_file() {
        return None;
    }
    let data = program_folder.join("userdata");
    std::fs::create_dir_all(&data).ok()?;
    let probe = data.join(format!(".write-test-{}", std::process::id()));
    let writable = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    if writable {
        let _ = std::fs::remove_file(probe);
    }
    writable.then_some(data)
}

/// The portable data folder of this program on Windows, found once.
fn portable_root() -> Option<PathBuf> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        portable_in(exe.parent()?)
    })
    .clone()
}

/// `%LOCALAPPDATA%\Lumtub`, taking over the old `YTPlus` folder once.
fn local_root(local: &Path) -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| lumtub_platform::folders::data_root(local))
        .clone()
}

/// The Flutter app's data folder (lib/app_directories.dart): `LUMTUB_HOME`,
/// else `userdata` beside the program in portable mode (Windows), else the
/// platform's place for it.
pub(crate) fn app_root() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(home) = var("LUMTUB_HOME") {
        return Some(PathBuf::from(home));
    }
    if cfg!(target_os = "android") {
        return android_files();
    }
    // iOS: Application Support in the app's container, where the Flutter
    // app keeps its data (`getApplicationSupportDirectory`).
    if cfg!(target_os = "ios") {
        return var("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    }
    if cfg!(windows) {
        return portable_root().or_else(|| var("LOCALAPPDATA").map(|d| local_root(d.as_ref())));
    }
    if cfg!(target_os = "macos") {
        return var("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Lumtub"));
    }
    if let Some(data) = var("XDG_DATA_HOME").filter(|d| Path::new(d).is_absolute()) {
        return Some(PathBuf::from(data).join("lumtub"));
    }
    var("HOME").map(|h| PathBuf::from(h).join(".local/share/lumtub"))
}

/// Only Android has one.
#[cfg(not(target_os = "android"))]
fn android_files() -> Option<PathBuf> {
    None
}

/// The app's files folder (`Context.getFilesDir()`), where the Flutter app
/// keeps its data on Android (`getApplicationSupportDirectory`); asked once.
#[cfg(target_os = "android")]
fn android_files() -> Option<PathBuf> {
    static FILES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(files) = FILES.get() {
        return Some(files.clone());
    }
    let context = ndk_context::android_context().context();
    if context.is_null() {
        return None;
    }
    let files = nsh_android::with_env(|env| {
        // SAFETY: the application's Context, a global reference NSH keeps
        // for the life of the process; a `JObject` only borrows it (it
        // deletes nothing when dropped).
        let context = unsafe { nsh_android::jni::objects::JObject::from_raw(context.cast()) };
        let dir = env
            .call_method(&context, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        let path = env
            .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        let path: String = env.get_string(&path.into())?.into();
        Ok(path)
    });
    match files {
        Ok(path) if Path::new(&path).is_absolute() => {
            Some(FILES.get_or_init(|| PathBuf::from(path)).clone())
        }
        Ok(_) => None,
        Err(err) => {
            crate::app_warn!("the app's files folder is unknown: {err}");
            None
        }
    }
}

/// A version folder's place in lib/version_order.dart's order: its leading
/// numbers, then an unpacked build, then an x86-64-v3 one.
pub(crate) fn version_key(name: &str) -> Option<(Vec<u64>, bool, bool)> {
    let base = name.strip_prefix('v').unwrap_or(name);
    let end = base
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(base.len());
    let numbers: Option<Vec<u64>> = base[..end].split('.').map(|n| n.parse().ok()).collect();
    let numbers = numbers.filter(|n| !n.is_empty())?;
    let rest = &base[end..];
    Some((numbers, rest.contains("-dir"), rest.contains("-x86_64-v3")))
}

/// The version folders of `group`, newest first, without unfinished or
/// failed ones.
pub(crate) fn versions(group: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(group) else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| !p.to_string_lossy().ends_with(".partial"))
        .filter(|p| !p.join(FAILED_MARKER).exists())
        .collect();
    folders.sort_by(|a, b| {
        let name = |p: &PathBuf| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let (ka, kb) = (version_key(&name(a)), version_key(&name(b)));
        match (ka, kb) {
            (Some(ka), Some(kb)) => {
                let len = ka.0.len().max(kb.0.len());
                let at = |k: &(Vec<u64>, bool, bool), i: usize| k.0.get(i).copied().unwrap_or(0);
                (0..len)
                    .map(|i| at(&kb, i).cmp(&at(&ka, i)))
                    .find(|o| o.is_ne())
                    .unwrap_or_else(|| (kb.1, kb.2).cmp(&(ka.1, ka.2)))
                    .then_with(|| name(b).cmp(&name(a)))
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => name(b).cmp(&name(a)),
        }
    });
    folders
}

/// `file` in `folder` or below it, at most [MAX_DEPTH] deep.
fn find(folder: &Path, file: &str, depth: usize) -> Option<PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut below = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_file()
            && path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(file))
        {
            return Some(path);
        }
        if kind.is_dir() && !kind.is_symlink() {
            below.push(path);
        }
    }
    if depth == 0 {
        return None;
    }
    below.into_iter().find_map(|d| find(&d, file, depth - 1))
}

/// The newest installed `name` (lib/tool_manager.dart `_findNewest`).
pub(crate) fn newest(components: &Path, name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    versions(&components.join(name))
        .iter()
        .find_map(|folder| find(folder, &file, MAX_DEPTH))
}

/// yt-dlp's arguments for video `id` (lib/stream_resolver.dart `arguments`).
fn arguments(
    id: &str,
    settings: &Settings,
    deno: Option<&Path>,
    cache: &Path,
    live: Option<Live>,
    cookies: Option<&Path>,
    token: Option<&str>,
) -> Vec<String> {
    let mut args = vec![
        "--cache-dir".to_owned(),
        cache.to_string_lossy().into_owned(),
    ];
    if let Some(cookies) = cookies {
        args.push("--cookies".to_owned());
        args.push(cookies.to_string_lossy().into_owned());
        // yt-dlp's own clients for signed-in users and the Samsung TV one,
        // which gets through signed in where the others often do not.
        if live.is_none() {
            args.push("--extractor-args".to_owned());
            args.push("youtube:player_client=default,tv_samsung".to_owned());
        }
    }
    if let Some(deno) = deno {
        args.push("--js-runtimes".to_owned());
        args.push(format!("deno:{}", deno.display()));
    }
    if let Some(token) = token {
        args.push("--extractor-args".to_owned());
        args.push(token.to_owned());
    }
    if let Some(live) = live {
        // Its steps go to the error output, so a live that stalls tells where.
        args.push("--verbose".to_owned());
        // A live's separate picture and sound, which have no manifest.
        args.push("--extractor-args".to_owned());
        args.push(match live.clients() {
            Some(clients) => format!("youtube:formats=incomplete;player_client={clients}"),
            None => "youtube:formats=incomplete".to_owned(),
        });
    }
    args.extend(
        [
            "--extractor-retries",
            "3",
            "--socket-timeout",
            SOCKET_TIMEOUT,
            "--no-playlist",
            "--dump-single-json",
            "--format",
        ]
        .map(str::to_owned),
    );
    args.push(settings.expression());
    if let Some(sort) = settings.format_sort() {
        args.push("--format-sort".to_owned());
        args.push(sort);
    }
    args.push("--".to_owned());
    args.push(format!("https://www.youtube.com/watch?v={id}"));
    args
}

/// How a live stream is asked (`StreamResolver.arguments`' `live`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Live {
    /// As android_vr alone, which a computer asks first.
    First,
    /// As yt-dlp's own clients (and android_vr on a phone).
    Defaults,
}

impl Live {
    /// The `player_client` value, none for yt-dlp's own choice.
    fn clients(self) -> Option<&'static str> {
        let phone = cfg!(any(target_os = "android", target_os = "ios"));
        match self {
            Live::First if !phone => Some(LIVE_FIRST_CLIENT),
            _ if phone => Some(PHONE_LIVE_CLIENTS),
            _ => None,
        }
    }
}

/// Closes a process tree when dropped: on the end, a timeout or a
/// cancelled request alike.
pub(crate) struct Tree(pub(crate) isize);

impl Drop for Tree {
    fn drop(&mut self) {
        if self.0 != 0 {
            process_tree::lumtub_tree_close(self.0);
        }
    }
}

/// The installed yt-dlp, the Deno it runs YouTube's JavaScript in, and its
/// cache and temporary folders.
pub(crate) struct Tools {
    program: PathBuf,
    pub(crate) deno: Option<PathBuf>,
    pub(crate) cache: PathBuf,
    temp: PathBuf,
    /// The Python that runs the zip app.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    python: std::sync::Arc<crate::phone_python::Python>,
}

/// How yt-dlp is started: a process, or on iOS a run in the app's Python
/// that is used like one.
#[cfg(not(target_os = "ios"))]
pub(crate) type Command = tokio::process::Command;
#[cfg(target_os = "ios")]
pub(crate) type Command = crate::ios_python::Command;

/// The tools the Flutter app installed; a sentence to show when yt-dlp is
/// not installed.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) async fn tools() -> Result<Tools, String> {
    let missing = || message("Component installation ran into a problem", &[]);
    let root = app_root().ok_or_else(missing)?;
    let cache = crate::local_files::cache_root().ok_or_else(missing)?;
    let components = root.join("components");
    let program = newest(&components, "yt-dlp").ok_or_else(missing)?;
    let deno = newest(&components, "deno");
    Ok(Tools {
        program,
        deno,
        cache: cache.join("yt-dlp"),
        temp: temp(&cache),
    })
}

/// The app's Python and the newest yt-dlp, the one inside the app
/// installed the first time; a sentence to show when it cannot run.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) async fn tools() -> Result<Tools, String> {
    let python = crate::phone_python::python().await?;
    let missing = || message("Component installation ran into a problem", &[]);
    let root = app_root().ok_or_else(missing)?;
    let cache = crate::local_files::cache_root().ok_or_else(missing)?;
    let program = crate::phone_python::ytdlp(&python, &root.join("components"))
        .await
        .ok_or_else(missing)?;
    Ok(Tools {
        program,
        deno: None,
        cache: cache.join("yt-dlp"),
        temp: temp(&cache),
        python,
    })
}

/// Lumtub's yt-dlp plugin, written out, and the library it calls, when that
/// is beside the program (lib/js_challenge_plugin.dart).
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn solver(temp: &Path) -> Option<(PathBuf, PathBuf)> {
    const PLUGIN: &str = include_str!("../../../../python/lumtub_jsc.py");
    let name = if cfg!(windows) {
        "lumtub_solver.dll"
    } else if cfg!(target_os = "macos") {
        "liblumtub_solver.dylib"
    } else {
        "liblumtub_solver.so"
    };
    let exe = std::env::current_exe().ok()?;
    let folder = exe.parent()?;
    let library = [
        folder.join(name),
        folder.join("lib").join(name),
        folder.join("../Frameworks").join(name),
    ]
    .into_iter()
    .find(|p| p.is_file())?;
    let plugins = temp.with_file_name("yt-dlp-plugins");
    let file = plugins.join("lumtub/yt_dlp_plugins/extractor/lumtub_jsc.py");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(PLUGIN) {
        std::fs::create_dir_all(file.parent()?).ok()?;
        let partial = file.with_extension("partial");
        std::fs::write(&partial, PLUGIN).ok()?;
        std::fs::rename(&partial, &file).ok()?;
    }
    Some((plugins, library))
}

/// The temporary folder yt-dlp is given in the cache folder, made.
fn temp(cache: &Path) -> PathBuf {
    let temp = cache.join("temp");
    let _ = std::fs::create_dir_all(&temp);
    temp
}

impl Tools {
    /// yt-dlp to run through the proxy chosen ([proxy]), its output UTF-8,
    /// without a console window.
    pub(crate) fn command(&self, proxy: Option<&str>) -> Command {
        let (proxy_args, proxy_env) = proxy::for_ytdlp(proxy);
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let mut command = self.python.command(&self.program);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let mut command = Command::new(&self.program);
        // Android's starts with them already, before its plugin folder.
        #[cfg(not(target_os = "android"))]
        command.args(ytdlp_tls::ISOLATION);
        // Its own HTTPS follows the certificate and post-quantum settings.
        let tls = ytdlp_tls::settings(
            &self.temp.with_file_name("yt-dlp-tls"),
            lumtub_net::tls::current(),
        );
        #[cfg(not(target_os = "ios"))]
        if let Some(plugins) = &tls.plugins {
            command.arg("--plugin-dirs").arg(plugins);
        }
        #[cfg(target_os = "ios")]
        if let Some(plugin) = &tls.plugin {
            command.env("LUMTUB_TLS_PLUGIN", plugin);
        }
        command.envs(tls.environment);
        // YouTube's challenges are solved by Lumtub's own library where the
        // package carries it; Deno stays as the backup.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some((plugins, library)) = solver(&self.temp) {
            command.arg("--plugin-dirs").arg(plugins);
            command.env("LUMTUB_CORE", library);
        }
        if let Some(family) = crate::ip_family::argument(proxy.is_some()) {
            command.arg(family);
        }
        command
            .args(proxy_args)
            .envs(proxy_env)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("TMP", &self.temp)
            .env("TEMP", &self.temp);
        // yt-dlp writes some temporary files (format tests) to its working
        // folder, which may be the read-only install folder.
        #[cfg(not(target_os = "ios"))]
        if let Some(cache) = self.temp.parent() {
            command.current_dir(cache);
        }
        // Below normal priority, so that yt-dlp parsing pages in the
        // background never competes with the interface or playback
        // (lib/process_priority.dart); what it starts inherits it.
        #[cfg(windows)]
        command.creation_flags(
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW
                | windows_sys::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS,
        );
        command
    }
}

/// Video `id` as yt-dlp's JSON answer. `id` was checked to be a video id.
/// When visionOS alone gives nothing, the default clients are asked; a bot
/// check is also asked once over the other address family.
pub(crate) async fn info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<Value, String> {
    let mut answer = asked(id, settings, proxy, None, None, None).await;
    if let Err(error) = &answer
        && follows(Way::Clients, Lane::Others, &[], error, false)
    {
        crate::app_warn!(
            "Resolving {id} as visionOS alone failed; asking yt-dlp's default clients"
        );
        ask_default_clients(Some(TV_NEEDED_FOR));
        answer = asked(id, settings, proxy, None, None, None).await;
    }
    if let Err(error) = &answer {
        let both = crate::ip_family::both_families(proxy.is_some());
        if follows(Way::Family, Lane::Others, &[Way::Clients], error, both) {
            crate::app_warn!("Resolving {id} was taken for a bot; asking over the other IP family");
            crate::ip_family::switch(proxy.is_some());
            answer = asked(id, settings, proxy, None, None, None).await;
            if answer.is_err() {
                crate::ip_family::switch_back();
            }
        }
    }
    answer
}

/// Video `id` as yt-dlp's JSON answer, asked with the signed-in cookies in
/// the file `cookies`.
pub(crate) async fn info_with_cookies(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    cookies: &Path,
) -> Result<Value, String> {
    asked(id, settings, proxy, None, Some(cookies), None).await
}

/// Video `id` as yt-dlp's JSON answer, asked as mobile web with a PO token
/// (`extractor_args` is its `--extractor-args` value, `po_token.rs`).
pub(crate) async fn info_with_token(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    extractor_args: &str,
) -> Result<Value, String> {
    asked(id, settings, proxy, None, None, Some(extractor_args)).await
}

/// Live `id` as yt-dlp's JSON answer, with its separate picture and sound
/// listed (`StreamResolver.arguments` with `live`). A computer asks as
/// android_vr first and, when that fails, as yt-dlp's own clients.
pub(crate) async fn live_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<Value, String> {
    let first = cfg!(not(any(target_os = "android", target_os = "ios")));
    if first {
        match asked(id, settings, proxy, Some(Live::First), None, None).await {
            Ok(answer) => return Ok(answer),
            Err(error) => crate::app_warn!(
                "Live {id} as {LIVE_FIRST_CLIENT} failed ({}); asking yt-dlp's default clients",
                plain(&error)
            ),
        }
    }
    asked(id, settings, proxy, Some(Live::Defaults), None, None).await
}

/// One yt-dlp run; a video (not a live) that hit a network error or
/// stalled is asked once more.
async fn asked(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    live: Option<Live>,
    cookies: Option<&Path>,
    token: Option<&str>,
) -> Result<Value, String> {
    let answer = run(id, settings, proxy, live, cookies, token).await;
    if let Err(error) = &answer
        && live.is_none()
        && follows(Way::Again, Lane::First, &[Way::Plain], error, false)
    {
        crate::app_warn!("Resolving {id} hit a network error, retrying once");
        tokio::time::sleep(RETRY_AFTER).await;
        return run(id, settings, proxy, live, cookies, token).await;
    }
    answer
}

async fn run(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    live: Option<Live>,
    cookies: Option<&Path>,
    token: Option<&str>,
) -> Result<Value, String> {
    let tools = tools().await?;
    let mut command = tools.command(proxy);
    // The viewer waits for this answer: not below normal (`restorePriority`).
    // One started to wait stays below until it is given a video.
    #[cfg(windows)]
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut args = arguments(
        id,
        settings,
        tools.deno.as_deref(),
        &tools.cache,
        live,
        cookies,
        token,
    );
    if live.is_none() && cookies.is_none() && token.is_none() && avoiding_tv() {
        vision_only(&mut args);
    }
    let plain_run = live.is_none() && cookies.is_none() && token.is_none();
    let (status, answer, errors) =
        match plain_run.then(|| standby::key(&args, proxy, &tools.program)) {
            Some(key) => {
                let done = match standby::take(&key, id).await {
                    Some((child, tree)) => collect(child, tree, TIMEOUT).await,
                    None => {
                        command.args(args);
                        awaited(command, TIMEOUT).await
                    }
                };
                // One waits for the next video.
                standby::warm(&tools, proxy, key);
                done?
            }
            None => {
                command.args(args);
                awaited(command, TIMEOUT).await?
            }
        };
    let warnings = warnings(&errors);
    if !warnings.is_empty() {
        crate::app_warn!("yt-dlp warnings for {id}:\n{warnings}");
    }
    let errors = if live.is_some() {
        without_steps(&errors)
    } else {
        errors
    };
    if !status.success() {
        return Err(said(&reason(&errors), status.code()));
    }
    serde_json::from_slice(&answer).map_err(|_| message("No answer", &[]))
}

/// The most entries one listing asks for.
const MAX_LISTED: usize = 200;

/// yt-dlp's arguments for the `count` entries of a listing after the first
/// `from` (`listingArguments`).
fn listing_arguments(url: &str, from: usize, count: usize, cache: &Path) -> Vec<String> {
    let start = (from + 1).to_string();
    let end = from.saturating_add(count.clamp(1, MAX_LISTED)).to_string();
    let cache = cache.to_string_lossy();
    [
        "--no-warnings",
        "--skip-download",
        "--cache-dir",
        &cache,
        "--extractor-retries",
        "3",
        "--socket-timeout",
        SOCKET_TIMEOUT,
        "--flat-playlist",
        "--extractor-args",
        "youtubetab:approximate_date",
        "--playlist-start",
        &start,
        "--playlist-end",
        &end,
        "--dump-single-json",
        "--",
        url,
    ]
    .map(str::to_owned)
    .into()
}

/// The entries of a search (`ytsearch20:words`), channel tab or playlist as
/// yt-dlp lists them, for when YouTube's own listing fails or gives no
/// videos; desktop and Android.
pub(crate) async fn listing(
    url: &str,
    from: usize,
    count: usize,
    proxy: Option<&str>,
) -> Result<Vec<Value>, String> {
    if cfg!(target_os = "ios") {
        return Err(message("No answer", &[]));
    }
    let tools = tools().await?;
    let mut command = tools.command(proxy);
    command.args(listing_arguments(url, from, count, &tools.cache));
    let (status, answer, errors) = output(command, TIMEOUT).await?;
    if !status.success() {
        return Err(said(&reason(&errors), status.code()));
    }
    let mut answer: Value =
        serde_json::from_slice(&answer).map_err(|_| message("No answer", &[]))?;
    match answer["entries"].take() {
        Value::Array(entries) => Ok(entries),
        _ => Err(message("No answer", &[])),
    }
}

/// A yt-dlp kept started and waiting for the next video's address on its
/// input, so that a click does not wait for yt-dlp to start (about 2.6 s of
/// 6 s on a Windows computer). Computers only: the phones run yt-dlp inside
/// the app's Python.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod standby {
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use tokio::io::AsyncWriteExt;

    use super::{Child, Stdio, Tools, Tree, spawn};

    /// How long one waits for a video before it is ended (`standbyIdle`).
    const IDLE: Duration = Duration::from_secs(5 * 60);

    struct Waiting {
        key: Vec<String>,
        child: Child,
        tree: Tree,
        number: u64,
    }

    static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);
    static NUMBER: AtomicU64 = AtomicU64::new(0);

    fn waiting() -> std::sync::MutexGuard<'static, Option<Waiting>> {
        WAITING.lock().expect("lock poisoned by a panic")
    }

    /// What one is started with: the arguments of a run but for the
    /// address, which it reads from its input, with the route it takes.
    pub(super) fn key(args: &[String], proxy: Option<&str>, program: &Path) -> Vec<String> {
        let mut key = args[..args.len().saturating_sub(2)].to_vec();
        key.extend(["--batch-file".to_owned(), "-".to_owned()]);
        let family = crate::ip_family::argument(proxy.is_some());
        // The program too: a newer yt-dlp ends the one waiting.
        let program = program.display();
        let proxy = proxy.unwrap_or("-");
        // It read the certificate and post-quantum settings as it started.
        let tls = lumtub_net::tls::current();
        key.push(format!(
            "{program}|{proxy}|{}|{tls:?}",
            family.unwrap_or("")
        ));
        key
    }

    /// The one waiting with `key`, given video `id` to read.
    pub(super) async fn take(key: &[String], id: &str) -> Option<(Child, Tree)> {
        let mut found = waiting().take_if(|w| w.key == key)?;
        if !matches!(found.child.try_wait(), Ok(None)) {
            return None;
        }
        let mut input = found.child.stdin.take()?;
        let line = format!("https://www.youtube.com/watch?v={id}\n");
        input.write_all(line.as_bytes()).await.ok()?;
        input.shutdown().await.ok()?;
        #[cfg(windows)]
        if let Some(process) = found.child.raw_handle() {
            use windows_sys::Win32::System::Threading::{NORMAL_PRIORITY_CLASS, SetPriorityClass};
            // SAFETY: the handle of a child this still holds.
            unsafe { SetPriorityClass(process.cast(), NORMAL_PRIORITY_CLASS) };
        }
        Some((found.child, found.tree))
    }

    /// Makes sure one with `key` waits, for [IDLE].
    pub(super) fn warm(tools: &Tools, proxy: Option<&str>, key: Vec<String>) {
        // Not on battery or in Low resource mode: it holds some 60 MiB.
        if std::env::var_os("LUMTUB_NSH_NO_HARDWARE").is_some()
            || crate::looks::low_resource()
            || crate::power::saving()
        {
            return;
        }
        let mut now = waiting();
        if now.as_ref().is_some_and(|w| w.key == key) {
            return;
        }
        let mut command = tools.command(proxy);
        // The last of the key is the route, not an argument.
        command.args(&key[..key.len() - 1]).stdin(Stdio::piped());
        let Ok((child, tree)) = spawn(command) else {
            return;
        };
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        *now = Some(Waiting {
            key,
            child,
            tree,
            number,
        });
        drop(now);
        tokio::spawn(async move {
            tokio::time::sleep(IDLE).await;
            waiting().take_if(|w| w.number == number);
        });
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
mod standby {
    use super::{Child, Tools, Tree};

    pub(super) fn key(_: &[String], _: Option<&str>, _: &std::path::Path) -> Vec<String> {
        Vec::new()
    }

    pub(super) async fn take(_: &[String], _: &str) -> Option<(Child, Tree)> {
        None
    }

    pub(super) fn warm(_: &Tools, _: Option<&str>, _: Vec<String>) {}
}

/// The first warnings of yt-dlp's error output, without the ones that may
/// name the proxy and its password, each cut before an address or a path.
fn warnings(errors: &[u8]) -> String {
    String::from_utf8_lossy(errors)
        .lines()
        .filter(|l| l.starts_with("WARNING:") && !l.to_ascii_lowercase().contains("proxy"))
        .take(STALLED_LINES)
        .map(|l| {
            l.split_whitespace()
                .take_while(|w| !w.contains(['/', '\\']))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Runs [command] (yt-dlp's, from [Tools::command], its arguments given)
/// in a process tree of its own for at most [timeout]: its status, what it
/// printed ([read_answer]) and what it wrote to the error output. Below
/// normal priority: nobody waits for it at the player.
pub(crate) async fn output(
    mut command: Command,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), String> {
    command.stdin(Stdio::null());
    let (child, tree) = spawn(command)?;
    // Windows has it from [Tools::command].
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "android"))]
    if let Some(pid) = child.id() {
        lower(pid);
    }
    collect(child, tree, timeout).await
}

/// [output] for the run the viewer waits for: at normal priority, as a
/// lowered one could not be raised again here.
async fn awaited(
    mut command: Command,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), String> {
    command.stdin(Stdio::null());
    let (child, tree) = spawn(command)?;
    collect(child, tree, timeout).await
}

/// A nice value of 5, which the processes it starts inherit
/// (lib/process_priority.dart).
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "android"))]
fn lower(pid: u32) {
    // 0 would mean Lumtub itself.
    if pid == 0 {
        return;
    }
    // SAFETY: `setpriority` takes plain integers and touches no memory.
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, 5) } != 0 {
        crate::app_debug!("Could not lower the process priority");
    }
}

/// What [Command] starts.
#[cfg(not(target_os = "ios"))]
type Child = tokio::process::Child;
#[cfg(target_os = "ios")]
type Child = crate::ios_python::Child;

/// Starts [command] in a process tree of its own, its input as given.
fn spawn(mut command: Command) -> Result<(Child, Tree), String> {
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = command
        .spawn()
        .map_err(|_| message("Component installation ran into a problem", &[]))?;
    let tree = Tree(match child.id() {
        Some(pid) => process_tree::lumtub_tree_adopt(pid),
        None => 0,
    });
    Ok((child, tree))
}

/// The answer of a run [spawn] started, as [output] gives it.
async fn collect(
    mut child: Child,
    _tree: Tree,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), String> {
    let missing = || message("No answer", &[]);
    let mut stdout = child.stdout.take().ok_or_else(missing)?;
    let mut stderr = child.stderr.take().ok_or_else(missing)?;
    let mut errors = Vec::new();
    let run = async {
        let (answer, _) = tokio::join!(
            read_answer(&mut stdout),
            keep_tail(&mut stderr, MAX_ERRORS, &mut errors)
        );
        let answer = answer.map_err(|_| missing())?;
        let status = child.wait().await.map_err(|_| missing())?;
        Ok::<_, String>((status, answer))
    };
    match tokio::time::timeout(timeout, run).await {
        Ok(done) => done.map(|(status, answer)| (status, answer, errors)),
        Err(_) => {
            // What it wrote before it was stopped says what it waited for.
            crate::app_warn!(
                "yt-dlp gave no answer in {} s and was stopped; its last lines:\n{}",
                timeout.as_secs(),
                last_lines(&errors)
            );
            Err(stalled())
        }
    }
}

/// What [reader] gives to its end, at most [MAX_ANSWER] of it, with long
/// fragment lists cut off as they come. What is too much is read and
/// dropped, so the process never blocks on a full pipe.
async fn read_answer(reader: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<Vec<u8>> {
    let mut shorten = lumtub_extractor::yt_answer::Shorten::default();
    let mut answer = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let read = reader.read(&mut chunk).await?;
        if read == 0 {
            return Ok(answer);
        }
        if (answer.len() as u64) < MAX_ANSWER {
            shorten.push(&chunk[..read], &mut answer);
            answer.truncate(MAX_ANSWER as usize);
        }
    }
}

/// Reads [reader] to its end, keeping the last [limit] bytes in [kept]
/// (the error that matters is written last), so the process never blocks on
/// a full pipe.
async fn keep_tail(
    reader: &mut (impl AsyncReadExt + Unpin),
    limit: u64,
    kept: &mut Vec<u8>,
) -> std::io::Result<()> {
    let limit = limit as usize;
    let mut chunk = [0; 8192];
    loop {
        let read = reader.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        kept.extend_from_slice(&chunk[..read]);
        if kept.len() > 2 * limit {
            kept.drain(..kept.len() - limit);
        }
    }
    kept.drain(..kept.len().saturating_sub(limit));
    Ok(())
}

/// The sentence for a run stopped at [TIMEOUT]; its words are ones the
/// failure classes read as a network error.
fn stalled() -> String {
    message("yt-dlp timed out loading", &[])
}

/// The last [STALLED_LINES] lines of [errors] for the log, without the
/// ones that may name the proxy and its password.
fn last_lines(errors: &[u8]) -> String {
    let text = String::from_utf8_lossy(errors);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| {
            // Addresses and paths (`--verbose` prints both) may name an
            // account, a folder or a proxy's password.
            let line = line.to_ascii_lowercase();
            !line.contains("proxy") && !line.contains(['/', '\\'])
        })
        .collect();
    let last = lines[lines.len().saturating_sub(STALLED_LINES)..].join("\n");
    if last.is_empty() {
        "(none)".to_owned()
    } else {
        last
    }
}

/// yt-dlp's error output without the steps a live run reports
/// (`--verbose`), so errors read as from any other run.
fn without_steps(errors: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(errors)
        .lines()
        .filter(|line| !line.starts_with('['))
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

/// What to show of a run that failed: yt-dlp's own [reason], or the code it
/// ended with where it gave none.
fn said(reason: &str, code: Option<i32>) -> String {
    if reason.is_empty() {
        let code = code.map_or_else(|| "?".to_owned(), |c| c.to_string());
        message("yt-dlp exited with code {0}", &[&code])
    } else {
        message(reason, &[])
    }
}

/// The last `ERROR:` line yt-dlp wrote, without addresses; its last line
/// when it wrote none.
pub(crate) fn reason(errors: &[u8]) -> String {
    let text = String::from_utf8_lossy(errors);
    let line = text
        .lines()
        .rev()
        .find(|l| l.starts_with("ERROR:"))
        .or_else(|| text.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or_default();
    let line = line.trim_start_matches("ERROR:").trim();
    line.split_whitespace()
        .filter(|w| !w.contains("://"))
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_run_says_its_reason_or_its_code() {
        assert_eq!(said("Video unavailable", Some(1)), "Video unavailable");
        let bare = crate::youtube::plain(&said("", Some(2)));
        assert_eq!(bare, "yt-dlp exited with code 2");
    }

    #[cfg(unix)]
    #[test]
    fn warnings_stop_before_addresses_paths_and_proxies() {
        let errors = b"WARNING: see https://x.test/a?sig=1\nWARNING: cannot write /home/ann lee/c\nWARNING: Proxy refused\nERROR: no";
        assert_eq!(warnings(errors), "WARNING: see\nWARNING: cannot write");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_background_run_is_niced() {
        let mut command = Command::new("sh");
        // Reads its value only after it had time to be lowered.
        command.args(["-c", "sleep 1; nice"]);
        let (_, answer, _) = lumtub_net::http::runtime()
            .block_on(output(command, Duration::from_secs(20)))
            .unwrap();
        assert_eq!(answer, b"5\n");
    }

    #[test]
    fn a_run_that_writes_much_error_output_still_ends() {
        let mut command = Command::new("sh");
        command.args(["-c", "head -c 3000000 /dev/zero >&2; echo '{}'"]);
        let (status, answer, errors) = lumtub_net::http::runtime()
            .block_on(output(command, Duration::from_secs(20)))
            .unwrap();
        assert!(status.success());
        assert_eq!(answer, b"{}\n");
        assert_eq!(errors.len(), MAX_ERRORS as usize);
    }

    #[test]
    fn a_run_that_lists_every_fragment_is_read_to_its_end() {
        // Two hours of a live that just ended: 80 MB of them.
        let mut command = Command::new("sh");
        command.args(["-c", r#"printf '{"formats":[{"fragments":[{"n":0}'; yes ',{"fragment_count":9,"url":"https://a.example/videoplayback?sig=0123456789012345678901234567890123456789"}' | head -n 800000; printf ']}],"id":"x"}'"#]);
        let (status, answer, _) = lumtub_net::http::runtime()
            .block_on(output(command, Duration::from_secs(40)))
            .unwrap();
        assert!(status.success());
        let answer: Value = serde_json::from_slice(&answer).unwrap();
        assert_eq!(answer["id"], "x");
        assert_eq!(
            answer["formats"][0]["fragments"].as_array().unwrap().len(),
            101
        );
    }

    #[test]
    fn the_last_lines_leave_out_addresses_paths_and_proxies() {
        let errors = b"[debug] Command-line config: ['--proxy']\n[debug] cache /home/me/.cache\n\
            [debug] GET https://x.example/a\n[debug] C:\\Users\\me\n[youtube] abc: Downloading\n";
        assert_eq!(last_lines(errors), "[youtube] abc: Downloading");
        assert_eq!(last_lines(b"https://x.example\n"), "(none)");
    }

    #[test]
    fn portable_mode_needs_portable_txt_and_a_writable_folder() {
        let folder = std::env::temp_dir().join(format!("lumtub-portable-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(portable_in(&folder), None);
        std::fs::write(folder.join("portable.txt"), b"").unwrap();
        assert_eq!(portable_in(&folder), Some(folder.join("userdata")));
        assert!(folder.join("userdata").is_dir());
        let left: Vec<_> = std::fs::read_dir(folder.join("userdata"))
            .unwrap()
            .collect();
        assert!(left.is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn version_folders_go_newest_first() {
        let dir = std::env::temp_dir().join(format!("lumtub-ytdlp-{}", std::process::id()));
        let group = dir.join("yt-dlp");
        for name in [
            "2026.10.26",
            "2026.11.1",
            "2026.11.1-dir",
            "2026.12.1",
            "notes",
        ] {
            std::fs::create_dir_all(group.join(name)).unwrap();
        }
        std::fs::create_dir_all(group.join("2026.12.9.partial")).unwrap();
        std::fs::write(group.join("2026.12.1").join(FAILED_MARKER), "").unwrap();
        let names: Vec<String> = versions(&group)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["2026.11.1-dir", "2026.11.1", "2026.10.26", "notes"]);

        let file = if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        };
        std::fs::create_dir_all(group.join("2026.11.1-dir/inner")).unwrap();
        std::fs::write(group.join("2026.11.1-dir/inner").join(file), "").unwrap();
        std::fs::write(group.join("2026.10.26").join(file), "").unwrap();
        let found = newest(&dir, "yt-dlp").unwrap();
        assert!(found.starts_with(group.join("2026.11.1-dir")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn arguments_ask_one_video_as_json() {
        let settings = Settings::default();
        let args = arguments(
            "dQw4w9WgXcQ",
            &settings,
            Some(Path::new("/d/deno")),
            Path::new("/c"),
            None,
            None,
            None,
        );
        assert!(!args.contains(&"--extractor-args".to_owned()));
        assert!(!args.contains(&"--verbose".to_owned()));
        assert!(args.contains(&"--socket-timeout".to_owned()));
        assert_eq!(
            &args[..4],
            ["--cache-dir", "/c", "--js-runtimes", "deno:/d/deno"]
        );
        assert!(args.contains(&"--dump-single-json".to_owned()));
        assert!(args.contains(&"--no-playlist".to_owned()));
        let dashes = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(
            args[dashes + 1],
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert_eq!(dashes + 2, args.len());
    }

    #[test]
    fn a_live_run_reports_its_steps_and_asks_android_vr_first_on_a_computer() {
        let ask = |live| {
            arguments(
                "abcdefghijk",
                &Settings::default(),
                None,
                Path::new("/c"),
                Some(live),
                None,
                None,
            )
        };
        let first = ask(Live::First);
        assert!(first.contains(&"--verbose".to_owned()));
        let value = first.iter().find(|a| a.starts_with("youtube:")).unwrap();
        if cfg!(any(target_os = "android", target_os = "ios")) {
            assert!(value.ends_with("player_client=default,android_vr"));
        } else {
            assert!(value.ends_with("player_client=android_vr"));
            let defaults = ask(Live::Defaults);
            assert!(defaults.contains(&"youtube:formats=incomplete".to_owned()));
        }
    }

    #[test]
    fn steps_and_private_lines_are_left_out() {
        let errors = b"[debug] Command-line config: ['--proxy', 'http://u:p@h']\n[youtube] x: step\nERROR: boom\n";
        assert_eq!(without_steps(errors), b"ERROR: boom");
        assert_eq!(last_lines(b"a\nproxy http://u:p@h\nb\n"), "a\nb");
        assert_eq!(last_lines(b""), "(none)");
    }

    #[test]
    fn a_stalled_run_reads_as_a_network_error() {
        assert!(plain(&stalled()).contains("timed out"));
    }

    #[test]
    fn a_failure_is_told_without_addresses() {
        let errors = b"WARNING: x\nERROR: [youtube] abc: Sign in https://x.y/z to confirm\n";
        assert_eq!(reason(errors), "[youtube] abc: Sign in to confirm");
        assert_eq!(reason(b""), "");
    }

    #[test]
    fn a_signed_in_run_also_asks_the_samsung_tv_client() {
        let args = arguments(
            "abcdefghijk",
            &Settings::default(),
            None,
            Path::new("/c"),
            None,
            Some(Path::new("/k")),
            None,
        );
        assert!(args.contains(&"youtube:player_client=default,tv_samsung".to_owned()));
    }

    #[test]
    fn vision_os_alone_until_it_gives_nothing() {
        let mut args = vec!["--".to_owned(), "u".to_owned()];
        vision_only(&mut args);
        assert_eq!(args[1], "youtube:player_client=visionos");
        assert_eq!(args[2], "--");
        let refused = "ERROR: Requested format is not available";
        assert!(follows(Way::Clients, Lane::Others, &[], refused, false));
        let reset = "ERROR: Connection reset by peer";
        assert!(follows(
            Way::Again,
            Lane::First,
            &[Way::Plain],
            reset,
            false
        ));
    }

    #[test]
    fn a_listing_is_flat_and_capped() {
        let args = listing_arguments("ytsearch20:cats", 0, 5000, Path::new("/c"));
        assert!(args.contains(&"--flat-playlist".to_owned()));
        assert!(args.contains(&"200".to_owned()));
        assert_eq!(args.last().unwrap(), "ytsearch20:cats");
    }
}
