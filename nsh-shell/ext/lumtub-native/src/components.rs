//! yt-dlp and Deno, installed and kept current from their official GitHub
//! releases (lib/tool_manager.dart). yt-dlp's checksums are taken only
//! with yt-dlp's own OpenPGP signature; Deno's are the digest GitHub lists.
//! Each version goes in its own folder of `components`, the newest usable
//! one in use; a rolled back version keeps a marker so it is not installed
//! again. libmpv comes with the app, on Windows with newer builds after it
//! (`libmpv_copies.rs`). Android starts only programs inside
//! the APK and iOS none: the app's Python runs yt-dlp's zip app
//! (`android_python.rs`, `ios_python.rs`), which is all a phone installs,
//! and only a version CI checked with the app's own challenge solver
//! (streams.json `ytDlpPhone`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use lumtub_extractor::ytdlp_signature;
use lumtub_net::{hashes, http};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::youtube::{message, on_core};
use crate::ytdlp::{FAILED_MARKER, app_root, versions};

const YTDLP_REPOSITORY: &str = "yt-dlp/yt-dlp-nightly-builds";
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const DENO_REPOSITORY: &str = "denoland/deno";
/// How long a good check lasts, and one that failed or left the
/// single-file yt-dlp in use.
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);
/// How long a missing Deno waits after an install of it failed: offline,
/// every start would wait for it again.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const DENO_AFTER: Duration = Duration::from_secs(6 * 60 * 60);
/// GitHub's busy answers are asked again after these waits.
const RETRY_WAITS: [u64; 3] = [2, 5, 10];
const USER_AGENT: &str = if cfg!(windows) {
    "Lumtub-Windows/0.1"
} else if cfg!(target_os = "macos") {
    "Lumtub-macos/0.1"
} else if cfg!(target_os = "android") {
    "Lumtub-android/0.1"
} else if cfg!(target_os = "ios") {
    "Lumtub-ios/0.1"
} else {
    "Lumtub-linux/0.1"
};

static CHECKING: AtomicBool = AtomicBool::new(false);

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// yt-dlp's unpacked build for this computer: the single-file one unpacks
/// itself on every start.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn ytdlp_asset() -> &'static str {
    if cfg!(windows) {
        "yt-dlp_win.zip"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos.zip"
    } else if cfg!(target_arch = "aarch64") {
        "yt-dlp_linux_aarch64.zip"
    } else {
        "yt-dlp_linux.zip"
    }
}

/// The executable's name in the Linux or macOS archive.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn ytdlp_in_archive() -> &'static str {
    if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else if cfg!(target_arch = "aarch64") {
        "yt-dlp_linux_aarch64"
    } else {
        "yt-dlp_linux"
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn deno_package() -> &'static str {
    if cfg!(windows) {
        "deno-x86_64-pc-windows-msvc.zip"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "deno-aarch64-apple-darwin.zip"
    } else if cfg!(target_os = "macos") {
        "deno-x86_64-apple-darwin.zip"
    } else if cfg!(target_arch = "aarch64") {
        "deno-aarch64-unknown-linux-gnu.zip"
    } else {
        "deno-x86_64-unknown-linux-gnu.zip"
    }
}

pub(crate) fn safe_tag(tag: &str) -> Result<&str, String> {
    let ok = (1..=100).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    ok.then_some(tag)
        .ok_or_else(|| "Invalid release tag".to_owned())
}

/// `hash  name` lines of a SHA-256 sums file.
fn parse_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (hash, rest) = line.split_at_checked(64)?;
            if !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let name = rest.strip_prefix(' ')?;
            let name = name.strip_prefix(['*', ' ']).unwrap_or(name).trim_end();
            (!name.is_empty()).then(|| (hash.to_ascii_lowercase(), name.to_owned()))
        })
        .collect()
}

/// A release: its tag and its files, each with its address and digest.
pub(crate) struct Release {
    tag: String,
    assets: Vec<(String, String, Option<String>)>,
}

