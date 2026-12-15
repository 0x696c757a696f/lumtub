//! The repository's skins as NSH themes, switched while the app runs
//! (`setTheme`): the skin files are embedded at build time (`build.rs`) and
//! converted on request (`skin_theme.rs`), so a new skin needs no code.

use lumtub_core::skin_tsx;
use nsh_core::prelude::*;
use serde_json::Value;

use std::sync::Mutex;

use crate::{fonts, skin_paint, skin_theme};

/// The side of a skin read last, by skin and appearance: every box of a
/// page asks for its surface, and the skin file is read once.
static SIDE: Mutex<Option<(String, bool, Value)>> = Mutex::new(None);

fn side_of(id: &str, dark: bool) -> Option<Value> {
    let mut kept = SIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((kept_id, kept_dark, side)) = kept.as_ref()
        && kept_id == id
        && *kept_dark == dark
    {
        return Some(side.clone());
    }
    let skin = skin_tsx::read(source(id)?).ok()?;
    let mode = match skin.get("brightness").and_then(Value::as_str) {
        Some("light") => "light",
        Some("dark") => "dark",
        _ if dark => "dark",
        _ => "light",
    };
    let side = skin_tsx::side(&skin, "desktop", mode);
    *kept = Some((id.to_owned(), dark, side.clone()));
    Some(side)
}

/// A picture skin `id` keeps in its folder.
fn picture(id: &str, name: &str) -> Option<&'static [u8]> {
    let key = format!("{id}/{name}");
    SKIN_PICTURES
        .iter()
        .find(|(file, _)| *file == key)
        .map(|(_, bytes)| *bytes)
}

/// A picture a skin lays under a surface: what `Skins.pictures` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SkinPicture {
    /// The picture as a `data:` URL.
    pub url: String,
    /// "cover", "contain" or "fill".
    pub fit: String,
    pub opacity: f64,
    /// What stays in view when it is cropped, each 0 to 1 from the top left.
    pub focus_x: f64,
    pub focus_y: f64,
}

/// The edges of a skin's surface: what `Skins.edges` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SurfaceEdges {
    /// CSS `box-shadow`, "" for none.
    pub shadow: String,
    /// The border's colour, when it has one.
    pub border: Option<String>,
    pub border_width: f64,
    /// The sides the border is on; all four when empty.
    pub sides: Vec<String>,
    /// Its own corner radius, over the theme's.
    pub radius: Option<f64>,
}

include!(concat!(env!("OUT_DIR"), "/skins.rs"));

/// The skin the app starts with.
pub const DEFAULT_SKIN: &str = "mint";

/// A skin in the picker.
#[derive(Debug, Clone, JsObject)]
pub struct SkinName {
    /// Its folder name (`skins/<id>`), what `Skins.theme` takes.
    pub id: String,
    /// The name its author gave it.
    pub name: String,
}

fn source(id: &str) -> Option<&'static str> {
    SKINS
        .iter()
        .find(|(skin, _)| *skin == id)
        .map(|(_, source)| *source)
}

/// Lumtub's skins.
#[module]
pub struct Skins;

#[module]
impl Skins {
    /// Every skin, Mint first and the rest by name.
    pub fn list() -> Vec<SkinName> {
        let mut names: Vec<SkinName> = SKINS
            .iter()
            .filter_map(|(id, source)| {
                let skin = skin_tsx::read(source).ok()?;
                let name = skin.get("name").and_then(Value::as_str).unwrap_or(id);
                Some(SkinName {
                    id: (*id).to_owned(),
                    name: name.chars().take(60).collect(),
                })
            })
            .collect();
        names.sort_by(|a, b| {
            (a.id != DEFAULT_SKIN, a.name.to_lowercase())
                .cmp(&(b.id != DEFAULT_SKIN, b.name.to_lowercase()))
        });
        names
    }

    /// Skin `id` as a theme for `setTheme`, as JSON text, with the font
    /// chosen in Settings (`"auto"`, `"Inter"`, `"Noto Sans CJK SC"`,
    /// `"system"` or an installed family) for text in `language` (the
    /// interface language's tag), under the warm light as `WarmLight.apply`
    /// last set it. Rejects when no skin has that id or it
    /// cannot be read.
    pub fn theme(id: String, font: String, language: String) -> Result<String, String> {
        let source = source(&id).ok_or_else(|| format!("No skin is called {id}."))?;
        let font: String = font.chars().take(64).collect();
        let language: String = language.chars().take(35).collect();
        let theme = skin_theme::theme(
            source,
            &font,
            &language,
            &fonts::Downloaded::default(),
            crate::warm::warmth(),
        )
        .map_err(|e| format!("Skin {id} could not be read: {e}"))?;
        Ok(theme.to_string())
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
            .and_then(|side| skin_paint::surface(&side, &part))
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
            .and_then(|side| skin_paint::surface(&side, &part))
            .map(|s| skin_paint::pictures(&s))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| {
                Some(SkinPicture {
                    url: skin_paint::data_url(&p.name, picture(&id, &p.name)?),
                    fit: p.fit,
                    opacity: p.opacity,
                    focus_x: p.focus.0,
                    focus_y: p.focus.1,
                })
            })
            .collect()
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

    /// The shadows, border and radius of skin `id`'s `part`, as
    /// `Skins.surface` names parts; none when the skin has no such surface.
    pub fn edges(id: String, part: String, dark: bool) -> Option<SurfaceEdges> {
        let side = side_of(&id, dark)?;
        let e = skin_paint::edges(&skin_paint::surface(&side, &part)?, crate::warm::warmth());
        Some(SurfaceEdges {
            shadow: e.shadow,
            border: e.border,
            border_width: e.border_width,
            sides: e.sides,
            radius: e.radius,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mint_comes_first_and_every_skin_is_listed() {
        let list = Skins::list();
        assert_eq!(list[0].id, DEFAULT_SKIN);
        assert_eq!(list.len(), SKINS.len());
    }

    #[test]
    fn an_unknown_skin_is_refused() {
        let theme = |id: &str| Skins::theme(id.to_owned(), "auto".to_owned(), "en".to_owned());
        assert!(theme("no-such-skin").is_err());
        assert!(theme(DEFAULT_SKIN).is_ok());
    }
}
