//! A crash dump left in the logs folder, read at the next start.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = lumtub_core::last_run::summarize(data);
});
