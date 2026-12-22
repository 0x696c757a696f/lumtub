//! The colour scheme of Settings › Skins › Custom color and of the Legacy
//! look (lib/appearance_settings.dart, lib/ui/theme.dart): nsh-m3 works out
//! the whole Material 3 scheme from a seed colour and a palette style on the
//! TypeScript side (`M3.theme`, `src/app/m3.ts`) and hands it here as its
//! `m3-*` roles for the light and the dark appearance. It replaces the
//! skin's page, text, accent, card, selected, muted and border colours, so
//! everything drawn in them follows, and its roles go into the theme as they
//! are, for nsh-m3's own controls.

use std::sync::{PoisonError, RwLock};

use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::skin_theme::Color;

/// The scheme chosen: `{"light": {"m3-primary": "#..", ..}, "dark": ..}`.
static CHOSEN: RwLock<Option<Value>> = RwLock::new(None);

/// Role [name] of the scheme chosen for the light or [dark] appearance.
fn role(chosen: &Value, dark: bool, name: &str) -> Option<String> {
    chosen
        .get(if dark { "dark" } else { "light" })?
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

/// The zinc greys of the Flutter app's `Neutral`.
const WHITE: &str = "#ffffff";
const N50: &str = "#fafafa";
const N100: &str = "#f4f4f5";
const N200: &str = "#e4e4e7";
const N300: &str = "#d4d4d8";
const N400: &str = "#a1a1aa";
const N500: &str = "#71717a";
const N600: &str = "#52525b";
const N800: &str = "#27272a";
const N850: &str = "#1f1f23";
const N900: &str = "#18181b";
const N925: &str = "#111113";
const N950: &str = "#09090b";

/// The Legacy look's [scheme] made as the Flutter app's (`_neutralScheme`):
/// neutral greys under the accent (0xRRGGBB) as chosen.
fn neutral(scheme: &mut Value, accent: u32, pure_black: bool) {
    let Some(accent) = Color::parse(&format!("#{:06x}", accent & 0xff_ffff)) else {
        return;
    };
    // `ThemeData.estimateBrightnessForColor`.
    let on_accent = if (accent.luminance() + 0.05).powi(2) <= 0.15 {
        WHITE
    } else {
        N950
    };
    for dark in [false, true] {
        let pick = |light: &'static str, night: &'static str| if dark { night } else { light };
        let base = if !dark {
            WHITE
        } else if pure_black {
            "#000000"
        } else {
            N950
        };
        let Some(under) = Color::parse(base) else {
            continue;
        };
        let wash_under = Color::parse(pick(WHITE, N950)).unwrap_or(under);
        let wash = accent
            .over(if dark { 0.18 } else { 0.10 }, wash_under)
            .hex();
        let accent = accent.hex();
        let low = if pure_black { "#0b0b0c" } else { N925 };
        let roles = [
            ("primary", accent.as_str()),
            ("on-primary", on_accent),
            ("primary-container", wash.as_str()),
            ("on-primary-container", pick(N950, N50)),
            ("secondary", pick(N800, N200)),
            ("on-secondary", pick(WHITE, N900)),
            ("secondary-container", pick(N100, N800)),
            ("on-secondary-container", pick(N900, N50)),
            ("tertiary-container", pick(N100, N800)),
            ("on-tertiary-container", pick(N900, N50)),
            ("background", base),
            ("on-background", pick(N950, N50)),
            ("surface", base),
            ("on-surface", pick(N950, N50)),
            ("on-surface-variant", pick(N600, N300)),
            ("surface-dim", pick(N100, base)),
            ("surface-bright", pick(WHITE, N800)),
            ("surface-container-lowest", base),
            ("surface-container-low", pick(N50, low)),
            ("surface-container", pick(N100, N900)),
            ("surface-container-high", pick(N100, N850)),
            ("surface-container-highest", pick(N200, N800)),
            ("surface-variant", pick(N200, N800)),
            ("surface-tint", base),
            ("outline", pick(N500, N400)),
            ("outline-variant", pick(N200, N800)),
            ("inverse-surface", pick(N900, N50)),
            ("inverse-on-surface", pick(N50, N900)),
        ];
        let Some(side) = scheme
            .get_mut(if dark { "dark" } else { "light" })
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        for (name, color) in roles {
            side.insert(format!("m3-{name}"), json!(color));
        }
    }
}

/// [side] (a skin's light or dark side) with the scheme chosen, if one is.
pub(crate) fn apply(side: &mut Value, dark: bool) {
    let chosen = CHOSEN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(chosen) = chosen {
        schemed(side, &chosen, dark);
    }
}

/// [side] with the colours of the scheme [chosen] in place of its own.
fn schemed(side: &mut Value, chosen: &Value, dark: bool) {
    let of = |name: &str| role(chosen, dark, name);
    let Some(colors) = side.get_mut("colors").and_then(Value::as_object_mut) else {
        return;
    };
    for (key, name) in [
        ("page", "m3-surface"),
        ("text", "m3-on-surface"),
        ("accent", "m3-primary"),
        ("onAccent", "m3-on-primary"),
        ("card", "m3-surface-container-low"),
        ("selected", "m3-secondary-container"),
        ("onSelected", "m3-on-secondary-container"),
        ("muted", "m3-on-surface-variant"),
        ("border", "m3-outline-variant"),
    ] {
        if let Some(color) = of(name) {
            colors.insert(key.into(), json!(color));
        }
    }
    // The Legacy look's cards are the page's colour, a step up in the dark
    // (`cardTheme`).
    let card = if dark {
        "m3-surface-container"
    } else {
        "m3-surface"
    };
    if side.get("legacy") == Some(&Value::Bool(true))
        && let Some(card) = of(card)
    {
        side["colors"]["card"] = json!(card);
    }
    // The Legacy look's bars are plain, in the scheme's own container.
    if side.get("legacy") == Some(&Value::Bool(true))
        && let Some(bar) = of("m3-surface-container")
        && let Some(surface) = side.pointer_mut("/window/titleBar/surface")
    {
        surface["fill"] = json!([bar]);
    }
}

/// The scheme's `m3-*` roles of one appearance, for the theme: nsh-m3's
/// controls read them there.
pub(crate) fn roles(dark: bool) -> Option<Map<String, Value>> {
    let chosen = CHOSEN.read().unwrap_or_else(PoisonError::into_inner);
    chosen
        .as_ref()?
        .get(if dark { "dark" } else { "light" })?
        .as_object()
        .cloned()
}

/// The accent the Windows settings choose (`readWindowsAccent`), 0xRRGGBB.
#[cfg(windows)]
fn windows_accent() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let key: Vec<u16> = "Software\\Microsoft\\Windows\\DWM\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "AccentColor\0".encode_utf16().collect();
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: NUL-terminated names, and a 4-byte buffer of the size given,
    // for a DWORD value.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    // Stored as 0xAABBGGRR.
    (status == 0).then_some(((value & 0xff) << 16) | (value & 0xff00) | ((value >> 16) & 0xff))
}

