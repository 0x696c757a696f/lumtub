//! A small dump of a crashing process beside the logs, for the next
//! diagnosis (`windows/runner/main.cpp`): `lumtub-crash-<time>.dmp` in the
//! logs folder, the newest five kept, none while logging is off. An
//! unhandled exception writes one; the first serious fault of a run is
//! dumped when it happens, before anyone handles it, marked `-early`,
//! because a fault inside a window message ends the process without
//! reaching the unhandled-exception filter.
//!
//! The filters run in a crashing process, where allocating can deadlock
//! or fault again, so the folder is worked out at start and the file name
//! is formatted into a buffer on the stack.

use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};

use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE, MAX_PATH, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION,
    MiniDumpNormal, MiniDumpWithThreadInfo, MiniDumpWriteDump, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
};

/// How many dumps stay in the logs folder.
const KEPT: usize = 5;
const PREFIX: &str = "lumtub-crash-";
const SUFFIX: &str = ".dmp";
const ACCESS_VIOLATION: u32 = 0xc000_0005;
const ILLEGAL_INSTRUCTION: u32 = 0xc000_001d;
const PRIVILEGED_INSTRUCTION: u32 = 0xc000_0096;
const HEAP_CORRUPTION: u32 = 0xc000_0374;

/// The logs folder as UTF-16, without a terminator.
static FOLDER: OnceLock<Vec<u16>> = OnceLock::new();
static EARLY_WRITTEN: AtomicBool = AtomicBool::new(false);

/// Starts writing dumps for this process; once.
pub(crate) fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(folder) = crate::ytdlp::app_root().map(|root| root.join("logs")) else {
            return;
        };
        let _ = std::fs::create_dir_all(&folder);
        prune(&folder);
        let wide: Vec<u16> = folder.as_os_str().encode_wide().collect();
        // Room is left for the file name added at crash time.
        if wide.len() + 40 >= MAX_PATH as usize || FOLDER.set(wide).is_err() {
            return;
        }
        // SAFETY: both filters are `extern "system"` functions that live for
        // the whole process and only read the exception they are given.
        unsafe {
            SetUnhandledExceptionFilter(Some(write_crash));
            AddVectoredExceptionHandler(0, Some(write_first_fault));
        }
    });
}

/// Keeps the newest dumps, leaving one place for the next; the names sort
/// by the time they were written.
fn prune(folder: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut dumps: Vec<_> = entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(PREFIX) && name.ends_with(SUFFIX)
        })
        .map(|e| e.path())
        .collect();
    dumps.sort();
    let old = (dumps.len() + 1).saturating_sub(KEPT);
    for path in &dumps[..old] {
        let _ = std::fs::remove_file(path);
    }
}

/// Appends [text] (ASCII) to [buffer] at [length].
fn push(buffer: &mut [u16], length: &mut usize, text: &str) {
    for byte in text.bytes() {
        if *length + 1 < buffer.len() {
            buffer[*length] = u16::from(byte);
            *length += 1;
        }
    }
}

/// Appends [value] as [width] decimal digits.
fn push_number(buffer: &mut [u16], length: &mut usize, value: u16, width: usize) {
    let mut digits = [b'0'; 4];
    let mut rest = value;
    for slot in digits[..width].iter_mut().rev() {
        *slot = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
    for &digit in &digits[..width] {
        push(buffer, length, char::from(digit).encode_utf8(&mut [0; 4]));
    }
}

/// Writes a dump of [exception] as `lumtub-crash-<time><suffix>.dmp`,
/// unless logging is turned off.
fn write_dump(exception: *const EXCEPTION_POINTERS, suffix: &str) {
    let Some(folder) = FOLDER.get() else {
        return;
    };
    if !crate::app_log::logging() {
        return;
    }
    let mut now = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: `now` is a writable SYSTEMTIME.
    unsafe { GetLocalTime(&mut now) };
    let mut path = [0u16; MAX_PATH as usize];
    let mut length = 0;
    path[..folder.len()].copy_from_slice(folder);
    length += folder.len();
    push(&mut path, &mut length, "\\");
    push(&mut path, &mut length, PREFIX);
    push_number(&mut path, &mut length, now.wYear, 4);
    push_number(&mut path, &mut length, now.wMonth, 2);
    push_number(&mut path, &mut length, now.wDay, 2);
    push(&mut path, &mut length, "-");
    push_number(&mut path, &mut length, now.wHour, 2);
    push_number(&mut path, &mut length, now.wMinute, 2);
    push_number(&mut path, &mut length, now.wSecond, 2);
    push(&mut path, &mut length, suffix);
    push(&mut path, &mut length, SUFFIX);
    // SAFETY: `path` is NUL-terminated (its last element stays 0); the
    // other arguments are plain flags and a null security descriptor.
    let file = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_WRITE,
            0,
            std::ptr::null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if file == INVALID_HANDLE_VALUE {
        return;
    }
    let details = MINIDUMP_EXCEPTION_INFORMATION {
        // SAFETY: reads the calling thread's id.
        ThreadId: unsafe { GetCurrentThreadId() },
        ExceptionPointers: exception.cast_mut(),
        ClientPointers: 0,
    };
    // SAFETY: `file` is the handle just opened, `details` points at the
    // exception the system gave this filter, and the other pointers are
    // null (no user streams, no callback).
    unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            file,
            MiniDumpNormal | MiniDumpWithThreadInfo,
            &details,
            std::ptr::null(),
            std::ptr::null(),
        );
        windows_sys::Win32::Foundation::CloseHandle(file);
    }
}

unsafe extern "system" fn write_crash(exception: *const EXCEPTION_POINTERS) -> i32 {
    write_dump(exception, "");
    // EXCEPTION_CONTINUE_SEARCH
    0
}

unsafe extern "system" fn write_first_fault(exception: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the system gives a valid pointer, or null, which `as_ref` reads as none.
    let code = unsafe { exception.as_ref() }
        // SAFETY: as above, for the record the pointers name.
        .and_then(|pointers| unsafe { pointers.ExceptionRecord.as_ref() })
        .map_or(0, |record| record.ExceptionCode as u32);
    // Stack overflow is left out: the thread has no stack left to write with.
    let serious = matches!(
        code,
        ACCESS_VIOLATION | ILLEGAL_INSTRUCTION | PRIVILEGED_INSTRUCTION | HEAP_CORRUPTION
    );
    if serious && !EARLY_WRITTEN.swap(true, Ordering::SeqCst) {
        write_dump(exception, "-early");
    }
    // EXCEPTION_CONTINUE_SEARCH
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_padded_to_their_width() {
        let mut buffer = [0u16; 16];
        let mut length = 0;
        push_number(&mut buffer, &mut length, 7, 2);
        push_number(&mut buffer, &mut length, 2026, 4);
        let text = String::from_utf16_lossy(&buffer[..length]);
        assert_eq!(text, "072026");
    }
}
