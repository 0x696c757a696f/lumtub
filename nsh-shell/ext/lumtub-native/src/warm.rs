//! 护眼暖色, the warm light (lib/ui/warm_layer.dart, the Flutter app's
//! `AppearanceSettings.warmthAt`): white turns the colour of paper under a
//! lamp of a lower colour temperature and black stays black. The video is
//! multiplied by the lamp's colour in libmpv (a one-line shader after
//! everything else, next to nothing on the GPU); the window's own colours
//! move toward a grey as bright as each, lit by the same lamp, so a skin
//! keeps its contrast ([warm_color]).

use nsh_core::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::skin_theme::Color;

/// How warm the light is now, 0 (off) to 1, as f64 bits.
static WARMTH: AtomicU64 = AtomicU64::new(0);

/// How warm the light is now, 0 (off) to 1.
pub(crate) fn warmth() -> f64 {
    f64::from_bits(WARMTH.load(Ordering::Relaxed))
}

/// The colour temperature [warmth] stands for (`kelvinOf`).
fn kelvin_of(warmth: f64) -> f64 {
    (6500.0 - warmth * 4600.0).round()
}

/// A black body's colour at [kelvin], by Tanner Helland's fit of the CIE
/// 1964 colour matching data, on a scale of 255.
fn black_body(kelvin: f64) -> (f64, f64, f64) {
    let t = kelvin / 100.0;
    let red = if t <= 66.0 {
        255.0
    } else {
        329.698727446 * (t - 60.0).powf(-0.1332047592)
    };
    let green = if t <= 66.0 {
        99.4708025861 * t.ln() - 161.1195681661
    } else {
        288.1221695283 * (t - 60.0).powf(-0.0755148492)
    };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5177312231 * (t - 10.0).ln() - 305.0447927307
    };
    (
        red.clamp(0.0, 255.0),
        green.clamp(0.0, 255.0),
        blue.clamp(0.0, 255.0),
    )
}

/// What white becomes at [warmth]: a black body at its temperature against
/// one at 6500 K, the white of a screen (`WarmLayer.tint`).
pub(crate) fn tint(warmth: f64) -> Color {
    let w = warmth.clamp(0.0, 1.0);
    if w == 0.0 {
        return Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
    }
    let light = black_body(kelvin_of(w));
    let white = black_body(6500.0);
    Color {
        r: (light.0 / white.0).clamp(0.0, 1.0),
        g: (light.1 / white.1).clamp(0.0, 1.0),
        b: (light.2 / white.2).clamp(0.0, 1.0),
        a: 1.0,
    }
}

/// [color] under the warm light of [warmth] (`warmColor`): moved toward a
/// grey as bright as it, lit by the lamp, so text keeps its contrast.
pub(crate) fn warm_color(color: Color, warmth: f64) -> Color {
    let w = warmth.clamp(0.0, 1.0);
    if w == 0.0 {
        return color;
    }
    let brightness = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let lamp = tint(w);
    let lift = brightness(color) / brightness(lamp);
    let lit = |channel: f64| (channel * lift).clamp(0.0, 1.0);
    let paper = Color {
        r: lit(lamp.r),
        g: lit(lamp.g),
        b: lit(lamp.b),
        a: color.a,
    };
    color.lerp(paper, 0.7 * w)
}

/// The libmpv user shader that multiplies the picture by the lamp's
/// colour at [warmth]; none when the light is off.
pub(crate) fn shader(warmth: f64) -> Option<String> {
    if warmth <= 0.001 {
        return None;
    }
    let lamp = tint(warmth);
    Some(format!(
        "//!HOOK OUTPUT\n//!BIND HOOKED\n//!DESC lumtub warm light\n\
         vec4 hook() {{\n    vec4 color = HOOKED_texOff(0);\n    \
         color.rgb *= vec3({:.4}, {:.4}, {:.4});\n    return color;\n}}\n",
        lamp.r, lamp.g, lamp.b
    ))
}

