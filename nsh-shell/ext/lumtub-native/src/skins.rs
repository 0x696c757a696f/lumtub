//! The repository's skins as NSH themes, switched while the app runs
//! (`setTheme`): the skin files are embedded at build time (`build.rs`) and
//! converted on request (`skin_theme.rs`), so a new skin needs no code.

use lumtub_settings::skin_tsx;
use nsh_core::prelude::*;
use serde_json::Value;

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::SystemTime;

use crate::skin_parts::{self, SkinLogo, SkinPicture, SurfaceEdges};
use crate::{font_packs, skin_paint, skin_theme};

/// The side of a skin read last, by skin and appearance: every box of a
/// page asks for its surface, and the skin file is read once.
static SIDE: Mutex<Option<(String, bool, Value)>> = Mutex::new(None);

fn side_of(id: &str, dark: bool) -> Option<Value> {
    // High contrast draws nothing of a skin.
    if crate::system_access::high_contrast() {
        return None;
    }
    let lock = || SIDE.lock().expect("lock poisoned by a panic");
    if let Some((kept_id, kept_dark, side)) = lock().as_ref()
        && kept_id == id
        && *kept_dark == dark
    {
        return Some(side.clone());
    }
    // Read without the lock: reading may read the user's skins again,
    // which forgets the side kept.
    let side = read_side(id, dark)?;
    *lock() = Some((id.to_owned(), dark, side.clone()));
    Some(side)
}

/// A font file of a user's skin as registered: the skin's id, its name for
/// the font, the file as it was (length and time) and the family.
struct SkinFont {
    id: String,
    name: String,
    version: String,
    family: String,
}

/// The fonts of the user's skins registered so far.
static FONTS: Mutex<Vec<SkinFont>> = Mutex::new(Vec::new());

/// The most font files a skin may name, the largest one read, and the most
/// kept in [FONTS] (the oldest leaves first).
const MAX_SKIN_FONTS: usize = 8;
const MAX_FONT: u64 = 20 << 20;
const MAX_KEPT_FONTS: usize = 64;

/// The fonts `skin` names as files inside [folder]: its name for each, the
/// file, and what changes when the file does.
fn font_files(skin: &Value, folder: &std::path::Path) -> Vec<(String, PathBuf, String)> {
    let Some(named) = skin.get("fonts").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Ok(root) = folder.canonicalize() else {
        return Vec::new();
    };
    named
        .iter()
        .take(MAX_SKIN_FONTS)
        .filter_map(|(name, file)| {
            let path = root.join(file.as_str()?).canonicalize().ok()?;
            let meta = std::fs::metadata(&path).ok()?;
            let inside = path.starts_with(&root) && meta.is_file() && meta.len() <= MAX_FONT;
            let version = format!(
                "{}\n{}\n{:?}",
                path.display(),
                meta.len(),
                meta.modified().ok()
            );
            inside.then(|| (name.clone(), path, version))
        })
        .collect()
}

/// Names the fonts `skin` (skin `id`, or one side of it) takes from files as
/// they were registered, in its overrides too.
fn name_fonts(skin: &mut Value, id: &str, fonts: &[SkinFont]) {
    for (group, keys) in [
        ("text", &["font", "displayFont", "monoFont"][..]),
        ("logo", &["font"][..]),
        ("player", &["lcdFont"][..]),
    ] {
        let Some(map) = skin.get_mut(group).and_then(Value::as_object_mut) else {
            continue;
        };
        for &key in keys {
            let Some(name) = map.get(key).and_then(Value::as_str) else {
                continue;
            };
            // The newest version of the file wins.
            if let Some(font) = fonts.iter().rev().find(|f| f.id == id && f.name == name) {
                map.insert(key.to_owned(), Value::String(font.family.clone()));
            }
        }
    }
    if let Some(overrides) = skin.get_mut("overrides").and_then(Value::as_object_mut) {
        for over in overrides.values_mut() {
            name_fonts(over, id, fonts);
        }
    }
}

/// [source], skin `id`'s file, with its own fonts named ([name_fonts]).
fn with_own_fonts(source: &str, id: &str, fonts: &[SkinFont]) -> Option<String> {
    let mut skin = skin_tsx::read(source).ok()?;
    name_fonts(&mut skin, id, fonts);
    Some(skin.to_string())
}

/// The light or the dark side of skin `id`, read anew.
fn read_side(id: &str, dark: bool) -> Option<Value> {
    let (mut side, dark) = own_side(id, dark)?;
    crate::accent::apply(&mut side, dark);
    Some(side)
}

/// The side of skin `id` for `dark` in the colours the skin gives itself,
/// and whether it is the dark one: a skin with one side has only that.
fn own_side(id: &str, dark: bool) -> Option<(Value, bool)> {
    let skin = skin_tsx::read(&source(id)?).ok()?;
    // A skin that names no brightness is a light one.
    let mode = match skin.get("brightness").and_then(Value::as_str) {
        Some("dark") => "dark",
        Some("auto") if dark => "dark",
        _ => "light",
    };
    let mut side = skin_tsx::side(&skin, device(), mode);
    name_fonts(
        &mut side,
        id,
        &FONTS.lock().expect("lock poisoned by a panic"),
    );
    Some((side, mode == "dark"))
}

/// The side of skin `id` when it has one only; none of a skin of both and
/// of one that cannot be read.
pub(crate) fn only_side(id: &str) -> Option<&'static str> {
    let skin = skin_tsx::read(&source(id)?).ok()?;
    match skin.get("brightness").and_then(Value::as_str) {
        Some("auto") => None,
        Some("dark") => Some("dark"),
        _ => Some("light"),
    }
}