impl Release {
    /// The release GitHub's answer [data] describes.
    pub(crate) fn of(data: &Value) -> Result<Self, String> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let assets = data["assets"]
            .as_array()
            .ok_or("GitHub release contains no assets")?
            .iter()
            .map(|a| {
                (
                    text(&a["name"]),
                    text(&a["browser_download_url"]),
                    a["digest"]
                        .as_str()
                        .and_then(|d| d.strip_prefix("sha256:"))
                        .map(str::to_ascii_lowercase),
                )
            })
            .collect();
        Ok(Self {
            tag: text(&data["tag_name"]),
            assets,
        })
    }

    pub(crate) fn asset(&self, name: &str) -> Result<&(String, String, Option<String>), String> {
        self.assets
            .iter()
            .find(|(n, ..)| n == name)
            .ok_or_else(|| format!("Matching release asset not found: {}", self.tag))
    }
}

pub(crate) async fn get(url: &str) -> Result<reqwest::Response, String> {
    get_from(url, 0).await
}

/// [get] of the part of [url] from byte [from] on; a server that ignores
/// the range answers 200 with the whole file.
pub(crate) async fn get_from(url: &str, from: u64) -> Result<reqwest::Response, String> {
    for wait in RETRY_WAITS.iter().map(Some).chain([None]) {
        let mut request = http::client().get(url).header("User-Agent", USER_AGENT);
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        if url.starts_with("https://api.github.com/") {
            request = request.header("Accept", "application/vnd.github+json");
        }
        let response = tokio::time::timeout(Duration::from_secs(30), request.send())
            .await
            .map_err(|_| "timed out".to_owned())?
            .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let busy = status == 429 || (502..=504).contains(&status);
        match wait {
            Some(wait) if busy => tokio::time::sleep(Duration::from_secs(*wait)).await,
            _ => return Ok(response),
        }
    }
    unreachable!("the last try returns")
}

async fn text(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let response = get(url).await?;
    if !response.status().is_success() {
        return Err(format!("HTTP {} for {url}", response.status().as_u16()));
    }
    let bytes = http::read_capped(response)
        .await
        .ok_or_else(|| format!("{url} was cut off"))?;
    if bytes.len() > limit {
        return Err(format!("{url} is too large"));
    }
    Ok(bytes)
}

/// The latest release of [repository], or the one of [tag]; when the API
/// refuses, as it does after 60 requests an hour from one address, read
/// from github.com with the release's sums file [sums].
async fn release(repository: &str, sums: &str, tag: Option<&str>) -> Result<Release, String> {
    let which = tag.map_or_else(|| "latest".to_owned(), |tag| format!("tags/{tag}"));
    let api = get(&format!(
        "https://api.github.com/repos/{repository}/releases/{which}"
    ))
    .await?;
    let status = api.status().as_u16();
    if status == 200 {
        let bytes = http::read_capped(api)
            .await
            .ok_or("the release was cut off")?;
        let data: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        return Release::of(&data);
    }
    if status != 403 && status != 429 {
        return Err(format!("GitHub API HTTP {status} for {repository}"));
    }
    if let Some(tag) = tag {
        return release_page(repository, sums, tag.to_owned()).await;
    }
    let latest = get(&format!("https://github.com/{repository}/releases/latest")).await?;
    crate::app_debug!(
        "GitHub API HTTP {status}; release read from {}",
        latest.url()
    );
    let prefix = format!("/{repository}/releases/tag/").to_lowercase();
    let path = latest.url().path().to_owned();
    let tag = path
        .to_lowercase()
        .starts_with(&prefix)
        .then(|| path[prefix.len()..].to_owned())
        .filter(|t| latest.url().host_str() == Some("github.com") && !t.contains('/'))
        .ok_or_else(|| format!("No latest release redirect for {repository}"))?;
    release_page(repository, sums, tag).await
}

/// The newest releases of [repository], as GitHub lists them.
#[cfg(windows)]
pub(crate) async fn releases(repository: &str) -> Result<Value, String> {
    let url = format!("https://api.github.com/repos/{repository}/releases?per_page=30");
    let list = text(&url, 8 << 20).await?;
    serde_json::from_slice(&list).map_err(|e| e.to_string())
}

