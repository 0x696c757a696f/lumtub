//! Unpacks zip archives (lib/zip_archive.dart `extractZip`): stored and
//! deflated files, each checked against its CRC-32. Folders, links and
//! paths leaving the target are skipped; files the archive marks executable
//! are made executable off Windows.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// The most files an archive may hold, the most one file unpacks to, and
/// the most all do.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    pub entries: usize,
    pub entry_bytes: u64,
    pub total_bytes: u64,
}

impl Budget {
    /// For tool and data archives we download from our own sources.
    pub(crate) const LARGE: Budget = Budget {
        entries: 20_000,
        entry_bytes: 1 << 30,
        total_bytes: 3 << 30,
    };
}

fn u16_at(data: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([data[at], data[at + 1]]))
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn damaged() -> String {
    "Damaged zip directory".to_owned()
}

/// Writes the files of [archive] into [into], within [budget].
pub(crate) fn extract(archive: &Path, into: &Path, budget: Budget) -> Result<(), String> {
    let mut file = File::open(archive).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    let tail_start = length.saturating_sub(65_557);
    file.seek(SeekFrom::Start(tail_start))
        .map_err(|e| e.to_string())?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).map_err(|e| e.to_string())?;
    let eocd = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&i| tail[i..i + 4] == [0x50, 0x4b, 5, 6])
        .ok_or("Not a zip archive")?;
    let end = &tail[eocd..];
    let (count, dir_size, dir_offset) = (u16_at(end, 10), u32_at(end, 12), u32_at(end, 16));
    if count == 0xffff || dir_size == u32::MAX || dir_offset == u32::MAX {
        return Err("Zip64 is not supported".into());
    }
    if count > budget.entries {
        return Err("Too many files in the zip".into());
    }
    let (dir_size, dir_offset) = (dir_size as usize, u64::from(dir_offset));
    if dir_size > 16 << 20 || dir_size < count * 46 || dir_offset + dir_size as u64 > length {
        return Err(damaged());
    }
    let mut directory = vec![0; dir_size];
    file.seek(SeekFrom::Start(dir_offset))
        .and_then(|_| file.read_exact(&mut directory))
        .map_err(|_| damaged())?;
    let mut p = 0;
    let mut unpacked = 0u64;
    for _ in 0..count {
        if p + 46 > directory.len() || u32_at(&directory, p) != 0x0201_4b50 {
            return Err(damaged());
        }
        let made_on_unix = directory[p + 5] == 3;
        let method = u16_at(&directory, p + 10);
        let crc = u32_at(&directory, p + 16);
        let packed = u64::from(u32_at(&directory, p + 20));
        let size = u64::from(u32_at(&directory, p + 24));
        let name_length = u16_at(&directory, p + 28);
        let skip = name_length + u16_at(&directory, p + 30) + u16_at(&directory, p + 32);
        let mode = if made_on_unix {
            u32_at(&directory, p + 38) >> 16
        } else {
            0
        };
        let offset = u64::from(u32_at(&directory, p + 42));
        if p + 46 + skip > directory.len() {
            return Err(damaged());
        }
        let name =
            String::from_utf8_lossy(&directory[p + 46..p + 46 + name_length]).replace('\\', "/");
        p += 46 + skip;
        if name.ends_with('/') || (mode & 0xf000 != 0 && mode & 0xf000 != 0x8000) {
            continue;
        }
        let parts: Vec<&str> = name.split('/').collect();
        if name.starts_with('/')
            || parts
                .iter()
                .any(|part| part.is_empty() || *part == "." || *part == ".." || part.contains(':'))
        {
            continue;
        }
        unpacked += size;
        if size > budget.entry_bytes || unpacked > budget.total_bytes {
            return Err("The zip unpacks to too much".into());
        }
        let mut header = [0; 30];
        file.seek(SeekFrom::Start(offset))
            .and_then(|_| file.read_exact(&mut header))
            .map_err(|_| "Damaged zip entry".to_owned())?;
        if u32_at(&header, 0) != 0x0403_4b50 {
            return Err("Damaged zip entry".into());
        }
        let start = offset + 30 + (u16_at(&header, 26) + u16_at(&header, 28)) as u64;
        if method != 0 && method != 8 {
            return Err(format!("Unsupported zip compression {method}"));
        }
        if start + packed > length {
            return Err("Damaged zip entry".into());
        }
        let target = parts
            .iter()
            .fold(into.to_path_buf(), |path, part| path.join(part));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        file.seek(SeekFrom::Start(start))
            .map_err(|e| e.to_string())?;
        let data = (&mut file).take(packed);
        let mut reader: Box<dyn Read + '_> = if method == 8 {
            Box::new(flate2::read::DeflateDecoder::new(data))
        } else {
            Box::new(data)
        };
        let written = write_checked(&mut reader, &target, size, crc);
        if let Err(e) = written {
            let _ = std::fs::remove_file(&target);
            return Err(format!("Zip entry {name}: {e}"));
        }
        #[cfg(unix)]
        if mode & 0o111 != 0 {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
        }
    }
    Ok(())
}

