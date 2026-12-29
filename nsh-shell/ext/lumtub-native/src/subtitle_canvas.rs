//! The geometry of the subtitles libmpv hands Apple's systems as a picture
//! of their own (`player_ios.rs`, `player_macos.rs`): the canvas they are
//! drawn on, and where that picture goes in a video frame for picture in
//! picture, which shows the frames alone.

/// The most times a canvas is as tall as the screen's short side: a
/// phone's height over its width.
const TALLEST: f64 = 2.2;

/// The canvas to ask the video output for when the view is [view] wide for
/// its height: that shape, so lines can use the bars beside a picture and
/// under it, and 0, the picture's own, before the view has a size and while
/// the frames themselves carry the subtitles ([in_frames]). Then its height
/// in pixels, which makes its shorter side the screen's, [short] pixels.
pub(crate) fn canvas(view: f64, in_frames: bool, short: i64) -> (f64, i64) {
    if in_frames || !view.is_finite() || view <= 0.0 {
        return (0.0, short);
    }
    let taller = (1.0 / view).clamp(1.0, TALLEST);
    (view, (short as f64 * taller).round() as i64)
}

/// The affine transform `[a, b, c, d, tx, ty]` (Core Graphics' order) from
/// the subtitles' picture to a video frame [frame] pixels large, both with
/// the origin at the bottom left. [place] is the picture's
/// `[x, y, width, height]` on a canvas [canvas] large, from the top left,
/// whose middle holds the video as shown. None for empty sizes.
#[cfg(any(target_os = "ios", test))]
pub(crate) fn overlay_transform(
    place: [f64; 4],
    canvas: (f64, f64),
    frame: (f64, f64),
) -> Option<[f64; 6]> {
    let [x, y, _, height] = place;
    let (w, h) = frame;
    if !(canvas.0 > 0.0 && canvas.1 > 0.0 && w > 0.0 && h > 0.0) {
        return None;
    }
    let fit = (canvas.0 / w).min(canvas.1 / h);
    let k = 1.0 / fit;
    let left = (x - (canvas.0 - w * fit) / 2.0) * k;
    let bottom = h - (y - (canvas.1 - h * fit) / 2.0 + height) * k;
    Some([k, 0.0, 0.0, k, left, bottom])
}

/// The size of the frame that shows a picture drawn [size] large turned
/// [rotate] degrees: its sides change places for a quarter turn.
#[cfg(any(target_os = "ios", test))]
pub(crate) fn turned_size(size: (f64, f64), rotate: i64) -> (f64, f64) {
    if rotate.rem_euclid(180) == 90 {
        (size.1, size.0)
    } else {
        size
    }
}

/// The affine transform (as [overlay_transform]'s) from a video buffer
/// [buffer] pixels large to the frame that shows it: drawn [size] large,
/// turned [rotate] degrees clockwise in quarters, then with [mirror]
/// mirrored, and magnified [zoom] times about its middle.
#[cfg(any(target_os = "ios", test))]
pub(crate) fn picture_transform(
    buffer: (f64, f64),
    size: (f64, f64),
    rotate: i64,
    mirror: bool,
    zoom: f64,
) -> [f64; 6] {
    let (sin, cos) = match rotate.rem_euclid(360) {
        90 => (1.0, 0.0),
        180 => (0.0, -1.0),
        270 => (-1.0, 0.0),
        _ => (0.0, 1.0),
    };
    let across = if mirror { -zoom } else { zoom };
    let (sx, sy) = (size.0 / buffer.0, size.1 / buffer.1);
    let (a, c) = (cos * across * sx, sin * across * sy);
    let (b, d) = (-sin * zoom * sx, cos * zoom * sy);
    // The buffer's middle lands in the frame's.
    let (x, y) = (buffer.0 / 2.0, buffer.1 / 2.0);
    let (width, height) = turned_size(size, rotate);
    let (tx, ty) = (width / 2.0 - a * x - c * y, height / 2.0 - b * x - d * y);
    [a, b, c, d, tx, ty]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: [f64; 6], p: f64, q: f64) -> (f64, f64) {
        (t[0] * p + t[2] * q + t[4], t[1] * p + t[3] * q + t[5])
    }

    #[test]
    fn the_canvas_has_the_view_s_shape_and_the_screen_s_sharpness() {
        assert_eq!(canvas(2.2, false, 1000), (2.2, 1000));
        assert_eq!(canvas(0.5, false, 1000), (0.5, 2000));
        assert_eq!(canvas(0.1, false, 1000), (0.1, 2200));
        assert_eq!(canvas(2.2, true, 1000), (0.0, 1000));
        assert_eq!(canvas(f64::NAN, false, 1000), (0.0, 1000));
    }

    #[test]
    fn subtitles_land_at_the_bottom_of_the_video() {
        // A canvas twice as wide as the buffer's 100 x 50, a 20 x 10 line
        // whose bottom is 5 above the canvas's.
        let place = [90.0, 85.0, 20.0, 10.0];
        let t = overlay_transform(place, (200.0, 100.0), (100.0, 50.0)).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (45.0, 2.5));
        assert_eq!(at(t, 20.0, 10.0), (55.0, 7.5));
        assert!(overlay_transform(place, (0.0, 1.0), (100.0, 50.0)).is_none());
    }

    #[test]
    fn a_turned_picture_fills_its_frame() {
        let (buffer, size) = ((200.0, 100.0), (100.0, 50.0));
        assert_eq!(turned_size(size, 90), (50.0, 100.0));
        assert_eq!(turned_size(size, 180), size);
        let plain = picture_transform(buffer, size, 0, false, 1.0);
        assert_eq!(at(plain, 200.0, 100.0), (100.0, 50.0));
        // A quarter clockwise: the top left corner goes to the top right.
        let turned = picture_transform(buffer, size, 90, false, 1.0);
        assert_eq!(at(turned, 0.0, 100.0), (50.0, 100.0));
        assert_eq!(at(turned, 200.0, 100.0), (50.0, 0.0));
        let back = picture_transform(buffer, size, 270, false, 1.0);
        assert_eq!(at(back, 0.0, 100.0), (0.0, 0.0));
        let over = picture_transform(buffer, size, 180, false, 1.0);
        assert_eq!(at(over, 0.0, 0.0), (100.0, 50.0));
    }

    #[test]
    fn a_picture_is_mirrored_and_zoomed_about_its_middle() {
        let (buffer, size) = ((200.0, 100.0), (100.0, 50.0));
        let mirrored = picture_transform(buffer, size, 0, true, 1.0);
        assert_eq!(at(mirrored, 0.0, 0.0), (100.0, 0.0));
        // Turned first, then mirrored, as the layer in the app.
        let both = picture_transform(buffer, size, 90, true, 1.0);
        assert_eq!(at(both, 0.0, 100.0), (0.0, 100.0));
        let zoomed = picture_transform(buffer, size, 0, false, 2.0);
        assert_eq!(at(zoomed, 100.0, 50.0), (50.0, 25.0));
        assert_eq!(at(zoomed, 0.0, 0.0), (-50.0, -25.0));
    }
}
