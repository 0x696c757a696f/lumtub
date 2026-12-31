//! The Design panel's fields: what each is called, where it lives in the
//! skin's file, and what the skin says there now. The page only draws the
//! rows and sends back what the visitor chose.

use serde_json::{Map, Value, json};

use crate::skin_edit;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One colour.
    Color,
    /// A surface: a colour here sets its fill and keeps the rest of it.
    Surface,
    /// A number between two ends, with what Lumtub uses when it is left out.
    Number(f64, f64, f64),
    /// A part of the window that is there or not.
    Part,
    /// True, or left out.
    Flag,
}

/// When a field is shown: always, or while another place holds an object
/// or holds anything.
#[derive(Clone, Copy)]
enum Shown {
    Always,
    WithObject(&'static str),
    With(&'static str),
}

struct Field {
    section: &'static str,
    label: &'static str,
    path: &'static str,
    kind: Kind,
    shown: Shown,
}

const fn field(
    section: &'static str,
    label: &'static str,
    path: &'static str,
    kind: Kind,
) -> Field {
    Field {
        section,
        label,
        path,
        kind,
        shown: Shown::Always,
    }
}

const fn under(
    section: &'static str,
    label: &'static str,
    path: &'static str,
    kind: Kind,
    shown: Shown,
) -> Field {
    Field {
        section,
        label,
        path,
        kind,
        shown,
    }
}

const COLOURS: &str = "Colours";
const SHAPE: &str = "Shape";
const WINDOW: &str = "Window";
const CONTROLS: &str = "Controls";
const CARDS: &str = "Cards";

const TITLE_BAR: Shown = Shown::WithObject("window.titleBar");
const MENU_BAR: Shown = Shown::WithObject("window.menuBar");
const STATUS_BAR: Shown = Shown::With("window.statusBar");
const TABS: Shown = Shown::WithObject("window.tabs");

/// The Flutter designer's fields, in its order.
static FIELDS: &[Field] = &[
    field(COLOURS, "Page", "colors.page", Kind::Color),
    field(COLOURS, "Text", "colors.text", Kind::Color),
    field(COLOURS, "Secondary text", "colors.muted", Kind::Color),
    field(COLOURS, "Accent", "colors.accent", Kind::Color),
    field(COLOURS, "Text on accent", "colors.onAccent", Kind::Color),
    field(COLOURS, "Borders", "colors.border", Kind::Color),
    field(COLOURS, "Fields and menus", "colors.card", Kind::Color),
    field(COLOURS, "Chosen row", "colors.selected", Kind::Color),
    field(
        COLOURS,
        "Bars without a surface",
        "colors.chrome",
        Kind::Color,
    ),
    field(
        SHAPE,
        "Card corners",
        "shape.cardRadius",
        Kind::Number(0.0, 24.0, 8.0),
    ),
    field(
        SHAPE,
        "Control corners",
        "shape.controlRadius",
        Kind::Number(0.0, 24.0, 6.0),
    ),
    field(
        SHAPE,
        "Thumbnail corners",
        "shape.thumbnailRadius",
        Kind::Number(0.0, 24.0, 8.0),
    ),
    field(
        WINDOW,
        "Window background",
        "window.background",
        Kind::Surface,
    ),
    field(
        WINDOW,
        "Veil over the background",
        "window.veil",
        Kind::Number(0.0, 0.9, 0.0),
    ),
    field(
        WINDOW,
        "Glass (users can make parts clearer)",
        "window.glass",
        Kind::Flag,
    ),
    field(
        WINDOW,
        "Title bar (computers)",
        "window.titleBar",
        Kind::Part,
    ),
    under(
        WINDOW,
        "Title bar height",
        "window.titleBar.height",
        Kind::Number(20.0, 60.0, 30.0),
        TITLE_BAR,
    ),
    under(
        WINDOW,
        "Title bar",
        "window.titleBar.surface",
        Kind::Surface,
        TITLE_BAR,
    ),
    under(
        WINDOW,
        "Title bar text",
        "window.titleBar.text",
        Kind::Color,
        TITLE_BAR,
    ),
    field(WINDOW, "Menu bar (computers)", "window.menuBar", Kind::Part),
    under(
        WINDOW,
        "Menu bar height",
        "window.menuBar.height",
        Kind::Number(18.0, 40.0, 26.0),
        MENU_BAR,
    ),
    under(
        WINDOW,
        "Menu bar",
        "window.menuBar.surface",
        Kind::Surface,
        MENU_BAR,
    ),
    under(
        WINDOW,
        "Menu bar text",
        "window.menuBar.text",
        Kind::Color,
        MENU_BAR,
    ),
    under(
        WINDOW,
        "Drop-down menus",
        "window.menuBar.menu",
        Kind::Surface,
        MENU_BAR,
    ),
    field(WINDOW, "Search row", "window.topBar", Kind::Surface),
    field(WINDOW, "Search row text", "window.topBarText", Kind::Color),
    field(WINDOW, "Side rail", "window.sideBar", Kind::Surface),
    field(
        WINDOW,
        "Status bar (computers)",
        "window.statusBar",
        Kind::Part,
    ),
    under(
        WINDOW,
        "Status bar",
        "window.statusBar",
        Kind::Surface,
        STATUS_BAR,
    ),
    under(
        WINDOW,
        "Status bar text",
        "window.statusBarText",
        Kind::Color,
        STATUS_BAR,
    ),
    field(WINDOW, "Tabs (phones)", "window.tabs", Kind::Part),
    under(
        WINDOW,
        "Tab bar",
        "window.tabs.surface",
        Kind::Surface,
        TABS,
    ),
    under(
        WINDOW,
        "Chosen tab",
        "window.tabs.selected",
        Kind::Surface,
        TABS,
    ),
    under(WINDOW, "Tab text", "window.tabs.text", Kind::Color, TABS),
    under(
        WINDOW,
        "Chosen tab text",
        "window.tabs.selectedText",
        Kind::Color,
        TABS,
    ),
    field(CONTROLS, "Buttons", "controls.button", Kind::Surface),
    field(CONTROLS, "Button text", "controls.buttonText", Kind::Color),
    field(
        CONTROLS,
        "Main button",
        "controls.primaryButton",
        Kind::Surface,
    ),
    field(
        CONTROLS,
        "Main button text",
        "controls.primaryButtonText",
        Kind::Color,
    ),
    field(CONTROLS, "Chips", "controls.chip", Kind::Surface),
    field(CONTROLS, "Chip text", "controls.chipText", Kind::Color),
    field(
        CONTROLS,
        "Chosen chip",
        "controls.chipSelected",
        Kind::Surface,
    ),
    field(
        CONTROLS,
        "Chosen chip text",
        "controls.chipSelectedText",
        Kind::Color,
    ),
    field(CONTROLS, "Fields", "controls.field", Kind::Surface),
    field(
        CONTROLS,
        "Chosen rail item",
        "controls.navSelected",
        Kind::Surface,
    ),
    field(
        CONTROLS,
        "Chosen rail item text",
        "controls.navSelectedText",
        Kind::Color,
    ),
    field(CONTROLS, "Rail text", "controls.navText", Kind::Color),
    field(CARDS, "Video cards", "cards.video", Kind::Surface),
    field(
        CARDS,
        "Video cards, pointed at",
        "cards.video.hover",
        Kind::Surface,
    ),
    field(
        CARDS,
        "Video cards, pressed",
        "cards.video.pressed",
        Kind::Surface,
    ),
    field(
        CARDS,
        "Space inside cards",
        "cards.padding",
        Kind::Number(0.0, 24.0, 8.0),
    ),
    field(CARDS, "Panels and menus", "cards.panel", Kind::Surface),
    field(CARDS, "Length badge", "cards.durationBadge", Kind::Surface),
    field(CARDS, "Length text", "cards.durationText", Kind::Color),
];

/// A row of the Design panel as the skin stands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub section: &'static str,
    pub label: &'static str,
    /// The row's place in the list, which is what a change names.
    pub index: usize,
    /// "color", "number" or "switch".
    pub kind: &'static str,
    /// A colour row's colour, "" when the skin leaves it to Lumtub.
    pub color: String,
    /// Whether the surface is a gradient, a picture or layers.
    pub rich: bool,
    pub number: f64,
    pub min: f64,
    pub max: f64,
    pub on: bool,
}

fn part_on(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Object(map)) => map.get("enabled") != Some(&Value::Bool(false)),
        Some(_) => true,
        None => false,
    }
}

