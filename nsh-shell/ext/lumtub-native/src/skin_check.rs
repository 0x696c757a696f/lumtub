//! What is wrong with a skin that Lumtub still draws: a colour it cannot
//! read, a name it does not know, text too faint on its surface. The lines
//! are for the skin's author (the skin designer shows them); the app puts
//! right what it can and draws the skin all the same.
//!
//! The checks are those of the Flutter app's skin reader, on one side of a
//! skin as `lumtub_settings::skin_tsx::side` merges it.

use serde_json::Value;

use crate::skin_theme::{Color, blended, contrast, light_on_dark, reading_veil};

/// A list of warnings never grows past this, whatever the file holds.
const MAX_WARNINGS: usize = 64;
const MAX_LAYERS: usize = 8;
const MAX_COLORS: usize = 16;
/// Contrast text needs on its surface, and a mark or large words need.
const TEXT: f64 = 4.5;
const MARK: f64 = 3.0;
/// The Lc (APCA) text and secondary text on a dark ground need at least;
/// skins/README.md aims at 10 more.
const TEXT_ON_DARK: f64 = 65.0;
const MUTED_ON_DARK: f64 = 50.0;

const PATTERNS: [&str; 8] = [
    "lines",
    "grid",
    "dots",
    "checker",
    "scanlines",
    "stitch",
    "grain",
    "noise",
];
const SCENES: [&str; 7] = [
    "meadow",
    "sky",
    "underwater",
    "aurora",
    "city",
    "collage",
    "dunes",
];
const DECORATIONS: [&str; 7] = [
    "scene",
    "bubbles",
    "sparkles",
    "perspectiveGrid",
    "beam",
    "waves",
    "pattern",
];
const DECKS: [&str; 5] = ["capsule", "slab", "wave", "boombox", "oval"];

const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

struct Check {
    warnings: Vec<String>,
}

