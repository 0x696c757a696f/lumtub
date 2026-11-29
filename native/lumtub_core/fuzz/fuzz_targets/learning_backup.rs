//! A backup file brought in: whatever the zip holds, reading it either
//! fails or gives entries within their size limits.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::learning_backup::ZipIn;
use std::io::Cursor;

fuzz_target!(|data: &[u8]| {
    let Ok(mut zip) = ZipIn::new(Cursor::new(data)) else {
        return;
    };
    let names = zip.names().map(str::to_string).collect::<Vec<_>>();
    for name in names {
        if let Ok(Some(bytes)) = zip.read(&name, 1 << 16) {
            assert!(bytes.len() <= 1 << 16);
        }
    }
});
