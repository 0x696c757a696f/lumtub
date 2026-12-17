//! yt-dlp, when the core's quick start cannot open a video: the copy the
//! Flutter app keeps up to date in its components folder (with the Deno it
//! runs YouTube's JavaScript in), asked as lib/stream_resolver.dart asks it
//! (`--dump-single-json` with the format the playback rules build). Its
//! answer is yt-dlp's own JSON, which `stream::pick` reads as it reads the
//! quick start's. On Android it is the zip app, run by the APK's Python
//! (`android_python.rs`); on iOS the same zip app runs inside the app, in
//! the Python it carries (`ios_python.rs`), which [Command] stands for.
//!
//! Each run is in a process tree of its own (`lumtub_core::process_tree`,
//! a job object on Windows), closed when it ends, is cancelled or times
//! out, so neither yt-dlp nor the Deno it starts outlives the request.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use lumtub_core::format_policy::Settings;
use lumtub_core::process_tree;
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::proxy;

use crate::youtube::message;

/// The longest a run may take: yt-dlp retries its extractor three times.
const TIMEOUT: Duration = Duration::from_secs(90);
/// The most JSON read from it; an answer is a few hundred kilobytes.
const MAX_ANSWER: u64 = 32 * 1024 * 1024;
/// How deep a version folder is searched for the program.
const MAX_DEPTH: usize = 4;
/// A version folder an install gave up on (lib/tool_manager.dart).
pub(crate) const FAILED_MARKER: &str = "failed";

/// The Flutter app's data folder (lib/app_directories.dart): `LUMTUB_HOME`,
/// else the platform's place for it.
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
        return var("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Lumtub"));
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
    live: bool,
    cookies: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![
        "--cache-dir".to_owned(),
        cache.to_string_lossy().into_owned(),
    ];
    if let Some(cookies) = cookies {
        args.push("--cookies".to_owned());
        args.push(cookies.to_string_lossy().into_owned());
    }
    if let Some(deno) = deno {
        args.push("--js-runtimes".to_owned());
        args.push(format!("deno:{}", deno.display()));
    }
    if live {
        // A live's separate picture and sound, which have no manifest.
        args.push("--extractor-args".to_owned());
        args.push("youtube:formats=incomplete".to_owned());
    }
    args.extend(
        [
            "--extractor-retries",
            "3",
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
    let missing = || {
        message(
            "yt-dlp is not installed. Open Lumtub once to install it.",
            &[],
        )
    };
    let root = app_root().ok_or_else(missing)?;
    let components = root.join("components");
    let program = newest(&components, "yt-dlp").ok_or_else(missing)?;
    let deno = newest(&components, "deno");
    Ok(Tools {
        program,
        deno,
        cache: root.join("cache").join("yt-dlp"),
        temp: temp(&root),
    })
}

/// The app's Python and the newest yt-dlp, the one inside the app
/// installed the first time; a sentence to show when it cannot run.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) async fn tools() -> Result<Tools, String> {
    let python = crate::phone_python::python().await?;
    let missing = || message("yt-dlp could not be started.", &[]);
    let root = app_root().ok_or_else(missing)?;
    let program = crate::phone_python::ytdlp(&python, &root.join("components"))
        .await
        .ok_or_else(missing)?;
    Ok(Tools {
        program,
        deno: None,
        cache: root.join("cache").join("yt-dlp"),
        temp: temp(&root),
        python,
    })
}

/// The temporary folder yt-dlp is given, made.
fn temp(root: &Path) -> PathBuf {
    let temp = root.join("cache").join("temp");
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
        if crate::ip_family::force_ipv4(proxy.is_some()) {
            command.arg("--force-ipv4");
        }
        command
            .args(proxy_args)
            .envs(proxy_env)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("TMP", &self.temp)
            .env("TEMP", &self.temp);
        #[cfg(windows)]
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        command
    }
}

/// Video `id` as yt-dlp's JSON answer. `id` was checked to be a video id.
pub(crate) async fn info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<Value, String> {
    asked(id, settings, proxy, false, None).await
}

/// Video `id` as yt-dlp's JSON answer, asked with the signed-in cookies in
/// the file `cookies`.
pub(crate) async fn info_with_cookies(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    cookies: &Path,
) -> Result<Value, String> {
    asked(id, settings, proxy, false, Some(cookies)).await
}

/// Live `id` as yt-dlp's JSON answer, with its separate picture and sound
/// listed (`StreamResolver.arguments` with `live`).
pub(crate) async fn live_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<Value, String> {
    asked(id, settings, proxy, true, None).await
}

async fn asked(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    live: bool,
    cookies: Option<&Path>,
) -> Result<Value, String> {
    let tools = tools().await?;
    let mut command = tools.command(proxy);
    command.args(arguments(
        id,
        settings,
        tools.deno.as_deref(),
        &tools.cache,
        live,
        cookies,
    ));
    let (status, answer, errors) = output(command, TIMEOUT).await?;
    if !status.success() {
        return Err(message("yt-dlp failed: {0}", &[&reason(&errors)]));
    }
    serde_json::from_slice(&answer).map_err(|_| message("yt-dlp's answer could not be read.", &[]))
}

/// Runs [command] (yt-dlp's, from [Tools::command], its arguments given)
/// in a process tree of its own for at most [timeout]: its status, what it
/// printed (at most [MAX_ANSWER]) and what it wrote to the error output.
pub(crate) async fn output(
    mut command: Command,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), String> {
    let missing = || message("yt-dlp's answer could not be read.", &[]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|_| message("yt-dlp could not be started.", &[]))?;
    let _tree = Tree(
        child
            .id()
            .map_or(0, |pid| process_tree::lumtub_tree_adopt(pid)),
    );
    let mut stdout = child.stdout.take().ok_or_else(missing)?;
    let mut stderr = child.stderr.take().ok_or_else(missing)?;
    let run = async {
        let mut answer = Vec::new();
        let mut errors = Vec::new();
        let mut out = (&mut stdout).take(MAX_ANSWER);
        let mut err = (&mut stderr).take(64 * 1024);
        let (read, _) = tokio::join!(out.read_to_end(&mut answer), err.read_to_end(&mut errors));
        read.map_err(|_| missing())?;
        let status = child.wait().await.map_err(|_| missing())?;
        Ok::<_, String>((status, answer, errors))
    };
    tokio::time::timeout(timeout, run)
        .await
        .map_err(|_| message("yt-dlp took too long.", &[]))?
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
            false,
            None,
        );
        assert!(!args.contains(&"--extractor-args".to_owned()));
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
    fn a_failure_is_told_without_addresses() {
        let errors = b"WARNING: x\nERROR: [youtube] abc: Sign in https://x.y/z to confirm\n";
        assert_eq!(reason(errors), "[youtube] abc: Sign in to confirm");
        assert_eq!(reason(b""), "");
    }
}
