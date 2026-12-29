//! Turns a Lumtub skin (skin.jsonc) into a TypeScript module, so a TSX
//! front end can draw it: every side of the skin as data, merged the way
//! Lumtub merges it (lib/skins/skin.dart: device overrides first, then the
//! dark side of an "auto" skin), plus helpers that turn surfaces and paints
//! into CSS.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::{Map, Value};

use crate::jsonc;

/// The kinds of device a skin may have overrides for, as Lumtub names them.
pub const DEVICES: [&str; 4] = ["desktop", "tablet", "mobile", "tv"];

const RUNTIME: &str = include_str!("skin_tsx_runtime.ts");

/// What to put in the module.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Adds a React context, provider and hook (needs `react`).
    pub react: bool,
}

/// Reads skin.jsonc text: JSON with comments and trailing commas.
pub fn read(source: &str) -> Result<Value, String> {
    let json: Value = serde_json::from_str(&jsonc::strip(source)).map_err(|e| e.to_string())?;
    check(&json)?;
    Ok(json)
}

/// The same first checks as Skin.parse.
fn check(json: &Value) -> Result<(), String> {
    let Value::Object(map) = json else {
        return Err("the file is not a JSON object".into());
    };
    match map.get("lumtubSkin").and_then(Value::as_f64) {
        None => return Err(r#""lumtubSkin": 1 is missing at the top"#.into()),
        Some(v) if v > 1.0 => return Err(format!("made for a newer Lumtub (format {v})")),
        _ => {}
    }
    let id = map.get("id").and_then(Value::as_str).unwrap_or("");
    let good = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
    if !good {
        return Err(
            r#""id" must be lower case letters, digits, dots, dashes or underscores"#.into(),
        );
    }
    Ok(())
}

/// Lays [over] on [base] key by key, objects into objects, as Skin._deepMerge.
pub fn deep_merge(base: &Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            let mut out = b.clone();
            for (k, v) in o {
                let merged = match b.get(k) {
                    Some(old) if old.is_object() && v.is_object() => deep_merge(old, v),
                    _ => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

/// The skin as Lumtub reads it on [device] in [mode] ("light" or "dark"):
/// the device's overrides, then for an "auto" skin the mode's. Without
/// `overrides`, which is spent.
pub fn side(json: &Value, device: &str, mode: &str) -> Value {
    let overrides = &json["overrides"];
    let mut out = match &overrides[device] {
        Value::Object(_) => deep_merge(json, &overrides[device]),
        _ => json.clone(),
    };
    if json["brightness"] == "auto" {
        let mut over = match &overrides[mode] {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        };
        over.insert("brightness".into(), Value::String(mode.into()));
        out = deep_merge(&out, &Value::Object(over));
    }
    drop_nulls(&mut out);
    if let Value::Object(map) = &mut out {
        // What is the same on every side is in `meta` and `fonts`.
        for key in [
            "$schema",
            "overrides",
            "lumtubSkin",
            "id",
            "name",
            "names",
            "description",
            "descriptions",
            "author",
            "version",
            "license",
            "fonts",
        ] {
            map.remove(key);
        }
    }
    out
}

/// Takes out keys set to null: in a skin they mean "as Lumtub draws it".
fn drop_nulls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            map.values_mut().for_each(drop_nulls);
        }
        Value::Array(items) => items.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

/// A TypeScript string literal.
fn ts_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// The module for a skin read with [read].
pub fn convert(json: &Value, options: Options) -> String {
    let str_of = |key: &str| json[key].as_str().unwrap_or("").to_string();
    let id = str_of("id");
    let name = json["name"]
        .as_str()
        .map_or_else(|| id.clone(), str::to_string);
    let auto = json["brightness"] == "auto";
    let modes: &[&str] = if auto {
        &["light", "dark"]
    } else if json["brightness"] == "dark" {
        &["dark"]
    } else {
        &["light"]
    };

    // Sides that come out the same are written once.
    let mut unique: Vec<String> = Vec::new();
    let mut table: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for device in DEVICES {
        for mode in modes {
            let text = serde_json::to_string_pretty(&side(json, device, mode)).unwrap_or_default();
            let index = unique.iter().position(|u| *u == text).unwrap_or_else(|| {
                unique.push(text);
                unique.len() - 1
            });
            table.insert((device, mode), index);
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        "// Lumtub skin {} ({}), made from its skin.jsonc by lumtub-skin-tsx. Change the\n\
         // skin file and convert it again rather than editing this one.",
        ts_string(&name),
        id
    );
    if options.react {
        out.push_str(
            "\nimport { createContext, createElement, useContext } from \"react\";\n\
             import type { CSSProperties, ReactNode } from \"react\";\n\n",
        );
    } else {
        out.push_str("\nexport type CSSProperties = { [property: string]: string | number | undefined };\n\n");
    }
    out.push_str(RUNTIME);

    out.push_str("\n/** Who made the skin and what it is called. */\nexport const meta = ");
    let meta = serde_json::json!({
        "id": id,
        "name": name,
        "names": json.get("names").cloned().unwrap_or(Value::Object(Map::new())),
        "description": str_of("description"),
        "descriptions": json.get("descriptions").cloned().unwrap_or(Value::Object(Map::new())),
        "author": str_of("author"),
        "version": str_of("version"),
        "license": str_of("license"),
        "brightness": json["brightness"].as_str().unwrap_or("light"),
    });
    out.push_str(&serde_json::to_string_pretty(&meta).unwrap_or_default());
    out.push_str(" as const;\n");

    out.push_str(
        "\n/** Font files in the skin folder, by family: load them with fontFaces(). */\nexport const fonts: Record<string, string> = ",
    );
    out.push_str(
        &serde_json::to_string_pretty(json.get("fonts").unwrap_or(&Value::Object(Map::new())))
            .unwrap_or_default(),
    );
    out.push_str(";\n");

    for (i, text) in unique.iter().enumerate() {
        let _ = write!(out, "\nconst side{i}: SkinSide = {text};\n");
    }
    out.push_str("\nconst sides: Record<Device, Partial<Record<Mode, SkinSide>>> = {\n");
    for device in DEVICES {
        let entries: Vec<String> = modes
            .iter()
            .map(|mode| format!("{mode}: side{}", table[&(device, *mode)]))
            .collect();
        let _ = writeln!(out, "  {device}: {{ {} }},", entries.join(", "));
    }
    out.push_str("};\n");

    let fallback = modes[0];
    let _ = write!(
        out,
        r#"
/** Whether the skin follows the light or dark mode; otherwise it has one look. */
export const followsMode = {auto};

/** The skin on [device] in [mode]. A skin with one look gives it in either mode. */
export function sideFor(device: Device = "desktop", mode: Mode = "light"): SkinSide {{
  return sides[device][mode] ?? sides[device].{fallback}!;
}}

/** @font-face rules for the skin's own fonts, with files under [assets]. */
export function fontFaces(assets = ""): string {{
  return Object.entries(fonts)
    .map(([family, file]) => `@font-face {{ font-family: ${{JSON.stringify(family)}}; src: url(${{JSON.stringify(assets + file)}}); }}`)
    .join("\n");
}}
"#
    );

    if options.react {
        out.push_str(
            r#"
const SkinContext = createContext<SkinSide>(sideFor());

/** Gives the skin's side for [device] and [mode] to everything inside. */
export function SkinProvider(props: { device?: Device; mode?: Mode; children?: ReactNode }) {
  return createElement(SkinContext.Provider, { value: sideFor(props.device, props.mode) }, props.children);
}

/** The side of the skin the nearest SkinProvider chose. */
export function useSkin(): SkinSide {
  return useContext(SkinContext);
}
"#,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKIN: &str = r##"{
      // a comment
      "lumtubSkin": 1, "id": "test", "name": "Test", "brightness": "auto",
      "colors": { "page": "#ffffff", "text": "#111111" },
      "cards": { "video": { "fill": "#eeeeee", "hover": { "fill": "#dddddd" } } },
      "overrides": {
        "dark": { "colors": { "page": "#000000", "text": "#eeeeee" } },
        "tv": { "shape": { "cardRadius": 12 } },
      },
    }"##;

    #[test]
    fn merges_device_then_mode() {
        let json = read(SKIN).unwrap();
        let dark_tv = side(&json, "tv", "dark");
        assert_eq!(dark_tv["colors"]["page"], "#000000");
        assert_eq!(dark_tv["shape"]["cardRadius"], 12);
        assert_eq!(dark_tv["brightness"], "dark");
        assert_eq!(dark_tv["cards"]["video"]["hover"]["fill"], "#dddddd");
        assert!(dark_tv.get("overrides").is_none());
        let unset =
            read(r#"{"lumtubSkin": 1, "id": "n", "brightness": "light", "text": {"font": null}}"#)
                .unwrap();
        assert_eq!(
            side(&unset, "desktop", "light")["text"],
            serde_json::json!({})
        );
        let light = side(&json, "desktop", "light");
        assert_eq!(light["colors"]["page"], "#ffffff");
        assert!(light.get("shape").is_none());
    }

    #[test]
    fn writes_each_side_once() {
        let out = convert(&read(SKIN).unwrap(), Options::default());
        // desktop, tablet and mobile share their light and dark sides.
        assert!(out.contains("const side3"));
        assert!(!out.contains("const side4"));
        assert!(out.contains("tv: { light: side2, dark: side3 }"));
        assert!(out.contains("export const followsMode = true;"));
        assert!(!out.contains("from \"react\""));
        assert!(convert(&read(SKIN).unwrap(), Options { react: true }).contains("useSkin"));
    }

    #[test]
    fn refuses_what_lumtub_refuses() {
        assert!(read("[]").is_err());
        assert!(read(r#"{"id": "x"}"#).is_err());
        assert!(read(r#"{"lumtubSkin": 2, "id": "x"}"#).is_err());
        assert!(read(r#"{"lumtubSkin": 1, "id": "Bad Id"}"#).is_err());
    }
}
