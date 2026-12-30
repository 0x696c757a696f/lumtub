//! The meadow, the open sky and the millennium collage (lib/ui/skin_scenes.dart
//! `_meadow`, `_sky`, `_collage`) and the props only they use. The random
//! numbers are drawn in the old order, so the pictures are the same.

use std::f64::consts::PI;
use std::fmt::Write as _;

use super::props::{
    FishKind, Point, bokeh, cloud, ellipse, fill, flare, gel_orb, globe, gloss, glossy_hill,
    ground, path, polyline, put, rainbow_bubble, shared, sky as gradient, smooth_ridge, stroke,
    swoosh, tropical_fish, turbine, white,
};
use super::{Canvas, DartRandom, WHITE, argb, moon, r2, stars, with_alpha};
use crate::skin_theme::Color;

const MEADOW_DAY_SKY: [u32; 4] = [0xff0f_7fe0, 0xff3f_a9f5, 0xff8f_d3ff, 0xffdd_f4ff];
const MEADOW_NIGHT_SKY: [u32; 4] = [0xff04_0c2c, 0xff0b_2260, 0xff16_408c, 0xff2a_6cb0];
const MEADOW_DAY_HILLS: [[u32; 2]; 3] = [
    [0xffb4_ea7a, 0xff7c_cb3e],
    [0xff8e_db45, 0xff4f_ae1e],
    [0xff76_d02e, 0xff2e_8e10],
];
const MEADOW_NIGHT_HILLS: [[u32; 2]; 3] = [
    [0xff1f_5a6a, 0xff14_3e4c],
    [0xff1a_5a4a, 0xff0f_3a30],
    [0xff16_584a, 0xff0a_3028],
];

/// `M… C… ` through the four points of a ribbon given in parts of the window.
fn across(w: f64, h: f64, parts: [(f64, f64); 4]) -> [Point; 4] {
    parts.map(|(x, y)| (w * x, h * y))
}

