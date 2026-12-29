//! The mini player's card over a page on a computer or tablet: its shape,
//! its corner and where a drag leaves it, as the core works them out
//! (`lumtub_player::mini_place`, lib/ui/mini_player.dart).

use lumtub_player::mini_place::{self, Corner};
use nsh_core::prelude::*;

/// Where the card is on its page, in points from the page's top left.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct MiniBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn boxed(at: (f64, f64), size: (f64, f64)) -> MiniBox {
    MiniBox {
        x: at.0,
        y: at.1,
        width: size.0,
        height: size.1,
    }
}

/// The mini player's card.
#[module]
pub struct MiniPlayer;

#[module]
impl MiniPlayer {
    /// The card of a video [aspect] (width over height, 0 when unknown) in
    /// [corner] (`topLeft`, `topRight`, `bottomLeft`, else the bottom
    /// right) of a page [area_width] by [area_height].
    pub fn place(corner: String, aspect: f64, area_width: f64, area_height: f64) -> MiniBox {
        let area = (area_width, area_height);
        let size = mini_place::size(aspect, area);
        boxed(
            mini_place::position(Corner::named(&corner), area, size),
            size,
        )
    }

    /// The card while a drag holds its top left at ([x], [y]): kept on the
    /// page.
    pub fn dragged(x: f64, y: f64, aspect: f64, area_width: f64, area_height: f64) -> MiniBox {
        let area = (area_width, area_height);
        let size = mini_place::size(aspect, area);
        boxed(mini_place::dragged((x, y), area, size), size)
    }

    /// The corner a card let go at ([x], [y]) goes to.
    pub fn corner(x: f64, y: f64, aspect: f64, area_width: f64, area_height: f64) -> String {
        let area = (area_width, area_height);
        let size = mini_place::size(aspect, area);
        mini_place::nearest((x, y), area, size).name().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_across_the_page_ends_in_the_corner_it_reached() {
        let home = MiniPlayer::place("bottomRight".into(), 16.0 / 9.0, 1200.0, 800.0);
        assert_eq!(boxed((868.0, 608.0), (320.0, 180.0)), home);
        let held = MiniPlayer::dragged(home.x - 2000.0, home.y - 500.0, 0.0, 1200.0, 800.0);
        assert_eq!((held.x, held.y), (0.0, 108.0));
        let corner = MiniPlayer::corner(held.x, held.y, 0.0, 1200.0, 800.0);
        assert_eq!(corner, "topLeft");
        let there = MiniPlayer::place(corner, 0.0, 1200.0, 800.0);
        assert_eq!((there.x, there.y), (12.0, 12.0));
    }
}
