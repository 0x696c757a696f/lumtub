//! Data packs (lib/packs.dart): models, language data and shaders
//! downloaded only when wanted, from a catalog signed like the app's
//! updates (`lumtub_learning::packs` reads and checks it), into
//! `<data>/packs/<id>/<version>/`.
//!
//! One pack downloads at a time; a download stopped halfway goes on from
//! where it stopped. A pack is moved into place only after every file
//! matches its size and SHA-256, so a half-made pack is never used.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use lumtub_learning::packs::{self as catalog, Pack};
use lumtub_net::{hashes, http};
use nsh_core::prelude::*;

use crate::components::{get, get_from};
use crate::updater::PACKAGE;
use crate::youtube::message;
use crate::ytdlp::{app_root, versions};

const CATALOG: &str = "https://github.com/0x696c757a696f/lumtub/releases/download/packs/packs.json";
/// The catalog's reply and its signature's, at most (docs/PERFORMANCE.md).
const CATALOG_MOST: usize = 4 << 20;
const SIGNATURE_MOST: usize = 64 << 10;

#[derive(Default)]
struct State {
    loaded: bool,
    catalog: Vec<Pack>,
    catalog_version: u64,
    installed: Vec<Pack>,
    refreshing: bool,
    /// The last failure, for the settings page.
    error: String,
    /// The pack downloading and how far it is, 0 to 1.
    progress: Option<(String, f64)>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
/// One download or change at a time, in the order asked.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

fn root() -> Result<PathBuf, String> {
    Ok(app_root().ok_or("no data folder")?.join("packs"))
}

/// The package packs are chosen by, such as `windows-x64`; empty for
/// builds made outside CI, which take every pack.
fn platform() -> &'static str {
    let package = PACKAGE.strip_prefix("nsh-").unwrap_or(PACKAGE);
    // The x64-v3 build runs on x64: every x64 pack is for it too.
    package.strip_suffix("-v3").unwrap_or(package)
}

/// Whether [app] is [minimum] or newer, by their leading numbers.
fn at_least(app: &str, minimum: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        let base = version.strip_prefix('v').unwrap_or(version);
        let end = base
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(base.len());
        base[..end]
            .split('.')
            .map_while(|n| n.parse().ok())
            .collect()
    };
    let (app, minimum) = (numbers(app), numbers(minimum));
    (0..app.len().max(minimum.len()))
        .map(|i| {
            app.get(i)
                .copied()
                .unwrap_or(0)
                .cmp(&minimum.get(i).copied().unwrap_or(0))
        })
        .find(|o| o.is_ne())
        .is_none_or(|o| o.is_gt())
}

/// Whether this build can use [pack]: made for its package and not newer
/// than the app. Builds made outside CI take every pack.
fn suits_this_build(pack: &Pack, package: &str, version: &str) -> bool {
    if !pack.platforms.is_empty()
        && !package.is_empty()
        && !pack.platforms.iter().any(|p| p == package)
    {
        return false;
    }
    pack.min_app.is_empty()
        || !version.starts_with(|c: char| c.is_ascii_digit())
        || at_least(version.split('-').next().unwrap_or(version), &pack.min_app)
}

fn suits(pack: &Pack) -> bool {
    suits_this_build(pack, platform(), crate::updater::VERSION)
}

/// [texts] in the language [tag], else its base language, Chinese as
/// simplified, then English.
fn in_language(texts: &std::collections::BTreeMap<String, String>, tag: &str) -> Option<String> {
    let base = tag.split('-').next().unwrap_or(tag);
    texts
        .get(tag)
        .or_else(|| texts.get(base))
        .or_else(|| {
            tag.starts_with("zh")
                .then(|| texts.get("zh-Hans"))
                .flatten()
        })
        .or_else(|| texts.get("en"))
        .cloned()
}

