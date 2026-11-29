//! A Wander collection, its saved state, a postcard link or a moment
//! typed for one:
//! nothing read may crash, and whatever is accepted writes out and reads
//! back the same.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::{postcard, wander, wander_store};

fuzz_target!(|data: &[u8]| {
    let _ = wander_store::reads_as_saved(data);
    if let Ok(collection) = wander::parse(data) {
        let text = wander::write(&collection).expect("an accepted collection writes");
        assert_eq!(
            wander::parse(text.as_bytes()).expect("and reads back"),
            collection
        );
    }
    if let Ok(link) = std::str::from_utf8(data)
        && let Ok(card) = postcard::read(link)
    {
        let again = postcard::make(card.clone()).expect("an accepted postcard makes a link");
        assert_eq!(postcard::read(&again).expect("that reads back"), card);
    }
    if let Ok(typed) = std::str::from_utf8(data)
        && let Some(seconds) = postcard::read_moment(typed)
    {
        assert_eq!(
            postcard::read_moment(&postcard::write_moment(seconds)),
            Some(seconds)
        );
    }
});
