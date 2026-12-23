//! The cache folders Lumtub made (lib/cache_manager.dart), and moving them.
//! A chosen parent folder is never deleted or scanned as if it belonged to
//! Lumtub.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The folders Lumtub makes in its cache folder.
pub const MANAGED: [&str; 5] = ["thumbnails", "temp", "yt-dlp", "mpv", "channels"];

/// The folder made in the one the user picks.
pub const CHOSEN_NAME: &str = "LumtubCache";

/// The files under [dir] with their sizes, and its folders, a folder before
/// what it holds; links are not followed.
pub fn list(dir: &Path) -> (Vec<(PathBuf, u64)>, Vec<PathBuf>) {
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    let mut open = vec![dir.to_owned()];
    while let Some(next) = open.pop() {
        let Ok(entries) = fs::read_dir(next) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(entry.path());
                open.push(entry.path());
            } else if kind.is_file() {
                files.push((entry.path(), entry.metadata().map_or(0, |m| m.len())));
            }
        }
    }
    (files, folders)
}

/// [path] with the links of its deepest part that exists resolved, in small
/// letters where the system's file names ignore case.
fn normal(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let found = full
        .ancestors()
        .find_map(|a| Some((a, fs::canonicalize(a).ok()?)));
    let full = match found {
        Some((ancestor, real)) => match full.strip_prefix(ancestor) {
            Ok(rest) if rest.as_os_str().is_empty() => real,
            Ok(rest) => real.join(rest),
            Err(_) => full,
        },
        None => full,
    };
    if cfg!(any(windows, target_os = "macos")) {
        PathBuf::from(full.to_string_lossy().to_lowercase())
    } else {
        full
    }
}

/// Whether [inner] is [outer] or a folder under it.
fn is_within(inner: &Path, outer: &Path) -> bool {
    normal(inner).starts_with(normal(outer))
}

/// Whether one of the two cache folders is inside a folder of the other:
/// moving then would copy a folder into itself, or delete the new cache
/// with the old one.
pub fn nested(from: &Path, to: &Path) -> bool {
    MANAGED
        .iter()
        .any(|name| is_within(to, &from.join(name)) || is_within(from, &to.join(name)))
}

/// Makes the cache folders in [root].
pub fn prepare(root: &Path) -> io::Result<()> {
    MANAGED
        .iter()
        .try_for_each(|name| fs::create_dir_all(root.join(name)))
}

/// Copies what is in [from] to the new folder [to], and checks each size.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let moved = |path: &Path| to.join(path.strip_prefix(from).unwrap_or(path));
    let (files, folders) = list(from);
    fs::create_dir_all(to)?;
    for folder in &folders {
        fs::create_dir_all(moved(folder))?;
    }
    for (file, size) in &files {
        if fs::copy(file, moved(file))? != *size {
            return Err(io::Error::other("Copied cache does not match the original"));
        }
    }
    Ok(())
}

/// Moves the folders [names] of [MANAGED] from [from] to [to] without ever
/// losing the old copy: each is copied beside its destination and checked,
/// then put in place; [commit] saves the new location; only then do the old
/// folders go. When anything fails the old folders stay as they were,
/// what was in [to] is put back, and the error is returned.
pub fn migrate(
    from: &Path,
    to: &Path,
    names: &[&str],
    commit: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let plain = |name: &&&str| {
        let mut parts = Path::new(name).components();
        matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none()
    };
    prepare(to)?;
    if normal(from) == normal(to) {
        return commit();
    }
    let names: Vec<&str> = names
        .iter()
        .filter(plain)
        .filter(|name| from.join(name).is_dir())
        .copied()
        .collect();
    let tag = std::process::id();
    let staged = |name: &str| to.join(format!("{name}.migrating-{tag}"));
    let replaced = |name: &str| to.join(format!("{name}.replaced-{tag}"));
    let moved = (|| {
        for name in &names {
            copy(&from.join(name), &staged(name))?;
        }
        for name in &names {
            if to.join(name).exists() {
                fs::rename(to.join(name), replaced(name))?;
            }
            fs::rename(staged(name), to.join(name))?;
        }
        commit()
    })();
    for name in &names {
        // A leftover folder of either name is harmless.
        if moved.is_ok() {
            let _ = fs::remove_dir_all(replaced(name));
            let _ = fs::remove_dir_all(from.join(name));
        } else {
            if replaced(name).exists() {
                let _ = fs::remove_dir_all(to.join(name));
                let _ = fs::rename(replaced(name), to.join(name));
            }
            let _ = fs::remove_dir_all(staged(name));
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumtub-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn filled(root: &Path) {
        prepare(root).unwrap();
        fs::create_dir_all(root.join("yt-dlp/a/b")).unwrap();
        fs::write(root.join("yt-dlp/a/b/c"), b"12345").unwrap();
        fs::write(root.join("other"), b"mine").unwrap();
    }

    #[test]
    fn lists_the_files_under_a_folder_and_its_folders() {
        let dir = folder("list");
        filled(&dir);
        let (files, folders) = list(&dir);
        assert_eq!(files.iter().map(|(_, s)| s).sum::<u64>(), 9);
        assert_eq!(folders.len(), MANAGED.len() + 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_cache_inside_the_other_is_nested() {
        let dir = folder("nested");
        filled(&dir);
        assert!(nested(&dir, &dir.join("temp").join(CHOSEN_NAME)));
        assert!(nested(&dir.join("mpv/x"), &dir));
        assert!(!nested(&dir, &dir.join(CHOSEN_NAME)));
        assert!(!nested(&dir, &dir.join("temporary")));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("temp"), dir.join("link")).unwrap();
            assert!(nested(&dir, &dir.join("link").join(CHOSEN_NAME)));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moves_its_own_folders_alone() {
        let dir = folder("move");
        let (old, new) = (dir.join("old"), dir.join("new"));
        filled(&old);
        fs::create_dir_all(new.join("yt-dlp")).unwrap();
        fs::write(new.join("yt-dlp/before"), b"1").unwrap();
        migrate(&old, &new, &MANAGED, || Ok(())).unwrap();
        assert_eq!(fs::read(new.join("yt-dlp/a/b/c")).unwrap(), b"12345");
        assert!(!new.join("yt-dlp/before").exists());
        assert!(!old.join("yt-dlp").exists());
        assert!(old.join("other").exists());
        assert_eq!(fs::read_dir(&new).unwrap().count(), MANAGED.len());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_move_changes_nothing() {
        let dir = folder("fail");
        let (old, new) = (dir.join("old"), dir.join("new"));
        filled(&old);
        fs::create_dir_all(new.join("yt-dlp")).unwrap();
        fs::write(new.join("yt-dlp/before"), b"1").unwrap();
        let failed = migrate(&old, &new, &MANAGED, || Err(io::Error::other("full")));
        assert!(failed.is_err());
        assert!(old.join("yt-dlp/a/b/c").exists());
        assert!(new.join("yt-dlp/before").exists());
        assert!(!new.join("yt-dlp/a").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moving_to_the_same_place_keeps_the_cache() {
        let dir = folder("same");
        filled(&dir);
        migrate(&dir, &dir.join("."), &MANAGED, || Ok(())).unwrap();
        assert!(dir.join("yt-dlp/a/b/c").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
