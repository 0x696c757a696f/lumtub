//! Lumtub's own updates (lib/app_updater.dart): the newest release, the
//! package for this build, its download and the three signatures the
//! core checks, then the install once Lumtub has closed.
//!
//! The NSH build ships on Windows as a zip of its package folder and an
//! installer of it for each of x64, x64-v3 and Arm,
//! `Lumtub_<version>_nsh-windows-x64.zip` and `-setup.exe` (`-x64-v3`,
//! `-arm64`), on the Mac as a disk image
//! for each processor, `Lumtub_<version>_nsh-macos-arm64.dmg` and
//! `-x64.dmg`, on Linux as an AppImage, `Lumtub_<version>_nsh-linux-x64.AppImage`,
//! and on Android as an APK for each processor, `Lumtub_<version>_nsh-android.apk`
//! (arm64-v8a), `-armeabi-v7a.apk` and `-x86_64.apk`, each with its `.sig` beside it, built with
//! `LUMTUB_PACKAGE` (`nsh-windows-x64` and so on, `nsh-macos` for both Mac packages,
//! `nsh-linux-x64`, `nsh-android` or `nsh-android-<abi>`),
//! `LUMTUB_VERSION` and `LUMTUB_BUILT` (.github/workflows/build.yml). A
//! formal release's packages have no `nsh-`: they are named as the Flutter
//! app's, which updates itself to them, and a test build moves on to them. A
//! build made without them is never offered an update it could install. The
//! zip is unpacked over the folder by a script that waits for Lumtub to end,
//! as the Flutter app's portable package is; a copy the installer put there
//! downloads the newer installer and runs it, as the Flutter app's does; the
//! disk image's app takes the
//! place of the running one's bundle, as the Flutter app's Mac build does
//! (`replaceMacApp`), and Lumtub opens again once this one has ended; the
//! AppImage takes the place of the running one's file by a rename
//! (`replaceAppImage`), when the folder it is in can be written; the APK
//! goes to Android's installer, which asks the user, and stays ready until
//! it is installed, across launches.

#[cfg(any(windows, test))]
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_extractor::feed;
#[cfg(any(windows, test))]
use lumtub_ffi::lumtub_string_free;
#[cfg(any(windows, test))]
use lumtub_net::update::lumtub_update_launch;
use lumtub_net::{http, signing, update};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::components::{download_verified, safe_tag};
use crate::youtube::message;
use crate::ytdlp::app_root;

const REPOSITORY: &str = "0x696c757a696f/lumtub";

/// How NSH test builds' tags end, `v<version>-nsh`: they ship as
/// prereleases (build.yml), which the Flutter app's updater, reading
/// `releases/latest`, never sees.
const TAG_END: &str = "-nsh";

/// How test builds' packages begin; a formal release's have the names the
/// Flutter app's updater looks for ([formal_name]).
const TEST: &str = "nsh-";

/// The package CI built, `nsh-windows-x64`, `nsh-macos`, `nsh-linux-x64` or
/// `nsh-android`, without `nsh-` in a formal release; empty for builds made
/// outside CI.
const BUILT_PACKAGE: &str = match option_env!("LUMTUB_PACKAGE") {
    Some(package) => package,
    None => "",
};

/// The package this build is, `nsh-windows-x64`, `nsh-macos-arm64`,
/// `macos-x64` and so on; empty for builds made outside CI. The Mac's universal
/// package is built once for both processors and shipped thinned to each
/// (`nsh-shell/ci/macos-package.sh`), so each half names its own.
pub(crate) const PACKAGE: &str = if same(BUILT_PACKAGE, "nsh-macos") {
    if cfg!(target_arch = "aarch64") {
        "nsh-macos-arm64"
    } else {
        "nsh-macos-x64"
    }
} else if same(BUILT_PACKAGE, "macos") {
    if cfg!(target_arch = "aarch64") {
        "macos-arm64"
    } else {
        "macos-x64"
    }
} else {
    BUILT_PACKAGE
};

/// The name a formal release gives [package]'s file: the test build's
/// without `nsh-`, Android's with its processor. The Mac's says the oldest
/// macOS it runs on: an older Flutter app looks for `macos-arm64`, finds
/// none and is not replaced by an app its macOS cannot start.
fn formal_name(package: &str) -> String {
    let name = package.strip_prefix(TEST).unwrap_or(package);
    if name == "android" {
        "android-arm64-v8a".to_owned()
    } else if let Some(processor) = name.strip_prefix("macos-") {
        format!("macos14-{processor}")
    } else {
        name.to_owned()
    }
}

/// The package whose file updates this copy: [PACKAGE], or for a Windows
/// copy the installer put in [folder] (its uninstaller is there) the
/// installer, `<package>-setup`. The installer and the zip hold one build.
fn package_in(package: &str, folder: Option<&Path>) -> String {
    let installed = formal_name(package).starts_with("windows-")
        && folder.is_some_and(|f| f.join("unins000.exe").is_file());
    if installed {
        format!("{package}-setup")
    } else {
        package.to_owned()
    }
}

/// [package_in] for the running program, found once.
fn update_package() -> &'static str {
    static FOUND: LazyLock<String> = LazyLock::new(|| {
        let exe = std::env::current_exe().ok();
        package_in(PACKAGE, exe.as_deref().and_then(Path::parent))
    });
    &FOUND
}

/// Whether [a] and [b] are the same text, in a constant.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// The running version, such as `0.2.93-1a2b3c4`; builds made outside CI
/// have none, so no release is newer than they are.
pub(crate) const VERSION: &str = match option_env!("LUMTUB_VERSION") {
    Some(version) => version,
    None => "dev",
};

/// When this build's commit was made, from CI.
const BUILT: Option<&str> = option_env!("LUMTUB_BUILT");

fn user_agent() -> String {
    format!("Lumtub/{VERSION}")
}

/// Whether this build can install updates itself: on the Mac only from a
/// bundle in a folder Lumtub may write, as the Flutter app's `macApp`, and
/// on Linux only from an AppImage in one (`appImage`).
fn can_install() -> bool {
    let here = cfg!(windows)
        || cfg!(target_os = "android")
        || (cfg!(target_os = "macos") && mac_app().is_some())
        || (cfg!(target_os = "linux") && app_image().is_some());
    here && !PACKAGE.is_empty() && BUILT.is_some_and(|b| update::unix_seconds(b).is_some())
}

/// [path] with [suffix] after its last component, as an OS string, so a
/// name that is not UTF-8 stays whole.
fn beside(path: impl AsRef<Path>, suffix: &str) -> PathBuf {
    let mut name = path.as_ref().as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The shell text that waits for the process in `$1` to end, at most 60 s,
/// and then runs [then].
fn after_exit(then: &str) -> String {
    format!(
        r#"n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 300 ]; do sleep 0.2; n=$((n+1)); done; {then}"#
    )
}

/// Makes a file of its own in [folder] and removes it: whether Lumtub may
/// write there.
fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".lumtub-write-test-{}", std::process::id()));
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    if made {
        let _ = std::fs::remove_file(probe);
    }
    made
}

/// The file name ending of [package]'s update: the Mac's disk image, the
/// Linux AppImage, the Android APK, the Windows installer, else the zip.
fn package_ending(package: &str) -> &'static str {
    let name = formal_name(package);
    if name.ends_with("-setup") {
        ".exe"
    } else if name.starts_with("macos") {
        ".dmg"
    } else if name.starts_with("linux-") {
        ".AppImage"
    } else if name.starts_with("android-") {
        ".apk"
    } else {
        ".zip"
    }
}

/// Whether the folder holding [file] can be written, so that [file] can be
/// replaced (`canReplace`).
fn can_replace(file: &Path) -> bool {
    file.parent().is_some_and(writable)
}

/// The AppImage file this Linux build runs from, which an update replaces,
/// when Lumtub may write the folder it is in: one a package manager put in
/// a system folder is updated by that package manager (`AppUpdater.appImage`).
/// Asked once.
#[cfg(target_os = "linux")]
fn app_image() -> Option<PathBuf> {
    static IMAGE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let path = PathBuf::from(std::env::var_os("APPIMAGE")?);
            (path.is_absolute()
                && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file())
                && can_replace(&path))
            .then_some(path)
        })
        .clone()
}

