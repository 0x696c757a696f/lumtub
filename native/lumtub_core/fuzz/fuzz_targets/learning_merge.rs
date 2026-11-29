//! Learning data from another device, merged with this one's: whatever
//! the two documents hold, every merge returns, and merging its result
//! again changes nothing.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::learning_sync::{SYNC_KINDS, merge};
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let (a, b) = text.split_once('\n').unwrap_or((text, "null"));
    let (Ok(a), Ok(b)) = (
        serde_json::from_str::<Value>(a),
        serde_json::from_str::<Value>(b),
    ) else {
        return;
    };
    for kind in SYNC_KINDS {
        let Some(once) = merge(kind, &a, &b) else {
            continue;
        };
        let Some(twice) = merge(kind, &once.doc, &b) else {
            continue;
        };
        assert_eq!(once.doc, twice.doc, "{kind}");
    }
});
