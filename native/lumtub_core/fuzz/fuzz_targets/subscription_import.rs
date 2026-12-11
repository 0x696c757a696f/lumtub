//! Subscription export files a person imports from another app (NewPipe,
//! FreeTube, YouTube JSON, CSV, OPML): any bytes, read as the import reads
//! them.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::subscription_import;

fuzz_target!(|data: &[u8]| {
    let read = subscription_import::parse(data);
    // Each channel once.
    let mut ids: Vec<&str> = read.channels.iter().map(|(id, _)| id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), read.channels.len());
});
