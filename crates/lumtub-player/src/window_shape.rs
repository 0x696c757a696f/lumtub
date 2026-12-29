//! A computer's window in the shape of the video that fills it, so no bars
//! are left round the picture (lib/ui/fill_window.dart `VideoShapedWindow`
//! and the runners' `FitToVideo`).

/// A rectangle on the screen: left, top, width, height.
pub type Rect = [f64; 4];

/// The ratio a window keeps for a video of [aspect] (width over height), or
/// `None` while the shape is not known.
#[must_use]
pub fn ratio(aspect: f64) -> Option<f64> {
    (aspect.is_finite() && aspect > 0.0).then(|| aspect.clamp(0.25, 4.0))
}

/// Where [window] goes when its content, [content] in size, takes the shape
/// [ratio]: as wide as it is, or smaller where it would be taller than the
/// screen's free [area], and moved no further than it takes to be on it.
#[must_use]
pub fn fitted(window: Rect, content: (f64, f64), ratio: f64, area: Rect) -> Rect {
    let [left, top, width, height] = window;
    let frame = (width - content.0, height - content.1);
    let room = area[3] - frame.1;
    let mut size = (content.0, (content.0 / ratio).round());
    if size.1 > room && room > 0.0 {
        size = ((room * ratio).round(), room);
    }
    let (width, height) = (size.0 + frame.0, size.1 + frame.1);
    let onto = |at: f64, start: f64, free: f64| at.min(start + free).max(start);
    [
        onto(left, area[0], area[2] - width),
        onto(top, area[1], area[3] - height),
        width,
        height,
    ]
}

#[cfg(test)]
mod tests {
    use super::{fitted, ratio};

    const SCREEN: [f64; 4] = [0.0, 25.0, 1920.0, 1015.0];

    #[test]
    fn the_height_follows_the_width() {
        let window = [100.0, 100.0, 1280.0, 800.0];
        let shaped = fitted(window, (1280.0, 800.0), 16.0 / 9.0, SCREEN);
        assert_eq!(shaped, [100.0, 100.0, 1280.0, 720.0]);
        // The system's title bar and border are not part of the picture.
        let shaped = fitted(window, (1270.0, 770.0), 2.0, SCREEN);
        assert_eq!(shaped, [100.0, 100.0, 1280.0, 665.0]);
    }

    #[test]
    fn a_tall_video_shrinks_onto_the_screen() {
        let window = [100.0, 100.0, 1280.0, 800.0];
        let shaped = fitted(window, (1280.0, 800.0), 9.0 / 16.0, SCREEN);
        assert_eq!(shaped, [100.0, 25.0, 571.0, 1015.0]);
    }

    #[test]
    fn a_window_reaching_past_the_screen_moves_back_onto_it() {
        let window = [1000.0, 600.0, 1280.0, 400.0];
        let shaped = fitted(window, (1280.0, 400.0), 16.0 / 9.0, SCREEN);
        assert_eq!(shaped, [640.0, 320.0, 1280.0, 720.0]);
    }

    #[test]
    fn a_shape_not_known_is_none_and_an_extreme_one_is_bounded() {
        assert_eq!(ratio(f64::NAN), None);
        assert_eq!(ratio(0.0), None);
        assert_eq!(ratio(16.0), Some(4.0));
        assert_eq!(ratio(0.1), Some(0.25));
    }
}