/// The packs on this device: each id's newest version whose entry still
/// checks out, in `<root>/<id>/<version>/`.
fn scan(root: &Path) -> Vec<Pack> {
    let Ok(ids) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for id in ids.flatten().filter(|e| e.path().is_dir()) {
        for version in versions(&id.path()) {
            if version.to_string_lossy().ends_with(".new") {
                continue;
            }
            let Some(pack) = std::fs::read(version.join(catalog::ENTRY))
                .ok()
                .and_then(|text| catalog::read_entry(&text).ok())
            else {
                continue;
            };
            if root.join(&pack.id).join(&pack.version) == version {
                found.push(pack);
                break;
            }
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}

/// Reads the catalog kept and the packs on this device.
fn load() {
    let Ok(root) = root() else {
        return;
    };
    let kept = catalog::current(&root);
    let installed = scan(&root);
    let mut s = state();
    s.catalog_version = kept.as_ref().map_or(0, |c| c.version);
    s.catalog = kept.map(|c| c.packs).unwrap_or_default();
    s.installed = installed;
    s.loaded = true;
}

/// The files of pack [id] on this device; none when it is not installed.
pub(crate) fn installed_files(id: &str) -> Vec<PathBuf> {
    if !state().loaded {
        load();
    }
    let s = state();
    let pack = s.installed.iter().find(|p| p.id == id);
    let (Some(pack), Ok(root)) = (pack, root()) else {
        return Vec::new();
    };
    let folder = root.join(&pack.id).join(&pack.version);
    pack.files
        .iter()
        .map(|f| {
            f.path
                .split('/')
                .fold(folder.clone(), |at, part| at.join(part))
        })
        .filter(|file| file.is_file())
        .collect()
}

/// Whether the catalog kept has a pack [id] for this build, holding the
/// file named [file] when one is asked for.
pub(crate) fn offers(id: &str, file: Option<&str>) -> bool {
    state()
        .catalog
        .iter()
        .any(|p| p.id == id && suits(p) && file.is_none_or(|file| holds(p, file)))
}

/// Whether one of [pack]'s files is named [name]. A catalog kept from
/// before a font was renamed lists the pack without it.
fn holds(pack: &Pack, name: &str) -> bool {
    pack.files
        .iter()
        .any(|f| f.path.rsplit('/').next() == Some(name))
}

/// Downloads [url] whole, refusing more than [most] bytes.
async fn fetch(url: &str, most: usize) -> Result<Vec<u8>, String> {
    let reply = get(url).await?;
    match reply.status().as_u16() {
        200 => {}
        404 => return Err(message("No data packs are published yet", &[])),
        status => return Err(format!("HTTP {status}")),
    }
    let bytes = http::read_capped(reply)
        .await
        .ok_or("The reply is too large")?;
    if bytes.len() > most {
        return Err("The reply is too large".into());
    }
    Ok(bytes)
}

/// Downloads the catalog and keeps it when its signatures hold and it is
/// not older than the one kept.
pub(crate) async fn refresh_now() {
    let _turn = SERIAL.lock().await;
    {
        let mut s = state();
        s.refreshing = true;
        s.error.clear();
    }
    let result = async {
        let root = root()?;
        let json = fetch(CATALOG, CATALOG_MOST).await?;
        let signature = fetch(&format!("{CATALOG}.sig"), SIGNATURE_MOST).await?;
        let taken = catalog::take(&json, &signature, &root)?;
        crate::app_info!(
            "Pack catalog {} with {} pack(s){}",
            taken.version,
            taken.packs,
            if taken.newer { "" } else { " (already kept)" }
        );
        Ok::<(), String>(())
    }
    .await;
    load();
    let mut s = state();
    if let Err(error) = result {
        crate::app_warn!("Could not refresh the pack catalog: {error}");
        s.error = error;
    }
    s.refreshing = false;
}

/// Downloads [file] into [into], going on from a part left by an earlier
/// try, and checks its size and SHA-256.
async fn download(
    file: &catalog::PackFile,
    into: &Path,
    on_progress: &(dyn Fn(u64) + Sync),
) -> Result<(), String> {
    use std::io::Write;
    let sum = |path: PathBuf| async move {
        http::runtime()
            .spawn_blocking(move || hashes::file_sha256(&path.to_string_lossy()).ok())
            .await
            .ok()
            .flatten()
    };
    if into.metadata().is_ok_and(|m| m.len() == file.size)
        && sum(into.to_owned()).await.as_deref() == Some(&file.sha256)
    {
        on_progress(file.size);
        return Ok(());
    }
    let part = PathBuf::from(format!("{}.part", into.display()));
    let mut have = part.metadata().map_or(0, |m| m.len());
    if have > file.size {
        let _ = std::fs::remove_file(&part);
        have = 0;
    }
    let mut reply = get_from(&file.url, have).await?;
    match reply.status().as_u16() {
        200 => have = 0,
        206 => {}
        status => return Err(format!("Download failed: HTTP {status}")),
    }
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(have > 0)
        .truncate(have == 0)
        .open(&part)
        .map_err(|e| e.to_string())?;
    let mut received = have;
    while let Some(chunk) = tokio::time::timeout(Duration::from_secs(90), reply.chunk())
        .await
        .map_err(|_| "the download stalled".to_owned())?
        .map_err(|e| e.to_string())?
    {
        received += chunk.len() as u64;
        if received > file.size {
            return Err("The file is larger than the catalog says".into());
        }
        out.write_all(&chunk).map_err(|e| e.to_string())?;
        on_progress(received);
    }
    drop(out);
    if received != file.size {
        return Err("The download stopped early".into());
    }
    if sum(part.clone()).await.as_deref() != Some(&file.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err("SHA-256 verification failed".into());
    }
    let _ = std::fs::remove_file(into);
    std::fs::rename(&part, into).map_err(|e| e.to_string())
}

/// Downloads [id] from the catalog, checks every file and puts it in
/// place, then removes its older versions.
pub(crate) async fn install_now(id: String) -> Result<(), String> {
    let _turn = SERIAL.lock().await;
    let pack = {
        let mut s = state();
        let pack = s
            .catalog
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| format!("No pack {id} in the catalog"))?;
        if !suits(&pack) {
            return Err(format!("{id} is not for this build"));
        }
        s.error.clear();
        s.progress = Some((id.clone(), 0.0));
        pack
    };
    let result = async {
        let folder = root()?.join(&pack.id);
        let staging = folder.join(format!("{}.new", pack.version));
        let target = folder.join(&pack.version);
        std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let total = pack.size();
        let mut before = 0u64;
        for file in &pack.files {
            let into = file
                .path
                .split('/')
                .fold(staging.clone(), |path, part| path.join(part));
            std::fs::create_dir_all(into.parent().unwrap_or(&into)).map_err(|e| e.to_string())?;
            let (id, base) = (pack.id.clone(), before);
            download(file, &into, &move |received| {
                let now = if total == 0 {
                    1.0
                } else {
                    (base + received) as f64 / total as f64
                };
                state().progress = Some((id.clone(), now));
            })
            .await?;
            before += file.size;
        }
        let entry = serde_json::to_vec(&pack).map_err(|e| e.to_string())?;
        std::fs::write(staging.join(catalog::ENTRY), entry).map_err(|e| e.to_string())?;
        if target.exists() {
            std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&staging, &target).map_err(|e| e.to_string())?;
        for other in std::fs::read_dir(&folder)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let path = other.path();
            if path.is_dir() && path != target && !path.to_string_lossy().ends_with(".new") {
                let _ = std::fs::remove_dir_all(path);
            }
        }
        crate::app_info!("Installed pack {} {}", pack.id, pack.version);
        Ok::<(), String>(())
    }
    .await;
    load();
    let mut s = state();
    s.progress = None;
    if let Err(error) = &result {
        crate::app_warn!("Could not install pack {}: {error}", pack.id);
        s.error.clone_from(error);
    }
    result
}