/// Copies [reader] into [target], stopping a bomb at the [size] the archive
/// states, and checks the [crc].
fn write_checked(reader: &mut dyn Read, target: &Path, size: u64, crc: u32) -> Result<(), String> {
    let mut out = File::create(target).map_err(|e| e.to_string())?;
    let mut checksum = flate2::Crc::new();
    let mut buffer = vec![0; 1 << 16];
    let mut total = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > size {
            return Err("larger than it says".into());
        }
        checksum.update(&buffer[..read]);
        out.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
    }
    if total != size || checksum.sum() != crc {
        return Err("damaged".into());
    }
    Ok(())
}

/// A zip of stored files, for tests.
#[cfg(test)]
pub(crate) fn stored_all(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let (crc, size, n) = (crc.sum(), data.len() as u32, name.len() as u16);
        let offset = zip.len() as u32;
        zip.extend(0x0403_4b50u32.to_le_bytes());
        zip.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        zip.extend(crc.to_le_bytes());
        zip.extend(size.to_le_bytes());
        zip.extend(size.to_le_bytes());
        zip.extend(n.to_le_bytes());
        zip.extend(0u16.to_le_bytes());
        zip.extend(name.as_bytes());
        zip.extend(*data);
        directory.extend(0x0201_4b50u32.to_le_bytes());
        directory.extend([20, 3, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        directory.extend(crc.to_le_bytes());
        directory.extend(size.to_le_bytes());
        directory.extend(size.to_le_bytes());
        directory.extend(n.to_le_bytes());
        directory.extend([0, 0, 0, 0, 0, 0, 0, 0]);
        directory.extend((0o100_755u32 << 16).to_le_bytes());
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (start, dir_size, count) = (zip.len() as u32, directory.len() as u32, files.len() as u16);
    zip.extend(directory);
    zip.extend(0x0605_4b50u32.to_le_bytes());
    zip.extend([0, 0, 0, 0]);
    zip.extend(count.to_le_bytes());
    zip.extend(count.to_le_bytes());
    zip.extend(dir_size.to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    zip
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip of one stored file [name] holding [data].
    fn stored(name: &str, data: &[u8]) -> Vec<u8> {
        stored_all(&[(name, data)])
    }

    #[test]
    fn unpacks_a_file_and_skips_paths_leaving_the_folder() {
        let dir = std::env::temp_dir().join(format!("lumtub-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.zip"), stored("bin/tool", b"hello")).unwrap();
        extract(&dir.join("a.zip"), &dir.join("out"), Budget::LARGE).unwrap();
        assert_eq!(std::fs::read(dir.join("out/bin/tool")).unwrap(), b"hello");
        std::fs::write(dir.join("b.zip"), stored("../evil", b"x")).unwrap();
        extract(&dir.join("b.zip"), &dir.join("out2"), Budget::LARGE).unwrap();
        assert!(!dir.join("evil").exists());
        let mut bad = stored("c", b"abc");
        bad[30 + 1] = b'X';
        std::fs::write(dir.join("c.zip"), bad).unwrap();
        assert!(extract(&dir.join("c.zip"), &dir.join("out3"), Budget::LARGE).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_zip_over_its_budget_is_refused() {
        let dir = std::env::temp_dir().join(format!("lumtub-zip-budget-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("a.zip");
        std::fs::write(&archive, stored_all(&[("a", b"12345"), ("b", b"12345")])).unwrap();
        let budget = |entries, entry_bytes, total_bytes| Budget {
            entries,
            entry_bytes,
            total_bytes,
        };
        assert!(extract(&archive, &dir.join("ok"), budget(2, 5, 10)).is_ok());
        assert!(extract(&archive, &dir.join("many"), budget(1, 5, 10)).is_err());
        assert!(extract(&archive, &dir.join("big"), budget(2, 4, 10)).is_err());
        assert!(extract(&archive, &dir.join("all"), budget(2, 5, 9)).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
