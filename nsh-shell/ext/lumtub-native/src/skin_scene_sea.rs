//! The sea from under water, the northern lights and the green city of
//! tomorrow (lib/ui/skin_scenes.dart `_underwater`, `_aurora`, `_city`).
//! The random numbers are drawn in the old order, so everything falls
//! where it did.

use std::f64::consts::PI;
use std::fmt::Write as _;

use super::props::{
    self, FishKind, Point, bokeh, ellipse, fill, path, polyline, rect, stroke, swoosh, white,
};
use super::{Canvas, DartRandom, argb, moon, points, r2, stars, with_alpha};
use crate::skin_theme::Color;

const SEA_DAY: [u32; 4] = [0xff7f_f0f5, 0xff22_c4df, 0xff0a_8fbf, 0xff05_608f];
const SEA_NIGHT: [u32; 4] = [0xff14_5a86, 0xff0a_3a6a, 0xff06_2650, 0xff03_1634];

/// Under the sea.
pub(super) fn underwater(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let water = if night { SEA_NIGHT } else { SEA_DAY }.map(argb);
    props::sky(c, w, 0.0, h, &water, &[0.0, 0.3, 0.65, 1.0]);
    let surface = if night {
        [0x667f_d0ff, 0x0000_0000]
    } else {
        [0xe6ff_ffff, 0x00ff_ffff]
    };
    props::sky(c, w, 0.0, h * 0.1, &surface.map(argb), &[0.0, 1.0]);
    let ripple = stroke(c, white(if night { 0.15 } else { 0.5 }), 2.0);
    let _ = write!(c.body, "<g {ripple}>");
    for _ in 0..30 {
        let y = random.double() * h * 0.08;
        let x = random.double() * w;
        let width = 30.0 + random.double() * 90.0;
        let (rx, ry) = (width / 2.0, width * 0.09);
        let (from, to) = (0.2_f64, PI - 0.2);
        let d = format!(
            "M{},{}A{},{} 0 0 1 {},{}",
            r2(x + from.cos() * rx),
            r2(y + from.sin() * ry),
            r2(rx),
            r2(ry),
            r2(x + to.cos() * rx),
            r2(y + to.sin() * ry)
        );
        path(c, &d, "");
    }
    c.body.push_str("</g>");
    // The shafts of light, screened over the water.
    let source = (w * 0.35, -h * 0.3);
    let length = h * 1.4;
    let shine = if night {
        [0x4096_c8ff, 0x0096_c8ff]
    } else {
        [0x80ff_ffff, 0x00ff_ffff]
    };
    let paint = c.radial(source, length, &shine.map(argb), None);
    let blur = c.blur_within(6.0, (-20.0, -20.0, w + 40.0, h + 40.0));
    let _ = write!(c.body, r#"<g style="mix-blend-mode:screen"><g{blur}>"#);
    for _ in 0..10 {
        let a = PI / 2.0 + (random.double() - 0.5) * 1.1;
        let spread = 0.012 + random.double() * 0.03;
        let end = |a: f64| (source.0 + a.cos() * length, source.1 + a.sin() * length);
        let beam = polyline(&[source, end(a - spread), end(a + spread)]);
        path(c, &format!("{beam}Z"), &format!(r#"fill="{paint}""#));
    }
    c.body.push_str("</g></g>");
    swoosh(
        c,
        [
            (-w * 0.1, h * 0.62),
            (w * 0.3, h * 0.35),
            (w * 0.65, h * 0.8),
            (w * 1.1, h * 0.5),
        ],
        argb(if night { 0xff4f_e0ff } else { 0xffcf_ffff }),
        h * 0.07,
        0.6,
    );
    dolphin(c, (w * 0.3, h * 0.24), m * 0.32, night);
    jellyfish(c, (w * 0.82, h * 0.2), m * 0.07, night);
    jellyfish(c, (w * 0.9, h * 0.36), m * 0.045, night);
    let sand = props::smooth_ridge(w, random, h * 0.9, h * 0.03);
    let corals = if night {
        [0xffb0_609a, 0xff7a_5ac0, 0xffc0_7a50, 0xff4f_a0a0]
    } else {
        [0xffff_6fa8, 0xffb0_7aff, 0xffff_9a4a, 0xff2f_d0c0]
    }
    .map(argb);
    let weed = stroke(c, argb(if night { 0xff2a_7a5a } else { 0xff3a_cb6a }), 5.0);
    for i in 0..10 {
        let x = w * random.double();
        let height = h * (0.12 + random.double() * 0.12);
        let mut blade = vec![(x, h)];
        blade.extend((1..=8).map(|k| {
            let k = f64::from(k);
            (
                x + (k * 0.9 + f64::from(i)).sin() * 10.0,
                h - height * k / 8.0,
            )
        }));
        path(c, &polyline(&blade), &weed);
    }
    for i in 0..9 {
        let x = w * (i as f64 / 8.0) + (random.double() - 0.5) * w * 0.06;
        let foot = props::ground(&sand, x, w) + 6.0;
        let size = m * (0.1 + random.double() * 0.08);
        coral(c, (x, foot), size, corals[i % 4], random);
    }
    // Round coral heads and anemones between them.
    for i in 0..12 {
        let x = w * random.double();
        let ground = props::ground(&sand, x, w);
        let r = m * (0.025 + random.double() * 0.035);
        let at = (x, ground + r * 0.2);
        // Cut at the sand: the sand is drawn over the rest.
        props::gel_orb(c, at, r, corals[(i + 1) % 4]);
    }
    let (top, foot) = if night {
        (0xff6a_8aa8, 0xff3a_5470)
    } else {
        (0xffff_f4d6, 0xffe6_d2a2)
    };
    props::glossy_hill(
        c,
        (w, h),
        &sand,
        argb(top),
        argb(foot),
        w * 0.35,
        if night { 0.3 } else { 0.8 },
    );
    const KINDS: [FishKind; 4] = [
        FishKind::Clown,
        FishKind::Tang,
        FishKind::Angel,
        FishKind::Gold,
    ];
    for i in 0..7 {
        let at = (
            w * (0.08 + random.double() * 0.84),
            h * (0.45 + random.double() * 0.35),
        );
        let length = m * (0.06 + random.double() * 0.05);
        let flip = random.boolean();
        props::tropical_fish(c, at, length, KINDS[i % 4], flip, night);
    }
    for _ in 0..22 {
        let right = random.double() < 0.6;
        let x = if right {
            w * (0.7 + random.double() * 0.3)
        } else {
            w * random.double()
        };
        let r = random.double().powi(2) * 30.0 + 3.0;
        let at = (x, random.double() * h * 0.85);
        props::rainbow_bubble(c, at, r, if night { 0.55 } else { 1.0 });
    }
    let lights = if night { argb(0xff40_e0ff) } else { white(1.0) };
    bokeh(c, (0.0, 0.0, w, h), random, lights, 24, 12.0);
}

/// A leaping dolphin, facing right.
fn dolphin(c: &mut Canvas, at: Point, l: f64, night: bool) {
    let p = |k: f64| r2(l * k);
    let _ = write!(
        c.body,
        r#"<g transform="translate({} {}) rotate({})">"#,
        r2(at.0),
        r2(at.1),
        r2((-0.35_f64).to_degrees())
    );
    let body = format!(
        "M{},{}Q{},0 {},{}C{},{} {},{} {},{}L{},{}Q{},0 {},{}L{},{}C{},{} {},{} {},{}Z",
        p(0.55),
        p(0.02),
        p(0.62),
        p(0.48),
        p(-0.03),
        p(0.3),
        p(-0.16),
        p(-0.15),
        p(-0.17),
        p(-0.42),
        p(-0.02),
        p(-0.58),
        p(-0.12),
        p(-0.54),
        p(-0.6),
        p(0.1),
        p(-0.42),
        p(0.03),
        p(-0.1),
        p(0.12),
        p(0.3),
        p(0.1),
        p(0.55),
        p(0.02)
    );
    let fin = format!(
        "M{},{}Q{},{} {},{}Q{},{} {},{}Z",
        p(0.02),
        p(-0.13),
        p(-0.02),
        p(-0.3),
        p(-0.14),
        p(-0.27),
        p(-0.08),
        p(-0.18),
        p(-0.12),
        p(-0.12)
    );
    let flipper = format!(
        "M{},{}Q{},{} {},{}Q{},{} {},{}Z",
        p(0.15),
        p(0.06),
        p(0.08),
        p(0.2),
        p(-0.02),
        p(0.2),
        p(0.04),
        p(0.1),
        p(0.02),
        p(0.07)
    );
    let colors = if night {
        [0xff9f_b8e0, 0xff4a_6a9a, 0xff22_3a60]
    } else {
        [0xffe6_f2ff, 0xff8f_b4da, 0xff4f_78a8]
    }
    .map(argb);
    let paint = c.linear(
        (0.0, -l * 0.3),
        (0.0, l * 0.2),
        &colors,
        Some(&[0.0, 0.5, 1.0]),
    );
    let paint = format!(r#"fill="{paint}""#);
    path(c, &fin, &paint);
    path(c, &body, &paint);
    let attrs = fill(c, colors[2]);
    path(c, &flipper, &attrs);
    // The pale belly and the shine on the back.
    props::clip(c, &body);
    let attrs = fill(c, white(0.6));
    ellipse(c, (l * 0.075, l * 0.07), l * 0.425, l * 0.07, &attrs);
    let attrs = fill(c, white(0.65));
    ellipse(c, (l * 0.075, -l * 0.11), l * 0.275, l * 0.04, &attrs);
    c.body.push_str("</g>");
    c.circle((l * 0.36, -l * 0.04), l * 0.014, argb(0xff10_2030), "");
    c.body.push_str("</g>");
}

/// A see-through jellyfish with trailing ribbons.
fn jellyfish(c: &mut Canvas, top: Point, size: f64, night: bool) {
    let color = argb(if night { 0xff9f_8cff } else { 0xffb8_e8ff });
    let (cx, cy) = (top.0, top.1 + size * 0.25);
    let (rx, ry) = (size / 2.0, size * 0.3);
    let paint = c.radial(
        (cx, cy + ry * 0.6),
        ry * 2.0 * 0.8,
        &[with_alpha(color, 0.35), with_alpha(color, 0.7)],
        None,
    );
    let bell = format!(
        "M{},{}A{},{} 0 0 1 {},{}Z",
        r2(cx - rx),
        r2(cy),
        r2(rx),
        r2(ry),
        r2(cx + rx),
        r2(cy)
    );
    path(c, &bell, &format!(r#"fill="{paint}""#));
    let ribbon = stroke(c, with_alpha(color, 0.45), size * 0.03);
    for i in 0..5 {
        let i = f64::from(i);
        let x = cx - rx + size * (0.15 + i * 0.175);
        let mut line = vec![(x, cy)];
        line.extend((1..=6).map(|k| {
            let k = f64::from(k);
            (x + (k * 1.1 + i).sin() * size * 0.06, cy + k * size * 0.18)
        }));
        path(c, &polyline(&line), &ribbon);
    }
    let attrs = fill(c, white(0.55));
    ellipse(
        c,
        (cx - size * 0.15, cy - size * 0.15),
        size * 0.2,
        size * 0.07,
        &attrs,
    );
    if night {
        c.glow((cx, cy), size, with_alpha(color, 0.25));
    }
}

/// A tuft of soft coral: rounded branches with glossy tips.
fn coral(c: &mut Canvas, foot: Point, size: f64, color: Color, random: &mut DartRandom) {
    let angle = -PI / 2.0 + (random.double() - 0.5) * 0.4;
    branch(c, size, color, random, foot, angle, size * 0.32, 2);
}

#[allow(clippy::too_many_arguments)]
fn branch(
    c: &mut Canvas,
    size: f64,
    color: Color,
    random: &mut DartRandom,
    from: Point,
    angle: f64,
    length: f64,
    depth: u32,
) {
    let to = (from.0 + angle.cos() * length, from.1 + angle.sin() * length);
    let bend = (
        (angle + 0.5).cos() * length * 0.15,
        (angle + 0.5).sin() * length * 0.15,
    );
    let d = format!(
        "M{},{}Q{},{} {},{}",
        r2(from.0),
        r2(from.1),
        r2((from.0 + to.0) / 2.0 + bend.0),
        r2((from.1 + to.1) / 2.0 + bend.1),
        r2(to.0),
        r2(to.1)
    );
    let attrs = stroke(c, color, size * 0.11 * (1.0 + f64::from(depth) * 0.3));
    path(c, &d, &attrs);
    if depth == 0 {
        props::gel_orb(c, to, size * 0.075, color.lerp(white(1.0), 0.25));
        return;
    }
    for side in [-1.0, 1.0] {
        let turn = angle + side * (0.45 + random.double() * 0.35);
        branch(c, size, color, random, to, turn, length * 0.75, depth - 1);
    }
}

const AURORA_SKY: [u32; 4] = [0xff01_061a, 0xff04_1638, 0xff07_285a, 0xff0a_3a70];

/// Northern lights over icy mountains and a still lake.
pub(super) fn aurora(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom) {
    let green = argb(0xff3c_ffa0);
    let teal = argb(0xff22_d8ff);
    let violet = argb(0xff9a_6bff);
    props::sky(c, w, 0.0, h, &AURORA_SKY.map(argb), &[0.0, 0.4, 0.75, 1.0]);
    stars(c, w, h, random, 0.9, 200);
    // The veils, laid over the sky as light.
    c.body.push_str(r#"<g style="mix-blend-mode:screen">"#);
    for (color, thick, shift) in [(green, 0.16, 0.0), (teal, 0.11, 0.35), (violet, 0.07, 0.7)] {
        for k in 0..2 {
            let y0 = h * (0.2 + shift * 0.3 + f64::from(k) * 0.2 + random.double() * 0.08);
            let swing = h * (0.2 + random.double() * 0.25);
            let p0 = (
                -w * (0.1 + random.double() * 0.2),
                y0 + swing * (random.double() - 0.2),
            );
            let p1 = (w * (0.15 + random.double() * 0.3), y0 - swing);
            let p2 = (w * (0.5 + random.double() * 0.3), y0 + swing);
            let p3 = (
                w * (1.05 + random.double() * 0.2),
                y0 - swing * random.double(),
            );
            let thickness = h * thick * (0.7 + random.double() * 0.6);
            swoosh(c, [p0, p1, p2, p3], color, thickness, 0.45);
        }
    }
    // Fine rays rising from the brightest veil.
    let ray = props::shared(
        c,
        "ray",
        None,
        &[green, with_alpha(teal, 0.6), with_alpha(violet, 0.0)],
        &[0.0, 0.5, 1.0],
    );
    let blur = c.blur_within(2.0, (-10.0, h * 0.0, w + 20.0, h * 0.72));
    let _ = write!(c.body, r#"<g fill="{ray}"{blur}>"#);
    for i in 0..=160 {
        let t = f64::from(i) / 160.0;
        let y = h * (0.5 + 0.12 * (t * PI * 2.2 + 0.6).sin() + 0.04 * (t * PI * 7.0).sin());
        let height = h * (0.12 + random.double() * 0.22);
        let a = 0.06 + random.double() * 0.12;
        let attrs = format!(r#"fill-opacity="{}""#, r2(a));
        rect(c, w * t - 2.5, y - height, 5.0, height, &attrs);
    }
    c.body.push_str("</g></g>");
    bokeh(c, (0.0, 0.0, w, h), random, argb(0xff7f_ffd4), 22, 18.0);
    let peaks: Vec<Point> = (0..=120)
        .map(|i| {
            let t = f64::from(i) / 120.0;
            let saw = (1.0 - (t * PI * 4.0 + 0.4).sin().abs()).powf(1.6) * 0.75
                + (1.0 - (t * PI * 9.0 + 1.3).sin().abs()) * 0.25;
            (w * t, h * (0.78 - saw * 0.16))
        })
        .collect();
    props::glossy_hill(
        c,
        (w, h),
        &peaks,
        argb(0xff3a_6a8c),
        argb(0xff0e_2440),
        w * 0.5,
        0.5,
    );
    props::clip(c, &props::below(&peaks, h));
    let snow = argb(0x99e6_f6ff);
    let soft = props::shared(
        c,
        "snow",
        Some((0.5, 0.5)),
        &[snow, snow, with_alpha(snow, 0.0)],
        &[0.0, 0.3, 1.0],
    );
    for &(x, y) in &peaks {
        if y < h * 0.69 {
            ellipse(c, (x, y + 5.0), 12.0, 12.0, &format!(r#"fill="{soft}""#));
        }
    }
    c.body.push_str("</g>");
    let lake = h * 0.8;
    props::sky(
        c,
        w,
        lake,
        h,
        &[argb(0xff0a_3a5a), argb(0xff04_1a30)],
        &[0.0, 1.0],
    );
    c.body.push_str(r#"<g style="mix-blend-mode:screen">"#);
    for _ in 0..40 {
        let x = random.double() * w;
        let y = lake + random.double() * (h - lake);
        let width = 30.0 + random.double() * 120.0;
        let color = if random.boolean() { green } else { teal };
        let attrs = stroke(c, with_alpha(color, 0.12 + random.double() * 0.15), 2.0);
        path(c, &polyline(&[(x, y), (x + width, y)]), &attrs);
    }
    c.body.push_str("</g>");
    let attrs = stroke(c, argb(0x8040_ffb0), 1.5);
    path(c, &polyline(&[(0.0, lake), (w, lake)]), &attrs);
}

const DAY_SKY: [u32; 4] = [0xff0f_7fe0, 0xff3f_a9f5, 0xff8f_d3ff, 0xffdd_f4ff];
const NIGHT_SKY: [u32; 4] = [0xff04_0c2c, 0xff0b_2260, 0xff16_408c, 0xff2a_6cb0];

/// Glass towers on a strip of grass above clear water.
pub(super) fn city(c: &mut Canvas, w: f64, h: f64, random: &mut DartRandom, night: bool) {
    let m = w.min(h);
    let back = if night { NIGHT_SKY } else { DAY_SKY }.map(argb);
    props::sky(c, w, 0.0, h, &back, &[0.0, 0.25, 0.45, 0.6]);
    let light = (w * 0.12, h * 0.1);
    if night {
        stars(c, w, h, random, 0.5, 110);
        moon(c, light, m * 0.032);
    } else {
        props::flare(c, light, (w / 2.0, h / 2.0), m * 0.07, argb(0xffff_f6d8));
    }
    props::globe(c, (w * 0.9, h * 0.16), m * 0.3, night, false, -0.4);
    for _ in 0..3 {
        let width = w * (0.14 + random.double() * 0.1);
        let at = (
            w * (0.25 + random.double() * 0.45),
            h * (0.38 + random.double() * 0.12),
        );
        let (top, shade) = if night {
            (0xff5c_82c0, 0xff2e_4e8a)
        } else {
            (0xffff_ffff, 0xffd6_eeff)
        };
        let opacity = if night { 0.4 } else { 0.92 };
        props::cloud(c, at, width, random, argb(top), argb(shade), opacity);
    }
    swoosh(
        c,
        [
            (-w * 0.1, h * 0.3),
            (w * 0.3, h * 0.08),
            (w * 0.7, h * 0.4),
            (w * 1.1, h * 0.15),
        ],
        argb(if night { 0xff6f_e0ff } else { 0xffff_ffff }),
        h * 0.045,
        0.7,
    );
    let level = h * 0.6;
    let glass = if night {
        [0xff2b_5c8c, 0xff17_3a66, 0xff0c_2446]
    } else {
        [0xffdd_f6ff, 0xff63_b8e8, 0xff1f_6fb0]
    }
    .map(argb);
    let mut x = w * (0.02 + random.double() * 0.04);
    while x < w * 0.62 {
        let width = w * (0.035 + random.double() * 0.035);
        let height = h * (0.18 + random.double() * 0.28);
        let at = (x, level - h * 0.03 - height);
        tower(
            c,
            (at.0, at.1, width, height + h * 0.02),
            random,
            &glass,
            night,
            light,
        );
        x += width + w * (0.008 + random.double() * 0.02);
    }
    let grass = props::smooth_ridge(w, random, level - h * 0.035, h * 0.012);
    // The second hill's light over the third one's shade.
    let (top, foot) = if night {
        (0xff1a_5a4a, 0xff0a_3028)
    } else {
        (0xff8e_db45, 0xff2e_8e10)
    };
    props::glossy_hill(
        c,
        (w, h),
        &grass,
        argb(top),
        argb(foot),
        light.0,
        if night { 0.3 } else { 0.85 },
    );
    train(c, h, &grass, night);
    for i in 0..3 {
        let tx = w * (0.7 + f64::from(i) * 0.09);
        let at = (tx, props::ground(&grass, tx, w) + 2.0);
        props::turbine(c, at, h * 0.12, random.double() * PI, night);
    }
    let water = if night { SEA_NIGHT } else { SEA_DAY }.map(argb);
    props::waterline(c, (w, h), level, random, &water, night);
    const KINDS: [FishKind; 5] = [
        FishKind::Clown,
        FishKind::Tang,
        FishKind::Clown,
        FishKind::Angel,
        FishKind::Tang,
    ];
    for (i, kind) in KINDS.into_iter().enumerate() {
        let at = (
            w * (0.08 + i as f64 * 0.2 + random.double() * 0.06),
            h * (0.72 + random.double() * 0.2),
        );
        let length = m * (0.06 + random.double() * 0.04);
        props::tropical_fish(c, at, length, kind, i % 2 == 1, night);
    }
    for _ in 0..18 {
        let r = 4.0 + random.double().powi(2) * 36.0;
        let at = (w * random.double(), h * (0.05 + random.double() * 0.9));
        props::rainbow_bubble(c, at, r, if night { 0.55 } else { 1.0 });
    }
}

/// A rectangle with its two top corners rounded by [r].
fn round_top(left: f64, top: f64, right: f64, bottom: f64, r: f64) -> String {
    let r = r.min((right - left) / 2.0).min(bottom - top);
    format!(
        "M{},{}V{}A{rr},{rr} 0 0 1 {},{}H{}A{rr},{rr} 0 0 1 {},{}V{}Z",
        r2(left),
        r2(bottom),
        r2(top + r),
        r2(left + r),
        r2(top),
        r2(right - r),
        r2(right),
        r2(top + r),
        r2(bottom),
        rr = r2(r)
    )
}

fn tower(
    c: &mut Canvas,
    (left, top, w, h): (f64, f64, f64, f64),
    random: &mut DartRandom,
    glass: &[Color; 3],
    night: bool,
    light: Point,
) {
    let (right, bottom) = (left + w, top + h);
    let body = match random.int(3) {
        0 => round_top(left, top, right, bottom, w / 2.0),
        1 => {
            let rise = w * (0.6 + random.double() * 0.8);
            format!(
                "M{},{}Q{},{} {},{}V{}H{}Z",
                r2(left),
                r2(top + rise),
                r2(left + w * 0.2),
                r2(top),
                r2(right),
                r2(top),
                r2(bottom),
                r2(left)
            )
        }
        _ => {
            let step = h * 0.12;
            round_top(left, top + step, right, bottom, w * 0.2)
                + &round_top(
                    left + w * 0.22,
                    top,
                    right - w * 0.22,
                    top + step + 4.0,
                    w * 0.28,
                )
        }
    };
    let paint = c.linear((0.0, top), (0.0, bottom), glass, None);
    path(c, &body, &format!(r#"fill="{paint}""#));
    props::clip(c, &body);
    c.glow(
        (left + w * 0.3, top + h * 0.25),
        w * 0.9,
        white(if night { 0.06 } else { 0.35 }),
    );
    let sheen = left + w * if light.0 > left + w / 2.0 { 0.55 } else { 0.1 };
    let paint = c.linear(
        (sheen, 0.0),
        (sheen + w * 0.25, 0.0),
        &[
            white(0.0),
            white(if night { 0.12 } else { 0.5 }),
            white(0.0),
        ],
        None,
    );
    rect(c, sheen, top, w * 0.25, h, &format!(r#"fill="{paint}""#));
    // Floors, and at night lit windows: one path for each colour.
    let floor = 7.0 + random.double() * 3.0;
    let mut floors = String::new();
    let mut lit = [String::new(), String::new()];
    let mut pen = [(0.0, 0.0); 2];
    let mut y = top + floor * 2.0;
    while y < bottom {
        let _ = write!(floors, "M{},{}h{}", r2(left), r2(y), r2(w));
        if night {
            let mut wx = left + 3.0;
            while wx < right - 4.0 {
                if random.double() < 0.45 {
                    let kind = usize::from(random.double() >= 0.7);
                    let at: (f64, f64) = (wx.round(), (y + floor / 2.0).round());
                    let (dx, dy) = (at.0 - pen[kind].0, at.1 - pen[kind].1);
                    let _ = write!(lit[kind], "m{dx} {dy}h3");
                    pen[kind] = (at.0 + 3.0, at.1);
                }
                wx += 6.0;
            }
        }
        y += floor;
    }
    let line = if night {
        with_alpha(argb(0xff00_0000), 0.25)
    } else {
        white(0.22)
    };
    let attrs = format!(r#"stroke-width="1" {}"#, c.paint("stroke", line));
    path(c, &floors, &attrs);
    for (d, color) in lit.iter().zip([0xffff_e6a8, 0xff9f_f0ff]) {
        if !d.is_empty() {
            let attrs = format!(
                r#"stroke-width="{}" {}"#,
                r2(floor - 4.0),
                c.paint("stroke", with_alpha(argb(color), 0.75))
            );
            path(c, d, &attrs);
        }
    }
    c.body.push_str("</g>");
    // Gardens on the terraces.
    let crown = if night {
        [0xff2f_6a50, 0xff12_3628]
    } else {
        [0xffc8_f58a, 0xff3e_9e22]
    };
    let crown = props::shared(
        c,
        if night { "shrub1" } else { "shrub0" },
        Some((0.35, 0.25)),
        &crown.map(argb),
        &[0.0, 1.0],
    );
    let terraces = 2 + random.int(2);
    for i in 0..terraces {
        let y = top + h * (0.18 + i as f64 * 0.22 + random.double() * 0.05);
        let attrs = fill(c, argb(if night { 0xff1e_3a50 } else { 0xffff_ffff }));
        rect(c, left - 3.0, y, w + 6.0, 3.0, &attrs);
        let vine = stroke(c, argb(if night { 0xff1e_4a38 } else { 0xff4f_ae2a }), 1.6);
        let mut vines = String::new();
        for _ in 0..3 {
            let vx = left + random.double() * w;
            let end = (
                vx + (random.double() - 0.5) * 3.0,
                y + 6.0 + random.double() * 14.0,
            );
            vines.push_str(&polyline(&[(vx, y + 3.0), end]));
        }
        path(c, &vines, &vine);
        let _ = write!(c.body, r#"<g fill="{crown}">"#);
        for _ in 0..6 {
            let x = left - 2.0 + random.double() * (w + 4.0);
            let at = (x, y - 1.0 - random.double() * 4.0);
            let rx = w * (0.09 + random.double() * 0.12);
            ellipse(c, at, rx, rx * 0.75, "");
        }
        c.body.push_str("</g>");
    }
    // A glint at the very top.
    let color = argb(if night { 0xffff_4d6a } else { 0xffff_ffff });
    let paint = props::shared(
        c,
        "glint",
        Some((0.5, 0.5)),
        &[color, with_alpha(color, 0.0)],
        &[0.0, 1.0],
    );
    let strength = if night { 0.6 } else { 0.5 };
    let attrs = format!(r#"fill="{paint}" fill-opacity="{strength}""#);
    ellipse(c, (left + w / 2.0, top + 6.0), w * 0.5, w * 0.5, &attrs);
}

/// A rounded white train on a slender track that follows the hill.
fn train(c: &mut Canvas, h: f64, ridge: &[Point], night: bool) {
    let track: Vec<Point> = ridge.iter().map(|&(x, y)| (x, y - h * 0.035)).collect();
    let metal = argb(if night { 0xff7f_a0c0 } else { 0xffff_ffff });
    let attrs = stroke(c, metal, 3.0);
    let _ = write!(c.body, r#"<polyline points="{}" {attrs}/>"#, points(&track));
    let pillars: String = (0..track.len())
        .step_by(8)
        .map(|i| polyline(&[track[i], (ridge[i].0, ridge[i].1 + 6.0)]))
        .collect();
    let attrs = stroke(c, with_alpha(metal, 0.8), 2.0);
    path(c, &pillars, &attrs);
    let start = (track.len() as f64 * 0.18).round() as usize;
    for car in 0..3 {
        let i = start + car * 7;
        let (a, b) = (track[i], track[i + 7]);
        let angle = (b.1 - a.1).atan2(b.0 - a.0);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let _ = write!(
            c.body,
            r#"<g transform="translate({} {}) rotate({})">"#,
            r2(a.0),
            r2(a.1),
            r2(angle.to_degrees())
        );
        let (tl, tr) = (
            if car == 0 { 3.0 } else { 9.0 },
            if car == 2 { 3.0 } else { 14.0 },
        );
        let right = len - 3.0;
        let body = format!(
            "M0,{}Q0,-19 {tl},-19H{}Q{right},-19 {right},{}V-6Q{right},-2 {},-2H4Q0,-2 0,-6Z",
            r2(-19.0 + tl),
            r2(right - tr),
            r2((-19.0_f64 + tr).min(-6.0)),
            r2(right - 4.0),
            right = r2(right),
        );
        let colors = if night {
            [0xffb8_c8dc, 0xff5f_7590]
        } else {
            [0xffff_ffff, 0xffc8_d8e8]
        };
        let paint = c.linear((0.0, -19.0), (0.0, -2.0), &colors.map(argb), None);
        path(c, &body, &format!(r#"fill="{paint}""#));
        let windows = fill(c, argb(if night { 0xffff_e6a8 } else { 0xff1f_5fa8 }));
        rect(
            c,
            4.0,
            -15.0,
            len - 12.0,
            6.0,
            &format!(r#"rx="3" {windows}"#),
        );
        let stripe = fill(c, argb(0xff34_c3ff));
        rect(c, 2.0, -5.0, len - 7.0, 1.5, &stripe);
        c.body.push_str("</g>");
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_sea_the_lights_and_the_city_draw() {
        for scene in ["underwater", "aurora", "city"] {
            for night in [false, true] {
                let side = json!({"window": {"decorations": [
                    {"type": "scene", "scene": scene, "night": night}
                ]}});
                // A phone's window and a desktop's. Drawn small: a test
                // build takes seconds for a whole window's pixels.
                for (w, h, scale) in [(430.0, 932.0, 0.5), (2194.0, 1234.0, 0.25)] {
                    let svg = super::super::decorations(&side, w, h, false, 0.0).expect(scene);
                    assert!(svg.len() < 192 * 1024, "{scene}: {} bytes", svg.len());
                    let drawn = nsh_core::svg::rasterize_scaled(svg.as_bytes(), scale);
                    assert!(drawn.is_ok(), "{scene} {w}: {:?}", drawn.err());
                }
            }
        }
    }
}
