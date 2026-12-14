//! The repository's skins as NSH themes, switched while the app runs
//! (`setTheme`): the skin files are embedded at build time (`build.rs`) and
//! converted on request (`skin_theme.rs`), so a new skin needs no code.

use lumtub_core::skin_tsx;
use nsh_core::prelude::*;
use serde_json::Value;

use crate::skin_theme;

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

    /// Skin `id` as a theme for `setTheme`, as JSON text. Rejects when no
    /// skin has that id or it cannot be read.
    pub fn theme(id: String) -> Result<String, String> {
        let source = source(&id).ok_or_else(|| format!("No skin is called {id}."))?;
        let theme =
            skin_theme::theme(source).map_err(|e| format!("Skin {id} could not be read: {e}"))?;
        Ok(theme.to_string())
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
        assert!(Skins::theme("no-such-skin".to_owned()).is_err());
        assert!(Skins::theme(DEFAULT_SKIN.to_owned()).is_ok());
    }
}
