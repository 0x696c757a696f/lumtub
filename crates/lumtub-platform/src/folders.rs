//! Where data and downloads go when their place changes.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::atomic::write_atomic;

/// The most of a libmpv state file read; they hold a few paths.
const MAX_STATE: u64 = 0xffff;

/// `Lumtub` in [local] (`%LOCALAPPDATA%`). The folder of before the rename,
/// `YTPlus`, takes that name when there is no `Lumtub` yet
/// (windows/runner/data_root.cpp).
pub fn data_root(local: &Path) -> PathBuf {
    let root = local.join("Lumtub");
    let previous = local.join("YTPlus");
    if !root.exists() && previous.is_dir() && fs::rename(&previous, &root).is_ok() {
        repoint_libmpv_state(&previous, &root);
    }
    root
}

/// Points libmpv's state files, which hold full paths, at [to] after the
/// data folder moved from [from].
fn repoint_libmpv_state(from: &Path, to: &Path) {
    let (old, new) = (from.to_string_lossy(), to.to_string_lossy());
    for name in ["use.txt", "confirmed.txt", "pending.txt", "failed.txt"] {
        let path = to.join("components").join("mpv").join(name);
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        let mut text = String::new();
        // A larger file is not one of these and is left as it is.
        if file.take(MAX_STATE + 1).read_to_string(&mut text).is_err()
            || text.len() as u64 > MAX_STATE
            || !text.contains(&*old)
        {
            continue;
        }
        // On failure the old paths stay, and libmpv's update is fetched again.
        let _ = write_atomic(&path, text.replace(&*old, &new).as_bytes(), None);
    }
}

/// The folder a download saves to: the public one the app may write in
/// ([shared]) instead of the app's own ([private]), unless the download has
/// already begun there.
pub fn download_folder<'a>(
    task: &'a str,
    private: &str,
    shared: Option<&'a str>,
    started: bool,
) -> &'a str {
    match shared {
        Some(shared) if !started && task == private => shared,
        _ => task,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumtub-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp folder");
        dir
    }

    #[test]
    fn takes_over_the_folder_of_before_the_rename() {
        let local = temp("rename");
        let state = local.join("YTPlus/components/mpv");
        fs::create_dir_all(&state).expect("folders");
        let old = local.join("YTPlus").join("a.dll");
        fs::write(state.join("use.txt"), old.to_string_lossy().as_bytes()).expect("state");
        let root = data_root(&local);
        assert_eq!(root, local.join("Lumtub"));
        assert!(!local.join("YTPlus").exists());
        let moved = fs::read_to_string(root.join("components/mpv/use.txt")).expect("state");
        assert_eq!(moved, root.join("a.dll").to_string_lossy());
        fs::remove_dir_all(local).expect("cleanup");
    }

    #[test]
    fn keeps_both_folders_when_the_new_one_exists() {
        let local = temp("both");
        fs::create_dir_all(local.join("YTPlus")).expect("folders");
        fs::create_dir_all(local.join("Lumtub")).expect("folders");
        assert_eq!(data_root(&local), local.join("Lumtub"));
        assert!(local.join("YTPlus").exists());
        fs::remove_dir_all(local).expect("cleanup");
    }

    #[test]
    fn a_new_download_goes_to_the_public_folder() {
        assert_eq!(
            download_folder("own", "own", Some("public"), false),
            "public"
        );
        assert_eq!(download_folder("own", "own", Some("public"), true), "own");
        assert_eq!(
            download_folder("picked", "own", Some("public"), false),
            "picked"
        );
        assert_eq!(download_folder("own", "own", None, false), "own");
    }
}
