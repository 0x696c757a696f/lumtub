//! A certificate subject from a server's chain, and a pin list.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = lumtub_core::pins::country(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let pins = lumtub_core::pins::Pins::from_text(text);
        let _ = pins.covers(text, 0);
    }
});