/// Whether the part at [path] is there on the side [get] reads; the dark
/// side's object may leave `enabled` to the light one.
fn part_shown<'a>(get: &impl Fn(&str) -> Option<&'a Value>, path: &str) -> bool {
    part_on(get(path)) && get(&format!("{path}.enabled")) != Some(&Value::Bool(false))
}

/// The rows to show for [skin] on the side looked at.
pub(crate) fn rows(skin: &Value, dark: bool) -> Vec<Row> {
    let get = |path: &str| skin_edit::get(skin, path, dark);
    FIELDS
        .iter()
        .enumerate()
        .filter(|(_, field)| match field.shown {
            Shown::Always => true,
            Shown::WithObject(path) => {
                get(path).is_some_and(Value::is_object) && part_shown(&get, path)
            }
            Shown::With(path) => part_shown(&get, path),
        })
        .map(|(index, field)| {
            let value = get(field.path);
            let mut row = Row {
                section: field.section,
                label: field.label,
                index,
                kind: "color",
                color: String::new(),
                rich: false,
                number: 0.0,
                min: 0.0,
                max: 0.0,
                on: false,
            };
            match field.kind {
                Kind::Color => {
                    row.color = value.and_then(Value::as_str).unwrap_or_default().to_owned();
                }
                Kind::Surface => {
                    row.color = value
                        .and_then(skin_edit::first_color)
                        .unwrap_or_default()
                        .to_owned();
                    row.rich = value.is_some_and(skin_edit::is_rich);
                }
                Kind::Number(min, max, fallback) => {
                    row.kind = "number";
                    row.number = value
                        .and_then(Value::as_f64)
                        .unwrap_or(fallback)
                        .clamp(min, max);
                    row.min = min;
                    row.max = max;
                }
                Kind::Part => {
                    row.kind = "switch";
                    row.on = part_shown(&get, field.path);
                }
                Kind::Flag => {
                    row.kind = "switch";
                    row.on = value.is_some_and(|v| v != &Value::Bool(false));
                }
            }
            row
        })
        .collect()
}

