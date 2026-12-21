//! The settings document of a backup file (nsh-shell's backup_merge.rs):
//! whatever it holds, it is refused or merged without a crash.
#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "../../../../nsh-shell/ext/lumtub-native/src/backup_merge.rs"]
#[allow(dead_code)]
mod backup_merge;

fuzz_target!(|data: &[u8]| {
    let Some(document) = backup_merge::parse(data) else {
        return;
    };
    let kept = ["preferences".to_string()];
    let merged = backup_merge::merge(document.clone(), &Default::default(), &kept, "Playlist");
    // Merged again onto its own result, it adds nothing.
    let here = merged
        .writes
        .into_iter()
        .map(|(key, value)| (key, value.into()))
        .collect();
    let again = backup_merge::merge(document, &here, &kept, "Playlist");
    assert_eq!((again.channels, again.videos, again.playlists), (0, 0, 0));
});
