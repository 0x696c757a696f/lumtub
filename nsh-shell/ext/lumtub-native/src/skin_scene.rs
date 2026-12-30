//! A skin's ornaments over the window's background (`window.decorations`:
//! bubbles, sparkles, a perspective grid, a beam of light, waves, a
//! pattern and painted landscapes) as the Flutter app paints them
//! (lib/ui/skin_paint.dart `SkinDecorationPainter`, lib/ui/skin_scenes.dart),
//! as one SVG at the window's size. They are placed by Dart's own random
//! numbers from the skin's seeds, so they fall where they do there.

use std::f64::consts::PI;
use std::fmt::Write as _;

use serde_json::Value;

use crate::skin_theme::Color;
use crate::warm::warm_color;

#[path = "skin_scene_land.rs"]
mod land;
#[path = "skin_scene_props.rs"]
mod props;
#[path = "skin_scene_sea.rs"]
mod sea;

/// `dart:math`'s `Random(seed)` as the Dart VM makes it: the seed mixed by
/// Thomas Wang's hash, a multiply-with-carry generator cranked four times.
pub(crate) struct DartRandom {
    lo: u64,
    hi: u64,
}

impl DartRandom {
    pub(crate) fn new(seed: i64) -> Self {
        let mut n = seed as u64;
        n = (!n).wrapping_add(n << 21);
        n ^= n >> 24;
        n = n.wrapping_mul(265);
        n ^= n >> 14;
        n = n.wrapping_mul(21);
        n ^= n >> 28;
        n = n.wrapping_add(n << 31);
        if n == 0 {
            n = 0x5a17;
        }
        let mut random = Self {
            lo: n & 0xffff_ffff,
            hi: n >> 32,
        };
        for _ in 0..4 {
            random.step();
        }
        random
    }

    fn step(&mut self) {
        let state = 0xffff_da61_u64.wrapping_mul(self.lo).wrapping_add(self.hi);
        self.lo = state & 0xffff_ffff;
        self.hi = state >> 32;
    }

    pub(crate) fn int(&mut self, max: u64) -> u64 {
        if max.is_power_of_two() {
            self.step();
            return self.lo & (max - 1);
        }
        loop {
            self.step();
            let drawn = self.lo;
            let result = drawn % max;
            if drawn - result + max <= 1 << 32 {
                return result;
            }
        }
    }

    pub(crate) fn double(&mut self) -> f64 {
        let high = self.int(1 << 26) as f64;
        let low = self.int(1 << 27) as f64;
        (high * 134_217_728.0 + low) / 9_007_199_254_740_992.0
    }

    pub(crate) fn boolean(&mut self) -> bool {
        self.int(2) == 0
    }
}

/// An SVG being drawn: gradients and filters in `defs`, shapes in `body`,
/// every colour under the warm light.
struct Canvas {
    defs: String,
    body: String,
    ids: usize,
    warmth: f64,
}

const WHITE: u32 = 0xffff_ffff;

fn argb(value: u32) -> Color {
    let byte = |shift: u32| f64::from((value >> shift) & 0xff) / 255.0;
    Color {
        r: byte(16),
        g: byte(8),
        b: byte(0),
        a: byte(24),
    }
}

