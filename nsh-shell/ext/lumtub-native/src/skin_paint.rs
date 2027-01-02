//! A skin's surfaces (the window's backdrop, its bars, buttons, cards and
//! menus) as the Flutter app paints them (lib/ui/skin_paint.dart): the fill
//! layers (colours, linear and radial gradients, patterns, grain) as one
//! SVG at the size of the box, which NSH rasterizes once per size, and the
//! edges, shadows and glows as styles. Gloss and bevels are drawn too;
//! pictures and scenes are not yet.

use std::fmt::Write as _;

use serde_json::{Map, Value};

use crate::skin_theme::Color;
use crate::warm::warm_color;

/// Where each part's surface is in a skin (`window.*`, `controls`, `cards`).
fn surface_at<'a>(side: &'a Value, part: &str) -> Option<&'a Value> {
    let path = match part {
        "window" => "/window/background",
        "titleBar" => "/window/titleBar/surface",
        "titleBarInactive" => "/window/titleBar/inactive",
        "windowButton" => "/window/titleBar/buttons/surface",
        "closeButton" | "minimizeButton" | "maximizeButton" => {
            let own = match part {
                "closeButton" => "/window/titleBar/buttons/close",
                "minimizeButton" => "/window/titleBar/buttons/minimize",
                _ => "/window/titleBar/buttons/maximize",
            };
            return side
                .pointer(own)
                .filter(|v| !v.is_null())
                .or_else(|| surface_at(side, "windowButton"));
        }
        "menuBar" => "/window/menuBar/surface",
        "menu" => "/window/menuBar/menu",
        "topBar" => "/window/topBar",
        "sideBar" => "/window/sideBar",
        "statusBar" => "/window/statusBar",
        "button" => "/controls/button",
        "primaryButton" => "/controls/primaryButton",
        "chip" => "/controls/chip",
        "chipSelected" => "/controls/chipSelected",
        "card" => "/cards/video",
        "panel" => "/cards/panel",
        "logoBadge" => "/logo/badge",
        "navSelected" => "/controls/navSelected",
        "tabBar" => "/window/tabs/surface",
        "tabSelected" => "/window/tabs/selected",
        "durationBadge" => "/cards/durationBadge",
        "playerFrame" => "/player/frame",
        "playerLcd" => "/player/lcd",
        _ => return None,
    };
    side.pointer(path).filter(|v| !v.is_null())
}

/// Whether the skin gives [part] a look of its own for [state] (`hover`,
/// `pressed`); without one a button washes itself.
pub(crate) fn has_state(side: &Value, part: &str, state: &str) -> bool {
    surface_at(side, part)
        .and_then(|s| s.get(state))
        .is_some_and(Value::is_object)
}

/// The surface of [part], or of `part:hover` / `part:pressed` as
/// `SkinSurface.forState` makes them: the state's look merged over it field
/// by field (a fill, an edge or shadows it has take the place of the
/// surface's); pressed without a look of its own sinks a bevel, else takes
/// the hover look.
pub(crate) fn surface(side: &Value, part: &str) -> Option<Map<String, Value>> {
    let (name, state) = match part.split_once(':') {
        Some((name, state @ ("hover" | "pressed" | "focused"))) => (name, Some(state)),
        Some(_) => return None,
        None => (part, None),
    };
    // A skin's logo without a badge of its own gets the accent with a shine
    // (`SkinSurfaceDefaults.badge`).
    if name == "logoBadge"
        && surface_at(side, name).is_none()
        && side.pointer("/logo").is_some_and(|l| !l.is_null())
    {
        let accent = side.pointer("/colors/accent")?.clone();
        return Some(Map::from_iter([
            ("fill".to_owned(), accent),
            ("gloss".to_owned(), 0.5.into()),
        ]));
    }
    // What a skin leaves out of an LCD player or a menu bar still has its
    // look: the dark display behind the letters, and the bar in the skin's
    // chrome or card colour with a line below (`SkinMenuBar.parse`).
    if state.is_none() && surface_at(side, name).is_none() {
        if name == "playerLcd" && side.get("player").is_some_and(|p| !p.is_null()) {
            return Some(Map::from_iter([("fill".to_owned(), "#050a06".into())]));
        }
        let colour = |key: &str| side.pointer(&format!("/colors/{key}")).cloned();
        if name == "menuBar"
            && side
                .pointer("/window/menuBar")
                .is_some_and(Value::is_object)
        {
            let fill = colour("chrome").or_else(|| colour("card"));
            if let Some(fill) = fill.or_else(|| colour("page")) {
                let mut bar = Map::from_iter([("fill".to_owned(), fill)]);
                if let Some(line) = colour("border") {
                    bar.insert(
                        "border".into(),
                        serde_json::json!({"color": line, "sides": ["bottom"]}),
                    );
                }
                return Some(bar);
            }
        }
    }
    // On a TV a skin without a focused look rings the focused box in its
    // accent with a glow (`SkinSurface._remoteFocus`).
    let ring = (state == Some("focused")
        && crate::skins::device() == "tv"
        && surface_at(side, name).is_none_or(|s| s.get("focused").is_none()))
    .then(|| side.pointer("/colors/accent").and_then(Value::as_str))
    .flatten();
    let mut base = match surface_at(side, name) {
        None if ring.is_some() => Map::new(),
        None => return None,
        Some(Value::Object(map)) if name != "window" => map.clone(),
        Some(fill) => Map::from_iter([("fill".to_owned(), fill.clone())]),
    };
    let look = match state {
        Some("pressed") => match (base.get("pressed"), base.get("bevel")) {
            (Some(Value::Object(pressed)), _) => Some(pressed.clone()),
            (_, Some(Value::Object(bevel))) => {
                let mut sunk = bevel.clone();
                let was = sunk.get("sunken") == Some(&Value::Bool(true));
                sunk.insert("sunken".into(), Value::Bool(!was));
                Some(Map::from_iter([("bevel".to_owned(), Value::Object(sunk))]))
            }
            _ => base.get("hover").and_then(Value::as_object).cloned(),
        },
        // A TV card the remote is on (`cards.video.focused`), else lit as
        // under the pointer.
        Some("focused") => base
            .get("focused")
            .or_else(|| base.get("hover"))
            .and_then(Value::as_object)
            .cloned(),
        Some(_) => base.get("hover").and_then(Value::as_object).cloned(),
        None => None,
    };
    for (key, value) in look.into_iter().flatten() {
        base.insert(key, value);
    }
    if let Some(accent) = ring {
        base.insert(
            "border".into(),
            serde_json::json!({"color": accent, "width": 3}),
        );
        base.insert("glow".into(), accent.into());
    }
    Some(base)
}

