//! Writing files so that a reader never sees half of one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// [ms] after the Unix epoch; the epoch itself for a time before it.
pub fn time_of_ms(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}

/// Writes [data] to [path] through a file beside it, so a reader never
/// sees half of it, and dates it [modified].
pub fn write_atomic(path: &Path, data: &[u8], modified: Option<i64>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let result = (|| {
        let mut file = File::create(&partial)?;
        file.write_all(data)?;
        if let Some(ms) = modified {
            file.set_modified(time_of_ms(ms))?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&partial, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_dates_a_file() {
        let folder = std::env::temp_dir().join(format!("lumtub-atomic-{}", std::process::id()));
        let path = folder.join("a/b");
        write_atomic(&path, b"one", Some(1000)).expect("write");
        write_atomic(&path, b"two", Some(2000)).expect("write again");
        assert_eq!(fs::read(&path).expect("read"), b"two");
        let modified = fs::metadata(&path)
            .and_then(|m| m.modified())
            .expect("time");
        assert_eq!(modified, time_of_ms(2000));
        assert!(!folder.join("a/b.part").exists());
        fs::remove_dir_all(folder).expect("clean up");
    }
}