fn with_alpha(color: Color, a: f64) -> Color {
    Color {
        a: a.clamp(0.0, 1.0),
        ..color
    }
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl Canvas {
    fn id(&mut self) -> usize {
        self.ids += 1;
        self.ids
    }

    /// `fill="…" fill-opacity="…"` (or stroke) for [color].
    fn paint(&self, attr: &str, color: Color) -> String {
        let c = warm_color(color, self.warmth);
        let opaque = Color { a: 1.0, ..c };
        format!(
            r#"{attr}="{}" {attr}-opacity="{}""#,
            opaque.hex(),
            (c.a * 1000.0).round() / 1000.0
        )
    }

    fn stops(&self, colors: &[Color], stops: Option<&[f64]>) -> String {
        let mut out = String::new();
        for (i, &color) in colors.iter().enumerate() {
            let at = stops.map_or_else(|| i as f64 / (colors.len().max(2) - 1) as f64, |s| s[i]);
            let c = warm_color(color, self.warmth);
            let _ = write!(
                out,
                r#"<stop offset="{}" stop-color="{}" stop-opacity="{}"/>"#,
                r2(at),
                Color { a: 1.0, ..c }.hex(),
                (c.a * 1000.0).round() / 1000.0
            );
        }
        out
    }

    /// A linear gradient from (x1, y1) to (x2, y2) in the window's points.
    fn linear(
        &mut self,
        from: (f64, f64),
        to: (f64, f64),
        colors: &[Color],
        stops: Option<&[f64]>,
    ) -> String {
        let id = self.id();
        let stops = self.stops(colors, stops);
        let _ = write!(
            self.defs,
            r#"<linearGradient id="g{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{stops}</linearGradient>"#,
            r2(from.0),
            r2(from.1),
            r2(to.0),
            r2(to.1)
        );
        format!("url(#g{id})")
    }

    fn radial(
        &mut self,
        center: (f64, f64),
        radius: f64,
        colors: &[Color],
        stops: Option<&[f64]>,
    ) -> String {
        let id = self.id();
        let stops = self.stops(colors, stops);
        let _ = write!(
            self.defs,
            r#"<radialGradient id="g{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">{stops}</radialGradient>"#,
            r2(center.0),
            r2(center.1),
            r2(radius.max(0.01))
        );
        format!("url(#g{id})")
    }

    /// A Gaussian blur of [sigma] (`MaskFilter.blur`).
    fn blur(&mut self, sigma: f64) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<filter id="f{id}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{}"/></filter>"#,
            r2(sigma)
        );
        format!(r#" filter="url(#f{id})""#)
    }

    /// [Canvas::blur] of a shape that is turned or larger than the window,
    /// for a group around it: the filter's region is [region] (x, y, width,
    /// height in the window's points) instead of twice the shape's box
    /// each way. A filter holds four layers of its region, and of the
    /// upright box around it when the shape is turned.
    fn blur_within(&mut self, sigma: f64, region: (f64, f64, f64, f64)) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<filter id="f{id}" filterUnits="userSpaceOnUse" x="{}" y="{}" width="{}" height="{}"><feGaussianBlur stdDeviation="{}"/></filter>"#,
            r2(region.0),
            r2(region.1),
            r2(region.2),
            r2(region.3),
            r2(sigma)
        );
        format!(r#" filter="url(#f{id})""#)
    }

    /// `_glow`: [color] fading out to the rim of a circle.
    fn glow(&mut self, at: (f64, f64), radius: f64, color: Color) {
        let fill = self.radial(at, radius, &[color, with_alpha(color, 0.0)], None);
        let _ = write!(
            self.body,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#,
            r2(at.0),
            r2(at.1),
            r2(radius)
        );
    }

    fn circle(&mut self, at: (f64, f64), radius: f64, color: Color, extra: &str) {
        let paint = self.paint("fill", color);
        let _ = write!(
            self.body,
            r#"<circle cx="{}" cy="{}" r="{}" {paint}{extra}/>"#,
            r2(at.0),
            r2(at.1),
            r2(radius)
        );
    }
}

fn points(list: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (i, (x, y)) in list.iter().enumerate() {
        let _ = write!(
            out,
            "{}{},{}",
            if i == 0 { "" } else { " " },
            r2(*x),
            r2(*y)
        );
    }
    out
}

fn color_of(value: &Value, key: &str) -> Option<Color> {
    value
        .get(key)
        .and_then(Value::as_str)
        .and_then(Color::parse)
}

fn num(value: &Value, key: &str) -> Option<f64> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
}

fn seed(value: &Value, fallback: i64) -> i64 {
    num(value, "seed").map_or(fallback, |s| s.round() as i64)
}

fn bubbles(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let count = num(d, "count").unwrap_or(8.0).round().clamp(1.0, 40.0) as usize;
    let tint = color_of(d, "color").unwrap_or_else(|| argb(0x5978_dcff));
    let mut random = DartRandom::new(seed(d, 7));
    for _ in 0..count {
        let edge = random.boolean();
        let x = if edge {
            if random.boolean() {
                0.08 + random.double() * 0.08
            } else {
                0.88 + random.double() * 0.12
            }
        } else {
            0.08 + random.double() * 0.92
        };
        let y = if edge {
            random.double()
        } else if random.boolean() {
            random.double() * 0.15
        } else {
            0.85 + random.double() * 0.15
        };
        let r = 8.0 + random.double() * 40.0;
        let at = (x * w, y * h);
        let fill = c.radial(
            at,
            r,
            &[argb(0), tint, with_alpha(argb(WHITE), 0.75)],
            Some(&[0.58, 0.82, 1.0]),
        );
        let _ = write!(
            c.body,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#,
            r2(at.0),
            r2(at.1),
            r2(r)
        );
        let shine = (at.0 - r * 0.35, at.1 - r * 0.4);
        let white = argb(WHITE);
        let fill = c.radial(
            shine,
            r * 0.18,
            &[with_alpha(white, 0.95), with_alpha(white, 0.0)],
            None,
        );
        let _ = write!(
            c.body,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#,
            r2(shine.0),
            r2(shine.1),
            r2(r * 0.18)
        );
    }
}

