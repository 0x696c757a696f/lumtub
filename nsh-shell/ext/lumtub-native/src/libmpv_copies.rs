//! The downloaded libmpv the Windows app plays with instead of the one it
//! came with, once a newer LGPL build is out: loaded when the player first
//! needs it, watched until a video has played with it, set aside for good
//! when the app ends before that (`lumtub_platform::libmpv_copies` holds the
//! rules and the files, shared with the Flutter app).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use lumtub_net::http;
use lumtub_platform::libmpv_copies::{Build, Choice, Copies, FILE, newest_release, variant_here};

use crate::ytdlp::app_root;

/// Whose releases carry the Windows libmpv.
const REPOSITORY: &str = "0x696c757a696f/lumtub-media-builds";
/// The release and variant beside the app's own libmpv
/// (ci/windows-package.ps1).
const VERSION_FILE: &str = "libmpv-version.txt";
/// A start this long does not count against a copy.
const FINE_AFTER: Duration = Duration::from_secs(60);

/// The copy in use; none with the app's own.
static LOADED: OnceLock<PathBuf> = OnceLock::new();
/// A video has played since the start.
static PLAYED: AtomicBool = AtomicBool::new(false);
/// One at a time changes the files.
static FILES: Mutex<()> = Mutex::new(());

fn copies() -> Option<Copies> {
    Some(Copies::new(app_root()?.join("components").join("mpv")))
}

/// The build that came with the app, as its package says; none in a
/// development build, which plays with its own only.
fn built_in() -> Option<Build> {
    static OWN: OnceLock<Option<Build>> = OnceLock::new();
    OWN.get_or_init(|| {
        let folder = std::env::current_exe().ok()?;
        let text = std::fs::read_to_string(folder.parent()?.join(VERSION_FILE)).ok()?;
        Build::of_version_file(&text)
    })
    .clone()
}

/// Runs [change] on the files, off the calling thread, with the copy in use.
fn note(change: fn(&Copies, &Path) -> std::io::Result<()>) {
    let (Some(path), Some(copies)) = (LOADED.get(), copies()) else {
        return;
    };
    http::runtime().spawn_blocking(move || {
        let _one = FILES.lock().expect("lock poisoned by a panic");
        if let Err(e) = change(&copies, path) {
            crate::app_warn!("libmpv: the state of the downloaded copy was not kept: {e}");
        }
    });
}

/// Loads the copy chosen with [load], and says whether it is in use; else
/// the app's own is to be loaded.
pub(crate) fn load_chosen<M>(load: impl FnOnce(&Path) -> Option<M>) -> Option<M> {
    let own = built_in()?;
    let copies = copies()?;
    let _one = FILES.lock().expect("lock poisoned by a panic");
    let path = match copies.choose(Some(&own)) {
        Ok(Choice::Copy(path)) => path,
        Ok(Choice::SetAside(path, why)) => {
            let build = Copies::build_at(&path).map(|b| b.label());
            crate::app_warn!(
                "libmpv {} is set aside, the built-in one is used: {why}",
                build.unwrap_or_default()
            );
            return None;
        }
        Ok(Choice::BuiltIn) => return None,
        Err(e) => {
            crate::app_warn!("libmpv: the downloaded copy is not used: {e}");
            return None;
        }
    };
    let Some(module) = load(&path) else {
        crate::app_warn!("libmpv: the downloaded copy did not load, the built-in one is used");
        let _ = copies.set_aside(&path);
        return None;
    };
    let _ = LOADED.set(path);
    http::runtime().spawn(async {
        tokio::time::sleep(FINE_AFTER).await;
        note(Copies::ran_fine);
    });
    Some(module)
}

/// A video starts.
pub(crate) fn starting() {
    if !PLAYED.load(Ordering::Relaxed) {
        note(Copies::playing);
    }
}

/// A video has played a second.
pub(crate) fn played() {
    if !PLAYED.swap(true, Ordering::Relaxed) {
        note(Copies::confirm);
    }
}

/// What the components page says of libmpv: the build in use, when it is
/// known, and the one the next start uses, when that is another.
pub(crate) struct Shown {
    pub(crate) label: Option<String>,
    pub(crate) downloaded: bool,
    pub(crate) next: Option<String>,
}

pub(crate) fn shown() -> Shown {
    let used = LOADED
        .get()
        .and_then(|path| Copies::build_at(path))
        .or_else(built_in);
    let next = built_in()
        .and_then(|_| copies()?.next())
        .filter(|next| Some(next) != used.as_ref());
    Shown {
        label: used.map(|b| b.label()),
        downloaded: LOADED.get().is_some(),
        next: next.map(|b| b.label()),
    }
}

/// Uses the app's own libmpv from the next start on.
pub(crate) fn roll_back() -> bool {
    let _one = FILES.lock().expect("lock poisoned by a panic");
    copies().is_some_and(|c| c.roll_back(LOADED.get().map(PathBuf::as_path)).is_ok())
}

/// Downloads the newest build for this processor when it is newer than the
/// one in use, checked against the digest GitHub lists, for the next start.
pub(crate) async fn install(components: &Path) -> Result<(), String> {
    let Some(own) = built_in() else {
        return Ok(());
    };
    let copies = Copies::new(components.join("mpv"));
    let list = crate::components::releases(REPOSITORY).await?;
    let (release, build) = newest_release(&list, variant_here())
        .ok_or_else(|| format!("No libmpv release for this CPU in {REPOSITORY}"))?;
    let used = copies
        .next()
        .or_else(|| LOADED.get().and_then(|path| Copies::build_at(path)))
        .unwrap_or(own);
    let path = copies.path_of(&build);
    if !used.replaced_by(&build) || copies.has_failed(&path) {
        return Ok(());
    }
    if !path.exists() {
        crate::app_info!("downloading libmpv {}", build.label());
        let asset = build.asset();
        let release = crate::components::Release::of(release)?;
        let (_, url, digest) = release.asset(&asset)?;
        let digest = digest
            .clone()
            .ok_or_else(|| format!("No trusted SHA-256 digest for {asset}"))?;
        let archive = crate::components::download_verified(
            url,
            &asset,
            Some(&digest),
            &components.join("downloads"),
            &|_, _| {},
        )
        .await?;
        let folder = path.parent().ok_or("no folder")?.to_owned();
        let unpacked = tokio::task::spawn_blocking(move || {
            let partial = folder.with_extension("partial");
            let _ = std::fs::remove_dir_all(&partial);
            let done = std::fs::create_dir_all(&partial)
                .map_err(|e| e.to_string())
                .and_then(|()| {
                    lumtub_platform::seven_zip::extract_file(&archive, FILE, &partial.join(FILE))
                        .map_err(|e| e.to_string())
                });
            let _ = std::fs::remove_file(&archive);
            done.map(|_| (partial, folder))
        })
        .await
        .map_err(|e| e.to_string())?;
        let (partial, folder) = unpacked?;
        let moved = crate::components::move_folder(&partial, &folder).await;
        if moved.is_err() {
            let _ = std::fs::remove_dir_all(&partial);
        }
        moved?;
    }
    let _one = FILES.lock().expect("lock poisoned by a panic");
    copies
        .select(&build, LOADED.get().map(PathBuf::as_path))
        .map_err(|e| e.to_string())
}
