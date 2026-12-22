//! Lumtub's own log (lib/app_log.dart): `logs/lumtub.log` in the app's data
//! folder on every system, phones included, where NSH's runner keeps only
//! warnings in its own file and phones keep none. One line per record,
//! `<UTC time> <LEVEL> <message>`, with tokens and signed stream addresses
//! taken out (`lumtub_platform::redact`); past [MAX_BYTES] it becomes
//! `lumtub.old.log`. The `app_*!` macros write here and to NSH's logger.

use std::fmt;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use log::Level;
use nsh_core::prelude::*;

use crate::ytdlp::app_root;

const MAX_BYTES: u64 = 1024 * 1024;
/// The most bytes of the logs an export keeps, the newest.
const MAX_EXPORT: usize = 4 << 20;
const NAMES: [&str; 2] = ["lumtub.old.log", "lumtub.log"];

/// The least important level written: 0 off, 1 errors, 2 warnings, 3 info
/// (the default), 4 debug.
static LEVEL: AtomicU8 = AtomicU8::new(3);
static WRITING: Mutex<()> = Mutex::new(());

/// Whether Lumtub's log is on, which a crash dump follows.
#[cfg(windows)]
pub(crate) fn logging() -> bool {
    LEVEL.load(Ordering::Relaxed) > 0
}

fn folder() -> Option<PathBuf> {
    Some(app_root()?.join("logs"))
}

fn tag(level: Level) -> &'static str {
    match level {
        Level::Error => "ERROR",
        Level::Warn => "WARN ",
        Level::Info => "INFO ",
        Level::Debug | Level::Trace => "DEBUG",
    }
}

/// [seconds] since 1970 as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn utc(seconds: u64, millis: u32) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// The file name an exported log has: `lumtub-log-20261217-0100.txt`, the
/// time of [seconds] in UTC.
fn export_name(seconds: u64) -> String {
    let stamp = utc(seconds, 0);
    format!(
        "lumtub-log-{}{}{}-{}{}.txt",
        &stamp[0..4],
        &stamp[5..7],
        &stamp[8..10],
        &stamp[11..13],
        &stamp[14..16]
    )
}

/// Seconds since 1970 now.
fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether a line at [level] is written to Lumtub's log.
fn kept(level: Level) -> bool {
    level as u8 <= LEVEL.load(Ordering::Relaxed)
}

/// [message] at [level] to NSH's logger (as from [target], the calling
/// module) and Lumtub's log, made once.
pub fn record(target: &str, level: Level, message: fmt::Arguments<'_>) {
    let to_nsh = log::log_enabled!(target: target, level);
    if !to_nsh && !kept(level) {
        return;
    }
    let text = message.to_string();
    if to_nsh {
        log::log!(target: target, level, "{text}");
    }
    write(level, format_args!("{text}"));
}

/// Appends a line at [level], when the chosen level keeps it.
pub fn write(level: Level, message: fmt::Arguments<'_>) {
    if !kept(level) {
        return;
    }
    let Some(folder) = folder() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let line = format!(
        "{} {} {}\n",
        utc(now.as_secs(), now.subsec_millis()),
        tag(level),
        lumtub_platform::redact::redact(&message.to_string())
    );
    let _held = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = std::fs::create_dir_all(&folder);
    let file = folder.join(NAMES[1]);
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(&file, folder.join(NAMES[0]));
    }
    if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(&file) {
        let _ = out.write_all(line.as_bytes());
    }
}

/// Writes panics to the log too, then lets the hook before them run.
pub(crate) fn keep_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            write(Level::Error, format_args!("panic: {info}"));
            before(info);
        }));
    });
}

/// An error, to NSH's logger and Lumtub's log.
#[macro_export]
macro_rules! app_error {
    ($($arg:tt)+) => {
        $crate::app_log::record(module_path!(), log::Level::Error, format_args!($($arg)+))
    };
}

/// A warning, to NSH's logger and Lumtub's log.
#[macro_export]
macro_rules! app_warn {
    ($($arg:tt)+) => {
        $crate::app_log::record(module_path!(), log::Level::Warn, format_args!($($arg)+))
    };
}

/// What Lumtub did, to NSH's logger and Lumtub's log.
#[macro_export]
macro_rules! app_info {
    ($($arg:tt)+) => {
        $crate::app_log::record(module_path!(), log::Level::Info, format_args!($($arg)+))
    };
}

/// Details, to NSH's logger and Lumtub's log.
#[macro_export]
macro_rules! app_debug {
    ($($arg:tt)+) => {
        $crate::app_log::record(module_path!(), log::Level::Debug, format_args!($($arg)+))
    };
}

