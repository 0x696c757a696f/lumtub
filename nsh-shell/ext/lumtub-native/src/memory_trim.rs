//! Hands memory the process has freed back to the system
//! (lib/memory_trim.dart). libmpv frees a closed video's cache and frames,
//! but the C heap keeps the freed pages committed for reuse, so Task
//! Manager still shows them; compacting the process heap decommits the
//! free pages without touching anything in use. Only the process heap: the
//! other heaps belong to system DLLs and drivers. On Linux glibc's
//! `malloc_trim` and on macOS `malloc_zone_pressure_relief` do the same.

/// Compacts the process heap.
#[cfg(windows)]
pub(crate) fn release_freed_memory() {
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
    // SAFETY: the process heap handle is valid for the life of the process,
    // and compacting only decommits free blocks.
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
    }
}

/// Returns free heap pages to the kernel; musl has no such call.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn release_freed_memory() {
    // SAFETY: takes a plain integer and only releases free pages.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(all(target_os = "linux", not(target_env = "gnu")))]
pub(crate) fn release_freed_memory() {}

/// Returns free heap pages to the system, in every malloc zone.
#[cfg(target_os = "macos")]
pub(crate) fn release_freed_memory() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: usize) -> usize;
    }
    // SAFETY: a null zone means all zones, and only free pages are released.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}
