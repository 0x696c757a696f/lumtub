//! The warm light, theme mode and accent as they are kept (the Flutter app's
//! `AppearanceSettings`): defaults, what a stored value becomes, and whether
//! the pages are dark now.

use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::settings_rules::Rule;
use crate::warm::in_hours;

use Rule::{Among, Choice, Clamp, Flag};

/// The hours of a day.
const HOURS: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
];
/// How many accent colours Settings offers (`accentChoices`).
const ACCENTS: i64 = 19;
/// The accent chosen at first, 0xRRGGBB.
const SEED: i64 = 0xe5_3935;
/// Material's palette styles (`schemeVariantNames`).
const STYLES: &[&str] = &[
    "tonalSpot",
    "fidelity",
    "content",
    "vibrant",
    "expressive",
    "neutral",
    "monochrome",
    "rainbow",
    "fruitSalad",
];

fn value(kept: &str) -> Value {
    serde_json::from_str(kept).unwrap_or(Value::Null)
}

/// Kept settings of the look.
#[module]
pub struct Appearance;

#[module]
impl Appearance {
    /// The warm light [kept] stores, each value missing or wrong at its
    /// default, as JSON.
    pub fn warm(kept: String) -> String {
        let kept = value(&kept);
        let of = |key: &str, rule: Rule| rule.read(&kept[key]);
        json!({
            "eyeCare": of("eyeCare", Choice("off", &["off", "always", "sun", "hours"])),
            "warmth": of("warmth", Clamp(0.4, 0.1, 1.0)),
            "eyeCareStart": of("eyeCareStart", Among(20.0, HOURS)),
            "eyeCareEnd": of("eyeCareEnd", Among(7.0, HOURS)),
        })
        .to_string()
    }

    /// The theme mode [kept] stores, each value missing or wrong at its
    /// default, as JSON.
    pub fn dark(kept: String) -> String {
        let kept = value(&kept);
        let of = |key: &str, rule: Rule| rule.read(&kept[key]);
        let modes = &["system", "light", "dark", "sun", "hours"];
        json!({
            "mode": of("mode", Choice("system", modes)),
            "darkStart": of("darkStart", Among(19.0, HOURS)),
            "darkEnd": of("darkEnd", Among(7.0, HOURS)),
        })
        .to_string()
    }

    /// The accent [kept] stores, each value missing or wrong at its default,
    /// as JSON; `index` -1 is the colour `custom`.
    pub fn accent(kept: String) -> String {
        let kept = value(&kept);
        let of = |key: &str, rule: Rule| rule.read(&kept[key]);
        let index = kept["index"].as_i64();
        let index = index.filter(|i| (-1..ACCENTS).contains(i)).unwrap_or(0);
        let custom = kept["custom"].as_i64().unwrap_or(SEED) & 0xff_ffff;
        json!({
            "on": of("on", Flag(false)),
            "index": index,
            "custom": custom,
            "variant": of("variant", Choice("tonalSpot", STYLES)),
            "system": of("system", Flag(false)),
        })
        .to_string()
    }

    /// `light`, `dark` or `system` for theme mode [mode] at local [hour]:
    /// with `sun` by whether it is [night], with `hours` from [start] until
    /// [end]; a page that is [forced] dark always is (`themeModeAt`). A
    /// [skin] of one side is in that one whatever the mode: the system's
    /// bars, keyboard and glass follow it.
    pub fn color_scheme(
        mode: String,
        forced: bool,
        start: f64,
        end: f64,
        hour: f64,
        night: bool,
        skin: String,
    ) -> String {
        if let Some(side) = crate::skins::only_side(&skin).filter(|_| !forced) {
            return side.to_owned();
        }
        let dark = match mode.as_str() {
            _ if forced => true,
            "sun" => night,
            "hours" => in_hours(hour, start, end),
            _ => return mode,
        };
        if dark { "dark" } else { "light" }.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stored_value_is_checked_by_itself() {
        let warm = value(&Appearance::warm(
            r#"{"eyeCare":"hours","warmth":3,"eyeCareStart":25,"eyeCareEnd":6}"#.into(),
        ));
        assert_eq!(warm["eyeCare"], "hours");
        assert_eq!(warm["warmth"], 1.0);
        assert_eq!(warm["eyeCareStart"], 20.0);
        assert_eq!(warm["eyeCareEnd"], 6.0);
        let accent = value(&Appearance::accent(r#"{"on":true,"index":40}"#.into()));
        assert_eq!(accent["on"], true);
        assert_eq!(accent["index"], 0);
        assert_eq!(accent["custom"], 0xe5_3935);
        assert_eq!(value(&Appearance::dark("x".into()))["mode"], "system");
    }

    #[test]
    fn schedules_say_when_it_is_dark() {
        let at = |mode: &str, hour, night| {
            Appearance::color_scheme(mode.into(), false, 19.0, 7.0, hour, night, "mint".into())
        };
        assert_eq!(at("hours", 23.0, false), "dark");
        assert_eq!(at("hours", 12.0, true), "light");
        assert_eq!(at("sun", 12.0, true), "dark");
        assert_eq!(at("system", 0.0, true), "system");
        assert_eq!(
            Appearance::color_scheme("light".into(), true, 0.0, 0.0, 0.0, false, "aero".into()),
            "dark"
        );
    }

    #[test]
    fn a_skin_of_one_side_has_that_one() {
        let of = |mode: &str, skin: &str| {
            Appearance::color_scheme(mode.into(), false, 0.0, 0.0, 0.0, false, skin.into())
        };
        assert_eq!(of("light", "aurora"), "dark");
        assert_eq!(of("system", "aurora"), "dark");
        assert_eq!(of("dark", "messenger"), "light");
        for skin in ["mint", "", "no such skin"] {
            assert_eq!(of("system", skin), "system", "{skin}");
        }
    }
}
