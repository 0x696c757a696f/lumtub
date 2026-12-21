//! Hands memory the process has freed back to the system
//! (lib/memory_trim.dart). libmpv frees a closed video's cache and frames,
//! but the C heap keeps the freed pages committed for reuse, so Task
//! Manager still shows them; compacting the process heap decommits the
//! free pages without touching anything in use. Only the process heap: the
//! other heaps belong to system DLLs and drivers.

use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};

/// Compacts the process heap.
pub(crate) fn release_freed_memory() {
    // SAFETY: the process heap handle is valid for the life of the process,
    // and compacting only decommits free blocks.
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
    }
}
