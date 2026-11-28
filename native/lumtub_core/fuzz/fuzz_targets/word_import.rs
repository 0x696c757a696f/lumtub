//! A word list or Anki fields brought in as known words, and an exam list
//! with levels: whatever the file holds, each word is short and printable.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::word_import;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for language in ["de", "fr", "ja", "en"] {
        for word in word_import::words_of_list(text, language) {
            assert!(word.chars().count() <= word_import::MAX_CHARS);
            assert!(!word.contains('\0'));
        }
        for (word, level) in word_import::levels_of_list(text, language) {
            assert!(!word.is_empty() && (1..=9).contains(&level));
        }
    }
    let _ = word_import::words_of_fields(&[text.to_string()], "it");
});
