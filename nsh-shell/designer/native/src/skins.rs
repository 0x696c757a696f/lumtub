//! The one skin the designer has open: its text as the page last gave it,
//! the pictures of its folder, and the kind of device it is shown for. Every
//! drawing is the app's (`skin_paint`, `skin_scene`, `skin_theme`,
//! `skin_parts`, `skin_player`).

use std::borrow::Cow;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

use nsh_core::prelude::*;
use serde_json::Value;

use crate::skin_parts::{self, SkinLogo, SkinPicture, SurfaceEdges};
use crate::{
    design, fonts, skin_check, skin_paint, skin_player, skin_scene, skin_theme, skin_tsx, warm,
};

/// The largest skin file, as the app takes (`MAX_SKIN_FILE`).
/// The check's lines shown at most.
const MAX_WARNINGS: usize = 64;
const MAX_SKIN_FILE: usize = 1 << 20;
/// The largest picture, as the app takes (`MAX_PICTURE`).
const MAX_PICTURE: usize = 16 << 20;
/// How many pictures and bytes of them are kept; the first given stay.
const MAX_PICTURES: usize = 64;
const MAX_PICTURE_BYTES: usize = 64 << 20;

#[derive(Default)]
struct Open {
    source: String,
    skin: Option<Value>,
    pictures: Vec<(String, Vec<u8>)>,
    /// The side drawn last, by appearance and device: every box of the
    /// preview asks for its surface.
    side: Option<(bool, u8, Value)>,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static DEVICE: AtomicU8 = AtomicU8::new(0);

const DEVICES: [&str; 4] = ["desktop", "mobile", "tablet", "tv"];

/// The kind of device the skin is drawn for (its `overrides`).
pub(crate) fn device() -> &'static str {
    DEVICES[usize::from(DEVICE.load(Ordering::Relaxed)) % DEVICES.len()]
}

fn with<T>(f: impl FnOnce(&mut Open) -> T) -> T {
    let mut open = OPEN.lock().expect("lock poisoned by a panic");
    f(open.get_or_insert_with(Open::default))
}

/// The side of the open skin for `dark` in the device's layout: a skin
/// with one side has only that.
fn side_of(dark: bool) -> Option<Value> {
    with(|open| {
        let device_now = DEVICE.load(Ordering::Relaxed);
        if let Some((kept_dark, kept_device, side)) = &open.side
            && *kept_dark == dark
            && *kept_device == device_now
        {
            return Some(side.clone());
        }
        let skin = open.skin.as_ref()?;
        // A skin that names no brightness is a light one.
        let mode = match skin.get("brightness").and_then(Value::as_str) {
            Some("dark") => "dark",
            Some("auto") if dark => "dark",
            _ => "light",
        };
        let side = skin_tsx::side(skin, device(), mode);
        open.side = Some((dark, device_now, side.clone()));
        Some(side)
    })
}

/// A picture of the open skin's folder, by its file name.
fn picture(name: &str) -> Option<Cow<'static, [u8]>> {
    with(|open| {
        open.pictures
            .iter()
            .find(|(file, _)| file == name)
            .map(|(_, bytes)| Cow::Owned(bytes.clone()))
    })
}

fn text_in(skin: &Value, key: &str) -> String {
    skin.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect()
}

/// What the page shows of the open skin beside its drawing.
#[derive(Debug, Clone, JsObject)]
pub struct SkinFacts {
    pub id: String,
    pub name: String,
    pub description: String,
    /// "both" for a skin that follows the theme mode, else "light" or "dark".
    pub sides: String,
    /// The files the skin names and the page was not given: pictures and fonts.
    pub missing: Vec<String>,
    /// The skin's own font faces, as `family` then `file`, in pairs.
    pub fonts: Vec<String>,
}

include!(concat!(env!("OUT_DIR"), "/built_in.rs"));

/// A row of the Design panel: a colour, a number or a switch.
#[derive(Debug, Clone, JsObject)]
pub struct DesignRow {
    pub section: String,
    pub label: String,
    /// What a change of this row names it by.
    pub index: u32,
    /// "color", "number" or "switch".
    pub kind: String,
    /// The colour shown, "" when the skin leaves it to Lumtub.
    pub color: String,
    /// The surface is a gradient, a picture or layers.
    pub rich: bool,
    pub number: f64,
    pub min: f64,
    pub max: f64,
    pub on: bool,
}

/// The open skin's file written anew after `change`, without its comments.
fn rewritten(change: impl FnOnce(&Value) -> Option<Value>) -> Result<String, String> {
    with(|open| {
        let skin = open.skin.as_ref().ok_or("no skin is open")?;
        let changed = change(skin).ok_or("this is not a change the field takes")?;
        serde_json::to_string_pretty(&changed).map_err(|e| e.to_string())
    })
}

/// A skin that comes with Lumtub, for the "Start from" list.
#[derive(Debug, Clone, JsObject)]
pub struct BuiltIn {
    pub id: String,
    pub name: String,
    /// A colour scheme keeps Lumtub's own shapes.
    pub scheme: bool,
}