fn sparkles(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let count = num(d, "count").unwrap_or(6.0).round().clamp(1.0, 40.0) as usize;
    let color = color_of(d, "color").unwrap_or_else(|| argb(WHITE));
    let glow = color_of(d, "glow");
    let mut random = DartRandom::new(seed(d, 3));
    for _ in 0..count {
        let (x, y) = (random.double() * w, random.double() * h * 0.6);
        let r = 4.0 + random.double() * 7.0;
        let path = format!(
            "M{x},{} Q{x},{y} {},{y} Q{x},{y} {x},{} Q{x},{y} {},{y} Q{x},{y} {x},{} Z",
            y - r,
            x + r,
            y + r,
            x - r,
            y - r,
            x = r2(x),
            y = r2(y)
        );
        if let Some(glow) = glow {
            let blur = c.blur(5.0);
            let paint = c.paint("fill", glow);
            let _ = write!(c.body, r#"<path d="{path}" {paint}{blur}/>"#);
        }
        let paint = c.paint("fill", color);
        let _ = write!(c.body, r#"<path d="{path}" {paint}/>"#);
    }
}

fn perspective_grid(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let color = color_of(d, "color").unwrap_or_else(|| argb(0x55ff_3fd2));
    let spacing = num(d, "spacing").unwrap_or(48.0).clamp(8.0, 400.0).max(4.0);
    let horizon = h * num(d, "horizon").unwrap_or(0.55).clamp(0.0, 1.0);
    let stroke = c.linear(
        (0.0, horizon),
        (0.0, h),
        &[with_alpha(color, 0.0), color],
        None,
    );
    let lines = (w / spacing).ceil() as i64 * 3;
    let mut path = String::new();
    for i in -lines..=lines {
        let _ = write!(
            path,
            "M{},{} L{},{} ",
            r2(w / 2.0),
            r2(horizon),
            r2(w / 2.0 + i as f64 * spacing * 2.0),
            r2(h)
        );
    }
    let mut t = 1.0;
    while t > 0.02 {
        let y = horizon + (h - horizon) * t;
        let _ = write!(path, "M0,{} L{},{} ", r2(y), r2(w), r2(y));
        t *= 0.78;
    }
    let _ = write!(
        c.body,
        r#"<path d="{}" stroke="{stroke}" stroke-width="1" fill="none"/>"#,
        path.trim_end()
    );
}

fn waves(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let count = num(d, "count").unwrap_or(3.0).round().clamp(1.0, 8.0) as usize;
    let color = color_of(d, "color").unwrap_or_else(|| argb(0x4d3f_c8ff));
    let position = num(d, "position").unwrap_or(0.8).clamp(0.0, 1.0);
    let mut random = DartRandom::new(seed(d, 5));
    for _ in 0..count {
        let base = h * position + (random.double() - 0.5) * h * 0.2;
        let amplitude = h * (0.04 + random.double() * 0.06);
        let thickness = h * (0.05 + random.double() * 0.08);
        let phase = random.double() * PI * 2.0;
        let turns = 0.6 + random.double() * 0.8;
        let y = |x: f64, shift: f64| {
            base + shift + (x / w * PI * 2.0 * turns + phase).sin() * amplitude
        };
        const STEPS: usize = 48;
        let top: Vec<(f64, f64)> = (0..=STEPS)
            .map(|s| {
                let x = w * s as f64 / STEPS as f64;
                (x, y(x, 0.0))
            })
            .collect();
        let mut ribbon = top.clone();
        for s in (0..=STEPS).rev() {
            let x = w * s as f64 / STEPS as f64;
            ribbon.push((
                x,
                y(x, thickness * (0.6 + 0.4 * (x / w * PI + phase).cos())),
            ));
        }
        let fill = c.linear(
            (0.0, base - amplitude),
            (0.0, base + amplitude + thickness),
            &[color, with_alpha(color, 0.0)],
            None,
        );
        let _ = write!(
            c.body,
            r#"<polygon points="{}" fill="{fill}"/>"#,
            points(&ribbon)
        );
        let stroke = c.paint("stroke", with_alpha(argb(WHITE), 0.7));
        let _ = write!(
            c.body,
            r#"<polyline points="{}" fill="none" stroke-width="1.5" {stroke}/>"#,
            points(&top)
        );
    }
}

fn beam(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let color = color_of(d, "color").unwrap_or_else(|| argb(0x59ff_ffff));
    let angle = num(d, "angle").unwrap_or(-10.0);
    let position = num(d, "position").unwrap_or(0.45);
    let (cx, cy) = (w / 2.0, h * position);
    let (bw, bh) = (w.max(h) * 1.6, h * 0.4);
    let fill = c.linear(
        (0.0, -bh / 2.0),
        (0.0, bh / 2.0),
        &[
            with_alpha(color, 0.0),
            with_alpha(color, color.a * 0.4),
            color,
            with_alpha(color, color.a * 0.4),
            with_alpha(color, 0.0),
        ],
        Some(&[0.3, 0.47, 0.5, 0.53, 0.7]),
    );
    let _ = write!(
        c.body,
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}" transform="translate({} {}) rotate({angle})"/>"#,
        r2(-bw / 2.0),
        r2(-bh / 2.0),
        r2(bw),
        r2(bh),
        r2(cx),
        r2(cy)
    );
}

/// `noiseShader(color, spacing, size)`: grains of four strengths in a
/// 128-point tile, placed by `Random(11)`; the pattern's id, and its
/// `patternTransform` attribute when it is turned ([turn], else empty).
pub(crate) fn noise_tile(
    defs: &mut String,
    id: &str,
    color: Color,
    spacing: f64,
    size: f64,
    warmth: f64,
    turn: &str,
) {
    const TILE: f64 = 128.0;
    let spacing = if spacing.is_finite() && spacing >= 1.0 {
        spacing
    } else {
        1.0
    };
    let count = ((TILE * TILE) / (spacing * spacing))
        .round()
        .clamp(1.0, 20000.0) as usize;
    let mut random = DartRandom::new(11);
    let mut buckets: [Vec<(f64, f64)>; 4] = Default::default();
    for _ in 0..count {
        let b = random.int(4) as usize;
        let x = random.double() * TILE;
        let y = random.double() * TILE;
        buckets[b].push((x, y));
    }
    let _ = write!(
        defs,
        r#"<pattern id="{id}" patternUnits="userSpaceOnUse" width="{TILE}" height="{TILE}"{turn}>"#
    );
    let c = warm_color(color, warmth);
    // Each strength is one path in tenths of a point, a grain the round cap
    // of a line of no length: a page draws dozens of these documents, and a
    // circle of its own for each grain made each 100 KB.
    for (strength, grains) in buckets.iter().enumerate() {
        let _ = write!(
            defs,
            r#"<path transform="scale(.1)" fill="none" stroke="{}" stroke-opacity="{}" stroke-width="{}" stroke-linecap="round" d="M0 0"#,
            Color { a: 1.0, ..c }.hex(),
            (c.a * (0.25 + strength as f64 * 0.25) * 1000.0).round() / 1000.0,
            size * 10.0
        );
        let mut last = (0, 0);
        for (x, y) in grains {
            let at = ((x * 10.0).round() as i32, (y * 10.0).round() as i32);
            let (dx, dy) = (at.0 - last.0, at.1 - last.1);
            let gap = if dy < 0 { "" } else { " " };
            let _ = write!(defs, "m{dx}{gap}{dy}h0");
            last = at;
        }
        defs.push_str(r#""/>"#);
    }
    defs.push_str("</pattern>");
}

// ── The dunes (skin_scenes.dart `_dunes`) ────────────────────────────────

const DUNES_DAY_SKY: [u32; 4] = [0xffe2_c29a, 0xffed_d3ae, 0xfff6_e4c8, 0xfff9_ecd8];
const DUNES_DAY: [[u32; 4]; 4] = [
    [0xfff3_ddbb, 0xffed_d1a8, 0xffe2_c29c, 0xffdd_ba92],
    [0xfff2_d3a4, 0xffe8_c189, 0xffd3_a77a, 0xffcc_9d6f],
    [0xfff1_c990, 0xffe3_b072, 0xffc0_8d5f, 0xffb4_8056],
    [0xfff0_c080, 0xffdd_a461, 0xffae_7a4f, 0xffa0_6e47],
];
const DUNES_NIGHT_SKY: [u32; 4] = [0xff0b_0a18, 0xff15_122a, 0xff23_1b35, 0xff3a_2735];
const DUNES_NIGHT: [[u32; 4]; 4] = [
    [0xff3b_2d3e, 0xff33_2838, 0xff24_1d30, 0xff21_1a2c],
    [0xff4a_3744, 0xff3d_2e3c, 0xff24_1c2e, 0xff1f_1828],
    [0xff5a_4248, 0xff47_343c, 0xff23_1a2a, 0xff1c_1523],
    [0xff68_4c4e, 0xff50_3a3e, 0xff21_1825, 0xff18_121d],
];

fn stars(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, down: f64, count: usize) {
    let white = argb(WHITE);
    for _ in 0..count {
        let p = (random.double() * w, random.double().powf(1.4) * h * down);
        let big = random.double() < 0.08;
        let r = if big {
            1.3 + random.double()
        } else {
            0.4 + random.double() * 0.7
        };
        let a = 0.35 + random.double() * 0.65;
        if big {
            c.glow(p, r * 5.0, with_alpha(white, 0.18 * a));
        }
        let tint = white.lerp(argb(0xffbf_d8ff), random.double());
        c.circle(p, r, with_alpha(tint, a), "");
    }
}

fn moon(c: &mut Canvas, at: (f64, f64), r: f64) {
    c.glow(at, r * 7.0, argb(0x33d8_e6ff));
    c.glow(at, r * 2.6, argb(0x40ee_f4ff));
    c.circle(at, r, argb(0xfff4_f1e4), "");
    for (dx, dy, s) in [(-0.3, -0.2, 0.28), (0.25, 0.15, 0.22), (-0.05, 0.38, 0.16)] {
        let blur = c.blur(r * 0.06);
        c.circle(
            (at.0 + dx * r, at.1 + dy * r),
            s * r,
            argb(0x2270_7a88),
            &blur,
        );
    }
}

struct DuneEdge {
    edge: Vec<(f64, f64)>,
    /// Each crest and the hollow before it: (x, y, valley x).
    peaks: Vec<(f64, f64, f64)>,
}

fn dune_edge(w: f64, random: &mut DartRandom, base: f64, height: f64, count: usize) -> DuneEdge {
    let f = PI * count as f64 / w;
    let p1 = random.double() * PI;
    let f2 = PI * 2.0 * (0.4 + random.double() * 0.5) / w;
    let p2 = random.double() * PI * 2.0;
    let f3 = PI * 2.0 * (0.5 + random.double() * 0.6) / w;
    let p3 = random.double() * PI * 2.0;
    let rise = |x: f64| {
        let u = f * x + p1 + 0.9 * (f3 * x + p3).sin();
        let ridge = 1.0 - (u + 0.55 * u.sin()).sin().abs();
        let crest = ridge.powf(1.6);
        height * (0.72 * crest + 0.28 * (0.5 + 0.5 * (f2 * x + p2).sin()))
    };
    const N: usize = 360;
    let edge: Vec<(f64, f64)> = (0..=N)
        .map(|i| {
            let x = w * (i as f64 / N as f64 * 1.1 - 0.05);
            (x, base - rise(x))
        })
        .collect();
    let mut peaks = Vec::new();
    for i in 1..N {
        if edge[i].1 < edge[i - 1].1 && edge[i].1 <= edge[i + 1].1 {
            let mut j = i - 1;
            while j > 0 && edge[j - 1].1 > edge[j].1 {
                j -= 1;
            }
            peaks.push((edge[i].0, edge[i].1, edge[j].0));
        }
    }
    DuneEdge { edge, peaks }
}

fn edge_at(edge: &[(f64, f64)], x: f64) -> f64 {
    for pair in edge.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.0 >= x {
            return a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(0.001));
        }
    }
    edge.last().map_or(0.0, |p| p.1)
}