#[cfg(not(target_os = "linux"))]
fn app_image() -> Option<PathBuf> {
    None
}

/// The app bundle this Mac build runs from, which an update replaces, when
/// Lumtub may write the folder it is in; none on a disk image, elsewhere
/// or when the folder is the system's (`AppUpdater.macApp`). Asked once.
#[cfg(target_os = "macos")]
fn mac_app() -> Option<PathBuf> {
    static APP: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    APP.get_or_init(|| {
        let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
        // `<App>.app/Contents/MacOS/<exe>`.
        let app = exe.parent()?.parent()?.parent()?.to_path_buf();
        if app.extension().is_none_or(|e| e != "app") || app.starts_with("/Volumes") {
            return None;
        }
        writable(app.parent()?).then_some(app)
    })
    .clone()
}

#[cfg(not(target_os = "macos"))]
fn mac_app() -> Option<PathBuf> {
    None
}

/// A file of a release.
#[derive(Clone, Debug, PartialEq)]
struct Asset {
    name: String,
    url: String,
    /// The SHA-256 GitHub lists, when it does.
    digest: Option<String>,
}

/// A release newer than the running build.
#[derive(Clone, Debug, PartialEq)]
struct Release {
    version: String,
    page: String,
    asset: Option<Asset>,
    /// The asset's `.sig` file.
    signature: Option<String>,
}

#[derive(Default)]
struct State {
    checking: bool,
    available: Option<Release>,
    /// 0 to 1 while downloading.
    progress: Option<f64>,
    /// The verified package, installed when Lumtub closes.
    ready: Option<PathBuf>,
    ready_version: Option<String>,
    downloading: Option<String>,
    /// The home page's notice the user closed.
    dismissed: Option<String>,
    error: String,
    install_error: String,
    /// A version whose package failed its signature check; it is not
    /// downloaded again.
    rejected: Option<String>,
    /// GitHub's ETag for the last answer and that answer, so an unchanged
    /// one (HTTP 304) costs no rate limit.
    etag: Option<String>,
    latest: Option<Value>,
    /// Set when a download was asked for while another one ran.
    again: bool,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

fn folder() -> Option<PathBuf> {
    Some(app_root()?.join("cache").join("updates"))
}

fn notice_file() -> Option<PathBuf> {
    Some(app_root()?.join("cache").join("update-notice.txt"))
}

/// Whether [name], from GitHub's answer, is a plain package file name
/// that stays inside the update folder.
fn safe_name(name: &str) -> bool {
    name.strip_prefix("Lumtub_").is_some_and(|rest| {
        !rest.is_empty()
            && !name.contains("..")
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    })
}

/// [page] when it is this project's page on GitHub, else its releases.
fn release_page(page: &str) -> String {
    let releases = format!("https://github.com/{REPOSITORY}/releases");
    match reqwest::Url::parse(page) {
        Ok(url)
            if url.scheme() == "https"
                && url.host_str() == Some("github.com")
                && url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && url.path().starts_with(&format!("/{REPOSITORY}/releases")) =>
        {
            url.to_string()
        }
        _ => releases,
    }
}

/// A release shaped like the API's for [tag], listing the package for
/// [package] and its `.sig` file by the names releases give them.
fn release_of_tag(tag: &str, package: &str, published: Option<&str>) -> Value {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let (version, package) = match version.strip_suffix(TAG_END) {
        Some(version) => (version, package.to_owned()),
        None => (version, formal_name(package)),
    };
    let base = format!("https://github.com/{REPOSITORY}/releases/download/{tag}");
    let file = format!("Lumtub_{version}_{package}{}", package_ending(&package));
    let mut release = json!({
        "tag_name": format!("v{version}"),
        "html_url": format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
        "assets": [],
    });
    if let Some(published) = published {
        release["published_at"] = json!(published);
    }
    if !package.is_empty() {
        release["assets"] = json!([
            {"name": file, "browser_download_url": format!("{base}/{file}")},
            {"name": format!("{file}.sig"), "browser_download_url": format!("{base}/{file}.sig")},
        ]);
    }
    release
}

/// The update [release] (GitHub's JSON) offers a build of [current] made
/// at [built]: newer, with the file for [package] as a test build or a
/// formal release names it. The core decides. What a formal release has for
/// `macos-arm64` is not for this build: 0.2.96, for Flutter copies that
/// cannot go straight to this app.
fn offer_of(release: &Value, current: &str, built: Option<i64>, package: &str) -> Option<Release> {
    let offer = update::offer(release, current, built, package, true)?;
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let ending = package_ending(package);
    let formal = formal_name(package);
    let own = if is_test(package) { package } else { &formal };
    let ends = [own, &formal].map(|name| format!("_{name}{ending}"));
    let assets = release.get("assets").and_then(Value::as_array);
    let found = assets.filter(|_| !package.is_empty()).and_then(|assets| {
        assets.iter().find(|asset| {
            asset
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| {
                    ends.iter().any(|end| name.ends_with(end))
                        && update::package_version(name) == Some(offer.version)
                })
        })
    });
    Some(Release {
        version: offer.version.to_owned(),
        page: offer.page.to_owned(),
        asset: found.and_then(|asset| {
            Some(Asset {
                name: text(asset, "name")?,
                url: text(asset, "browser_download_url")?,
                digest: text(asset, "digest")
                    .and_then(|d| d.strip_prefix("sha256:").map(str::to_ascii_lowercase)),
            })
        }),
        signature: found
            .and_then(|asset| update::signature_of(release, asset))
            .and_then(|s| text(s, "browser_download_url")),
    })
}

/// Why the package [file] (listed as [name]) fails its `.sig` file, or
/// nothing when all three signatures hold. With [version] (the release
/// offered) the name must carry it and be newer than [current], so a
/// signed older package cannot be passed off as an update. Reads the
/// whole package: not on the UI thread.
fn verify(file: &Path, name: &str, version: &str, current: &str) -> Result<(), String> {
    let numeric = current.strip_prefix('v').unwrap_or(current);
    if numeric.split('.').take(3).count() == 3
        && numeric
            .split('.')
            .take(2)
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        update::check_package(name, version, current)?;
    }
    let signature = beside(file, ".sig");
    signing::verify_file(&file.to_string_lossy(), name, &signature.to_string_lossy())
}

async fn verified(file: PathBuf, name: String, version: String) -> Result<(), String> {
    http::runtime()
        .spawn_blocking(move || verify(&file, &name, &version, VERSION))
        .await
        .map_err(|e| e.to_string())?
}

fn discard(file: &Path) {
    for path in [file.to_owned(), beside(file, ".sig")] {
        let _ = std::fs::remove_file(path);
    }
}

