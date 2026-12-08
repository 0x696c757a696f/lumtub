//! A 7z archive from the network (libmpv for Windows).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut out = Vec::new();
    let _ = lumtub_core::seven_zip::extract_named(
        std::io::Cursor::new(data),
        "libmpv-2.dll",
        &mut out,
        1 << 20,
    );
});
