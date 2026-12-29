//! What a skin puts under the picture on the watch page (`player`): the
//! frame round it, the LCD display of the late-90s media players
//! (lib/ui/skin_lcd.dart) and the deck, a player body of its own
//! (lib/ui/skin_deck.dart). The deck and the display's meter are drawn
//! here as SVG documents, which the page places.

use std::fmt::Write as _;

use nsh_core::prelude::*;
use serde_json::Value;

use crate::skin_paint::paint;
use crate::skin_theme::{Color, contrast};

/// How far the deck's and its buttons' pictures reach past their box, for
/// the shadow and the glow.
const BLEED: f64 = 12.0;
/// The meter's bars and rows.
const BARS: u32 = 14;
const ROWS: u32 = 9;
const METER: (f64, f64) = (84.0, 36.0);

/// A skin's `player`, as `Skins.player` answers it.
#[derive(Debug, Clone, JsObject)]
pub struct SkinPlayer {
    /// "lcd", "deck" or "default".
    pub style: String,
    /// Whether a frame surrounds the picture and the display.
    pub framed: bool,
    pub lcd_text: String,
    /// The text's glow: its colour at 0.6.
    pub lcd_glow: String,
    /// The time and total beside the channel: the text at 0.75.
    pub lcd_dim: String,
    pub lcd_accent: String,
    pub lcd_font: String,
    pub spectrum: bool,
    /// The deck's height, 0 without one.
    pub height: f64,
    /// Its shape's room at each end, and above and below what is on it.
    pub ends: f64,
    pub top: f64,
    pub bottom: f64,
    /// The play button's and the others' size.
    pub play: f64,
    pub small: f64,
    pub screen_text: String,
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn colour(value: &Value, key: &str, or: &str) -> Color {
    text(value, key)
        .and_then(Color::parse)
        .or_else(|| Color::parse(or))
        .unwrap_or(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        })
}

fn colours(value: &Value, key: &str, or: &[&str]) -> Vec<Color> {
    let own: Vec<Color> = value
        .get(key)
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .take(8)
                .filter_map(|c| c.as_str().and_then(Color::parse))
                .collect()
        })
        .unwrap_or_default();
    if own.is_empty() {
        or.iter().filter_map(|c| Color::parse(c)).collect()
    } else {
        own
    }
}

const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

/// `fg` if it stands out `min` times from each of `grounds`, else black or
/// white (`Skin.readableOnAll`).
fn readable_on(fg: Color, grounds: &[Color], min: f64) -> Color {
    let worst = |c: Color| {
        grounds
            .iter()
            .map(|&bg| contrast(c.lerp(bg, 1.0 - c.a), bg))
            .fold(f64::INFINITY, f64::min)
    };
    if worst(fg) >= min {
        fg
    } else if worst(WHITE) >= worst(BLACK) {
        WHITE
    } else {
        BLACK
    }
}

struct Deck {
    shape: &'static str,
    body: Vec<Color>,
    rim: Color,
    clear: f64,
    screen: Color,
    screen_text: Color,
    button: Vec<Color>,
    play: Vec<Color>,
    glyph: Color,
    play_glyph: Color,
    groove: Color,
    fill: Color,
    speakers: bool,
    glow: Option<Color>,
}

fn deck_of(side: &Value) -> Option<Deck> {
    let player = side.get("player")?;
    if text(player, "style") != Some("deck") {
        return None;
    }
    let empty = Value::Null;
    let d = player.get("deck").unwrap_or(&empty);
    let shape = ["capsule", "slab", "wave", "boombox", "oval"]
        .into_iter()
        .find(|s| text(d, "shape") == Some(*s))
        .unwrap_or("capsule");
    let button = colours(d, "button", &["#bfe8ff", "#2a7ad0"]);
    let play = colours(d, "play", &["#d8ffd0", "#2e9a2e"]);
    let under = |c: &[Color]| {
        let (first, last) = (c[0], c[c.len() - 1]);
        [last, last.lerp(first, 0.3)]
    };
    let screen = colour(d, "screen", "#0b3a66");
    Some(Deck {
        shape,
        body: colours(d, "body", &["#f6f8fa", "#c9d2dc", "#9aa6b4"]),
        rim: colour(d, "rim", "#7f8c9c"),
        clear: d
            .get("clear")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .clamp(0.0, 0.8),
        screen,
        screen_text: readable_on(colour(d, "screenText", "#9fe8ff"), &[screen], 4.5),
        glyph: readable_on(colour(d, "glyph", "#ffffff"), &under(&button), 3.0),
        play_glyph: readable_on(colour(d, "playGlyph", "#ffffff"), &under(&play), 3.0),
        groove: colour(d, "groove", "#5a6878"),
        fill: colour(d, "fill", "#3ab0ff"),
        speakers: d.get("speakers").and_then(Value::as_bool) == Some(true),
        glow: text(d, "glow").and_then(Color::parse),
        button,
        play,
    })
}