/// Deletes [id] from this device.
async fn remove_now(id: String) -> Result<(), String> {
    let _turn = SERIAL.lock().await;
    let folder = root()?.join(&id);
    // Only a plain id folder of the packs folder.
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return Err("Invalid pack".into());
    }
    let _ = std::fs::remove_dir_all(folder);
    crate::app_info!("Removed pack {id}");
    load();
    Ok(())
}

/// One pack, shown in the language asked for.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PackInfo {
    pub id: String,
    pub version: String,
    /// `runtime`, `model`, `language` or `shader`.
    pub kind: String,
    pub title: String,
    pub description: String,
    pub license: String,
    pub notice: String,
    pub source: String,
    /// What all its files take, in bytes.
    pub size: f64,
    /// Where its first file comes from.
    pub host: String,
    /// Another version of it is installed.
    pub installed: bool,
    /// 0 to 1 while it downloads; -1 when it does not.
    pub progress: f64,
}

/// What the data packs page shows.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PackList {
    pub installed: Vec<PackInfo>,
    /// The packs this build can install that are not installed in that
    /// version.
    pub offered: Vec<PackInfo>,
    pub refreshing: bool,
    pub error: String,
    /// A pack downloads: no other starts or goes meanwhile.
    pub busy: bool,
}

/// Data packs downloaded on demand.
#[module]
pub struct Packs;