/// Release [tag] of [repository] as its sums file [sums] lists it.
async fn release_page(repository: &str, sums: &str, tag: String) -> Result<Release, String> {
    let base = format!("https://github.com/{repository}/releases/download/{tag}");
    let sums = text(&format!("{base}/{sums}"), 64 << 10).await?;
    let assets = parse_sums(&String::from_utf8_lossy(&sums))
        .into_iter()
        .map(|(hash, name)| (name.clone(), format!("{base}/{name}"), Some(hash)))
        .collect();
    Ok(Release { tag, assets })
}

/// Downloads [url] into [into] as [name], checked against [sha256].
/// `sha256` is checked when given; a caller without one (an update, which
/// is trusted by its signatures) checks the file itself. [progress] gets
/// the bytes received and the total, when the server says it.
pub(crate) async fn download_verified(
    url: &str,
    name: &str,
    sha256: Option<&str>,
    into: &Path,
    progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<PathBuf, String> {
    let parsed = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "https" || parsed.host_str() != Some("github.com") || name.is_empty() {
        return Err("Untrusted GitHub asset URL".into());
    }
    if sha256.is_some_and(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(format!("No trusted SHA-256 digest for {name}"));
    }
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    let file = into.join(name);
    let hash_of = |p: &Path| hashes::file_sha256(&p.to_string_lossy()).ok();
    if sha256.is_some() && hash_of(&file).as_deref() == sha256 {
        return Ok(file);
    }
    let temp = into.join(format!("{name}.download"));
    let result = async {
        let mut response = get(url).await?;
        if !response.status().is_success() {
            return Err(format!(
                "Download failed: HTTP {}",
                response.status().as_u16()
            ));
        }
        let total = response.content_length();
        let mut received = 0u64;
        let mut out = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(90), response.chunk())
            .await
            .map_err(|_| "the download stalled".to_owned())?
            .map_err(|e| e.to_string())?
        {
            std::io::Write::write_all(&mut out, &chunk).map_err(|e| e.to_string())?;
            received += chunk.len() as u64;
            progress(received, total);
        }
        drop(out);
        if sha256.is_some() && hash_of(&temp).as_deref() != sha256 {
            return Err("SHA-256 verification failed".to_owned());
        }
        std::fs::rename(&temp, &file).map_err(|e| e.to_string())
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.map(|()| file)
}

/// The SHA-256 of [asset] that yt-dlp release [tag] lists in its sums,
/// taken only with yt-dlp's own signature of them: a release whose files
/// were swapped on GitHub is not installed.
async fn signed_sha256(tag: &str, asset: &str) -> Result<String, String> {
    let base = format!("https://github.com/{YTDLP_REPOSITORY}/releases/download/{tag}");
    let (sums_url, signature_url) = (
        format!("{base}/SHA2-256SUMS"),
        format!("{base}/SHA2-256SUMS.sig"),
    );
    let (sums, signature) =
        tokio::try_join!(text(&sums_url, 64 << 10), text(&signature_url, 4096))?;
    ytdlp_signature::verify(&sums, &signature, Some(tag))
        .map_err(|e| format!("yt-dlp {tag}: {e}"))?;
    parse_sums(&String::from_utf8_lossy(&sums))
        .into_iter()
        .find_map(|(hash, name)| (name == asset).then_some(hash))
        .ok_or_else(|| format!("The signed yt-dlp checksums do not list {asset}"))
}

/// A phone's yt-dlp, the zip app its Python runs as it is
/// (lib/tool_manager.dart `_installYtDlp` with `_zipApp`). Phones answer
/// YouTube's challenges with the app's own solver, which a new yt-dlp can
/// break: they take only a yt-dlp CI has checked with it.
#[cfg(any(target_os = "android", target_os = "ios"))]
async fn install_zip_app(components: &Path) -> Result<(), String> {
    let python = crate::phone_python::python().await?;
    let group = components.join("yt-dlp");
    let mut release = release(YTDLP_REPOSITORY, "SHA2-256SUMS", None).await?;
    let limit = lumtub_extractor::stream_config::current()
        .yt_dlp_phone
        .clone();
    if let Some(limit) = limit.filter(|limit| newer(&release.tag, limit)) {
        let newest = versions(&group);
        if newest
            .first()
            .is_some_and(|v| !newer(&limit, &folder_name(v)))
        {
            return Ok(());
        }
        crate::app_info!(
            "yt-dlp {} is not checked with this solver yet; {limit} instead",
            release.tag
        );
        release = self::release(YTDLP_REPOSITORY, "SHA2-256SUMS", Some(safe_tag(&limit)?)).await?;
    }
    let tag = safe_tag(&release.tag)?.to_owned();
    let dest = group.join(&tag);
    // A version rolled back by the user is not installed again.
    if dest.join(FAILED_MARKER).exists() || dest.join("yt-dlp").exists() {
        return Ok(());
    }
    crate::app_info!("downloading yt-dlp {tag}");
    set_step(message("Downloading yt-dlp {0}…", &[&tag]));
    let sha256 = signed_sha256(&tag, "yt-dlp").await?;
    let (_, url, _) = release.asset("yt-dlp")?;
    let partial = PathBuf::from(format!("{}.partial", dest.display()));
    let _ = std::fs::remove_dir_all(&partial);
    let installed = async {
        let app = download_verified(
            url,
            "yt-dlp",
            Some(&sha256),
            &components.join("downloads"),
            &|_, _| {},
        )
        .await?;
        std::fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
        let program = partial.join("yt-dlp");
        std::fs::rename(&app, &program).map_err(|e| e.to_string())?;
        // A build that cannot even report its version is never used.
        python
            .version(&program, Duration::from_secs(30))
            .await
            .map_err(|_| format!("yt-dlp {tag} failed its self-check"))?;
        move_folder(&partial, &dest).await
    }
    .await;
    cleaned(&partial, installed)?;
    prune(&group);
    Ok(())
}

/// The waits between tries to move a folder, about half a minute in all
/// (`ToolManager.moveFolder`): on Windows a virus scanner, or the program
/// just started from the folder as it exits, can hold a file in it for a
/// while, and the rename is denied ("Access is denied", errno 5).
const MOVE_WAITS: [Duration; 7] = [
    Duration::from_millis(200),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];

/// Renames [from] to [to], trying again after each of [MOVE_WAITS].
pub(crate) async fn move_folder(from: &Path, to: &Path) -> Result<(), String> {
    move_after(from, to, &MOVE_WAITS).await
}

/// Renames [from] to [to], trying again after each of [waits].
async fn move_after(from: &Path, to: &Path, waits: &[Duration]) -> Result<(), String> {
    for wait in waits {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => crate::app_debug!("Could not move {} yet, trying again: {e}", from.display()),
        }
        tokio::time::sleep(*wait).await;
    }
    std::fs::rename(from, to).map_err(|e| e.to_string())
}

