//! The geometry of the subtitles libmpv hands iOS as a picture of their own
//! (`player_ios.rs`): the shape of the canvas they are drawn on, and where
//! that picture goes in a video frame for picture in picture, which shows
//! the frames alone.

/// The canvas aspect (width over height) to ask the video output for, when
/// the view is [view] and the picture [picture] wide for its height: the
/// view's when it is wider, so lines can use the bars beside a portrait
/// picture, else 0 (the picture's own). A canvas taller than the picture
/// would size subtitles by its height: several times too large while the
/// view is tall for a moment, as on the way back from picture in picture.
/// While picture in picture shows, the canvas is the picture's.
pub(crate) fn canvas_aspect(view: f64, picture: f64, pip: bool) -> f64 {
    if !pip && view.is_finite() && picture > 0.0 && view > picture {
        view
    } else {
        0.0
    }
}

/// The affine transform `[a, b, c, d, tx, ty]` (Core Graphics' order) from
/// the subtitles' picture to a video frame [frame] pixels large, both with
/// the origin at the bottom left. [place] is the picture's
/// `[x, y, width, height]` on a canvas [canvas] large, from the top left,
/// whose middle holds the video as shown. None for empty sizes.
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
    fn the_canvas_is_never_taller_than_the_picture() {
        let wide = 16.0 / 9.0;
        assert_eq!(canvas_aspect(2.2, wide, false), 2.2);
        assert_eq!(canvas_aspect(0.46, wide, false), 0.0);
        assert_eq!(canvas_aspect(2.2, wide, true), 0.0);
        assert_eq!(canvas_aspect(f64::NAN, wide, false), 0.0);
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
