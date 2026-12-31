//! How the last run of Lumtub ended, for the log of the next one.
//!
//! A run that ends in a crash cannot log it: a native fault, a fast fail
//! from a hardened library or a Rust panic (release builds abort) ends the
//! process before Dart sees anything. So each run leaves a marker in the
//! logs folder that a normal exit removes, a panic writes its message
//! beside it, and the Windows runner writes a minidump. The next start
//! finds what is left and says in one line what ended the last run:
//! the panic, or the exception, the module and offset it happened at and
//! the code addresses on the crashing thread's stack, which are enough to
//! find the place in a build without asking anyone for the dump.

use std::ffi::c_char;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::atomic::write_atomic;
use lumtub_ffi::{give, text};

/// Left in the logs folder while a run lasts.
const MARKER: &str = "lumtub-running";
/// What a Rust panic said, written just before the process aborts.
const PANIC: &str = "lumtub-panic.txt";
/// The most of a crash dump that is read; the runner's dumps hold thread
/// stacks only and are a few MiB at most.
const MAX_DUMP: u64 = 64 << 20;
/// The most of a panic message that is kept.
const MAX_PANIC: usize = 4 << 10;
/// How many code addresses from the stack are named.
const MAX_FRAMES: usize = 16;
/// How much of the stack above the stack pointer is searched for them.
const MAX_STACK_SCAN: usize = 64 << 10;
/// More modules than a process of Lumtub loads; past it the list is cut.
const MAX_MODULES: usize = 4096;

/// The logs folder of this run, once [begin] has been called.
static LOGS: Mutex<Option<PathBuf>> = Mutex::new(None);
static HOOK: OnceLock<()> = OnceLock::new();

/// Starts a run with its logs in [logs]: what ended the previous run, if
/// it did not exit normally, and a fresh marker for this one. Also makes
/// panics write their message there before the process aborts.
pub fn begin(logs: &Path) -> Option<String> {
    *LOGS.lock().expect("lock poisoned by a panic") = Some(logs.to_path_buf());
    HOOK.get_or_init(install_panic_hook);
    let marker = logs.join(MARKER);
    let report = previous(logs, &marker);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // Not being able to write the marker only loses the next report.
    let _ = write_atomic(&marker, now.to_string().as_bytes(), None);
    report
}

/// This run is ending normally: the next start reports nothing.
pub fn end() {
    let logs = LOGS.lock().expect("lock poisoned by a panic").clone();
    if let Some(logs) = logs {
        let _ = fs::remove_file(logs.join(MARKER));
    }
}

fn install_panic_hook() {
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info
            .location()
            .map_or_else(String::new, |l| format!(" at {}:{}", l.file(), l.line()));
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let thread = std::thread::current();
        let line = format!(
            "thread '{}' panicked{place}: {message}",
            thread.name().unwrap_or("unnamed")
        );
        // try_lock: a panic while the lock is held must not wait for itself.
        let logs = LOGS.try_lock().ok().and_then(|logs| logs.clone());
        if let Some(logs) = logs {
            let _ = fs::write(logs.join(PANIC), cut(&line, MAX_PANIC));
        }
        earlier(info);
    }));
}

/// What ended the run that left [marker], or None when it exited normally
/// (no marker). Reads and removes the panic message it left.
fn previous(logs: &Path, marker: &Path) -> Option<String> {
    let started = fs::metadata(marker).and_then(|m| m.modified()).ok()?;
    let panic_file = logs.join(PANIC);
    let panic = fs::read(&panic_file).ok();
    let _ = fs::remove_file(&panic_file);
    if let Some(panic) = panic {
        let message = String::from_utf8_lossy(&panic);
        return Some(format!(
            "The last run ended in a panic of the core: {}",
            cut(message.trim(), MAX_PANIC)
        ));
    }
    let crash = newest_dump(logs, started, /* early= */ false).map(|path| describe_dump(&path));
    let early = newest_dump(logs, started, /* early= */ true).map(|path| describe_dump(&path));
    Some(match (crash, early) {
        (Some(crash), _) => format!("The last run crashed: {crash}"),
        (None, Some(early)) => format!(
            "The last run did not exit normally; the first fault in it was: {early}. A fault \
             inside a window message (0xc000041d) or a fast fail ends the process without a \
             dump of its own"
        ),
        (None, None) => "The last run did not exit normally and left no crash dump: a fast fail \
            (a failed check in a hardened library), a forced end or a power loss"
            .to_string(),
    })
}