/// The file names in `value` under the key `image`, at any depth.
fn images(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                match inner {
                    Value::String(name) if key == "image" => {
                        if !out.contains(name) {
                            out.push(name.clone());
                        }
                    }
                    _ => images(inner, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| images(item, out)),
        _ => {}
    }
}

/// The skin designer's one skin.
#[module]
pub struct Skins;

#[module]
impl Skins {
    /// The skins that come with Lumtub, in the app's order.
    pub fn built_in() -> Vec<BuiltIn> {
        BUILT_IN
            .iter()
            .map(|(id, name, scheme)| BuiltIn {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
                scheme: *scheme,
            })
            .collect()
    }

    /// Opens skin.jsonc `text` in place of the skin shown; the pictures
    /// given before stay. Rejects with what is wrong when it cannot be
    /// read, and the skin shown before stays.
    pub fn open(text: String) -> Result<SkinFacts, String> {
        if text.len() > MAX_SKIN_FILE {
            return Err("skin.jsonc is larger than 1 MB".into());
        }
        let skin = skin_tsx::read(&text)?;
        let sides = match skin.get("brightness").and_then(Value::as_str) {
            Some("auto") => "both",
            Some("dark") => "dark",
            _ => "light",
        };
        let mut named = Vec::new();
        images(&skin, &mut named);
        let mut faces = Vec::new();
        if let Some(Value::Object(files)) = skin.get("fonts") {
            for (family, file) in files.iter().take(8) {
                if let Some(file) = file.as_str() {
                    faces.push(family.chars().take(64).collect());
                    faces.push(file.chars().take(200).collect());
                    named.push(file.to_owned());
                }
            }
        }
        let facts = SkinFacts {
            id: text_in(&skin, "id"),
            name: text_in(&skin, "name"),
            description: text_in(&skin, "description"),
            sides: sides.to_owned(),
            missing: Vec::new(),
            fonts: faces,
        };
        Ok(with(|open| {
            let missing = named
                .into_iter()
                .filter(|name| !open.pictures.iter().any(|(file, _)| file == name))
                .take(32)
                .collect();
            open.source = text;
            open.skin = Some(skin);
            open.side = None;
            SkinFacts { missing, ..facts }
        }))
    }

    /// The text of the skin shown.
    pub fn source() -> String {
        with(|open| open.source.clone())
    }

    /// Keeps file `name` of the skin's folder (a picture or a font).
    /// False when it is too large or too many are kept already.
    pub fn keep_file(name: String, bytes: Vec<u8>) -> bool {
        if bytes.len() > MAX_PICTURE || name.is_empty() || name.len() > 200 {
            return false;
        }
        with(|open| {
            open.pictures.retain(|(file, _)| *file != name);
            let held: usize = open.pictures.iter().map(|(_, b)| b.len()).sum();
            if open.pictures.len() >= MAX_PICTURES || held + bytes.len() > MAX_PICTURE_BYTES {
                return false;
            }
            open.pictures.push((name, bytes));
            open.side = None;
            true
        })
    }

    /// Forgets the files kept, as before another skin's folder is read.
    pub fn forget_files() {
        with(|open| {
            open.pictures.clear();
            open.side = None;
        });
    }

    /// File `name` of the skin's folder as a `data:` address, "" when the
    /// page was not given it: a font the page registers.
    pub fn file_url(name: String) -> String {
        picture(&name)
            .map(|bytes| skin_paint::data_url(&bytes))
            .unwrap_or_default()
    }

    /// Draws the skin for `device`: "desktop", "mobile", "tablet" or "tv".
    pub fn set_device(device: String) {
        let at = DEVICES.iter().position(|d| *d == device).unwrap_or(0);
        DEVICE.store(u8::try_from(at).unwrap_or(0), Ordering::Relaxed);
    }

    /// The skin shown as a theme for `setTheme`, as JSON text.
    pub fn theme() -> Result<String, String> {
        let source = with(|open| open.source.clone());
        skin_theme::theme(
            &source,
            fonts::AUTO,
            "en",
            &fonts::Downloaded,
            warm::warmth(),
            false,
        )
        .map(|theme| theme.to_string())
    }

    /// The fill of `part` for a box `width` × `height` points, as an SVG
    /// document; "" when the skin fills nothing there (`Skins.surface` in
    /// the app, which names the parts).
    pub fn surface(part: String, dark: bool, width: f64, height: f64) -> String {
        side_of(dark)
            .and_then(|side| skin_paint::surface(&side, &part))
            .and_then(|s| skin_paint::svg(&s, width, height, false, warm::warmth(), &picture))
            .unwrap_or_default()
    }

    /// The pictures laid under `part`'s fill, bottom first.
    pub fn pictures(part: String, dark: bool) -> Vec<SkinPicture> {
        side_of(dark)
            .map(|side| skin_parts::pictures(&side, &part, &picture))
            .unwrap_or_default()
    }

    /// The skin's ornaments over a window `width` × `height` points, those
    /// over the content (`above`) or under it, as an SVG document.
    pub fn decorations(dark: bool, width: f64, height: f64, above: bool) -> String {
        side_of(dark)
            .and_then(|side| skin_scene::decorations(&side, width, height, above, warm::warmth()))
            .unwrap_or_default()
    }

