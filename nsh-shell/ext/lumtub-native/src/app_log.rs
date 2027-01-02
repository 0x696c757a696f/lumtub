//! Lumtub's own log (lib/app_log.dart): `logs/lumtub.log` in the app's data
//! folder on every system, phones included, where NSH's runner keeps only
//! warnings in its own file and phones keep none. One line per record,
//! `<UTC time> <LEVEL> <message>`, with tokens and signed stream addresses
//! taken out (`lumtub_platform::redact`); past [MAX_BYTES] it becomes
//! `lumtub.old.log`. A thread of its own writes the lines, so no caller
//! waits for the disk. The `app_*!` macros write here and to NSH's logger.

use std::fmt;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::Level;
use nsh_core::prelude::*;

use crate::ytdlp::app_root;

const MAX_BYTES: u64 = 1024 * 1024;
/// The most bytes of the logs an export keeps, the newest.
const MAX_EXPORT: usize = 4 << 20;
/// The most records the page of the log is given.
const MAX_RECORDS: usize = 5000;
const NAMES: [&str; 2] = ["lumtub.old.log", "lumtub.log"];
/// The most lines waiting to be written; more are dropped and counted.
const QUEUED: usize = 1024;
/// The longest a flush waits for a disk that hangs.
const FLUSH_WAIT: Duration = Duration::from_secs(2);
const THREAD: &str = "lumtub-log";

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

/// There while logging is off, so that not even the next start writes
/// before the settings are read.
fn off_marker() -> Option<PathBuf> {
    Some(folder()?.join("off"))
}

fn read_off_marker() {
    static READ: std::sync::Once = std::sync::Once::new();
    READ.call_once(|| {
        if off_marker().is_some_and(|marker| marker.exists()) {
            LEVEL.store(0, Ordering::Relaxed);
        }
    });
}