/// A picture skin `id` keeps in its folder: a user's skin's from its
/// folder (any file inside it), a built-in one's from the app.
fn picture(id: &str, name: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(folder) = user_folder_of(id) {
        let root = folder.canonicalize().ok()?;
        let path = root.join(name).canonicalize().ok()?;
        if !path.starts_with(&root) {
            return None;
        }
        let size = std::fs::metadata(&path).ok()?.len();
        return (size <= MAX_PICTURE)
            .then(|| std::fs::read(path).ok())
            .flatten()
            .map(Cow::Owned);
    }
    let key = format!("{id}/{name}");
    SKIN_PICTURES
        .iter()
        .find(|(file, _)| *file == key)
        .map(|(_, bytes)| Cow::Borrowed(*bytes))
}

/// The largest picture a user's skin may bring, and its skin file.
const MAX_PICTURE: u64 = 16 << 20;
const MAX_SKIN_FILE: u64 = 1 << 20;

/// A skin in the user's skins folder (`<app data>/skins/<folder>`).
struct UserSkin {
    id: String,
    source: String,
    folder: PathBuf,
}

/// The user's skins as read last, the folders that could not be read
/// (with why), and when the folder last changed.
#[derive(Default)]
struct UserSkins {
    skins: Vec<UserSkin>,
    errors: Vec<(String, String)>,
    stamp: Option<SystemTime>,
    revision: u64,
}

static USER: Mutex<Option<UserSkins>> = Mutex::new(None);

/// `<app data>/skins`, where the user's own skins live (`SkinLibrary.folder`).
fn skins_folder() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("skins"))
}

/// The most files looked at for changes in the skins folder.
const MAX_STAMPED: usize = 2000;

/// The newest change in the skins folder: of any folder or file in it,
/// pictures in a skin's subfolders included.
fn folder_stamp(folder: &std::path::Path) -> Option<SystemTime> {
    let mut newest = std::fs::metadata(folder).ok()?.modified().ok()?;
    let mut left = MAX_STAMPED;
    let mut folders = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten().take(left) {
            left -= 1;
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if let Ok(t) = meta.modified() {
                newest = newest.max(t);
            }
            if meta.is_dir() && depth < 3 {
                folders.push((entry.path(), depth + 1));
            }
        }
    }
    Some(newest)
}

fn read_user(folder: &std::path::Path) -> UserSkins {
    let mut out = UserSkins::default();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return out;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let file = dir.join("skin.jsonc");
        let shown = dir.display().to_string();
        let source = match std::fs::metadata(&file) {
            Ok(m) if m.len() > MAX_SKIN_FILE => {
                out.errors
                    .push((shown, "skin.jsonc is larger than 1 MB".into()));
                continue;
            }
            Ok(_) => match std::fs::read_to_string(&file) {
                Ok(text) => text,
                Err(e) => {
                    out.errors.push((shown, e.to_string()));
                    continue;
                }
            },
            Err(_) => continue,
        };
        match skin_tsx::read(&source) {
            Ok(json) => {
                let folder_name = dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                let id = json
                    .get("id")
                    .and_then(Value::as_str)
                    .map_or(folder_name, str::to_owned);
                out.skins.push(UserSkin {
                    id,
                    source,
                    folder: dir,
                });
            }
            Err(e) => out.errors.push((shown, e)),
        }
    }
    out
}

/// Reads the user's skins again when the folder changed since; true when
/// they did.
fn refresh_user() -> bool {
    let Some(folder) = skins_folder() else {
        return false;
    };
    let stamp = folder_stamp(&folder);
    let mut kept = USER.lock().expect("lock poisoned by a panic");
    if let Some(user) = kept.as_ref()
        && user.stamp == stamp
    {
        return false;
    }
    let revision = kept.as_ref().map_or(0, |u| u.revision) + 1;
    let mut user = read_user(&folder);
    user.stamp = stamp;
    user.revision = revision;
    *kept = Some(user);
    drop(kept);
    forget_side();
    true
}

/// The device skins are drawn for, as an index into [`DEVICES`].
static DEVICE: AtomicU8 = AtomicU8::new(0);

/// The devices a skin's `overrides` name (`Skin.formFactor`).
const DEVICES: [&str; 4] = ["desktop", "mobile", "tablet", "tv"];

/// The short side from which a touch screen is a tablet's, in points
/// (`Device.tablet`).
const TABLET_FROM: f64 = 600.0;

/// The device whose `overrides` a skin's sides take (`Skin.formFactor`).
pub(crate) fn device() -> &'static str {
    DEVICES[usize::from(DEVICE.load(Ordering::Relaxed)) % DEVICES.len()]
}

/// Which of [`DEVICES`] this is (`Device.load`): a TV; else on a touch
/// system a tablet when the screen's short side is one's, or a phone;
/// else a desktop, however small its window.
fn device_of(touch: bool, tv: bool, short_side: f64) -> u8 {
    match (tv, touch) {
        (true, _) => 3,
        (false, false) => 0,
        (false, true) if short_side >= TABLET_FROM => 2,
        (false, true) => 1,
    }
}

/// Reads the side kept again at the next request, as the colours changed.
pub(crate) fn forget_side() {
    *SIDE.lock().expect("lock poisoned by a panic") = None;
}

