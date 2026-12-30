//! The warm light, which the designer has none of: a skin is shown in its
//! own colours.

use crate::skin_theme::Color;

pub(crate) fn warmth() -> f64 {
    0.0
}

pub(crate) fn warm_color(color: Color, _warmth: f64) -> Color {
    color
}

/// What white becomes: white.
pub(crate) fn tint(_warmth: f64) -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }
}