/// Whether version [a] is newer than [b] (lib/version_order.dart).
#[cfg(any(target_os = "android", target_os = "ios", test))]
fn newer(a: &str, b: &str) -> bool {
    use crate::ytdlp::version_key;
    match (version_key(a), version_key(b)) {
        (Some(a), Some(b)) => a > b,
        (a, b) => a.is_some() && b.is_none(),
    }
}

/// The name of version folder [path].
#[cfg(any(target_os = "android", target_os = "ios"))]
fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Whether a version folder holds the unpacked yt-dlp.
fn unpacked(folder: &Path) -> bool {
    folder.join("_internal").is_dir()
}

/// Removes [partial] when the install that made it fails.
fn cleaned<T>(partial: &Path, result: Result<T, String>) -> Result<T, String> {
    if result.is_err() {
        let _ = std::fs::remove_dir_all(partial);
    }
    result
}

async fn install_ytdlp(components: &Path) -> Result<(), String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return install_zip_app(components).await;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    install_unpacked(components).await
}

/// Installs a newer yt-dlp now, unless a check runs already; whether the
/// one used from the next run on is another.
pub(crate) async fn newer_ytdlp() -> bool {
    let Some(components) = app_root().map(|root| root.join("components")) else {
        return false;
    };
    if CHECKING.swap(true, Ordering::Relaxed) {
        return false;
    }
    let group = components.join("yt-dlp");
    let before = versions(&group).into_iter().next();
    if let Err(e) = install_ytdlp(&components).await {
        crate::app_warn!("could not look for a newer yt-dlp: {e}");
    }
    set_step(String::new());
    CHECKING.store(false, Ordering::Relaxed);
    versions(&group).into_iter().next() != before
}