fn height_of(shape: &str) -> f64 {
    match shape {
        "boombox" => 96.0,
        "oval" => 82.0,
        _ => 70.0,
    }
}

pub(crate) fn player(side: &Value, warmth: f64) -> Option<SkinPlayer> {
    let p = side.get("player")?;
    let style = text(p, "style")
        .filter(|s| matches!(*s, "lcd" | "deck"))
        .unwrap_or("default");
    let css = |c: Color| {
        let (hex, alpha) = paint(c, warmth);
        if alpha >= 1.0 {
            hex
        } else {
            format!("{hex}{:02x}", (alpha * 255.0).round() as u8)
        }
    };
    let lcd_text = colour(p, "lcdText", "#7dff5a");
    let mut out = SkinPlayer {
        style: style.to_owned(),
        framed: p.get("frame").is_some_and(|f| !f.is_null()),
        lcd_text: css(lcd_text),
        lcd_glow: css(Color { a: 0.6, ..lcd_text }),
        lcd_dim: css(Color {
            a: 0.75,
            ..lcd_text
        }),
        lcd_accent: css(colour(p, "lcdAccent", "#ffb02e")),
        lcd_font: text(p, "lcdFont")
            .unwrap_or("VT323")
            .chars()
            .take(64)
            .collect(),
        spectrum: p.get("spectrum").and_then(Value::as_bool) != Some(false),
        height: 0.0,
        ends: 0.0,
        top: 0.0,
        bottom: 0.0,
        play: 0.0,
        small: 0.0,
        screen_text: String::new(),
    };
    if let Some(d) = deck_of(side) {
        let height = height_of(d.shape);
        let boombox = d.shape == "boombox";
        out.height = height;
        out.ends = if boombox || d.speakers {
            height * 0.86
        } else if matches!(d.shape, "capsule" | "oval") {
            height * 0.42
        } else {
            14.0
        };
        out.top = match d.shape {
            "boombox" => height * 0.24,
            "wave" => height * 0.16,
            _ => 0.0,
        };
        out.bottom = if boombox { height * 0.06 } else { 0.0 };
        out.play = height * if boombox { 0.5 } else { 0.62 };
        out.small = out.play * 0.7;
        out.screen_text = css(d.screen_text);
    }
    Some(out)
}

/// The most colours of a progress bar's gradient that are drawn.
const MAX_PROGRESS_STOPS: usize = 8;

/// One colour of a progress bar's gradient and its place along the track.
#[derive(Debug, Clone, JsObject)]
pub struct ProgressStop {
    pub color: String,
    /// 0 to 1.
    pub place: f64,
}

/// The gradient of the progress bar's played part, along the whole track,
/// under the warm light of [warmth]; empty for one colour
/// (`_progressStyle`).
pub(crate) fn progress_gradient(side: &Value, warmth: f64) -> Vec<ProgressStop> {
    gradient_stops(side, warmth).unwrap_or_default()
}

fn gradient_stops(side: &Value, warmth: f64) -> Option<Vec<ProgressStop>> {
    let paint = match side.get("player")?.get("progress")? {
        Value::Array(list) => list.last()?,
        one => one,
    };
    let gradient = paint.get("linear").or_else(|| paint.get("radial"))?;
    let colors: Vec<Color> = gradient
        .get("colors")?
        .as_array()?
        .iter()
        .take(MAX_PROGRESS_STOPS)
        .filter_map(|c| c.as_str().and_then(Color::parse))
        .collect();
    let last = colors.len().checked_sub(1).filter(|&n| n > 0)?;
    let stops = gradient.get("stops").and_then(Value::as_array);
    let stop = |(i, color): (usize, &Color)| ProgressStop {
        color: crate::warm::warm_color(*color, warmth).hex(),
        place: stops
            .and_then(|s| s.get(i))
            .and_then(Value::as_f64)
            .unwrap_or(i as f64 / last as f64)
            .clamp(0.0, 1.0),
    };
    Some(colors.iter().enumerate().map(stop).collect())
}