/// Writes [text] to a new file called [name] in [folder], or `name-2`,
/// `name-3`, … when one is there already, and never over a file; the path.
/// A file that could not be written whole is removed.
fn write_new(folder: &std::path::Path, name: &str, text: &str) -> Result<PathBuf, String> {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 1..100 {
        let path = if n == 1 {
            folder.join(name)
        } else {
            folder.join(format!("{stem}-{n}.{extension}"))
        };
        let file = OpenOptions::new().write(true).create_new(true).open(&path);
        let mut file = match file {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        if let Err(e) = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
        {
            let _ = std::fs::remove_file(&path);
            return Err(e.to_string());
        }
        return Ok(path);
    }
    Err("Too many exports of this minute.".to_owned())
}

/// The app log file in the data folder, shared by Rust and TSX.
#[module]
pub struct Logs;

#[module]
impl Logs {
    /// Sets the level kept (`off`, `error`, `warn`, `info`, `debug`).
    pub fn set_level(level: String) {
        let value = match level.as_str() {
            "off" => 0,
            "error" => 1,
            "warn" => 2,
            "debug" => 4,
            _ => 3,
        };
        LEVEL.store(value, Ordering::Relaxed);
        keep_panics();
        #[cfg(windows)]
        crate::crash_dump::install();
    }

    /// A line from the app's TypeScript (`console` has its own place).
    pub fn write(level: String, text: String) {
        let level = match level.as_str() {
            "error" => Level::Error,
            "warn" => Level::Warn,
            "debug" => Level::Debug,
            _ => Level::Info,
        };
        write(level, format_args!("{text}"));
    }

    /// The previous log and this one, oldest first.
    pub async fn read() -> String {
        let Some(folder) = folder() else {
            return String::new();
        };
        lumtub_net::http::runtime()
            .spawn_blocking(move || {
                NAMES
                    .iter()
                    .filter_map(|name| std::fs::read_to_string(folder.join(name)).ok())
                    .collect()
            })
            .await
            .unwrap_or_default()
    }

    /// The previous log and this one, at most [MAX_EXPORT] bytes of their
    /// end, for an export.
    async fn export_text() -> String {
        let mut text = Self::read().await;
        if text.len() > MAX_EXPORT {
            let from = text.ceil_char_boundary(text.len() - MAX_EXPORT);
            text.drain(..from);
        }
        text
    }

    /// The name an export is offered under (`lumtub-log-20261217-0100.txt`).
    pub fn export_name() -> String {
        export_name(now_seconds())
    }

    /// Saves the logs as a text file in the download folder (`Export log`),
    /// off the UI thread; the file's path, or rejects with why it could not
    /// be written.
    pub async fn export() -> Result<String, String> {
        Self::export_in(
            std::path::PathBuf::from(crate::downloads::directory()),
            false,
        )
        .await
    }

    /// Saves the logs at [path], the one the user chose in the save dialog
    /// (`saveFileAs`), through a temporary file so a failed write never
    /// leaves half a file.
    pub async fn export_to(path: String) -> Result<String, String> {
        let text = Self::export_text().await;
        lumtub_net::http::runtime()
            .spawn_blocking(move || {
                let temp = format!("{path}.tmp");
                std::fs::write(&temp, text.as_bytes())
                    .and_then(|()| std::fs::rename(&temp, &path))
                    .map_err(|e| {
                        let _ = std::fs::remove_file(&temp);
                        e.to_string()
                    })?;
                Ok(path)
            })
            .await
            .map_err(|_| "The export was stopped.".to_owned())?
    }

    /// Writes the logs as a text file under the app's data folder, for the
    /// share sheet (phones: `saveFile`); the file's path, or why not.
    pub async fn export_to_share() -> Result<String, String> {
        let folder = nsh_core::data_dir()
            .ok_or("No data folder.")?
            .join("exports");
        Self::export_in(folder, true).await
    }

    /// Writes the logs as a new file in [folder], first emptying it when
    /// [fresh].
    async fn export_in(folder: PathBuf, fresh: bool) -> Result<String, String> {
        let text = Self::export_text().await;
        let name = export_name(now_seconds());
        lumtub_net::http::runtime()
            .spawn_blocking(move || {
                if fresh && let Ok(old) = std::fs::read_dir(&folder) {
                    for entry in old.flatten() {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
                std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let path = write_new(&folder, &name, &text)?;
                Ok(path.to_string_lossy().into_owned())
            })
            .await
            .map_err(|_| "The export was stopped.".to_owned())?
    }

    /// Empties both logs.
    pub fn clear() {
        let Some(folder) = folder() else {
            return;
        };
        let _held = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        for name in NAMES {
            let _ = std::fs::write(folder.join(name), b"");
        }
    }

    /// Opens the logs' folder in the system's file manager (desktops).
    pub fn reveal() -> bool {
        folder().is_some_and(|f| {
            let _ = std::fs::create_dir_all(&f);
            crate::downloads::reveal(None, &f.to_string_lossy())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_log_is_named_by_its_minute() {
        assert_eq!(
            export_name(1_797_469_200 + 61),
            "lumtub-log-20261217-0101.txt"
        );
    }

    #[test]
    fn an_export_never_replaces_a_file() {
        let dir = std::env::temp_dir().join(format!("lumtub-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = write_new(&dir, "log.txt", "one").unwrap();
        let second = write_new(&dir, "log.txt", "two").unwrap();
        assert_eq!(first, dir.join("log.txt"));
        assert_eq!(second, dir.join("log-2.txt"));
        assert_eq!(std::fs::read_to_string(first).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(second).unwrap(), "two");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn times_are_written_as_utc_dates() {
        assert_eq!(utc(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc(1_797_469_200, 42), "2026-12-17T01:00:00.042Z");
        assert_eq!(utc(951_782_400, 0), "2000-02-29T00:00:00.000Z");
    }
}
