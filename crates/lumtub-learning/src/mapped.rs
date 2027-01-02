//! Read-only maps of files the app reads in place: the learning pack's
//! dictionary indexes (lib/learning/packed_lines.dart). The system pages
//! a map in from its file as it is read and can drop those pages again,
//! so a dictionary held this way is not the app's own memory, unlike one
//! read into the Dart heap.

use std::ffi::c_void;
use std::fs::File;
use std::path::Path;

use memmap2::Mmap;

use lumtub_ffi::text;

/// Maps the file at `path` for reading; none when it cannot be opened.
///
/// # Safety
/// The file must not be changed while it is mapped; the app writes a new
/// file and renames it instead.
pub unsafe fn map(path: &Path) -> Option<impl AsRef<[u8]> + Send + Sync + use<>> {
    let file = File::open(path).ok()?;
    // SAFETY: the file is only read through the map, and the caller does not
    // change it while it is mapped, per this function's `# Safety`.
    unsafe { Mmap::map(&file) }.ok()
}

/// Maps the file at the UTF-8 path `path` (`len` bytes) for reading.
/// Null when it cannot be opened or is empty. Give the handle to
/// [lumtub_map_data] and [lumtub_map_length], and once to
/// [lumtub_map_close].
///
/// # Safety
/// `path` must point to `len` readable bytes. The file must not be
/// changed while it is mapped; the app writes a new file under a new name
/// instead.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_map_open(path: *const u8, len: usize) -> *mut c_void {
    // SAFETY: `path` points to `len` readable bytes, per this function's `# Safety`.
    let path = unsafe { text(path, len) };
    let Ok(file) = File::open(path) else {
        return std::ptr::null_mut();
    };
    // SAFETY: the file is only read through the map, and the caller does not
    // change it while it is mapped, per this function's `# Safety`.
    let Ok(map) = (unsafe { Mmap::map(&file) }) else {
        return std::ptr::null_mut();
    };
    if map.is_empty() {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(map)).cast()
}

/// The first byte of the map `handle`; null for a null handle.
///
/// # Safety
/// `handle` must be null or come from [lumtub_map_open] and not be closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_map_data(handle: *const c_void) -> *const u8 {
    // SAFETY: `handle` is null or a live `Mmap` from `lumtub_map_open`, per this
    // function's `# Safety`.
    match unsafe { handle.cast::<Mmap>().as_ref() } {
        Some(map) => map.as_ptr(),
        None => std::ptr::null(),
    }
}

/// The length in bytes of the map `handle`; 0 for a null handle.
///
/// # Safety
/// `handle` must be null or come from [lumtub_map_open] and not be closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_map_length(handle: *const c_void) -> usize {
    // SAFETY: `handle` is null or a live `Mmap` from `lumtub_map_open`, per this
    // function's `# Safety`.
    match unsafe { handle.cast::<Mmap>().as_ref() } {
        Some(map) => map.len(),
        None => 0,
    }
}

/// Unmaps `handle`. Dart calls it as the finalizer of the bytes it views
/// the map through, once nothing reads them any more.
///
/// # Safety
/// `handle` must be null or come from [lumtub_map_open], closed only
/// once, and no view of its bytes may be read afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_map_close(handle: *mut c_void) {
    if !handle.is_null() {
        // SAFETY: `handle` was just checked non-null; it came from `Box::into_raw` in
        // `lumtub_map_open` and is closed only once, per this function's `# Safety`.
        drop(unsafe { Box::from_raw(handle.cast::<Mmap>()) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_file_and_closes_it() {
        let dir = std::env::temp_dir().join(format!("lumtub-map-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temporary folder");
        let path = dir.join("lines.packed");
        std::fs::write(&path, b"LTPK one two").expect("written");
        let name = path.to_string_lossy().into_owned();
        // SAFETY: `name` is valid for its length and the file is not changed while mapped.
        let handle = unsafe { lumtub_map_open(name.as_ptr(), name.len()) };
        assert!(!handle.is_null());
        // SAFETY: `handle` is open.
        let (data, length) = unsafe { (lumtub_map_data(handle), lumtub_map_length(handle)) };
        // SAFETY: `data` points to `length` bytes of the open map.
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        assert_eq!(bytes, b"LTPK one two");
        // SAFETY: `handle` is open and closed only here; `bytes` is not read after.
        unsafe { lumtub_map_close(handle) };
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    #[test]
    fn a_missing_or_empty_file_gives_no_map() {
        let missing = "/no/such/lumtub/file";
        // SAFETY: `missing` is valid for its length.
        assert!(unsafe { lumtub_map_open(missing.as_ptr(), missing.len()) }.is_null());
        let dir = std::env::temp_dir().join(format!("lumtub-map-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temporary folder");
        let path = dir.join("empty");
        std::fs::write(&path, b"").expect("written");
        let name = path.to_string_lossy().into_owned();
        // SAFETY: `name` is valid for its length.
        assert!(unsafe { lumtub_map_open(name.as_ptr(), name.len()) }.is_null());
        // SAFETY: null handles are allowed.
        unsafe {
            assert!(lumtub_map_data(std::ptr::null()).is_null());
            assert_eq!(lumtub_map_length(std::ptr::null()), 0);
            lumtub_map_close(std::ptr::null_mut());
        }
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
