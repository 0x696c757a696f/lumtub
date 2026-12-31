//! Reads and changes a skin's JSON by path, such as `colors.page` or
//! `window.titleBar.surface`, for the designer's fields. On the dark side
//! of a skin that follows the theme mode, changes go to `overrides.dark`
//! and reads see it laid over the rest.

use serde_json::{Map, Value};

/// Paths are short: the deepest field the designer has is five keys.
const MAX_KEYS: usize = 8;

fn keys(path: &str) -> Option<Vec<&str>> {
    let keys: Vec<&str> = path.split('.').collect();
    (keys.len() <= MAX_KEYS && keys.iter().all(|key| !key.is_empty())).then_some(keys)
}

fn follows_mode(skin: &Value) -> bool {
    skin.get("brightness").and_then(Value::as_str) == Some("auto")
}

fn at<'a>(root: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .try_fold(root, |value, key| value.as_object()?.get(*key))
}

/// What [skin] says at [path] on the side looked at. A null of the dark
/// side takes out what the light one says.
pub(crate) fn get<'a>(skin: &'a Value, path: &str, dark: bool) -> Option<&'a Value> {
    let keys = keys(path)?;
    if dark && follows_mode(skin) {
        let mut over = vec!["overrides", "dark"];
        over.extend(&keys);
        if let Some(value) = at(skin, &over) {
            return Some(value).filter(|value| !value.is_null());
        }
    }
    at(skin, &keys).filter(|value| !value.is_null())
}

/// [skin] with [path] set to [value]; null takes it out. A bare paint
/// where a surface goes becomes the surface's fill.
pub(crate) fn set(skin: &Value, path: &str, value: Value, dark: bool) -> Option<Value> {
    let mut keys = keys(path)?;
    let over = dark && follows_mode(skin);
    if over {
        keys.splice(0..0, ["overrides", "dark"]);
    }
    let mut copy = skin.clone();
    let (last, parents) = keys.split_last()?;
    let mut map = copy.as_object_mut()?;
    for (depth, key) in parents.iter().enumerate() {
        // An object in the override replaces a bare paint of the light side,
        // so it starts with that paint as its fill.
        if over
            && depth >= 2
            && !map.contains_key(*key)
            && let Some(paint) = at(skin, &parents[2..=depth])
            && (paint.is_string() || paint.is_array())
        {
            map.insert((*key).to_owned(), serde_json::json!({ "fill": paint }));
        }
        let next = map.entry((*key).to_owned()).or_insert(Value::Null);
        if !next.is_object() {
            let mut made = Map::new();
            if next.is_string() || next.is_array() {
                made.insert("fill".to_owned(), next.take());
            }
            *next = Value::Object(made);
        }
        map = next.as_object_mut()?;
    }
    if value.is_null() {
        map.remove(*last);
    } else {
        map.insert((*last).to_owned(), value);
    }
    Some(copy)
}

/// [skin] without [path] on the side looked at. The dark side says null
/// where the light one has it: left out, the light one's would show.
pub(crate) fn take_out(skin: &Value, path: &str, dark: bool) -> Option<Value> {
    let mut copy = set(skin, path, Value::Null, dark)?;
    if get(&copy, path, dark).is_some() {
        let (parent, last) = path.rsplit_once('.')?;
        let parent = format!("/overrides/dark/{}", parent.replace('.', "/"));
        copy.pointer_mut(&parent)?
            .as_object_mut()?
            .insert(last.to_owned(), Value::Null);
    }
    Some(copy)
}

/// The colour a surface or paint shows first: its own colour, or the first
/// colour of its gradient, of its top layer.
pub(crate) fn first_color(paint: &Value) -> Option<&str> {
    match paint {
        Value::String(color) => Some(color),
        Value::Array(layers) => first_color(layers.last()?),
        Value::Object(map) => {
            if let Some(fill) = map.get("fill") {
                return first_color(fill);
            }
            ["linear", "radial"]
                .iter()
                .find_map(|kind| map.get(*kind)?.get("colors")?.as_array()?.first()?.as_str())
        }
        _ => None,
    }
}

/// Whether a surface is more than one plain colour.
pub(crate) fn is_rich(value: &Value) -> bool {
    let fill = value.get("fill").unwrap_or(value);
    fill.is_array() || fill.is_object()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn dark_side_reads_its_override_then_the_rest() {
        let skin = json!({
            "brightness": "auto",
            "colors": {"page": "#fff", "text": "#000"},
            "overrides": {"dark": {"colors": {"page": "#111"}}}
        });
        assert_eq!(get(&skin, "colors.page", true), Some(&json!("#111")));
        assert_eq!(get(&skin, "colors.text", true), Some(&json!("#000")));
        assert_eq!(get(&skin, "colors.page", false), Some(&json!("#fff")));
    }

    #[test]
    fn a_fixed_skin_has_one_side() {
        let skin = json!({"brightness": "dark", "colors": {"page": "#111"}});
        let changed = set(&skin, "colors.page", json!("#222"), true).unwrap();
        assert_eq!(changed["colors"]["page"], "#222");
        assert!(changed.get("overrides").is_none());
    }

    #[test]
    fn dark_changes_go_to_the_override() {
        let skin = json!({"brightness": "auto", "colors": {"page": "#fff"}});
        let changed = set(&skin, "colors.page", json!("#111"), true).unwrap();
        assert_eq!(changed["colors"]["page"], "#fff");
        assert_eq!(changed["overrides"]["dark"]["colors"]["page"], "#111");
    }

    #[test]
    fn a_dark_hover_keeps_the_light_side_s_paint() {
        for paint in [json!("#eee"), json!(["#eee", "#ddd"])] {
            let skin = json!({"brightness": "auto", "cards": {"video": paint}});
            let changed = set(&skin, "cards.video.hover", json!("#111"), true).unwrap();
            assert_eq!(
                changed["overrides"]["dark"]["cards"]["video"],
                json!({"fill": paint, "hover": "#111"})
            );
            let light = set(&skin, "cards.video.hover", json!("#111"), false).unwrap();
            assert_eq!(light["cards"]["video"]["fill"], paint);
        }
    }

    #[test]
    fn a_bare_paint_becomes_the_fill_of_its_surface() {
        let skin = json!({"window": {"topBar": "#abc"}});
        let changed = set(&skin, "window.topBar.text", json!("#000"), false).unwrap();
        assert_eq!(
            changed["window"]["topBar"],
            json!({"fill": "#abc", "text": "#000"})
        );
    }

    #[test]
    fn null_takes_a_value_out() {
        let skin = json!({"shape": {"cardRadius": 4, "controlRadius": 2}});
        let changed = set(&skin, "shape.cardRadius", Value::Null, false).unwrap();
        assert_eq!(changed["shape"], json!({"controlRadius": 2}));
    }

    #[test]
    fn the_first_colour_of_a_surface() {
        assert_eq!(first_color(&json!("#abc")), Some("#abc"));
        assert_eq!(
            first_color(&json!({"fill": ["#000", {"linear": {"colors": ["#123", "#456"]}}]})),
            Some("#123")
        );
        assert!(is_rich(&json!({"fill": ["#000"]})));
        assert!(!is_rich(&json!({"fill": "#000"})));
        assert!(!is_rich(&json!("#000")));
    }

    #[test]
    fn a_path_too_deep_or_empty_is_refused() {
        let skin = json!({});
        assert!(set(&skin, "a..b", json!(1), false).is_none());
        assert!(set(&skin, "a.b.c.d.e.f.g.h.i", json!(1), false).is_none());
    }
}
