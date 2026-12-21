//! How the shell is laid out, as it is kept (the Flutter app's
//! `AppearanceSettings`, lib/appearance_settings.dart): the defaults and what
//! a stored value becomes.

use nsh_core::prelude::*;
use serde_json::Value;

use crate::settings_rules::{Rule, object, read_all};

use Rule::{Choice, Clamp, Flag};

const RULES: &[(&str, Rule)] = &[
    ("railIconsOnly", Flag(false)),
    ("watchHidesRail", Flag(false)),
    ("cardWidth", Clamp(250.0, 180.0, 420.0)),
    (
        "startPage",
        Choice(
            "home",
            &["home", "explore", "subscriptions", "history", "playlists"],
        ),
    ),
    ("systemTitleBar", Flag(false)),
    ("hideTitleBar", Flag(false)),
    ("hideMenuBar", Flag(false)),
    ("showStatusBar", Flag(true)),
    ("lowResource", Flag(false)),
    ("motion", Choice("system", &["system", "reduced", "full"])),
    (
        "thumbnailQuality",
        Choice(
            "hqdefault",
            &["mqdefault", "hqdefault", "sddefault", "maxresdefault"],
        ),
    ),
    ("skinBackground", Flag(true)),
    ("glassOpacity", Clamp(1.0, 0.3, 1.0)),
    ("layout", Choice("grid", &["grid", "list", "text"])),
    ("pureBlack", Flag(false)),
    ("darkWatchPage", Flag(false)),
    ("compact", Flag(false)),
    ("textScale", Clamp(1.0, 0.8, 2.0)),
    (
        "transition",
        Choice("fade", &["fade", "zoom", "slide", "cupertino", "none"]),
    ),
    ("navigation", Choice("auto", &["auto", "rail", "bottom"])),
];

/// The layout kept across runs.
#[module]
pub struct Looks;

#[module]
impl Looks {
    /// The layout [kept] stores, each value missing or wrong at its default,
    /// as JSON.
    pub fn read(kept: String) -> String {
        Value::Object(read_all(RULES, &object(&kept))).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_cut_to_their_range_or_left_at_default() {
        let kept = r#"{"cardWidth": 999, "textScale": 0.1, "layout": "wall", "compact": true}"#;
        let looks = object(&Looks::read(kept.into()));
        assert_eq!(looks["cardWidth"], 420.0);
        assert_eq!(looks["textScale"], 0.8);
        assert_eq!(looks["layout"], "grid");
        assert_eq!(looks["compact"], true);
        assert_eq!(looks["showStatusBar"], true);
    }
}
