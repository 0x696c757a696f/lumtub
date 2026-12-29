//! The open source licence texts, readable without a network: Lumtub's own
//! licence and notices built in, and the licence files its package carries
//! beside the program.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;

const BUILT_IN: [(&str, &str); 2] = [
    ("Lumtub (AGPL-3.0)", include_str!("../../../../LICENSE")),
    ("NOTICE", include_str!("../../../../NOTICE")),
];
/// Licence files listed at most, and the size of one.
const MOST_FILES: usize = 200;
const MOST_BYTES: u64 = 512 * 1024;
/// Where packages put them, from the program's folder.
const FOLDERS: [&str; 2] = ["licenses", "../share/doc/libmpv/licenses"];

/// Adds the files of `folder` and of the folders in it to `out`, by name.
fn files_in(folder: &Path, deeper: bool, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MOST_FILES {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            if deeper {
                files_in(&path, false, out);
            }
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            out.push((name.to_owned(), path));
        }
    }
}

fn packaged() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let program = std::env::current_exe().ok();
    if let Some(folder) = program.as_deref().and_then(Path::parent) {
        for under in FOLDERS {
            files_in(&folder.join(under), true, &mut out);
        }
    }
    out.sort();
    out
}

/// The text as paragraphs, so that a long one lists only what is on screen.
fn paragraphs(text: &str) -> Vec<String> {
    text.replace('\r', "")
        .split("\n\n")
        .map(|p| p.trim_matches('\n'))
        .filter(|p| !p.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// Open source licences.
#[module]
pub struct Licenses;

#[module]
impl Licenses {
    /// The names of the texts there are.
    pub async fn names() -> Vec<String> {
        tokio::task::spawn_blocking(|| {
            let built_in = BUILT_IN.iter().map(|(name, _)| (*name).to_owned());
            built_in
                .chain(packaged().into_iter().map(|(name, _)| name))
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    /// The paragraphs of the text at `at` in [Licenses::names].
    pub async fn read(at: f64) -> Vec<String> {
        tokio::task::spawn_blocking(move || {
            let at = at.max(0.0) as usize;
            if let Some((_, text)) = BUILT_IN.get(at) {
                return paragraphs(text);
            }
            let files = packaged();
            let Some((_, path)) = files.get(at - BUILT_IN.len()) else {
                return Vec::new();
            };
            if std::fs::metadata(path).map_or(true, |m| m.len() > MOST_BYTES) {
                return Vec::new();
            }
            std::fs::read(path)
                .map(|bytes| paragraphs(&String::from_utf8_lossy(&bytes)))
                .unwrap_or_default()
        })
        .await
        .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_licence_is_split_into_paragraphs() {
        let read = paragraphs(BUILT_IN[0].1);
        assert!(read.len() > 20);
        assert!(read[0].contains("GNU AFFERO"));
        assert_eq!(paragraphs("a\r\n\r\n\r\nb\n"), ["a", "b"]);
    }
}