#[module]
impl Packs {
    /// The packs, titled in the interface language [language].
    pub fn state(language: String) -> PackList {
        if !state().loaded {
            load();
        }
        let s = state();
        let kind = |pack: &Pack| {
            serde_json::to_value(pack.kind)
                .ok()
                .and_then(|k| k.as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        let info = |pack: &Pack, installed: bool| PackInfo {
            id: pack.id.clone(),
            version: pack.version.clone(),
            kind: kind(pack),
            title: in_language(&pack.title, &language).unwrap_or_else(|| pack.id.clone()),
            description: in_language(&pack.description, &language).unwrap_or_default(),
            license: pack.license.clone(),
            notice: pack.notice.clone(),
            source: pack.source.clone(),
            size: pack.size() as f64,
            host: pack
                .files
                .first()
                .and_then(|f| reqwest::Url::parse(&f.url).ok())
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default(),
            installed,
            progress: s
                .progress
                .as_ref()
                .filter(|(id, _)| *id == pack.id)
                .map_or(-1.0, |(_, p)| *p),
        };
        PackList {
            installed: s.installed.iter().map(|p| info(p, true)).collect(),
            offered: s
                .catalog
                .iter()
                .filter(|p| {
                    suits(p)
                        && s.installed
                            .iter()
                            .find(|i| i.id == p.id)
                            .is_none_or(|i| i.version != p.version)
                })
                .map(|p| info(p, s.installed.iter().any(|i| i.id == p.id)))
                .collect(),
            refreshing: s.refreshing,
            error: s.error.clone(),
            busy: s.progress.is_some(),
        }
    }

    /// Downloads the catalog and keeps it when it is signed and not older
    /// than the one kept; what went wrong is in `state().error`.
    pub async fn refresh() {
        let _ = http::runtime().spawn(refresh_now()).await;
    }

    /// Downloads pack [id] and puts it in place.
    pub async fn install(id: String) -> Result<(), String> {
        http::runtime()
            .spawn(install_now(id))
            .await
            .map_err(|e| e.to_string())?
    }

    /// Deletes pack [id].
    pub async fn remove(id: String) -> Result<(), String> {
        http::runtime()
            .spawn(remove_now(id))
            .await
            .map_err(|e| e.to_string())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn pack(id: &str, version: &str) -> Pack {
        Pack {
            id: id.into(),
            version: version.into(),
            kind: catalog::Kind::Model,
            title: BTreeMap::from([("en".into(), "Title".into())]),
            description: BTreeMap::new(),
            license: "MIT".into(),
            notice: String::new(),
            source: String::new(),
            min_app: String::new(),
            platforms: Vec::new(),
            files: vec![catalog::PackFile {
                path: "model.bin".into(),
                url: "https://github.com/a/b".into(),
                sha256: "0".repeat(64),
                size: 10,
            }],
        }
    }

    #[test]
    fn a_pack_without_the_wanted_file_is_not_the_one_asked_for() {
        let mut old = pack("font-jp", "2.004.0");
        old.files[0].path = "fonts/NotoSansJP-Regular.ttf".into();
        assert!(holds(&old, "NotoSansJP-Regular.ttf"));
        assert!(!holds(&old, "NotoSansJP-Regular.otf"));
    }

    #[test]
    fn titles_follow_the_language_then_english() {
        let texts = BTreeMap::from([
            ("en".to_owned(), "Hello".to_owned()),
            ("zh-Hans".to_owned(), "你好".to_owned()),
            ("de".to_owned(), "Hallo".to_owned()),
        ]);
        assert_eq!(in_language(&texts, "de-AT").as_deref(), Some("Hallo"));
        assert_eq!(in_language(&texts, "zh-Hant").as_deref(), Some("你好"));
        assert_eq!(in_language(&texts, "fr").as_deref(), Some("Hello"));
        assert_eq!(in_language(&BTreeMap::new(), "en"), None);
    }

    #[test]
    fn a_pack_suits_its_platform_and_app_version() {
        let mut p = pack("a", "1");
        assert!(suits_this_build(&p, "windows-x64", "0.2.93-abc"));
        p.platforms = vec!["macos-arm64".into()];
        assert!(!suits_this_build(&p, "windows-x64", "0.2.93-abc"));
        // A build made outside CI takes every pack.
        assert!(suits_this_build(&p, "", "dev"));
        p.platforms = vec!["windows-x64".into()];
        assert!(suits_this_build(&p, "windows-x64", "0.2.93-abc"));
        p.min_app = "0.2.100".into();
        assert!(!suits_this_build(&p, "windows-x64", "0.2.93-abc"));
        assert!(suits_this_build(&p, "windows-x64", "0.2.100-abc"));
        assert!(suits_this_build(&p, "windows-x64", "dev"));
        assert!(at_least("0.3", "0.2.9"));
        assert!(at_least("1.0.0", "1"));
        assert!(!at_least("0.2.9", "0.2.10"));
    }

    #[test]
    fn installed_packs_are_read_from_their_folders() {
        let root = std::env::temp_dir().join(format!("lumtub-packs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |id: &str, folder: &str, entry: &Pack| {
            let dir = root.join(id).join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(catalog::ENTRY), serde_json::to_vec(entry).unwrap()).unwrap();
        };
        write("b-model", "20260102", &pack("b-model", "20260102"));
        write("a-model", "20260101", &pack("a-model", "20260101"));
        write("a-model", "20260301.new", &pack("a-model", "20260301"));
        // An entry that is not in the folder it names is not trusted.
        write("c-model", "20260101", &pack("other", "20260101"));
        write("d-model", "20260101", &pack("d-model", "99999999"));
        let found: Vec<String> = scan(&root)
            .into_iter()
            .map(|p| format!("{} {}", p.id, p.version))
            .collect();
        assert_eq!(found, ["a-model 20260101", "b-model 20260102"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_catalog_older_than_the_one_kept_or_unsigned_is_refused() {
        let root = std::env::temp_dir().join(format!("lumtub-catalog-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let json = br#"{"version":1,"packs":[]}"#;
        assert!(catalog::take(json, &[0; 64], &root).is_err());
        assert!(catalog::current(&root).is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