/// The unpacked build for this computer (yt-dlp_win.zip and the like):
/// the single-file one unpacks itself on every start.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn install_unpacked(components: &Path) -> Result<(), String> {
    let release = release(YTDLP_REPOSITORY, "SHA2-256SUMS", None).await?;
    let tag = safe_tag(&release.tag)?.to_owned();
    let group = components.join("yt-dlp");
    let all = versions(&group);
    if all.iter().any(|v| unpacked(v)) {
        for old in all.iter().filter(|v| !unpacked(v)) {
            let _ = std::fs::remove_dir_all(old);
        }
    }
    let mut dest = group.join(&tag);
    if dest.join(FAILED_MARKER).exists() {
        return Ok(());
    }
    if dest.join(exe("yt-dlp")).exists() {
        if unpacked(&dest) {
            return Ok(());
        }
        dest = group.join(format!("{tag}-dir"));
        if dest.join(FAILED_MARKER).exists() || dest.join(exe("yt-dlp")).exists() {
            return Ok(());
        }
    }
    crate::app_info!("downloading yt-dlp {tag}");
    set_step(message("Downloading yt-dlp {0}…", &[&tag]));
    let asset = ytdlp_asset();
    let sha256 = signed_sha256(&tag, asset).await?;
    let (_, url, _) = release.asset(asset)?;
    let partial = PathBuf::from(format!("{}.partial", dest.display()));
    let _ = std::fs::remove_dir_all(&partial);
    let installed = async {
        let archive = download_verified(
            url,
            asset,
            Some(&sha256),
            &components.join("downloads"),
            &|_, _| {},
        )
        .await?;
        crate::zip::extract(&archive, &partial, crate::zip::Budget::LARGE)?;
        let _ = std::fs::remove_file(&archive);
        if !cfg!(windows) {
            let _ = std::fs::rename(partial.join(ytdlp_in_archive()), partial.join("yt-dlp"));
        }
        let program = partial.join(exe("yt-dlp"));
        if !program.exists() {
            return Err(format!("{asset} has no {}", exe("yt-dlp")));
        }
        executable(&program);
        let check = tokio::time::timeout(
            Duration::from_secs(30),
            tokio::process::Command::new(&program)
                .arg("--version")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| "timed out".to_owned())?
        .map_err(|e| e.to_string())?;
        if !check.status.success() {
            return Err(format!("yt-dlp {tag} failed its self-check"));
        }
        move_folder(&partial, &dest).await
    }
    .await;
    cleaned(&partial, installed)?;
    prune(&group);
    Ok(())
}

