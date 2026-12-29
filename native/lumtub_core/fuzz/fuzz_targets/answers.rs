//! Answers from servers the core reads: Piped and Invidious stream lists,
//! search suggestions, the storyboard and heatmap of yt-dlp's answer, the
//! attestation API's answers for PO tokens, the stream settings file and
//! speech recognition services' timed text.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::{pot, relay_video, resolved, speech_cloud, stream_config, suggestions};

fuzz_target!(|data: &[u8]| {
    let _ = suggestions::suggestions(data);
    let _ = pot::read_create(data);
    let _ = pot::read_integrity(data);
    let _ = pot::read_visitor(data);
    if let Ok(config) = stream_config::parse(data) {
        assert!(!config.quick.user_agent().is_empty());
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(data) else {
        return;
    };
    for kind in [
        "soniox",
        "deepgram",
        "assemblyai",
        "elevenlabs",
        "mistral",
        "gemini",
    ] {
        let _ = speech_cloud::speech_segments(kind, &value);
    }
    if let Some(json) = value.as_object() {
        let _ = relay_video::piped(json);
        let _ = relay_video::invidious(json);
    }
    if let Some(board) = resolved::storyboard(&value) {
        assert!(board.width > 0 && board.interval > 0 && !board.sheets.is_empty());
        assert!(board.sheets.len() <= 100 && board.rows * board.columns <= 100);
        assert!(
            board
                .sheets
                .iter()
                .all(|(url, _)| url.starts_with("https://"))
        );
    }
    if let Some(heat) = resolved::heatmap(&value) {
        assert!(heat.iter().all(|v| (0.0..=1.0).contains(v)));
    }
});
