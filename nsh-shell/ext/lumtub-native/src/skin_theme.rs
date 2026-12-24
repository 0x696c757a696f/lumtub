//! Lumtub skins (skins/<id>/skin.jsonc) as NSH themes: the colours and
//! radii of each side of a skin turned into the theme tokens the shell's
//! `ui` layer draws with (`nsh.json` `"theme"`), derived the way
//! lib/ui/palettes.dart derives the Flutter app's colour scheme, so a skin
//! looks the same in both, with its fonts (`fonts.rs`). Pictures, patterns
//! and glass are not carried over yet.
//!
//! `cargo test` checks that the committed theme of the default skin
//! (`themes/mint.json`) is what this makes, and that every skin in the
//! repository converts with readable text.

use lumtub_settings::skin_tsx;
use serde_json::{Map, Value, json};

use crate::fonts;

/// An sRGB colour with alpha, each 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Color {
    pub(crate) r: f64,
    pub(crate) g: f64,
    pub(crate) b: f64,
    pub(crate) a: f64,
}

impl Color {
    const BLACK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    /// `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` or `transparent`.
    pub(crate) fn parse(text: &str) -> Option<Color> {
        if text == "transparent" {
            return Some(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            });
        }
        let hex = text.strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digits: Vec<u8> = match hex.len() {
            3 | 4 => hex.chars().flat_map(|c| [c, c]).map(|c| c as u8).collect(),
            6 | 8 => hex.bytes().collect(),
            _ => return None,
        };
        let byte = |i: usize| -> Option<f64> {
            let pair = std::str::from_utf8(digits.get(i..i + 2)?).ok()?;
            Some(f64::from(u8::from_str_radix(pair, 16).ok()?) / 255.0)
        };
        Some(Color {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: if digits.len() == 8 { byte(6)? } else { 1.0 },
        })
    }

    /// `#rrggbb`, or `#rrggbbaa` when not opaque.
    pub(crate) fn hex(self) -> String {
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        if byte(self.a) == 255 {
            format!(
                "#{:02x}{:02x}{:02x}",
                byte(self.r),
                byte(self.g),
                byte(self.b)
            )
        } else {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                byte(self.r),
                byte(self.g),
                byte(self.b),
                byte(self.a)
            )
        }
    }

    /// The colour [t] of the way from self to [other], as Color.lerp.
    pub(crate) fn lerp(self, other: Color, t: f64) -> Color {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Color {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }

    /// Self drawn at [strength] over the opaque [under].
    pub(crate) fn over(self, strength: f64, under: Color) -> Color {
        Color {
            a: 1.0,
            ..under.lerp(Color { a: 1.0, ..self }, strength * self.a)
        }
    }

    /// WCAG relative luminance.
    pub(crate) fn luminance(self) -> f64 {
        let channel = |c: f64| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

/// WCAG contrast ratio of two opaque colours.
pub(crate) fn contrast(a: Color, b: Color) -> f64 {
    let (x, y) = (a.luminance() + 0.05, b.luminance() + 0.05);
    x.max(y) / x.min(y)
}

fn color(side: &Value, key: &str) -> Option<Color> {
    side.get("colors")?
        .get(key)?
        .as_str()
        .and_then(Color::parse)
}

fn length(points: f64) -> String {
    format!("{}px", (points * 100.0).round() / 100.0)
}

/// Contrast text needs against what it is drawn on (WCAG 1.4.3).
const TEXT_CONTRAST: f64 = 4.5;
/// Contrast a mark or a focus ring needs against what is around it
/// (WCAG 1.4.11).
const BORDER_CONTRAST: f64 = 3.0;

/// `start`, moved towards `toward` in small steps until it stands out
/// `min` times from every colour in `against`, or `toward` itself when no
/// step does.
fn readable(start: Color, toward: Color, min: f64, against: &[Color]) -> Color {
    // Judged as written out, since the theme keeps colours to 8 bits.
    let enough = |c: Color| {
        let written = Color::parse(&c.hex()).unwrap_or(c);
        against.iter().all(|&b| contrast(written, b) >= min)
    };
    (0..=20)
        .map(|step| start.lerp(toward, f64::from(step) / 20.0))
        .find(|&c| enough(c))
        .unwrap_or(toward)
}

/// Black or white, whichever stands out more from `ground`.
fn extreme(ground: Color) -> Color {
    if contrast(Color::WHITE, ground) >= contrast(Color::BLACK, ground) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

/// `color` at `alpha`.
fn faded(color: Color, alpha: f64) -> Color {
    Color { a: alpha, ..color }
}

/// `top` laid over `under`, both see-through (`Color.alphaBlend`).
fn blended(top: Color, under: Color) -> Color {
    let a = top.a + under.a * (1.0 - top.a);
    if a == 0.0 {
        return top;
    }
    let mix = |t: f64, u: f64| (t * top.a + u * under.a * (1.0 - top.a)) / a;
    Color {
        r: mix(top.r, under.r),
        g: mix(top.g, under.g),
        b: mix(top.b, under.b),
        a,
    }
}

/// The washes over rows, tiles and cards under the pointer, a press and the
/// keyboard's or remote's focus (`hoverColor`, `splashColor` by
/// `controls.press`, `focusColor` of lib/ui/theme.dart).
fn ink(side: &Value, out: &mut Map<String, Value>, text: Color, accent: Color) {
    let legacy = side.get("legacy").and_then(Value::as_bool) == Some(true);
    let press = side.pointer("/controls/press").and_then(Value::as_str);
    let hover = if legacy {
        faded(text, 0.07)
    } else {
        blended(faded(accent, 0.10), faded(text, 0.04))
    };
    let pressed = match press {
        _ if legacy => faded(text, 0.14),
        Some("glow") => faded(accent, 0.38),
        Some("ripple") => faded(text, 0.16),
        _ => blended(faded(accent, 0.18), faded(text, 0.08)),
    };
    let focus = if crate::skins::device() == "tv" {
        faded(text, 0.2)
    } else if legacy {
        faded(text, 0.10)
    } else {
        faded(accent, 0.16)
    };
    for (key, value) in [
        ("ink-hover", hover),
        ("ink-pressed", pressed),
        ("ink-focus", focus),
    ] {
        out.insert(key.into(), json!(value.hex()));
    }
    // `InkRipple` instead of the flat press.
    out.insert(
        "press-ripple".into(),
        json!(u8::from(!legacy && press == Some("ripple"))),
    );
}

/// How the skin's icons are drawn (`SkinIcons`): filled, and the shadow of
/// its finish, its offset, blur and colour (clear without one). A view's
/// text takes one shadow, so a finish of two keeps its wider one.
fn icon_finish(side: &Value, dark: bool, out: &mut Map<String, Value>, accent: Color) {
    let get = |key: &str| {
        side.pointer(&format!("/icons/{key}"))
            .and_then(Value::as_str)
    };
    let light = faded(Color::WHITE, if dark { 0.25 } else { 0.85 });
    let shade = faded(Color::BLACK, if dark { 0.7 } else { 0.35 });
    let (x, y, blur, color) = match get("effect") {
        Some("emboss") => (0.6, 1.0, 1.0, shade),
        Some("engrave") => (0.0, 1.0, 0.0, light),
        Some("gel") => (0.0, 1.5, 2.5, faded(shade, shade.a * 0.8)),
        Some("glow") => {
            let glow = get("glow").and_then(Color::parse).unwrap_or(accent);
            (0.0, 0.0, 6.0, faded(glow, 0.85))
        }
        _ => (0.0, 0.0, 0.0, faded(Color::BLACK, 0.0)),
    };
    for (key, value) in [
        ("icon-shadow-x", x),
        ("icon-shadow-y", y),
        ("icon-shadow-blur", blur),
    ] {
        out.insert(key.into(), json!(value));
    }
    out.insert("icon-shadow".into(), json!(color.hex()));
    out.insert(
        "icon-filled".into(),
        json!(u8::from(get("style") == Some("fill"))),
    );
}

/// The theme tokens of one side (the light or the dark one) of a skin,
/// read with `skin_tsx::side`; none when it lacks the colours every skin
/// has (page, text, accent).
pub(crate) fn tokens(side: &Value, dark: bool) -> Option<Map<String, Value>> {
    let page = Color {
        a: 1.0,
        ..color(side, "page")?
    };
    let text = color(side, "text")?;
    let accent = color(side, "accent")?;
    let strong = side.get("strong").and_then(Value::as_bool) == Some(true);
    let over = |strength: f64| text.over(strength, page);
    let card = color(side, "card").map_or(page, |c| c.over(1.0, page));
    // Black or white on the accent, whichever stands out more, unless the
    // skin names one.
    let on_accent = color(side, "onAccent").unwrap_or_else(|| {
        if contrast(Color::WHITE, accent) >= contrast(Color::BLACK, accent) {
            Color::WHITE
        } else {
            Color::BLACK
        }
    });
    // What stands on the page: a little of the text over a card's colour,
    // and as much of the accent as the skin glows with (`colors.tint`).
    let glow = side
        .pointer("/colors/tint")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 0.3);
    let raised = |strength: f64| card.lerp(text, strength).lerp(accent, glow);
    let muted = raised(if dark { 0.06 } else { 0.04 });
    let low = raised(if dark { 0.03 } else { 0.02 });
    let muted_text = readable(
        color(side, "muted").unwrap_or_else(|| over(if strong { 0.85 } else { 0.74 })),
        over(1.0),
        TEXT_CONTRAST,
        &[page, card, muted],
    );
    // The words that say why the home feed shows a video
    // (`colors.reason`, else the accent), readable on their tint of a card.
    let reason = color(side, "reason").unwrap_or(accent);
    let reason = readable(
        reason,
        over(1.0),
        TEXT_CONTRAST,
        &[card, reason.over(0.14, card)],
    );
    let hairline = color(side, "border").unwrap_or_else(|| {
        if strong {
            over(0.45)
        } else {
            over(if dark { 0.13 } else { 0.12 }).lerp(accent, 0.08)
        }
    });
    let selected = color(side, "selected").unwrap_or_else(|| over(if dark { 0.10 } else { 0.05 }));
    let on_selected = color(side, "onSelected").unwrap_or(text);
    let shape = side.get("shape");
    let radius = |key: &str, fallback: f64| {
        shape
            .and_then(|s| s.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(fallback)
            .clamp(0.0, 32.0)
    };
    let mut out = Map::new();
    let mut put = |key: &str, value: Color| {
        out.insert(key.to_owned(), json!(value.hex()));
    };
    put("background", page);
    put("foreground", text);
    put("card", card);
    put("card-foreground", text);
    // Menus and messages, and dialogs and sheets: the page's colour, a card's
    // lifted a little where it is dark (`popupMenuTheme`, `dialogTheme`).
    put("popover", if dark { raised(0.06) } else { page });
    put("popover-foreground", text);
    put("dialog", if dark { low } else { page });
    // A quiet block on the page (`surfaceContainerLow`).
    put("low", low);
    // A card of rows or words (`cardTheme`): the skin's panel colour, else
    // the page's; a learning one stands out a little without a skin's
    // (`LearningSurface`).
    let panel = side
        .pointer("/cards/panel/fill")
        .and_then(fill_color)
        .map(|c| c.over(1.0, page));
    put("panel", panel.unwrap_or(page));
    put("calm", panel.unwrap_or(low));
    put("primary", accent);
    put("primary-foreground", on_accent);
    put("secondary", raised(if dark { 0.08 } else { 0.05 }));
    put("secondary-foreground", text);
    put("muted", muted);
    // A picture's stand-in, a bar's track, a figure's tile
    // (`surfaceContainerHighest`).
    put("raised", raised(if dark { 0.12 } else { 0.09 }));
    put("muted-foreground", muted_text);
    put("accent", over(if dark { 0.10 } else { 0.06 }));
    put("accent-foreground", text);
    put("selected", selected);
    put("selected-foreground", on_selected);
    // A picture's stand-in: the page under a wash of the accent
    // (`primaryContainer`), the text on it.
    let wash = page.lerp(accent, if dark { 0.18 } else { 0.10 });
    put("primary-wash", wash);
    // A mark on the wash: the accent where it stands out from it as a
    // control's edge has to, the text's colour where it does not.
    let on_wash = Color::parse(&accent.hex()).unwrap_or(accent);
    put(
        "primary-wash-foreground",
        if contrast(on_wash, Color::parse(&wash.hex()).unwrap_or(wash)) >= BORDER_CONTRAST {
            accent
        } else {
            text
        },
    );
    put("border", hairline);
    // A field to type in: the page's colour, a quiet block's where it is
    // dark, inside the hairline (`inputDecorationTheme`).
    put("input", hairline);
    put("field", if dark { low } else { page });
    // Where the keyboard or the remote is, and a focused field's line:
    // the text colour, soft where that is enough (`focusRingColor`).
    let ring = [0.55, 0.7, 0.85]
        .into_iter()
        .map(|alpha| blended(faded(text, alpha), page))
        .find(|&c| contrast(c, page) >= 3.2)
        .unwrap_or(text);
    put("ring", ring);
    // The remote's focus on a TV's buttons and chips (docs/TV.md section 2,
    // `tvFocusColors` and `tvControls`): the text colour filled, black or
    // white on it, whichever reads; held, the fill dims towards its words.
    // A chip that is on takes the accent's tint, never the fill.
    let lit = Color { a: 1.0, ..text };
    let on_lit = if contrast(Color::WHITE, lit) >= contrast(Color::BLACK, lit) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    put("tv-focus", lit);
    put("tv-focus-foreground", on_lit);
    put("tv-focus-pressed", on_lit.over(0.28, lit));
    // As strong a tint as the words still read on.
    let chosen = [0.22, 0.16, 0.1]
        .into_iter()
        .map(|strength| accent.over(strength, page))
        .find(|&tint| contrast(text, tint) >= TEXT_CONTRAST)
        .unwrap_or(page);
    put("tv-chosen", chosen);
    put(
        "progress",
        crate::skin_player::progress(side).unwrap_or(accent),
    );
    put("reason", reason);
    out.insert("radius".into(), json!(length(radius("controlRadius", 6.0))));
    out.insert("radius-lg".into(), json!(length(radius("cardRadius", 8.0))));
    out.insert(
        "radius-thumbnail".into(),
        json!(length(radius("thumbnailRadius", 8.0))),
    );
    // A group of settings rows: a wash of the page's colour that lets the
    // skin's page through, at least so round that it reads as one shape;
    // solid where the skin is made for contrast.
    out.insert(
        "group-fill".into(),
        json!(if strong {
            1.0
        } else if dark {
            0.42
        } else {
            0.5
        }),
    );
    // The track of a switch that is off: the same grey on every skin
    // (`switchTheme`).
    out.insert(
        "switch-off".into(),
        json!(if dark { "#3f3f46" } else { "#e4e4e7" }),
    );
    // Behind a warning: the same on every skin (`errorContainer`).
    out.insert(
        "danger-wash".into(),
        json!(if dark { "#93000a" } else { "#ffdad6" }),
    );
    out.insert(
        "danger-wash-foreground".into(),
        json!(if dark { "#ffdad6" } else { "#93000a" }),
    );
    // How much of the hairline's colour is round the group.
    out.insert(
        "group-line".into(),
        json!(if strong {
            1.0
        } else if dark {
            0.7
        } else {
            0.9
        }),
    );
    // A settings card is a large shape: the skin's own corner where that is
    // all but square, else no less than 12 and no more than 24 (the Flutter
    // app's `settingsCardRadius`).
    let card_radius = radius("cardRadius", 8.0);
    out.insert(
        "group-radius".into(),
        json!(if card_radius < 4.0 {
            card_radius
        } else {
            card_radius.clamp(12.0, 24.0)
        }),
    );
    window_bars(
        side,
        &mut out,
        (page, card),
        (text, muted_text),
        (selected, on_selected),
    );
    tab_bar(side, &mut out, page, card, [text, accent, muted_text]);
    // The skin's own rail (`Skin.drawsRail`) is wider than Material's.
    let draws_rail = ["/window/sideBar", "/controls/navSelected"]
        .iter()
        .any(|at| side.pointer(at).is_some());
    out.insert("rail-width".into(), json!(if draws_rail { 84 } else { 76 }));
    // Chips are flat (`chipTheme`): the skin's chip colour or the page's,
    // the chosen one its chosen colour or the text's.
    let fill_of = |surface: &str| {
        side.pointer(surface)
            .and_then(|s| s.get("fill").or(Some(s)))
            .and_then(fill_color)
    };
    let border_of = |surface: &str| {
        side.pointer(&format!("{surface}/border"))
            .and_then(|b| b.get("color").or(Some(b)))
            .and_then(Value::as_str)
            .and_then(Color::parse)
    };
    let chip = fill_of("/controls/chip").unwrap_or(page);
    let chip_selected = fill_of("/controls/chipSelected").unwrap_or(text);
    for (key, value) in [
        ("chip", chip),
        (
            "chip-border",
            border_of("/controls/chip").unwrap_or(hairline),
        ),
        ("chip-selected", chip_selected),
        (
            "chip-selected-border",
            border_of("/controls/chipSelected").unwrap_or(chip_selected),
        ),
    ] {
        out.insert(key.into(), json!(value.hex()));
    }
    ink(side, &mut out, text, accent);
    icon_finish(side, dark, &mut out, accent);
    // The words on the length badge (`cards.durationText`, else white).
    let badge = fill_of("/cards/durationBadge").map(|c| c.over(1.0, page));
    let asked = side
        .pointer("/cards/durationText")
        .and_then(Value::as_str)
        .and_then(Color::parse)
        .unwrap_or(Color::WHITE);
    let duration = badge.map_or(asked, |fill| {
        readable(asked, extreme(fill), TEXT_CONTRAST, &[fill])
    });
    out.insert("duration-foreground".into(), json!(duration.hex()));
    // The words on the skin's buttons and chips, readable on their fills.
    let secondary = raised(if dark { 0.08 } else { 0.05 });
    for (token, surface, words, plain_fill, plain_words) in [
        (
            "button-foreground",
            "/controls/button",
            "buttonText",
            secondary,
            text,
        ),
        (
            "primary-button-foreground",
            "/controls/primaryButton",
            "primaryButtonText",
            accent,
            on_accent,
        ),
        ("chip-foreground", "/controls/chip", "chipText", page, text),
        (
            "chip-selected-foreground",
            "/controls/chipSelected",
            "chipSelectedText",
            text,
            page,
        ),
    ] {
        let fill = side
            .pointer(surface)
            .and_then(|s| s.get("fill").or(Some(s)))
            .and_then(fill_color)
            .map_or(plain_fill, |c| c.over(1.0, page));
        let asked = side
            .pointer(&format!("/controls/{words}"))
            .and_then(Value::as_str)
            .and_then(Color::parse)
            .unwrap_or(plain_words);
        out.insert(
            token.into(),
            json!(readable(asked, extreme(fill), TEXT_CONTRAST, &[fill]).hex()),
        );
    }
    // The TV's side menu (docs/TV.md section 6): the skin's rail words on
    // its opaque panel, the page's colour, and the remote's focus as those
    // words filled, black or white on them; the page shown on the skin's
    // plate, or a quieter fill of the same colour.
    let nav_text = side
        .pointer("/controls/navText")
        .and_then(Value::as_str)
        .and_then(Color::parse);
    let nav_focus = readable(
        nav_text.map_or(text, |c| Color { a: 1.0, ..c }),
        text,
        BORDER_CONTRAST,
        &[page],
    );
    let nav_words = readable(nav_text.unwrap_or(muted_text), text, TEXT_CONTRAST, &[page]);
    let on_focus = if contrast(Color::WHITE, nav_focus) >= contrast(Color::BLACK, nav_focus) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let plate = side
        .pointer("/controls/navSelected")
        .and_then(|s| s.get("fill").or(Some(s)))
        .and_then(fill_color)
        .map(|c| c.over(1.0, page));
    let nav_selected = plate.unwrap_or_else(|| nav_focus.over(0.12, page));
    let asked = side
        .pointer("/controls/navSelectedText")
        .and_then(Value::as_str)
        .and_then(Color::parse)
        .filter(|_| plate.is_some())
        .unwrap_or(nav_focus);
    let toward = if contrast(Color::WHITE, nav_selected) >= contrast(Color::BLACK, nav_selected) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    for (key, value) in [
        ("nav-foreground", nav_words),
        ("nav-focus", nav_focus),
        ("nav-focus-foreground", on_focus),
        ("nav-selected", nav_selected),
        (
            "nav-selected-foreground",
            readable(asked, toward, TEXT_CONTRAST, &[nav_selected]),
        ),
    ] {
        out.insert(key.into(), json!(value.hex()));
    }
    // The side rail's words lie on the skin's side bar, not on the page as
    // the TV's panel does (`SkinRail`).
    let rail = side
        .pointer("/window/sideBar/fill")
        .and_then(fill_color)
        .map_or(page, |c| c.over(1.0, page));
    let ink = if contrast(Color::WHITE, rail) >= contrast(Color::BLACK, rail) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let rail_words = readable(nav_text.unwrap_or(muted_text), ink, TEXT_CONTRAST, &[rail]);
    out.insert("rail-foreground".into(), json!(rail_words.hex()));
    // The room a skin's card surface leaves round a video card.
    let card_padding = side
        .pointer("/cards/video")
        .filter(|v| !v.is_null())
        .map_or(0.0, |_| {
            side.pointer("/cards/padding")
                .and_then(Value::as_f64)
                .unwrap_or(8.0)
                .clamp(0.0, 32.0)
        });
    out.insert("card-padding".into(), json!(card_padding));
    out.insert(
        "glass-floor".into(),
        json!(glass_floor(page, &[text, muted_text])),
    );
    out.insert(
        "veil".into(),
        json!(reading_veil(side, page, &[text, muted_text])),
    );
    // A glass skin's panes, which Settings › Skins › Glass makes clearer
    // (`Skin.glass`), and the clearest they stay readable at.
    let glass = skin_glass(side);
    out.insert("skin-glass".into(), json!(u8::from(glass.is_some())));
    out.insert("skin-glass-min".into(), json!(glass.unwrap_or(1.0)));
    Some(out)
}

/// The clearest a glass skin's panes stay readable at, 0.3 to 1
/// (`window.glass.min`, `Skin.glassMin`); none for a skin without glass.
fn skin_glass(side: &Value) -> Option<f64> {
    match side.pointer("/window/glass")? {
        Value::Bool(true) => Some(0.3),
        Value::Object(glass) => Some(
            glass
                .get("min")
                .and_then(Value::as_f64)
                .unwrap_or(0.3)
                .clamp(0.3, 1.0),
        ),
        _ => None,
    }
}

/// The clearest the window's glass (窗口透明) may be, from 0.3 to 1: the
/// lowest alpha of the page colour at which [texts] read over anything
/// the desktop may show behind it (`glassFloor`: black to white in steps
/// and the brightest colours).
fn glass_floor(page: Color, texts: &[Color]) -> f64 {
    let grey = |v: f64| Color {
        r: v,
        g: v,
        b: v,
        a: 1.0,
    };
    let rgb = |r: f64, g: f64, b: f64| Color { r, g, b, a: 1.0 };
    let desktop: Vec<Color> = (0..=17)
        .map(|i| grey(f64::from(i) * 15.0 / 255.0))
        .chain([
            rgb(1.0, 0.0, 0.0),
            rgb(0.0, 1.0, 0.0),
            rgb(0.0, 0.0, 1.0),
            rgb(1.0, 1.0, 0.0),
            rgb(0.0, 1.0, 1.0),
            rgb(1.0, 0.0, 1.0),
        ])
        .collect();
    (30..100)
        .map(|step| f64::from(step) / 100.0)
        .find(|&alpha| {
            desktop.iter().all(|&desk| {
                let behind = page.over(alpha, desk);
                texts
                    .iter()
                    .all(|&t| contrast(t.over(1.0, behind), behind) >= TEXT_CONTRAST)
            })
        })
        .unwrap_or(1.0)
}

/// How much of the page colour lies over the window's backdrop under the
/// pages (`window.veil`), raised until [texts] read on every tone the
/// backdrop's layers make (`Skin._readingVeil`); pictures and glass skins
/// keep what they ask for.
fn reading_veil(side: &Value, page: Color, texts: &[Color]) -> f64 {
    let window = side.get("window");
    let asked = window
        .and_then(|w| w.get("veil"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 0.9);
    let layers: Vec<&Value> = match window.and_then(|w| w.get("background")) {
        Some(Value::Array(list)) => list.iter().collect(),
        Some(one) => vec![one],
        None => vec![],
    };
    if skin_glass(side).is_some() || layers.iter().any(|l| l.get("image").is_some()) {
        return asked;
    }
    let blend = |c: Color, under: Color| c.over(1.0, under);
    let colors = |v: Option<&Value>| -> Vec<Color> {
        v.and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter_map(|c| c.as_str().and_then(Color::parse))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut tones = vec![page];
    for layer in layers {
        let next: Vec<Color> = if let Some(c) = layer.as_str().and_then(Color::parse) {
            vec![blend(c, page)]
        } else if let Some(g) = layer.get("linear").or_else(|| layer.get("radial")) {
            let cs = colors(g.get("colors"));
            tones
                .iter()
                .flat_map(|&under| cs.iter().map(move |&c| blend(c, under)))
                .collect()
        } else if let Some(c) = layer
            .pointer("/pattern/color")
            .and_then(Value::as_str)
            .and_then(Color::parse)
        {
            let mut all = tones.clone();
            all.extend(tones.iter().map(|&under| blend(c, under)));
            all
        } else {
            continue;
        };
        tones = next;
        tones.dedup_by(|a, b| a.hex() == b.hex());
        if tones.len() > 64 {
            tones.sort_by(|a, b| a.luminance().total_cmp(&b.luminance()));
            let last = tones.len() - 1;
            tones = (0..64).map(|i| tones[i * last / 63]).collect();
        }
    }
    let reads = |veil: f64| {
        tones.iter().all(|&under| {
            let bg = page.over(veil, under);
            texts.iter().all(|&t| contrast(t, bg) >= TEXT_CONTRAST)
        })
    };
    let mut veil = asked;
    while veil < 0.9 {
        if reads(veil) {
            return (veil * 100.0).round() / 100.0;
        }
        veil += 0.05;
    }
    0.9
}

/// One colour standing for a skin surface's `fill` (a colour, a gradient
/// or a list of layers): the first layer with colours, a gradient as its
/// middle; patterns and pictures are left out.
pub(crate) fn fill_color(fill: &Value) -> Option<Color> {
    match fill {
        Value::String(text) => Color::parse(text),
        // The topmost layer that colours the whole (`SkinSurface.baseColor`).
        Value::Array(layers) => layers.iter().rev().find_map(fill_color),
        Value::Object(layer) => {
            let gradient = layer.get("linear").or_else(|| layer.get("radial"))?;
            let colors: Vec<Color> = gradient
                .get("colors")?
                .as_array()?
                .iter()
                .filter_map(|c| c.as_str().and_then(Color::parse))
                .collect();
            Some(colors.first()?.lerp(*colors.last()?, 0.5))
        }
        _ => None,
    }
}

/// The tabs a skin draws (`window.tabs`, as `SkinTabs` reads it): whether
/// it has them, at the top or the bottom, their height, the words' colours,
/// whether they are words alone or in capitals, and the line on the page
/// shown. A skin without them keeps the plain bottom bar, 64 points high.
fn tab_bar(
    side: &Value,
    out: &mut Map<String, Value>,
    page: Color,
    card: Color,
    [text, accent, muted]: [Color; 3],
) {
    let tabs = side
        .pointer("/window/tabs")
        .filter(|t| t.is_object() && t.get("enabled") != Some(&Value::Bool(false)));
    let said = |key: &str| tabs.and_then(|t| t.get(key));
    let top = said("position").and_then(Value::as_str) == Some("top");
    let words_only = said("labels").and_then(Value::as_str) == Some("text");
    let caps = said("caps") == Some(&Value::Bool(true));
    let fill = |key: &str, under: Color| {
        tabs.and_then(|t| t.get(key))
            .and_then(|s| s.get("fill"))
            .and_then(fill_color)
            .map(|c| c.over(1.0, under))
    };
    let asked = |key: &str| {
        tabs.and_then(|t| t.get(key))
            .and_then(Value::as_str)
            .and_then(Color::parse)
    };
    let bar = fill("surface", page)
        .or_else(|| color(side, "chrome").map(|c| c.over(1.0, page)))
        .unwrap_or(card);
    let selected = fill("selected", bar).unwrap_or(bar);
    let words = |start: Color, on: Color| {
        let toward = if contrast(Color::WHITE, on) >= contrast(Color::BLACK, on) {
            Color::WHITE
        } else {
            Color::BLACK
        };
        readable(start, toward, TEXT_CONTRAST, &[on])
    };
    let line = asked("indicator");
    for (key, value) in [
        ("tab-foreground", words(asked("text").unwrap_or(muted), bar)),
        (
            "tab-selected-foreground",
            words(asked("selectedText").unwrap_or(accent), selected),
        ),
        ("tab-indicator", line.unwrap_or(text)),
    ] {
        out.insert(key.to_owned(), json!(value.hex()));
    }
    let height = tabs.map_or(64.0, |t| {
        t.get("height")
            .and_then(Value::as_f64)
            .unwrap_or(if top { 44.0 } else { 56.0 })
            .clamp(32.0, 80.0)
    });
    out.insert("tab-height".into(), json!(height));
    out.insert("tab-line".into(), json!(u8::from(line.is_some())));
    out.insert("skin-tabs".into(), json!(u8::from(tabs.is_some())));
    out.insert("tabs-top".into(), json!(u8::from(top)));
    out.insert("tabs-text-only".into(), json!(u8::from(words_only)));
    out.insert("tabs-caps".into(), json!(u8::from(caps)));
}

/// The title bar, menu bar and top bar a skin draws (`window.titleBar`,
/// `window.menuBar`, `window.topBar`, as `SkinTitleBar` and `SkinMenuBar`
/// read them) as
/// theme tokens: their colours, their heights (0 for a bar the skin has
/// not, the system's title bar then) and where the title and the menu bar
/// go. A skin without them gets the card's colours.
fn window_bars(
    side: &Value,
    out: &mut Map<String, Value>,
    (page, card): (Color, Color),
    (text, muted): (Color, Color),
    (selected, on_selected): (Color, Color),
) {
    let window = side.get("window");
    let bar = |key: &str| {
        window
            .and_then(|w| w.get(key))
            .filter(|b| b.is_object() && b.get("enabled") != Some(&Value::Bool(false)))
    };
    let title = bar("titleBar");
    let menu = bar("menuBar");
    let surface_of = |bar: Option<&Value>| {
        bar.and_then(|b| b.get("surface"))
            .and_then(|s| s.get("fill"))
            .and_then(fill_color)
            .map(|c| c.over(1.0, card))
    };
    let color_of = |bar: Option<&Value>, key: &str| {
        bar.and_then(|b| b.get(key))
            .and_then(Value::as_str)
            .and_then(Color::parse)
    };
    let height_of = |bar: Option<&Value>, fallback: f64, min: f64, max: f64| {
        bar.map_or(0.0, |b| {
            b.get("height")
                .and_then(Value::as_f64)
                .unwrap_or(fallback)
                .clamp(min, max)
        })
    };
    let title_fill = surface_of(title).unwrap_or(card);
    let title_text = readable(
        color_of(title, "text").unwrap_or(text),
        text,
        TEXT_CONTRAST,
        &[title_fill],
    );
    let title_border = title
        .and_then(|b| b.get("surface"))
        .and_then(|s| s.get("border"))
        .and_then(|b| match b {
            Value::String(c) => Color::parse(c),
            _ => b
                .get("color")
                .and_then(Value::as_str)
                .and_then(Color::parse),
        })
        .unwrap_or(title_fill);
    let close = title
        .and_then(|b| b.pointer("/buttons/close/hover/fill"))
        .and_then(fill_color)
        .unwrap_or(Color::parse("#c42b1c").unwrap_or(Color::BLACK));
    let menu_fill = surface_of(menu).unwrap_or(card);
    let top_fill = window
        .and_then(|w| w.get("topBar"))
        .and_then(|b| b.get("fill"))
        .and_then(fill_color)
        .or_else(|| color(side, "chrome"))
        .map_or(card, |c| c.over(1.0, card));
    // The words and icons on the top bar: the skin's where it draws one
    // (`_onTopBar`), else the page's.
    let top_text = window
        .and_then(|w| w.get("topBar"))
        .and_then(|_| window.and_then(|w| w.get("topBarText")))
        .and_then(Value::as_str)
        .and_then(Color::parse)
        .unwrap_or(text);
    let top_text = readable(top_text, text, BORDER_CONTRAST, &[top_fill]);
    // The status line's words, on the bar the skin draws or the page's.
    let status_fill = window
        .and_then(|w| w.pointer("/statusBar/fill"))
        .and_then(fill_color)
        .map_or(card, |c| c.over(1.0, card));
    let status_text = readable(
        color_of(window, "statusBarText").unwrap_or(muted),
        text,
        TEXT_CONTRAST,
        &[status_fill],
    );
    let menu_text = readable(
        color_of(menu, "text").unwrap_or(text),
        text,
        TEXT_CONTRAST,
        &[menu_fill],
    );
    let highlight = menu
        .and_then(|b| b.get("highlight"))
        .and_then(|h| h.get("fill"))
        .and_then(fill_color)
        .map_or(selected, |c| c.over(1.0, menu_fill));
    let highlight_text = readable(
        color_of(menu, "highlightText").unwrap_or(on_selected),
        on_selected,
        TEXT_CONTRAST,
        &[highlight],
    );
    let flag = |bar: Option<&Value>, path: &str, value: &str| {
        json!(u8::from(
            bar.and_then(|b| b.pointer(path)).and_then(Value::as_str) == Some(value)
        ))
    };
    for (key, value) in [
        ("titlebar", title_fill),
        ("titlebar-foreground", title_text),
        ("titlebar-border", title_border),
        ("titlebar-close", close),
        ("menubar", menu_fill),
        ("topbar", top_fill),
        ("topbar-foreground", top_text),
        ("statusbar-foreground", status_text),
        ("menubar-foreground", menu_text),
        ("menubar-highlight", highlight),
        ("menubar-highlight-foreground", highlight_text),
    ] {
        out.insert(key.to_owned(), json!(value.hex()));
    }
    out.insert(
        "titlebar-height".into(),
        json!(height_of(title, 30.0, 20.0, 60.0)),
    );
    out.insert(
        "menubar-height".into(),
        json!(height_of(menu, 26.0, 18.0, 40.0)),
    );
    out.insert("titlebar-center".into(), flag(title, "/align", "center"));
    out.insert(
        "titlebar-buttons-left".into(),
        flag(title, "/buttons/placement", "left"),
    );
    out.insert("menubar-top".into(), flag(menu, "/position", "top"));
    // The menus the bar opens (`SkinMenuBarView`): the skin's menu colour
    // or the page's, black or white words by its brightness, its border
    // and corners (square at the top, where they hang from the bar).
    let menu_surface = menu.and_then(|b| b.get("menu")).filter(|m| m.is_object());
    let menu_popup = menu_surface
        .and_then(|m| m.get("fill"))
        .and_then(fill_color)
        .map_or(page, |c| c.over(1.0, page));
    let menu_words = if contrast(Color::WHITE, menu_popup) >= contrast(Color::BLACK, menu_popup) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let menu_border = menu_surface
        .and_then(|m| m.get("border"))
        .and_then(|b| match b {
            Value::String(c) => Color::parse(c),
            _ => b
                .get("color")
                .and_then(Value::as_str)
                .and_then(Color::parse),
        })
        .unwrap_or(title_border);
    for (key, value) in [
        ("menu", menu_popup),
        ("menu-foreground", menu_words),
        ("menu-border", menu_border),
    ] {
        out.insert(key.to_owned(), json!(value.hex()));
    }
    out.insert(
        "menu-radius".into(),
        json!(
            menu_surface
                .and_then(|m| m.get("radius"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
        ),
    );
    let switch = |bar: Option<&Value>, key: &str, default: bool| {
        json!(u8::from(
            bar.and_then(|b| b.get(key))
                .and_then(Value::as_bool)
                .unwrap_or(default)
        ))
    };
    out.insert(
        "menubar-underline-keys".into(),
        switch(menu, "underlineKeys", true),
    );
    out.insert("menubar-clock".into(), switch(menu, "clock", false));
    out.insert("menubar-app-menu".into(), switch(menu, "appMenu", false));
    // The window buttons (`SkinTitleBar.buttons`): their signs readable on
    // their own look or the bar at 3:1, their size, where they stand and
    // how their signs are drawn.
    let button_fill = title
        .and_then(|b| b.pointer("/buttons/surface/fill"))
        .and_then(fill_color)
        .filter(|c| c.a > 0.0)
        .map_or(title_fill, |c| c.over(1.0, title_fill));
    let toward = if contrast(Color::WHITE, button_fill) >= contrast(Color::BLACK, button_fill) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let button_icon = readable(
        color_of(title.and_then(|b| b.get("buttons")), "icon").unwrap_or(text),
        toward,
        BORDER_CONTRAST,
        &[button_fill],
    );
    let inactive_fill = title
        .and_then(|b| b.pointer("/inactive/fill"))
        .and_then(fill_color)
        .map_or(title_fill, |c| c.over(1.0, card));
    let inactive_text = readable(
        color_of(title, "inactiveText").unwrap_or(title_text),
        title_text,
        BORDER_CONTRAST,
        &[inactive_fill],
    );
    let plate = color_of(title, "titlePlate");
    for (key, value) in [
        ("window-button-icon", button_icon),
        ("titlebar-inactive-foreground", inactive_text),
        ("titlebar-plate", plate.unwrap_or(title_fill)),
    ] {
        out.insert(key.to_owned(), json!(value.hex()));
    }
    let size = title
        .and_then(|b| b.pointer("/buttons/size"))
        .and_then(Value::as_array);
    let side_of = |i: usize, fallback: f64| {
        size.and_then(|s| s.get(i))
            .and_then(Value::as_f64)
            .unwrap_or(fallback)
    };
    out.insert("window-button-width".into(), json!(side_of(0, 40.0)));
    out.insert("window-button-height".into(), json!(side_of(1, 24.0)));
    out.insert(
        "titlebar-buttons-split".into(),
        flag(title, "/buttons/placement", "split"),
    );
    let glyphs = title
        .and_then(|b| b.pointer("/buttons/glyphs"))
        .and_then(Value::as_str);
    out.insert(
        "window-button-glyphs".into(),
        json!(match glyphs {
            Some("hover") => 1,
            Some("classic") => 2,
            _ => 0,
        }),
    );
    out.insert(
        "titlebar-icon".into(),
        json!(u8::from(
            title.and_then(|b| b.get("icon")) != Some(&Value::Bool(false))
        )),
    );
    out.insert(
        "titlebar-plate-shown".into(),
        json!(u8::from(plate.is_some())),
    );
    out.insert(
        "titlebar-inactive-shown".into(),
        json!(u8::from(
            title
                .and_then(|b| b.get("inactive"))
                .is_some_and(Value::is_object)
        )),
    );
    out.insert(
        "titlebar-own-buttons-on-mac".into(),
        flag(title, "/buttons/onMac", "own"),
    );
}

/// The roles the warm light reaches only a quarter of the way, so the
/// accent and what is chosen stay clean (`warmScheme`).
const LIGHTLY_WARMED: [&str; 5] = [
    "primary",
    "primary-foreground",
    "selected",
    "selected-foreground",
    "ring",
];

/// [tokens] under the warm light of [warmth] (`warm::warm_color`).
fn warmed(mut tokens: Map<String, Value>, warmth: f64) -> Map<String, Value> {
    if warmth <= 0.0 {
        return tokens;
    }
    for (role, value) in tokens.iter_mut() {
        let Some(color) = value.as_str().and_then(Color::parse) else {
            continue;
        };
        let w = if LIGHTLY_WARMED.contains(&role.as_str()) {
            warmth / 4.0
        } else {
            warmth
        };
        *value = Value::String(crate::warm::warm_color(color, w).hex());
    }
    tokens
}

/// The roles that keep their colour under every skin, as the Flutter app's
/// do: the player's overlays (white on the video's black, YouTube's live
/// red), the learning pack's dark glass card and the meanings drawn on it
/// (lib/ui/learning/learning_style.dart), the difficulty badges, Windows'
/// own close button, the learning pack's still of a video, and the
/// learning pages' meanings, darker on a light side. Pages name them
/// through classes and `token`, never as literals.
const FIXED_ROLES: [(&str, &str); 31] = [
    ("video", "#000000"),
    ("on-video", "#ffffff"),
    ("scrim", "#000000"),
    ("shadow", "#000000"),
    ("live", "#cc0000"),
    ("members", "#2ba640"),
    ("glass", "#16161a"),
    ("on-glass", "#f4f4f5"),
    ("learn", "#5ee0a0"),
    ("learn-hover", "#7aeab4"),
    ("learn-active", "#4fc88c"),
    ("learn-foreground", "#06281b"),
    ("learnt", "#7cc4ff"),
    ("word-hard", "#ffc23d"),
    ("word-harder", "#ff9f5a"),
    ("word-wrong", "#ff7a7a"),
    ("word-unknown", "#9fb3c8"),
    ("word-known", "#cbd5e1"),
    ("reading", "#7dd3fc"),
    ("reading-fill", "#38bdf8"),
    ("stop", "#ff4d4f"),
    ("stop-hover", "#ff6b6d"),
    ("stop-active", "#e64446"),
    ("difficulty-easy", "#2e7d32"),
    ("difficulty-right", "#1565c0"),
    ("difficulty-challenging", "#b26a00"),
    ("difficulty-difficult", "#e65100"),
    ("difficulty-hard", "#b71c1c"),
    ("poster-start", "#1b2a3a"),
    ("poster-middle", "#0e1620"),
    ("poster-end", "#241a14"),
];

/// Fixed roles whose colour differs by side: the light side's, then the
/// dark side's (`LearningStyle`'s colours on a learning page).
const FIXED_PAIRS: [(&str, &str, &str); 8] = [
    ("ink-learning", "#0b7a54", "#5ee0a0"),
    ("ink-hard", "#9a5b00", "#ffc23d"),
    ("ink-forgot", "#c62828", "#ff7a7a"),
    ("ink-good", "#1f63b8", "#7cc4ff"),
    ("ink-hardest", "#b34700", "#ff9f5a"),
    ("window-close", "#e81123", "#e81123"),
    ("window-close-foreground", "#ffffff", "#ffffff"),
    ("difficulty-foreground", "#ffffff", "#ffffff"),
];

/// Adds [FIXED_ROLES] and [FIXED_PAIRS] to the tokens of one side, after
/// the night light (`warmed`), which leaves them as they are.
fn fixed_roles(tokens: &mut Map<String, Value>, dark: bool) {
    for (role, value) in FIXED_ROLES {
        tokens.insert(role.into(), json!(value));
    }
    for (role, light, on_dark) in FIXED_PAIRS {
        tokens.insert(role.into(), json!(if dark { on_dark } else { light }));
    }
}

/// What a skin says about type (skin.jsonc `text`).
fn skin_fonts(skin: &Value) -> fonts::SkinFonts {
    let name = |key: &str| {
        skin.get("text")
            .and_then(|t| t.get(key))
            .and_then(Value::as_str)
            .map(|s| s.chars().take(64).collect::<String>())
    };
    fonts::SkinFonts {
        font: name("font"),
        display: name("displayFont"),
        mono: name("monoFont"),
    }
}

/// The NSH theme file of the skin whose skin.jsonc text is [source]:
/// `cssVars.light` and `cssVars.dark` from the skin's two sides (both from
/// its one side when the skin has a fixed brightness), on desktop, and the
/// font stacks for the font chosen in Settings and the interface language
/// (`fonts.rs`).
pub(crate) fn theme(
    source: &str,
    font: &str,
    language: &str,
    downloaded: &fonts::Downloaded,
    warmth: f64,
    pure_black: bool,
) -> Result<Value, String> {
    let skin = skin_tsx::read(source)?;
    let fixed = skin
        .get("brightness")
        .and_then(Value::as_str)
        .filter(|b| *b != "auto");
    let side_of = |mode: &str| {
        let mode = fixed.unwrap_or(mode);
        let mut side = skin_tsx::side(&skin, crate::skins::device(), mode);
        crate::accent::apply(&mut side, mode == "dark");
        // Pure black theme: a dark page is black (`paletteScheme` `pureBlack`).
        if pure_black
            && mode == "dark"
            && let Some(colors) = side.get_mut("colors").and_then(Value::as_object_mut)
        {
            colors.insert("page".into(), json!("#000000"));
        }
        tokens(&side, mode == "dark")
            .map(|mut t| {
                // nsh-m3's controls read the Material roles from the theme.
                t.extend(crate::accent::roles(mode == "dark").unwrap_or_default());
                t
            })
            .map(|t| warmed(t, warmth))
            .map(|mut t| {
                fixed_roles(&mut t, mode == "dark");
                t
            })
            .ok_or_else(|| "the skin has no page, text or accent colour".to_owned())
    };
    let mut type_faces = Map::new();
    for (name, stack) in fonts::stacks(&skin_fonts(&skin), font, language, downloaded) {
        type_faces.insert(name.to_owned(), Value::String(stack));
    }
    Ok(json!({"cssVars": {
        "theme": type_faces,
        "light": side_of("light")?,
        "dark": side_of("dark")?
    }}))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn pretty(theme: &Value) -> String {
        format!("{}\n", serde_json::to_string_pretty(theme).expect("JSON"))
    }

    /// `LUMTUB_WRITE_THEMES=1 cargo test` writes the theme again after a
    /// change to the skin or to this conversion.
    #[test]
    fn a_settings_card_keeps_a_square_skin_square_and_rounds_the_rest_well() {
        for (skin, radius) in [
            ("brutal", 0.0),
            ("softclub", 2.0),
            ("mint", 12.0),
            ("obsidian", 12.0),
            ("candy", 22.0),
        ] {
            let source =
                std::fs::read_to_string(repository().join(format!("skins/{skin}/skin.jsonc")))
                    .expect("the skin");
            let made = theme(
                &source,
                fonts::AUTO,
                "en",
                &fonts::Downloaded::default(),
                0.0,
                false,
            )
            .expect("the skin converts");
            assert_eq!(
                made["cssVars"]["light"]["group-radius"],
                json!(radius),
                "{skin}"
            );
        }
    }

    #[test]
    fn pure_black_makes_only_the_dark_page_black() {
        let source =
            std::fs::read_to_string(repository().join("skins/mint/skin.jsonc")).expect("mint skin");
        let made = |black| {
            theme(
                &source,
                fonts::AUTO,
                "en",
                &fonts::Downloaded::default(),
                0.0,
                black,
            )
            .expect("mint converts")
        };
        let (plain, black) = (made(false), made(true));
        assert_eq!(black["cssVars"]["dark"]["background"], "#000000");
        assert_ne!(plain["cssVars"]["dark"]["background"], "#000000");
        assert_eq!(black["cssVars"]["light"], plain["cssVars"]["light"]);
    }

    #[test]
    fn the_mint_theme_is_current() {
        let source =
            std::fs::read_to_string(repository().join("skins/mint/skin.jsonc")).expect("mint skin");
        let made = pretty(
            &theme(
                &source,
                fonts::AUTO,
                "en",
                &fonts::Downloaded::default(),
                0.0,
                false,
            )
            .expect("mint converts"),
        );
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/mint.json");
        if std::env::var("LUMTUB_WRITE_THEMES").as_deref() == Ok("1") {
            std::fs::write(&path, &made).expect("write theme");
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            committed, made,
            "themes/mint.json is out of date: run LUMTUB_WRITE_THEMES=1 cargo test"
        );
    }

    #[test]
    fn every_skin_converts_with_readable_text_and_fields() {
        let mut checked = 0;
        for entry in std::fs::read_dir(repository().join("skins")).expect("skins folder") {
            let file = entry.expect("entry").path().join("skin.jsonc");
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            let made = theme(
                &source,
                fonts::AUTO,
                "en",
                &fonts::Downloaded::default(),
                0.0,
                false,
            )
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            for mode in ["light", "dark"] {
                let side = &made["cssVars"][mode];
                let get =
                    |key: &str| Color::parse(side[key].as_str().expect("token")).expect("colour");
                for (front, back, min) in [
                    ("foreground", "background", TEXT_CONTRAST),
                    ("card-foreground", "card", TEXT_CONTRAST),
                    ("popover-foreground", "popover", TEXT_CONTRAST),
                    ("popover-foreground", "dialog", TEXT_CONTRAST),
                    ("muted-foreground", "dialog", TEXT_CONTRAST),
                    ("muted-foreground", "low", TEXT_CONTRAST),
                    ("muted-foreground", "panel", TEXT_CONTRAST),
                    ("muted-foreground", "calm", TEXT_CONTRAST),
                    ("primary-foreground", "primary", TEXT_CONTRAST),
                    ("secondary-foreground", "secondary", TEXT_CONTRAST),
                    ("accent-foreground", "accent", TEXT_CONTRAST),
                    ("selected-foreground", "selected", TEXT_CONTRAST),
                    ("primary-wash-foreground", "primary-wash", BORDER_CONTRAST),
                    ("muted-foreground", "background", TEXT_CONTRAST),
                    ("muted-foreground", "card", TEXT_CONTRAST),
                    ("muted-foreground", "muted", TEXT_CONTRAST),
                    ("titlebar-foreground", "titlebar", TEXT_CONTRAST),
                    ("menubar-foreground", "menubar", TEXT_CONTRAST),
                    ("titlebar-foreground", "titlebar-plate", TEXT_CONTRAST),
                    ("menu-foreground", "menu", TEXT_CONTRAST),
                    (
                        "menubar-highlight-foreground",
                        "menubar-highlight",
                        TEXT_CONTRAST,
                    ),
                    ("foreground", "field", TEXT_CONTRAST),
                    ("muted-foreground", "field", TEXT_CONTRAST),
                    ("nav-foreground", "background", TEXT_CONTRAST),
                    ("nav-focus", "background", BORDER_CONTRAST),
                    ("nav-focus-foreground", "nav-focus", TEXT_CONTRAST),
                    ("tv-focus", "background", BORDER_CONTRAST),
                    ("tv-focus-foreground", "tv-focus", TEXT_CONTRAST),
                    ("foreground", "tv-chosen", TEXT_CONTRAST),
                    ("nav-selected-foreground", "nav-selected", TEXT_CONTRAST),
                ] {
                    let ratio = contrast(get(front), get(back));
                    assert!(
                        ratio >= min,
                        "{} {mode}: {front} on {back} {ratio:.2}:1",
                        file.display()
                    );
                }
            }
            checked += 1;
        }
        assert!(checked >= 40, "only {checked} skins found");
    }

    /// Every role the ui layer reads (`src/ui/tokens.ts`) is in every
    /// skin's theme, in both appearances: a missing one is a test failure,
    /// not a fallback colour at run time.
    #[test]
    fn every_skin_has_every_role() {
        const ROLES: &[&str] = &[
            "background",
            "foreground",
            "card",
            "card-foreground",
            "popover",
            "popover-foreground",
            "dialog",
            "low",
            "panel",
            "calm",
            "primary",
            "primary-foreground",
            "secondary",
            "secondary-foreground",
            "muted",
            "raised",
            "muted-foreground",
            "accent",
            "accent-foreground",
            "selected",
            "selected-foreground",
            "primary-wash",
            "primary-wash-foreground",
            "border",
            "input",
            "field",
            "switch-off",
            "danger-wash",
            "danger-wash-foreground",
            "ring",
            "progress",
            "progress",
            "radius",
            "radius-lg",
            "radius-thumbnail",
            "titlebar",
            "titlebar-foreground",
            "titlebar-border",
            "titlebar-close",
            "titlebar-height",
            "titlebar-center",
            "titlebar-buttons-left",
            "titlebar-buttons-split",
            "titlebar-icon",
            "titlebar-inactive-foreground",
            "titlebar-plate",
            "titlebar-plate-shown",
            "titlebar-inactive-shown",
            "titlebar-own-buttons-on-mac",
            "window-button-icon",
            "window-button-width",
            "window-button-height",
            "window-button-glyphs",
            "menubar",
            "menubar-foreground",
            "menubar-highlight",
            "menubar-highlight-foreground",
            "menubar-height",
            "menubar-top",
            "menu",
            "menu-foreground",
            "menu-border",
            "menu-radius",
            "menubar-underline-keys",
            "menubar-clock",
            "menubar-app-menu",
            "topbar",
            "topbar-foreground",
            "statusbar-foreground",
            "reason",
            "veil",
            "card-padding",
            "nav-foreground",
            "rail-foreground",
            "nav-focus",
            "nav-focus-foreground",
            "nav-selected",
            "nav-selected-foreground",
            "tab-foreground",
            "tab-selected-foreground",
            "tab-indicator",
            "tab-height",
            "tab-line",
            "skin-tabs",
            "rail-width",
            "tabs-top",
            "tabs-text-only",
            "tabs-caps",
            "glass-floor",
            "skin-glass",
            "skin-glass-min",
            "button-foreground",
            "primary-button-foreground",
            "chip-foreground",
            "chip-selected-foreground",
            "chip",
            "chip-border",
            "chip-selected",
            "chip-selected-border",
            "ink-hover",
            "ink-pressed",
            "ink-focus",
            "tv-focus",
            "tv-focus-foreground",
            "tv-focus-pressed",
            "tv-chosen",
            "group-fill",
            "group-line",
            "group-radius",
            "icon-shadow",
            "icon-shadow-x",
            "icon-shadow-y",
            "icon-shadow-blur",
            "icon-filled",
            "press-ripple",
            "duration-foreground",
        ];
        let fixed = FIXED_ROLES
            .iter()
            .map(|(role, _)| *role)
            .chain(FIXED_PAIRS.iter().map(|(role, _, _)| *role));
        for entry in std::fs::read_dir(repository().join("skins")).expect("skins folder") {
            let file = entry.expect("entry").path().join("skin.jsonc");
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            let made = theme(
                &source,
                fonts::AUTO,
                "en",
                &fonts::Downloaded::default(),
                0.0,
                false,
            )
            .expect("converts");
            for mode in ["light", "dark"] {
                for role in ROLES.iter().copied().chain(fixed.clone()) {
                    assert!(
                        made["cssVars"][mode].get(role).is_some(),
                        "{} {mode}: no {role}",
                        file.display()
                    );
                }
            }
        }
    }

    #[test]
    fn colours_parse_in_every_form() {
        assert_eq!(Color::parse("#fff"), Some(Color::WHITE));
        assert_eq!(Color::parse("#000000"), Some(Color::BLACK));
        assert_eq!(Color::parse("#00000000").map(|c| c.a), Some(0.0));
        assert_eq!(
            Color::parse("#0f08").map(|c| c.hex()),
            Some("#00ff0088".to_owned())
        );
        assert_eq!(Color::parse("transparent").map(|c| c.a), Some(0.0));
        assert!(Color::parse("#12345").is_none());
        assert!(Color::parse("red").is_none());
        assert!(Color::parse("#ggg").is_none());
    }

    #[test]
    fn white_on_black_is_21_to_1() {
        assert!((contrast(Color::WHITE, Color::BLACK) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn tabs_along_the_top_are_the_skins_own() {
        let side = json!({"window": {"tabs": {"position": "top", "labels": "text", "caps": true}}});
        let mut out = Map::new();
        let grey = Color::parse("#808080").unwrap();
        tab_bar(&side, &mut out, Color::WHITE, Color::WHITE, [grey; 3]);
        for key in ["skin-tabs", "tabs-top", "tabs-text-only", "tabs-caps"] {
            assert_eq!(out[key], json!(1), "{key}");
        }
    }
}
