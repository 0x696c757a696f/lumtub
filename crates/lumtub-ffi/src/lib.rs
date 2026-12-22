//! Text passed across the C interface: what a caller hands in as bytes and a
//! length, and the strings handed back, which the caller frees.

use std::ffi::{CString, c_char};

/// The UTF-8 text at [ptr], empty when null, empty or not UTF-8.
///
/// # Safety
/// [ptr] must be null or point to [len] readable bytes that stay unchanged
/// while the text is used.
pub unsafe fn text<'a>(ptr: *const u8, len: usize) -> &'a str {
    if ptr.is_null() || len == 0 {
        return "";
    }
    // SAFETY: `ptr` is non-null and `len` is above zero (checked above), and the caller guarantees
    // `len` readable bytes.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap_or("")
}

/// The most of one answer from outside (YouTube's JSON or HTML, yt-dlp's,
/// a feed) that a parser takes.
pub const MAX_BODY: usize = 32 << 20;

/// [text] for an answer from outside: empty past [MAX_BODY].
///
/// # Safety
/// As for [text].
pub unsafe fn outside<'a>(ptr: *const u8, len: usize) -> &'a str {
    if len > MAX_BODY {
        return "";
    }
    // SAFETY: `ptr` and `len` pass through unchanged, so the caller's guarantee of `len` readable
    // bytes holds.
    unsafe { text(ptr, len) }
}

/// [value] for the caller, freed with [lumtub_string_free]; null when it
/// holds a zero byte.
pub fn give(value: String) -> *mut c_char {
    CString::new(value).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// [give] for [value] as JSON.
pub fn give_json<T: serde::Serialize>(value: &T) -> *mut c_char {
    serde_json::to_string(value).map_or(std::ptr::null_mut(), give)
}

/// Frees a string that one of this library's functions gave.
///
/// # Safety
/// [value] must be null or such a string, not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_string_free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: `value` was just checked non-null; it came from `give` (`CString::into_raw`) and
        // the caller frees it only once.
        drop(unsafe { CString::from_raw(value) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_gives_text() {
        // SAFETY: a live slice and its length, and a null with none.
        unsafe {
            assert_eq!(text(b"ab".as_ptr(), 2), "ab");
            assert_eq!(text(std::ptr::null(), 4), "");
            assert_eq!(outside(b"ab".as_ptr(), MAX_BODY + 1), "");
        }
        let given = give_json(&["a"]);
        // SAFETY: `give_json` made it and it is freed once, after it is read.
        unsafe {
            assert_eq!(std::ffi::CStr::from_ptr(given).to_bytes(), br#"["a"]"#);
            lumtub_string_free(given);
        }
        assert!(give("a\0b".into()).is_null());
    }
}
