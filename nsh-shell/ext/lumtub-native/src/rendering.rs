//! Lighter scaling when drawing a frame takes most of its time, as the
//! Flutter app's 智能自动 does (lib/app/picture_health.dart
//! `_lightenIfBusy`, lib/player_option_applicator.dart `drawBusy`): on a
//! weak or busy GPU, or with no GPU at all (Windows' WARP, Mesa's
//! llvmpipe), the high quality filters cost dropped frames and CPU time,
//! and at window size the difference is hard to see.

use serde_json::Value;

/// What the lighter scaling sets (`PlayerOptionApplicator.fastRendering`).
/// Dithering stays: it costs little and without it dark gradients band.
pub(crate) const FAST: [(&str, &str); 9] = [
    ("scale", "bilinear"),
    ("dscale", "bilinear"),
    ("cscale", "bilinear"),
    ("correct-downscaling", "no"),
    ("linear-downscaling", "no"),
    ("sigmoid-upscaling", "no"),
    ("deband", "no"),
    ("interpolation", "no"),
    ("glsl-shaders", ""),
];

/// The fewest frames measured before deciding.
const MIN_FRAMES: u64 = 50;
/// The share of a frame's time that drawing may take.
const BUSY_SHARE: f64 = 0.6;
/// The longest `vo-passes` answer read, in bytes.
pub(crate) const MAX_PASSES: usize = 64 * 1024;

/// The average time a fresh frame takes to draw, in milliseconds, and the
/// fewest times any of its passes was measured, from libmpv's `vo-passes`
/// (pass times in nanoseconds); none when it has no fresh passes.
pub(crate) fn draw_time(passes: &str) -> Option<(f64, u64)> {
    let passes: Value = serde_json::from_str(passes).ok()?;
    let fresh = passes.get("fresh")?.as_array()?;
    if fresh.is_empty() {
        return None;
    }
    let mut total = 0.0;
    let mut count = u64::MAX;
    for pass in fresh {
        total += pass.get("avg")?.as_f64()?;
        count = count.min(pass.get("count")?.as_u64()?);
    }
    Some((total / 1_000_000.0, count))
}

/// Whether frames of a video at [fps] that take [draw] milliseconds,
/// measured [count] times, leave too little time for anything else.
pub(crate) fn busy(draw: f64, count: u64, fps: f64) -> bool {
    fps > 0.0 && count >= MIN_FRAMES && draw > BUSY_SHARE * 1000.0 / fps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_the_fresh_passes() {
        let passes = r#"{"fresh":[{"desc":"a","avg":4000000,"count":120},{"desc":"b","avg":2500000,"count":60}],"redraw":[]}"#;
        assert_eq!(draw_time(passes), Some((6.5, 60)));
        assert_eq!(draw_time(r#"{"fresh":[],"redraw":[]}"#), None);
        assert_eq!(draw_time("not json"), None);
    }

    #[test]
    fn busy_only_past_most_of_a_frame() {
        assert!(busy(25.0, 100, 30.0));
        assert!(!busy(15.0, 100, 30.0));
        assert!(!busy(25.0, 10, 30.0));
        assert!(!busy(25.0, 100, 0.0));
    }
}
