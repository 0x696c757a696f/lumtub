//! Where the mini player's card sits over a page (lib/ui/mini_player.dart
//! `miniSize`, `miniPosition`, `nearestMiniCorner`): in one of the four
//! corners, in the video's shape, and where a drag leaves it.

/// The card's width where the page has the room (`MiniPlayer.width`).
pub const WIDTH: f64 = 320.0;
/// The room between the card and the page's edges (`MiniPlayer.margin`).
pub const MARGIN: f64 = 12.0;

/// A corner of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// The corner [name] says, the bottom right for any other word.
    pub fn named(name: &str) -> Corner {
        match name {
            "topLeft" => Corner::TopLeft,
            "topRight" => Corner::TopRight,
            "bottomLeft" => Corner::BottomLeft,
            _ => Corner::BottomRight,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Corner::TopLeft => "topLeft",
            Corner::TopRight => "topRight",
            Corner::BottomLeft => "bottomLeft",
            Corner::BottomRight => "bottomRight",
        }
    }
}

/// The shape of the card for a video [aspect] (width over height): 16:9
/// when unknown, and never extreme (`pipAspectOf`).
fn shape(aspect: f64) -> f64 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.4, 3.0)
    } else {
        16.0 / 9.0
    }
}

/// The card's width and height: [WIDTH] wide in the video's shape, made
/// smaller to fit a page [area] (width, height) with its margins.
pub fn size(aspect: f64, area: (f64, f64)) -> (f64, f64) {
    let ratio = shape(aspect);
    let mut width = WIDTH.min((area.0 - 2.0 * MARGIN).max(0.0));
    let room = (area.1 - 2.0 * MARGIN).max(0.0);
    if width / ratio > room {
        width = room * ratio;
    }
    (width, width / ratio)
}

/// The top left of a card of [size] in [corner] of [area].
pub fn position(corner: Corner, area: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    let left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
    let top = matches!(corner, Corner::TopLeft | Corner::TopRight);
    (
        if left {
            MARGIN
        } else {
            area.0 - size.0 - MARGIN
        },
        if top {
            MARGIN
        } else {
            area.1 - size.1 - MARGIN
        },
    )
}

/// Where a card of [size] dragged to [at] may be: inside [area].
pub fn dragged(at: (f64, f64), area: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    (
        at.0.clamp(0.0, (area.0 - size.0).max(0.0)),
        at.1.clamp(0.0, (area.1 - size.1).max(0.0)),
    )
}

/// The corner a card of [size] whose top left is [at] is nearest to, by its
/// middle.
pub fn nearest(at: (f64, f64), area: (f64, f64), size: (f64, f64)) -> Corner {
    let left = at.0 + size.0 / 2.0 < area.0 / 2.0;
    let top = at.1 + size.1 / 2.0 < area.1 / 2.0;
    match (top, left) {
        (true, true) => Corner::TopLeft,
        (true, false) => Corner::TopRight,
        (false, true) => Corner::BottomLeft,
        (false, false) => Corner::BottomRight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (f64, f64) = (1200.0, 800.0);

    #[test]
    fn the_card_takes_the_videos_shape_and_fits_the_page() {
        assert_eq!(size(16.0 / 9.0, AREA), (320.0, 180.0));
        assert_eq!(size(f64::NAN, AREA), (320.0, 180.0));
        assert_eq!(size(0.0, AREA), (320.0, 180.0));
        // A tall video is as tall as the page's room lets it be.
        let tall = size(9.0 / 16.0, (1200.0, 400.0));
        assert_eq!(tall.1, 376.0);
        assert!((tall.0 - 211.5).abs() < 0.01);
        // A narrow page narrows the card; no page, no card.
        assert_eq!(size(2.0, (224.0, 800.0)), (200.0, 100.0));
        assert_eq!(size(2.0, (10.0, 10.0)), (0.0, 0.0));
        // A ratio past the ends is cut to them.
        assert_eq!(size(10.0, AREA).1, 320.0 / 3.0);
    }

    #[test]
    fn the_card_sits_a_margin_from_its_corner() {
        let card = (320.0, 180.0);
        assert_eq!(position(Corner::TopLeft, AREA, card), (12.0, 12.0));
        assert_eq!(position(Corner::TopRight, AREA, card), (868.0, 12.0));
        assert_eq!(position(Corner::BottomLeft, AREA, card), (12.0, 608.0));
        assert_eq!(position(Corner::BottomRight, AREA, card), (868.0, 608.0));
    }

    #[test]
    fn a_drag_stays_on_the_page_and_ends_in_the_nearest_corner() {
        let card = (320.0, 180.0);
        assert_eq!(dragged((-50.0, 900.0), AREA, card), (0.0, 620.0));
        assert_eq!(dragged((400.0, 300.0), AREA, card), (400.0, 300.0));
        assert_eq!(nearest((0.0, 0.0), AREA, card), Corner::TopLeft);
        assert_eq!(nearest((500.0, 100.0), AREA, card), Corner::TopRight);
        assert_eq!(nearest((100.0, 400.0), AREA, card), Corner::BottomLeft);
        assert_eq!(nearest((868.0, 608.0), AREA, card), Corner::BottomRight);
        // The middle of the card decides, not its corner.
        assert_eq!(nearest((439.0, 0.0), AREA, card), Corner::TopLeft);
        assert_eq!(nearest((440.0, 0.0), AREA, card), Corner::TopRight);
    }

    #[test]
    fn corners_are_named_as_they_are_kept() {
        for corner in [
            Corner::TopLeft,
            Corner::TopRight,
            Corner::BottomLeft,
            Corner::BottomRight,
        ] {
            assert_eq!(Corner::named(corner.name()), corner);
        }
        assert_eq!(Corner::named("middle"), Corner::BottomRight);
    }
}