fn with_user<T>(f: impl FnOnce(&UserSkins) -> T) -> T {
    let mut kept = USER.lock().expect("lock poisoned by a panic");
    if kept.is_none() {
        drop(kept);
        refresh_user();
        kept = USER.lock().expect("lock poisoned by a panic");
    }
    f(kept.as_ref().unwrap_or(&UserSkins::default()))
}

fn user_folder_of(id: &str) -> Option<PathBuf> {
    with_user(|u| {
        u.skins
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.folder.clone())
    })
}

include!(concat!(env!("OUT_DIR"), "/skins.rs"));

/// The biggest file taken by [Skins::import], a skin.jsonc or a zip; the
/// Skins page's file picker has the same cap (`SKIN_FILE_MAX`).
const MAX_IMPORT: usize = 32 << 20;

/// What a skin zip may unpack to: files, one file, all files.
const IMPORT_BUDGET: crate::zip::Budget = crate::zip::Budget {
    entries: 500,
    entry_bytes: 16 << 20,
    total_bytes: 64 << 20,
};

/// Whether [id] is a folder name a skin may have: plain characters, no
/// path.
fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The skin.jsonc nearest the top of [root], at most six folders down.
fn nearest_skin_file(root: &std::path::Path) -> Option<PathBuf> {
    let mut level = vec![root.to_path_buf()];
    for _ in 0..6 {
        let mut next = Vec::new();
        let mut found: Vec<PathBuf> = Vec::new();
        for dir in &level {
            let file = dir.join("skin.jsonc");
            if std::fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_file()) {
                found.push(file);
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                next.extend(
                    entries
                        .flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                        .map(|e| e.path()),
                );
            }
        }
        found.sort();
        if let Some(file) = found.into_iter().next() {
            return Some(file);
        }
        next.sort();
        level = next;
    }
    None
}

/// Puts the skin in [file] (a `skin.jsonc` or a zip of a skin's folder,
/// named [name]) in the skins folder (`SkinLibrary.importFile`); its id.
fn import_skin(file: &[u8], name: &str) -> Result<String, String> {
    let folder = skins_folder().ok_or("There is no skins folder")?;
    let done = import_into(&folder, file, name);
    if done.is_ok() {
        refresh_user();
    }
    done
}

