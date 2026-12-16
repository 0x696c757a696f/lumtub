//! One file taken out of a 7z archive: `libmpv-2.dll` from the LGPL
//! libmpv builds the Windows app downloads (lumtub-media-builds ships them
//! as 7z, as zhongfly/mpv-winbuild, which older versions took, did). Windows' own `tar.exe` reads 7z only from Windows 11 23H2 on,
//! so the core does it for every Windows version.
//!
//! The archive's SHA-256 is checked before it gets here, but it is still
//! read as outside data: the decoders' memory and the size written are
//! bounded, and nothing the archive names becomes a path.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, Write};
use std::os::raw::c_char;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sevenz_rust2::{ArchiveReader, EntryDecision, Password};

use crate::taste::{give_json, text};

/// Most memory the decoders' dictionaries and the headers may take, in
/// KiB. libmpv archives use LZMA2 dictionaries of at most 64 MiB.
const MEMORY_LIMIT_KB: usize = 512 * 1024;

/// Largest file taken out; libmpv-2.dll is about 30 MB (zhongfly's was
/// about 100 MB).
pub const MOST_BYTES: u64 = 512 * 1024 * 1024;

/// Why nothing was taken out.
#[derive(Debug, PartialEq, Eq)]
pub enum Miss {
    /// No file of that name in the archive.
    NotFound,
    /// The file is larger than the limit.
    TooLarge,
    /// The archive does not decode, or it could not be read or written.
    Broken(String),
}

impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Miss::NotFound => f.write_str("the archive has no such file"),
            Miss::TooLarge => f.write_str("the file in the archive is too large"),
            Miss::Broken(why) => write!(f, "the archive does not open: {why}"),
        }
    }
}

/// Whether the entry [name] (a path inside the archive, `/` or `\`
/// separated) is a file called [wanted], letter case aside.
fn names(name: &str, wanted: &str) -> bool {
    name.rsplit(['/', '\\'])
        .next()
        .is_some_and(|last| last.eq_ignore_ascii_case(wanted))
}

/// Copies the first file called [wanted] (in any folder of [archive]) to
/// [out], at most [most] bytes. Returns the number of bytes written.
pub fn extract_named<R: Read + Seek, W: Write>(
    archive: R,
    wanted: &str,
    out: &mut W,
    most: u64,
) -> Result<u64, Miss> {
    let mut reader =
        ArchiveReader::new_with_memory_limit(archive, Password::empty(), MEMORY_LIMIT_KB)
            .map_err(|e| Miss::Broken(e.to_string()))?;
    let declared = reader
        .archive()
        .files
        .iter()
        .find(|entry| !entry.is_directory() && names(entry.name(), wanted))
        .map(|entry| entry.size());
    match declared {
        None => return Err(Miss::NotFound),
        Some(size) if size > most => return Err(Miss::TooLarge),
        Some(_) => {}
    }
    let mut result: Option<Result<u64, Miss>> = None;
    reader
        .for_each_entries_with_decision(|entry, data| {
            if entry.is_directory() || !names(entry.name(), wanted) {
                return Ok(EntryDecision::Continue);
            }
            // One byte past the limit tells a file that is too large from
            // one exactly at it.
            let mut limited = data.take(most.saturating_add(1));
            let copied = std::io::copy(&mut limited, out);
            result = Some(match copied {
                Ok(n) if n > most => Err(Miss::TooLarge),
                Ok(n) => Ok(n),
                Err(e) => Err(Miss::Broken(e.to_string())),
            });
            Ok(EntryDecision::Stop)
        })
        .map_err(|e| Miss::Broken(e.to_string()))?;
    result.unwrap_or(Err(Miss::NotFound))
}