fn name_of(file: &Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The version in a package's file name, `Lumtub_<version>_<package>`.
fn version_of(name: &str) -> Option<&str> {
    update::package_version(name)
}

/// Whether [name] is a package (or its `.sig`) of another version than
/// the running one, which may still be installed.
fn waiting(name: &str) -> bool {
    let package = name.strip_suffix(".sig").unwrap_or(name);
    version_of(package).is_some_and(|v| {
        v != VERSION && !package.ends_with(".download") && !package.ends_with(".ps1")
    })
}

/// The newest release for this build as the API would describe it, from
/// github.com's pages: for a test build its tag and time from the releases
/// feed, for a formal one the tag the latest release's page is at; and the
/// package for this build by name.
async fn release_from_pages() -> Result<Value, String> {
    let page = if is_test(PACKAGE) {
        "releases.atom"
    } else {
        "releases/latest"
    };
    let answer = http::client()
        .get(format!("https://github.com/{REPOSITORY}/{page}"))
        .header("User-Agent", user_agent())
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !answer.status().is_success() {
        return Err(format!("HTTP {}", answer.status().as_u16()));
    }
    if !is_test(PACKAGE) {
        let tag = answer.url().path().rsplit('/').next().unwrap_or_default();
        if safe_tag(tag).is_err() {
            return Ok(json!({}));
        }
        // The feed dates the release: a rebuild keeps its version number.
        let feed = http::client()
            .get(format!("https://github.com/{REPOSITORY}/releases.atom"))
            .header("User-Agent", user_agent())
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        let published = match feed {
            Ok(feed) => http::read_text(feed).await,
            Err(_) => None,
        }
        .and_then(|atom| feed::release_updated(&atom, tag));
        return Ok(release_of_tag(tag, update_package(), published.as_deref()));
    }
    let atom = http::read_text(answer).await.ok_or("No answer")?;
    let Some(tag) = newest_tag_in(&atom) else {
        return Ok(json!({}));
    };
    let published = feed::release_updated(&atom, tag);
    Ok(release_of_tag(tag, update_package(), published.as_deref()))
}

/// Whether [package] is a test build's. One is offered the newest test
/// build or formal release; a formal one formal releases only.
fn is_test(package: &str) -> bool {
    package.starts_with(TEST)
}

/// The first of [tags] (newest first) with the highest version number: the
/// Flutter app's releases, published among the test builds, have lower ones.
fn highest<T>(tags: impl Iterator<Item = (T, [u64; 3])>) -> Option<T> {
    tags.reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map(|(found, _)| found)
}

/// The newest tag, of a test build or a formal release, a github.com
/// releases feed links to.
fn newest_tag_in(atom: &str) -> Option<&str> {
    let marker = format!("/{REPOSITORY}/releases/tag/");
    highest(atom.match_indices(&marker).filter_map(|(at, _)| {
        let rest = &atom[at + marker.len()..];
        let tag = &rest[..rest.find('"')?];
        safe_tag(tag).ok()?;
        Some((tag, update::numbers(tag)?))
    }))
}

/// The newest test build or formal release in GitHub's list of releases
/// (newest first), its tag named by the version it carries; an empty release
/// when there is none.
fn newest_of(releases: &Value) -> Value {
    let is = |release: &Value, key: &str| release.get(key).and_then(Value::as_bool) == Some(true);
    let found = releases.as_array().and_then(|all| {
        highest(all.iter().filter_map(|release| {
            let tag = release.get("tag_name")?.as_str()?;
            let offered =
                !is(release, "draft") && (tag.ends_with(TAG_END) || !is(release, "prerelease"));
            offered.then_some((release, update::numbers(tag)?))
        }))
    });
    let Some(found) = found else {
        return json!({});
    };
    let mut release = found.clone();
    if let Some(tag) = found.get("tag_name").and_then(Value::as_str) {
        release["tag_name"] = json!(tag.strip_suffix(TAG_END).unwrap_or(tag));
    }
    release
}

/// The newest release for this build from the API: for a test build out of
/// the list of releases, for a formal one the latest. When the API limits
/// this address, from github.com's pages (a package found that way is still
/// checked against its signatures).
async fn latest_release() -> Result<Value, String> {
    let (etag, kept) = {
        let s = state();
        (s.etag.clone(), s.latest.clone())
    };
    let asked = if is_test(PACKAGE) {
        "releases?per_page=30"
    } else {
        "releases/latest"
    };
    let mut request = http::client()
        .get(format!("https://api.github.com/repos/{REPOSITORY}/{asked}"))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", user_agent())
        .timeout(Duration::from_secs(15));
    if let (Some(etag), Some(_)) = (&etag, &kept) {
        request = request.header("If-None-Match", etag);
    }
    let response = request.send().await.map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    if status == 304
        && let Some(kept) = kept
    {
        return Ok(kept);
    }
    if status == 403 || status == 429 {
        crate::app_info!("GitHub API answered {status}; reading the releases from github.com");
        return release_from_pages().await.map_err(|e| {
            crate::app_debug!("Could not read the release from github.com: {e}");
            message(
                "GitHub is limiting update checks from this network for now (HTTP {0}); try again later or use another proxy",
                &[&status.to_string()],
            )
        });
    }
    if status != 200 {
        return Err(message(
            "GitHub could not be asked for updates (HTTP {0}); try again later",
            &[&status.to_string()],
        ));
    }
    let etag = response
        .headers()
        .get("etag")
        .and_then(|e| e.to_str().ok())
        .map(str::to_owned);
    let bytes = http::read_capped(response)
        .await
        .ok_or("The release was cut off")?;
    let answer: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let release = match answer {
        Value::Array(_) => newest_of(&answer),
        Value::Object(_) => answer,
        _ => return Err("Invalid GitHub release response".into()),
    };
    let mut s = state();
    s.latest = Some(release.clone());
    s.etag = etag;
    Ok(release)
}

/// The package for [offer] left in the update folder by an earlier run,
/// when it still passes its checks: it becomes ready without being
/// downloaded again.
async fn adopt(offer: &Release) {
    let Some(asset) = offer.asset.as_ref().filter(|a| safe_name(&a.name)) else {
        return;
    };
    {
        let s = state();
        if s.ready_version.as_deref() == Some(&offer.version)
            || s.rejected.as_deref() == Some(&offer.version)
            || s.progress.is_some()
        {
            return;
        }
    }
    let Some(file) = folder().map(|f| f.join(&asset.name)) else {
        return;
    };
    let plain = |p: &Path| {
        std::fs::symlink_metadata(p)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
    };
    // Only plain files: a link could point the check at one file and the
    // install at another.
    if !plain(&file) || !plain(&beside(&file, ".sig")) {
        return;
    }
    if let Err(error) = verified(file.clone(), asset.name.clone(), offer.version.clone()).await {
        crate::app_warn!(
            "The Lumtub {} package kept from before failed its check: {error}",
            offer.version
        );
        discard(&file);
        return;
    }
    let old = {
        let mut s = state();
        s.ready_version = Some(offer.version.clone());
        s.ready.replace(file.clone())
    };
    if let Some(old) = old.filter(|o| o != &file) {
        discard(&old);
    }
    crate::app_info!(
        "Lumtub {} was downloaded before; it installs when Lumtub closes",
        offer.version
    );
}

/// Deletes what the update folder holds besides the ready package and the
/// package of the release available, with their signatures.
fn prune() {
    let Some(folder) = folder() else {
        return;
    };
    let keep: Vec<String> = {
        let s = state();
        s.ready
            .iter()
            .map(|r| name_of(r))
            .chain(
                s.available
                    .iter()
                    .filter_map(|a| a.asset.as_ref().map(|a| a.name.clone())),
            )
            .collect()
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let package = name.strip_suffix(".sig").unwrap_or(&name);
        if keep.iter().any(|k| k == &name || k == package) {
            continue;
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

/// Whether setup.log is of the installer of [version].
fn installed_version(log: &str, version: &str) -> bool {
    log.lines()
        .find_map(|line| line.split_once("Original Setup EXE:"))
        .and_then(|(_, path)| path.rsplit(['\\', '/']).next())
        .is_some_and(|name| name.trim().starts_with(&format!("Lumtub_{version}_")))
}

/// The last [lines] of [text].
fn tail(text: &str, lines: usize) -> String {
    let mut last: Vec<&str> = text.lines().rev().take(lines).collect();
    last.reverse();
    last.join("\n")
}

/// Removes the packages of updates already installed, after logging how
/// the last install went (update.log). A package of another version than
/// this one, not installed yet, stays with its signature until the first
/// check says whether it is still the one to install.
fn clean_up() {
    let Some(folder) = folder() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    let read = |name: &str| {
        std::fs::read(folder.join(name))
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    };
    let outcome = read("update.log");
    let last = outcome.as_deref().map(|text| {
        text.lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or_default()
            .trim()
    });
    if let Some(last) = last {
        crate::app_info!("Last Lumtub update: {last}");
    }
    if !last.is_some_and(|l| l.ends_with(" updated"))
        && let Some(setup) = read("setup.log")
    {
        // The installer notes success only where no link lies on the way; a
        // package of the version running did install all the same.
        if last.is_none() && installed_version(&setup, VERSION) {
            crate::app_info!("Last Lumtub update: {} installed", VERSION);
        } else {
            crate::app_warn!(
                "Lumtub update did not finish; installer log ends with:\n{}",
                lumtub_platform::redact::redact_for_sharing(&tail(&setup, 8))
            );
        }
    }
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_file())
            && !waiting(&entry.file_name().to_string_lossy())
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Removes from [folder], the program's, what the Flutter app's package had
/// there that this one has not (about 130 MB), when this app's zip was
/// unpacked over it. Tried again at the next start while flutter_windows.dll
/// is there.
#[cfg(any(windows, test))]
fn remove_flutter_files(folder: &Path) {
    if !folder.join("flutter_windows.dll").is_file() {
        return;
    }
    let names = include_str!("../flutter-files.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    for name in names {
        let _ = match name.strip_suffix('/') {
            Some(name) => std::fs::remove_dir_all(folder.join(name)),
            None => std::fs::remove_file(folder.join(name)),
        };
    }
    // Only when nothing else is in it.
    let _ = std::fs::remove_dir(folder.join("data"));
    crate::app_info!("Removed the files of the Flutter version");
}

async fn check_now(download: bool, automatic: bool) {
    {
        let mut s = state();
        if s.checking {
            return;
        }
        s.checking = true;
        s.error.clear();
    }
    let result = async {
        let release = latest_release().await?;
        let built = BUILT.and_then(update::unix_seconds);
        let offer = offer_of(&release, VERSION, built, update_package());
        let stale = {
            let mut s = state();
            s.available = offer.clone();
            match offer {
                None => {
                    s.ready_version = None;
                    s.ready.take()
                }
                Some(_) => None,
            }
        };
        if let Some(stale) = stale {
            discard(&stale);
        }
        if let Some(offer) = &offer {
            adopt(offer).await;
        }
        if state().progress.is_none() {
            prune();
        }
        match &offer {
            Some(offer) => crate::app_info!("Lumtub update available: {}", offer.version),
            None => crate::app_info!("Lumtub is up to date ({VERSION})"),
        }
        Ok::<(), String>(())
    }
    .await;
    {
        let mut s = state();
        if let Err(error) = result {
            crate::app_warn!("Could not check Lumtub updates: {error}");
            s.error = error;
        }
        s.checking = false;
    }
    // An automatic check does not download over mobile data.
    if download && state().available.is_some() {
        if automatic && crate::ahead::metered() {
            crate::app_info!("The connection is metered; the update is not downloaded yet");
            return;
        }
        download_now().await;
    }
}

/// Fetches the package's `.sig` and checks it in the core; deletes the
/// package when the signatures do not hold.
async fn verify_signature(file: &Path, release: &Release) -> Result<(), (bool, String)> {
    let name = name_of(file);
    let fetched = async {
        let url = release
            .signature
            .as_deref()
            .and_then(|u| reqwest::Url::parse(u).ok())
            .filter(|u| u.scheme() == "https" && u.host_str() == Some("github.com"))
            .ok_or_else(|| "The update has no signature".to_owned())?;
        let response = http::client()
            .get(url)
            .header("User-Agent", user_agent())
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!(
                "Signature download failed: HTTP {}",
                response.status().as_u16()
            ));
        }
        let bytes = http::read_capped(response)
            .await
            .ok_or("The signature was cut off")?;
        std::fs::write(beside(file, ".sig"), bytes).map_err(|e| e.to_string())
    }
    .await;
    // A signature that does not hold is final; a failed fetch may be tried
    // again.
    let checked = match fetched {
        Ok(()) => verified(file.to_owned(), name, release.version.clone())
            .await
            .map_err(|e| (true, e)),
        Err(e) => Err((false, e)),
    };
    checked.inspect_err(|_| discard(file))
}

/// Downloads and verifies the available package. While another download
/// runs, the newest release is downloaded once that one ends.
async fn download_now() {
    let release = {
        let s = state();
        s.available.clone()
    };
    let Some(release) = release else {
        return;
    };
    let Some(asset) = release.asset.clone().filter(|_| can_install()) else {
        return;
    };
    if !safe_name(&asset.name) {
        crate::app_warn!(
            "Lumtub {} has a package name that is not allowed: {}",
            release.version,
            asset.name
        );
        return;
    }
    {
        let mut s = state();
        if s.progress.is_some() {
            if s.downloading.as_deref() != Some(&release.version) {
                s.again = true;
            }
            return;
        }
        if s.rejected.as_deref() == Some(&release.version)
            || s.ready_version.as_deref() == Some(&release.version)
        {
            return;
        }
        s.again = false;
        s.downloading = Some(release.version.clone());
        s.progress = Some(0.0);
        s.error.clear();
    }
    let result = async {
        let into = folder().ok_or("no data folder")?;
        // Whole percents, at most four a second: each one redraws the page.
        let shown = Mutex::new((-1i64, Instant::now()));
        let progress = |received: u64, total: Option<u64>| {
            let Some(total) = total.filter(|t| *t > 0) else {
                return;
            };
            let percent = (received.saturating_mul(100) / total) as i64;
            let mut last = shown.lock().expect("lock poisoned by a panic");
            if percent == last.0 || (percent < 100 && last.1.elapsed() < Duration::from_millis(250))
            {
                return;
            }
            *last = (percent, Instant::now());
            state().progress = Some(percent as f64 / 100.0);
        };
        let file = download_verified(
            &asset.url,
            &asset.name,
            asset.digest.as_deref(),
            &into,
            &progress,
        )
        .await?;
        if let Err((final_, error)) = verify_signature(&file, &release).await {
            if final_ {
                state().rejected = Some(release.version.clone());
            }
            return Err(error);
        }
        Ok::<PathBuf, String>(file)
    }
    .await;
    let old = {
        let mut s = state();
        s.progress = None;
        s.downloading = None;
        match result {
            Ok(file) => {
                s.ready_version = Some(release.version.clone());
                crate::app_info!(
                    "Lumtub {} downloaded; it installs when Lumtub closes",
                    release.version
                );
                s.ready.replace(file.clone()).filter(|o| o != &file)
            }
            Err(error) => {
                crate::app_warn!("Could not download the Lumtub update: {error}");
                s.error = error;
                None
            }
        }
    };
    if let Some(old) = old {
        discard(&old);
    }
    let again = {
        let mut s = state();
        let again = std::mem::take(&mut s.again);
        again
            && s.available
                .as_ref()
                .is_some_and(|a| a.version != release.version)
    };
    if again {
        Box::pin(download_now()).await;
    } else {
        prune();
    }
}

/// Has the core start the installer [package] into [folder]: it checks the
/// signatures again through a handle it holds, asks for administrator rights
/// when the folder needs them, and the installer waits for this process to
/// end (`lumtub_update_launch`).
#[cfg(any(windows, test))]
fn launch_setup(package: &Path, folder: &Path, relaunch: bool) -> Result<(), String> {
    let ask = json!({
        "package": package.to_string_lossy(),
        "folder": folder.to_string_lossy(),
        "processId": std::process::id(),
        "relaunch": relaunch,
        "name": name_of(package),
        "signature": beside(package, ".sig").to_string_lossy(),
    })
    .to_string();
    // SAFETY: `ask` is that many readable bytes of UTF-8 for the call.
    let answer = unsafe { lumtub_update_launch(ask.as_ptr(), ask.len()) };
    if answer.is_null() {
        return Err("The installer was not started".to_owned());
    }
    // SAFETY: a non-null answer is a NUL-terminated string the core made
    // with `CString::into_raw`; it stays valid until freed below.
    let read = serde_json::from_slice::<Value>(unsafe { CStr::from_ptr(answer) }.to_bytes());
    // SAFETY: `answer` came from the core and is freed once, here.
    unsafe { lumtub_string_free(answer) };
    let read = read.map_err(|e| e.to_string())?;
    match read.get("error").and_then(Value::as_str) {
        Some(error) if read["elevated"] == true && read["rejected"] != true => {
            crate::app_warn!("The installer did not start as administrator: {error}");
            Err(message(
                "Administrator rights are needed to install into this folder",
                &[],
            ))
        }
        Some(error) => Err(error.to_owned()),
        None => Ok(()),
    }
}

/// Runs the ready installer, or starts the script that unpacks the ready zip
/// over Lumtub's folder once this process has ended, and starts Lumtub again
/// when [relaunch].
#[cfg(windows)]
fn launch(package: &Path, relaunch: bool) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    if name_of(package).ends_with("-setup.exe") {
        let folder = executable.parent().ok_or("Lumtub has no folder")?;
        return launch_setup(package, folder, relaunch);
    }
    let script = update::script(&update::Install {
        package: package.to_string_lossy().into_owned(),
        process_id: std::process::id(),
        executable: executable.to_string_lossy().into_owned(),
        portable: true,
        relaunch,
    });
    let path = package.with_file_name("install-update.ps1");
    // Windows PowerShell reads a script without a byte order mark in the
    // ANSI code page, which garbles a path outside it.
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    update::run_script(&path)
}

/// Puts the app from the verified disk image [package] in place of the
/// running bundle (`replaceMacApp`): the image is copied into a private
/// folder and checked again there, its one app copied next to the bundle
/// and swapped in by renames (the running program keeps its open files),
/// and Lumtub opens again once this process has ended when [relaunch].
/// Lumtub downloads the image itself, so the app carries no quarantine
/// mark and opens without Gatekeeper's first-launch check.
#[cfg(target_os = "macos")]
fn launch(package: &Path, relaunch: bool) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let app = mac_app().ok_or("Lumtub's folder cannot be written")?;
    let run = |program: &str, args: &[&std::ffi::OsStr]| -> Result<(), String> {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "{program} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    };
    let quiet = |program: &str, args: &[&std::ffi::OsStr]| {
        let _ = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    let temporary = |what: &str| -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join(format!(
            "lumtub-update-{what}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    };
    let name = name_of(package);
    let version = version_of(&name).unwrap_or_default().to_owned();
    let held = temporary("image")?;
    let mount = temporary("mount")?;
    let next = beside(&app, ".update");
    let old = beside(&app, ".old");
    let result = (|| {
        let image = held.join(&name);
        std::fs::copy(package, &image).map_err(|e| e.to_string())?;
        std::fs::copy(beside(&package, ".sig"), beside(&image, ".sig"))
            .map_err(|e| e.to_string())?;
        verify(&image, &name, &version, VERSION)?;
        run(
            "/usr/bin/hdiutil",
            &[
                "attach".as_ref(),
                "-nobrowse".as_ref(),
                "-readonly".as_ref(),
                "-noautoopen".as_ref(),
                "-mountpoint".as_ref(),
                mount.as_os_str(),
                image.as_os_str(),
            ],
        )?;
        let copied = (|| {
            let bundles: Vec<PathBuf> = std::fs::read_dir(&mount)
                .map_err(|e| e.to_string())?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "app"))
                .collect();
            let [bundle] = bundles.as_slice() else {
                return Err(format!("The disk image holds {} apps", bundles.len()));
            };
            quiet("/bin/rm", &["-rf".as_ref(), next.as_os_str()]);
            run("/usr/bin/ditto", &[bundle.as_os_str(), next.as_os_str()])
        })();
        quiet(
            "/usr/bin/hdiutil",
            &["detach".as_ref(), "-force".as_ref(), mount.as_os_str()],
        );
        copied?;
        quiet(
            "/usr/bin/xattr",
            &[
                "-dr".as_ref(),
                "com.apple.quarantine".as_ref(),
                next.as_os_str(),
            ],
        );
        quiet("/bin/rm", &["-rf".as_ref(), old.as_os_str()]);
        std::fs::rename(&app, &old).map_err(|e| e.to_string())?;
        if let Err(error) = std::fs::rename(&next, &app) {
            let _ = std::fs::rename(&old, &app);
            return Err(error.to_string());
        }
        quiet("/bin/rm", &["-rf".as_ref(), old.as_os_str()]);
        discard(package);
        Ok(())
    })();
    let _ = std::fs::remove_dir(&mount);
    let _ = std::fs::remove_dir_all(&held);
    result?;
    crate::app_info!("Installed Lumtub {version} to {}", app.display());
    if relaunch {
        // A second Lumtub started now would only bring this one to the
        // front: it opens once this process has ended.
        Command::new("/bin/sh")
            .args([
                "-c",
                after_exit(r#"exec /usr/bin/open -n "$2""#).as_str(),
                "lumtub-relaunch",
            ])
            .arg(std::process::id().to_string())
            .arg(&app)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Puts the verified AppImage [update] in place of [image]
/// (`replaceAppImage`). The running program keeps the old file open, so it
/// is replaced by a rename on the same file system, never written over.
/// The copy, with the `.sig` file beside it, is what [check] verifies and
/// what is put in place.
fn replace_app_image(
    update: &Path,
    image: &Path,
    check: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let next = beside(image, ".update");
    let next_signature = beside(&next, ".sig");
    let copied = (|| {
        // A link left at the copy's name would send the copy elsewhere.
        let _ = std::fs::remove_file(&next);
        let _ = std::fs::remove_file(&next_signature);
        std::fs::copy(update, &next).map_err(|e| e.to_string())?;
        std::fs::copy(beside(update, ".sig"), &next_signature).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        check(&next)?;
        // On the disk before the name points at it.
        std::fs::File::open(&next)
            .and_then(|file| file.sync_all())
            .map_err(|e| e.to_string())?;
        std::fs::rename(&next, image).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&next_signature);
    if copied.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    copied?;
    discard(update);
    Ok(())
}

/// Puts the AppImage [package] in place of the running one and starts
/// Lumtub again once this process has ended when [relaunch]; a second
/// Lumtub started now would only bring this one to the front.
#[cfg(target_os = "linux")]
fn launch(package: &Path, relaunch: bool) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let image = app_image().ok_or("Lumtub's folder cannot be written")?;
    let name = name_of(package);
    let version = version_of(&name).unwrap_or_default().to_owned();
    replace_app_image(package, &image, |copy| {
        verify(copy, &name, &version, VERSION)
    })?;
    crate::app_info!("Installed Lumtub {version} to {}", image.display());
    if relaunch {
        Command::new("/bin/sh")
            .args(["-c", after_exit(r#"exec "$2""#).as_str(), "lumtub-relaunch"])
            .arg(std::process::id().to_string())
            .arg(&image)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Hands the APK to Android's installer, which asks the user and then
/// replaces the running app; the installer checks the APK's own signature
/// against the installed app's as it reads it.
#[cfg(target_os = "android")]
fn launch(package: &Path, _relaunch: bool) -> Result<(), String> {
    crate::android_phone::install_apk(&package.to_string_lossy())
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "linux",
    target_os = "android"
)))]
fn launch(_package: &Path, _relaunch: bool) -> Result<(), String> {
    Err("Updates install only on Windows, macOS, Linux and Android".to_owned())
}

/// Whether the package stays in the update folder after it is handed over:
/// Android's installer asks the user, who may say no, and the APK is
/// installed from the folder on a later launch then.
const KEEPS_PACKAGE: bool = cfg!(target_os = "android");

/// Installs the package once more checked, as [Updater::install] does.
async fn install_now(relaunch: bool) -> bool {
    let (file, version) = {
        let s = state();
        (s.ready.clone(), s.ready_version.clone())
    };
    let (Some(file), Some(version)) = (file.filter(|f| f.is_file()), version) else {
        return false;
    };
    // Checked again against the `.sig` saved at download, in case the file
    // changed on disk since.
    if let Err(error) = verified(file.clone(), name_of(&file), version.clone()).await {
        crate::app_warn!(
            "The downloaded Lumtub update failed its check before installing: {error}"
        );
        discard(&file);
        let mut s = state();
        s.rejected = Some(version);
        s.ready = None;
        s.ready_version = None;
        s.install_error = message("see the logs for details", &[]);
        return false;
    }
    // Copying and opening a disk image takes seconds: not on the core's
    // async threads.
    let launched = {
        let file = file.clone();
        http::runtime()
            .spawn_blocking(move || launch(&file, relaunch))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r)
    };
    match launched {
        Ok(()) => {
            crate::app_info!("Installing Lumtub {version} after exit");
            let mut s = state();
            s.install_error.clear();
            if !KEEPS_PACKAGE {
                s.ready = None;
                s.ready_version = None;
            }
            true
        }
        Err(error) => {
            crate::app_warn!("Could not start the Lumtub update: {error}");
            state().install_error = if error.contains("os error") {
                crate::failures::file(&error)
            } else {
                error
            };
            false
        }
    }
}

/// What the settings and the home page show of the updates.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct UpdateStatus {
    /// The running version; empty for a build made outside CI.
    pub current: String,
    /// Whether this build downloads and installs updates itself.
    pub can_install: bool,
    pub checking: bool,
    /// The newer release's version, empty when there is none.
    pub available: String,
    /// The release's page on GitHub.
    pub page: String,
    /// Whether the release has a package for this build.
    pub has_package: bool,
    /// 0 to 1 while downloading; -1 when not.
    pub progress: f64,
    pub downloading: String,
    /// The verified package's version, empty when none is ready.
    pub ready_version: String,
    pub error: String,
    pub install_error: String,
    /// The available release's package failed its signature check.
    pub rejected: bool,
    /// What the home page's notice is about, empty when it has none or the
    /// user closed it.
    pub notice: String,
    /// Whether there is an update to tell about, closed notice or not: the
    /// dot on the Settings button.
    pub news: bool,
}

/// Lumtub's own updates.
#[module]
pub struct Updater;

#[module]
impl Updater {
    /// Where updates stand.
    pub fn status() -> UpdateStatus {
        let s = state();
        let key = match (&s.ready_version, &s.available) {
            (Some(ready), _) => format!("{ready} ready"),
            (None, Some(release)) if s.progress.is_none() => {
                format!("{} available", release.version)
            }
            _ => String::new(),
        };
        UpdateStatus {
            current: if PACKAGE.is_empty() {
                String::new()
            } else {
                VERSION.to_owned()
            },
            can_install: can_install(),
            checking: s.checking,
            available: s
                .available
                .as_ref()
                .map(|a| a.version.clone())
                .unwrap_or_default(),
            page: release_page(s.available.as_ref().map_or("", |a| a.page.as_str())),
            has_package: s.available.as_ref().is_some_and(|a| a.asset.is_some()),
            progress: s.progress.unwrap_or(-1.0),
            downloading: s.downloading.clone().unwrap_or_default(),
            ready_version: s.ready_version.clone().unwrap_or_default(),
            error: s.error.clone(),
            install_error: s.install_error.clone(),
            rejected: s
                .available
                .as_ref()
                .is_some_and(|a| s.rejected.as_deref() == Some(a.version.as_str())),
            news: !key.is_empty(),
            notice: if s.dismissed.as_deref() == Some(key.as_str()) {
                String::new()
            } else {
                key
            },
        }
    }

    /// Reads the closed notice and cleans the update folder, once at the
    /// start.
    pub fn start() {
        if let Some(text) = notice_file().and_then(|f| std::fs::read_to_string(f).ok()) {
            state().dismissed = Some(text.trim().to_owned());
        }
        clean_up();
        #[cfg(windows)]
        if let Some(folder) = std::env::current_exe()
            .ok()
            .as_deref()
            .and_then(Path::parent)
        {
            remove_flutter_files(folder);
        }
    }

    /// Asks GitHub for the release this build follows and, with [download], fetches
    /// its package; an [automatic] check not over a metered connection.
    pub async fn check(download: bool, automatic: bool) {
        crate::ahead::note_network();
        let _ = http::runtime().spawn(check_now(download, automatic)).await;
    }

    /// Downloads and verifies the available package.
    pub async fn download() {
        let _ = http::runtime().spawn(download_now()).await;
    }

    /// Hands the ready package to the script that installs it once Lumtub
    /// has closed; false when it could not start, and Lumtub keeps running.
    pub async fn install(relaunch: bool) -> bool {
        http::runtime()
            .spawn(install_now(relaunch))
            .await
            .unwrap_or(false)
    }

    /// Closes the home page's notice until there is news.
    pub fn dismiss() {
        let key = Self::status().notice;
        if key.is_empty() {
            return;
        }
        state().dismissed = Some(key.clone());
        if let Some(file) = notice_file() {
            let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file));
            let _ = std::fs::write(file, key);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_installer_log_names_its_version() {
        let log = "x\n 12:00 Original Setup EXE: C:\\u\\Lumtub_0.3.1_x64-setup.exe\ny";
        assert!(super::installed_version(log, "0.3.1"));
        assert!(!super::installed_version(log, "0.3.2"));
        assert_eq!(super::tail("a\nb\nc", 2), "b\nc");
    }

    use super::*;

    const BUILT_AT: i64 = 1_761_393_600;

    #[test]
    fn package_names_stay_in_the_folder() {
        assert!(safe_name("Lumtub_0.2.93-abc_nsh-windows-x64.zip"));
        assert!(!safe_name("Lumtub_../x.zip"));
        assert!(!safe_name("Other_1.zip"));
        assert!(!safe_name("Lumtub_a/b.zip"));
        assert!(!safe_name("Lumtub_a b.zip"));
    }

    #[test]
    fn only_this_projects_release_pages_open() {
        let own = "https://github.com/0x696c757a696f/lumtub/releases/tag/v1";
        assert_eq!(release_page(own), own);
        let releases = "https://github.com/0x696c757a696f/lumtub/releases";
        for other in [
            "",
            "http://github.com/0x696c757a696f/lumtub/releases",
            "https://example.com/0x696c757a696f/lumtub/releases",
            "https://user@github.com/0x696c757a696f/lumtub/releases",
            "https://github.com:444/0x696c757a696f/lumtub/releases",
            "https://github.com/someone/else/releases",
        ] {
            assert_eq!(release_page(other), releases, "{other}");
        }
    }

    #[test]
    fn a_release_offers_the_nsh_zip_and_its_signature() {
        let release = release_of_tag(
            "v0.2.93-abc1234-nsh",
            "nsh-windows-x64",
            Some("2026-12-01T00:00:00Z"),
        );
        let offer = offer_of(
            &release,
            "0.2.92-c57bce2",
            Some(BUILT_AT),
            "nsh-windows-x64",
        )
        .expect("a newer version is offered");
        assert_eq!(offer.version, "0.2.93-abc1234");
        let asset = offer.asset.expect("the package is listed");
        assert_eq!(asset.name, "Lumtub_0.2.93-abc1234_nsh-windows-x64.zip");
        assert!(safe_name(&asset.name));
        assert_eq!(
            offer.signature.as_deref(),
            Some(
                "https://github.com/0x696c757a696f/lumtub/releases/download/v0.2.93-abc1234-nsh/Lumtub_0.2.93-abc1234_nsh-windows-x64.zip.sig"
            )
        );
        // Neither an older release nor a dev build is offered anything.
        assert_eq!(
            offer_of(
                &release,
                "0.2.93-abc1234",
                Some(BUILT_AT),
                "nsh-windows-x64"
            ),
            None
        );
        assert_eq!(offer_of(&release, "dev", None, "nsh-windows-x64"), None);
    }

    #[test]
    fn an_installed_windows_copy_is_offered_the_installer() {
        let folder = std::env::temp_dir().join(format!("lumtub-setup-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let asked = |package| package_in(package, Some(&folder));
        assert_eq!(asked("nsh-windows-x64"), "nsh-windows-x64");
        std::fs::write(folder.join("unins000.exe"), b"").unwrap();
        assert_eq!(asked("nsh-windows-x64-v3"), "nsh-windows-x64-v3-setup");
        assert_eq!(asked("nsh-linux-x64"), "nsh-linux-x64");
        let _ = std::fs::remove_dir_all(&folder);

        let release = json!({
            "tag_name": "v0.2.93-abc1234",
            "assets": [
                {"name": "Lumtub_0.2.93-abc1234_nsh-windows-x64.zip", "browser_download_url": "https://github.com/z"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-windows-x64-v3-setup.exe", "browser_download_url": "https://github.com/v"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-windows-x64-setup.exe", "browser_download_url": "https://github.com/s"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-windows-x64-setup.exe.sig", "browser_download_url": "https://github.com/s.sig"},
            ],
        });
        let offer = offer_of(&release, "0.2.92-c57bce2", None, "nsh-windows-x64-setup").unwrap();
        assert_eq!(
            offer.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-windows-x64-setup.exe")
        );
        assert_eq!(offer.signature.as_deref(), Some("https://github.com/s.sig"));
        let pages = release_of_tag("v0.2.93-abc1234-nsh", "nsh-windows-arm64-setup", None);
        assert_eq!(
            pages["assets"][0]["name"],
            "Lumtub_0.2.93-abc1234_nsh-windows-arm64-setup.exe"
        );
    }

    #[test]
    fn an_installer_without_a_good_signature_is_not_started() {
        let folder =
            std::env::temp_dir().join(format!("lumtub-setup-launch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Lumtub_9.9.9_nsh-windows-x64-setup.exe");
        std::fs::write(&file, b"not a program").unwrap();
        std::fs::write(beside(&file, ".sig"), vec![0u8; 100]).unwrap();
        assert!(launch_setup(&file, &folder, false).is_err());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_mac_build_is_offered_the_disk_image_for_its_processor() {
        let release = json!({
            "tag_name": "v0.2.93-abc1234",
            "html_url": "https://github.com/0x696c757a696f/lumtub/releases/tag/v0.2.93-abc1234",
            "assets": [
                {"name": "Lumtub_0.2.93-abc1234_nsh-macos-x64.dmg", "browser_download_url": "https://github.com/x"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-macos-arm64.dmg", "browser_download_url": "https://github.com/a"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-macos-arm64.dmg.sig", "browser_download_url": "https://github.com/a.sig"},
                {"name": "Lumtub_0.2.90-0000000_nsh-macos-x64.dmg", "browser_download_url": "https://github.com/o"},
            ],
        });
        let offer = offer_of(&release, "0.2.92-c57bce2", None, "nsh-macos-arm64").unwrap();
        assert_eq!(
            offer.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-macos-arm64.dmg")
        );
        assert_eq!(offer.signature.as_deref(), Some("https://github.com/a.sig"));
        let intel = offer_of(&release, "0.2.92-c57bce2", None, "nsh-macos-x64").unwrap();
        assert_eq!(
            intel.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-macos-x64.dmg")
        );
        assert_eq!(intel.signature, None);
        // Read from github.com's pages, the release lists the disk image.
        let pages = release_of_tag("v0.2.93-abc1234-nsh", "nsh-macos-x64", None);
        assert_eq!(
            pages["assets"][0]["name"],
            "Lumtub_0.2.93-abc1234_nsh-macos-x64.dmg"
        );
        assert!(waiting("Lumtub_0.2.93-abc1234_nsh-macos-x64.dmg"));
    }

    #[test]
    fn a_formal_release_is_offered_to_test_builds_and_formal_ones() {
        let release = |version: &str| {
            let files = [
                "windows-x64.zip",
                "windows-x64-setup.exe",
                "windows-x64-v3-setup.exe",
                "linux-arm64.AppImage",
                "macos-arm64.dmg",
                "macos14-arm64.dmg",
                "android-arm64-v8a.apk",
                "android-x86_64.apk",
            ];
            let assets: Vec<_> = files
                .iter()
                .map(|file| json!({"name": format!("Lumtub_{version}_{file}"), "browser_download_url": "https://github.com/f"}))
                .collect();
            json!({"tag_name": format!("v{version}"), "assets": assets})
        };
        let formal = release("0.3.0-fffffff");
        for (package, file) in [
            ("nsh-windows-x64", "windows-x64.zip"),
            ("nsh-windows-x64-setup", "windows-x64-setup.exe"),
            ("nsh-windows-x64-v3-setup", "windows-x64-v3-setup.exe"),
            ("nsh-linux-arm64", "linux-arm64.AppImage"),
            ("nsh-macos-arm64", "macos14-arm64.dmg"),
            ("nsh-android", "android-arm64-v8a.apk"),
            ("nsh-android-x86_64", "android-x86_64.apk"),
        ] {
            let name = format!("Lumtub_0.3.0-fffffff_{file}");
            for package in [package, package.strip_prefix(TEST).unwrap()] {
                let package = match package {
                    "android" => "android-arm64-v8a",
                    other => other,
                };
                let offer = offer_of(&formal, "0.2.99-c57bce2", None, package).unwrap();
                assert_eq!(
                    offer.asset.map(|a| a.name).as_ref(),
                    Some(&name),
                    "{package}"
                );
                let pages = release_of_tag("v0.3.0-fffffff", package, None);
                assert_eq!(pages["assets"][0]["name"], name);
            }
        }
        // The Flutter app's releases, out among the test builds, are older.
        let test = json!({"tag_name": "v0.3.0-abc1234-nsh", "prerelease": true, "assets": []});
        let list = json!([release("0.2.97-1111111"), test, release("0.2.96-2222222")]);
        assert_eq!(newest_of(&list)["tag_name"], "v0.3.0-abc1234");
        let list = json!([formal, list[0], test]);
        assert_eq!(newest_of(&list)["tag_name"], "v0.3.0-fffffff");
        let mut early = release("0.4.0-3333333");
        early["prerelease"] = json!(true);
        assert_eq!(
            newest_of(&json!([early, test]))["tag_name"],
            "v0.3.0-abc1234"
        );
        assert_eq!(newest_of(&json!([]))["tag_name"], Value::Null);
    }

    #[test]
    fn the_newest_test_build_is_offered() {
        let releases = json!([
            {"tag_name": "v0.2.92-1111111", "assets": []},
            {"tag_name": "v0.2.94-2222222-nsh", "draft": true, "assets": []},
            {"tag_name": "v0.2.93-abc1234-nsh", "prerelease": true, "assets": [
                {"name": "Lumtub_0.2.93-abc1234_nsh-windows-x64.zip",
                 "browser_download_url": "https://github.com/0x696c757a696f/lumtub/releases/download/v0.2.93-abc1234-nsh/Lumtub_0.2.93-abc1234_nsh-windows-x64.zip"},
            ]},
        ]);
        let release = newest_of(&releases);
        assert_eq!(release["tag_name"], "v0.2.93-abc1234");
        let offer = offer_of(
            &release,
            "0.2.92-c57bce2",
            Some(BUILT_AT),
            "nsh-windows-x64",
        )
        .expect("the NSH prerelease is offered");
        assert_eq!(offer.version, "0.2.93-abc1234");

        let atom = r#"<feed><entry><link rel="alternate" href="https://github.com/0x696c757a696f/lumtub/releases/tag/v0.2.92-1111111"/></entry>
<entry><link rel="alternate" href="https://github.com/0x696c757a696f/lumtub/releases/tag/v0.2.93-abc1234-nsh"/></entry></feed>"#;
        let tag = newest_tag_in(atom).expect("the feed links an NSH tag");
        assert_eq!(tag, "v0.2.93-abc1234-nsh");
        let pages = release_of_tag(tag, "nsh-windows-x64", None);
        assert_eq!(pages["tag_name"], "v0.2.93-abc1234");
        assert_eq!(
            pages["assets"][0]["browser_download_url"],
            "https://github.com/0x696c757a696f/lumtub/releases/download/v0.2.93-abc1234-nsh/Lumtub_0.2.93-abc1234_nsh-windows-x64.zip"
        );
    }

    #[test]
    fn digests_are_taken_from_the_api() {
        let hash = "AB".repeat(32);
        let release = json!({
            "tag_name": "v0.3.0-aaaaaaa",
            "html_url": "https://github.com/0x696c757a696f/lumtub/releases/tag/v0.3.0-aaaaaaa",
            "assets": [{
                "name": "Lumtub_0.3.0-aaaaaaa_nsh-windows-x64.zip",
                "browser_download_url": "https://github.com/a",
                "digest": format!("sha256:{hash}"),
            }],
        });
        let offer = offer_of(&release, "0.2.9-bbbbbbb", None, "nsh-windows-x64").unwrap();
        assert_eq!(offer.asset.unwrap().digest, Some(hash.to_lowercase()));
        assert_eq!(offer.signature, None);
    }

    #[test]
    fn waiting_packages_are_other_versions_only() {
        assert!(waiting("Lumtub_9.9.9_nsh-windows-x64.zip"));
        assert!(waiting("Lumtub_9.9.9_nsh-windows-x64.zip.sig"));
        assert!(!waiting("Lumtub_9.9.9_nsh-windows-x64.zip.download"));
        assert!(!waiting("install-update.ps1"));
        assert!(!waiting("update.log"));
        assert!(!waiting(&format!("Lumtub_{VERSION}_nsh-windows-x64.zip")));
    }

    #[test]
    fn the_flutter_apps_files_go_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("lumtub-flutter-{}", std::process::id()));
        let write = |name: &str| {
            let file = folder.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"").unwrap();
        };
        let kept = ["Lumtub.exe", "userdata/data/lumtub.db", "libmpv-2.dll"];
        for name in kept {
            write(name);
        }
        write("vulkan-1.dll");
        remove_flutter_files(&folder);
        assert!(folder.join("vulkan-1.dll").exists());
        write("flutter_windows.dll");
        write("data/flutter_assets/skins/aero/day.jpg");
        remove_flutter_files(&folder);
        for gone in ["vulkan-1.dll", "flutter_windows.dll", "data"] {
            assert!(!folder.join(gone).exists(), "{gone}");
        }
        assert!(kept.iter().all(|name| folder.join(name).exists()));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_package_without_a_good_signature_is_refused() {
        let folder =
            std::env::temp_dir().join(format!("lumtub-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Lumtub_9.9.9_nsh-windows-x64.zip");
        std::fs::write(&file, b"not a zip").unwrap();
        // No signature file.
        assert!(verify(&file, &name_of(&file), "9.9.9", "0.2.92-c57bce2").is_err());
        std::fs::write(beside(&file, ".sig"), vec![0u8; 100]).unwrap();
        assert!(verify(&file, &name_of(&file), "9.9.9", "0.2.92-c57bce2").is_err());
        // Another version than the one offered, or not newer.
        assert!(verify(&file, &name_of(&file), "9.9.8", "0.2.92-c57bce2").is_err());
        assert!(verify(&file, &name_of(&file), "9.9.9", "9.9.9-abc").is_err());
        discard(&file);
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_script_unpacks_the_zip_and_starts_lumtub_again() {
        let script = update::script(&update::Install {
            package: r"C:\cache\updates\Lumtub_1.0.0_nsh-windows-x64.zip".into(),
            process_id: 7,
            executable: r"D:\Lumtub\Lumtub.exe".into(),
            portable: true,
            relaunch: true,
        });
        assert!(script.contains("ExtractToDirectory"));
        assert!(script.contains("Wait-Process -Id 7"));
        assert!(script.contains(r"Start-Process -FilePath 'D:\Lumtub\Lumtub.exe'"));
    }

    #[test]
    fn linux_and_android_builds_are_offered_their_own_files() {
        let release = json!({
            "tag_name": "v0.2.93-abc1234",
            "assets": [
                {"name": "Lumtub_0.2.93-abc1234_nsh-linux-x64.AppImage", "browser_download_url": "https://github.com/l"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-linux-x64.AppImage.sig", "browser_download_url": "https://github.com/l.sig"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-android.apk", "browser_download_url": "https://github.com/a"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-android.apk.sig", "browser_download_url": "https://github.com/a.sig"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-android-x86_64.apk", "browser_download_url": "https://github.com/x"},
                {"name": "Lumtub_0.2.93-abc1234_nsh-android-x86_64.apk.sig", "browser_download_url": "https://github.com/x.sig"},
                {"name": "Lumtub_0.2.90-0000000_nsh-android.apk", "browser_download_url": "https://github.com/o"},
            ],
        });
        let linux = offer_of(&release, "0.2.92-c57bce2", None, "nsh-linux-x64").unwrap();
        assert_eq!(
            linux.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-linux-x64.AppImage")
        );
        assert_eq!(linux.signature.as_deref(), Some("https://github.com/l.sig"));
        let android = offer_of(&release, "0.2.92-c57bce2", None, "nsh-android").unwrap();
        assert_eq!(
            android.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-android.apk")
        );
        assert_eq!(
            android.signature.as_deref(),
            Some("https://github.com/a.sig")
        );
        let x86 = offer_of(&release, "0.2.92-c57bce2", None, "nsh-android-x86_64").unwrap();
        assert_eq!(
            x86.asset.map(|a| a.name).as_deref(),
            Some("Lumtub_0.2.93-abc1234_nsh-android-x86_64.apk")
        );
        assert_eq!(x86.signature.as_deref(), Some("https://github.com/x.sig"));
        // Read from github.com's pages, the release lists the same names.
        for (package, name) in [
            (
                "nsh-linux-x64",
                "Lumtub_0.2.93-abc1234_nsh-linux-x64.AppImage",
            ),
            ("nsh-android", "Lumtub_0.2.93-abc1234_nsh-android.apk"),
        ] {
            let pages = release_of_tag("v0.2.93-abc1234-nsh", package, None);
            assert_eq!(pages["assets"][0]["name"], name);
            assert!(safe_name(name));
        }
    }

    #[test]
    fn an_appimage_is_swapped_in_only_once_its_copy_checks() {
        let folder =
            std::env::temp_dir().join(format!("lumtub-appimage-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let image = folder.join("Lumtub.AppImage");
        let update = folder.join("Lumtub_9.9.9_nsh-linux-x64.AppImage");
        std::fs::write(&image, b"old").unwrap();
        std::fs::write(&update, b"new").unwrap();
        std::fs::write(beside(&update, ".sig"), b"sig").unwrap();
        // A copy that fails its check leaves the old file and no leftovers.
        let refused = replace_app_image(&update, &image, |_| Err("bad".to_owned()));
        assert_eq!(refused, Err("bad".to_owned()));
        assert_eq!(std::fs::read(&image).unwrap(), b"old");
        assert!(update.exists());
        assert!(!folder.join("Lumtub.AppImage.update").exists());
        assert!(!folder.join("Lumtub.AppImage.update.sig").exists());
        // The check reads the copy with its signature beside it.
        replace_app_image(&update, &image, |copy| {
            assert_eq!(std::fs::read(copy).unwrap(), b"new");
            assert_eq!(std::fs::read(beside(copy, ".sig")).unwrap(), b"sig");
            Ok(())
        })
        .unwrap();
        assert_eq!(std::fs::read(&image).unwrap(), b"new");
        assert!(!update.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                std::fs::metadata(&image).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        assert!(can_replace(&image));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_appimage_swap_that_fails_leaves_the_old_file_and_no_copy() {
        let folder =
            std::env::temp_dir().join(format!("lumtub-appimage-fail-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let image = folder.join("Lumtub.AppImage");
        let update = folder.join("Lumtub_9.9.9_nsh-linux-x64.AppImage");
        std::fs::write(&image, b"old").unwrap();
        std::fs::write(&update, b"new").unwrap();
        // No signature beside the update: the copy cannot be made.
        assert!(replace_app_image(&update, &image, |_| Ok(())).is_err());
        assert_eq!(std::fs::read(&image).unwrap(), b"old");
        assert!(!folder.join("Lumtub.AppImage.update").exists());
        // A name that cannot be replaced by a file: the rename fails.
        std::fs::write(beside(&update, ".sig"), b"sig").unwrap();
        let blocked = folder.join("Blocked.AppImage");
        std::fs::create_dir_all(blocked.join("inside")).unwrap();
        assert!(replace_app_image(&update, &blocked, |_| Ok(())).is_err());
        assert!(blocked.join("inside").is_dir() && update.exists());
        assert!(!folder.join("Blocked.AppImage.update").exists());
        assert!(!folder.join("Blocked.AppImage.update.sig").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_name_that_is_not_utf8_keeps_its_suffix() {
        assert_eq!(
            beside(Path::new("/a/b.zip"), ".sig"),
            Path::new("/a/b.zip.sig")
        );
    }
}
