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

pub mod airplay;
pub mod anki;
pub mod ass;
pub mod backup;
pub mod browser_sign_in;
pub mod caption_lines;
pub mod caption_sync;
pub mod cast;
pub mod cast_lan;
pub mod cast_mkv;
pub mod cast_webm;
pub mod channel_lengths;
pub mod church_words;
pub mod comment_action;
pub mod comments;
pub mod counts;
pub mod ct;
pub mod cut;
pub mod danmaku;
pub mod dns;
pub mod downloads;
mod edge_drm;
pub mod edge_tts;
pub mod embed;
pub mod failure;
pub mod feed;
pub mod feed_mix;
pub mod filter;
pub mod format_policy;
pub mod hashes;
pub mod http;
pub mod hw_decode;
pub mod innertube;
pub mod insights;
pub mod join;
#[cfg(any(feature = "quickjs", feature = "quickjs-jit"))]
pub mod js;
pub mod jsonc;
pub mod key_lines;
pub mod language_names;
pub mod last_run;
pub mod learner;
pub mod learning_backup;
pub mod learning_sync;
pub mod level;
pub mod level_cat;
pub mod lexicon;
pub mod listing;
pub mod lists;
pub mod lists_update;
pub mod live_chat;
pub mod loopback;
pub mod mapped;
pub mod mic;
pub mod netwatch;
pub mod notifications;
pub mod pac;
pub mod packs;
pub mod phrases;
pub mod pins;
pub mod playlist_sync;
pub mod postcard;
pub mod posts;
pub mod pot;
pub mod process_cpu;
pub mod process_tree;
#[cfg(unix)]
pub mod python;
pub mod quick;
pub mod record;
pub mod redact;
pub mod redirect;
pub mod relay;
pub mod relay_hls;
pub mod relay_live;
pub mod relay_video;
pub mod resolve_order;
pub mod resolved;
pub mod review;
pub mod roots;
pub mod scrobble;
pub mod senses;
pub mod sentence_explanation;
pub mod seven_zip;
pub mod shadow_score;
pub mod shared_sync;
pub mod signing;
pub mod skin_tsx;
pub mod socks;
pub mod speech;
pub mod speech_cloud;
pub mod store;
pub mod store_texts;
pub mod stream_config;
pub mod stream_pick;
pub mod study_flow;
pub mod subscription_import;
pub mod subtitle_fonts;
pub mod subtitle_language;
pub mod subtitle_offer;
pub mod subtitle_rows;
pub mod subtitles;
pub mod suggestions;
pub mod sync_crypto;
pub mod sync_folder;
pub mod sync_remote;
pub mod system_proxy;
pub mod taste;
pub mod tls;
pub mod trust_policy;
pub mod tv_account;
pub mod tv_browse;
pub mod tv_history;
pub mod update;
pub mod vault;
pub mod video_facts;
pub mod vtt;
pub mod wander;
pub mod wander_fetch;
pub mod wander_found;
pub mod wander_store;
pub mod web_account;
pub mod word_chance;
pub mod word_import;
pub mod words;
pub mod ytdlp_signature;

/// The version of this library's exports, bumped when one changes.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_core_version() -> u32 {
    93
}