/// A colour of the skin under the warm light, as SVG wants it: the colour
/// and its opacity apart.
pub(crate) fn paint(color: Color, warmth: f64) -> (String, f64) {
    let c = warm_color(color, warmth);
    let opaque = Color { a: 1.0, ..c };
    (opaque.hex(), (c.a * 1000.0).round() / 1000.0)
}

fn colors_of(value: Option<&Value>) -> Vec<Color> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|c| c.as_str().and_then(Color::parse))
                .collect()
        })
        .unwrap_or_default()
}

fn num(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).filter(|n| n.is_finite())
}

/// The `<stop>`s of a gradient: [stops] when the skin gives one per
/// colour, else spread evenly.
fn stops(out: &mut String, colors: &[Color], given: Option<&Value>, warmth: f64) {
    let given: Vec<f64> = given
        .and_then(Value::as_array)
        .map(|s| s.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let last = (colors.len() - 1).max(1) as f64;
    for (i, color) in colors.iter().enumerate() {
        let at = if given.len() == colors.len() {
            given[i].clamp(0.0, 1.0)
        } else {
            i as f64 / last
        };
        let (hex, alpha) = paint(*color, warmth);
        let _ = write!(
            out,
            r#"<stop offset="{at}" stop-color="{hex}" stop-opacity="{alpha}"/>"#
        );
    }
}

/// A gradient text fill (`SkinWordmark`'s shader) as the CSS gradient the
/// name's own glyphs are filled with; none for a fill that is not a linear
/// gradient. Its topmost layer counts, as in Flutter.
pub(crate) fn text_gradient(fill: &Value, warmth: f64) -> Option<String> {
    let top = match fill {
        Value::Array(layers) => layers.last()?,
        one => one,
    };
    let linear = top.get("linear")?;
    let colors = colors_of(linear.get("colors"));
    let last = colors.len().checked_sub(1).filter(|&n| n > 0)?;
    let given: Vec<f64> = linear
        .get("stops")
        .and_then(Value::as_array)
        .map(|s| s.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let mut css = format!(
        "linear-gradient({}deg",
        num(linear.get("angle")).unwrap_or(180.0)
    );
    for (i, color) in colors.iter().take(32).enumerate() {
        let at = if given.len() == colors.len() {
            given[i].clamp(0.0, 1.0)
        } else {
            i as f64 / last as f64
        };
        let _ = write!(
            css,
            ", {} {}%",
            crate::warm::warm_color(*color, warmth).hex(),
            (at * 1000.0).round() / 10.0
        );
    }
    css.push(')');
    Some(css)
}

/// The colours of a gradient text fill along it, for what lies behind the
/// name (its glow and shadow): `count` flat colours,
/// each the gradient's at the middle of its band, and whether the bands lie
/// across (left to right) rather than top to bottom; none for a fill that
/// is not a linear gradient. Its topmost layer counts, as in Flutter.
pub(crate) fn text_bands(fill: &Value, count: usize, warmth: f64) -> Option<(Vec<String>, bool)> {
    let top = match fill {
        Value::Array(layers) => layers.last()?,
        one => one,
    };
    let linear = top.get("linear")?;
    let colors = colors_of(linear.get("colors"));
    let last = colors.len().checked_sub(1).filter(|&n| n > 0)?;
    let given: Vec<f64> = linear
        .get("stops")
        .and_then(Value::as_array)
        .map(|s| s.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let stop = |i: usize| {
        if given.len() == colors.len() {
            given[i].clamp(0.0, 1.0)
        } else {
            i as f64 / last as f64
        }
    };
    let count = count.clamp(1, 32);
    let bands = (0..count)
        .map(|band| {
            let at = (band as f64 + 0.5) / count as f64;
            let next = (1..last).find(|&i| at < stop(i)).unwrap_or(last);
            let span = stop(next) - stop(next - 1);
            let t = if span > 0.0 {
                ((at - stop(next - 1)) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            crate::warm::warm_color(colors[next - 1].lerp(colors[next], t), warmth).hex()
        })
        .collect();
    let angle = num(linear.get("angle")).unwrap_or(180.0).to_radians();
    Some((bands, angle.sin().abs() > 0.5))
}

/// The marks of one pattern tile [extent] wide (`_patternTile`), or of the
/// whole box for patterns that do not repeat.
fn marks(out: &mut String, kind: &str, step: f64, size: f64, extent: f64, fill: &str) {
    if kind == "grid" {
        // Two paths: the lines cross in twice their colour.
        marks(out, "lines", step, size, extent, fill);
    }
    let _ = write!(out, r#"<path {fill} d=""#);
    let mut mark = |x: f64, y: f64, width: f64, height: f64| {
        let _ = write!(out, "M{x} {y}h{width}v{height}h-{width}z");
    };
    let mut y = 0.0;
    match kind {
        "lines" | "scanlines" => {
            while y < extent {
                mark(0.0, y, extent, size);
                y += step;
            }
        }
        "grid" => {
            while y < extent {
                mark(y, 0.0, size, extent);
                y += step;
            }
        }
        "dots" => {
            let half = size / 2.0;
            while y <= extent + 0.001 {
                let mut x = 0.0;
                while x <= extent + 0.001 {
                    mark(x - half, y - half, size, size);
                    x += step;
                }
                y += step;
            }
        }
        "checker" => {
            let mut row = 0;
            while y < extent {
                let mut x = if row % 2 == 1 { step } else { 0.0 };
                while x < extent {
                    mark(x, y, step, step);
                    x += step * 2.0;
                }
                y += step;
                row += 1;
            }
        }
        _ => {}
    }
    out.push_str(r#""/>"#);
}

/// A small, steady random sequence (the Flutter app's grain is seeded too).
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// One pattern layer: its tile in `defs`, a rectangle filled with it in
/// `body`; grain and stitches drawn over the whole box. A turned pattern
/// turns its tile, not the rectangle: a rectangle larger than the box
/// would make every group around it a layer of that size (a window of
/// 3840 × 2160 pixels then asked NSH for more than its budget of layers
/// and drew nothing).
fn pattern(
    defs: &mut String,
    body: &mut String,
    id: usize,
    layer: &Value,
    width: f64,
    height: f64,
    warmth: f64,
) {
    let Some(color) = layer
        .get("color")
        .and_then(Value::as_str)
        .and_then(Color::parse)
    else {
        return;
    };
    let kind = layer.get("type").and_then(Value::as_str).unwrap_or("");
    let step = num(layer.get("spacing"))
        .unwrap_or(4.0)
        .clamp(if kind == "dots" { 3.0 } else { 1.0 }, 200.0);
    let size = num(layer.get("size"))
        .unwrap_or(1.0)
        .clamp(0.5, step.max(0.5));
    let angle = num(layer.get("angle")).unwrap_or(0.0);
    let (hex, alpha) = paint(color, warmth);
    let fill = format!(r#"fill="{hex}" fill-opacity="{alpha}""#);
    let turn = if angle == 0.0 {
        String::new()
    } else {
        format!(
            r#" patternTransform="rotate({angle} {} {})""#,
            width / 2.0,
            height / 2.0
        )
    };
    match kind {
        "noise" => {
            // Grains of four strengths in a 128-point tile (`noiseShader`).
            crate::skin_scene::noise_tile(
                defs,
                &format!("p{id}"),
                color,
                step,
                size,
                warmth,
                &turn,
            );
        }
        "grain" => {
            open_turn(body, angle, width, height);
            // A turned grain covers the box's diagonal.
            let side = width.max(height) * 1.5;
            let (left, top, across, bottom) = if angle == 0.0 {
                (0.0, 0.0, width, height)
            } else {
                let (x, y) = ((width - side) / 2.0, (height - side) / 2.0);
                (x, y, side, y + side)
            };
            let mut random = Seeded(7);
            let mut y = top;
            while y < bottom {
                let _ = write!(
                    body,
                    r#"<rect x="{left}" y="{y:.1}" width="{across}" height="{:.2}" fill="{hex}" fill-opacity="{:.3}"/>"#,
                    size * (0.6 + random.next() * 0.8),
                    alpha * (0.35 + random.next() * 0.65)
                );
                y += step * (0.5 + random.next());
            }
            body.push_str("</g>");
            return;
        }
        "stitch" => {
            open_turn(body, angle, width, height);
            let dash = (size * 3.0).max(2.0);
            for y in [step, height - step - size] {
                let mut x = step;
                while x < width - step {
                    let _ = write!(
                        body,
                        r#"<rect x="{x}" y="{y}" width="{}" height="{size}" {fill}/>"#,
                        dash.min(width - step - x)
                    );
                    x += dash * 2.0;
                }
            }
            body.push_str("</g>");
            return;
        }
        _ => {
            let period = if kind == "checker" { step * 2.0 } else { step };
            let extent = period * (32.0 / period).ceil().clamp(1.0, (256.0 / period).floor());
            let _ = write!(
                defs,
                r#"<pattern id="p{id}" patternUnits="userSpaceOnUse" width="{extent}" height="{extent}"{turn}>"#
            );
            marks(defs, kind, step, size, extent, &fill);
            defs.push_str("</pattern>");
        }
    }
    let _ = write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="url(#p{id})"/>"#
    );
}

/// Opens a group turned by a pattern's `angle` about the box's middle.
fn open_turn(body: &mut String, angle: f64, width: f64, height: f64) {
    let _ = write!(
        body,
        r#"<g transform="rotate({angle} {} {})">"#,
        width / 2.0,
        height / 2.0
    );
}

/// The fill layers of [surface] in a box [width] × [height], bottom
/// first, as an SVG document; none when the surface fills nothing.
/// [plain] leaves the patterns and grain out (`SurfaceDecoration.plain`).
pub(crate) fn svg(
    surface: &Map<String, Value>,
    width: f64,
    height: f64,
    plain: bool,
    warmth: f64,
    picture: &dyn Fn(&str) -> Option<std::borrow::Cow<'static, [u8]>>,
) -> Option<String> {
    if !(width >= 1.0 && height >= 1.0 && width <= 16384.0 && height <= 16384.0) {
        return None;
    }
    let layers: Vec<&Value> = match surface.get("fill")? {
        Value::Array(list) => list.iter().collect(),
        one => vec![one],
    };
    let mut defs = String::new();
    let mut body = String::new();
    let under = if see_through(&layers) {
        let mut under = String::new();
        shadows_under(&mut defs, &mut under, surface, width, height, warmth);
        under
    } else {
        String::new()
    };
    // Pictures are laid under this drawing (`pictures`): what the skin puts
    // under one must not be drawn here, over it.
    let covered = if plain {
        0
    } else {
        layers
            .iter()
            .position(|l| {
                l.get("image").is_some() && l.get("fit").and_then(Value::as_str) != Some("tile")
            })
            .unwrap_or(0)
    };
    for (id, layer) in layers.into_iter().enumerate().skip(covered) {
        match layer {
            Value::String(text) => {
                if let Some(color) = Color::parse(text) {
                    let (hex, alpha) = paint(color, warmth);
                    let _ = write!(
                        body,
                        r#"<rect width="{width}" height="{height}" fill="{hex}" fill-opacity="{alpha}"/>"#
                    );
                }
            }
            Value::Object(map) => {
                if let Some(linear) = map.get("linear") {
                    let colors = colors_of(linear.get("colors"));
                    if colors.len() < 2 {
                        continue;
                    }
                    let a = num(linear.get("angle")).unwrap_or(180.0).to_radians();
                    let (dx, dy) = (a.sin(), -a.cos());
                    let _ = write!(
                        defs,
                        r#"<linearGradient id="g{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">"#,
                        round((1.0 - dx) / 2.0 * width),
                        round((1.0 - dy) / 2.0 * height),
                        round((1.0 + dx) / 2.0 * width),
                        round((1.0 + dy) / 2.0 * height)
                    );
                    stops(&mut defs, &colors, linear.get("stops"), warmth);
                    defs.push_str("</linearGradient>");
                } else if let Some(radial) = map.get("radial") {
                    let colors = colors_of(radial.get("colors"));
                    if colors.len() < 2 {
                        continue;
                    }
                    let center = colors_center(radial.get("center"));
                    let r = round(
                        (width.max(height) * num(radial.get("radius")).unwrap_or(0.5)).max(1.0),
                    );
                    let _ = write!(
                        defs,
                        r#"<radialGradient id="g{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{r}">"#,
                        round(center.0 * width),
                        round(center.1 * height)
                    );
                    stops(&mut defs, &colors, radial.get("stops"), warmth);
                    defs.push_str("</radialGradient>");
                } else if let Some(name) = map.get("image").and_then(Value::as_str) {
                    // A tiled picture repeats at its own size; the others
                    // lie under the fill as pictures (`pictures`).
                    if !plain
                        && map.get("fit").and_then(Value::as_str) == Some("tile")
                        && let Some(bytes) = picture(name)
                        && let Some((w, h)) = picture_size(&bytes)
                    {
                        // The warm light multiplies the tile by the lamp.
                        let mut lit = String::new();
                        if warmth > 0.0 {
                            let lamp = crate::warm::tint(warmth);
                            let _ = write!(
                                defs,
                                r#"<filter id="w{id}" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="{:.4} 0 0 0 0 0 {:.4} 0 0 0 0 0 {:.4} 0 0 0 0 0 1 0"/></filter>"#,
                                lamp.r, lamp.g, lamp.b
                            );
                            lit = format!(r#" filter="url(#w{id})""#);
                        }
                        let _ = write!(
                            defs,
                            r#"<pattern id="p{id}" patternUnits="userSpaceOnUse" width="{w}" height="{h}"><image width="{w}" height="{h}"{lit} href="{}"/></pattern>"#,
                            data_url(&bytes)
                        );
                        let _ = write!(
                            body,
                            r#"<rect width="{width}" height="{height}" fill="url(#p{id})"/>"#
                        );
                    }
                    continue;
                } else if let Some(p) = map.get("pattern") {
                    if !plain {
                        pattern(&mut defs, &mut body, id, p, width, height, warmth);
                    }
                    continue;
                } else {
                    continue;
                }
                let _ = write!(
                    body,
                    r#"<rect width="{width}" height="{height}" fill="url(#g{id})"/>"#
                );
            }
            _ => {}
        }
    }
    let gloss = num(surface.get("gloss")).unwrap_or(0.0).clamp(0.0, 1.0);
    if gloss > 0.0 {
        let _ = write!(
            defs,
            r##"<linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="{}"/><stop offset="1" stop-color="#fff" stop-opacity="{}"/></linearGradient>"##,
            0.9 * gloss,
            0.12 * gloss
        );
        // Inset and round as the box is (`SurfaceDecoration._gloss`).
        let shine = height * 0.5 - 1.0;
        let radius = num(surface.get("shineRadius").or_else(|| surface.get("radius")))
            .unwrap_or(0.0)
            .clamp(0.0, (height / 2.0).min(width / 2.0));
        let inset = (width * 0.04).min(radius);
        let right = width - inset;
        let top = radius.min(shine).max(0.0);
        let bottom = (radius / 2.0).min(shine - top).max(0.0);
        let _ = write!(
            body,
            r#"<path d="M{inset} {a}Q{inset} 1 {b} 1H{c}Q{right} 1 {right} {a}V{d}Q{right} {end} {e} {end}H{f}Q{inset} {end} {inset} {d}Z" fill="url(#gloss)"/>"#,
            a = round(1.0 + top),
            b = round(inset + top),
            c = round(right - top),
            d = round(1.0 + shine - bottom),
            e = round(right - bottom),
            f = round(inset + bottom),
            end = round(1.0 + shine),
        );
    }
    if let Some(bevel) = surface.get("bevel") {
        drawn_bevel(
            &mut body,
            bevel,
            border_covers(surface),
            width,
            height,
            warmth,
        );
    }
    if body.is_empty() {
        return None;
    }
    body.insert_str(0, &under);
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs>{defs}</defs>{body}</svg>"#
    ))
}

/// Whether no layer of a fill hides what is under it.
fn see_through(layers: &[&Value]) -> bool {
    let translucent = |c: &Color| c.a < 0.99;
    layers.iter().all(|layer| match layer {
        Value::String(text) => Color::parse(text).is_none_or(|c| translucent(&c)),
        Value::Object(map) => ["linear", "radial"]
            .iter()
            .filter_map(|kind| map.get(*kind))
            .all(|g| colors_of(g.get("colors")).iter().any(translucent)),
        _ => true,
    })
}

/// The surface's shadows and glow as they show through a see-through fill:
/// the Flutter app paints each under the whole box, where CSS `box-shadow`
/// (`edges`) paints only outside it.
fn shadows_under(
    defs: &mut String,
    body: &mut String,
    surface: &Map<String, Value>,
    width: f64,
    height: f64,
    warmth: f64,
) {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).and_then(Color::parse);
    let shadows = surface
        .get("shadow")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let color = text(s.get("color")).or_else(|| Color::parse("#00000040"))?;
            let at = |key| num(s.get(key)).unwrap_or(0.0).clamp(-100.0, 100.0);
            Some((color, at("x"), at("y"), at("blur").max(0.0), at("spread")))
        })
        .chain(text(surface.get("glow")).map(|glow| (glow, 0.0, 0.0, 16.45, 1.0)));
    // A skin's few; more would only cost time.
    for (i, (color, x, y, blur, spread)) in shadows.take(8).enumerate() {
        let (hex, alpha) = paint(color, warmth);
        // Flutter's `Shadow.convertRadiusToSigma`.
        let sigma = blur * 0.57735 + 0.5;
        let _ = write!(
            defs,
            r#"<filter id="s{i}" filterUnits="userSpaceOnUse" x="-200" y="-200" width="{}" height="{}"><feGaussianBlur stdDeviation="{}"/></filter>"#,
            width + 400.0,
            height + 400.0,
            round(sigma)
        );
        let _ = write!(
            body,
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{hex}" fill-opacity="{alpha}" filter="url(#s{i})"/>"#,
            x - spread,
            y - spread,
            (width + 2.0 * spread).max(0.0),
            (height + 2.0 * spread).max(0.0)
        );
    }
}

/// Whether a border all round lies over the whole of the bevel's outer pair.
/// The Flutter app paints the border over the bevel on the same pixels; a
/// view's border lies outside what is in it, so the pair goes into the
/// border's colours (`edges`) instead of the fill.
fn border_covers(surface: &Map<String, Value>) -> bool {
    let border = match surface.get("border") {
        Some(Value::String(_)) => Some(1.0),
        Some(Value::Object(b)) if b.get("sides").is_none() => {
            Some(num(b.get("width")).unwrap_or(1.0))
        }
        _ => None,
    };
    let bevel = surface
        .get("bevel")
        .filter(|b| b.get("light").is_some() && b.get("dark").is_some())
        .map(|b| num(b.get("width")).unwrap_or(1.0).clamp(0.5, 16.0));
    matches!((border, bevel), (Some(border), Some(bevel)) if border >= bevel)
}

/// `top` painted over `under`, either of them see-through.
fn layered(top: Color, under: Color) -> Color {
    let a = top.a + under.a * (1.0 - top.a);
    if a == 0.0 {
        return top;
    }
    let mix = |t: f64, u: f64| (t * top.a + u * under.a * (1.0 - top.a)) / a;
    Color {
        r: mix(top.r, under.r),
        g: mix(top.g, under.g),
        b: mix(top.b, under.b),
        a,
    }
}

/// A bevel's lit and shaded edges (`_paintBevel`): the outer pair, then
/// the inner pair one width in; swapped when the bevel is sunken. Under a
/// `covered` border only the inner pair is drawn, at the fill's edge.
fn drawn_bevel(
    body: &mut String,
    bevel: &Value,
    covered: bool,
    width: f64,
    height: f64,
    warmth: f64,
) {
    let color = |key: &str| {
        bevel
            .get(key)
            .and_then(Value::as_str)
            .and_then(Color::parse)
    };
    let (Some(light), Some(dark)) = (color("light"), color("dark")) else {
        return;
    };
    let w = num(bevel.get("width")).unwrap_or(1.0).clamp(0.5, 16.0);
    let sunk = bevel.get("sunken") == Some(&Value::Bool(true));
    let mut edge = |inset: f64, lit: Color, shade: Color| {
        let (lit, shade) = if sunk { (shade, lit) } else { (lit, shade) };
        let (x, y, wide, high) = (inset, inset, width - inset * 2.0, height - inset * 2.0);
        for (color, (rx, ry, rw, rh)) in [
            (lit, (x, y, wide, w)),
            (lit, (x, y, w, high)),
            (shade, (x, y + high - w, wide, w)),
            (shade, (x + wide - w, y, w, high)),
        ] {
            let (hex, alpha) = paint(color, warmth);
            let _ = write!(
                body,
                r#"<rect x="{rx}" y="{ry}" width="{rw}" height="{rh}" fill="{hex}" fill-opacity="{alpha}"/>"#
            );
        }
    };
    if !covered {
        edge(0.0, light, dark);
    }
    if let (Some(inner_light), Some(inner_dark)) = (color("innerLight"), color("innerDark")) {
        edge(if covered { 0.0 } else { w }, inner_light, inner_dark);
    }
}

/// A picture of a skin laid under its fill: what `Skins.pictures` answers.
pub(crate) struct Picture {
    pub(crate) name: String,
    pub(crate) fit: String,
    pub(crate) opacity: f64,
    pub(crate) focus: (f64, f64),
}

/// The pictures among [surface]'s fill layers that fill the box (cover,
/// contain or fill), bottom first; tiled ones are in the SVG.
pub(crate) fn pictures(surface: &Map<String, Value>) -> Vec<Picture> {
    let layers: Vec<&Value> = match surface.get("fill") {
        Some(Value::Array(list)) => list.iter().collect(),
        Some(one) => vec![one],
        None => vec![],
    };
    layers
        .into_iter()
        .filter_map(|layer| {
            let name = layer.get("image")?.as_str()?;
            let fit = layer.get("fit").and_then(Value::as_str).unwrap_or("cover");
            if fit == "tile" {
                return None;
            }
            let focus = colors_center(layer.get("focus"));
            Some(Picture {
                name: name.to_owned(),
                fit: if ["contain", "fill"].contains(&fit) {
                    fit
                } else {
                    "cover"
                }
                .to_owned(),
                opacity: num(layer.get("opacity")).unwrap_or(1.0).clamp(0.0, 1.0),
                focus: (focus.0.clamp(0.0, 1.0), focus.1.clamp(0.0, 1.0)),
            })
        })
        .collect()
}

/// The layers under a first picture that does not hide them (`contain`,
/// or see-through), as a drawing to lay under the pictures; it stretches
/// to any box. The warm light lies over it as over the pictures.
pub(crate) fn under_pictures(surface: &Map<String, Value>) -> Option<String> {
    let Some(Value::Array(layers)) = surface.get("fill") else {
        return None;
    };
    let at = layers.iter().position(|l| {
        l.get("image").is_some() && l.get("fit").and_then(Value::as_str) != Some("tile")
    })?;
    let first = &layers[at];
    let shows = first.get("fit").and_then(Value::as_str) == Some("contain")
        || num(first.get("opacity")).is_some_and(|o| o < 1.0);
    if at == 0 || !shows {
        return None;
    }
    let under = Map::from_iter([("fill".to_owned(), Value::Array(layers[..at].to_vec()))]);
    let drawn = svg(&under, 1000.0, 1000.0, true, 0.0, &|_| None)?;
    Some(drawn.replacen("<svg ", r#"<svg preserveAspectRatio="none" "#, 1))
}

/// The width and height of a PNG, a JPEG or a WebP, from its header.
fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let le = |at: usize, n: usize| {
        let part = bytes.get(at..at + n)?;
        Some(part.iter().rev().fold(0u32, |v, &b| v << 8 | u32::from(b)))
    };
    let be16 = |at: usize| {
        Some(u32::from(u16::from_be_bytes(
            bytes.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let be = |at: usize| Some(be16(at)? << 16 | be16(at + 2)?);
        return Some((be(16)?, be(20)?));
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12)? == b"WEBP" {
        return match bytes.get(12..16)? {
            b"VP8 " => Some((le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff)),
            b"VP8L" => {
                let v = le(21, 4)?;
                Some(((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1))
            }
            b"VP8X" => Some((le(24, 3)? + 1, le(27, 3)? + 1)),
            _ => None,
        };
    }
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    // The segments of a JPEG, up to the one that starts a frame.
    let mut at = 2;
    while *bytes.get(at)? == 0xff {
        let marker = *bytes.get(at + 1)?;
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            return Some((be16(at + 7)?, be16(at + 5)?));
        }
        at += 2 + be16(at + 2)? as usize;
    }
    None
}

/// [bytes] as a `data:` URL of the picture's kind, by how it starts.
pub(crate) fn data_url(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let kind = match bytes {
        [0x89, b'P', ..] => "png",
        [b'<', ..] => "svg+xml",
        [b'R', b'I', b'F', b'F', ..] => "webp",
        _ => "jpeg",
    };
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 32);
    out.push_str("data:image/");
    out.push_str(kind);
    out.push_str(";base64,");
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= chunk.len() {
                char::from(DIGITS[(n >> shift) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

/// A coordinate to a hundredth of a point.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn colors_center(value: Option<&Value>) -> (f64, f64) {
    let list = value.and_then(Value::as_array);
    let at = |i: usize| {
        list.and_then(|l| l.get(i))
            .and_then(Value::as_f64)
            .unwrap_or(0.5)
    };
    (at(0), at(1))
}

/// The edges of a surface: CSS `box-shadow` of its shadows, its border's
/// colour, width and sides (all four when none are named) and its own
/// corner radius.
pub(crate) struct Edges {
    pub(crate) shadow: String,
    pub(crate) border: Option<String>,
    /// The bottom and right border's colour, where it is not `border`'s.
    pub(crate) border_end: Option<String>,
    pub(crate) border_width: f64,
    pub(crate) sides: Vec<String>,
    pub(crate) radius: Option<f64>,
}

pub(crate) fn edges(surface: &Map<String, Value>, warmth: f64) -> Edges {
    let css = |c: Color| warm_color(c, warmth).hex();
    let shadows = surface.get("shadow").and_then(Value::as_array);
    let shadow = shadows
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let color = s
                .get("color")
                .and_then(Value::as_str)
                .and_then(Color::parse)
                .or_else(|| Color::parse("#00000040"))?;
            Some(format!(
                "{}px {}px {}px {}px {}",
                num(s.get("x")).unwrap_or(0.0),
                num(s.get("y")).unwrap_or(0.0),
                num(s.get("blur")).unwrap_or(0.0).clamp(0.0, 100.0),
                num(s.get("spread")).unwrap_or(0.0).clamp(-100.0, 100.0),
                css(color)
            ))
        })
        // A glow: a soft ring of its colour round the box.
        .chain(
            surface
                .get("glow")
                .and_then(Value::as_str)
                .and_then(Color::parse)
                .map(|glow| format!("0px 0px 20px 1px {}", css(glow))),
        )
        .collect::<Vec<_>>()
        .join(", ");
    let (border, border_width, sides) = match surface.get("border") {
        Some(Value::String(c)) => (Color::parse(c).map(css), 1.0, vec![]),
        Some(Value::Object(b)) => (
            b.get("color")
                .and_then(Value::as_str)
                .and_then(Color::parse)
                .map(css),
            num(b.get("width")).unwrap_or(1.0).clamp(0.0, 16.0),
            b.get("sides")
                .and_then(Value::as_array)
                .map(|s| {
                    s.iter()
                        .filter_map(Value::as_str)
                        .filter(|s| ["top", "bottom", "left", "right"].contains(s))
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
        ),
        _ => (None, 1.0, vec![]),
    };
    let (mut border, mut border_end) = (border, None);
    if border_covers(surface) {
        let bevel = &surface["bevel"];
        let color = |v: Option<&Value>| v.and_then(Value::as_str).and_then(Color::parse);
        let line = surface.get("border");
        let line = color(line).or_else(|| color(line.and_then(|b| b.get("color"))));
        if let (Some(line), Some(light), Some(dark)) =
            (line, color(bevel.get("light")), color(bevel.get("dark")))
        {
            let sunk = bevel.get("sunken") == Some(&Value::Bool(true));
            let (light, dark) = if sunk { (dark, light) } else { (light, dark) };
            border = Some(css(layered(line, light)));
            border_end = Some(css(layered(line, dark)));
        }
    }
    Edges {
        shadow,
        border,
        border_end,
        border_width,
        sides,
        radius: num(surface.get("radius")).map(|r| r.clamp(0.0, 64.0)),
    }
}

/// [svg] (one of this module's documents) placed at `x`, `y` of another,
/// its ids given [prefix] so they keep apart from the other's.
fn nested(svg: &str, prefix: &str, x: f64, y: f64) -> String {
    svg.replacen(
        "<svg ",
        &format!(r#"<svg x="{}" y="{}" "#, round(x), round(y)),
        1,
    )
    .replace(r#"id=""#, &format!(r#"id="{prefix}"#))
    .replace("url(#", &format!("url(#{prefix}"))
    .replace(r##"href="#"##, &format!(r##"href="#{prefix}"##))
}

/// A side of a skin drawn as a tiny window [width] × [height] points
/// (`SkinCard._drawn`): its background, menu bar and title bar with three
/// window boxes, a video card and its two buttons, as an SVG document;
/// none when the side lacks the colours every skin has.
pub(crate) fn preview(
    side: &Value,
    dark: bool,
    width: f64,
    height: f64,
    picture: &dyn Fn(&str) -> Option<std::borrow::Cow<'static, [u8]>>,
) -> Option<String> {
    if !(width >= 40.0 && height >= 40.0 && width <= 1024.0 && height <= 1024.0) {
        return None;
    }
    let tokens = crate::skin_theme::tokens(side, dark)?;
    let warmth = crate::warm::warmth();
    let token = |key: &str| {
        tokens
            .get(key)
            .and_then(Value::as_str)
            .and_then(Color::parse)
            .map(|c| paint(c, warmth))
    };
    let length = |key: &str, most: f64| {
        tokens
            .get(key)
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str()?.trim_end_matches("px").parse().ok())
            })
            .unwrap_or(most)
            .clamp(0.0, most)
    };
    let (page, _) = token("background")?;
    let (text, _) = token("foreground")?;
    let mut body = String::new();
    let ids = std::cell::Cell::new(0);
    // A part's surface in a box, clipped to its corners; [fallback] fills
    // the box when the skin has no such surface.
    let boxed = |body: &mut String,
                 part: &str,
                 fallback: &str,
                 x: f64,
                 y: f64,
                 w: f64,
                 h: f64,
                 r: f64| {
        ids.set(ids.get() + 1);
        let clip = format!("c{}", ids.get());
        let _ = write!(
            body,
            r#"<clipPath id="{clip}"><rect x="{}" y="{}" width="{}" height="{h}" rx="{r}"/></clipPath><g clip-path="url(#{clip})">"#,
            round(x),
            round(y),
            round(w)
        );
        match surface(side, part).and_then(|s| svg(&s, w, h, true, warmth, picture)) {
            Some(drawn) => body.push_str(&nested(&drawn, &format!("s{}", ids.get()), x, y)),
            None => {
                let _ = write!(
                    body,
                    r#"<rect x="{}" y="{}" width="{}" height="{h}" fill="{fallback}"/>"#,
                    round(x),
                    round(y),
                    round(w)
                );
            }
        }
        body.push_str("</g>");
    };
    let _ = write!(
        body,
        r#"<rect width="{width}" height="{height}" fill="{page}"/>"#
    );
    if let Some(window) = surface(side, "window") {
        for (i, p) in pictures(&window).into_iter().enumerate() {
            let Some(bytes) = picture(&p.name) else {
                continue;
            };
            let aspect = match p.fit.as_str() {
                "contain" => "xMidYMid meet",
                "fill" => "none",
                _ => "xMidYMid slice",
            };
            let _ = write!(
                body,
                r#"<image id="w{i}" width="{width}" height="{height}" opacity="{}" preserveAspectRatio="{aspect}" href="{}"/>"#,
                p.opacity,
                data_url(&bytes)
            );
        }
        if let Some(drawn) = svg(&window, width, height, true, warmth, picture) {
            body.push_str(&nested(&drawn, "w", 0.0, 0.0));
        }
    }
    let mut y = 0.0;
    let menu = length("menubar-height", 60.0) > 0.0;
    let menu_top = tokens.get("menubar-top").and_then(Value::as_u64) == Some(1);
    let menu_bar = |body: &mut String, y: f64| {
        let fill = token("menubar").map_or(page.clone(), |c| c.0);
        boxed(body, "menuBar", &fill, 0.0, y, width, 9.0, 0.0);
        let (ink, _) = token("menubar-foreground").unwrap_or((text.clone(), 1.0));
        for i in 0..3 {
            let _ = write!(
                body,
                r#"<rect x="{}" y="{}" width="12" height="2" fill="{ink}"/>"#,
                5.0 + 17.0 * f64::from(i),
                y + 3.5
            );
        }
    };
    if menu && menu_top {
        menu_bar(&mut body, y);
        y += 9.0;
    }
    let titled = length("titlebar-height", 60.0) > 0.0;
    let bar_fill = token(if titled { "titlebar" } else { "topbar" }).map_or(page.clone(), |c| c.0);
    boxed(
        &mut body,
        if titled { "titleBar" } else { "topBar" },
        &bar_fill,
        0.0,
        y,
        width,
        14.0,
        0.0,
    );
    let (title_ink, _) = token(if titled {
        "titlebar-foreground"
    } else {
        "foreground"
    })?;
    let (box_ink, _) = token(if titled {
        "window-button-icon"
    } else {
        "foreground"
    })?;
    let _ = write!(
        body,
        r#"<rect x="5" y="{}" width="22" height="3" fill="{title_ink}"/>"#,
        y + 5.5
    );
    for i in 1..=3 {
        let _ = write!(
            body,
            r#"<rect x="{}" y="{}" width="5" height="5" fill="none" stroke="{box_ink}"/>"#,
            width - 9.0 * f64::from(i) + 0.5,
            y + 4.5
        );
    }
    y += 14.0;
    if menu && !menu_top {
        menu_bar(&mut body, y);
        y += 9.0;
    }
    let (card_x, card_y) = (8.0, y + 8.0);
    let card_w = (width - 16.0 - 8.0 - 34.0).max(8.0);
    let card_h = (height - card_y - 8.0).max(16.0);
    let card_fill = token("card").map_or(page.clone(), |c| c.0);
    boxed(
        &mut body,
        "card",
        &card_fill,
        card_x,
        card_y,
        card_w,
        card_h,
        length("radius-lg", 8.0),
    );
    let _ = write!(
        body,
        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{text}" fill-opacity="0.18"/><rect x="{}" y="{}" width="{}" height="3" fill="{text}"/>"#,
        card_x + 4.0,
        card_y + 4.0,
        round(card_w - 8.0),
        round((card_h - 15.0).max(1.0)),
        length("radius-thumbnail", 4.0),
        card_x + 4.0,
        round(card_y + card_h - 7.0),
        40f64.min(card_w - 8.0)
    );
    let radius = length("radius", 6.0);
    let (accent, _) = token("primary")?;
    let button_x = width - 8.0 - 34.0;
    boxed(
        &mut body,
        "button",
        &page,
        button_x,
        height - 36.0,
        34.0,
        12.0,
        radius,
    );
    boxed(
        &mut body,
        "primaryButton",
        &accent,
        button_x,
        height - 20.0,
        34.0,
        12.0,
        radius,
    );
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{body}</svg>"#
    ))
}

/// Lumtub's earlier look in the same frame (`SkinCard._drawn` with no
/// skin): a white page with a heading, a block and a button, in the light
/// zinc greys whatever is chosen now.
pub(crate) fn legacy_preview(width: f64, height: f64) -> String {
    if !(width >= 60.0 && height >= 60.0 && width <= 1024.0 && height <= 1024.0) {
        return String::new();
    }
    let warmth = crate::warm::warmth();
    let ink = |hex: &str| Color::parse(hex).map_or_else(String::new, |c| paint(c, warmth).0);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="{}"/><rect x="10" y="10" width="40" height="6" rx="2" fill="{text}" fill-opacity="0.7"/><rect x="10" y="24" width="{}" height="{}" rx="4" fill="{}"/><rect x="10" y="{}" width="34" height="12" rx="4" fill="{text}"/></svg>"#,
        ink("#ffffff"),
        round(width - 20.0),
        round(height - 54.0),
        ink("#f4f4f5"),
        round(height - 22.0),
        text = ink("#18181b"),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn layers_become_one_svg_bottom_first() {
        let side = json!({"window": {"background": [
            {"linear": {"angle": 180, "colors": ["#eefaf5", "#d6f0e4"]}},
            {"radial": {"center": [1.0, 1.0], "radius": 0.6, "colors": ["#ffffffaa", "#ffffff00"]}},
            {"pattern": {"type": "dots", "color": "#ffffff80", "spacing": 7, "size": 1}},
            {"pattern": {"type": "noise", "color": "#2a78670c", "spacing": 2.5, "size": 1}}
        ]}});
        let s = surface(&side, "window").expect("window");
        let drawn = svg(&s, 200.0, 100.0, false, 0.0, &|_| None).expect("svg");
        let at = |what: &str| drawn.find(what).expect(what);
        assert!(at("url(#g0)") < at("url(#g1)"));
        assert!(at("url(#g1)") < at("url(#p2)"));
        assert!(at("url(#p2)") < at("url(#p3)"));
        assert!(drawn.contains(r#"y1="0" x2="100" y2="100""#), "{drawn}");
        assert!(drawn.contains(r#"cx="200" cy="100" r="120""#));
        let plain = svg(&s, 200.0, 100.0, true, 0.0, &|_| None).expect("svg");
        assert!(!plain.contains("<pattern"));
        assert_eq!(svg(&s, 0.0, 100.0, false, 0.0, &|_| None), None);
    }

    #[test]
    fn a_turned_grain_covers_the_box_to_its_corners() {
        let side = json!({"window": {"background": [
            {"pattern": {"type": "grain", "color": "#000000", "spacing": 20, "angle": 90}}
        ]}});
        let s = surface(&side, "window").expect("window");
        let drawn = svg(&s, 400.0, 100.0, false, 0.0, &|_| None).expect("svg");
        assert!(
            drawn.contains(r#"<rect x="-100" y="-250.0" width="600""#),
            "{drawn}"
        );
    }

    #[test]
    fn shadows_show_through_a_see_through_fill_only() {
        let draw = |fill: &str| {
            let skin =
                json!({"fill": fill, "shadow": [{"color": "#00000040", "y": 8, "blur": 20}]});
            svg(skin.as_object().unwrap(), 10.0, 10.0, false, 0.0, &|_| None).unwrap()
        };
        assert!(draw("#ffffff80").contains("feGaussianBlur"));
        assert!(!draw("#ffffff").contains("feGaussianBlur"));
    }

    #[test]
    fn a_gradient_name_is_filled_with_its_gradient() {
        let fill = json!([
            "#123456",
            {"linear": {"angle": 90, "colors": ["#000000", "#ff0000", "#ffffff"], "stops": [0, 0.25, 1]}}
        ]);
        assert_eq!(
            text_gradient(&fill, 0.0).unwrap(),
            "linear-gradient(90deg, #000000 0%, #ff0000 25%, #ffffff 100%)"
        );
        let even = json!({"linear": {"colors": ["#000000", "#ffffff"]}});
        assert_eq!(
            text_gradient(&even, 0.0).unwrap(),
            "linear-gradient(180deg, #000000 0%, #ffffff 100%)"
        );
        assert!(text_gradient(&json!("#fff"), 0.0).is_none());
        assert!(text_gradient(&json!({"radial": {"colors": ["#000", "#fff"]}}), 0.0).is_none());
    }

    #[test]
    fn a_gradient_name_is_cut_into_bands() {
        let fill = json!({"linear": {"angle": 180, "colors": ["#000000", "#ffffff"]}});
        let (bands, across) = text_bands(&fill, 2, 0.0).unwrap();
        assert_eq!(bands, ["#404040", "#bfbfbf"]);
        assert!(!across);
        assert!(text_bands(&json!("#fff"), 2, 0.0).is_none());
    }

    #[test]
    fn what_lies_under_a_picture_is_not_drawn_over_it() {
        let surface = serde_json::json!({"fill": [
            "#102030",
            {"image": "day.jpg", "fit": "cover"},
            "#40506080",
        ]});
        let surface = surface.as_object().unwrap();
        let draw = |plain| svg(surface, 10.0, 10.0, plain, 0.0, &|_| None).unwrap();
        assert!(!draw(false).contains("#102030"));
        assert!(draw(false).contains("#405060"));
        // Without the pictures the colour under them is the fill.
        assert!(draw(true).contains("#102030"));
    }

    #[test]
    fn pictures_become_data_urls() {
        assert_eq!(data_url(b"\x89PN"), "data:image/png;base64,iVBO");
        assert_eq!(data_url(b"Ma"), "data:image/jpeg;base64,TWE=");
        assert_eq!(data_url(b"M"), "data:image/jpeg;base64,TQ==");
        let jpeg = [0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 2, 0, 3];
        assert_eq!(picture_size(&jpeg), Some((3, 2)));
        let side = json!({"window": {"background": [
            "#e9eff5",
            {"image": "day.jpg", "fit": "cover", "focus": [0.2, 0.8]},
            {"image": "hex.png", "fit": "tile"}
        ]}});
        let s = surface(&side, "window").expect("window");
        let found = pictures(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].fit.as_str()),
            ("day.jpg", "cover")
        );
        assert_eq!(found[0].focus, (0.2, 0.8));
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&[0, 0, 0, 24, 0, 0, 0, 12]);
        let png: &'static [u8] = Box::leak(png.into_boxed_slice());
        let drawn = svg(&s, 100.0, 50.0, false, 0.0, &|name| {
            (name == "hex.png").then_some(std::borrow::Cow::Borrowed(png))
        })
        .expect("svg");
        assert!(
            drawn.contains(r#"width="24" height="12"><image"#),
            "{drawn}"
        );
    }

    #[test]
    fn hover_takes_the_place_of_the_fill_and_shadow_only() {
        let side = json!({"cards": {"video": {
            "fill": "#fbfefd",
            "border": "#d5e8e4",
            "shadow": [{"color": "#2a786721", "x": 0, "y": 8, "blur": 22}],
            "hover": {"fill": "#ffffff", "shadow": [{"color": "#00000040", "y": 12, "blur": 28}]}
        }}});
        let hover = surface(&side, "card:hover").expect("hover");
        assert_eq!(hover["fill"], "#ffffff");
        let e = edges(&hover, 0.0);
        assert_eq!(e.shadow, "0px 12px 28px 0px #00000040");
        assert_eq!(e.border.as_deref(), Some("#d5e8e4"));
        assert!(e.sides.is_empty());
        assert_eq!(
            surface(&side, "card:pressed").expect("pressed")["fill"],
            "#ffffff"
        );
        // A focused card without a look of its own takes the hover look.
        assert_eq!(
            surface(&side, "card:focused").expect("focused")["fill"],
            "#ffffff"
        );
        assert!(surface(&side, "card:dragged").is_none());
        assert!(surface(&side, "nothing").is_none());
    }

    #[test]
    fn a_pressed_bevel_sinks_and_window_buttons_fall_back_to_the_shared_look() {
        let side = json!({"window": {"titleBar": {"buttons": {
            "surface": {"fill": "#c0c0c0", "bevel": {"light": "#ffffff", "dark": "#000000"}},
            "close": {"fill": "#e81123"}
        }}}});
        let pressed = surface(&side, "minimizeButton:pressed").expect("pressed");
        assert_eq!(pressed["fill"], "#c0c0c0");
        assert_eq!(pressed["bevel"]["sunken"], true);
        assert_eq!(
            surface(&side, "closeButton").expect("close")["fill"],
            "#e81123"
        );
        assert!(surface(&side, "titleBarInactive").is_none());
    }

    #[test]
    fn a_border_over_a_bevel_takes_its_colours() {
        let side = serde_json::json!({
            "colors": {"accent": "#ff0000"},
            "logo": {"text": "X"},
            "cards": {"video": {
                "fill": "#000000",
                "border": "#00000080",
                "bevel": {"light": "#ffffff", "dark": "#000000", "width": 1}
            }}
        });
        let card = surface(&side, "card").unwrap();
        let e = edges(&card, 0.0);
        assert_eq!(e.border.as_deref(), Some("#7f7f7f"));
        assert_eq!(e.border_end.as_deref(), Some("#000000"));
        let drawn = svg(&card, 10.0, 10.0, false, 0.0, &|_| None).unwrap();
        assert!(!drawn.contains("#ffffff"));
        // A logo without a badge of its own is the accent with a shine.
        let badge = surface(&side, "logoBadge").unwrap();
        assert_eq!(badge["fill"], "#ff0000");
        assert_eq!(badge["gloss"], 0.5);
    }

    #[test]
    fn every_skin_draws_its_surfaces() {
        let skins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skins");
        let mut drawn = 0;
        for entry in std::fs::read_dir(skins).expect("skins") {
            let Ok(source) =
                std::fs::read_to_string(entry.expect("entry").path().join("skin.jsonc"))
            else {
                continue;
            };
            let skin = lumtub_settings::skin_tsx::read(&source).expect("skin");
            let side = lumtub_settings::skin_tsx::side(&skin, "desktop", "light");
            for part in [
                "window",
                "titleBar",
                "menuBar",
                "topBar",
                "card",
                "panel",
                "button:hover",
                "closeButton:pressed",
                "titleBarInactive",
            ] {
                if let Some(s) = surface(&side, part)
                    && let Some(svg) = svg(&s, 300.0, 200.0, false, 0.5, &|_| None)
                {
                    assert!(svg.len() < 64 * 1024, "{part}: {} bytes", svg.len());
                    drawn += 1;
                }
            }
        }
        assert!(drawn > 100, "only {drawn} surfaces drawn");
    }

    #[test]
    fn layers_under_a_contained_picture_are_drawn_below_it() {
        let surface = serde_json::json!({
            "fill": ["#102030", {"image": "a.png", "fit": "contain"}]
        });
        let drawn = under_pictures(surface.as_object().unwrap()).unwrap();
        assert!(drawn.contains("#102030"));
        let covering = serde_json::json!({"fill": ["#102030", {"image": "a.png"}]});
        assert!(under_pictures(covering.as_object().unwrap()).is_none());
    }
}
