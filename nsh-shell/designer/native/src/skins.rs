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
use crate::{fonts, skin_edit, skin_paint, skin_player, skin_scene, skin_theme, skin_tsx, warm};

/// The largest skin file, as the app takes (`MAX_SKIN_FILE`).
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
        let mode = match skin.get("brightness").and_then(Value::as_str) {
            Some("light") => "light",
            Some("dark") => "dark",
            _ if dark => "dark",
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
    /// Opens skin.jsonc `text` in place of the skin shown; the pictures
    /// given before stay. Rejects with what is wrong when it cannot be
    /// read, and the skin shown before stays.
    pub fn open(text: String) -> Result<SkinFacts, String> {
        if text.len() > MAX_SKIN_FILE {
            return Err("skin.jsonc is larger than 1 MB".into());
        }
        let skin = skin_tsx::read(&text)?;
        let sides = match skin.get("brightness").and_then(Value::as_str) {
            Some("light") => "light",
            Some("dark") => "dark",
            _ => "both",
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
            .map(|bytes| skin_paint::data_url(&name, &bytes))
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

    /// What the skin's file says at `path` (`colors.page`,
    /// `window.titleBar.surface`) on the side looked at, as JSON text;
    /// "null" when it says nothing there.
    pub fn field(path: String, dark: bool) -> String {
        with(|open| {
            open.skin
                .as_ref()
                .and_then(|skin| skin_edit::get(skin, &path, dark))
                .map_or_else(|| "null".into(), Value::to_string)
        })
    }

    /// The colour the paint or surface at `path` shows first, "" for none.
    pub fn first_color(path: String, dark: bool) -> String {
        with(|open| {
            open.skin
                .as_ref()
                .and_then(|skin| skin_edit::get(skin, &path, dark))
                .and_then(skin_edit::first_color)
                .unwrap_or_default()
                .to_owned()
        })
    }

    /// Whether the surface at `path` is more than one plain colour: a
    /// gradient, a picture or layers, which a colour field would flatten.
    pub fn is_rich(path: String, dark: bool) -> bool {
        with(|open| {
            open.skin
                .as_ref()
                .and_then(|skin| skin_edit::get(skin, &path, dark))
                .is_some_and(skin_edit::is_rich)
        })
    }

    /// The skin's file with `path` set to `value` (JSON text; `null` takes
    /// it out) on the side looked at, written anew without its comments.
    /// The skin shown stays until the page opens the answer.
    pub fn edited(path: String, value: String, dark: bool) -> Result<String, String> {
        if value.len() > MAX_SKIN_FILE {
            return Err("the value is too large".into());
        }
        let value: Value = serde_json::from_str(&value).map_err(|e| e.to_string())?;
        with(|open| {
            let skin = open.skin.as_ref().ok_or("no skin is open")?;
            let changed = skin_edit::set(skin, &path, value, dark)
                .ok_or_else(|| format!("{path} is not a place in a skin"))?;
            serde_json::to_string_pretty(&changed).map_err(|e| e.to_string())
        })
    }
}
