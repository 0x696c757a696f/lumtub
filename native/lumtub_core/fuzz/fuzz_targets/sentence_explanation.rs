//! A model's reply to AI 讲这句: always an object, its parts bounded.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::sentence_explanation;

fuzz_target!(|data: &[u8]| {
    let Ok(reply) = std::str::from_utf8(data) else {
        return;
    };
    let found = sentence_explanation::explanation(reply);
    assert!(found.is_object());
    for list in ["grammar", "mistakes", "alternatives", "words"] {
        assert!(found[list].as_array().is_none_or(|items| items.len() <= 8));
    }
});
