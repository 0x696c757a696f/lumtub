//! A chosen accent, which the designer has none of: a skin keeps the
//! colours its file gives.

use serde_json::{Map, Value};

pub(crate) fn apply(_side: &mut Value, _dark: bool) {}

pub(crate) fn roles(_dark: bool) -> Option<Map<String, Value>> {
    None
}
