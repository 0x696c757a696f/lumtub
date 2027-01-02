//! Player logic without a UI: format choice, hardware decoding facts, the
//! local relay a player reads from and danmaku layout.

pub mod backup;
pub mod cast_webm;
pub mod danmaku;
pub mod direct_output;
pub mod dynamic_range;
pub mod engine;
pub mod format_policy;
pub mod hw_decode;
pub mod mini_place;
pub mod pip_return;
pub mod playback_relay;
pub mod playback_test;
pub mod recovery;
pub mod relay;
pub mod relay_hls;
pub mod relay_live;
pub mod relay_video;
pub mod resolve_order;
pub mod resolved;
pub mod scrobble;
pub mod sound_held;
pub mod stats_fit;
pub mod stream_pick;
pub mod window_shape;