/// What a row is changed to.
pub(crate) enum Change {
    /// A colour as `#rrggbb` or `#rrggbbaa`.
    Color(String),
    Number(f64),
    Switch(bool),
    /// Back to what Lumtub draws by itself.
    Leave,
}

fn is_hex(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 6 | 8) && digits.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// [skin] with row [index] changed; None when the change does not fit the row.
pub(crate) fn change(skin: &Value, index: usize, change: Change, dark: bool) -> Option<Value> {
    let field = FIELDS.get(index)?;
    let set = |path: &str, value: Value| skin_edit::set(skin, path, value, dark);
    match (field.kind, change) {
        (_, Change::Leave) => set(field.path, Value::Null),
        (Kind::Color, Change::Color(color)) if is_hex(&color) => set(field.path, json!(color)),
        (Kind::Surface, Change::Color(color)) if is_hex(&color) => {
            let whole = skin_edit::get(skin, field.path, dark).is_some_and(Value::is_object);
            if whole {
                set(&format!("{}.fill", field.path), json!(color))
            } else {
                set(field.path, json!(color))
            }
        }
        (Kind::Number(min, max, _), Change::Number(number)) if number.is_finite() => {
            let rounded = (number.clamp(min, max) * 100.0).round() / 100.0;
            set(field.path, json!(rounded))
        }
        (Kind::Flag, Change::Switch(true)) => set(field.path, json!(true)),
        (Kind::Flag | Kind::Part, Change::Switch(false)) => {
            skin_edit::take_out(skin, field.path, dark)
        }
        (Kind::Part, Change::Switch(true)) => {
            // A part turned off by "enabled": false keeps its settings.
            if skin_edit::get(skin, field.path, dark).is_some_and(Value::is_object) {
                let enabled = format!("{}.enabled", field.path);
                let on = set(&enabled, Value::Null)?;
                let off = skin_edit::get(&on, &enabled, dark) == Some(&Value::Bool(false));
                return if off {
                    set(&enabled, json!(true))
                } else {
                    Some(on)
                };
            }
            let mut made = Map::new();
            // A status bar is a surface: it starts as the bars' colour.
            if field.path == "window.statusBar" {
                let fill = ["colors.chrome", "colors.page"]
                    .iter()
                    .find_map(|path| skin_edit::get(skin, path, dark))
                    .cloned()
                    .unwrap_or_else(|| json!("#eeeeee"));
                made.insert("fill".to_owned(), fill);
            }
            set(field.path, Value::Object(made))
        }
        _ => None,
    }
}

