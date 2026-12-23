//! The statistics card over the picture, drawn smaller where the picture is
//! too small for it (lib/ui/player_stats.dart `FittedBox.scaleDown`).

/// The smallest the card is drawn.
const SMALLEST: f64 = 0.1;
/// A change this small is left, so that rounding in the layout does not keep
/// it changing.
const SLACK: f64 = 0.02;

/// The scale that fits the card into the room, when the card measures
/// `card` (width, height) drawn at scale `drawn`. Keeps `drawn` while either
/// size is not known yet.
pub fn scale(room: (f64, f64), card: (f64, f64), drawn: f64) -> f64 {
    if card.0 <= 0.0 || card.1 <= 0.0 || room.0 <= 0.0 {
        return drawn;
    }
    let next = (room.0 * drawn / card.0)
        .min(room.1 * drawn / card.1)
        .min(1.0);
    if (next - drawn).abs() > SLACK {
        next.max(SMALLEST)
    } else {
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_shrinks_into_a_small_picture_and_grows_back() {
        assert_eq!(scale((160.0, 400.0), (320.0, 200.0), 1.0), 0.5);
        assert_eq!(scale((640.0, 100.0), (320.0, 200.0), 1.0), 0.5);
        // Room again: the card drawn at half size returns to full size.
        assert_eq!(scale((640.0, 400.0), (160.0, 100.0), 0.5), 1.0);
    }

    #[test]
    fn small_changes_and_unknown_sizes_keep_the_scale() {
        assert_eq!(scale((161.0, 400.0), (160.0, 100.0), 0.5), 0.5);
        assert_eq!(scale((0.0, 0.0), (320.0, 200.0), 1.0), 1.0);
        assert_eq!(scale((640.0, 400.0), (0.0, 0.0), 0.7), 0.7);
        assert_eq!(scale((1.0, 1.0), (320.0, 200.0), 1.0), SMALLEST);
    }
}
