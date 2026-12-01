//! A server's certificate, read for its signed certificate timestamps.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some((list, precert)) = lumtub_core::ct::split(data) {
        let _ = lumtub_core::ct::scts(&list);
        let _ = precert.len();
    }
    let _ = lumtub_core::ct::lifetime(data);
    let _ = lumtub_core::ct::scts(data);
});