#[allow(clippy::too_many_arguments)]
fn dune(
    c: &mut Canvas,
    w: f64,
    h: f64,
    random: &mut DartRandom,
    base: f64,
    height: f64,
    count: usize,
    tones: [Color; 4],
    night: bool,
    ripples: f64,
) {
    let DuneEdge { edge, peaks } = dune_edge(w, random, base, height, count);
    let mut body = vec![(edge[0].0, h)];
    body.extend(edge.iter().copied());
    body.push((edge[edge.len() - 1].0, h));
    let top = edge.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let fill = c.linear(
        (0.0, top),
        (0.0, h),
        &[tones[0], tones[1]],
        Some(&[0.0, 0.7]),
    );
    let body_points = points(&body);
    let _ = write!(c.body, r#"<polygon points="{body_points}" fill="{fill}"/>"#);
    let clip = c.id();
    let _ = write!(
        c.defs,
        r#"<clipPath id="c{clip}"><polygon points="{body_points}"/></clipPath>"#
    );
    let _ = write!(c.body, r#"<g clip-path="url(#c{clip})">"#);
    let depth = h - top;
    let mut i = 0.0;
    while i < 26.0 * ripples {
        let d = depth * (0.04 + random.double().powf(1.3) * 0.7);
        let x0 = random.double() * w;
        let span = w * (0.08 + random.double() * 0.2);
        let wobble = 2.0 + random.double() * 5.0;
        let phase = random.double() * 6.0;
        let line: Vec<(f64, f64)> = (0..=24)
            .map(|j| {
                let t = f64::from(j) / 24.0;
                let x = x0 + span * t;
                (
                    x,
                    edge_at(&edge, x) + d + (t * PI * 2.0 + phase).sin() * wobble,
                )
            })
            .collect();
        let fade = 1.0 - d / depth;
        let groove = c.paint("stroke", with_alpha(tones[3], 0.28 * fade));
        let _ = write!(
            c.body,
            r#"<polyline points="{}" fill="none" stroke-width="1.4" {groove}/>"#,
            points(&line)
        );
        let lit = if night {
            argb(0xffb8_a6c8)
        } else {
            argb(WHITE)
        };
        let ridge = c.paint(
            "stroke",
            with_alpha(lit, (if night { 0.12 } else { 0.3 }) * fade),
        );
        let below: Vec<(f64, f64)> = line.iter().map(|&(x, y)| (x, y + 1.6)).collect();
        let _ = write!(
            c.body,
            r#"<polyline points="{}" fill="none" stroke-width="1" {ridge}/>"#,
            points(&below)
        );
        i += 1.0;
    }
    for &(px, py, valley) in &peaks {
        let span = px - valley;
        let bend = span * (0.15 + random.double() * 0.25);
        let mut path = format!("M{},{}", r2(px), r2(py));
        for p in edge.iter().rev() {
            if p.0 < px && p.0 >= valley {
                let _ = write!(path, " L{},{}", r2(p.0), r2(p.1));
            }
        }
        let _ = write!(
            path,
            " L{},{} L{},{} C{},{} {},{} {},{} Z",
            r2(valley + span * 0.3),
            r2(h),
            r2(px - bend),
            r2(h),
            r2(px - bend * 1.4),
            r2(py + (h - py) * 0.6),
            r2(px + bend * 0.9),
            r2(py + (h - py) * 0.3),
            r2(px),
            r2(py)
        );
        let shade = c.linear((0.0, py), (0.0, h), &[tones[2], tones[3]], None);
        let warmed = c.linear(
            (0.0, py),
            (0.0, h),
            &[with_alpha(tones[1], 0.0), with_alpha(tones[1], 0.3)],
            None,
        );
        let _ = write!(
            c.body,
            r#"<path d="{path}" fill="{shade}"/><path d="{path}" fill="{warmed}"/>"#
        );
    }
    c.body.push_str("</g>");
    for &(px, py, _) in &peaks {
        let crest: Vec<(f64, f64)> = edge
            .iter()
            .copied()
            .filter(|p| p.0 >= px - 2.0 && p.0 < px + w * 0.12)
            .collect();
        if crest.len() < 2 {
            continue;
        }
        let shine = if night {
            with_alpha(argb(0xffe8_dcf0), 0.45)
        } else {
            with_alpha(argb(WHITE), 0.8)
        };
        let stroke = c.linear(
            (px, py),
            (px + w * 0.12, py),
            &[shine, with_alpha(argb(WHITE), 0.0)],
            None,
        );
        let blur = c.blur(0.8);
        let _ = write!(
            c.body,
            r#"<polyline points="{}" fill="none" stroke="{stroke}" stroke-width="2.2" stroke-linecap="round"{blur}/>"#,
            points(&crest)
        );
    }
}

fn dunes(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let sky: Vec<Color> = (if night {
        DUNES_NIGHT_SKY
    } else {
        DUNES_DAY_SKY
    })
    .into_iter()
    .map(argb)
    .collect();
    let fill = c.linear((0.0, 0.0), (0.0, h), &sky, Some(&[0.0, 0.25, 0.48, 0.62]));
    let _ = write!(
        c.body,
        r#"<rect width="{}" height="{}" fill="{fill}"/>"#,
        r2(w),
        r2(h)
    );
    let light = (w * 0.78, h * 0.36);
    if night {
        stars(c, w, h, random, 0.6, 220);
        // The band across the sky: what of it lies in the window, and as
        // far around as its blur reaches.
        const TURN: f64 = -0.35;
        let sigma = m * 0.05;
        let reach = sigma * 3.0;
        let (rx, ry) = (w * 0.65, h * 0.08);
        let (cx, cy) = (w * 0.5, h * 0.25);
        let half = (
            (rx * TURN.cos()).hypot(ry * TURN.sin()),
            (rx * TURN.sin()).hypot(ry * TURN.cos()),
        );
        let (left, right) = ((cx - half.0).max(0.0), (cx + half.0).min(w));
        let (top, bottom) = ((cy - half.1).max(0.0), (cy + half.1).min(h));
        let blur = c.blur_within(
            sigma,
            (
                left - reach,
                top - reach,
                right - left + reach * 2.0,
                bottom - top + reach * 2.0,
            ),
        );
        let paint = c.paint("fill", argb(0x14c8_b8ff));
        let _ = write!(
            c.body,
            r#"<g{blur}><ellipse cx="0" cy="0" rx="{}" ry="{}" {paint} transform="translate({} {}) rotate({})"/></g>"#,
            r2(rx),
            r2(ry),
            r2(cx),
            r2(cy),
            r2(TURN.to_degrees())
        );
        moon(c, (w * 0.86, h * 0.22), m * 0.06);
        moon(c, (w * 0.74, h * 0.14), m * 0.018);
        c.glow((w * 0.5, h * 0.58), w * 0.6, argb(0x4070_3040));
    } else {
        c.glow(light, m * 0.9, argb(0x55ff_e2b0));
        c.glow(light, m * 0.32, argb(0x99ff_f1d6));
        let blur = c.blur(m * 0.006);
        c.circle(light, m * 0.07, argb(0xffff_f6e6), &blur);
        for _ in 0..5 {
            let y = h * (0.12 + random.double() * 0.26);
            let x = w * (random.double() * 0.8);
            let width = w * (0.2 + random.double() * 0.3);
            let blur = c.blur(m * 0.008);
            let paint = c.paint("fill", argb(0x40ff_ffff));
            let _ = write!(
                c.body,
                r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {paint}{blur}/>"#,
                r2(x + width / 2.0),
                r2(y + m * 0.006),
                r2(width / 2.0),
                r2(m * 0.006)
            );
        }
    }
    const BASES: [f64; 4] = [0.6, 0.7, 0.82, 0.97];
    const HEIGHTS: [f64; 4] = [0.07, 0.11, 0.16, 0.22];
    const COUNTS: [usize; 4] = [4, 3, 3, 2];
    let tones = if night { DUNES_NIGHT } else { DUNES_DAY };
    for i in 0..4 {
        dune(
            c,
            w,
            h,
            random,
            h * BASES[i],
            h * HEIGHTS[i],
            COUNTS[i],
            tones[i].map(argb),
            night,
            0.3 + i as f64 * 0.35,
        );
        if i < 3 {
            let y = h * (BASES[i] - HEIGHTS[i] * 0.4);
            let haze = argb(if night { 0xff4a_3040 } else { 0xfff8_e8d0 });
            let (top, bottom) = (y - h * 0.08, y + h * 0.12);
            let fill = c.linear(
                (0.0, top),
                (0.0, bottom),
                &[
                    with_alpha(haze, 0.0),
                    with_alpha(haze, if night { 0.22 } else { 0.4 }),
                    with_alpha(haze, 0.0),
                ],
                None,
            );
            let _ = write!(
                c.body,
                r#"<rect y="{}" width="{}" height="{}" fill="{fill}"/>"#,
                r2(top),
                r2(w),
                r2(bottom - top)
            );
        }
    }
    let grain = c.id();
    noise_tile(
        &mut c.defs,
        &format!("n{grain}"),
        argb(if night { 0x33e8_c8a8 } else { 0x2e6a_4020 }),
        3.0,
        1.0,
        c.warmth,
        "",
    );
    let _ = write!(
        c.body,
        r#"<rect width="{}" height="{}" fill="url(#n{grain})"/>"#,
        r2(w),
        r2(h)
    );
}

/// The landscapes Lumtub paints (`sceneNames`).
const SCENES: &[&str] = &[
    "dunes",
    "underwater",
    "aurora",
    "city",
    "meadow",
    "sky",
    "collage",
];

fn scene(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let name = d.get("scene").and_then(Value::as_str).unwrap_or("");
    if !SCENES.contains(&name) {
        return;
    }
    let night = d.get("night") == Some(&Value::Bool(true));
    let mut random = DartRandom::new(seed(d, 3));
    match name {
        "meadow" => land::meadow(c, w, h, &mut random, night),
        "sky" => land::open_sky(c, w, h, &mut random, night),
        "collage" => land::collage(c, w, h, &mut random, night),
        "underwater" => sea::underwater(c, w, h, &mut random, night),
        "aurora" => sea::aurora(c, w, h, &mut random),
        "city" => sea::city(c, w, h, &mut random, night),
        _ => dunes(c, w, h, &mut random, night),
    }
}

/// The pattern ornament: a pattern over the whole window, fading out
/// towards `fade`'s edge.
fn pattern(c: &mut Canvas, w: f64, h: f64, d: &Value) {
    let mut layer = d.clone();
    if let (Some(object), Some(kind)) = (layer.as_object_mut(), d.get("pattern").cloned()) {
        object.insert("type".into(), kind);
    }
    let surface = serde_json::Map::from_iter([(
        "fill".to_owned(),
        Value::Array(vec![serde_json::json!({ "pattern": layer })]),
    )]);
    let Some(svg) = crate::skin_paint::svg(&surface, w, h, false, c.warmth, &|_| None) else {
        return;
    };
    let inner = svg
        .split_once('>')
        .map_or("", |(_, rest)| rest)
        .trim_end_matches("</svg>");
    let fade = d.get("fade").and_then(Value::as_str);
    let mask = match fade {
        Some(edge @ ("top" | "bottom")) => {
            let id = c.id();
            let (from, to) = if edge == "top" {
                (0.0, 1.0)
            } else {
                (1.0, 0.0)
            };
            let _ = write!(
                c.defs,
                r##"<linearGradient id="m{id}g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="{from}"/><stop offset="1" stop-color="#fff" stop-opacity="{to}"/></linearGradient><mask id="m{id}"><rect width="{}" height="{}" fill="url(#m{id}g)"/></mask>"##,
                r2(w),
                r2(h)
            );
            format!(r#" mask="url(#m{id})""#)
        }
        _ => String::new(),
    };
    // Nothing of a pattern is drawn past the window, so it needs no box
    // of its own to cut it (a nested document is a clip: two more layers).
    let _ = write!(c.body, "<g{mask}>{inner}</g>");
}

/// The ornaments of [side] at a window of [width] × [height] points, those
/// meant to lie over everything ([above]) or under the content, as an SVG
/// document; none when the skin has none there.
pub(crate) fn decorations(
    side: &Value,
    width: f64,
    height: f64,
    above: bool,
    warmth: f64,
) -> Option<String> {
    if !(width >= 1.0 && height >= 1.0 && width <= 16384.0 && height <= 16384.0) {
        return None;
    }
    let list = side.pointer("/window/decorations")?.as_array()?;
    let mut c = Canvas {
        defs: String::new(),
        body: String::new(),
        ids: 0,
        warmth,
    };
    let mut drawn = false;
    for d in list {
        let kind = d.get("type").and_then(Value::as_str).unwrap_or("");
        // Scenes always lie under the content.
        let on_top = kind != "scene" && d.get("above") == Some(&Value::Bool(true));
        if on_top != above {
            continue;
        }
        let before = c.body.len();
        match kind {
            "bubbles" => bubbles(&mut c, width, height, d),
            "sparkles" => sparkles(&mut c, width, height, d),
            "perspectiveGrid" => perspective_grid(&mut c, width, height, d),
            "beam" => beam(&mut c, width, height, d),
            "waves" => waves(&mut c, width, height, d),
            "scene" => scene(&mut c, width, height, d),
            "pattern" => pattern(&mut c, width, height, d),
            _ => {}
        }
        drawn |= c.body.len() > before;
    }
    drawn.then(|| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}"><defs>{}</defs>{}</svg>"#,
            r2(width),
            r2(height),
            r2(width),
            r2(height),
            c.defs,
            c.body
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn random_numbers_are_dart_s() {
        // From `dart run` on `Random(seed)`: nextDouble, nextInt(4),
        // nextBool, nextInt(5), nextDouble.
        for (seed, first, int4, boolean, int5, last) in [
            (
                3,
                0.363_206_015_190_036_6,
                2,
                false,
                2,
                0.802_347_016_819_133,
            ),
            (
                7,
                0.110_405_389_363_319_12,
                2,
                false,
                1,
                0.209_844_086_200_715_6,
            ),
            (
                11,
                0.538_217_821_580_298_7,
                1,
                true,
                0,
                0.172_399_000_914_709_83,
            ),
        ] {
            let mut r = DartRandom::new(seed);
            assert_eq!(r.double(), first);
            assert_eq!(r.int(4), int4);
            assert_eq!(r.boolean(), boolean);
            assert_eq!(r.int(5), int5);
            assert_eq!(r.double(), last);
        }
    }

    #[test]
    fn ornaments_go_under_or_over_the_content() {
        let side = json!({"window": {"decorations": [
            {"type": "sparkles", "count": 3},
            {"type": "pattern", "pattern": "scanlines", "color": "#00000020", "above": true, "fade": "top"},
            {"type": "scene", "scene": "dunes", "above": true}
        ]}});
        let below = decorations(&side, 800.0, 600.0, false, 0.0).expect("below");
        assert_eq!(below.matches(" Q").count(), 3 * 4);
        assert!(below.contains("clipPath"));
        let over = decorations(&side, 800.0, 600.0, true, 0.0).expect("above");
        assert!(over.contains("mask="));
        assert!(decorations(&json!({}), 800.0, 600.0, false, 0.0).is_none());
    }

    #[test]
    fn every_skin_s_ornaments_draw() {
        let skins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skins");
        let mut drawn = 0;
        for entry in std::fs::read_dir(skins).expect("skins") {
            let file = entry.expect("entry").path().join("skin.jsonc");
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };
            let skin = lumtub_settings::skin_tsx::read(&source).expect("skin");
            for mode in ["light", "dark"] {
                let side = lumtub_settings::skin_tsx::side(&skin, "desktop", mode);
                for above in [false, true] {
                    if let Some(svg) = decorations(&side, 1280.0, 800.0, above, 0.3) {
                        assert!(
                            svg.len() < 2 * 1024 * 1024,
                            "{}: {} bytes",
                            file.display(),
                            svg.len()
                        );
                        drawn += 1;
                    }
                }
            }
        }
        assert!(drawn >= 20, "only {drawn} drawn");
    }

    /// A phone draws the ornaments at the window's size in pixels, which
    /// NSH refuses past its budget of layers: nothing is drawn then. The
    /// skin with the most layers stands for the rest (drawing every skin
    /// at this size takes minutes).
    #[test]
    fn the_heaviest_ornaments_fit_a_phone_s_pixels() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../skins/scholar/skin.jsonc");
        let source = std::fs::read_to_string(file).expect("scholar");
        let skin = lumtub_settings::skin_tsx::read(&source).expect("skin");
        let side = lumtub_settings::skin_tsx::side(&skin, "phone", "dark");
        let svg = decorations(&side, 430.0, 932.0, false, 0.0).expect("ornaments");
        let drawn = nsh_core::svg::rasterize_scaled(svg.as_bytes(), 3.0);
        assert!(drawn.is_ok(), "{:?}", drawn.err());
    }

    /// A desktop draws them at the window's pixels too: a window filling a
    /// display of 3840 × 2160 at 175 % asked for 157 million pixels of
    /// layers for the dunes at night (the band across the sky, blurred in
    /// a box twice its own each way) and 216 million for a turned pattern
    /// (a rectangle larger than the window, cut and masked), over NSH's
    /// 67 million. The dunes at night hold the most now.
    #[test]
    fn the_heaviest_ornaments_fit_a_large_window_s_pixels() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../skins/dunes/skin.jsonc");
        let source = std::fs::read_to_string(file).expect("dunes");
        let skin = lumtub_settings::skin_tsx::read(&source).expect("skin");
        let side = lumtub_settings::skin_tsx::side(&skin, "desktop", "dark");
        let svg = decorations(&side, 2194.0, 1234.0, false, 0.0).expect("ornaments");
        let drawn = nsh_core::svg::rasterize_scaled(svg.as_bytes(), 1.75);
        assert!(drawn.is_ok(), "{:?}", drawn.err());
    }

    #[test]
    fn a_turned_pattern_stays_in_the_window() {
        let side = json!({"window": {"decorations": [
            {"type": "pattern", "pattern": "lines", "color": "#00000020", "angle": 45, "fade": "bottom"}
        ]}});
        let svg = decorations(&side, 800.0, 600.0, false, 0.0).expect("pattern");
        assert!(
            svg.contains(r#"patternTransform="rotate(45 400 300)""#),
            "{svg}"
        );
        assert!(
            svg.contains(r#"<rect width="800" height="600" fill="url(#p0)"/>"#),
            "{svg}"
        );
        assert_eq!(svg.matches("<svg").count(), 1, "{svg}");
    }
}