/// The colours of a paint's ground: one colour, or a gradient's.
fn ground(paint: &Value) -> Vec<Color> {
    match paint {
        Value::String(text) => Color::parse(text).into_iter().collect(),
        Value::Array(layers) => layers
            .iter()
            .rev()
            .map(ground)
            .find(|colors| !colors.is_empty())
            .unwrap_or_default(),
        Value::Object(layer) => layer
            .get("linear")
            .or_else(|| layer.get("radial"))
            .and_then(|gradient| gradient.get("colors")?.as_array())
            .map(|colors| {
                colors
                    .iter()
                    .take(MAX_COLORS)
                    .filter_map(|c| c.as_str().and_then(Color::parse))
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The colours of a surface's ground as given, see-through ones too.
fn surface_ground(surface: Option<&Value>) -> Vec<Color> {
    match surface {
        Some(Value::Object(map)) => map.get("fill").map(ground).unwrap_or_default(),
        Some(paint) => ground(paint),
        None => Vec::new(),
    }
}

/// The colours text on a surface can land on, laid over `under`; None for
/// a surface without a ground of colour.
fn tones(surface: Option<&Value>, under: Color) -> Option<Vec<Color>> {
    let colors = surface_ground(surface);
    (!colors.is_empty()).then(|| colors.into_iter().map(|c| blended(c, under)).collect())
}

/// One colour for a surface: a gradient's middle, as `fill_color` has it.
fn middle(colors: &[Color]) -> Option<Color> {
    Some(colors.first()?.lerp(*colors.last()?, 0.5))
}

fn worst(text: Color, grounds: &[Color]) -> f64 {
    grounds
        .iter()
        .map(|&ground| contrast(blended(text, ground), ground))
        .fold(f64::INFINITY, f64::min)
}

impl Check {
    fn warn(&mut self, message: String) {
        if self.warnings.len() < MAX_WARNINGS && !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn color(&mut self, value: Option<&Value>, place: &str) -> Option<Color> {
        let value = value.filter(|v| !v.is_null())?;
        let color = value.as_str().and_then(|text| Color::parse(text.trim()));
        if color.is_none() {
            let shown = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            self.warn(format!(
                "{place}: \"{shown}\" is not a colour like #RRGGBB or #RRGGBBAA"
            ));
        }
        color
    }

    /// Warns when `text` does not stand out `min` times on `grounds`.
    fn readable(&mut self, text: Color, grounds: &[Color], place: &str, min: f64) -> Color {
        if grounds.is_empty() {
            return text;
        }
        let ratio = worst(text, grounds);
        if ratio >= min {
            return text;
        }
        self.warn(format!(
            "{place}: {ratio:.1}:1 against its background, needs {min}:1"
        ));
        // What follows is judged with the one of black and white that
        // reads, so one faint colour is not told of on every surface.
        if worst(WHITE, grounds) >= worst(BLACK, grounds) {
            WHITE
        } else {
            BLACK
        }
    }

    /// Warns when light `text` that passed [readable] still reads faint on
    /// a dark one of `grounds`.
    fn clear_on_dark(&mut self, text: Color, grounds: &[Color], place: &str, min: f64) {
        let faintest = grounds
            .iter()
            .filter(|&&ground| contrast(text, ground) >= TEXT)
            .filter_map(|&ground| light_on_dark(text, ground))
            .fold(f64::INFINITY, f64::min);
        if faintest < min {
            self.warn(format!(
                "{place}: Lc {faintest:.0} (APCA) on a dark background, needs {min}"
            ));
        }
    }

    fn gradient(&mut self, kind: &str, gradient: &Value) {
        let colors = gradient.get("colors").and_then(Value::as_array);
        let given = colors.map_or(0, Vec::len);
        if given > MAX_COLORS {
            self.warn(format!(
                "a gradient takes at most {MAX_COLORS} colours; the rest are left out"
            ));
        }
        let mut read = 0;
        for color in colors.into_iter().flatten().take(MAX_COLORS) {
            if self.color(Some(color), "gradient colour").is_some() {
                read += 1;
            }
        }
        if read < 2 {
            self.warn(format!("{kind} needs at least two colours"));
            return;
        }
        let stops = gradient
            .get("stops")
            .and_then(Value::as_array)
            .map_or(0, |stops| stops.iter().filter(|s| s.is_number()).count());
        if stops != 0 && stops != read {
            self.warn(format!(
                "a gradient has {stops} stops for {read} colours; stops left out"
            ));
        }
    }

    fn pattern(&mut self, pattern: &Value, kind: Option<&Value>) {
        let color = self.color(pattern.get("color"), "pattern.color");
        let known = kind
            .and_then(Value::as_str)
            .is_some_and(|kind| PATTERNS.contains(&kind));
        if color.is_none() || !known {
            self.warn(format!(
                "pattern needs a type ({}) and a color",
                PATTERNS.join(", ")
            ));
        }
    }

    fn layer(&mut self, layer: &Value) {
        let map = match layer {
            Value::String(_) => {
                self.color(Some(layer), "color");
                return;
            }
            Value::Object(map) => map,
            other => {
                self.warn(format!(
                    "paint: expected a colour or an object, got {other}"
                ));
                return;
            }
        };
        if let Some(gradient) = map.get("linear").filter(|v| v.is_object()) {
            self.gradient("linear", gradient);
        } else if let Some(gradient) = map.get("radial").filter(|v| v.is_object()) {
            self.gradient("radial", gradient);
        } else if let Some(name) = map.get("image").and_then(Value::as_str) {
            let inside =
                !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != "..";
            if !inside {
                self.warn(format!(
                    "image \"{name}\" must be a file inside the skin folder"
                ));
            }
            if let Some(focus) = map.get("focus").filter(|v| !v.is_null()) {
                let fits = focus.as_array().is_some_and(|at| {
                    at.len() == 2
                        && at
                            .iter()
                            .all(|v| v.as_f64().is_some_and(|v| (0.0..=1.0).contains(&v)))
                });
                if !fits {
                    self.warn("image focus must be [x, y], each from 0 to 1".to_owned());
                }
            }
        } else if let Some(pattern) = map.get("pattern").filter(|v| v.is_object()) {
            self.pattern(pattern, pattern.get("type"));
        } else {
            self.warn("paint: use \"linear\", \"radial\", \"image\" or \"pattern\"".to_owned());
        }
    }

    fn paint(&mut self, paint: Option<&Value>) {
        match paint {
            None | Some(Value::Null) => {}
            Some(Value::Array(layers)) => {
                if layers.len() > MAX_LAYERS {
                    self.warn(format!(
                        "paint: only the first {MAX_LAYERS} layers are drawn"
                    ));
                }
                for layer in layers.iter().take(MAX_LAYERS) {
                    self.layer(layer);
                }
            }
            Some(layer) => self.layer(layer),
        }
    }

    /// A surface: a colour, or an object with a fill, a border, a bevel and
    /// its looks while pointed at, pressed and focused.
    fn surface(&mut self, surface: Option<&Value>, depth: u8) {
        let map = match surface {
            None | Some(Value::Null) => return,
            Some(Value::String(_)) => return self.paint(surface),
            Some(Value::Object(map)) => map,
            Some(other) => {
                return self.warn(format!("surface: expected an object, got {other}"));
            }
        };
        self.paint(map.get("fill"));
        match map.get("border") {
            Some(Value::Object(border)) => {
                self.color(border.get("color"), "border.color");
            }
            border => {
                self.color(border, "border");
            }
        }
        if let Some(bevel) = map.get("bevel").filter(|v| v.is_object()) {
            let light = self.color(bevel.get("light"), "bevel.light");
            let dark = self.color(bevel.get("dark"), "bevel.dark");
            if light.is_none() || dark.is_none() {
                self.warn("bevel needs \"light\" and \"dark\" colours".to_owned());
            }
            self.color(bevel.get("innerLight"), "bevel.innerLight");
            self.color(bevel.get("innerDark"), "bevel.innerDark");
        }
        if depth == 0 {
            for state in ["hover", "pressed", "focused"] {
                self.surface(map.get(state), 1);
            }
        }
    }

    /// The text of `place` on a surface, with what it falls back to.
    fn text_on(
        &mut self,
        own: Option<&Value>,
        fallback: Option<Color>,
        surface: Option<&Value>,
        under: Color,
        place: &str,
        min: f64,
    ) {
        let own = self.color(own, place);
        let (Some(text), Some(grounds)) = (own.or(fallback), tones(surface, under)) else {
            return;
        };
        self.readable(text, &grounds, place, min);
    }
}

fn one_of(check: &mut Check, value: Option<&Value>, place: &str, known: &[&str]) {
    if let Some(name) = value.and_then(Value::as_str)
        && !known.contains(&name)
    {
        check.warn(format!(
            "{place} \"{name}\" is unknown ({})",
            known.join(", ")
        ));
    }
}

/// What is wrong with one side of a skin, as lines for its author; empty
/// when it passes.
pub(crate) fn warnings(side: &Value) -> Vec<String> {
    let mut check = Check {
        warnings: Vec::new(),
    };
    let at = |path: &[&str]| path.iter().try_fold(side, |value, key| value.get(*key));
    let dark = side.get("brightness").and_then(Value::as_str) == Some("dark");

    // The colours, each against what it is read on.
    let page = check
        .color(at(&["colors", "page"]), "colors.page")
        .unwrap_or(if dark {
            Color::parse("#111113").unwrap_or(BLACK)
        } else {
            WHITE
        });
    let page = blended(page, if dark { BLACK } else { WHITE });
    let text = check
        .color(at(&["colors", "text"]), "colors.text")
        .unwrap_or(if dark {
            WHITE
        } else {
            Color::parse("#09090b").unwrap_or(BLACK)
        });
    let text = check.readable(text, &[page], "colors.text", TEXT);
    let accent = check
        .color(at(&["colors", "accent"]), "colors.accent")
        .unwrap_or_else(|| Color::parse("#e53935").unwrap_or(BLACK));
    let accent = check.readable(accent, &[page], "colors.accent", MARK);
    let on_accent = check.color(at(&["colors", "onAccent"]), "colors.onAccent");
    let on_accent = on_accent.map(|c| check.readable(c, &[accent], "colors.onAccent", TEXT));
    let muted = check.color(at(&["colors", "muted"]), "colors.muted");
    let muted = muted.map(|c| check.readable(c, &[page], "colors.muted", TEXT));
    check.color(at(&["colors", "border"]), "colors.border");
    let card = check.color(at(&["colors", "card"]), "colors.card");
    let selected = check.color(at(&["colors", "selected"]), "colors.selected");
    let chosen = selected.map_or(page, |c| blended(c, page));
    let read_on = [page, card.map_or(page, |c| blended(c, page))];
    check.clear_on_dark(text, &read_on, "colors.text", TEXT_ON_DARK);
    if let Some(muted) = muted {
        check.clear_on_dark(muted, &read_on, "colors.muted", MUTED_ON_DARK);
    }
    match check.color(at(&["colors", "onSelected"]), "colors.onSelected") {
        Some(own) => {
            check.readable(own, &[chosen], "colors.onSelected", TEXT);
        }
        None if selected.is_some() => {
            check.readable(text, &[chosen], "colors.text on colors.selected", TEXT);
        }
        None => {}
    }
    let chrome = check.color(at(&["colors", "chrome"]), "colors.chrome");
    if let Some(chrome) = chrome {
        check.readable(
            text,
            &[blended(chrome, page)],
            "colors.text on colors.chrome",
            TEXT,
        );
    }
    if let Some(reason) = check.color(at(&["colors", "reason"]), "colors.reason") {
        let under = card.map_or(page, |c| blended(c, page));
        check.readable(reason, &[under], "colors.reason", TEXT);
    }

    // The window: its background, ornaments and bars.
    let background = at(&["window", "background"]);
    check.paint(background);
    for decoration in at(&["window", "decorations"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_LAYERS * 2)
    {
        let kind = decoration
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        check.color(decoration.get("color"), "decoration.color");
        match kind {
            "scene" => {
                let name = decoration
                    .get("scene")
                    .and_then(Value::as_str)
                    .unwrap_or("null");
                if !SCENES.contains(&name) {
                    check.warn(format!(
                        "scene \"{name}\" is unknown ({})",
                        SCENES.join(", ")
                    ));
                }
            }
            "pattern" => check.pattern(decoration, decoration.get("pattern")),
            known if DECORATIONS.contains(&known) => {}
            other => check.warn(format!(
                "decoration type \"{other}\" is unknown ({})",
                DECORATIONS.join(", ")
            )),
        }
    }

    if let Some(bar) = at(&["window", "titleBar"])
        .filter(|bar| bar.is_object() && bar.get("enabled") != Some(&Value::Bool(false)))
    {
        check.surface(bar.get("surface"), 0);
        check.surface(bar.get("inactive"), 0);
        let fallback = [blended(chrome.unwrap_or(page), page)];
        let grounds = tones(bar.get("surface"), page).unwrap_or_else(|| fallback.to_vec());
        let own = check
            .color(bar.get("text"), "titleBar.text")
            .unwrap_or(text);
        check.readable(own, &grounds, "titleBar.text", TEXT);
        if let Some(inactive) = check.color(bar.get("inactiveText"), "titleBar.inactiveText") {
            let under = tones(bar.get("inactive"), page).unwrap_or_else(|| grounds.clone());
            check.readable(inactive, &under, "titleBar.inactiveText", MARK);
        }
        let buttons = bar.get("buttons");
        let button = buttons.and_then(|b| b.get("surface"));
        check.surface(button, 0);
        let mid = blended(
            middle(&surface_ground(bar.get("surface"))).unwrap_or(page),
            page,
        );
        let solid = middle(&surface_ground(button)).is_some_and(|c| c.a > 0.0);
        let under = if solid {
            tones(button, mid).unwrap_or_else(|| grounds.clone())
        } else {
            grounds.clone()
        };
        let icon = check
            .color(buttons.and_then(|b| b.get("icon")), "titleBar.buttons.icon")
            .unwrap_or(text);
        check.readable(icon, &under, "titleBar.buttons.icon", MARK);
    }

    if let Some(bar) = at(&["window", "menuBar"])
        .filter(|bar| bar.is_object() && bar.get("enabled") != Some(&Value::Bool(false)))
    {
        check.surface(bar.get("surface"), 0);
        check.surface(bar.get("highlight"), 0);
        check.surface(bar.get("menu"), 0);
        let fallback = vec![blended(chrome.or(card).unwrap_or(page), page)];
        let grounds = tones(bar.get("surface"), page).unwrap_or(fallback);
        let own = check.color(bar.get("text"), "menuBar.text").unwrap_or(text);
        check.readable(own, &grounds, "menuBar.text", TEXT);
        check.color(bar.get("highlightText"), "menuBar.highlightText");
    }

    if let Some(tabs) = at(&["window", "tabs"])
        .filter(|tabs| tabs.is_object() && tabs.get("enabled") != Some(&Value::Bool(false)))
    {
        one_of(
            &mut check,
            tabs.get("position"),
            "window.tabs.position",
            &["bottom", "top"],
        );
        check.surface(tabs.get("surface"), 0);
        check.surface(tabs.get("selected"), 0);
        let fallback = vec![chrome.or(card).unwrap_or(page)];
        let bar = tones(tabs.get("surface"), page).unwrap_or(fallback);
        let mid = blended(
            middle(&surface_ground(tabs.get("surface"))).unwrap_or(page),
            page,
        );
        let own = check
            .color(tabs.get("text"), "window.tabs.text")
            .or(muted)
            .unwrap_or(text);
        check.readable(own, &bar, "window.tabs.text", TEXT);
        let own = check
            .color(tabs.get("selectedText"), "window.tabs.selectedText")
            .unwrap_or(accent);
        let under = tones(tabs.get("selected"), mid).unwrap_or(bar);
        check.readable(own, &under, "window.tabs.selectedText", MARK);
    }

    let window = |key: &str| at(&["window", key]);
    let controls = |key: &str| at(&["controls", key]);
    let cards = |key: &str| at(&["cards", key]);
    for surface in [window("topBar"), window("sideBar"), window("statusBar")] {
        check.surface(surface, 0);
    }
    for key in [
        "button",
        "primaryButton",
        "chip",
        "chipSelected",
        "field",
        "navSelected",
    ] {
        check.surface(controls(key), 0);
    }
    for key in ["video", "panel", "durationBadge"] {
        check.surface(cards(key), 0);
    }

    // The words on each surface.
    check.text_on(
        window("topBarText"),
        Some(text),
        window("topBar"),
        page,
        "window.topBarText",
        MARK,
    );
    check.text_on(
        window("statusBarText"),
        Some(muted.unwrap_or(text)),
        window("statusBar"),
        page,
        "window.statusBarText",
        TEXT,
    );
    check.text_on(
        controls("buttonText"),
        Some(text),
        controls("button"),
        page,
        "controls.buttonText",
        TEXT,
    );
    let primary = check.color(controls("primaryButtonText"), "controls.primaryButtonText");
    if let (Some(own), Some(grounds)) = (
        primary.or(on_accent),
        tones(controls("primaryButton"), page),
    ) {
        check.readable(own, &grounds, "controls.primaryButtonText", TEXT);
    }
    if let Some(own) = check.color(controls("chipText"), "controls.chipText") {
        let solid = middle(&surface_ground(controls("chip"))).is_some_and(|c| c.a > 0.0);
        let grounds = if solid {
            tones(controls("chip"), page).unwrap_or_else(|| vec![page])
        } else {
            vec![page]
        };
        check.readable(own, &grounds, "controls.chipText", TEXT);
    }
    check.text_on(
        controls("chipSelectedText"),
        None,
        controls("chipSelected"),
        page,
        "controls.chipSelectedText",
        TEXT,
    );
    check.text_on(
        controls("navSelectedText"),
        Some(text),
        controls("navSelected"),
        page,
        "controls.navSelectedText",
        TEXT,
    );
    check.text_on(
        controls("navText"),
        Some(muted.unwrap_or(text)),
        window("sideBar"),
        page,
        "controls.navText",
        TEXT,
    );
    check.text_on(
        cards("durationText"),
        Some(WHITE),
        cards("durationBadge"),
        page,
        "cards.durationText",
        TEXT,
    );

    // A card keeps the skin's text colour in every state.
    if let Some(card) = cards("video").filter(|card| card.is_object()) {
        for state in ["hover", "pressed", "focused"] {
            let Some(grounds) = tones(card.get(state), page) else {
                continue;
            };
            let ratio = worst(text, &grounds);
            if ratio < TEXT {
                check.warn(format!(
                    "cards.video.{state}: colors.text is {ratio:.1}:1 on it, needs 4.5:1; give \"{state}\" a \"fill\" of its own (in overrides.dark too)"
                ));
            }
        }
    }

    // Lists lie on the background under a veil of the page colour: where
    // it is plain colour, the text must read there too.
    // The veil is what Lumtub makes of it: as much as the text needs.
    let texts: Vec<Color> = [Some(text), muted].into_iter().flatten().collect();
    let veil = reading_veil(side, page, &texts);
    let under: Vec<Color> = background
        .map(|paint| match paint {
            Value::Array(layers) => layers.last().map(ground).unwrap_or_default(),
            paint => ground(paint),
        })
        .unwrap_or_default()
        .into_iter()
        .map(|c| blended(Color { a: veil, ..page }, blended(c, page)))
        .collect();
    check.readable(text, &under, "colors.text on window.background", TEXT);
    check.clear_on_dark(
        text,
        &under,
        "colors.text on window.background",
        TEXT_ON_DARK,
    );
    if let Some(muted) = muted {
        check.readable(muted, &under, "colors.muted on window.background", TEXT);
        check.clear_on_dark(
            muted,
            &under,
            "colors.muted on window.background",
            MUTED_ON_DARK,
        );
    }

    one_of(
        &mut check,
        controls("press"),
        "controls.press",
        &["wash", "ripple", "glow"],
    );
    one_of(
        &mut check,
        at(&["icons", "effect"]),
        "icons.effect",
        &["none", "emboss", "engrave", "gel", "glow"],
    );
    check.color(at(&["icons", "glow"]), "icons.glow");
    one_of(
        &mut check,
        at(&["player", "deck", "shape"]),
        "player.deck.shape",
        &DECKS,
    );
    check.warnings
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn has(warnings: &[String], start: &str) -> bool {
        warnings.iter().any(|warning| warning.starts_with(start))
    }

    #[test]
    fn a_plain_skin_passes() {
        let side = json!({
            "brightness": "light",
            "colors": {"page": "#ffffff", "text": "#111111", "accent": "#0a6e53"},
            "controls": {"button": {"fill": "#eeeeee"}, "buttonText": "#111111"}
        });
        assert_eq!(warnings(&side), Vec::<String>::new());
    }

    #[test]
    fn a_colour_that_is_no_colour_is_named_with_its_place() {
        let side = json!({"colors": {"page": "white", "border": 3}});
        let found = warnings(&side);
        assert!(
            has(&found, "colors.page: \"white\" is not a colour"),
            "{found:?}"
        );
        assert!(
            has(&found, "colors.border: \"3\" is not a colour"),
            "{found:?}"
        );
    }

    #[test]
    fn faint_text_is_told_what_is_drawn_instead() {
        let side = json!({
            "colors": {"page": "#ffffff", "text": "#dddddd"},
            "controls": {"button": "#202020", "buttonText": "#303030"}
        });
        let found = warnings(&side);
        assert!(
            found.contains(&"colors.text: 1.4:1 against its background, needs 4.5:1".to_owned()),
            "{found:?}"
        );
        assert!(has(&found, "controls.buttonText: 1."), "{found:?}");
    }

    #[test]
    fn mid_tones_on_dark_need_more_than_the_ratio() {
        let side = |muted: &str| {
            json!({
                "brightness": "dark",
                "colors": {"page": "#1e1e1e", "card": "#0f0f0f", "text": "#d7d7d7", "muted": muted}
            })
        };
        assert_eq!(
            warnings(&side("#999999")),
            ["colors.muted: Lc 45 (APCA) on a dark background, needs 50"]
        );
        assert_eq!(warnings(&side("#b6b6b6")), Vec::<String>::new());
    }

    #[test]
    fn a_gradient_must_read_at_both_ends() {
        let side = json!({
            "colors": {"page": "#ffffff", "text": "#111111"},
            "cards": {"video": {"fill": "#ffffff", "pressed": {"fill": {"linear": {"colors": ["#ffffff", "#000000"]}}}}}
        });
        assert!(has(
            &warnings(&side),
            "cards.video.pressed: colors.text is 1."
        ));
    }

    #[test]
    fn paints_say_what_they_lack() {
        let side = json!({
            "window": {
                "background": [
                    {"linear": {"colors": ["#000000"]}},
                    {"linear": {"colors": ["#000000", "#111111", "#222222"], "stops": [0, 1]}},
                    {"image": "../other.png", "focus": [2, 0]},
                    {"pattern": {"type": "tartan", "color": "#000000"}},
                    {"glow": true},
                    7
                ],
                "decorations": [{"type": "scene", "scene": "moon"}, {"type": "confetti"}],
                "tabs": {"position": "left"}
            },
            "controls": {"press": "bounce", "button": {"bevel": {"light": "#ffffff"}}, "chip": 4},
            "icons": {"effect": "neon"},
            "player": {"deck": {"shape": "cube"}}
        });
        let found = warnings(&side);
        for start in [
            "linear needs at least two colours",
            "a gradient has 2 stops for 3 colours",
            "image \"../other.png\" must be a file inside the skin folder",
            "image focus must be [x, y]",
            "pattern needs a type (lines,",
            "paint: use \"linear\"",
            "paint: expected a colour or an object, got 7",
            "scene \"moon\" is unknown (meadow,",
            "decoration type \"confetti\" is unknown",
            "window.tabs.position \"left\" is unknown (bottom, top)",
            "controls.press \"bounce\" is unknown (wash, ripple, glow)",
            "bevel needs \"light\" and \"dark\" colours",
            "surface: expected an object, got 4",
            "icons.effect \"neon\" is unknown",
            "player.deck.shape \"cube\" is unknown",
        ] {
            assert!(has(&found, start), "missing {start:?} in {found:?}");
        }
    }

    #[test]
    fn the_list_has_an_end() {
        let layers: Vec<Value> = (0..200)
            .map(|n| json!({"image": format!("../{n}.png")}))
            .collect();
        let surfaces: serde_json::Map<String, Value> = ["button", "primaryButton", "chip", "chipSelected", "field", "navSelected"]
            .iter()
            .map(|key| ((*key).to_owned(), json!({"fill": layers[..8].iter().enumerate().map(|(i, _)| json!({"image": format!("../{key}{i}.png")})).collect::<Vec<_>>()})))
            .collect();
        let side = json!({"window": {"background": layers}, "controls": surfaces, "cards": {"video": {"fill": (0..8).map(|n| json!(format!("no{n}"))).collect::<Vec<_>>() , "hover": {"fill": (0..8).map(|n| json!(format!("nope{n}"))).collect::<Vec<_>>()}}, "panel": {"fill": (0..8).map(|n| json!(format!("never{n}"))).collect::<Vec<_>>()}}});
        assert_eq!(warnings(&side).len(), MAX_WARNINGS);
    }

    #[test]
    fn the_skins_that_come_with_lumtub_pass() {
        let skins = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../skins");
        let mut checked = 0;
        for entry in fs::read_dir(skins).unwrap().flatten() {
            let file = entry.path().join("skin.jsonc");
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let skin = lumtub_settings::skin_tsx::read(&text).unwrap();
            for device in ["desktop", "mobile", "tablet", "tv"] {
                for mode in ["light", "dark"] {
                    let side = lumtub_settings::skin_tsx::side(&skin, device, mode);
                    let found = warnings(&side);
                    assert!(
                        found.is_empty(),
                        "{} ({device}, {mode}): {found:?}",
                        file.display()
                    );
                }
            }
            checked += 1;
        }
        assert!(checked > 30, "only {checked} skins found");
    }
}