#[cfg(not(windows))]
fn windows_accent() -> Option<u32> {
    None
}

/// The colour of the accent.
#[module]
pub struct Accent;

#[module]
impl Accent {
    /// Uses the Material 3 scheme [scheme] (JSON text: `light` and `dark`,
    /// each the `m3-*` roles nsh-m3's `M3.theme` makes, as `#rrggbb`) in
    /// place of the skin's own colours, from the next theme on; "" goes back
    /// to the skin's. With [legacy_accent] (0xRRGGBB, else negative) it is
    /// the Legacy look's neutral scheme under that accent, on black pages in
    /// the dark with [pure_black]. False when the text is not a scheme.
    pub fn choose(scheme: String, legacy_accent: f64, pure_black: bool) -> bool {
        let chosen = if scheme.is_empty() {
            None
        } else {
            match serde_json::from_str::<Value>(&scheme) {
                Ok(v)
                    if v.get("light").is_some_and(Value::is_object)
                        && v.get("dark").is_some_and(Value::is_object) =>
                {
                    Some(v)
                }
                _ => return false,
            }
        };
        let chosen = chosen.map(|mut scheme| {
            if legacy_accent >= 0.0 {
                neutral(&mut scheme, legacy_accent as u32, pure_black);
            }
            scheme
        });
        *CHOSEN.write().unwrap_or_else(PoisonError::into_inner) = chosen;
        crate::skins::forget_side();
        true
    }

    /// The accent colour Windows is set to (0xRRGGBB); -1 where it cannot
    /// be read.
    pub fn system() -> f64 {
        windows_accent().map_or(-1.0, f64::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme() -> Value {
        json!({
            "light": {"m3-surface": "#fef7ff", "m3-on-surface": "#1d1b20", "m3-primary": "#6750a4",
                      "m3-surface-container": "#f3edf7"},
            "dark": {"m3-primary": "#cfbcff"},
        })
    }

    #[test]
    fn the_scheme_replaces_the_skins_colours_on_both_sides() {
        let mut side = json!({"colors": {"page": "#fff", "accent": "#123456", "onAccent": "#000"}});
        schemed(&mut side, &scheme(), false);
        assert_eq!(side["colors"]["page"], "#fef7ff");
        assert_eq!(side["colors"]["accent"], "#6750a4");
        // A role the scheme lacks leaves the skin's colour.
        assert_eq!(side["colors"]["onAccent"], "#000");
        schemed(&mut side, &scheme(), true);
        assert_eq!(side["colors"]["accent"], "#cfbcff");
    }

    #[test]
    fn the_legacy_bars_take_the_containers_colour() {
        let mut side = json!({"legacy": true, "colors": {},
            "window": {"titleBar": {"surface": {"fill": ["#000000"]}}}});
        schemed(&mut side, &scheme(), false);
        assert_eq!(side["window"]["titleBar"]["surface"]["fill"][0], "#f3edf7");
    }

    #[test]
    fn the_legacy_look_is_neutral_under_the_accent_as_chosen() {
        let mut chosen = scheme();
        neutral(&mut chosen, 0xe53935, false);
        assert_eq!(chosen["light"]["m3-surface"], "#ffffff");
        assert_eq!(chosen["light"]["m3-primary"], "#e53935");
        assert_eq!(chosen["light"]["m3-on-primary"], "#ffffff");
        assert_eq!(chosen["light"]["m3-secondary-container"], "#f4f4f5");
        assert_eq!(chosen["dark"]["m3-surface"], "#09090b");
        neutral(&mut chosen, 0xffeb3b, true);
        assert_eq!(chosen["dark"]["m3-surface"], "#000000");
        assert_eq!(chosen["light"]["m3-on-primary"], "#09090b");
    }

    #[test]
    fn a_text_that_is_no_scheme_is_refused() {
        assert!(!Accent::choose("{}".to_owned(), -1.0, false));
        assert!(!Accent::choose("nonsense".to_owned(), -1.0, false));
    }
}