/// [extract_named] from the file [archive] into a new file [out]; a
/// partly written [out] is removed.
pub fn extract_file(archive: &Path, wanted: &str, out: &Path) -> Result<u64, Miss> {
    let source = File::open(archive).map_err(|e| Miss::Broken(e.to_string()))?;
    let file = File::create_new(out).map_err(|e| Miss::Broken(e.to_string()))?;
    let mut writer = BufWriter::new(file);
    let written = extract_named(source, wanted, &mut writer, MOST_BYTES).and_then(|n| {
        writer
            .into_inner()
            .map_err(|e| Miss::Broken(e.error().to_string()))?
            .sync_all()
            .map_err(|e| Miss::Broken(e.to_string()))?;
        Ok(n)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(out);
    }
    written
}

#[derive(Deserialize)]
struct Ask {
    archive: String,
    name: String,
    out: String,
}

#[derive(Serialize)]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// [extract_file] for Dart. [json] is `{archive, name, out}` (paths and the
/// file name to look for); the answer is `{bytes}` or `{error}`. Free it
/// with `lumtub_string_free`. It reads and writes files, so call it off the
/// UI isolate.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_7z_extract(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let input = unsafe { text(json, length) };
    let answer = match serde_json::from_str::<Ask>(input) {
        Err(e) => Answer {
            bytes: None,
            error: Some(e.to_string()),
        },
        Ok(ask) => match extract_file(Path::new(&ask.archive), &ask.name, Path::new(&ask.out)) {
            Ok(bytes) => Answer {
                bytes: Some(bytes),
                error: None,
            },
            Err(miss) => Answer {
                bytes: None,
                error: Some(miss.to_string()),
            },
        },
    };
    give_json(&answer)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};

    use super::*;

    /// A 7z archive holding [files] (path, bytes), LZMA2 as 7-Zip writes it.
    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for (name, data) in files {
            writer
                .push_archive_entry(
                    ArchiveEntry::new_file(name),
                    Some(Cursor::new(data.to_vec())),
                )
                .unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn takes_the_named_file_from_a_folder() {
        let dll = vec![7u8; 300_000];
        let bytes = archive(&[
            ("include/mpv/client.h", b"header"),
            ("libmpv.dll.a", b"import library"),
            ("bin/libmpv-2.dll", &dll),
        ]);
        let mut out = Vec::new();
        let n = extract_named(Cursor::new(bytes), "LIBMPV-2.DLL", &mut out, MOST_BYTES).unwrap();
        assert_eq!(n, dll.len() as u64);
        assert_eq!(out, dll);
    }

    #[test]
    fn a_missing_file_is_not_found() {
        let bytes = archive(&[("mpv.exe", b"x")]);
        let mut out = Vec::new();
        assert_eq!(
            extract_named(Cursor::new(bytes), "libmpv-2.dll", &mut out, MOST_BYTES),
            Err(Miss::NotFound)
        );
        assert!(out.is_empty());
    }

    #[test]
    fn a_name_only_ending_like_it_is_not_taken() {
        let bytes = archive(&[("old-libmpv-2.dll", b"x")]);
        assert_eq!(
            extract_named(
                Cursor::new(bytes),
                "libmpv-2.dll",
                &mut Vec::new(),
                MOST_BYTES
            ),
            Err(Miss::NotFound)
        );
    }

    #[test]
    fn a_file_over_the_limit_is_refused_before_decoding() {
        let bytes = archive(&[("libmpv-2.dll", &[1u8; 1000])]);
        let mut out = Vec::new();
        assert_eq!(
            extract_named(Cursor::new(bytes), "libmpv-2.dll", &mut out, 999),
            Err(Miss::TooLarge)
        );
        assert!(out.is_empty());
    }

    #[test]
    fn garbage_is_broken() {
        let result = extract_named(
            Cursor::new(b"not a 7z archive".to_vec()),
            "a",
            &mut Vec::new(),
            10,
        );
        assert!(matches!(result, Err(Miss::Broken(_))));
    }

    #[test]
    fn a_failed_file_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("lumtub-7z-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("a.7z");
        std::fs::write(&source, archive(&[("readme.txt", b"x")])).unwrap();
        let out = dir.join("libmpv-2.dll");
        assert_eq!(
            extract_file(&source, "libmpv-2.dll", &out),
            Err(Miss::NotFound)
        );
        assert!(!out.exists());
        std::fs::write(&source, archive(&[("x/libmpv-2.dll", b"dll")])).unwrap();
        assert_eq!(extract_file(&source, "libmpv-2.dll", &out), Ok(3));
        assert_eq!(std::fs::read(&out).unwrap(), b"dll");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A real libmpv archive, when LUMTUB_7Z_SAMPLE names one.
    #[test]
    fn reads_a_real_libmpv_archive() {
        let Ok(path) = std::env::var("LUMTUB_7Z_SAMPLE") else {
            return;
        };
        let mut out = Vec::new();
        let n = extract_named(
            File::open(path).unwrap(),
            "libmpv-2.dll",
            &mut out,
            MOST_BYTES,
        )
        .unwrap();
        assert!(n > 1_000_000);
        assert_eq!(&out[..2], b"MZ");
    }
}