/// [import_skin] into [folder].
fn import_into(folder: &std::path::Path, file: &[u8], name: &str) -> Result<String, String> {
    if file.len() > MAX_IMPORT {
        return Err("The file is too large".to_owned());
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    static STAGED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let staging = folder.join(format!(
        ".import-{}-{}",
        std::process::id(),
        STAGED.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&staging).map_err(|e| e.to_string())?;
    let done = (|| {
        let unpacked = staging.join("skin");
        std::fs::create_dir(&unpacked).map_err(|e| e.to_string())?;
        if name.to_lowercase().ends_with(".zip") {
            let archive = staging.join("skin.zip");
            std::fs::write(&archive, file).map_err(|e| e.to_string())?;
            crate::zip::extract(&archive, &unpacked, IMPORT_BUDGET)?;
        } else {
            std::fs::write(unpacked.join("skin.jsonc"), file).map_err(|e| e.to_string())?;
        }
        let found = nearest_skin_file(&unpacked).ok_or("No skin.jsonc in this file")?;
        let source = match std::fs::metadata(&found) {
            Ok(m) if m.len() > MAX_SKIN_FILE => {
                return Err("skin.jsonc is larger than 1 MB".to_owned());
            }
            _ => std::fs::read_to_string(&found).map_err(|e| e.to_string())?,
        };
        let json = skin_tsx::read(&source)?;
        let id = json
            .get("id")
            .and_then(Value::as_str)
            .ok_or("The skin has no id")?
            .to_owned();
        if !plain_id(&id) {
            return Err(format!("\"{id}\" is not a name a skin folder can have"));
        }
        if SKINS.iter().any(|(skin, _)| *skin == id) {
            return Err(format!("\"{id}\" is the name of a built-in skin"));
        }
        let from = found.parent().ok_or("No skin folder")?.to_path_buf();
        swap_in(&from, &folder.join(&id), &id)?;
        Ok(id)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    done
}

/// Moves [from] to [target]. The skin it replaces is set aside, not
/// deleted, until the new one is in place, and put back if that fails.
fn swap_in(from: &std::path::Path, target: &std::path::Path, id: &str) -> Result<(), String> {
    let old = target.with_file_name(format!("{id}.replaced-{}", std::process::id()));
    let replacing = target.exists();
    if replacing {
        std::fs::rename(target, &old).map_err(|e| e.to_string())?;
    }
    if let Err(error) = std::fs::rename(from, target) {
        if replacing {
            let _ = std::fs::rename(&old, target);
        }
        return Err(error.to_string());
    }
    if replacing {
        let _ = std::fs::remove_dir_all(&old);
    }
    Ok(())
}

/// The commented starting point for a skin of one's own.
const TEMPLATE: &str = include_str!("../../../../skins/template/skin.jsonc");

/// A skin on the Skins page (`SkinCard`).
#[derive(Debug, Clone, JsObject)]
pub struct SkinName {
    /// Its id, what `Skins.theme` takes.
    pub id: String,
    /// Its name in the language asked for (`nameIn`).
    pub name: String,
    /// What its author says of it, in that language (`descriptionIn`).
    pub description: String,
    /// "both" for a skin that follows the theme mode, else "light" or "dark".
    pub sides: String,
    /// One of Lumtub's colour schemes (`colorSchemeSkinIds`).
    pub scheme: bool,
    /// One of the user's own skins.
    pub own: bool,
}

/// A skin folder that could not be read: what `Skins.problems` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SkinProblem {
    /// The folder.
    pub name: String,
    pub text: String,
}

fn localized(json: &Value, key: &str, language: &str) -> Option<String> {
    let map = json.get(key)?;
    let base = language.split('-').next().unwrap_or(language);
    map.get(language)
        .or_else(|| map.get(base))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn entry(id: &str, json: &Value, language: &str, own: bool) -> SkinName {
    let text = |key: &str| {
        json.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let name = localized(json, "names", language).unwrap_or_else(|| {
        let plain = text("name");
        if plain.is_empty() {
            id.to_owned()
        } else {
            plain
        }
    });
    SkinName {
        id: id.to_owned(),
        name: name.chars().take(60).collect(),
        description: localized(json, "descriptions", language)
            .unwrap_or_else(|| text("description"))
            .chars()
            .take(300)
            .collect(),
        sides: match json.get("brightness").and_then(Value::as_str) {
            Some("auto") => "both",
            Some("dark") => "dark",
            _ => "light",
        }
        .to_owned(),
        scheme: !own && COLOR_SCHEME_IDS.contains(&id),
        own,
    }
}

/// The legacy look, the empty skin id (`legacyBars`): plain pages, a title
/// bar and a menu bar, in the colours of the Material 3 scheme (`accent.rs`),
/// which stand in for the placeholders here.
const LEGACY: &str = r##"{
  "lumtubSkin": 1,
  "id": "legacy",
  "name": "Legacy",
  "brightness": "auto",
  "legacy": true,
  "colors": {"page": "#fef7ff", "text": "#1d1b20", "accent": "#6750a4"},
  "overrides": {"dark": {"colors": {"page": "#141218", "text": "#e6e0e9", "accent": "#d0bcff"}}},
  "window": {
    "titleBar": {"height": 32, "surface": {"fill": ["#f3edf7"]}},
    "menuBar": {"height": 32}
  }
}"##;

/// The faces skin `id` names (skin.jsonc `text`).
pub(crate) fn fonts_of(id: &str) -> crate::fonts::SkinFonts {
    source(id)
        .and_then(|source| skin_tsx::read(&source).ok())
        .map(|skin| skin_theme::skin_fonts(&skin))
        .unwrap_or_default()
}

/// The skin the app is themed by while `id` is chosen: high contrast drops
/// it for the plain look (lib/ui/theme.dart).
fn worn(id: &str, high_contrast: bool) -> &str {
    if high_contrast { "" } else { id }
}

/// Skin `id`'s file: a user's skin wins over a built-in one of the same id.
fn source(id: &str) -> Option<Cow<'static, str>> {
    if id.is_empty() {
        return Some(Cow::Borrowed(LEGACY));
    }
    if let Some(own) = with_user(|u| {
        u.skins
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.source.clone())
    }) {
        return Some(Cow::Owned(own));
    }
    SKINS
        .iter()
        .find(|(skin, _)| *skin == id)
        .map(|(_, source)| Cow::Borrowed(*source))
}

/// Lumtub's skins.
#[module]
pub struct Skins;

fn preview_of(id: &str, dark: bool, width: f64, height: f64) -> String {
    if id.is_empty() {
        return skin_paint::legacy_preview(width, height);
    }
    own_side(id, dark)
        .and_then(|(side, dark)| {
            skin_paint::preview(&side, dark, width, height, &|name| picture(id, name))
        })
        .unwrap_or_default()
}

#[module]
impl Skins {
    /// Draws the skins for this device, with its `overrides`: a TV (`tv`),
    /// a phone or a tablet (`touch`, by the screen's `short_side` in
    /// points) or a desktop; the themes asked for after it follow.
    pub fn set_device(touch: bool, tv: bool, short_side: f64) {
        let device = device_of(touch, tv, short_side);
        if DEVICE.swap(device, Ordering::Relaxed) != device {
            forget_side();
        }
    }

    /// Every skin, names in `language`: the colour schemes and the other
    /// built-in skins in the order Settings shows them (those the order
    /// does not name after them, by name), then the user's own.
    pub fn list(language: String) -> Vec<SkinName> {
        let language: String = language.chars().take(35).collect();
        let order = |id: &str| {
            COLOR_SCHEME_IDS
                .iter()
                .chain(OTHER_SKIN_IDS)
                .position(|known| *known == id)
                .unwrap_or(usize::MAX)
        };
        let mut names: Vec<SkinName> = SKINS
            .iter()
            .filter_map(|(id, source)| {
                Some(entry(id, &skin_tsx::read(source).ok()?, &language, false))
            })
            .collect();
        names.sort_by(|a, b| {
            (order(&a.id), a.name.to_lowercase()).cmp(&(order(&b.id), b.name.to_lowercase()))
        });
        refresh_user();
        let own: Vec<SkinName> = with_user(|u| {
            u.skins
                .iter()
                .filter_map(|s| {
                    Some(entry(
                        &s.id,
                        &skin_tsx::read(&s.source).ok()?,
                        &language,
                        true,
                    ))
                })
                .collect()
        });
        names.retain(|n| !own.iter().any(|o| o.id == n.id));
        names.extend(own);
        names
    }

    /// Skin `id`'s name in `language` (`nameIn`); its id when no skin has it.
    pub fn name(id: String, language: String) -> String {
        let language: String = language.chars().take(35).collect();
        source(&id)
            .and_then(|s| skin_tsx::read(&s).ok())
            .map_or_else(
                || id.clone(),
                |json| entry(&id, &json, &language, false).name,
            )
    }

    /// The ids of the user's own skins, as read last.
    pub fn own() -> Vec<String> {
        with_user(|u| u.skins.iter().map(|s| s.id.clone()).collect())
    }

    /// The user's skins folder (`<app data>/skins`), made when missing; ""
    /// when there is none.
    pub fn folder() -> String {
        skins_folder()
            .filter(|f| std::fs::create_dir_all(f).is_ok())
            .map(|f| f.display().to_string())
            .unwrap_or_default()
    }

    /// Copies the commented template into a new folder `my-skin`
    /// (`my-skin-2`, …) of the skins folder, with that id; its folder.
    pub fn new_skin() -> Result<String, String> {
        let folder = skins_folder().ok_or("There is no skins folder.")?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut n = 1;
        let id = loop {
            let id = if n == 1 {
                "my-skin".to_owned()
            } else {
                format!("my-skin-{n}")
            };
            if !folder.join(&id).exists() {
                break id;
            }
            n += 1;
        };
        let dir = folder.join(&id);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let text = TEMPLATE.replacen(r#""id": "my-skin""#, &format!(r#""id": "{id}""#), 1);
        std::fs::write(dir.join("skin.jsonc"), text).map_err(|e| e.to_string())?;
        refresh_user();
        Ok(dir.display().to_string())
    }

    /// Adds the skin in `file`, a `skin.jsonc` or a zip of a skin's folder
    /// (by its `name`), to the skins folder; its id. A skin of the same id
    /// is replaced; a built-in one's id is refused.
    pub async fn import(file: Vec<u8>, name: String) -> Result<String, String> {
        lumtub_net::http::runtime()
            .spawn_blocking(move || import_skin(&file, &name))
            .await
            .map_err(|_| "The import was stopped.".to_owned())?
    }

    /// Opens the skins folder, or `folder` in it, in the file manager.
    pub fn reveal(folder: Option<String>) -> bool {
        let Some(root) = skins_folder() else {
            return false;
        };
        let target = folder
            .map(PathBuf::from)
            .filter(|f| f.parent() == Some(root.as_path()) && f.is_dir())
            .unwrap_or(root);
        crate::downloads::reveal(None, &target.display().to_string())
    }

    /// Reads the user's skins again when their folder changed; true when it
    /// did, so the skin in use is drawn again.
    pub fn reload() -> bool {
        refresh_user()
    }

    /// The user's skin folders that could not be read, with why, and what
    /// is wrong inside those that load.
    pub fn problems() -> Vec<SkinProblem> {
        refresh_user();
        with_user(|u| {
            let unread = u.errors.iter().map(|(name, text)| SkinProblem {
                name: name.clone(),
                text: text.clone(),
            });
            let inside = u.skins.iter().flat_map(|s| {
                let mut lines: Vec<String> = Vec::new();
                if let Ok(skin) = skin_tsx::read(&s.source) {
                    for mode in ["light", "dark"] {
                        let side = skin_tsx::side(&skin, device(), mode);
                        for line in crate::skin_check::warnings(&side) {
                            if !lines.contains(&line) {
                                lines.push(line);
                            }
                        }
                    }
                }
                lines.truncate(20);
                let name = s.folder.display().to_string();
                lines.into_iter().map(move |text| SkinProblem {
                    name: name.clone(),
                    text,
                })
            });
            unread.chain(inside).collect()
        })
    }

    /// What is wrong with skin `id` on the side asked for that Lumtub
    /// still draws, as lines for the skin's author; empty when it passes.
    pub fn warnings(id: String, dark: bool) -> Vec<String> {
        side_of(&id, dark)
            .map(|side| crate::skin_check::warnings(&side))
            .unwrap_or_default()
    }

    /// Whether skin `id` has a background to turn off: pictures or a
    /// landscape behind the pages, or ornaments (`Skin background`).
    pub fn has_background(id: String, dark: bool) -> bool {
        side_of(&id, dark).is_some_and(|side| {
            side.pointer("/window/decorations")
                .and_then(Value::as_array)
                .is_some_and(|d| !d.is_empty())
                || side
                    .pointer("/window/background")
                    .is_some_and(|b| !b.is_null())
        })
    }

    /// Skin `id` drawn as a tiny window `width` × `height` points (its
    /// background, bars, a card and two buttons: `SkinCard`), in the light
    /// or the dark appearance, as an SVG document. It keeps the skin's own
    /// colours whatever accent is chosen. Drawn off the UI thread, two at a
    /// time: a page shows a hundred.
    pub async fn preview(id: String, dark: bool, width: f64, height: f64) -> String {
        static DRAWING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
        let _turn = DRAWING.acquire().await;
        lumtub_net::http::runtime()
            .spawn_blocking(move || preview_of(&id, dark, width, height))
            .await
            .unwrap_or_default()
    }

    /// Skin `id` as a theme for `setTheme`, as JSON text, with the font
    /// chosen in Settings (`"auto"`, `"Inter"`, `"Noto Sans CJK SC"`,
    /// `"system"` or an installed family) for text in `language` (the
    /// interface language's tag), under the warm light as `WarmLight.apply`
    /// last set it. Rejects when no skin has that id or it
    /// cannot be read.
    pub fn theme(
        id: String,
        font: String,
        language: String,
        pure_black: bool,
    ) -> Result<String, String> {
        let high_contrast = crate::system_access::high_contrast();
        let id = worn(&id, high_contrast);
        let source = source(id).ok_or_else(|| format!("No skin is called {id}."))?;
        let font: String = font.chars().take(64).collect();
        let language: String = language.chars().take(35).collect();
        let own = with_own_fonts(
            &source,
            id,
            &FONTS.lock().expect("lock poisoned by a panic"),
        );
        let mut theme = skin_theme::theme(
            own.as_deref().unwrap_or(&source),
            &font,
            &language,
            &font_packs::downloaded(&language),
            crate::warm::warmth(),
            pure_black,
        )
        .map_err(|e| format!("Skin {id} could not be read: {e}"))?;
        if high_contrast {
            crate::system_access::contrasted(&mut theme);
        }
        Ok(theme.to_string())
    }

    /// Registers the fonts the user's skin `id` brings as files (skin.jsonc
    /// `fonts`); true when one is new, so that the theme is applied again.
    pub async fn load_fonts(id: String) -> bool {
        let Some(folder) = user_folder_of(&id) else {
            return false;
        };
        let Some(source) = source(&id) else {
            return false;
        };
        let Ok(skin) = skin_tsx::read(&source) else {
            return false;
        };
        let known: Vec<String> = FONTS
            .lock()
            .expect("lock poisoned by a panic")
            .iter()
            .filter(|f| f.id == id)
            .map(|f| f.version.clone())
            .collect();
        let read = lumtub_net::http::runtime().spawn_blocking(move || {
            font_files(&skin, &folder)
                .into_iter()
                .filter(|(_, _, version)| !known.contains(version))
                .filter_map(|(name, path, version)| {
                    Some((name, version, std::fs::read(path).ok()?))
                })
                .collect::<Vec<_>>()
        });
        let mut more = false;
        for (name, version, data) in read.await.unwrap_or_default() {
            match register_font(data).await {
                Ok(family) => {
                    let mut kept = FONTS.lock().expect("lock poisoned by a panic");
                    if kept.len() >= MAX_KEPT_FONTS {
                        kept.remove(0);
                    }
                    kept.push(SkinFont {
                        id: id.clone(),
                        name,
                        version,
                        family,
                    });
                    more = true;
                }
                Err(reason) => crate::app_warn!("Could not load a skin's font: {reason}"),
            }
        }
        if more {
            // The side kept still names the fonts as the skin does.
            forget_side();
        }
        more
    }

    /// The fill of skin `id`'s `part` (`window`, `titleBar`, `menuBar`,
    /// `menu`, `topBar`, `sideBar`, `statusBar`, `button`, `primaryButton`,
    /// `chip`, `chipSelected`, `card`, `titleBarInactive`, the window
    /// buttons `windowButton`, `closeButton`, `minimizeButton`,
    /// `maximizeButton`, and any of them `:hover` or `:pressed`) in the
    /// light or the dark appearance,
    /// drawn for a box `width` × `height` points under the warm light, as
    /// an SVG document; "" when the skin fills nothing there. `plain`
    /// leaves its patterns out.
    pub fn surface(
        id: String,
        part: String,
        dark: bool,
        width: f64,
        height: f64,
        plain: bool,
    ) -> String {
        side_of(&id, dark)
            .and_then(|side| {
                let mut s = skin_paint::surface(&side, &part)?;
                // The shine follows the corners the theme rounds the box by.
                let shape = match part.split(':').next() {
                    Some("card" | "panel") => "/shape/cardRadius",
                    _ => "/shape/controlRadius",
                };
                if !s.contains_key("radius") {
                    let radius = side.pointer(shape).cloned().unwrap_or_else(|| 6.0.into());
                    s.insert("shineRadius".into(), radius);
                }
                Some(s)
            })
            .and_then(|s| {
                skin_paint::svg(&s, width, height, plain, crate::warm::warmth(), &|name| {
                    picture(&id, name)
                })
            })
            .unwrap_or_default()
    }

    /// The pictures skin `id` lays under `part`'s fill (cover, contain or
    /// fill; tiled ones are in `Skins.surface`), bottom first.
    pub fn pictures(id: String, part: String, dark: bool) -> Vec<SkinPicture> {
        side_of(&id, dark)
            .map(|side| skin_parts::pictures(&side, &part, &|name| picture(&id, name)))
            .unwrap_or_default()
    }

    /// The ornaments of skin `id` (`window.decorations`: bubbles,
    /// sparkles, a perspective grid, a beam, waves, a pattern, a painted
    /// landscape) over a window `width` × `height` points under the warm
    /// light, those over the content (`above`) or under it, as an SVG
    /// document; "" when it has none there.
    pub fn decorations(id: String, dark: bool, width: f64, height: f64, above: bool) -> String {
        side_of(&id, dark)
            .and_then(|side| {
                crate::skin_scene::decorations(&side, width, height, above, crate::warm::warmth())
            })
            .unwrap_or_default()
    }

    /// Skin `id`'s logo under the warm light (`SkinWordmark`); none for a
    /// skin that keeps the app's.
    pub fn logo(id: String, dark: bool) -> Option<SkinLogo> {
        skin_parts::logo(&side_of(&id, dark)?, crate::warm::warmth())
    }

    /// Whether skin `id` draws its own look for `part` in `state`.
    pub fn has_state(id: String, part: String, state: String, dark: bool) -> bool {
        side_of(&id, dark).is_some_and(|side| skin_paint::has_state(&side, &part, &state))
    }

    /// What skin `id` puts under the picture on the watch page.
    pub fn player(id: String, dark: bool) -> Option<crate::skin_player::SkinPlayer> {
        crate::skin_player::player(&side_of(&id, dark)?, crate::warm::warmth())
    }

    /// The colours of a skin's progress bar along the whole track; none for
    /// a bar of one colour.
    pub fn progress(id: String, dark: bool) -> Vec<crate::skin_player::ProgressStop> {
        let warmth = crate::warm::warmth();
        side_of(&id, dark).map_or_else(Vec::new, |side| {
            crate::skin_player::progress_gradient(&side, warmth)
        })
    }

    /// The pictures of a skin's deck and display (`skin_player`), as SVG
    /// documents: `part` is body, screen, groove, fill, knob, meter,
    /// column or a button (play, pause, back, forward, each also
    /// `:hover` or `:pressed`); "" when the skin has none.
    pub fn player_picture(id: String, part: String, dark: bool, width: f64) -> String {
        side_of(&id, dark)
            .and_then(|side| skin_parts::player_picture(&side, &part, width, crate::warm::warmth()))
            .unwrap_or_default()
    }

    /// The shadows, border and radius of skin `id`'s `part`, as
    /// `Skins.surface` names parts; none when the skin has no such surface.
    pub fn edges(id: String, part: String, dark: bool) -> Option<SurfaceEdges> {
        skin_parts::edges(&side_of(&id, dark)?, &part, crate::warm::warmth())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skin the app starts with.
    const DEFAULT_SKIN: &str = "mint";

    #[test]
    fn a_skin_is_drawn_for_a_tv_a_phone_a_tablet_or_a_desktop() {
        let named = |touch, tv, short| DEVICES[usize::from(device_of(touch, tv, short))];
        assert_eq!(named(false, false, 400.0), "desktop");
        assert_eq!(named(true, false, 599.0), "mobile");
        assert_eq!(named(true, false, 600.0), "tablet");
        assert_eq!(named(true, true, 540.0), "tv");
        assert_eq!(named(false, true, 1080.0), "tv");
        // A phone's own corners (`overrides.mobile`) are laid over the
        // skin's; a desktop keeps the skin's.
        let skin = skin_tsx::read(&source("aero").unwrap()).unwrap();
        let radius = |device| skin_tsx::side(&skin, device, "light")["shape"]["cardRadius"].clone();
        assert_ne!(radius("mobile"), radius("desktop"));
        assert_eq!(radius("tablet"), radius("desktop"));
    }

    #[test]
    fn an_imported_skin_is_the_skin_file_nearest_the_top() {
        let root = std::env::temp_dir().join(format!("lumtub-skin-import-{}", std::process::id()));
        let deep = root.join("pack").join("deeper");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("skin.jsonc"), "{}").unwrap();
        assert_eq!(nearest_skin_file(&root), Some(deep.join("skin.jsonc")));
        std::fs::write(root.join("pack").join("skin.jsonc"), "{}").unwrap();
        assert_eq!(
            nearest_skin_file(&root),
            Some(root.join("pack").join("skin.jsonc"))
        );
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(nearest_skin_file(&empty), None);
        let _ = std::fs::remove_dir_all(root);
        assert!(
            plain_id("my-skin.2") && !plain_id("../x") && !plain_id(".hidden") && !plain_id("a/b")
        );
        assert!(!plain_id(""));
    }

    #[test]
    fn every_skin_has_a_preview_on_each_side() {
        let dir = std::env::var("LUMTUB_WRITE_PREVIEWS").ok();
        let started = std::time::Instant::now();
        let mut bytes = 0;
        for (id, _) in SKINS {
            for dark in [false, true] {
                let svg = preview_of(id, dark, 168.0, 104.0);
                bytes += svg.len();
                assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"), "{id}");
                assert_eq!(
                    svg.matches("<svg").count(),
                    svg.matches("</svg>").count(),
                    "{id}"
                );
                if let Some(dir) = &dir {
                    std::fs::write(format!("{dir}/{id}-{dark}.svg"), &svg).unwrap();
                }
            }
        }
        if dir.is_some() {
            eprintln!("{bytes} bytes in {:?}", started.elapsed());
        }
        // The big button is in the skin's accent.
        let plain = preview_of("high-contrast", false, 168.0, 104.0);
        assert!(plain.contains("#0047cc"));
        let legacy = preview_of("", false, 168.0, 104.0);
        assert!(legacy.starts_with("<svg") && legacy.contains("#18181b"));
    }

    #[test]
    fn mint_comes_first_and_every_skin_is_listed() {
        let list = Skins::list("en".into());
        assert_eq!(list[0].id, DEFAULT_SKIN);
        assert_eq!(list.len(), SKINS.len());
    }

    #[test]
    fn high_contrast_drops_the_skin() {
        assert_eq!(worn(DEFAULT_SKIN, false), DEFAULT_SKIN);
        assert_eq!(worn(DEFAULT_SKIN, true), "");
        assert!(source(worn("no-such-skin", true)).is_some());
    }

    #[test]
    fn an_unknown_skin_is_refused() {
        let theme =
            |id: &str| Skins::theme(id.to_owned(), "auto".to_owned(), "en".to_owned(), false);
        assert!(theme("no-such-skin").is_err());
        assert!(theme(DEFAULT_SKIN).is_ok());
    }

    #[test]
    fn the_empty_id_is_the_legacy_look() {
        let theme: Value = serde_json::from_str(
            &Skins::theme(String::new(), "auto".into(), "en".into(), false).unwrap(),
        )
        .unwrap();
        for side in ["light", "dark"] {
            assert!(theme["cssVars"][side]["titlebar-height"].as_f64() > Some(0.0));
            assert!(theme["cssVars"][side]["primary"].is_string());
        }
    }

    /// A fresh folder for an import test.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumtub-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn skin_zip(id: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
        let skin = format!(r#"{{"lumtubSkin": 1, "id": "{id}"}}"#);
        let mut files: Vec<(&str, &[u8])> = vec![("pack/skin.jsonc", skin.as_bytes())];
        files.extend_from_slice(extra);
        crate::zip::stored_all(&files)
    }

    #[test]
    fn an_import_adds_replaces_and_refuses() {
        let folder = scratch("skin-added");
        let first = skin_zip("mine", &[("pack/a.txt", b"one")]);
        assert_eq!(import_into(&folder, &first, "mine.zip").unwrap(), "mine");
        assert!(folder.join("mine/a.txt").exists());
        let second = skin_zip("mine", &[("pack/b.txt", b"two")]);
        assert_eq!(import_into(&folder, &second, "mine.zip").unwrap(), "mine");
        assert!(folder.join("mine/b.txt").exists() && !folder.join("mine/a.txt").exists());
        let loose = br#"{"lumtubSkin": 1, "id": "loose"}"#;
        assert_eq!(import_into(&folder, loose, "skin.jsonc").unwrap(), "loose");
        let names: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().collect();
        assert_eq!(names.len(), 2, "no staging or replaced folders are left");

        let built_in = format!(r#"{{"lumtubSkin": 1, "id": "{DEFAULT_SKIN}"}}"#);
        assert!(import_into(&folder, built_in.as_bytes(), "s.jsonc").is_err());
        for id in ["../x", ".hidden", "a/b", ""] {
            let bad = format!(r#"{{"lumtubSkin": 1, "id": "{id}"}}"#);
            assert!(
                import_into(&folder, bad.as_bytes(), "s.jsonc").is_err(),
                "{id}"
            );
        }
        assert!(import_into(&folder, br#"{"lumtubSkin": 1}"#, "s.jsonc").is_err());
        assert!(import_into(&folder, b"{}", "s.zip").is_err());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_import_keeps_paths_inside_and_refuses_bombs_and_big_files() {
        let folder = scratch("skin-bomb");
        let evil = skin_zip("evil", &[("../../escape.txt", b"x"), ("/abs.txt", b"x")]);
        assert_eq!(import_into(&folder, &evil, "e.zip").unwrap(), "evil");
        assert!(
            !folder.join("escape.txt").exists()
                && !folder.parent().unwrap().join("escape.txt").exists()
        );
        assert!(!folder.join("evil/abs.txt").exists());

        let big = vec![0u8; (IMPORT_BUDGET.entry_bytes + 1) as usize];
        assert!(import_into(&folder, &skin_zip("big", &[("pack/f", &big)]), "b.zip").is_err());
        let names: Vec<String> = (0..=IMPORT_BUDGET.entries)
            .map(|i| format!("pack/{i}"))
            .collect();
        let many: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        assert!(import_into(&folder, &crate::zip::stored_all(&many), "m.zip").is_err());
        assert!(!folder.join("big").exists() && !folder.join("many").exists());

        let oversize = vec![b' '; MAX_IMPORT + 1];
        let error = import_into(&folder, &oversize, "s.jsonc").unwrap_err();
        assert!(error.contains("too large"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_failed_swap_puts_the_old_skin_back() {
        let folder = scratch("skin-swap");
        std::fs::create_dir_all(folder.join("old")).unwrap();
        std::fs::write(folder.join("old/skin.jsonc"), "{}").unwrap();
        assert!(swap_in(&folder.join("missing"), &folder.join("old"), "old").is_err());
        assert!(folder.join("old/skin.jsonc").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_skin_takes_its_own_fonts_from_inside_its_folder() {
        let folder = std::env::temp_dir().join(format!("lumtub-skin-fonts-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("fonts")).unwrap();
        std::fs::write(folder.join("fonts/a.ttf"), "a").unwrap();
        let skin = serde_json::json!({"fonts": {"Mine": "fonts/a.ttf", "Out": "../x.ttf"}});
        let files = super::font_files(&skin, &folder);
        assert_eq!(files.len(), 1);
        let font = |id: &str, family: &str| SkinFont {
            id: id.to_owned(),
            name: "Mine".to_owned(),
            version: String::new(),
            family: family.to_owned(),
        };
        // Another skin's font of the same name is not taken.
        let named = [font("mine", "Real"), font("other", "Theirs")];
        let own = super::with_own_fonts(
            r#"{"lumtubSkin": 1, "id": "mine", "text": {"font": "Mine"},
                "overrides": {"tv": {"player": {"lcdFont": "Mine"}}}}"#,
            "mine",
            &named,
        )
        .unwrap();
        assert_eq!(own.matches("Real").count(), 2);
        let mut side = serde_json::json!({"logo": {"font": "Mine"}});
        name_fonts(&mut side, "mine", &named);
        assert_eq!(side["logo"]["font"], "Real");
        let _ = std::fs::remove_dir_all(folder);
    }
}
