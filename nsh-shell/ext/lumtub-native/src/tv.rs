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

/// The side menu's group.
const MENU: &str = "nav";

/// A stop of the remote as the arrows see it.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct TvStop {
    pub at: TvBox,
    /// The row or menu (`nav`) it is in; empty for none.
    pub group: String,
    /// The page shown, in the menu.
    pub home: bool,
    /// The stop left last in its group.
    pub left: bool,
    /// What the page shows (a video), not a control above it.
    pub content: bool,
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

    /// The stop the arrow [direction] (`"up"`, `"down"`, `"left"`,
    /// `"right"`) moves the focus to from [stops]' one at [from], by its
    /// index; -1 when none lies that way, and the focus stays. A menu
    /// [menu] wide when closed counts no wider from inside it, as it opens
    /// over the page, and up and down keep inside it ([from] itself at its
    /// ends) and never lead into it; coming into a row or the menu from outside lands on the stop
    /// left last in it, or on the menu's page shown.
    pub fn step(from: f64, stops: Vec<TvStop>, direction: String, menu: f64) -> i32 {
        step(from as usize, &stops, &direction, menu).map_or(-1, |i| i as i32)
    }

    /// The stop the focus starts on in [stops], by its index: the page's
    /// first video, else its top left control, or the menu's page shown
    /// when the page has none (`Device.tvStart`); -1 for none.
    pub fn first(stops: Vec<TvStop>) -> i32 {
        first(&stops).map_or(-1, |i| i as i32)
    }
}

fn step(from: usize, stops: &[TvStop], direction: &str, menu: f64) -> Option<usize> {
    let here = stops.get(from)?;
    let mut boxes: Vec<TvBox> = stops.iter().map(|s| s.at).collect();
    let mut start = here.at;
    if here.group == MENU {
        start.width = start.width.min(menu - start.x);
    }
    // Up and down in the menu step through its own rows and stop at its
    // ends: the open menu lies over the page, whose cards are not its
    // neighbours. On the page they never lead to the menu, which is beside
    // it.
    if matches!(direction, "up" | "down") {
        let in_menu = here.group == MENU;
        for (at, stop) in boxes.iter_mut().zip(stops) {
            if (stop.group == MENU) != in_menu {
                *at = TvBox::default();
            }
        }
        if in_menu {
            return Some(next_index(&here.at, &boxes, direction).unwrap_or(from));
        }
    }
    let next = next_index(&start, &boxes, direction)?;
    let group = &stops[next].group;
    if group.is_empty() || *group == here.group {
        return Some(next);
    }
    let back = stops
        .iter()
        .position(|s| s.group == *group && if s.group == MENU { s.home } else { s.left });
    Some(back.unwrap_or(next))
}

fn first(stops: &[TvStop]) -> Option<usize> {
    // What the page shows comes first: its top left video, then the top
    // left of its controls, then the menu's page shown.
    let top_left = |content: bool| {
        let mut best: Option<(usize, TvBox)> = None;
        for (i, stop) in stops.iter().enumerate() {
            let b = stop.at;
            if stop.group == MENU || b.width == 0.0 || stop.content != content {
                continue;
            }
            if best.is_none_or(|(_, a)| b.y < a.y - 1.0 || (b.y <= a.y + 1.0 && b.x < a.x)) {
                best = Some((i, b));
            }
        }
        best.map(|(i, _)| i)
    };
    top_left(true)
        .or_else(|| top_left(false))
        .or_else(|| stops.iter().position(|s| s.home))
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

    fn next(from: TvBox, boxes: &[TvBox], direction: &str) -> i32 {
        next_index(&from, boxes, direction).map_or(-1, |i| i as i32)
    }

    fn stop(at: TvBox, group: &str, home: bool, left: bool) -> TvStop {
        TvStop {
            at,
            group: group.into(),
            home,
            left,
            content: group == "row" || group == "grid",
        }
    }

    #[test]
    fn down_from_the_last_row_stays_on_the_page() {
        let stops = [
            stop(at(48.0, 0.0, 56.0, 56.0), MENU, true, false),
            stop(at(48.0, 400.0, 56.0, 56.0), MENU, false, false),
            stop(at(150.0, 100.0, 200.0, 120.0), "grid", false, false),
        ];
        assert_eq!(Tv::step(2.0, stops.to_vec(), "down".into(), 120.0), -1);
        assert_eq!(Tv::step(2.0, stops.to_vec(), "left".into(), 120.0), 0);
    }

    #[test]
    fn a_group_is_entered_where_it_was_left() {
        let stops = [
            stop(at(0.0, 0.0, 48.0, 56.0), MENU, false, false),
            stop(at(0.0, 60.0, 48.0, 56.0), MENU, true, false),
            stop(at(100.0, 0.0, 100.0, 56.0), "row", false, false),
            stop(at(300.0, 0.0, 100.0, 56.0), "row", false, true),
        ];
        assert_eq!(Tv::step(0.0, stops.to_vec(), "right".into(), 64.0), 3);
        assert_eq!(Tv::step(2.0, stops.to_vec(), "left".into(), 64.0), 1);
        assert_eq!(Tv::step(9.0, stops.to_vec(), "left".into(), 64.0), -1);
        assert_eq!(Tv::first(stops.to_vec()), 2);
        assert_eq!(Tv::first(stops[..2].to_vec()), 1);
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
        let go = |from: usize, way: &str| next(boxes[from], &boxes, way);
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
        assert_eq!(next(from, &boxes, "right"), 1);
    }

    #[test]
    fn the_menu_keeps_up_and_down_to_its_own_rows() {
        // An open menu over the page: a card lies under its rows' right
        // part, nearer than the next row.
        let stops = [
            stop(at(56.0, 100.0, 224.0, 56.0), "nav", false, false),
            stop(at(56.0, 164.0, 224.0, 56.0), "nav", true, false),
            stop(at(140.0, 130.0, 180.0, 100.0), "row", false, false),
            stop(at(140.0, 240.0, 180.0, 100.0), "row", false, false),
        ];
        assert_eq!(step(0, &stops, "down", 120.0), Some(1));
        assert_eq!(step(1, &stops, "up", 120.0), Some(0));
        // Its ends keep the focus.
        assert_eq!(step(1, &stops, "down", 120.0), Some(1));
        assert_eq!(step(0, &stops, "up", 120.0), Some(0));
        // Right still leaves it for the page.
        assert_eq!(step(1, &stops, "right", 120.0), Some(2));
    }

    #[test]
    fn a_page_starts_on_its_first_video_not_on_the_buttons_above() {
        let stops = [
            stop(at(56.0, 100.0, 56.0, 56.0), "nav", true, false),
            stop(at(700.0, 40.0, 120.0, 56.0), "", false, false),
            stop(at(340.0, 130.0, 180.0, 100.0), "grid", false, false),
            stop(at(140.0, 130.0, 180.0, 100.0), "grid", false, false),
        ];
        assert_eq!(first(&stops), Some(3));
        // Without videos, the controls; without those, the menu.
        assert_eq!(first(&stops[..2]), Some(1));
        assert_eq!(first(&stops[..1]), Some(0));
    }

    #[test]
    fn nothing_moves_without_stops_or_with_an_unknown_key() {
        let from = at(0.0, 0.0, 10.0, 10.0);
        assert_eq!(next(from, &[], "down"), -1);
        assert_eq!(next(from, &[at(0.0, 20.0, 10.0, 10.0)], "in"), -1);
        // A stop not laid out yet is no target.
        assert_eq!(next(from, &[at(0.0, 20.0, 0.0, 0.0)], "down"), -1);
    }
}
