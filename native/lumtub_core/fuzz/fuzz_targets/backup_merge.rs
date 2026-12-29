//! The settings document of a backup file (`backup_merge`):
//! whatever it holds, it is refused or merged without a crash.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::backup_merge;

fuzz_target!(|data: &[u8]| {
    let Some(document) = backup_merge::parse(data) else {
        return;
    };
    let kept = ["preferences".to_string()];
    let none = |_, _| Default::default();
    let merged = backup_merge::merge(
        document.clone(),
        &Default::default(),
        &kept,
        "Playlist",
        &none,
    );
    // Merged again onto its own result, it adds nothing.
    let here = merged
        .writes
        .into_iter()
        .map(|(key, value)| (key, value.into()))
        .collect();
    let again = backup_merge::merge(document, &here, &kept, "Playlist", &none);
    assert_eq!((again.channels, again.videos, again.playlists), (0, 0, 0));
});