/// The summary of the dump at [path] and its file name.
fn describe_dump(path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    match read_capped(path, MAX_DUMP).and_then(|bytes| summarize(&bytes)) {
        Some(summary) => format!("{summary} ({name})"),
        None => format!("its dump {name} could not be read"),
    }
}

/// The newest `lumtub-crash-*.dmp` in [logs] written after [since]: of the
/// ones the runner wrote at the first fault of a run (`-early.dmp`), or
/// of those it wrote when the process crashed.
fn newest_dump(logs: &Path, since: SystemTime, early: bool) -> Option<PathBuf> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(logs).ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("lumtub-crash-")
            || !name.ends_with(".dmp")
            || name.ends_with("-early.dmp") != early
        {
            continue;
        }
        let Ok(written) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if written < since || newest.as_ref().is_some_and(|(at, _)| *at >= written) {
            continue;
        }
        newest = Some((written, entry.path()));
    }
    newest.map(|(_, path)| path)
}

fn read_capped(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn cut(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A loaded module: where it is and what it is called.
struct Module {
    base: u64,
    size: u64,
    name: String,
    stamp: u32,
}

/// The crash in a minidump in one line: the exception, where it happened
/// and the code addresses on the crashing thread's stack, each as
/// `module+0xoffset`. None when [dump] is not a minidump with an
/// exception. Linear in the size of the dump; every count and offset in
/// it is checked against the bytes there are.
pub fn summarize(dump: &[u8]) -> Option<String> {
    const SIGNATURE: u32 = 0x504d_444d; // "MDMP"
    if u32_at(dump, 0)? != SIGNATURE {
        return None;
    }
    let streams = u32_at(dump, 8)? as usize;
    let directory = u32_at(dump, 12)? as usize;
    let mut exception = None;
    let mut modules = None;
    let mut threads = None;
    let mut arm64 = false;
    for i in 0..streams.min(256) {
        let entry = directory.checked_add(i.checked_mul(12)?)?;
        let kind = u32_at(dump, entry)?;
        let size = u32_at(dump, entry + 4)? as usize;
        let at = u32_at(dump, entry + 8)? as usize;
        let body = dump.get(at..at.checked_add(size)?)?;
        match kind {
            3 => threads = Some(body),
            4 => modules = Some(body),
            6 => exception = Some(body),
            // SystemInfoStream: ProcessorArchitecture 12 is ARM64.
            7 => arm64 = u16_at(body, 0) == Some(12),
            _ => {}
        }
    }
    let exception = exception?;
    let thread_id = u32_at(exception, 0)?;
    let code = u32_at(exception, 8)?;
    let address = u64_at(exception, 24)?;
    let parameters = (u32_at(exception, 32)? as usize).min(15);
    let info: Vec<u64> = (0..parameters)
        .filter_map(|i| u64_at(exception, 40 + i * 8))
        .collect();
    let modules = modules.map_or_else(Vec::new, |body| read_modules(dump, body));
    let mut line = format!("{} at {}", describe(code, &info), place(address, &modules));
    if let Some(module) = module_of(address, &modules) {
        line.push_str(&format!(" (module time stamp {:08x})", module.stamp));
    }

    // The thread's registers when the exception happened.
    let context_size = u32_at(exception, 160)? as usize;
    let context_at = u32_at(exception, 164)? as usize;
    let context = dump.get(context_at..context_at.checked_add(context_size)?)?;
    let (sp, link) = if arm64 {
        (u64_at(context, 0x100), u64_at(context, 8 + 30 * 8))
    } else {
        (u64_at(context, 0x98), None)
    };
    let mut frames = Vec::new();
    if let Some(link) = link.filter(|&l| module_of(l, &modules).is_some()) {
        frames.push(link);
    }
    if let (Some(sp), Some(threads)) = (sp, threads)
        && let Some(stack) = stack_of(dump, threads, thread_id)
    {
        scan(stack, sp, &modules, &mut frames);
    }
    if !frames.is_empty() {
        let named: Vec<String> = frames.iter().map(|&f| place(f, &modules)).collect();
        line.push_str("; code addresses on its stack: ");
        line.push_str(&named.join(", "));
    }
    Some(line)
}

/// The exception code in words, with the address an access violation
/// tried to reach.
fn describe(code: u32, info: &[u64]) -> String {
    let name = match code {
        0xc000_0005 => {
            let verb = match info.first() {
                Some(1) => "writing",
                Some(8) => "running",
                _ => "reading",
            };
            return match info.get(1) {
                Some(target) => format!("access violation {verb} 0x{target:x} (0xc0000005)"),
                None => "access violation (0xc0000005)".to_string(),
            };
        }
        0xc000_001d => "illegal instruction",
        0xc000_0096 => "privileged instruction",
        0xc000_00fd => "stack overflow",
        0xc000_0094 => "integer division by zero",
        0xc000_0374 => "heap corruption",
        0xc000_0409 => "stack buffer overrun or fast fail",
        0xc000_0602 => "fail fast",
        0xc000_0006 => "page could not be read in",
        0x8000_0003 => "breakpoint",
        0xe06d_7363 => "C++ exception",
        _ => "exception",
    };
    format!("{name} (0x{code:08x})")
}

/// [address] as `module+0xoffset`, or the bare address outside every module.
fn place(address: u64, modules: &[Module]) -> String {
    match module_of(address, modules) {
        Some(module) => format!("{}+0x{:x}", module.name, address - module.base),
        None => format!("0x{address:x}"),
    }
}

fn module_of(address: u64, modules: &[Module]) -> Option<&Module> {
    modules
        .iter()
        .find(|m| address >= m.base && address - m.base < m.size)
}

/// The module list stream: a count, then 108-byte MINIDUMP_MODULE records,
/// each naming its file by the offset of a MINIDUMP_STRING in [dump].
fn read_modules(dump: &[u8], body: &[u8]) -> Vec<Module> {
    let count = u32_at(body, 0).map_or(0, |n| n as usize).min(MAX_MODULES);
    let mut modules = Vec::with_capacity(count.min(body.len() / 108));
    for i in 0..count {
        let at = 4 + i * 108;
        let (Some(base), Some(size), Some(stamp), Some(name_at)) = (
            u64_at(body, at),
            u32_at(body, at + 8),
            u32_at(body, at + 16),
            u32_at(body, at + 20),
        ) else {
            break;
        };
        modules.push(Module {
            base,
            size: u64::from(size),
            name: file_name(dump, name_at as usize).unwrap_or_else(|| "?".to_string()),
            stamp,
        });
    }
    modules
}

/// The last part of the path in the MINIDUMP_STRING at [at]: its length in
/// bytes, then that much UTF-16.
fn file_name(dump: &[u8], at: usize) -> Option<String> {
    const MAX_NAME: usize = 1024;
    let length = (u32_at(dump, at)? as usize).min(MAX_NAME);
    let start = at.checked_add(4)?;
    let bytes = dump.get(start..start.checked_add(length)?)?;
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let path = String::from_utf16_lossy(&units);
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    Some(name.to_string())
}

/// The memory of [thread_id]'s stack: where it starts and its bytes.
fn stack_of<'a>(dump: &'a [u8], threads: &[u8], thread_id: u32) -> Option<(u64, &'a [u8])> {
    let count = u32_at(threads, 0)? as usize;
    for i in 0..count.min(threads.len() / 48) {
        let at = 4 + i * 48;
        if u32_at(threads, at)? != thread_id {
            continue;
        }
        let start = u64_at(threads, at + 24)?;
        let size = u32_at(threads, at + 32)? as usize;
        let rva = u32_at(threads, at + 36)? as usize;
        return Some((start, dump.get(rva..rva.checked_add(size)?)?));
    }
    None
}

/// Adds to [frames] the values from the stack pointer [sp] up that point
/// into a module, up to [MAX_FRAMES]: return addresses, with some stale
/// ones among them, as no unwind data is at hand.
fn scan((start, stack): (u64, &[u8]), sp: u64, modules: &[Module], frames: &mut Vec<u64>) {
    let Some(above) = sp
        .checked_sub(start)
        .and_then(|from| stack.get(usize::try_from(from).ok()?..))
    else {
        return;
    };
    for bytes in above.as_chunks::<8>().0.iter().take(MAX_STACK_SCAN / 8) {
        if frames.len() >= MAX_FRAMES {
            break;
        }
        let value = u64::from_le_bytes(*bytes);
        if module_of(value, modules).is_some() && frames.last() != Some(&value) {
            frames.push(value);
        }
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

/// [begin] for Dart: what ended the last run, or null when it exited
/// normally or [logs] is empty. Free the text with `lumtub_string_free`.
/// It reads files, so call it off the UI isolate; any thread may call it.
///
/// # Safety
/// [logs] must be null or point to [length] bytes of UTF-8, the logs
/// folder's path, which the call only reads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_last_run_begin(logs: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `logs` is null or points to `length` readable bytes, per this function's `# Safety`.
    let logs = unsafe { text(logs, length) };
    if logs.is_empty() {
        return std::ptr::null_mut();
    }
    begin(Path::new(logs)).map_or(std::ptr::null_mut(), |report| {
        give(report.replace('\0', ""))
    })
}

/// [end] for Dart, when the app exits normally. Any thread may call it.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_last_run_end() {
    end();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minidump as the runner writes one: system info, a module list, a
    /// thread list with one stack and an exception with its context.
    fn dump(code: u32, info: &[u64], arm64: bool, stack_values: &[u64]) -> Vec<u8> {
        let mut out = vec![0u8; 32];
        let mut directory = Vec::new();
        let mut add = |out: &mut Vec<u8>, kind: u32, body: &[u8]| {
            let at = out.len() as u32;
            out.extend_from_slice(body);
            directory.push((kind, body.len() as u32, at));
        };
        // A module name: length in bytes, then UTF-16.
        let name: Vec<u16> = "C:\\Lumtub\\flutter_windows.dll".encode_utf16().collect();
        let name_at = out.len() as u32;
        out.extend_from_slice(&((name.len() * 2) as u32).to_le_bytes());
        for unit in &name {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        let mut system = vec![0u8; 56];
        system[0..2].copy_from_slice(&(if arm64 { 12u16 } else { 9 }).to_le_bytes());
        add(&mut out, 7, &system);
        let mut modules = 1u32.to_le_bytes().to_vec();
        let mut module = vec![0u8; 108];
        module[0..8].copy_from_slice(&0x7ff0_0000_0000u64.to_le_bytes());
        module[8..12].copy_from_slice(&0x0100_0000u32.to_le_bytes());
        module[16..20].copy_from_slice(&0x6789_abcdu32.to_le_bytes());
        module[20..24].copy_from_slice(&name_at.to_le_bytes());
        modules.extend_from_slice(&module);
        add(&mut out, 4, &modules);
        // The stack: some zeroes, then the given values.
        let stack_start = 0x1000_0000u64;
        let mut stack = vec![0u8; 16];
        for value in stack_values {
            stack.extend_from_slice(&value.to_le_bytes());
        }
        let stack_at = out.len() as u32;
        out.extend_from_slice(&stack);
        let mut threads = 1u32.to_le_bytes().to_vec();
        let mut thread = vec![0u8; 48];
        thread[0..4].copy_from_slice(&7u32.to_le_bytes());
        thread[24..32].copy_from_slice(&stack_start.to_le_bytes());
        thread[32..36].copy_from_slice(&(stack.len() as u32).to_le_bytes());
        thread[36..40].copy_from_slice(&stack_at.to_le_bytes());
        threads.extend_from_slice(&thread);
        add(&mut out, 3, &threads);
        let mut context = vec![0u8; 0x4d0];
        if arm64 {
            context[0xf8..0x100].copy_from_slice(&0x7ff0_0000_0400u64.to_le_bytes());
            context[0x100..0x108].copy_from_slice(&(stack_start + 16).to_le_bytes());
        } else {
            context[0x98..0xa0].copy_from_slice(&(stack_start + 16).to_le_bytes());
        }
        let context_at = out.len() as u32;
        out.extend_from_slice(&context);
        let mut exception = vec![0u8; 168];
        exception[0..4].copy_from_slice(&7u32.to_le_bytes());
        exception[8..12].copy_from_slice(&code.to_le_bytes());
        exception[24..32].copy_from_slice(&0x7ff0_0012_3456u64.to_le_bytes());
        exception[32..36].copy_from_slice(&(info.len() as u32).to_le_bytes());
        for (i, value) in info.iter().enumerate() {
            exception[40 + i * 8..48 + i * 8].copy_from_slice(&value.to_le_bytes());
        }
        exception[160..164].copy_from_slice(&(context.len() as u32).to_le_bytes());
        exception[164..168].copy_from_slice(&context_at.to_le_bytes());
        add(&mut out, 6, &exception);
        let directory_at = out.len() as u32;
        for (kind, size, at) in &directory {
            out.extend_from_slice(&kind.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&at.to_le_bytes());
        }
        out[0..4].copy_from_slice(b"MDMP");
        out[8..12].copy_from_slice(&(directory.len() as u32).to_le_bytes());
        out[12..16].copy_from_slice(&directory_at.to_le_bytes());
        out
    }

    #[test]
    fn names_an_access_violation_its_module_and_the_stack() {
        let bytes = dump(
            0xc000_0005,
            &[0, 0x10],
            false,
            &[0x42, 0x7ff0_0000_1000, 0x7ff0_0000_1000, 0x7ff0_0000_2000],
        );
        assert_eq!(
            summarize(&bytes).as_deref(),
            Some(
                "access violation reading 0x10 (0xc0000005) at flutter_windows.dll+0x123456 \
                 (module time stamp 6789abcd); code addresses on its stack: \
                 flutter_windows.dll+0x1000, flutter_windows.dll+0x2000"
            )
        );
    }

    #[test]
    fn arm64_takes_the_link_register_first() {
        let bytes = dump(0xc000_0409, &[], true, &[0x7ff0_0000_2000]);
        let summary = summarize(&bytes).expect("a summary");
        assert!(summary.starts_with("stack buffer overrun or fast fail (0xc0000409)"));
        assert!(summary.ends_with("flutter_windows.dll+0x400, flutter_windows.dll+0x2000"));
    }

    #[test]
    fn cut_or_foreign_files_give_nothing() {
        let bytes = dump(0xc000_0005, &[1, 0], false, &[]);
        for end in 0..bytes.len() {
            // Any prefix either fails cleanly or still names the exception.
            if let Some(summary) = summarize(&bytes[..end]) {
                assert!(summary.contains("0xc0000005"));
            }
        }
        assert_eq!(summarize(b"not a dump at all"), None);
    }

    #[test]
    fn a_stack_pointer_outside_the_stack_finds_nothing() {
        let modules = [Module {
            base: 0,
            size: u64::MAX,
            name: "any".to_string(),
            stamp: 0,
        }];
        for sp in [0, 2, 3 + 17, u64::MAX - 1, u64::MAX] {
            let mut frames = Vec::new();
            scan((3, &[1; 16]), sp, &modules, &mut frames);
            assert!(frames.is_empty(), "{sp:#x}");
        }
    }

    #[test]
    fn reports_a_panic_then_a_crash_then_nothing() {
        let folder = std::env::temp_dir().join(format!("lumtub-last-run-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a test folder");
        // A first run: nothing before it.
        assert_eq!(previous(&folder, &folder.join(MARKER)), None);
        write_atomic(&folder.join(MARKER), b"0", None).expect("marker");
        fs::write(
            folder.join(PANIC),
            "thread 'x' panicked at src/a.rs:1: boom",
        )
        .expect("panic");
        let report = previous(&folder, &folder.join(MARKER)).expect("a report");
        assert!(
            report.contains("panic of the core") && report.contains("boom"),
            "{report}"
        );
        assert!(!folder.join(PANIC).exists());
        // A dump written after the marker is read.
        fs::write(
            folder.join("lumtub-crash-20261212-013400.dmp"),
            dump(0xc000_0005, &[1, 8], false, &[]),
        )
        .expect("dump");
        let report = previous(&folder, &folder.join(MARKER)).expect("a report");
        assert!(report.contains("access violation writing 0x8"), "{report}");
        assert!(
            report.contains("lumtub-crash-20261212-013400.dmp"),
            "{report}"
        );
        // A dump of the first fault alone says the run ended without one.
        fs::remove_file(folder.join("lumtub-crash-20261212-013400.dmp")).expect("dump");
        fs::write(
            folder.join("lumtub-crash-20261212-013300-early.dmp"),
            dump(0xc000_0005, &[0, 0], false, &[]),
        )
        .expect("early dump");
        let report = previous(&folder, &folder.join(MARKER)).expect("a report");
        assert!(
            report.contains("first fault in it was: access violation"),
            "{report}"
        );
        // An exit that ran [end] leaves no marker, so nothing to say.
        fs::remove_file(folder.join(MARKER)).expect("marker");
        assert_eq!(previous(&folder, &folder.join(MARKER)), None);
        let _ = fs::remove_dir_all(&folder);
    }
}