fn keep_off_marker(off: bool) {
    let Some(marker) = off_marker() else {
        return;
    };
    if !off {
        let _ = std::fs::remove_file(marker);
    } else if let Some(folder) = marker.parent() {
        let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&marker, ""));
    }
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
pub(crate) fn kept(level: Level) -> bool {
    read_off_marker();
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

/// What the writer thread is asked.
enum Job {
    Line(String),
    /// Answered once the lines before it are written.
    Flush(SyncSender<()>),
}

/// The lines on their way to the writer thread.
struct Queue {
    jobs: SyncSender<Job>,
    dropped: Arc<AtomicU32>,
}

impl Queue {
    fn new(capacity: usize) -> (Queue, Receiver<Job>) {
        let (jobs, waiting) = sync_channel(capacity);
        let dropped = Arc::default();
        (Queue { jobs, dropped }, waiting)
    }

    /// Never waits: with the queue full the line is counted and let go.
    fn add(&self, line: String) {
        if self.jobs.try_send(Job::Line(line)).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn flush(&self) {
        let (done, written) = sync_channel(1);
        if self.jobs.send(Job::Flush(done)).is_ok() {
            let _ = written.recv_timeout(FLUSH_WAIT);
        }
    }
}

/// The writer thread: waits for lines, so nothing wakes an idle app.
fn drain(jobs: Receiver<Job>, dropped: &AtomicU32, folder: impl Fn() -> Option<PathBuf>) {
    for job in jobs {
        let lost = dropped.swap(0, Ordering::Relaxed);
        if lost > 0
            && let Some(folder) = folder()
        {
            let note = format!("{lost} log lines were dropped");
            append(&folder, &line_of(Level::Warn, &note));
        }
        match job {
            Job::Line(line) => {
                if let Some(folder) = folder() {
                    append(&folder, &line);
                }
            }
            Job::Flush(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// The queue to the writer thread; none where no thread could be started.
fn queue() -> Option<&'static Queue> {
    static QUEUE: OnceLock<Option<Queue>> = OnceLock::new();
    QUEUE
        .get_or_init(|| {
            let (queue, jobs) = Queue::new(QUEUED);
            let dropped = queue.dropped.clone();
            std::thread::Builder::new()
                .name(THREAD.into())
                .spawn(move || drain(jobs, &dropped, folder))
                .ok()
                .map(|_| queue)
        })
        .as_ref()
}

/// Waits until the lines queued so far are in the file: before the log is
/// read or emptied, after a panic and before quitting.
pub(crate) fn flush() {
    // The writer itself would wait for its own answer.
    if std::thread::current().name() != Some(THREAD)
        && let Some(queue) = queue()
    {
        queue.flush();
    }
}

/// [message] at [level] as a line of the log, the time now.
fn line_of(level: Level, message: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Local time, as the clock beside the log page shows it.
    let local = now
        .as_secs()
        .saturating_add_signed(crate::learning::local_offset());
    format!(
        "{} {} {}\n",
        utc(local, now.subsec_millis()).trim_end_matches('Z'),
        tag(level),
        lumtub_platform::redact::redact(message)
    )
}

/// Writes [line] at the end of the log in [folder], rolling it over first
/// when it is past [MAX_BYTES].
fn append(folder: &Path, line: &str) {
    let _held = WRITING.lock().expect("lock poisoned by a panic");
    let _ = std::fs::create_dir_all(folder);
    let file = folder.join(NAMES[1]);
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(&file, folder.join(NAMES[0]));
    }
    if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(&file) {
        let _ = out.write_all(line.as_bytes());
    }
}

/// Appends a line at [level], when the chosen level keeps it.
pub fn write(level: Level, message: fmt::Arguments<'_>) {
    if !kept(level) {
        return;
    }
    let line = line_of(level, &message.to_string());
    match queue() {
        Some(queue) => queue.add(line),
        None => {
            if let Some(folder) = folder() {
                append(&folder, &line);
            }
        }
    }
}

/// Writes panics to the log too, then lets the hook before them run.
pub(crate) fn keep_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // What ended the last run, which a crash could not log itself. A
        // phone ends apps without their leave, so only a desktop asks.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(logs) = folder() {
            std::thread::spawn(move || {
                if let Some(report) = lumtub_platform::last_run::begin(&logs) {
                    write(Level::Warn, format_args!("{report}"));
                }
            });
        }
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // First, so a full queue does not drop the panic.
            flush();
            write(Level::Error, format_args!("panic: {info}"));
            flush();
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

/// One record of the log, for the page that shows it.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LogRecord {
    /// Its place among those shown, the newest last: it stays the same as
    /// others leave.
    pub id: u32,
    /// When it was written, to the second; empty when the log does not say.
    pub time: String,
    /// `error`, `warn`, `info` or `debug`.
    pub level: String,
    pub text: String,
}

/// The time a line of the log starts with, and what follows it.
fn stamped(line: &str) -> Option<(&str, &str)> {
    let (time, rest) = line.split_once(' ')?;
    let digits = |from: usize, to: usize| {
        time.get(from..to)
            .is_some_and(|part| part.bytes().all(|b| b.is_ascii_digit()))
    };
    (digits(0, 4) && time.get(4..5) == Some("-") && digits(5, 7) && time.get(10..11) == Some("T"))
        .then_some((time, rest))
}

/// The newest [most] records of the log [raw] up to [level], the newest
/// first: a line starting with a time begins one, and the lines after it (a
/// panic's) belong to it.
fn records(raw: &str, level: Level, most: usize) -> Vec<LogRecord> {
    let mut found: Vec<(LogRecord, Level)> = Vec::new();
    for line in raw.lines().filter(|line| !line.is_empty()) {
        let Some((time, rest)) = stamped(line) else {
            if let Some((last, _)) = found.last_mut() {
                last.text.push('\n');
                last.text.push_str(line);
            }
            continue;
        };
        let (name, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let (at, text) = match name {
            "ERROR" => (Level::Error, text),
            "WARN" => (Level::Warn, text),
            "INFO" => (Level::Info, text),
            "DEBUG" => (Level::Debug, text),
            _ => (Level::Info, rest),
        };
        let record = LogRecord {
            id: u32::try_from(found.len()).unwrap_or(u32::MAX),
            time: time.chars().take(19).collect::<String>().replace('T', " "),
            level: at.as_str().to_ascii_lowercase(),
            text: text.trim_start().to_owned(),
        };
        found.push((record, at));
    }
    found
        .into_iter()
        .rev()
        .filter(|(_, at)| *at <= level)
        .take(most)
        .map(|(record, _)| record)
        .collect()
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
        read_off_marker();
        LEVEL.store(value, Ordering::Relaxed);
        keep_off_marker(value == 0);
        keep_panics();
        #[cfg(windows)]
        crate::crash_dump::install();
    }

    /// Whether a failure in the interface stops the window, as in tests,
    /// and is not only logged (`kDebugMode`).
    pub fn strict() -> bool {
        cfg!(debug_assertions)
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
                flush();
                NAMES
                    .iter()
                    .filter_map(|name| std::fs::read_to_string(folder.join(name)).ok())
                    .collect()
            })
            .await
            .unwrap_or_default()
    }

    /// The newest records of both logs up to [level] (`error`, `warn`,
    /// `info`, `debug`), the newest first, at most [MAX_RECORDS]; read and
    /// taken apart off the UI thread.
    pub async fn records(level: String) -> Vec<LogRecord> {
        let raw = Self::read().await;
        let level = level.parse().unwrap_or(Level::Debug);
        lumtub_net::http::runtime()
            .spawn_blocking(move || records(&raw, level, MAX_RECORDS))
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

    /// Lumtub quits as it should: the next start has nothing to report.
    pub fn end_run() {
        flush();
        lumtub_platform::last_run::end();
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
        // Or a line still waiting would come back after it.
        flush();
        let _held = WRITING.lock().expect("lock poisoned by a panic");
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
    fn lines_past_the_queue_are_counted_and_the_rest_written_in_order() {
        let dir = std::env::temp_dir().join(format!("lumtub-log-queue-{}", std::process::id()));
        let (queue, jobs) = Queue::new(2);
        for line in ["one\n", "two\n", "three\n"] {
            queue.add(line.to_owned());
        }
        assert_eq!(queue.dropped.load(Ordering::Relaxed), 1);
        let dropped = queue.dropped.clone();
        let folder = dir.clone();
        let writer = std::thread::spawn(move || drain(jobs, &dropped, || Some(folder.clone())));
        queue.flush();
        let written = std::fs::read_to_string(dir.join(NAMES[1])).unwrap();
        let lines: Vec<&str> = written.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].ends_with("1 log lines were dropped"));
        assert_eq!(&lines[1..], ["one", "two"]);
        drop(queue);
        writer.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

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
    fn a_log_is_shown_by_its_records_the_newest_first() {
        let raw = "cut off\n\
                   2026-12-24T00:21:41.042Z INFO  Lumtub started\n\
                   2026-12-24T00:21:42.000Z ERROR panic: at\n  one\n  two\n\
                   2026-12-24T00:21:43.000Z DEBUG a detail\n\
                   2026-12-24T00:21:44 no level\n";
        let all = records(raw, Level::Debug, 10);
        assert_eq!(
            all.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            [
                "no level",
                "a detail",
                "panic: at\n  one\n  two",
                "Lumtub started"
            ]
        );
        assert_eq!(all[3].time, "2026-12-24 00:21:41");
        let errors = records(raw, Level::Error, 10);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].level, "error");
        assert_eq!(records(raw, Level::Debug, 2).len(), 2);
    }

    #[test]
    fn times_are_written_as_utc_dates() {
        assert_eq!(utc(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc(1_797_469_200, 42), "2026-12-17T01:00:00.042Z");
        assert_eq!(utc(951_782_400, 0), "2000-02-29T00:00:00.000Z");
    }
}