/// Keeps the three newest versions of [group].
fn prune(group: &Path) {
    for old in versions(group).iter().skip(3) {
        let _ = std::fs::remove_dir_all(old);
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn install_deno(components: &Path) -> Result<(), String> {
    let package = deno_package();
    let release = release(DENO_REPOSITORY, &format!("{package}.sha256sum"), None).await?;
    let tag = safe_tag(&release.tag)?.to_owned();
    let dest = components.join("deno").join(&tag);
    if dest.join(exe("deno")).exists() {
        return Ok(());
    }
    crate::app_info!("downloading Deno {tag}");
    set_step(message("Downloading Deno {0}…", &[&tag]));
    let (_, url, digest) = release.asset(package)?;
    let digest = digest
        .clone()
        .ok_or_else(|| format!("No trusted SHA-256 digest for {package}"))?;
    let archive = download_verified(
        url,
        package,
        Some(&digest),
        &components.join("downloads"),
        &|_, _| {},
    )
    .await?;
    let partial = PathBuf::from(format!("{}.partial", dest.display()));
    let _ = std::fs::remove_dir_all(&partial);
    let unpacked = (|| {
        crate::zip::extract(&archive, &partial, crate::zip::Budget::LARGE)?;
        let program = partial.join(exe("deno"));
        if !program.exists() {
            return Err(format!("Deno release did not contain {}", exe("deno")));
        }
        executable(&program);
        Ok(())
    })();
    let _ = std::fs::remove_file(&archive);
    let installed = match unpacked {
        Ok(()) => move_folder(&partial, &dest).await,
        Err(e) => Err(e),
    };
    cleaned(&partial, installed)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn executable(program: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = program;
}

/// What a check installs or updates: yt-dlp, Deno, and everything a full
/// check keeps current. A full one is asked for ([force]) or due with
/// automatic [updates]; else only what is missing, Deno once it [rested]
/// after a failed install.
fn plan(
    force: bool,
    updates: bool,
    due: bool,
    yt_missing: bool,
    deno_missing: bool,
    rested: bool,
) -> (bool, bool, bool) {
    let all = force || (updates && due);
    (all || yt_missing, all || (deno_missing && rested), all)
}

/// The version folder name of the newest usable [group] holding [name].
fn version(components: &Path, group: &str, name: &str) -> Option<String> {
    versions(&components.join(group))
        .into_iter()
        .find(|v| v.join(exe(name)).exists())
        .and_then(|v| v.file_name().map(|n| n.to_string_lossy().into_owned()))
        .map(|n| n.trim_end_matches("-dir").to_owned())
}

/// What the components page shows.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ComponentStatus {
    pub yt_dlp: Option<String>,
    pub deno: Option<String>,
    /// An older working yt-dlp is installed to go back to.
    pub can_roll_back: bool,
    pub checking: bool,
    /// The libmpv build in use, where the package names it (Windows).
    pub libmpv: Option<String>,
    /// It is a downloaded one, not the app's own.
    pub libmpv_downloaded: bool,
    /// The build the next start uses, when it is another.
    pub libmpv_next: Option<String>,
}

/// What is being fetched now, as the setup screen says it; empty between
/// downloads.
static STEP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn set_step(step: String) {
    *STEP.lock().expect("lock poisoned by a panic") = step;
}

/// What libmpv says it is, kept once a player or [Components::libmpv] has
/// asked.
static LIBMPV: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Keeps [version], libmpv's own name for itself, for the components page.
pub(crate) fn note_libmpv(version: &str) {
    if !version.trim().is_empty() {
        let _ = LIBMPV.set(version.trim().to_owned());
    }
}

/// yt-dlp and Deno.
#[module]
pub struct Components;

#[module]
impl Components {
    /// Whether yt-dlp is still to be installed and the app should wait for
    /// it on a screen of its own (`_SetupView`). Never in the app tests,
    /// which have no network, nor on a phone, whose yt-dlp comes with its
    /// Python.
    pub fn first_run() -> bool {
        !cfg!(any(target_os = "android", target_os = "ios"))
            && std::env::var_os("LUMTUB_NSH_NO_HARDWARE").is_none()
            && Self::status().yt_dlp.is_none()
    }

    /// Turns Windows' efficiency mode for Lumtub itself on or off.
    pub fn efficiency(on: bool) {
        lumtub_platform::process_tree::lumtub_efficiency_mode(on);
    }

    /// What is being downloaded now, to show as it is.
    pub fn step() -> String {
        STEP.lock().expect("lock poisoned by a panic").clone()
    }

    /// The versions in use.
    pub fn status() -> ComponentStatus {
        let Some(components) = app_root().map(|r| r.join("components")) else {
            return ComponentStatus {
                yt_dlp: None,
                deno: None,
                can_roll_back: false,
                checking: false,
                libmpv: None,
                libmpv_downloaded: false,
                libmpv_next: None,
            };
        };
        #[cfg(windows)]
        let (libmpv, libmpv_downloaded, libmpv_next) = {
            let shown = crate::libmpv_copies::shown();
            (shown.label, shown.downloaded, shown.next)
        };
        #[cfg(not(windows))]
        let (libmpv, libmpv_downloaded, libmpv_next) = (None, false, None);
        ComponentStatus {
            yt_dlp: version(&components, "yt-dlp", "yt-dlp"),
            deno: version(&components, "deno", "deno"),
            can_roll_back: versions(&components.join("yt-dlp")).len() > 1,
            checking: CHECKING.load(Ordering::Relaxed),
            libmpv,
            libmpv_downloaded,
            libmpv_next,
        }
    }

    /// The libmpv in use by its own name, such as `mpv v0.40.0`; empty
    /// when it cannot be loaded. Asked of a bare player off the UI thread
    /// until a video has played.
    pub async fn libmpv() -> String {
        if let Some(known) = LIBMPV.get() {
            return known.clone();
        }
        let asked = http::runtime()
            .spawn_blocking(|| {
                let mpv = crate::mpv::Mpv::new()?;
                let version = mpv.string("mpv-version", 200);
                mpv.destroy();
                version
            })
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        note_libmpv(&asked);
        asked.trim().to_owned()
    }

    /// Installs newer yt-dlp and Deno releases: at once with [force], else
    /// once a day (an hour after a failure) with automatic [updates]. A
    /// missing yt-dlp is installed at once either way, a missing Deno six
    /// hours after an install of it failed. What happened, to show; empty
    /// when nothing was checked.
    pub async fn check(force: bool, updates: bool) -> Result<String, String> {
        on_core(async move {
            // Phones run yt-dlp only with the app's own Python, and no
            // Deno.
            #[cfg(any(target_os = "android", target_os = "ios"))]
            if crate::phone_python::python().await.is_err() {
                return Ok(String::new());
            }
            let phone = cfg!(any(target_os = "android", target_os = "ios"));
            let components = app_root().ok_or("no data folder")?.join("components");
            let stamp = components.join("last_update_check.txt");
            let saved = std::fs::read_to_string(&stamp).unwrap_or_default();
            let failed = saved.contains("failed");
            let single = !phone
                && versions(&components.join("yt-dlp"))
                    .first()
                    .is_some_and(|v| !unpacked(v));
            let age = std::fs::metadata(&stamp)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok());
            let wait = if failed || single {
                RETRY_AFTER
            } else {
                CHECK_EVERY
            };
            let status = Self::status();
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let deno_failed = components.join("deno-failed");
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let rested = std::fs::metadata(&deno_failed)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_none_or(|age| age >= DENO_AFTER);
            #[cfg(any(target_os = "android", target_os = "ios"))]
            let rested = false;
            let (yt_dlp, deno, all) = plan(
                force,
                updates,
                age.is_none_or(|a| a >= wait),
                status.yt_dlp.is_none(),
                status.deno.is_none() && !phone,
                rested,
            );
            if !yt_dlp && !deno {
                return Ok(String::new());
            }
            if CHECKING.swap(true, Ordering::Relaxed) {
                return Ok(String::new());
            }
            let _ = std::fs::create_dir_all(&components);
            let old = components.clone();
            let _ = tokio::task::spawn_blocking(move || remove_old_ffmpeg(&old)).await;
            let mut errors = Vec::new();
            if status.yt_dlp.is_none() {
                set_step(message("First launch: installing yt-dlp…", &[]));
            }
            if yt_dlp && let Err(e) = install_ytdlp(&components).await {
                errors.push(format!("yt-dlp: {e}"));
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if deno {
                match install_deno(&components).await {
                    Ok(()) => {
                        let _ = std::fs::remove_file(&deno_failed);
                    }
                    Err(e) => {
                        let _ = std::fs::write(&deno_failed, b"failed");
                        errors.push(format!("Deno: {e}"));
                    }
                }
            }
            #[cfg(windows)]
            if all && let Err(e) = crate::libmpv_copies::install(&components).await {
                errors.push(format!("libmpv: {e}"));
            }
            CHECKING.store(false, Ordering::Relaxed);
            set_step(String::new());
            let now = format!("{:?}", SystemTime::now());
            // Installing only what was missing is no check for updates.
            if errors.is_empty() && !all {
                Ok(String::new())
            } else if errors.is_empty() {
                let _ = std::fs::write(&stamp, now);
                Ok(message(
                    "Update check complete. New versions take effect after restarting the app.",
                    &[],
                ))
            } else {
                crate::app_warn!("component updates failed: {}", errors.join(" / "));
                if all {
                    let _ = std::fs::write(&stamp, format!("{now} failed"));
                }
                let offline =
                    |e: &String| e.contains("error sending request") || e.ends_with("timed out");
                if errors.iter().all(offline) {
                    return Ok(message(
                        "Couldn't connect. Check your network or proxy.",
                        &[],
                    ));
                }
                Ok(message(
                    "Some components failed to update; current versions are unaffected: {0}",
                    &[&errors.join(" / ")],
                ))
            }
        })
        .await
    }

    /// Uses the app's own libmpv again from the next start on; the
    /// downloaded one is not loaded again.
    pub fn roll_back_libmpv() -> bool {
        #[cfg(windows)]
        return crate::libmpv_copies::roll_back();
        #[cfg(not(windows))]
        false
    }

    /// Stops using the newest yt-dlp, as after a nightly build broke
    /// playback; it is not installed again.
    pub fn roll_back() -> bool {
        let Some(group) = app_root().map(|r| r.join("components").join("yt-dlp")) else {
            return false;
        };
        let all = versions(&group);
        all.len() > 1 && std::fs::write(all[0].join(FAILED_MARKER), b"rolled back").is_ok()
    }
}

/// Removes the ffmpeg that earlier versions installed for downloads; the
/// core joins and cuts streams now.
fn remove_old_ffmpeg(components: &Path) {
    let ffmpeg = components.join("ffmpeg");
    if ffmpeg.is_dir()
        && let Err(e) = std::fs::remove_dir_all(&ffmpeg)
    {
        crate::app_warn!("Could not remove the old ffmpeg: {}", e.kind());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_missing_is_installed_without_a_due_check() {
        // Updates off: nothing to do while both are there.
        assert_eq!(
            plan(false, false, true, false, false, true),
            (false, false, false)
        );
        assert_eq!(
            plan(false, false, true, true, false, true),
            (true, false, false)
        );
        // A Deno that failed to install waits.
        assert_eq!(
            plan(false, true, false, false, true, false),
            (false, false, false)
        );
        assert_eq!(
            plan(false, true, false, false, true, true),
            (false, true, false)
        );
        assert_eq!(
            plan(false, true, true, false, false, true),
            (true, true, true)
        );
        assert_eq!(
            plan(true, false, false, false, false, false),
            (true, true, true)
        );
    }

    #[test]
    fn only_the_old_ffmpeg_is_removed() {
        let dir = std::env::temp_dir().join(format!("lumtub-ffmpeg-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("ffmpeg/1.0")).unwrap();
        std::fs::create_dir_all(dir.join("deno")).unwrap();
        remove_old_ffmpeg(&dir);
        assert!(!dir.join("ffmpeg").exists());
        assert!(dir.join("deno").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_is_moved_and_a_held_one_is_given_up_after_the_waits() {
        let dir = std::env::temp_dir().join(format!("lumtub-move-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("from")).unwrap();
        let waits = [Duration::from_millis(1); 2];
        let run = lumtub_net::http::runtime();
        run.block_on(move_after(&dir.join("from"), &dir.join("to"), &waits))
            .unwrap();
        assert!(dir.join("to").exists());
        // Nothing to move stays an error once the waits are used.
        let missing = run.block_on(move_after(&dir.join("from"), &dir.join("x"), &waits));
        assert!(missing.is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_sums_and_refuses_odd_tags() {
        let hash = "ab".repeat(32);
        let sums = format!("{hash}  yt-dlp_win.zip\n{hash} *deno.zip\nnot a line\n");
        let read = parse_sums(&sums);
        assert_eq!(read.len(), 2);
        assert_eq!(read[1].1, "deno.zip");
        assert!(safe_tag("2026.12.14.232641").is_ok());
        assert!(safe_tag("../x").is_err());
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("2026.12.09.232724", "2026.9.30"));
        assert!(!newer("2026.12.09.232724", "2026.12.09.232724"));
        assert!(!newer("2026.11.1", "2026.12.1"));
        assert!(newer("2026.11.1", "notes"));
    }

    /// Against GitHub (CI runs it with `--ignored`): the latest releases
    /// install, verified, and run.
    #[test]
    #[ignore]
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn installs_ytdlp_and_deno_from_github() {
        let components =
            std::env::temp_dir().join(format!("lumtub-components-{}", std::process::id()));
        http::runtime().block_on(async {
            install_ytdlp(&components).await.unwrap();
            install_deno(&components).await.unwrap();
        });
        assert!(version(&components, "yt-dlp", "yt-dlp").is_some());
        assert!(version(&components, "deno", "deno").is_some());
        std::fs::remove_dir_all(components).unwrap();
    }
}
