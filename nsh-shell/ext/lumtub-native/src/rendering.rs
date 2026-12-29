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

/// The fewest times a pass is measured before it counts.
const MIN_FRAMES: u64 = 50;
/// The fewest times when it takes [HOPELESS_SHARE] of a frame's time.
const FEW_FRAMES: u64 = 8;
/// The share of a frame's time that drawing may take.
const BUSY_SHARE: f64 = 0.6;
/// The share that needs no second look.
const HOPELESS_SHARE: f64 = 1.5;
/// The longest `vo-passes` answer read, in bytes.
pub(crate) const MAX_PASSES: usize = 64 * 1024;

/// The average time a fresh frame takes to draw, in milliseconds, by its
/// passes measured at least [least] times, from libmpv's `vo-passes` (pass
/// times in nanoseconds); none when it has no such passes. The pass that
/// lays subtitles over the picture starts its count again with every new
/// line, so the others are read without waiting for it.
pub(crate) fn draw_time(passes: &str, least: u64) -> Option<f64> {
    let passes: Value = serde_json::from_str(passes).ok()?;
    let mut total = None;
    for pass in passes.get("fresh")?.as_array()? {
        if pass.get("count")?.as_u64()? >= least {
            total = Some(total.unwrap_or(0.0) + pass.get("avg")?.as_f64()? / 1_000_000.0);
        }
    }
    total
}

/// The [most] passes of a fresh frame that take longest to draw, the
/// slowest first, by name and milliseconds, from `vo-passes`: what the log
/// says of a picture that falls behind. A frame has a few dozen passes.
pub(crate) fn slowest(passes: &str, most: usize) -> Vec<(String, f64)> {
    let passes: Value = serde_json::from_str(passes).unwrap_or_default();
    let mut timed: Vec<(String, f64)> = passes
        .get("fresh")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|pass| {
            let name = pass.get("desc")?.as_str()?.to_owned();
            Some((name, pass.get("avg")?.as_f64()? / 1_000_000.0))
        })
        .collect();
    timed.sort_by(|a, b| b.1.total_cmp(&a.1));
    timed.truncate(most);
    timed
}

/// Whether frames of a video at [fps] that take [draw] milliseconds leave
/// too little time for anything else.
pub(crate) fn busy(draw: f64, fps: f64) -> bool {
    fps > 0.0 && draw > BUSY_SHARE * 1000.0 / fps
}

/// The milliseconds a frame takes to draw when that is too long for a video
/// at [fps], from `vo-passes`; none when it is quick enough or not known
/// yet. A few frames say it when each takes far longer than it is shown,
/// as without a GPU; a close call waits for [MIN_FRAMES].
pub(crate) fn slow_drawing(passes: &str, fps: f64) -> Option<f64> {
    let far_too_slow = |draw: &f64| fps > 0.0 && *draw > HOPELESS_SHARE * 1000.0 / fps;
    draw_time(passes, MIN_FRAMES)
        .filter(|draw| busy(*draw, fps))
        .or_else(|| draw_time(passes, FEW_FRAMES).filter(far_too_slow))
}

/// The width a picture is drawn at while its window is out of sight.
#[cfg_attr(not(windows), allow(dead_code))]
const UNSEEN_WIDTH: i32 = 320;

/// The size a picture of [size] pixels is drawn at: small in its shape
/// while nobody sees it. It plays on, so it is there at once when the
/// window comes back, for a fraction of the drawing
/// (lib/video_output_size.dart `hidden`).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn drawn_size(size: (i32, i32), unseen: bool) -> (i32, i32) {
    let (width, height) = (size.0.clamp(1, 16_384), size.1.clamp(1, 16_384));
    if !unseen || width <= UNSEEN_WIDTH {
        return (width, height);
    }
    (UNSEEN_WIDTH, (height * UNSEEN_WIDTH / width).max(1))
}

/// Whether the processor decodes a picture so tall that it needs all the
/// time it can get: above 1080p, on a phone or tablet from 1080p.
pub(crate) fn decodes_heavily(decoder: &str, height: i64) -> bool {
    let most = if cfg!(any(target_os = "android", target_os = "ios")) {
        1079
    } else {
        1080
    };
    decoder == "no" && height > most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_the_fresh_passes() {
        let passes = r#"{"fresh":[{"desc":"a","avg":4000000,"count":120},{"desc":"b","avg":2500000,"count":60}],"redraw":[]}"#;
        assert_eq!(draw_time(passes, 0), Some(6.5));
        assert_eq!(draw_time(r#"{"fresh":[],"redraw":[]}"#, 0), None);
        assert_eq!(draw_time("not json", 0), None);
    }

    #[test]
    fn a_new_subtitle_line_does_not_hold_the_measuring_up() {
        let passes = r#"{"fresh":[{"desc":"scaling","avg":30000000,"count":120},{"desc":"subtitles","avg":2500000,"count":3}],"redraw":[]}"#;
        let drawn = draw_time(passes, MIN_FRAMES).expect("the scaling was measured");
        assert_eq!(drawn, 30.0);
        assert!(busy(drawn, 30.0));
        let new = r#"{"fresh":[{"desc":"scaling","avg":30000000,"count":10}]}"#;
        assert_eq!(draw_time(new, MIN_FRAMES), None);
    }

    #[test]
    fn a_picture_far_too_slow_is_known_after_a_few_frames() {
        let passes = |avg: u64, count: u64| {
            format!(r#"{{"fresh":[{{"desc":"scaling","avg":{avg},"count":{count}}}]}}"#)
        };
        assert_eq!(slow_drawing(&passes(180_000_000, 8), 30.0), Some(180.0));
        assert_eq!(slow_drawing(&passes(180_000_000, 7), 30.0), None);
        // Half as long again as a frame lasts, or less, waits for more.
        assert_eq!(slow_drawing(&passes(40_000_000, 49), 30.0), None);
        assert_eq!(slow_drawing(&passes(40_000_000, 50), 30.0), Some(40.0));
        assert_eq!(slow_drawing(&passes(15_000_000, 200), 30.0), None);
        assert_eq!(slow_drawing(&passes(180_000_000, 200), 0.0), None);
    }

    #[test]
    fn an_unseen_picture_is_drawn_small_in_its_shape() {
        assert_eq!(drawn_size((1600, 900), false), (1600, 900));
        assert_eq!(drawn_size((1600, 900), true), (320, 180));
        assert_eq!(drawn_size((300, 200), true), (300, 200));
        assert_eq!(drawn_size((4000, 1), true), (320, 1));
        assert_eq!(drawn_size((0, 99_999), false), (1, 16_384));
    }

    #[test]
    fn names_the_slowest_passes_first() {
        let passes = r#"{"fresh":[{"desc":"a","avg":4000000,"count":120},{"desc":"b","avg":9500000,"count":60},{"desc":"c","avg":100000,"count":60}],"redraw":[]}"#;
        assert_eq!(
            slowest(passes, 2),
            [("b".to_owned(), 9.5), ("a".to_owned(), 4.0)]
        );
        assert!(slowest("not json", 2).is_empty());
    }

    #[test]
    fn busy_only_past_most_of_a_frame() {
        assert!(busy(25.0, 30.0));
        assert!(!busy(15.0, 30.0));
        assert!(!busy(25.0, 0.0));
    }

    #[test]
    fn a_tall_picture_on_the_processor_is_heavy() {
        assert!(decodes_heavily("no", 2160));
        assert!(!decodes_heavily("no", 720));
        assert!(!decodes_heavily("d3d11va", 2160));
    }
}
