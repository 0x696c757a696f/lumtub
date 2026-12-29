//! Native helpers Lumtub calls through `dart:ffi` (see lib/native/core.dart).
//!
//! Every export is a plain C function. Lumtub needs the library for its
//! recommendations; the process tree is used when the platform has one.
//!
//! The code follows Google's Rust style guide; see docs/RUST-STYLE.md.

#![warn(
    clippy::undocumented_unsafe_blocks,
    clippy::unwrap_used,
    clippy::needless_for_each,
    clippy::redundant_clone
)]

pub use lumtub_cast::{airplay, cast, cast_lan, cast_mkv, embed};
pub use lumtub_database::{store, store_texts};
pub use lumtub_discover::{
    feed_mix, list_lookups, postcard, search_words, taste, wander, wander_fetch, wander_found,
    wander_store,
};
pub use lumtub_downloads::{cut, downloads, join, record};
#[cfg(any(feature = "quickjs", feature = "quickjs-jit"))]
pub use lumtub_extractor::js;
#[cfg(unix)]
pub use lumtub_extractor::python;
pub use lumtub_extractor::{
    browser_sign_in, channel_lengths, comment_action, comments, counts, failure, feed, filter,
    innertube, listing, lists, lists_update, live_chat, notifications, playlist_sync, posts, pot,
    quick, stream_config, subscription_import, subtitle_language, suggestions, tv_account,
    tv_browse, tv_history, video_facts, web_account, ytdlp_signature,
};
pub use lumtub_learning::{
    anki, edge_tts, key_lines, learner, level, level_cat, lexicon, mapped, mic, packs, phrases,
    review, senses, shadow_score, speech, speech_cloud, study_flow, word_chance, word_import,
    words,
};
pub use lumtub_net::{
    ct, dns, hashes, http, loopback, netwatch, pins, redirect, roots, signing, socks, tls,
    trust_policy, update,
};
pub use lumtub_platform::{
    last_run, pac, process_cpu, process_tree, redact, seven_zip, system_proxy, vault,
};
pub use lumtub_player::{
    backup, cast_webm, danmaku, format_policy, hw_decode, relay, relay_hls, relay_live,
    relay_video, resolve_order, resolved, scrobble, stream_pick,
};
pub use lumtub_settings::{
    backup_merge, jsonc, learning_backup, learning_sync, shared_sync, skin_tsx, sync_crypto,
    sync_folder, sync_remote,
};
pub use lumtub_subtitle::{
    ass, caption_lines, caption_sync, church_words, insights, language_names, sentence_explanation,
    subtitle_fonts, subtitle_offer, subtitle_rows, subtitles, vtt,
};

/// The version of this library's exports, bumped when one changes.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_core_version() -> u32 {
    95
}
