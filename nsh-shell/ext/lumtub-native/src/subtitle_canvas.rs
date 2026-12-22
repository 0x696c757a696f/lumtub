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
/// the subtitles' picture to a video buffer [buffer] pixels large, both
/// with the origin at the bottom left. [place] is the picture's
/// `[x, y, width, height]` on a canvas [canvas] large, from the top left,
/// whose middle holds the video as shown: turned [rotate] degrees clockwise
/// and, with [mirror], mirrored before that. None for empty sizes.
pub(crate) fn overlay_transform(
    place: [f64; 4],
    canvas: (f64, f64),
    buffer: (f64, f64),
    rotate: i64,
    mirror: bool,
) -> Option<[f64; 6]> {
    let [x, y, _, height] = place;
    let (w, h) = buffer;
    if !(canvas.0 > 0.0 && canvas.1 > 0.0 && w > 0.0 && h > 0.0) {
        return None;
    }
    let rotate = rotate.rem_euclid(360);
    let (tw, th) = if rotate % 180 == 90 { (h, w) } else { (w, h) };
    let fit = (canvas.0 / tw).min(canvas.1 / th);
    let k = 1.0 / fit;
    // Where the picture's corner is in the turned video, from its bottom.
    let u = (x - (canvas.0 - tw * fit) / 2.0) * k;
    let v = th - (y - (canvas.1 - th * fit) / 2.0 + height) * k;
    // A point (p, q) of the picture is at (u + kp, v + kq) as shown; turned
    // back into the buffer's own directions.
    let mut t = match rotate {
        90 => [0.0, k, -k, 0.0, w - v, u],
        180 => [-k, 0.0, 0.0, -k, w - u, h - v],
        270 => [0.0, -k, k, 0.0, v, h - u],
        _ => [k, 0.0, 0.0, k, u, v],
    };
    if mirror {
        t = [-t[0], t[1], -t[2], t[3], w - t[4], t[5]];
    }
    Some(t)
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
        let t = overlay_transform(place, (200.0, 100.0), (100.0, 50.0), 0, false).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (45.0, 2.5));
        assert_eq!(at(t, 20.0, 10.0), (55.0, 7.5));
        let t = overlay_transform(place, (200.0, 100.0), (100.0, 50.0), 0, true).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (55.0, 2.5));
        assert!(overlay_transform(place, (0.0, 1.0), (100.0, 50.0), 0, false).is_none());
    }

    #[test]
    fn subtitles_turn_against_a_turned_video() {
        // Shown turned a quarter clockwise, the bottom of the picture as
        // seen is the buffer's right side.
        let place = [20.0, 90.0, 10.0, 10.0];
        let t = overlay_transform(place, (50.0, 100.0), (100.0, 50.0), 90, false).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (100.0, 20.0));
        assert_eq!(at(t, 10.0, 10.0), (90.0, 30.0));
        let t = overlay_transform(place, (50.0, 100.0), (100.0, 50.0), 270, false).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (0.0, 30.0));
        let place = [0.0, 40.0, 10.0, 10.0];
        let t = overlay_transform(place, (100.0, 50.0), (100.0, 50.0), 180, false).expect("sizes");
        assert_eq!(at(t, 0.0, 0.0), (100.0, 50.0));
    }
}
