//! The pieces and props the painted landscapes share (lib/ui/scene_props.dart
//! and the helpers of lib/ui/skin_scenes.dart). What is drawn many times is a
//! group of 100 units in `defs`, placed by `<use>`, so a scene stays small.
//! Blurs under two points are left out.

use std::f64::consts::PI;
use std::fmt::Write as _;

use super::{Canvas, DartRandom, WHITE, argb, r2, with_alpha};
use crate::skin_theme::Color;

pub(crate) type Point = (f64, f64);

pub(crate) fn white(a: f64) -> Color {
    with_alpha(argb(WHITE), a)
}

/// `fill="…"` of [color].
pub(crate) fn fill(c: &Canvas, color: Color) -> String {
    c.paint("fill", color)
}

/// The attributes of a line of [color], [width] points wide, round at its ends.
pub(crate) fn stroke(c: &Canvas, color: Color, width: f64) -> String {
    format!(
        r#"fill="none" stroke-width="{}" stroke-linecap="round" {}"#,
        r2(width),
        c.paint("stroke", color)
    )
}

pub(crate) fn path(c: &mut Canvas, d: &str, attrs: &str) {
    let _ = write!(c.body, r#"<path d="{d}" {attrs}/>"#);
}

pub(crate) fn polyline(list: &[Point]) -> String {
    format!("M{}", tenths(list))
}

/// [list] to a tenth of a point: long outlines are most of a scene's bytes.
fn tenths(list: &[Point]) -> String {
    let t = |v: f64| (v * 10.0).round() / 10.0;
    let mut out = String::new();
    for &(x, y) in list {
        let _ = write!(out, "{},{} ", t(x), t(y));
    }
    out.pop();
    out
}

pub(crate) fn ellipse(c: &mut Canvas, at: Point, rx: f64, ry: f64, attrs: &str) {
    let _ = write!(
        c.body,
        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {attrs}/>"#,
        r2(at.0),
        r2(at.1),
        r2(rx),
        r2(ry)
    );
}

pub(crate) fn rect(c: &mut Canvas, x: f64, y: f64, w: f64, h: f64, attrs: &str) {
    let _ = write!(
        c.body,
        r#"<rect x="{}" y="{}" width="{}" height="{}" {attrs}/>"#,
        r2(x),
        r2(y),
        r2(w),
        r2(h)
    );
}

/// A gradient from the top to the bottom of [top]..[bottom], filling [w] across.
pub(crate) fn sky(c: &mut Canvas, w: f64, top: f64, bottom: f64, colors: &[Color], at: &[f64]) {
    let paint = c.linear((0.0, top), (0.0, bottom), colors, Some(at));
    rect(c, 0.0, top, w, bottom - top, &format!(r#"fill="{paint}""#));
}

/// The outline of [list], closed along [bottom].
pub(crate) fn below(list: &[Point], bottom: f64) -> String {
    let (first, last) = (list[0], list[list.len() - 1]);
    format!(
        "M{},{} L{} L{},{}Z",
        r2(first.0),
        r2(bottom),
        tenths(list),
        r2(last.0),
        r2(bottom)
    )
}

/// Opens a group cut to [d]; close it with `</g>`.
pub(crate) fn clip(c: &mut Canvas, d: &str) {
    let id = c.id();
    let _ = write!(c.defs, r#"<clipPath id="c{id}"><path d="{d}"/></clipPath>"#);
    let _ = write!(c.body, r#"<g clip-path="url(#c{id})">"#);
}

/// A gradient in the box of whatever it fills, made once under [id]; used
/// with a `fill-opacity` for the strength.
pub(crate) fn shared(
    c: &mut Canvas,
    id: &str,
    radial: Option<Point>,
    colors: &[Color],
    stops: &[f64],
) -> String {
    let head = format!(r#"id="{id}">"#);
    if !c.defs.contains(&head) {
        let stops = c.stops(colors, Some(stops));
        let _ = match radial {
            Some((x, y)) => write!(
                c.defs,
                r#"<radialGradient cx="{x}" cy="{y}" r="0.5" {head}{stops}</radialGradient>"#
            ),
            // Upwards.
            None => write!(
                c.defs,
                r#"<linearGradient x1="0" y1="1" x2="0" y2="0" {head}{stops}</linearGradient>"#
            ),
        };
    }
    format!("url(#{id})")
}

/// Makes the group [id] once from what [draw] puts into the canvas.
fn symbol(c: &mut Canvas, id: &str, draw: impl FnOnce(&mut Canvas)) {
    if c.defs.contains(&format!(r#"<g id="{id}">"#)) {
        return;
    }
    let body = std::mem::take(&mut c.body);
    draw(c);
    let made = std::mem::replace(&mut c.body, body);
    let _ = write!(c.defs, r#"<g id="{id}">{made}</g>"#);
}

/// The group [id] of 100 units at [at], [sx] and [sy] times as large.
pub(crate) fn put(c: &mut Canvas, id: &str, at: Point, sx: f64, sy: f64) {
    let _ = write!(
        c.body,
        r##"<use href="#{id}" transform="translate({} {}) scale({:.4} {:.4})"/>"##,
        r2(at.0),
        r2(at.1),
        sx,
        sy
    );
}

/// Long, low swells (`_smoothRidge`).
pub(crate) fn smooth_ridge(w: f64, random: &mut DartRandom, base: f64, height: f64) -> Vec<Point> {
    let phase = random.double() * PI * 2.0;
    let turns = 0.5 + random.double() * 0.6;
    let phase2 = random.double() * PI * 2.0;
    (0..=120)
        .map(|i| {
            let x = w * f64::from(i) / 120.0;
            let u = x / w * PI * 2.0;
            let y = base
                - (u * turns + phase).sin() * height
                - (u * turns * 2.3 + phase2).sin() * height * 0.25;
            (x, y)
        })
        .collect()
}

/// The height of [ridge] at [x].
pub(crate) fn ground(ridge: &[Point], x: f64, w: f64) -> f64 {
    let i = (x.clamp(0.0, w) / w * (ridge.len() - 1) as f64).round() as usize;
    ridge[i.min(ridge.len() - 1)].1
}

/// A heaped cloud (`_cloud`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn cloud(
    c: &mut Canvas,
    at: Point,
    width: f64,
    random: &mut DartRandom,
    light: Color,
    shade: Color,
    opacity: f64,
) {
    let mut puffs = Vec::new();
    let count = 5 + random.int(4) as usize;
    for i in 0..count {
        let t = i as f64 / (count - 1) as f64;
        let r =
            width * (0.1 + 0.17 * ((0.15 + t * 0.7) * PI).sin()) * (0.85 + random.double() * 0.3);
        let y = at.1 - r * (0.55 + random.double() * 0.25);
        puffs.push(((at.0 - width * 0.38 + width * 0.76 * t, y), r));
    }
    for i in 0..7 {
        let t = f64::from(i) / 6.0;
        let r = width * 0.085 * (0.8 + random.double() * 0.3);
        puffs.push(((at.0 - width * 0.42 + width * 0.84 * t, at.1 - r * 0.2), r));
    }
    let (top, bottom) = (at.1 - width * 0.42, at.1 + width * 0.1);
    let paint = c.linear(
        (0.0, top),
        (0.0, bottom),
        &[light, light, shade],
        Some(&[0.0, 0.5, 1.0]),
    );
    let blur = c.blur_within(
        width * 0.012,
        (
            at.0 - width * 0.65,
            at.1 - width * 0.5,
            width * 1.3,
            width * 0.7,
        ),
    );
    let _ = write!(c.body, r#"<g opacity="{}"><g{blur}>"#, r2(opacity));
    for &(p, r) in &puffs {
        ellipse(c, p, r, r, &format!(r#"fill="{paint}""#));
    }
    c.body.push_str("</g>");
    let crown = shared(
        c,
        "crown",
        Some((0.5, 0.5)),
        &[white(0.85), white(0.0)],
        &[0.0, 1.0],
    );
    for &((x, y), r) in puffs.iter().take(count) {
        let top = (x - r * 0.12, y - r * 0.28);
        ellipse(c, top, r * 0.7, r * 0.7, &format!(r#"fill="{crown}""#));
    }
    c.body.push_str("</g>");
}

/// A sweeping ribbon of light (`_swoosh`).
pub(crate) fn swoosh(
    c: &mut Canvas,
    controls: [Point; 4],
    color: Color,
    thickness: f64,
    edge: f64,
) {
    let at = |t: f64| {
        let u = 1.0 - t;
        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        (0..4).fold((0.0, 0.0), |p, i| {
            (p.0 + controls[i].0 * k[i], p.1 + controls[i].1 * k[i])
        })
    };
    const STEPS: u32 = 48;
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    for i in 0..=STEPS {
        let t = f64::from(i) / f64::from(STEPS);
        let p = at(t);
        let (next, prev) = (at((t + 0.01).min(1.0)), at((t - 0.01).max(0.0)));
        let d = (next.0 - prev.0, next.1 - prev.1);
        let len = d.0.hypot(d.1).max(0.0001);
        let n = (-d.1 / len, d.0 / len);
        let width = thickness * (t * PI).sin().max(0.0).powf(0.8);
        top.push((p.0 - n.0 * width * 0.15, p.1 - n.1 * width * 0.15));
        bottom.push((p.0 + n.0 * width, p.1 + n.1 * width));
    }
    let mut ribbon = top.clone();
    ribbon.extend(bottom.iter().rev());
    let bound = |f: fn(f64, f64) -> f64, start: f64, x: bool| {
        ribbon
            .iter()
            .fold(start, |m, p| f(m, if x { p.0 } else { p.1 }))
    };
    let (left, right) = (
        bound(f64::min, f64::INFINITY, true),
        bound(f64::max, f64::NEG_INFINITY, true),
    );
    let (y0, y1) = (
        bound(f64::min, f64::INFINITY, false),
        bound(f64::max, f64::NEG_INFINITY, false),
    );
    let paint = c.linear(
        (left, 0.0),
        (right, 0.0),
        &[
            with_alpha(color, 0.0),
            with_alpha(color, color.a * 0.55),
            with_alpha(color, color.a * 0.2),
            with_alpha(color, 0.0),
        ],
        Some(&[0.0, 0.35, 0.75, 1.0]),
    );
    let sigma = thickness * 0.12;
    let blur = c.blur_within(
        sigma,
        (
            left - sigma * 3.0,
            y0 - sigma * 3.0,
            right - left + sigma * 6.0,
            y1 - y0 + sigma * 6.0,
        ),
    );
    path(
        c,
        &format!("{}Z", polyline(&ribbon)),
        &format!(r#"fill="{paint}"{blur}"#),
    );
    let line = c.linear(
        (left, 0.0),
        (right, 0.0),
        &[white(0.0), white(edge), white(0.0)],
        None,
    );
    path(
        c,
        &polyline(&top),
        &format!(r#"fill="none" stroke="{line}" stroke-width="1.6""#),
    );
}

/// Out-of-focus lights (`_bokeh`) in [x], [y], [w], [h].
pub(crate) fn bokeh(
    c: &mut Canvas,
    (x, y, w, h): (f64, f64, f64, f64),
    random: &mut DartRandom,
    color: Color,
    count: usize,
    size: f64,
) {
    let paint = shared(
        c,
        &format!("bk{}", &color.hex()[1..]),
        Some((0.5, 0.5)),
        &[
            with_alpha(color, 0.35),
            with_alpha(color, 0.55),
            with_alpha(color, 0.0),
        ],
        &[0.0, 0.82, 1.0],
    );
    for _ in 0..count {
        let p = (x + random.double() * w, y + random.double() * h);
        let r = size * (0.3 + random.double());
        let a = 0.25 + random.double() * 0.75;
        let attrs = format!(r#"fill="{paint}" fill-opacity="{}""#, r2(color.a * a));
        ellipse(c, p, r, r, &attrs);
    }
}

/// [color] turned [degrees] round the colour wheel, washed out to a
/// saturation of 0.35.
fn flare_hue(color: Color, degrees: f64) -> Color {
    let max = color.r.max(color.g).max(color.b);
    let delta = max - color.r.min(color.g).min(color.b);
    let hue = if delta == 0.0 {
        0.0
    } else if max == color.r {
        60.0 * ((color.g - color.b) / delta).rem_euclid(6.0)
    } else if max == color.g {
        60.0 * ((color.b - color.r) / delta + 2.0)
    } else {
        60.0 * ((color.r - color.g) / delta + 4.0)
    };
    let hue = (hue + degrees).rem_euclid(360.0);
    let channel = |n: f64| {
        let k = (n + hue / 60.0).rem_euclid(6.0);
        max - max * 0.35 * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    Color {
        r: channel(5.0),
        g: channel(3.0),
        b: channel(1.0),
        a: 1.0,
    }
}

/// A shining sun with a string of flare rings (`_flare`).
pub(crate) fn flare(c: &mut Canvas, at: Point, towards: Point, size: f64, tint: Color) {
    c.glow(at, size * 4.0, with_alpha(tint, 0.35));
    c.glow(at, size * 1.4, with_alpha(tint, 0.85));
    c.circle(at, size * 0.35, white(1.0), "");
    for i in 0..6 {
        let a = f64::from(i) / 6.0 * PI;
        let d = (a.cos() * size * 3.0, a.sin() * size * 3.0);
        let line = polyline(&[(at.0 - d.0, at.1 - d.1), (at.0 + d.0, at.1 + d.1)]);
        let attrs = stroke(c, white(0.25), 3.0);
        path(c, &line, &attrs);
    }
    for (t, r, a, ring) in [
        (0.35, 0.5, 0.16, false),
        (0.55, 0.25, 0.22, true),
        (0.8, 0.9, 0.08, false),
        (1.05, 0.35, 0.18, true),
        (1.3, 0.6, 0.1, false),
    ] {
        let p = (at.0 + (towards.0 - at.0) * t, at.1 + (towards.1 - at.1) * t);
        c.circle(p, size * r, with_alpha(flare_hue(tint, t * 120.0), a), "");
        if ring {
            let attrs = stroke(c, white(a * 1.6), 1.2);
            ellipse(c, p, size * r, size * r, &attrs);
        }
    }
}

/// A rounded hill shaded like polished plastic (`_glossyHill`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn glossy_hill(
    c: &mut Canvas,
    (w, h): (f64, f64),
    ridge: &[Point],
    top: Color,
    foot: Color,
    light: f64,
    shine: f64,
) {
    let d = below(ridge, h);
    let crest = ridge.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let low = ridge.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let paint = c.linear((0.0, crest), (0.0, h), &[top, foot], None);
    path(c, &d, &format!(r#"fill="{paint}""#));
    clip(c, &d);
    c.glow(
        (light, crest + (h - crest) * 0.1),
        w * 0.45,
        white(0.25 * shine),
    );
    let shifted = |by: f64| polyline(&ridge.iter().map(|&(x, y)| (x, y + by)).collect::<Vec<_>>());
    let blur = c.blur_within(7.0, (-10.0, crest - 25.0, w + 20.0, low - crest + 60.0));
    let attrs = stroke(c, white(0.32 * shine), 14.0);
    path(c, &shifted(7.0), &format!("{attrs}{blur}"));
    let attrs = stroke(c, white(0.6 * shine), 2.0);
    path(c, &shifted(2.0), &attrs);
    c.body.push_str("</g>");
}

/// The id of the gloss of [strength] percent, with or without its shadow.
pub(crate) fn gloss(c: &mut Canvas, strength: u32, shadow: bool) -> String {
    let id = format!("gl{strength}{}", u8::from(shadow));
    symbol(c, &id, |c| {
        let s = f64::from(strength) / 100.0;
        let paint = c.linear(
            (0.0, -100.0),
            (0.0, 0.0),
            &[white(0.95 * s), white(0.15 * s)],
            None,
        );
        path(
            c,
            "M-86.9,33A93,93 0 1 1 91.8,-14.7A95,95 0 0 0 -86.9,33Z",
            &format!(r#"fill="{paint}""#),
        );
        if shadow {
            let attrs = fill(c, with_alpha(argb(0xff00_203a), 0.12 * s));
            path(
                c,
                "M-82.4,59.1A95,95 0 1 1 103,28.2A94,94 0 0 0 -82.4,59.1Z",
                &attrs,
            );
        }
        let low = c.radial((0.0, 62.0), 25.0, &[white(0.45 * s), white(0.0)], None);
        ellipse(c, (0.0, 62.0), 60.0, 25.0, &format!(r#"fill="{low}""#));
        c.circle((-42.0, -50.0), 7.0, white(0.9 * s), "");
    });
    id
}

/// A round gel ball (`gelOrb`).
pub(crate) fn gel_orb(c: &mut Canvas, at: Point, r: f64, color: Color) {
    let id = format!("orb{}", &color.hex()[1..]);
    let gloss = gloss(c, 100, true);
    symbol(c, &id, |c| {
        let dark = color.lerp(argb(0xff00_2010), 0.6);
        let shade = c.radial(
            (5.0, 12.0),
            112.0,
            &[
                with_alpha(dark, 0.3),
                with_alpha(dark, 0.3),
                with_alpha(dark, 0.0),
            ],
            Some(&[0.0, 0.78, 1.0]),
        );
        ellipse(c, (5.0, 12.0), 112.0, 112.0, &format!(r#"fill="{shade}""#));
        let body = c.radial(
            (10.0, 35.0),
            150.0,
            &[
                color.lerp(argb(WHITE), 0.55),
                color,
                color.lerp(argb(0xff00_2a10), 0.45),
            ],
            None,
        );
        ellipse(c, (0.0, 0.0), 100.0, 100.0, &format!(r#"fill="{body}""#));
        let _ = write!(c.body, r##"<use href="#{gloss}"/>"##);
    });
    put(c, &id, at, r / 100.0, r / 100.0);
}

/// A soap bubble (`rainbowBubble`).
pub(crate) fn rainbow_bubble(c: &mut Canvas, at: Point, r: f64, opacity: f64) {
    let id = format!("rb{}", (opacity * 100.0).round());
    symbol(c, &id, |c| {
        let body = c.radial(
            (0.0, 0.0),
            100.0,
            &[
                white(0.02 * opacity),
                white(0.06 * opacity),
                white(0.5 * opacity),
            ],
            Some(&[0.0, 0.78, 1.0]),
        );
        ellipse(c, (0.0, 0.0), 100.0, 100.0, &format!(r#"fill="{body}""#));
        // The sweep of colours round the rim, in twelve arcs.
        const HUES: [(u32, f64); 6] = [
            (0xffff_7ad9, 0.45),
            (0xffff_e27a, 0.4),
            (0xff7a_ffb0, 0.4),
            (0xff7a_d8ff, 0.5),
            (0xffb0_7aff, 0.45),
            (0xffff_7ad9, 0.45),
        ];
        for i in 0..12 {
            let t = (f64::from(i) + 0.5) / 12.0 * 5.0;
            let (k, f) = (t as usize, t.fract());
            let (a, b) = (HUES[k], HUES[(k + 1).min(5)]);
            let color = argb(a.0).lerp(argb(b.0), f);
            let alpha = (a.1 + (b.1 - a.1) * f) * opacity;
            let from = 0.6 + f64::from(i) / 12.0 * PI * 2.0;
            let to = from + PI / 6.0;
            let d = format!(
                "M{},{}A94,94 0 0 1 {},{}",
                r2(from.cos() * 94.0),
                r2(from.sin() * 94.0),
                r2(to.cos() * 94.0),
                r2(to.sin() * 94.0)
            );
            let attrs = format!(
                r#"fill="none" stroke-width="9" {}"#,
                c.paint("stroke", with_alpha(color, alpha))
            );
            path(c, &d, &attrs);
        }
        let shine = c.linear(
            (0.0, -63.0),
            (0.0, -21.0),
            &[white(0.9 * opacity), white(0.0)],
            None,
        );
        ellipse(
            c,
            (-32.0, -42.0),
            40.0,
            21.0,
            &format!(r#"fill="{shine}" transform="rotate(-28.6 -32 -42)""#),
        );
        c.circle((45.0, 45.0), 10.0, white(0.6 * opacity), "");
    });
    put(c, &id, at, r / 100.0, r / 100.0);
}

const CONTINENTS: [&[Point]; 6] = [
    &[
        (-0.7, -0.62),
        (-0.5, -0.74),
        (-0.3, -0.68),
        (-0.2, -0.52),
        (-0.34, -0.4),
        (-0.26, -0.28),
        (-0.38, -0.16),
        (-0.5, -0.2),
        (-0.62, -0.34),
        (-0.78, -0.4),
    ],
    &[
        (-0.3, -0.06),
        (-0.12, 0.02),
        (-0.06, 0.2),
        (-0.16, 0.44),
        (-0.26, 0.7),
        (-0.36, 0.62),
        (-0.38, 0.38),
        (-0.46, 0.16),
    ],
    &[
        (0.08, -0.62),
        (0.3, -0.76),
        (0.6, -0.66),
        (0.8, -0.48),
        (0.66, -0.3),
        (0.5, -0.32),
        (0.4, -0.18),
        (0.26, -0.2),
        (0.12, -0.36),
    ],
    &[
        (0.14, -0.08),
        (0.36, -0.1),
        (0.48, 0.08),
        (0.44, 0.34),
        (0.3, 0.58),
        (0.2, 0.42),
        (0.12, 0.16),
    ],
    &[(0.6, 0.42), (0.76, 0.4), (0.8, 0.54), (0.64, 0.6)],
    &[(0.56, 0.1), (0.64, 0.06), (0.68, 0.16), (0.6, 0.2)],
];

/// The Earth as a glossy marble (`globe`).
pub(crate) fn globe(c: &mut Canvas, at: Point, r: f64, night: bool, green: bool, turn: f64) {
    let clear = argb(0x0000_c8ff);
    let air = with_alpha(argb(if night { 0xff3f_a8ff } else { 0xffbf_f4ff }), 0.6);
    let halo = c.radial(
        at,
        r * 1.12,
        &[clear, clear, air, clear],
        Some(&[0.0, 0.82, 0.9, 1.0]),
    );
    ellipse(c, at, r * 1.12, r * 1.12, &format!(r#"fill="{halo}""#));
    let id = c.id();
    let _ = write!(
        c.defs,
        r#"<clipPath id="c{id}"><circle cx="{}" cy="{}" r="{}"/></clipPath>"#,
        r2(at.0),
        r2(at.1),
        r2(r)
    );
    let _ = write!(c.body, r#"<g clip-path="url(#c{id})">"#);
    let seas = if green {
        [0xff7f_e3ff, 0xff1d_9bd8, 0xff0a_4f94]
    } else {
        [0xff5f_c8ff, 0xff15_70c8, 0xff06_2f6e]
    };
    let sea = c.radial(
        (at.0 - r * 0.35, at.1 - r * 0.4),
        r * 1.7,
        &seas.map(argb),
        None,
    );
    ellipse(c, at, r, r, &format!(r#"fill="{sea}""#));
    let lands = if green {
        [0xffb8_f26a, 0xff4d_ba2a, 0xff1f_7a1a]
    } else {
        [0xff9e_db6a, 0xff4f_a83a, 0xff7a_8a3a]
    };
    // The box is the one of the old app, which lies beside the turned
    // land: the land comes out in the first colour.
    let land = c.linear(
        (at.0 - r, at.1 - r),
        (at.0 + r, at.1 + r),
        &lands.map(argb),
        None,
    );
    let dark = argb(if green { 0xff1f_7a1a } else { 0xff6a_7a2a });
    let forest = shared(
        c,
        if green { "forestg" } else { "forest" },
        Some((0.5, 0.5)),
        &[
            with_alpha(dark, 0.5),
            with_alpha(dark, 0.4),
            with_alpha(dark, 0.0),
        ],
        &[0.0, 0.7, 1.0],
    );
    let _ = write!(
        c.body,
        r#"<g transform="translate({} {}) rotate({})">"#,
        r2(at.0),
        r2(at.1),
        r2(turn.to_degrees())
    );
    for shape in CONTINENTS {
        let pts: Vec<Point> = shape
            .iter()
            .map(|&(x, y)| {
                let q = (x * r * 0.82, y * r * 0.82);
                // Pressed towards the rim, as on a sphere.
                let d = q.0.hypot(q.1) / r;
                if d == 0.0 {
                    return q;
                }
                let k = (d.min(1.0) * PI / 2.0).sin() / d;
                (q.0 * k, q.1 * k)
            })
            .collect();
        let mid = |a: Point, b: Point| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let start = mid(pts[pts.len() - 1], pts[0]);
        let mut d = format!("M{},{}", r2(start.0), r2(start.1));
        for (i, &p) in pts.iter().enumerate() {
            let m = mid(p, pts[(i + 1) % pts.len()]);
            let _ = write!(d, "Q{},{} {},{}", r2(p.0), r2(p.1), r2(m.0), r2(m.1));
        }
        d.push('Z');
        let shallows = stroke(
            c,
            with_alpha(argb(0xff8f_f0ff), if night { 0.25 } else { 0.5 }),
            r * 0.08,
        );
        path(c, &d, &shallows);
        path(c, &d, &format!(r#"fill="{land}""#));
        let (mut lo, mut hi) = (pts[0], pts[0]);
        for p in &pts {
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        let (bw, bh) = (hi.0 - lo.0, hi.1 - lo.1);
        ellipse(
            c,
            (lo.0 + bw * 0.5, lo.1 + bh * 0.425),
            bw * 0.22,
            bh * 0.2,
            &format!(r#"fill="{forest}""#),
        );
    }
    c.body.push_str("</g>");
    let blur = c.blur_within(r * 0.04, (at.0 - r, at.1 - r, r * 2.0, r * 2.0));
    let _ = write!(c.body, "<g{blur}>");
    let swirl = stroke(c, white(if night { 0.3 } else { 0.6 }), r * 0.06);
    for (dx, dy, w, from, sweep) in [
        (-0.3, -0.45, 0.5, 3.6_f64, 1.6_f64),
        (0.25, 0.1, 0.42, 0.2, 1.9),
        (-0.1, 0.55, 0.36, 3.3, 1.2),
        (0.45, -0.3, 0.3, 4.2, 1.3),
        (0.1, -0.15, 0.22, 1.2, 2.4),
        (-0.5, 0.2, 0.2, 5.0, 1.8),
        (0.4, 0.5, 0.25, 2.6, 1.5),
    ] {
        let (cx, cy, radius) = (at.0 + dx * r, at.1 + dy * r, w * r);
        let to = from + sweep;
        let d = format!(
            "M{},{}A{rr},{rr} 0 0 1 {},{}",
            r2(cx + from.cos() * radius),
            r2(cy + from.sin() * radius),
            r2(cx + to.cos() * radius),
            r2(cy + to.sin() * radius),
            rr = r2(radius)
        );
        path(c, &d, &swirl);
    }
    c.body.push_str("</g>");
    let none = argb(0);
    let shade = c.radial(
        (at.0 - r * 0.45, at.1 - r * 0.5),
        r * 2.3,
        &[
            none,
            none,
            with_alpha(argb(0xff02_102a), if night { 0.75 } else { 0.45 }),
        ],
        Some(&[0.0, 0.55, 1.0]),
    );
    ellipse(c, at, r, r, &format!(r#"fill="{shade}""#));
    c.body.push_str("</g>");
    let gloss = gloss(c, if night { 55 } else { 90 }, false);
    put(c, &gloss, at, r / 100.0, r / 100.0);
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FishKind {
    Clown,
    Tang,
    Angel,
    Gold,
}

/// A glossy tropical fish facing right, or left when [flip] (`tropicalFish`).
pub(crate) fn tropical_fish(
    c: &mut Canvas,
    at: Point,
    length: f64,
    kind: FishKind,
    flip: bool,
    night: bool,
) {
    let (main, deep, fin) = match kind {
        FishKind::Clown => (0xffff_8a1a, 0xffe0_500a, 0xffff_7a10),
        FishKind::Tang => (0xff2a_6bff, 0xff0b_2fa0, 0xffff_d21a),
        FishKind::Angel => (0xffff_e23a, 0xff1a_6acf, 0xff3a_a8ff),
        FishKind::Gold => (0xffff_a42a, 0xffe8_650a, 0xffff_c870),
    };
    let id = format!("fish{}{}", kind as u8, u8::from(night));
    symbol(c, &id, |c| {
        let h = match kind {
            FishKind::Angel => 75.0,
            FishKind::Tang => 52.0,
            _ => 42.0,
        };
        let v = |k: f64| r2(h * k);
        let body = format!(
            "M50,0C42,{} -15,{} -36,{}L-36,{}C-15,{} 42,{} 50,0Z",
            v(-0.75),
            v(-0.85),
            v(-0.05),
            v(0.05),
            v(0.85),
            v(0.75)
        );
        let tail = format!(
            "M-30,0Q-50,{} -62,{}Q-52,0 -62,{}Q-50,{} -30,0Z",
            v(-0.2),
            v(-0.62),
            v(0.62),
            v(0.2)
        );
        let back = if kind == FishKind::Angel { -1.5 } else { -1.05 };
        let top = format!("M10,{}Q-10,{} -30,{}Z", v(-0.6), v(back), v(-0.35));
        if night {
            let glow = c.radial(
                (0.0, 0.0),
                70.0,
                &[with_alpha(argb(main), 0.25), with_alpha(argb(main), 0.0)],
                None,
            );
            ellipse(c, (0.0, 0.0), 70.0, 70.0, &format!(r#"fill="{glow}""#));
        }
        let alpha = if kind == FishKind::Gold { 0.7 } else { 0.95 };
        let fins = fill(c, with_alpha(argb(fin), alpha));
        path(c, &tail, &fins);
        path(c, &top, &fins);
        let paint = c.linear(
            (0.0, -h),
            (0.0, h),
            &[argb(main).lerp(argb(WHITE), 0.35), argb(main), argb(deep)],
            Some(&[0.0, 0.45, 1.0]),
        );
        path(c, &body, &format!(r#"fill="{paint}""#));
        clip(c, &body);
        match kind {
            FishKind::Clown => {
                for x in [28.0, 0.0, -26.0] {
                    let edge = format!(r#"rx="6" {}"#, fill(c, argb(0xff1a_1010)));
                    rect(c, x - 6.8, -h * 1.1 - 1.8, 13.6, h * 2.2 + 3.6, &edge);
                    let band = format!(r#"rx="5" {}"#, fill(c, white(1.0)));
                    rect(c, x - 5.0, -h * 1.1, 10.0, h * 2.2, &band);
                }
            }
            FishKind::Tang => {
                let d = format!(
                    "M35,{}Q0,{} -30,{}Q-5,{} 15,{}Q0,{} 35,{}",
                    v(-0.25),
                    v(-0.65),
                    v(-0.1),
                    v(0.05),
                    v(-0.05),
                    v(-0.25),
                    v(-0.25)
                );
                let attrs = fill(c, argb(0xff0a_1440));
                path(c, &d, &attrs);
            }
            FishKind::Angel => {
                let attrs = stroke(c, with_alpha(argb(0xff1a_6acf), 0.85), 4.0);
                for i in 0..7 {
                    let x = -30.0 + f64::from(i) * 13.0;
                    path(c, &polyline(&[(x, -h), (x - 8.0, h)]), &attrs);
                }
            }
            FishKind::Gold => {}
        }
        let attrs = fill(c, white(0.5));
        ellipse(c, (13.0, -h * 0.4), 25.0, h * 0.22, &attrs);
        c.body.push_str("</g>");
        c.circle((30.0, -h * 0.12), 5.5, white(1.0), "");
        c.circle((31.0, -h * 0.12), 3.5, argb(0xff0a_1420), "");
        c.circle((29.5, -h * 0.14), 1.2, white(1.0), "");
    });
    let k = length / 100.0;
    put(c, &id, at, if flip { -k } else { k }, k);
}

/// Where water meets air, seen from the side (`waterline`).
pub(crate) fn waterline(
    c: &mut Canvas,
    (w, h): (f64, f64),
    level: f64,
    random: &mut DartRandom,
    water: &[Color],
    night: bool,
) {
    let crest: Vec<Point> = (0..=160)
        .map(|i| {
            let x = w * f64::from(i) / 160.0;
            let u = x / w * PI * 2.0;
            let y = level + (u * 1.6 + 0.7).sin() * h * 0.018 + (u * 4.3 + 2.0).sin() * h * 0.008;
            (x, y)
        })
        .collect();
    let body = below(&crest, h);
    let start = level - h * 0.03;
    let thin: Vec<Color> = water.iter().map(|&w| with_alpha(w, w.a * 0.94)).collect();
    let paint = c.linear((0.0, start), (0.0, h), &thin, None);
    path(c, &body, &format!(r#"fill="{paint}""#));
    clip(c, &body);
    let light = stroke(c, white(if night { 0.08 } else { 0.22 }), 1.6);
    let _ = write!(c.body, "<g {light}>");
    for _ in 0..70 {
        let at = (random.double() * w, level + random.double() * (h - level));
        let width = 14.0 + random.double() * 34.0;
        ellipse(c, at, width / 2.0, width * 0.225, "");
    }
    c.body.push_str("</g>");
    let band = c.linear(
        (0.0, start),
        (0.0, level + h * 0.06),
        &[white(if night { 0.2 } else { 0.55 }), white(0.0)],
        None,
    );
    rect(c, 0.0, start, w, h * 0.09, &format!(r#"fill="{band}""#));
    c.body.push_str("</g>");
    let line = polyline(&crest);
    let blur = c.blur_within(5.0, (-10.0, start - 20.0, w + 20.0, h * 0.06 + 40.0));
    let attrs = stroke(c, white(if night { 0.2 } else { 0.55 }), 7.0);
    path(c, &line, &format!("{attrs}{blur}"));
    let attrs = stroke(c, white(if night { 0.5 } else { 0.95 }), 1.8);
    path(c, &line, &attrs);
    let drop = shared(
        c,
        if night { "spray1" } else { "spray0" },
        Some((0.5, 0.5)),
        &[white(0.2), white(if night { 0.35 } else { 0.85 })],
        &[0.3, 1.0],
    );
    for _ in 0..4 {
        let from = crest[20 + random.int(120) as usize];
        for _ in 0..14 {
            let a = -PI / 2.0 + (random.double() - 0.5) * 1.6;
            let d = h * (0.02 + random.double() * 0.07);
            let r = 1.5 + random.double() * 4.5;
            let at = (from.0 + a.cos() * d, from.1 + a.sin() * d);
            ellipse(c, at, r, r, &format!(r#"fill="{drop}""#));
            c.circle((at.0 - r * 0.3, at.1 - r * 0.35), r * 0.28, white(1.0), "");
        }
    }
}

/// A white wind turbine standing at [foot] (`_turbine`).
pub(crate) fn turbine(c: &mut Canvas, foot: Point, height: f64, turn: f64, night: bool) {
    let white = argb(if night { 0xff9f_b4cc } else { WHITE });
    let hub = (foot.0, foot.1 - height);
    let paint = c.linear(
        (foot.0 - height * 0.03, 0.0),
        (foot.0 + height * 0.03, 0.0),
        &[white, white.lerp(argb(0xff8f_a6bc), 0.5)],
        None,
    );
    let mast = format!(
        "{}Z",
        polyline(&[
            (foot.0 - height * 0.025, foot.1),
            (hub.0 - height * 0.01, hub.1),
            (hub.0 + height * 0.01, hub.1),
            (foot.0 + height * 0.025, foot.1),
        ])
    );
    path(c, &mast, &format!(r#"fill="{paint}""#));
    let attrs = fill(c, white);
    for i in 0..3 {
        let a = turn + f64::from(i) * PI * 2.0 / 3.0;
        let tip = (a.cos() * height * 0.55, a.sin() * height * 0.55);
        let side = (-a.sin() * height * 0.035, a.cos() * height * 0.035);
        let d = format!(
            "M{},{}Q{},{} {},{}Z",
            r2(hub.0),
            r2(hub.1),
            r2(hub.0 + tip.0 * 0.3 + side.0),
            r2(hub.1 + tip.1 * 0.3 + side.1),
            r2(hub.0 + tip.0),
            r2(hub.1 + tip.1)
        );
        path(c, &d, &attrs);
    }
    c.circle(hub, height * 0.03, white, "");
    if night {
        c.circle((hub.0, hub.1 - height * 0.04), 2.0, argb(0xffff_4d6a), "");
    }
}