    /// The skin's logo; none for a skin that keeps the app's.
    pub fn logo(dark: bool) -> Option<SkinLogo> {
        skin_parts::logo(&side_of(dark)?, warm::warmth())
    }

    /// Whether the skin draws its own look for `part` in `state`.
    pub fn has_state(part: String, state: String, dark: bool) -> bool {
        side_of(dark).is_some_and(|side| skin_paint::has_state(&side, &part, &state))
    }

    /// What the skin puts under the picture on the watch page.
    pub fn player(dark: bool) -> Option<skin_player::SkinPlayer> {
        skin_player::player(&side_of(dark)?, warm::warmth())
    }

    /// A picture of the skin's deck or display, as an SVG document
    /// (`Skins.playerPicture` in the app, which names the parts).
    pub fn player_picture(part: String, dark: bool, width: f64) -> String {
        side_of(dark)
            .and_then(|side| skin_parts::player_picture(&side, &part, width, warm::warmth()))
            .unwrap_or_default()
    }

    /// The shadows, border and radius of `part`.
    pub fn edges(part: String, dark: bool) -> Option<SurfaceEdges> {
        skin_parts::edges(&side_of(dark)?, &part, warm::warmth())
    }

    /// What the check says of the open skin: what is wrong on a kind of
    /// device and a side, such as "Phone, dark: ...".
    pub fn warnings() -> Vec<String> {
        const KINDS: [(&str, &str); 4] = [
            ("desktop", "Desktop"),
            ("tablet", "Tablet"),
            ("mobile", "Phone"),
            ("tv", "TV"),
        ];
        with(|open| {
            let Some(skin) = open.skin.as_ref() else {
                return Vec::new();
            };
            let modes: &[&str] = match skin.get("brightness").and_then(Value::as_str) {
                Some("auto") => &["light", "dark"],
                Some("dark") => &["dark"],
                _ => &["light"],
            };
            // A warning is said once, with the devices and sides it is
            // true of unless that is all of them.
            let mut lines: Vec<(String, Vec<String>)> = Vec::new();
            for (device, label) in KINDS {
                for mode in modes {
                    let place = if modes.len() > 1 {
                        format!("{label}, {mode}")
                    } else {
                        label.to_owned()
                    };
                    let side = skin_tsx::side(skin, device, mode);
                    for warning in skin_check::warnings(&side) {
                        let at = lines.iter().position(|(text, _)| *text == warning);
                        match at {
                            Some(at) => lines[at].1.push(place.clone()),
                            None if lines.len() < MAX_WARNINGS => {
                                lines.push((warning, vec![place.clone()]));
                            }
                            None => {}
                        }
                    }
                }
            }
            let everywhere = KINDS.len() * modes.len();
            lines
                .into_iter()
                .map(|(warning, places)| {
                    if places.len() == everywhere {
                        warning
                    } else {
                        format!("{}: {warning}", places.join("; "))
                    }
                })
                .collect()
        })
    }

    /// The Design panel's rows for the side looked at.
    pub fn design(dark: bool) -> Vec<DesignRow> {
        with(|open| {
            let Some(skin) = open.skin.as_ref() else {
                return Vec::new();
            };
            design::rows(skin, dark)
                .into_iter()
                .map(|row| DesignRow {
                    section: row.section.to_owned(),
                    label: row.label.to_owned(),
                    index: u32::try_from(row.index).unwrap_or(u32::MAX),
                    kind: row.kind.to_owned(),
                    color: row.color,
                    rich: row.rich,
                    number: row.number,
                    min: row.min,
                    max: row.max,
                    on: row.on,
                })
                .collect()
        })
    }

    /// The skin's file with a colour row set to `color` (`#rrggbb` or
    /// `#rrggbbaa`). Like every change here, the answer is the new text for
    /// the page to open; the skin shown stays until then.
    pub fn with_color(index: u32, color: String, dark: bool) -> Result<String, String> {
        rewritten(|skin| design::change(skin, index as usize, design::Change::Color(color), dark))
    }

    /// The skin's file with a number row set.
    pub fn with_number(index: u32, number: f64, dark: bool) -> Result<String, String> {
        rewritten(|skin| design::change(skin, index as usize, design::Change::Number(number), dark))
    }

    /// The skin's file with a switch row turned on or off.
    pub fn with_switch(index: u32, on: bool, dark: bool) -> Result<String, String> {
        rewritten(|skin| design::change(skin, index as usize, design::Change::Switch(on), dark))
    }

    /// The skin's file with a row left to what Lumtub draws by itself.
    pub fn without(index: u32, dark: bool) -> Result<String, String> {
        rewritten(|skin| design::change(skin, index as usize, design::Change::Leave, dark))
    }

    /// The skin's file with its `name`, `description` or `brightness`
    /// ("light", "dark" or "auto") changed.
    pub fn described(key: String, text: String) -> Result<String, String> {
        if text.len() > 2000 {
            return Err("the text is too long".into());
        }
        rewritten(|skin| design::describe(skin, &key, &text))
    }
}
