//! The TV layout's logic (docs/TV.md): whether this is a TV, as the Flutter
//! app asks Android (`MainActivity.kt` `isTv`: the leanback feature, or no
//! touch screen), and where the remote's arrows move the focus, as
//! Flutter's directional focus traversal and Android's `FocusFinder` pick
//! it: the nearest stop past the focused one's edge, those in line with it
//! first.

use nsh_core::prelude::*;

/// Where a stop the remote can focus is, in the window's points.
#[derive(Debug, Clone, Copy, PartialEq, Default, JsObject)]
pub struct TvBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl TvBox {
    fn right(&self) -> f64 {
        self.x + self.width
    }
    fn bottom(&self) -> f64 {
        self.y + self.height
    }
}

/// The TV layout.
#[module]
pub struct Tv;

#[module]
impl Tv {
    /// Whether this device is a TV: Android TV and Google TV, or another
    /// Android box without a touch screen. False elsewhere.
    pub fn detect() -> bool {
        is_tv()
    }

    /// The stop of [boxes] the arrow [direction] (`"up"`, `"down"`,
    /// `"left"`, `"right"`) moves the focus to from [from], by its index;
    /// -1 when none lies that way, and the focus stays.
    pub fn next(from: TvBox, boxes: Vec<TvBox>, direction: String) -> i32 {
        next_index(&from, &boxes, &direction).map_or(-1, |i| i as i32)
    }
}

/// How far [to] is from [from] going [direction]: none when it is not past
/// [from]'s edge that way. Stops in line with [from] (overlapping it across
/// the way) come before all others, then the nearest along the way, with
/// the distance across counted thrice, as `FocusFinder` weighs it.
fn distance(from: &TvBox, to: &TvBox, direction: &str) -> Option<(bool, f64)> {
    // Half a point of overlap is allowed: neighbours share their edges.
    const SLACK: f64 = 0.5;
    let (along, across_from, across_to) = match direction {
        "left" => (
            from.x - to.right(),
            (from.y, from.bottom()),
            (to.y, to.bottom()),
        ),
        "right" => (
            to.x - from.right(),
            (from.y, from.bottom()),
            (to.y, to.bottom()),
        ),
        "up" => (
            from.y - to.bottom(),
            (from.x, from.right()),
            (to.x, to.right()),
        ),
        "down" => (
            to.y - from.bottom(),
            (from.x, from.right()),
            (to.x, to.right()),
        ),
        _ => return None,
    };
    if along < -SLACK {
        return None;
    }
    let in_line = across_to.0 < across_from.1 - SLACK && across_to.1 > across_from.0 + SLACK;
    let centre = |(a, b): (f64, f64)| (a + b) / 2.0;
    let across = (centre(across_to) - centre(across_from)).abs();
    let along = along.max(0.0);
    Some((in_line, along * along + 9.0 * across * across))
}

fn next_index(from: &TvBox, boxes: &[TvBox], direction: &str) -> Option<usize> {
    boxes
        .iter()
        .enumerate()
        .filter(|(_, b)| b.width > 0.0 && b.height > 0.0 && **b != *from)
        .filter_map(|(i, b)| distance(from, b, direction).map(|d| (i, d)))
        .min_by(|(_, (line_a, a)), (_, (line_b, b))| line_b.cmp(line_a).then(a.total_cmp(b)))
        .map(|(i, _)| i)
}

#[cfg(not(target_os = "android"))]
pub(crate) fn is_tv() -> bool {
    false
}

/// `PackageManager.hasSystemFeature`: `android.software.leanback`, or no
/// `android.hardware.touchscreen`.
#[cfg(target_os = "android")]
pub(crate) fn is_tv() -> bool {
    use nsh_android::jni::objects::{JObject, JValue};
    let context = ndk_context::android_context().context();
    if context.is_null() {
        return false;
    }
    let found = nsh_android::with_env(|env| {
        // SAFETY: the application's Context, a global reference NSH keeps
        // for the life of the process; a `JObject` only borrows it.
        let context = unsafe { JObject::from_raw(context.cast()) };
        let packages = env
            .call_method(
                &context,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let mut has = |name: &str| -> nsh_android::jni::errors::Result<bool> {
            let name = env.new_string(name)?;
            env.call_method(
                &packages,
                "hasSystemFeature",
                "(Ljava/lang/String;)Z",
                &[JValue::Object(&name)],
            )?
            .z()
        };
        Ok(has("android.software.leanback")? || !has("android.hardware.touchscreen")?)
    });
    found.unwrap_or_else(|err| {
        crate::app_warn!("could not ask whether this is a TV: {err}");
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, width: f64, height: f64) -> TvBox {
        TvBox {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn the_arrows_move_along_a_row_and_between_rows() {
        // A menu of three rows at the left, two rows of three cards.
        let boxes = vec![
            at(8.0, 100.0, 48.0, 56.0),
            at(8.0, 160.0, 48.0, 56.0),
            at(8.0, 220.0, 48.0, 56.0),
            at(100.0, 100.0, 180.0, 150.0),
            at(300.0, 100.0, 180.0, 150.0),
            at(500.0, 100.0, 180.0, 150.0),
            at(100.0, 300.0, 180.0, 150.0),
            at(300.0, 300.0, 180.0, 150.0),
            at(500.0, 300.0, 180.0, 150.0),
        ];
        let go = |from: usize, way: &str| Tv::next(boxes[from], boxes.clone(), way.into());
        assert_eq!(go(3, "right"), 4);
        assert_eq!(go(4, "down"), 7);
        assert_eq!(go(7, "up"), 4);
        assert_eq!(go(5, "right"), -1);
        // Left of the first card: the menu row nearest its middle.
        assert_eq!(go(3, "left"), 1);
        assert_eq!(go(6, "left"), 2);
        // Right of the menu: the card in line, not the nearest corner.
        assert_eq!(go(1, "right"), 3);
        assert_eq!(go(0, "up"), -1);
        assert_eq!(go(0, "down"), 1);
    }

    #[test]
    fn a_stop_in_line_wins_over_a_nearer_one_aside() {
        let from = at(0.0, 0.0, 100.0, 56.0);
        let boxes = vec![at(120.0, 70.0, 50.0, 56.0), at(400.0, 10.0, 50.0, 56.0)];
        assert_eq!(Tv::next(from, boxes, "right".into()), 1);
    }

    #[test]
    fn nothing_moves_without_stops_or_with_an_unknown_key() {
        let from = at(0.0, 0.0, 10.0, 10.0);
        assert_eq!(Tv::next(from, vec![], "down".into()), -1);
        assert_eq!(
            Tv::next(from, vec![at(0.0, 20.0, 10.0, 10.0)], "in".into()),
            -1
        );
        // A stop not laid out yet is no target.
        assert_eq!(
            Tv::next(from, vec![at(0.0, 20.0, 0.0, 0.0)], "down".into()),
            -1
        );
    }
}