/// The shader file for [warmth], written once in the system's temporary
/// folder under a name of its own; none when the light is off or the
/// file cannot be written.
pub(crate) fn shader_file(warmth: f64) -> Option<String> {
    let text = shader(warmth)?;
    // Twelve steps are all a schedule uses; a name per step.
    let step = (warmth.clamp(0.0, 1.0) * 100.0).round() as u32;
    let path = std::env::temp_dir().join(format!("lumtub-warm-{step}.glsl"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&path, text).ok()?;
    }
    path.to_str().map(str::to_owned)
}

/// Whether [hour] is from [start] until [end], over midnight when [end]
/// comes first (`inHours`).
pub(crate) fn in_hours(hour: f64, start: f64, end: f64) -> bool {
    if start == end {
        true
    } else if start < end {
        (start..end).contains(&hour)
    } else {
        hour >= start || hour < end
    }
}

/// How warm the window is at [hour] (0 to 24, with minutes as a
/// fraction): [warmth] while on; on the hours set it comes and goes over
/// the half hour either side, in twelve steps (`warmthAt`).
fn warmth_at(mode: &str, warmth: f64, start: f64, end: f64, hour: f64) -> f64 {
    let warmth = warmth.clamp(0.1, 1.0);
    match mode {
        "always" => warmth,
        "sun" => warmth * (crate::sun::nightness_now() * 12.0).round() / 12.0,
        "hours" => {
            let step = 5.0 / 60.0;
            let base = (hour / step).floor() * step;
            let on = (-6..6)
                .filter(|i| {
                    let at = (base + step * f64::from(*i) + step / 2.0).rem_euclid(24.0);
                    in_hours(at, start, end)
                })
                .count();
            warmth * on as f64 / 12.0
        }
        _ => 0.0,
    }
}

/// The warm light, handed over from the settings page.
#[module]
pub struct WarmLight;

#[module]
impl WarmLight {
    /// How warm the window is with 护眼暖色 [mode] (`off`, `always`,
    /// `sun`, `hours`) at [warmth] (0.1 to 1), on from hour [start] until [end],
    /// at local [hour] (minutes as a fraction); it is also what the video
    /// and the next theme use from now on.
    pub fn apply(mode: String, warmth: f64, start: f64, end: f64, hour: f64) -> f64 {
        let now = if [warmth, start, end, hour].iter().all(|n| n.is_finite()) {
            warmth_at(&mode, warmth, start, end, hour)
        } else {
            0.0
        };
        WARMTH.store(now.to_bits(), Ordering::Relaxed);
        now
    }

    /// The colour temperature [warmth] stands for, in kelvin.
    pub fn kelvin(warmth: f64) -> f64 {
        kelvin_of(warmth.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_takes_blue_first_and_black_stays_black() {
        let lamp = tint(1.0);
        assert!(lamp.r > lamp.g && lamp.g > lamp.b);
        assert_eq!(tint(0.0).b, 1.0);
        let black = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        assert_eq!(warm_color(black, 1.0).hex(), "#000000");
        let white = warm_color(
            Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            0.6,
        );
        assert!(white.r > white.b);
    }

    #[test]
    fn hours_come_and_go_over_the_half_hour() {
        assert_eq!(warmth_at("off", 0.5, 20.0, 7.0, 22.0), 0.0);
        assert_eq!(warmth_at("always", 0.5, 20.0, 7.0, 12.0), 0.5);
        assert_eq!(warmth_at("hours", 0.6, 20.0, 7.0, 23.0), 0.6);
        assert_eq!(warmth_at("hours", 0.6, 20.0, 7.0, 12.0), 0.0);
        let dusk = warmth_at("hours", 0.6, 20.0, 7.0, 20.0);
        assert!(dusk > 0.0 && dusk < 0.6);
    }

    #[test]
    fn the_shader_multiplies_by_the_lamp() {
        assert!(shader(0.0).is_none());
        let text = shader(0.5).expect("on");
        assert!(text.starts_with("//!HOOK OUTPUT"));
        assert!(text.contains("color.rgb *= vec3(1.0000"));
    }
}