/// The colour the progress bar's played part ends in (`_progressStyle`).
pub(crate) fn progress(side: &Value) -> Option<Color> {
    let paint = match side.get("player")?.get("progress")? {
        Value::Array(list) => list.last()?,
        one => one,
    };
    if let Some(text) = paint.as_str() {
        return Color::parse(text);
    }
    let gradient = paint.get("linear").or_else(|| paint.get("radial"))?;
    gradient
        .get("colors")?
        .as_array()?
        .last()?
        .as_str()
        .and_then(Color::parse)
}

/// An SVG document being written, in the warm light.
struct Svg {
    defs: String,
    body: String,
    warmth: f64,
    ids: u32,
}

impl Svg {
    fn new(warmth: f64) -> Self {
        Svg {
            defs: String::new(),
            body: String::new(),
            warmth,
            ids: 0,
        }
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("i{}", self.ids)
    }

    fn stops(&mut self, stops: &[(f64, Color)]) {
        for &(at, color) in stops {
            let (hex, alpha) = paint(color, self.warmth);
            let _ = write!(
                self.defs,
                r#"<stop offset="{at}" stop-color="{hex}" stop-opacity="{alpha}"/>"#
            );
        }
    }

    /// A gradient from the top to the bottom of `y0..y1`.
    fn down(&mut self, y0: f64, y1: f64, stops: &[(f64, Color)]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="0" y1="{y0:.2}" x2="0" y2="{y1:.2}">"#
        );
        self.stops(stops);
        self.defs.push_str("</linearGradient>");
        format!("url(#{id})")
    }

    fn radial(&mut self, cx: f64, cy: f64, r: f64, stops: &[(f64, Color)]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}">"#
        );
        self.stops(stops);
        self.defs.push_str("</radialGradient>");
        format!("url(#{id})")
    }

    fn blur(&mut self, sigma: f64) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<filter id="{id}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{sigma:.2}"/></filter>"#
        );
        format!("url(#{id})")
    }

    /// `color` as `fill` and `fill-opacity` attributes.
    fn solid(&self, color: Color) -> String {
        let (hex, alpha) = paint(color, self.warmth);
        format!(r#"fill="{hex}" fill-opacity="{alpha}""#)
    }

    fn line(&self, color: Color, width: f64) -> String {
        let (hex, alpha) = paint(color, self.warmth);
        format!(r#"fill="none" stroke="{hex}" stroke-opacity="{alpha}" stroke-width="{width}""#)
    }

    fn circle(&mut self, cx: f64, cy: f64, r: f64, attributes: &str) {
        let _ = write!(
            self.body,
            r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}" {attributes}/>"#
        );
    }

    /// The wet shine on a round thing (`gloss` in lib/ui/scene_props.dart).
    fn gloss(&mut self, cx: f64, cy: f64, r: f64, strength: f64) {
        let white = |a: f64| Color {
            a: a * strength,
            ..WHITE
        };
        let cut = self.id();
        let _ = write!(
            self.defs,
            r##"<mask id="{cut}"><circle cx="{cx:.2}" cy="{cy:.2}" r="{:.2}" fill="#fff"/><circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="#000"/></mask>"##,
            r * 0.93,
            cx + r * 0.08,
            cy + r * 0.3,
            r * 0.95
        );
        let fill = self.down(cy - r, cy, &[(0.0, white(0.95)), (1.0, white(0.15))]);
        self.circle(cx, cy, r, &format!(r#"fill="{fill}" mask="url(#{cut})""#));
        let low = self.radial(
            cx,
            cy + r * 0.62,
            r * 0.25,
            &[(0.0, white(0.45)), (1.0, white(0.0))],
        );
        let _ = write!(
            self.body,
            r#"<ellipse cx="{cx:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" fill="{low}"/>"#,
            cy + r * 0.62,
            r * 0.6,
            r * 0.25
        );
        let glint = self.solid(white(0.9));
        self.circle(cx - r * 0.42, cy - r * 0.5, r * 0.07, &glint);
    }

    /// The document for a box `width` × `height`, drawn `bleed` past it.
    fn document(self, width: f64, height: f64, bleed: f64) -> String {
        let (w, h) = (width + bleed * 2.0, height + bleed * 2.0);
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="{x} {x} {w:.2} {h:.2}"><defs>{}</defs>{}</svg>"#,
            self.defs,
            self.body,
            x = -bleed
        )
    }
}

fn rounded(width: f64, top: f64, height: f64, rx: f64, ry: f64) -> String {
    let (rx, ry) = (rx.min(width / 2.0), ry.min(height / 2.0));
    let bottom = top + height;
    format!(
        "M{rx:.2} {top:.2}H{:.2}A{rx:.2} {ry:.2} 0 0 1 {width:.2} {:.2}V{:.2}A{rx:.2} {ry:.2} 0 0 1 {:.2} {bottom:.2}H{rx:.2}A{rx:.2} {ry:.2} 0 0 1 0 {:.2}V{:.2}A{rx:.2} {ry:.2} 0 0 1 {rx:.2} {top:.2}Z",
        width - rx,
        top + ry,
        bottom - ry,
        width - rx,
        bottom - ry,
        top + ry
    )
}

/// The outline of each deck shape (`deckOutline`); a boombox's handle is
/// a second path, over its body.
fn outline(shape: &str, width: f64, h: f64) -> Vec<String> {
    match shape {
        "slab" => vec![rounded(width, 0.0, h, 10.0, 10.0)],
        "oval" => vec![rounded(width, 0.0, h, h * 0.9, h / 2.0)],
        "wave" => {
            let mut p = format!("M0 {:.2}", h * 0.3);
            for i in 0..=60 {
                let t = f64::from(i) / 60.0;
                let y = h * (0.16 + 0.12 * (t * std::f64::consts::PI * 2.6 + 0.4).sin());
                let _ = write!(p, "L{:.2} {y:.2}", width * t);
            }
            let _ = write!(
                p,
                "L{width:.2} {:.2}Q{width:.2} {h:.2} {:.2} {h:.2}L16 {h:.2}Q0 {h:.2} 0 {:.2}Z",
                h - 16.0,
                width - 16.0,
                h - 16.0
            );
            vec![p]
        }
        "boombox" => {
            let ring = |half: f64, top: f64, bottom: f64, r: f64| {
                let (l, right) = (width / 2.0 - width * half, width / 2.0 + width * half);
                let r = r.min((bottom - top) / 2.0).min(width * half);
                format!(
                    "M{:.2} {top:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {bottom:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {top:.2}Z",
                    l + r,
                    right - r,
                    right - r,
                    l + r,
                    l + r
                )
            };
            vec![
                format!(
                    "{}{}",
                    ring(0.22, 0.0, h * 0.3, h * 0.15),
                    ring(0.2, h * 0.07, h * 0.22, h * 0.08)
                ),
                rounded(width, h * 0.2, h * 0.8, h * 0.4, h * 0.4),
            ]
        }
        _ => vec![rounded(width, 0.0, h, h / 2.0, h / 2.0)],
    }
}

/// The body of the deck `width` wide (`_BodyPainter`), [`BLEED`] past it.
pub(crate) fn deck_body(side: &Value, width: f64, warmth: f64) -> Option<String> {
    let d = deck_of(side)?;
    if !(1.0..=8192.0).contains(&width) {
        return None;
    }
    let h = height_of(d.shape);
    let mut svg = Svg::new(warmth);
    let paths = outline(d.shape, width, h);
    let soft = svg.blur(6.0);
    let shade = svg.solid(Color::parse("#00183038")?);
    for p in &paths {
        let _ = write!(
            svg.body,
            r#"<path d="{p}" transform="translate(0 3)" fill-rule="evenodd" filter="{soft}" {shade}/>"#
        );
    }
    let count = d.body.len().max(2) - 1;
    let stops: Vec<(f64, Color)> = d
        .body
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            (
                i as f64 / count as f64,
                Color {
                    a: c.a * (1.0 - d.clear),
                    ..c
                },
            )
        })
        .collect();
    let body = svg.down(0.0, h, &stops);
    // A boombox's two parts overlap: their edge goes under both.
    if paths.len() > 1 {
        let edge = svg.line(d.rim, 2.4);
        for p in &paths {
            let _ = write!(svg.body, r#"<path d="{p}" {edge}/>"#);
        }
    }
    let clip = svg.id();
    let _ = write!(svg.defs, r#"<clipPath id="{clip}">"#);
    for p in &paths {
        let _ = write!(
            svg.body,
            r#"<path d="{p}" fill-rule="evenodd" fill="{body}"/>"#
        );
        let _ = write!(svg.defs, r#"<path d="{p}" clip-rule="evenodd"/>"#);
    }
    svg.defs.push_str("</clipPath>");
    let _ = write!(svg.body, r#"<g clip-path="url(#{clip})">"#);
    if d.clear == 0.0 {
        // Brushed metal: faint horizontal lines.
        let mut y = 2u32;
        while f64::from(y) < h {
            let alpha = f64::from(y * 37 % 11) / 11.0 * 0.08;
            let _ = write!(
                svg.body,
                r##"<path d="M0 {y}H{width:.2}" stroke="#fff" stroke-opacity="{alpha:.3}"/>"##
            );
            y += 2;
        }
    }
    let white = |a: f64| Color { a, ..WHITE };
    let shine = svg.down(0.0, h * 0.48, &[(0.0, white(0.7)), (1.0, white(0.08))]);
    let radius = (h * 0.3).min((h * 0.48 - 6.0) / 2.0);
    let _ = write!(
        svg.body,
        r#"<rect x="3" y="3" width="{:.2}" height="{:.2}" rx="{radius:.2}" fill="{shine}"/>"#,
        (width - 6.0).max(0.0),
        h * 0.48 - 6.0
    );
    let boombox = d.shape == "boombox";
    if d.speakers || boombox {
        let r = h * if boombox { 0.36 } else { 0.32 };
        let cy = h * if boombox { 0.6 } else { 0.5 };
        for cx in [r * 1.25, width - r * 1.25] {
            let cone = svg.radial(cx, cy, r, &[(0.0, d.rim), (1.0, d.rim.lerp(BLACK, 0.5))]);
            svg.circle(cx, cy, r, &format!(r#"fill="{cone}""#));
            // The grille.
            let dot = svg.solid(Color { a: 0.35, ..BLACK });
            let steps = (r * 1.6 / 4.0) as u32;
            for row in 0..=steps {
                let y = -r * 0.8 + f64::from(row) * 4.0;
                for column in 0..=steps {
                    let x = -r * 0.8 + f64::from(column) * 4.0;
                    if x * x + y * y < r * r * 0.62 {
                        svg.circle(cx + x, cy + y, 0.9, &dot);
                    }
                }
            }
            let cap = svg.radial(
                cx,
                cy,
                r * 0.28,
                &[(0.0, d.button[0]), (1.0, d.button[d.button.len() - 1])],
            );
            svg.circle(cx, cy, r * 0.28, &format!(r#"fill="{cap}""#));
            let ring = svg.line(white(0.65), 2.5);
            svg.circle(cx, cy, r, &ring);
            svg.gloss(cx, cy, r, 0.5);
        }
    }
    svg.body.push_str("</g>");
    if paths.len() == 1 {
        let edge = svg.line(d.rim, 1.2);
        let _ = write!(svg.body, r#"<path d="{}" {edge}/>"#, paths[0]);
        // A bright line just inside the top.
        let bright = svg.line(white(0.75), 1.0);
        let half = svg.id();
        let _ = write!(
            svg.defs,
            r#"<clipPath id="{half}"><rect width="{width:.2}" height="{:.2}"/></clipPath>"#,
            h * 0.5
        );
        let _ = write!(
            svg.body,
            r#"<g clip-path="url(#{half})"><path d="{}" transform="translate(0 1.5)" {bright}/></g>"#,
            paths[0]
        );
    }
    Some(svg.document(width, h, BLEED))
}

/// The sign on a button, `s` its half size.
fn glyph(kind: &str, cx: f64, cy: f64, s: f64) -> String {
    let triangle = |x: f64, w: f64, right: bool| {
        let d = if right { 1.0 } else { -1.0 };
        format!(
            "M{:.2} {:.2}L{:.2} {cy:.2}L{:.2} {:.2}Z",
            x - d * w * 0.45,
            cy - w * 0.6,
            x + d * w * 0.6,
            x - d * w * 0.45,
            cy + w * 0.6
        )
    };
    let bar = |x: f64| {
        format!(
            "M{:.2} {:.2}h{:.2}v{:.2}h-{:.2}Z",
            x - s * 0.21,
            cy - s * 0.65,
            s * 0.42,
            s * 1.3,
            s * 0.42
        )
    };
    match kind {
        "pause" => format!("{}{}", bar(cx - s * 0.35), bar(cx + s * 0.35)),
        "back" => format!(
            "{}{}",
            triangle(cx - s * 0.3, s * 0.8, false),
            triangle(cx + s * 0.3, s * 0.8, false)
        ),
        "forward" => format!(
            "{}{}",
            triangle(cx - s * 0.3, s * 0.8, true),
            triangle(cx + s * 0.3, s * 0.8, true)
        ),
        _ => triangle(cx + s * 0.12, s * 1.1, true),
    }
}

/// A round gel button (`_GelPainter`), `kind` one of play, pause, back and
/// forward, `state` "", "hover" or "pressed"; [`BLEED`] past its size.
pub(crate) fn deck_button(side: &Value, kind: &str, state: &str, warmth: f64) -> Option<String> {
    let d = deck_of(side)?;
    let h = height_of(d.shape);
    let main = matches!(kind, "play" | "pause");
    let size = h * if d.shape == "boombox" { 0.5 } else { 0.62 } * if main { 1.0 } else { 0.7 };
    let (colors, sign) = if main {
        (&d.play, d.play_glyph)
    } else {
        (&d.button, d.glyph)
    };
    let (first, deep) = (colors[0], colors[colors.len() - 1]);
    let (hover, down) = (state == "hover", state == "pressed");
    let (c, r) = (size / 2.0, size / 2.0 - 2.0);
    let mut svg = Svg::new(warmth);
    if d.glow.is_some() || hover {
        let soft = svg.blur(5.0);
        let glow = svg.solid(Color {
            a: if hover { 0.6 } else { 0.35 },
            ..d.glow.unwrap_or(WHITE)
        });
        svg.circle(c, c, r + 4.0, &format!(r#"{glow} filter="{soft}""#));
    }
    // The socket it sits in.
    let socket = svg.down(
        c - r - 2.0,
        c + r + 2.0,
        &[
            (0.0, Color { a: 0.4, ..BLACK }),
            (1.0, Color { a: 0.13, ..WHITE }),
        ],
    );
    svg.circle(c, c, r + 1.5, &format!(r#"fill="{socket}""#));
    let light = if down {
        deep
    } else if hover {
        first.lerp(WHITE, 0.25)
    } else {
        first
    };
    let gel = svg.radial(
        c,
        c,
        r,
        &[(0.0, deep), (0.6, deep), (1.0, deep.lerp(BLACK, 0.35))],
    );
    svg.circle(c, c, r, &format!(r#"fill="{gel}""#));
    // Light gathered in the bottom of the gel.
    let inside = svg.id();
    let _ = write!(
        svg.defs,
        r#"<clipPath id="{inside}"><circle cx="{c:.2}" cy="{c:.2}" r="{r:.2}"/></clipPath>"#
    );
    let pool = svg.radial(
        c,
        c + r * 0.6,
        r * 0.4,
        &[
            (0.0, Color { a: 0.9, ..light }),
            (1.0, Color { a: 0.0, ..light }),
        ],
    );
    let _ = write!(
        svg.body,
        r#"<g clip-path="url(#{inside})"><ellipse cx="{c:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" fill="{pool}"/></g>"#,
        c + r * 0.6,
        r * 0.75,
        r * 0.4
    );
    if !down {
        svg.gloss(c, c, r, 0.85);
    }
    let y = if down { c + 1.0 } else { c };
    let path = glyph(kind, c, y, r * 0.42);
    let soft = svg.blur(1.0);
    let shade = svg.solid(Color { a: 0.3, ..BLACK });
    let _ = write!(
        svg.body,
        r#"<path d="{path}" transform="translate(0 1)" filter="{soft}" {shade}/>"#
    );
    let ink = svg.solid(sign);
    let _ = write!(svg.body, r#"<path d="{path}" {ink}/>"#);
    let edge = svg.line(deep.lerp(BLACK, 0.35), 1.0);
    svg.circle(c, c, r, &edge);
    Some(svg.document(size, size, BLEED))
}

/// The deck's little screen `width` × 24 (`_Screen`).
pub(crate) fn deck_screen(side: &Value, width: f64, warmth: f64) -> Option<String> {
    let d = deck_of(side)?;
    if !(24.0..=8192.0).contains(&width) {
        return None;
    }
    let mut svg = Svg::new(warmth);
    let below = svg.solid(Color { a: 0.25, ..WHITE });
    let _ = write!(
        svg.body,
        r#"<rect y="1" width="{width:.2}" height="24" rx="12" {below}/>"#
    );
    let fill = svg.down(
        0.0,
        24.0,
        &[
            (0.0, d.screen.lerp(WHITE, 0.12)),
            (0.5, d.screen),
            (1.0, d.screen),
        ],
    );
    let _ = write!(
        svg.body,
        r#"<rect width="{width:.2}" height="24" rx="12" fill="{fill}"/>"#
    );
    let edge = svg.line(Color { a: 0.4, ..BLACK }, 1.0);
    let _ = write!(
        svg.body,
        r#"<rect x="0.5" y="0.5" width="{:.2}" height="23" rx="11.5" {edge}/>"#,
        width - 1.0
    );
    Some(svg.document(width, 24.0, 1.0))
}

/// The groove `width` × 16 (`_GroovePainter`): with `filled`, the played
/// part's colour along the whole of it, to be cut at the position.
pub(crate) fn deck_groove(side: &Value, width: f64, filled: bool, warmth: f64) -> Option<String> {
    let d = deck_of(side)?;
    if !(8.0..=8192.0).contains(&width) {
        return None;
    }
    let mut svg = Svg::new(warmth);
    let fill = if filled {
        let shine = svg.down(5.0, 11.0, &[(0.0, d.fill.lerp(WHITE, 0.45)), (1.0, d.fill)]);
        format!(r#"fill="{shine}""#)
    } else {
        svg.solid(d.groove)
    };
    let _ = write!(
        svg.body,
        r#"<rect y="5" width="{width:.2}" height="6" rx="3" {fill}/>"#
    );
    if !filled {
        // Sunk in: dark above, light below.
        for (y, color) in [(5.5, "#00000055"), (11.5, "#ffffff88")] {
            let edge = svg.line(Color::parse(color)?, 1.0);
            let _ = write!(svg.body, r#"<path d="M3 {y}H{:.2}" {edge}/>"#, width - 3.0);
        }
    }
    Some(svg.document(width, 16.0, 0.0))
}

/// The knob on the groove: a little gel ball (`gelOrb`), 16 × 16.
pub(crate) fn deck_knob(side: &Value, warmth: f64) -> Option<String> {
    let d = deck_of(side)?;
    let color = d.button[d.button.len() - 1];
    let (c, r) = (8.0, 6.5);
    let mut svg = Svg::new(warmth);
    let soft = svg.blur(r * 0.12);
    let shade = svg.solid(Color {
        a: 0.3,
        ..color.lerp(Color::parse("#002010")?, 0.6)
    });
    svg.circle(
        c + r * 0.05,
        c + r * 0.12,
        r,
        &format!(r#"{shade} filter="{soft}""#),
    );
    let ball = svg.radial(
        c + r * 0.1,
        c + r * 0.35,
        r * 1.5,
        &[
            (0.0, color.lerp(WHITE, 0.55)),
            (0.5, color),
            (1.0, color.lerp(Color::parse("#002a10")?, 0.45)),
        ],
    );
    svg.circle(c, c, r, &format!(r#"fill="{ball}""#));
    svg.gloss(c, c, r, 1.0);
    Some(svg.document(16.0, 16.0, 0.0))
}

/// The level meter's two pictures (`_MeterPainter`): all its cells unlit,
/// 84 × 36, and with `column`, one bar all lit, its top two rows in the
/// accent.
pub(crate) fn meter(side: &Value, column: bool, warmth: f64) -> Option<String> {
    let p = side.get("player")?;
    let text = colour(p, "lcdText", "#7dff5a");
    let accent = colour(p, "lcdAccent", "#ffb02e");
    let (step, cell) = (METER.0 / f64::from(BARS), METER.1 / f64::from(ROWS));
    let mut svg = Svg::new(warmth);
    let bars = if column { 1 } else { BARS };
    for bar in 0..bars {
        for row in 0..ROWS {
            let color = if !column {
                Color { a: 0.12, ..text }
            } else if row >= ROWS - 2 {
                accent
            } else {
                text
            };
            let fill = svg.solid(color);
            let _ = write!(
                svg.body,
                r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" {fill}/>"#,
                f64::from(bar) * step + 1.0,
                METER.1 - f64::from(row + 1) * cell + 1.0,
                step - 2.0,
                cell - 2.0
            );
        }
    }
    Some(svg.document(if column { step } else { METER.0 }, METER.1, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(skin: &str) -> Value {
        let path = format!(
            "{}/../../../skins/{skin}/skin.jsonc",
            env!("CARGO_MANIFEST_DIR")
        );
        let source = std::fs::read_to_string(path).expect("skin file");
        let json = lumtub_settings::skin_tsx::read(&source).expect("skin");
        lumtub_settings::skin_tsx::side(&json, "desktop", "light")
    }

    #[test]
    fn a_progress_gradient_keeps_its_places() {
        let side = serde_json::json!({"player": {"progress":
            {"linear": {"colors": ["#000000", "#ffffff"]}}}});
        let stops = progress_gradient(&side, 0.0);
        let places: Vec<_> = stops.iter().map(|s| (s.color.as_str(), s.place)).collect();
        assert_eq!(places, [("#000000", 0.0), ("#ffffff", 1.0)]);
        assert!(progress_gradient(&serde_json::json!({}), 0.0).is_empty());
    }

    fn whole(svg: &str) {
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(!svg.contains("NaN") && svg.len() < 256 * 1024);
    }

    #[test]
    fn every_deck_is_drawn() {
        for skin in [
            "aero", "aquarium", "aurora", "azure", "city", "meadow", "obsidian", "ocean",
        ] {
            let side = side(skin);
            let p = player(&side, 0.0).expect("player");
            assert_eq!(p.style, "deck", "{skin}");
            assert!(p.height >= 70.0 && p.play > p.small, "{skin}");
            whole(&deck_body(&side, 800.0, 0.0).expect("body"));
            whole(&deck_screen(&side, 300.0, 0.0).expect("screen"));
            whole(&deck_groove(&side, 300.0, false, 0.5).expect("groove"));
            whole(&deck_groove(&side, 300.0, true, 0.5).expect("fill"));
            whole(&deck_knob(&side, 0.0).expect("knob"));
            for kind in ["play", "pause", "back", "forward"] {
                whole(&deck_button(&side, kind, "pressed", 0.0).expect("button"));
            }
            assert_eq!(deck_body(&side, f64::NAN, 0.0), None);
        }
    }

    #[test]
    fn displays_and_frames() {
        for skin in ["cassette", "player"] {
            let side = side(skin);
            let p = player(&side, 0.0).expect("player");
            assert_eq!(p.style, "lcd");
            assert!(p.framed && p.spectrum && p.height == 0.0);
            assert_eq!(p.lcd_font, "VT323");
            whole(&meter(&side, false, 0.0).expect("grid"));
            whole(&meter(&side, true, 0.0).expect("column"));
            assert_eq!(deck_body(&side, 800.0, 0.0), None);
        }
    }

    #[test]
    fn unreadable_screen_text_turns_black_or_white() {
        let grey = Color::parse("#777777").expect("colour");
        assert_eq!(readable_on(grey, &[grey], 4.5).hex(), BLACK.hex());
    }
}