/// [skin] with its name, description or sides changed. These belong to the
/// whole skin, never to one side of it.
pub(crate) fn describe(skin: &Value, key: &str, text: &str) -> Option<Value> {
    let value = match key {
        "name" => json!(text),
        "description" if text.is_empty() => Value::Null,
        "description" => json!(text),
        "brightness" if matches!(text, "light" | "dark" | "auto") => json!(text),
        _ => return None,
    };
    skin_edit::set(skin, key, value, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(path: &str, kind: Kind) -> usize {
        FIELDS
            .iter()
            .position(|field| field.path == path && field.kind == kind)
            .unwrap()
    }

    fn row<'a>(rows: &'a [Row], label: &str) -> Option<&'a Row> {
        rows.iter().find(|row| row.label == label)
    }

    #[test]
    fn rows_say_what_the_skin_says() {
        let skin = json!({
            "colors": {"page": "#ffffff"},
            "shape": {"cardRadius": 40},
            "window": {"topBar": {"fill": {"linear": {"colors": ["#112233", "#445566"]}}}}
        });
        let rows = rows(&skin, false);
        assert_eq!(row(&rows, "Page").unwrap().color, "#ffffff");
        assert_eq!(row(&rows, "Text").unwrap().color, "");
        assert_eq!(row(&rows, "Card corners").unwrap().number, 24.0);
        assert_eq!(row(&rows, "Control corners").unwrap().number, 6.0);
        let bar = row(&rows, "Search row").unwrap();
        assert_eq!((bar.color.as_str(), bar.rich), ("#112233", true));
    }

    #[test]
    fn a_part_s_fields_come_with_the_part() {
        let skin = json!({"window": {}});
        assert!(row(&rows(&skin, false), "Title bar height").is_none());
        let on = change(
            &skin,
            index("window.titleBar", Kind::Part),
            Change::Switch(true),
            false,
        )
        .unwrap();
        let shown = rows(&on, false);
        assert!(row(&shown, "Title bar (computers)").unwrap().on);
        assert_eq!(row(&shown, "Title bar height").unwrap().number, 30.0);
        let off = change(
            &on,
            index("window.titleBar", Kind::Part),
            Change::Switch(false),
            false,
        )
        .unwrap();
        assert!(off["window"].get("titleBar").is_none());
    }

    #[test]
    fn a_part_that_is_not_enabled_hides_its_rows_and_keeps_its_settings() {
        let at = index("window.titleBar", Kind::Part);
        for dark in [false, true] {
            let skin = json!({"brightness": "auto",
                "window": {"titleBar": {"enabled": false, "height": 44}}});
            let shown = rows(&skin, dark);
            assert!(!row(&shown, "Title bar (computers)").unwrap().on);
            assert!(row(&shown, "Title bar height").is_none());
            let on = change(&skin, at, Change::Switch(true), dark).unwrap();
            let shown = rows(&on, dark);
            assert!(row(&shown, "Title bar (computers)").unwrap().on, "{dark}");
            assert_eq!(on["window"]["titleBar"]["height"], 44);
        }
    }

    #[test]
    fn the_dark_side_turns_off_what_the_light_one_has() {
        let skin = json!({"brightness": "auto",
            "window": {"glass": true, "titleBar": {"height": 30}}});
        for (path, kind, label) in [
            (
                "window.glass",
                Kind::Flag,
                "Glass (users can make parts clearer)",
            ),
            ("window.titleBar", Kind::Part, "Title bar (computers)"),
        ] {
            let off = change(&skin, index(path, kind), Change::Switch(false), true).unwrap();
            assert!(!row(&rows(&off, true), label).unwrap().on, "{path}");
            assert!(row(&rows(&off, false), label).unwrap().on, "{path}");
            let on = change(&off, index(path, kind), Change::Switch(true), true).unwrap();
            assert!(row(&rows(&on, true), label).unwrap().on, "{path}");
            let left = change(&off, index(path, kind), Change::Leave, true).unwrap();
            assert!(row(&rows(&left, true), label).unwrap().on, "{path}");
        }
    }

    #[test]
    fn a_new_status_bar_takes_the_bars_colour() {
        let skin = json!({"colors": {"page": "#fafafa", "chrome": "#dddddd"}});
        let on = change(
            &skin,
            index("window.statusBar", Kind::Part),
            Change::Switch(true),
            false,
        )
        .unwrap();
        assert_eq!(on["window"]["statusBar"], json!({"fill": "#dddddd"}));
    }

    #[test]
    fn a_colour_on_a_surface_keeps_the_rest_of_it() {
        let skin = json!({"controls": {"button": {"fill": "#111111", "border": "#222222"}}});
        let at = index("controls.button", Kind::Surface);
        let changed = change(&skin, at, Change::Color("#abcdef".into()), false).unwrap();
        assert_eq!(
            changed["controls"]["button"],
            json!({"fill": "#abcdef", "border": "#222222"})
        );
        let plain = change(&json!({}), at, Change::Color("#abcdef".into()), false).unwrap();
        assert_eq!(plain["controls"]["button"], "#abcdef");
    }

    #[test]
    fn what_does_not_fit_a_row_is_refused() {
        let skin = json!({});
        let page = index("colors.page", Kind::Color);
        assert!(change(&skin, page, Change::Color("red".into()), false).is_none());
        assert!(change(&skin, page, Change::Number(1.0), false).is_none());
        assert!(change(&skin, FIELDS.len(), Change::Leave, false).is_none());
        let veil = index("window.veil", Kind::Number(0.0, 0.9, 0.0));
        let changed = change(&skin, veil, Change::Number(7.0), false).unwrap();
        assert_eq!(changed["window"]["veil"], 0.9);
    }

    #[test]
    fn the_name_belongs_to_both_sides() {
        let skin = json!({"brightness": "auto", "name": "Old"});
        let named = describe(&skin, "name", "New").unwrap();
        assert_eq!(named["name"], "New");
        assert!(named.get("overrides").is_none());
        assert!(describe(&skin, "brightness", "sepia").is_none());
        assert!(describe(&skin, "id", "x").is_none());
    }
}
