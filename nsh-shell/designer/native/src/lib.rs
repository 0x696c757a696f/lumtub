//! The skin designer's Rust (`lumtub.app/skin-preview`): the NSH app's own
//! skin drawing over one skin held in memory, which the page edits.
//!
//! The drawing is not copied: the app's files are compiled into this crate
//! by path, with small stand-ins for what they ask of the rest of the app
//! (the warm light, a chosen accent, the device), since the app's crate
//! does not build for a browser. `extern crate self` gives them the name
//! they import `skin_tsx` by.

#![warn(
    clippy::undocumented_unsafe_blocks,
    clippy::unwrap_used,
    clippy::needless_for_each,
    clippy::redundant_clone
)]

extern crate self as lumtub_settings;

mod accent;
mod fonts;
#[path = "../../../../crates/lumtub-settings/src/jsonc.rs"]
mod jsonc;
mod design;
mod skin_edit;
#[path = "../../../ext/lumtub-native/src/skin_check.rs"]
mod skin_check;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../ext/lumtub-native/src/skin_paint.rs"]
mod skin_paint;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../ext/lumtub-native/src/skin_parts.rs"]
mod skin_parts;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../ext/lumtub-native/src/skin_player.rs"]
mod skin_player;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../ext/lumtub-native/src/skin_scene.rs"]
mod skin_scene;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../ext/lumtub-native/src/skin_theme.rs"]
mod skin_theme;
#[allow(dead_code, reason = "the app's file, of which the designer uses a part")]
#[path = "../../../../crates/lumtub-settings/src/skin_tsx.rs"]
pub mod skin_tsx;
mod skins;
mod warm;

use nsh_core::prelude::*;

pub use crate::skin_parts::{SkinLogo, SkinPicture, SurfaceEdges};
pub use crate::skin_player::SkinPlayer;
pub use crate::skins::{SkinFacts, Skins};

/// What the page imports from `lumtub-designer`.
#[native_module("lumtub-designer")]
fn native(registry: &mut Registry) {
    registry.module::<Skins>();
}