/// A drop of water on the grass (`_droplet`, not a bubble).
fn droplet(c: &mut Canvas, at: Point, r: f64, rim: Color) {
    let body = shared(
        c,
        "dew",
        Some((0.6, 0.65)),
        &[
            with_alpha(rim, 0.25),
            with_alpha(rim, 0.35),
            with_alpha(rim, 0.75),
        ],
        &[0.0, 0.75, 1.0],
    );
    ellipse(c, at, r, r, &format!(r#"fill="{body}""#));
    // Upwards, as `shared` lays a gradient in a box.
    let shine = shared(c, "dewlight", None, &[white(0.0), white(0.95)], &[0.0, 1.0]);
    ellipse(
        c,
        (at.0 - r * 0.25, at.1 - r * 0.45),
        r * 0.475,
        r * 0.25,
        &format!(r#"fill="{shine}""#),
    );
    c.circle((at.0 + r * 0.42, at.1 + r * 0.5), r * 0.12, white(0.7), "");
}

/// A clear glass ball with `inside` painted in it; `inside` gets the ball's
/// box as its left top corner and its side (`glassOrb`).
fn glass_orb(
    c: &mut Canvas,
    at: Point,
    r: f64,
    night: bool,
    inside: impl FnOnce(&mut Canvas, Point, f64),
) {
    let tint = argb(0xff9f_e6ff);
    let dark = argb(0xff00_304a);
    let shade = c.radial(
        (at.0, at.1 + r * 1.08),
        r * 0.8,
        &[
            with_alpha(dark, if night { 0.3 } else { 0.18 }),
            with_alpha(dark, 0.0),
        ],
        None,
    );
    ellipse(
        c,
        (at.0, at.1 + r * 1.08),
        r * 0.8,
        r * 0.11,
        &format!(r#"fill="{shade}""#),
    );
    let id = c.id();
    let _ = write!(
        c.defs,
        r#"<clipPath id="c{id}"><circle cx="{}" cy="{}" r="{}"/></clipPath>"#,
        r2(at.0),
        r2(at.1),
        r2(r)
    );
    // The world inside, a little larger, as seen through the curve.
    let _ = write!(
        c.body,
        r#"<g clip-path="url(#c{id})"><g transform="translate({} {}) scale(1.08) translate({} {})">"#,
        r2(at.0),
        r2(at.1),
        r2(-at.0),
        r2(-at.1)
    );
    inside(c, (at.0 - r, at.1 - r), r * 2.0);
    c.body.push_str("</g>");
    let glass = c.radial(
        at,
        r,
        &[
            with_alpha(tint, 0.0),
            with_alpha(tint, 0.05),
            with_alpha(tint.lerp(argb(0xff0a_4a8a), 0.5), 0.55),
        ],
        Some(&[0.0, 0.7, 1.0]),
    );
    ellipse(c, at, r, r, &format!(r#"fill="{glass}""#));
    c.body.push_str("</g>");
    let rim = stroke(c, white(0.7), (r * 0.02).max(1.0));
    ellipse(c, at, r, r, &rim);
    let shine = gloss(c, if night { 60 } else { 100 }, true);
    put(c, &shine, at, r / 100.0, r / 100.0);
}

/// A puffy star of clear coloured glass (`glassStar`).
fn glass_star(c: &mut Canvas, at: Point, r: f64, color: Color, turn: f64) {
    let polar = |from: Point, a: f64, rr: f64| (from.0 + a.cos() * rr, from.1 + a.sin() * rr);
    let star = |from: Point| {
        let first = polar(from, turn, r);
        let mut d = format!("M{},{}", r2(first.0), r2(first.1));
        for i in 1..=10 {
            let k = f64::from(i);
            let tip = polar(
                from,
                turn + k * PI / 5.0,
                if i % 2 == 0 { r } else { r * 0.5 },
            );
            let ctrl = polar(from, turn + (k - 0.5) * PI / 5.0, r * 0.62);
            let _ = write!(
                d,
                "Q{},{} {},{}",
                r2(ctrl.0),
                r2(ctrl.1),
                r2(tip.0),
                r2(tip.1)
            );
        }
        d
    };
    let shadow = fill(c, with_alpha(color.lerp(argb(0xff00_1830), 0.6), 0.25));
    path(c, &star((at.0 + r * 0.06, at.1 + r * 0.1)), &shadow);
    let body = star(at);
    let glass = c.radial(
        (at.0 - r * 0.2, at.1 - r * 0.3),
        r * 1.4,
        &[
            with_alpha(color.lerp(argb(WHITE), 0.55), 0.85),
            with_alpha(color, 0.75),
            with_alpha(color.lerp(argb(0xff00_1a40), 0.35), 0.95),
        ],
        None,
    );
    path(c, &body, &format!(r#"fill="{glass}""#));
    let shine = shared(
        c,
        "starlight",
        None,
        &[white(0.0), white(0.75)],
        &[0.0, 1.0],
    );
    ellipse(
        c,
        (at.0 - r * 0.15, at.1 - r * 0.33),
        r * 0.5,
        r * 0.3,
        &format!(r#"fill="{shine}""#),
    );
    let edge = stroke(c, white(0.55), (r * 0.04).max(0.8));
    path(c, &body, &edge);
}

/// The slice of a circle from the angle `from` over `sweep`.
fn slice(at: Point, r: f64, from: f64, sweep: f64) -> String {
    format!(
        "M{},{}L{},{}A{rr},{rr} 0 0 1 {},{}Z",
        r2(at.0),
        r2(at.1),
        r2(at.0 + from.cos() * r),
        r2(at.1 + from.sin() * r),
        r2(at.0 + (from + sweep).cos() * r),
        r2(at.1 + (from + sweep).sin() * r),
        rr = r2(r)
    )
}

/// A shining disc with rainbow light running round it (`disc`).
fn disc(c: &mut Canvas, at: Point, r: f64, turn: f64, label: Option<Color>, dim: f64) {
    let dark = argb(0x3300_1830);
    let below_at = (at.0 + r * 0.04, at.1 + r * 0.07);
    let shadow = c.radial(
        below_at,
        r * 1.06,
        &[dark, dark, with_alpha(dark, 0.0)],
        Some(&[0.0, 0.88, 1.0]),
    );
    ellipse(
        c,
        below_at,
        r * 1.06,
        r * 1.06,
        &format!(r#"fill="{shadow}""#),
    );
    let silver = c.radial(
        at,
        r,
        &[argb(0xfff6_f8fa), argb(0xffd5_dce4), argb(0xffae_b8c4)],
        None,
    );
    ellipse(c, at, r, r, &format!(r#"fill="{silver}""#));
    // The sweep of colours in slices, two between each pair.
    const SWEEP: [u32; 12] = [
        0x00ff_ffff,
        0x66ff_8ae0,
        0x66ff_e08a,
        0x668a_ffc0,
        0x668a_d8ff,
        0x00ff_ffff,
        0x00ff_ffff,
        0x55b0_8aff,
        0x558a_d8ff,
        0x558a_ffb8,
        0x55ff_e08a,
        0x00ff_ffff,
    ];
    let step = PI * 2.0 / 22.0;
    for i in 0..22_u32 {
        let k = (i / 2) as usize;
        let color = argb(SWEEP[k]).lerp(argb(SWEEP[k + 1]), 0.25 + 0.5 * f64::from(i % 2));
        if color.a > 0.02 {
            let attrs = fill(c, color);
            path(c, &slice(at, r, turn + f64::from(i) * step, step), &attrs);
        }
    }
    if let Some(label) = label {
        c.circle(at, r * 0.72, label, "");
    }
    let ring = |c: &mut Canvas, radius: f64, width: f64, color: Color| {
        let attrs = stroke(c, color, width);
        ellipse(c, at, radius, radius, &attrs);
    };
    for i in 0..9 {
        ring(c, r * (0.45 + f64::from(i) * 0.06), 0.6, white(0.18));
    }
    c.circle(at, r * 0.3, argb(0xffe9_eef3), "");
    ring(c, r * 0.3, r * 0.02, argb(0xffb8_c2ce));
    c.circle(at, r * 0.12, argb(0x66a8_c8e0), "");
    ring(c, r * 0.12, r * 0.025, argb(0xffcb_d3dd));
    for (from, sweep, alpha) in [(turn - 2.3, 0.35, 0.55), (turn + 0.85, 0.3, 0.35)] {
        let attrs = fill(c, white(alpha));
        path(c, &slice(at, r, from, sweep), &attrs);
    }
    if dim > 0.0 {
        c.circle(at, r, with_alpha(argb(0xff06_1430), dim), "");
    }
}

/// Two glossy leaves on a short stem (`sprout`).
fn sprout(c: &mut Canvas, foot: Point, size: f64, night: bool) {
    let (x, y) = foot;
    let stem = format!(
        "M{},{}Q{},{} {},{}",
        r2(x),
        r2(y),
        r2(x + size * 0.05),
        r2(y - size * 0.5),
        r2(x),
        r2(y - size * 0.75)
    );
    let attrs = stroke(
        c,
        argb(if night { 0xff3e_8a4a } else { 0xff5c_bf2a }),
        size * 0.07,
    );
    path(c, &stem, &attrs);
    let leaf_colors: &[u32] = if night {
        &[0xff6f_d08a, 0xff1e_6a3a]
    } else {
        &[0xffd6_ff8a, 0xff6c_d13a, 0xff2e_9a1e]
    };
    for side in [-1.0, 1.0] {
        let base = (x, y - size * 0.72);
        let tip = (base.0 + side * size * 0.62, base.1 - size * 0.3);
        let leaf = format!(
            "M{},{}Q{},{} {},{}Q{},{} {},{}Z",
            r2(base.0),
            r2(base.1),
            r2(base.0 + side * size * 0.2),
            r2(base.1 - size * 0.42),
            r2(tip.0),
            r2(tip.1),
            r2(base.0 + side * size * 0.42),
            r2(base.1 + size * 0.06),
            r2(base.0),
            r2(base.1)
        );
        let colors: Vec<Color> = leaf_colors.iter().map(|&v| argb(v)).collect();
        let green = c.linear(
            (0.0, base.1 - size * 0.34),
            (0.0, base.1 + size * 0.03),
            &colors,
            None,
        );
        path(c, &leaf, &format!(r#"fill="{green}""#));
        // The vein and the shine.
        let end = (
            base.0 + (tip.0 - base.0) * 0.85,
            base.1 + (tip.1 - base.1) * 0.85,
        );
        let attrs = stroke(c, white(0.45), size * 0.02);
        path(c, &polyline(&[base, end]), &attrs);
        let attrs = fill(c, white(0.3));
        ellipse(
            c,
            (base.0 + side * size * 0.27, base.1 - size * 0.22),
            size * 0.17,
            size * 0.07,
            &attrs,
        );
    }
}

/// A butterfly of blue glass, wings a little open (`butterfly`).
fn butterfly(c: &mut Canvas, at: Point, size: f64, color: Color, turn: f64) {
    let v = |k: f64| r2(size * k);
    let _ = write!(
        c.body,
        r#"<g transform="translate({} {}) rotate({})">"#,
        r2(at.0),
        r2(at.1),
        r2(turn.to_degrees())
    );
    for side in [-1.0, 1.0] {
        let upper = format!(
            "M0,0C{},{} {},{} {},{}Q{},{} 0,0Z",
            v(side * 0.2),
            v(-0.7),
            v(side * 0.95),
            v(-0.75),
            v(side * 0.8),
            v(-0.15),
            v(side * 0.5),
            v(0.05)
        );
        let lower = format!(
            "M0,{y}C{},{} {},{} {},{}Q{},{} 0,{y}Z",
            v(side * 0.55),
            v(0.05),
            v(side * 0.6),
            v(0.55),
            v(side * 0.25),
            v(0.5),
            v(side * 0.05),
            v(0.4),
            y = v(0.02)
        );
        // Deepest away from the body.
        let glass = c.radial(
            (side * size * 0.15, size * 0.1),
            size,
            &[
                with_alpha(color.lerp(argb(WHITE), 0.6), 0.85),
                with_alpha(color, 0.8),
                with_alpha(color.lerp(argb(0xff00_1a50), 0.4), 0.95),
            ],
            None,
        );
        for wing in [lower, upper] {
            path(c, &wing, &format!(r#"fill="{glass}""#));
            let edge = stroke(c, white(0.6), (size * 0.03).max(0.8));
            path(c, &wing, &edge);
        }
    }
    let attrs = fill(c, color.lerp(argb(0xff00_1a50), 0.5));
    ellipse(c, (0.0, size * 0.1), size * 0.045, size * 0.3, &attrs);
    c.body.push_str("</g>");
}

/// Rolling glossy hills under a bright sky, a green Earth with a sprout,
/// turbines, butterflies and bubbles (`_meadow`).
pub(super) fn meadow(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let hills = if night {
        MEADOW_NIGHT_HILLS
    } else {
        MEADOW_DAY_HILLS
    };
    let sky = if night {
        MEADOW_NIGHT_SKY
    } else {
        MEADOW_DAY_SKY
    };
    gradient(c, w, 0.0, h, &sky.map(argb), &[0.0, 0.3, 0.55, 0.72]);
    let light = (w * 0.2, h * 0.12);
    if night {
        stars(c, w, h, random, 0.55, 120);
        moon(c, light, m * 0.035);
        bokeh(
            c,
            (0.0, 0.0, w, h * 0.5),
            random,
            argb(0xff7f_d8ff),
            14,
            26.0,
        );
    } else {
        flare(c, light, (w * 0.7, h * 0.65), m * 0.06, argb(0xffff_f6d8));
        let area = (light.0 - w * 0.25, light.1 - h * 0.2, w * 0.5, h * 0.4);
        bokeh(c, area, random, argb(WHITE), 12, 22.0);
    }
    for _ in 0..4 {
        let width = w * (0.14 + random.double() * 0.12);
        let x = w * (0.3 + random.double() * 0.65);
        let y = h * (0.26 + random.double() * 0.18);
        cloud(
            c,
            (x, y),
            width,
            random,
            argb(if night { 0xff5c_82c0 } else { WHITE }),
            argb(if night { 0xff2e_4e8a } else { 0xffd6_eeff }),
            if night { 0.45 } else { 0.92 },
        );
    }
    swoosh(
        c,
        across(w, h, [(-0.1, 0.42), (0.3, 0.12), (0.65, 0.5), (1.1, 0.18)]),
        argb(if night { 0xff6f_e0ff } else { WHITE }),
        h * 0.06,
        if night { 0.5 } else { 0.85 },
    );
    swoosh(
        c,
        across(w, h, [(-0.05, 0.2), (0.35, 0.36), (0.6, 0.05), (1.05, 0.3)]),
        argb(if night { 0xff9f_8cff } else { 0xffe6_fbff }),
        h * 0.035,
        0.6,
    );
    let ridges: Vec<Vec<Point>> = (0..3)
        .map(|i| {
            let k = f64::from(i) / 2.0;
            smooth_ridge(w, random, h * (0.6 + k * 0.14), h * (0.05 + k * 0.03))
        })
        .collect();
    let shine = if night { 0.35 } else { 0.75 };
    let hill = |c: &mut Canvas, i: usize| {
        let [top, foot] = hills[i].map(argb);
        // Half the points draw the same swell in half the bytes.
        let drawn: Vec<Point> = ridges[i].iter().copied().step_by(2).collect();
        glossy_hill(c, (w, h), &drawn, top, foot, light.0, shine);
    };
    hill(c, 0);
    for i in 0..5 {
        let x = w * (0.04 + f64::from(i) * 0.07 + random.double() * 0.03);
        let y = ground(&ridges[0], x, w);
        let height = h * (0.09 + random.double() * 0.04);
        let turn = random.double() * PI;
        turbine(c, (x, y + 3.0), height, turn, night);
    }
    hill(c, 1);
    hill(c, 2);
    let base = ground(&ridges[2], w * 0.72, w);
    let r = m * 0.17;
    let earth = (w * 0.72, base - r * 0.7);
    globe(c, earth, r, night, true, 0.3);
    sprout(c, (earth.0 + r * 0.05, earth.1 - r * 0.96), r * 0.6, night);
    for _ in 0..9 {
        let r = 4.0 + random.double() * 10.0;
        let x = w * random.double();
        let y = h * (0.86 + random.double() * 0.12);
        let rim = argb(if night { 0xff8f_e8ff } else { WHITE });
        droplet(c, (x, y), r, rim);
    }
    for _ in 0..12 {
        let r = 10.0 + random.double().powi(2) * 48.0;
        let x = w * (0.3 + random.double() * 0.7);
        let y = h * (0.06 + random.double() * 0.62);
        rainbow_bubble(c, (x, y), r, if night { 0.6 } else { 1.0 });
    }
    butterfly(
        c,
        (w * 0.56, h * 0.5),
        m * 0.06,
        argb(if night { 0xff6f_a8ff } else { 0xff2e_9bff }),
        -0.3,
    );
    butterfly(
        c,
        (w * 0.9, h * 0.4),
        m * 0.045,
        argb(if night { 0xff8f_7fff } else { 0xff4f_c8ff }),
        0.4,
    );
}

/// The colours of the glass stars.
fn star_colors(night: bool) -> &'static [u32] {
    if night {
        &[0xff7f_9fff, 0xffb0_8aff]
    } else {
        &[0xff3a_8cff, 0xff7a_b8ff, 0xff9a_7aff]
    }
}

/// The small meadow inside the glass ball of [open_sky].
fn orb_meadow(c: &mut Canvas, corner: Point, side: f64, night: bool) {
    let _ = write!(
        c.body,
        r#"<g transform="translate({} {})">"#,
        r2(corner.0),
        r2(corner.1)
    );
    let sky = if night {
        MEADOW_NIGHT_SKY
    } else {
        MEADOW_DAY_SKY
    };
    gradient(
        c,
        side,
        0.0,
        side,
        &sky.map(argb),
        &[0.0, 0.333, 0.667, 1.0],
    );
    cloud(
        c,
        (side * 0.35, side * 0.38),
        side * 0.4,
        &mut DartRandom::new(5),
        argb(if night { 0xff5c_82c0 } else { WHITE }),
        argb(0xffd6_eeff),
        if night { 0.4 } else { 0.9 },
    );
    let hills = if night {
        MEADOW_NIGHT_HILLS
    } else {
        MEADOW_DAY_HILLS
    };
    for (i, hill) in (0_u8..).zip(hills) {
        let ridge = smooth_ridge(
            side,
            &mut DartRandom::new(11 + i64::from(i)),
            side * (0.6 + f64::from(i) * 0.1),
            side * 0.05,
        );
        let [top, foot] = hill.map(argb);
        glossy_hill(c, (side, side), &ridge, top, foot, side * 0.3, 0.6);
    }
    turbine(c, (side * 0.65, side * 0.6), side * 0.28, 0.4, night);
    c.body.push_str("</g>");
}

/// Big clouds below, ribbons of light, bubbles, glass stars and a clear ball
/// holding a little green world (`_sky`).
pub(super) fn open_sky(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let sky: [u32; 4] = if night {
        [0xff03_0a26, 0xff07_1c52, 0xff0f_3a86, 0xff1c_5daa]
    } else {
        [0xff0a_6fd6, 0xff2d_9bf0, 0xff7c_cbff, 0xffd4_f0ff]
    };
    gradient(c, w, 0.0, h, &sky.map(argb), &[0.0, 0.35, 0.75, 1.0]);
    if night {
        stars(c, w, h, random, 0.7, 160);
    } else {
        let sun = (w * 0.82, h * 0.12);
        flare(c, sun, (w * 0.25, h * 0.65), m * 0.06, argb(0xffff_f9e6));
    }
    for i in 0..6 {
        let width = w * (0.2 + random.double() * 0.18);
        let x = w * (f64::from(i) / 5.0) + (random.double() - 0.5) * w * 0.1;
        let y = h * (0.86 + random.double() * 0.12);
        cloud(
            c,
            (x, y),
            width,
            random,
            argb(if night { 0xff4f_78bc } else { WHITE }),
            argb(if night { 0xff22_3e78 } else { 0xffcd_e8ff }),
            if night { 0.55 } else { 0.95 },
        );
    }
    let ribbon = argb(if night { 0xff5f_d8ff } else { WHITE });
    swoosh(
        c,
        across(w, h, [(-0.1, 0.7), (0.25, 0.25), (0.6, 0.85), (1.1, 0.35)]),
        ribbon,
        h * 0.09,
        0.8,
    );
    swoosh(
        c,
        across(w, h, [(-0.1, 0.5), (0.3, 0.65), (0.7, 0.2), (1.1, 0.55)]),
        argb(if night { 0xff8c_7cff } else { 0xffb8_f0ff }),
        h * 0.05,
        0.6,
    );
    swoosh(
        c,
        across(w, h, [(-0.1, 0.3), (0.35, 0.45), (0.55, 0.1), (1.1, 0.25)]),
        ribbon,
        h * 0.025,
        0.7,
    );
    let light = argb(if night { 0xff7f_d8ff } else { WHITE });
    bokeh(c, (0.0, 0.0, w, h), random, light, 22, 24.0);
    glass_orb(
        c,
        (w * 0.8, h * 0.62),
        m * 0.13,
        night,
        |c, corner, side| {
            orb_meadow(c, corner, side, night);
        },
    );
    let colors = star_colors(night);
    for i in 0..5 {
        let x = w * (0.45 + random.double() * 0.5);
        let y = h * (0.1 + random.double() * 0.5);
        let r = m * (0.03 + random.double() * 0.035);
        let turn = -PI / 2.0 + (random.double() - 0.5) * 0.6;
        glass_star(c, (x, y), r, argb(colors[i % colors.len()]), turn);
    }
    for _ in 0..14 {
        let r = 5.0 + random.double().powi(2) * 40.0;
        let x = w * random.double();
        let y = h * random.double() * 0.8;
        rainbow_bubble(c, (x, y), r, if night { 0.6 } else { 1.0 });
    }
}

/// Discs, a crystal ball with a city inside, the Earth in a drop of water,
/// glass stars, gel balls, a goldfish and a butterfly (`_collage`).
pub(super) fn collage(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let sky: [u32; 4] = if night {
        [0xff04_1038, 0xff0a_2468, 0xff12_3c8c, 0xff0c_2a66]
    } else {
        [0xff0a_5fd0, 0xff1e_8ef0, 0xff4f_c4f8, 0xff2a_a8e0]
    };
    gradient(c, w, 0.0, h, &sky.map(argb), &[0.0, 0.4, 0.7, 1.0]);
    swoosh(
        c,
        across(w, h, [(-0.1, 0.75), (0.3, 0.35), (0.6, 0.9), (1.1, 0.45)]),
        argb(if night { 0xff5f_d8ff } else { WHITE }),
        h * 0.08,
        0.8,
    );
    swoosh(
        c,
        across(w, h, [(-0.1, 0.35), (0.35, 0.5), (0.6, 0.1), (1.1, 0.3)]),
        argb(if night { 0xff8c_7cff } else { 0xffb8_f0ff }),
        h * 0.04,
        0.6,
    );
    let light = argb(if night { 0xff7f_d8ff } else { WHITE });
    bokeh(c, (0.0, 0.0, w, h), random, light, 30, 22.0);
    let dim = if night { 0.7 } else { 0.0 };
    disc(c, (w * 0.86, h * 0.2), m * 0.2, 0.4, None, dim);
    let label = argb(0x553a_8cff);
    disc(c, (w * 0.7, h * 0.1), m * 0.12, 1.6, Some(label), dim);
    glass_orb(c, (w * 0.16, h * 0.7), m * 0.2, night, |c, corner, side| {
        let _ = write!(
            c.body,
            r#"<g transform="translate({} {})">"#,
            r2(corner.0),
            r2(corner.1)
        );
        super::sea::city(c, side, side, &mut DartRandom::new(9), night);
        c.body.push_str("</g>");
    });
    let drop = (w * 0.9, h * 0.62);
    let dr = m * 0.09;
    globe(c, drop, dr * 0.8, night, false, 0.8);
    let p = |x: f64, y: f64| format!("{},{}", r2(drop.0 + dr * x), r2(drop.1 + dr * y));
    let tear = format!(
        "M{}C{} {} {}A{rr},{rr} 0 0 1 {}C{} {} {}Z",
        p(0.0, -1.9),
        p(0.35, -1.3),
        p(1.0, -0.6),
        p(1.0, 0.0),
        p(-1.0, 0.0),
        p(-1.0, -0.6),
        p(-0.35, -1.3),
        p(0.0, -1.9),
        rr = r2(dr)
    );
    let water = c.radial(
        (drop.0, drop.1 - dr * 0.4),
        dr * 1.5,
        &[argb(0x0080_e0ff), argb(0x1080_e0ff), argb(0xaa2a_8ad8)],
        Some(&[0.0, 0.7, 1.0]),
    );
    path(c, &tear, &format!(r#"fill="{water}""#));
    let edge = stroke(c, white(0.7), 1.5);
    path(c, &tear, &edge);
    let shine = gloss(c, 80, false);
    put(c, &shine, drop, dr / 100.0, dr / 100.0);
    let colors = star_colors(night);
    for (x, y, r, i) in [
        (0.52, 0.12, 0.05, 0),
        (0.62, 0.42, 0.035, 2),
        (0.38, 0.3, 0.03, 1),
        (0.95, 0.88, 0.045, 2),
        (0.3, 0.92, 0.035, 0),
    ] {
        let turn = -PI / 2.0 + (x - 0.5);
        glass_star(
            c,
            (w * x, h * y),
            m * r,
            argb(colors[i % colors.len()]),
            turn,
        );
    }
    let green = argb(if night { 0xff1f_5a2c } else { 0xff4c_d03a });
    for (x, y, r) in [(0.42, 0.78, 0.045), (0.47, 0.86, 0.028), (0.74, 0.8, 0.035)] {
        gel_orb(c, (w * x, h * y), m * r, green);
    }
    tropical_fish(
        c,
        (w * 0.6, h * 0.66),
        m * 0.16,
        FishKind::Gold,
        false,
        night,
    );
    butterfly(
        c,
        (w * 0.32, h * 0.48),
        m * 0.07,
        argb(if night { 0xff6f_a8ff } else { 0xff2e_9bff }),
        -0.25,
    );
    for _ in 0..22 {
        let r = 5.0 + random.double().powi(2) * 44.0;
        let x = w * random.double();
        let y = h * random.double();
        rainbow_bubble(c, (x, y), r, if night { 0.6 } else { 1.0 });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_landscapes_draw_on_a_phone_and_a_large_window() {
        for name in ["meadow", "sky", "collage"] {
            for night in [false, true] {
                for (w, h, scale) in [(430.0, 932.0, 3.0), (2194.0, 1234.0, 1.75)] {
                    let side = json!({"window": {"decorations": [
                        {"type": "scene", "scene": name, "night": night}
                    ]}});
                    let svg = super::super::decorations(&side, w, h, false, 0.0).expect("scene");
                    assert!(svg.len() < 192 * 1024, "{name}: {} bytes", svg.len());
                    let drawn = nsh_core::svg::rasterize_scaled(svg.as_bytes(), scale);
                    assert!(drawn.is_ok(), "{name} {w}: {:?}", drawn.err());
                }
            }
        }
    }
}
