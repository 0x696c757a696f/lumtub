//! The accent colour of Settings › Skins › Custom color
//! (lib/appearance_settings.dart, lib/ui/palettes.dart): a seed colour and
//! a palette style (Material's dynamic scheme variants) give the accent of
//! the light and dark appearance, which replaces the skin's own accent, so
//! everything drawn in it (buttons, chosen items, focus rings) follows.
//! The colour is worked out in HCT as `ColorScheme.fromSeed` does: the
//! seed's hue and chroma, the variant's palette, tone 40 on light and 80
//! on dark.

use std::f64::consts::PI;
use std::sync::{PoisonError, RwLock};

use nsh_core::prelude::*;
use serde_json::{Value, json};

/// Material's palette styles, as Flutter's `DynamicSchemeVariant` names them.
const VARIANTS: [&str; 9] = [
    "tonalSpot",
    "fidelity",
    "content",
    "vibrant",
    "expressive",
    "neutral",
    "monochrome",
    "rainbow",
    "fruitSalad",
];

/// The colour chosen: its seed (0xRRGGBB) and palette style.
static CHOSEN: RwLock<Option<(u32, String)>> = RwLock::new(None);

/// CAM16 in the standard viewing conditions: white point D65, adapting
/// luminance 11.7255 cd/m², background L* 50, average surround.
struct Viewing {
    n: f64,
    aw: f64,
    nbb: f64,
    ncb: f64,
    c: f64,
    nc: f64,
    fl: f64,
    z: f64,
    rgb_d: [f64; 3],
}

fn y_from_lstar(lstar: f64) -> f64 {
    let fy = (lstar + 16.0) / 116.0;
    let cube = fy * fy * fy;
    let y = if cube > 216.0 / 24389.0 {
        cube
    } else {
        (116.0 * fy - 16.0) / (24389.0 / 27.0)
    };
    y * 100.0
}

impl Viewing {
    fn standard() -> Viewing {
        let white = [95.047, 100.0, 108.883];
        let adapting = (200.0 / PI) * y_from_lstar(50.0) / 100.0;
        let to_cone = |x: [f64; 3]| {
            [
                0.401_288 * x[0] + 0.650_173 * x[1] - 0.051_461 * x[2],
                -0.250_268 * x[0] + 1.204_414 * x[1] + 0.045_854 * x[2],
                -0.002_079 * x[0] + 0.048_952 * x[1] + 0.953_127 * x[2],
            ]
        };
        let rgb_w = to_cone(white);
        let f = 1.0;
        let c = 0.69;
        let d = (f * (1.0 - (1.0 / 3.6) * ((-adapting - 42.0) / 92.0).exp())).clamp(0.0, 1.0);
        let rgb_d = rgb_w.map(|w| d * (100.0 / w) + 1.0 - d);
        let k = 1.0 / (5.0 * adapting + 1.0);
        let k4 = k.powi(4);
        let k4f = 1.0 - k4;
        let fl = k4 * adapting + 0.1 * k4f * k4f * (5.0 * adapting).cbrt();
        let n = y_from_lstar(50.0) / white[1];
        let z = 1.48 + n.sqrt();
        let nbb = 0.725 / n.powf(0.2);
        let adapted: Vec<f64> = (0..3)
            .map(|i| {
                let factor = (fl * rgb_d[i] * rgb_w[i] / 100.0).powf(0.42);
                400.0 * factor / (factor + 27.13)
            })
            .collect();
        Viewing {
            n,
            aw: (40.0 * adapted[0] + 20.0 * adapted[1] + adapted[2]) / 20.0 * nbb,
            nbb,
            ncb: nbb,
            c,
            nc: f,
            fl,
            z,
            rgb_d,
        }
    }

    /// Hue and chroma of the colour with XYZ [xyz] (Y of 100 for white).
    fn hue_chroma(&self, xyz: [f64; 3]) -> (f64, f64) {
        let cone = [
            0.401_288 * xyz[0] + 0.650_173 * xyz[1] - 0.051_461 * xyz[2],
            -0.250_268 * xyz[0] + 1.204_414 * xyz[1] + 0.045_854 * xyz[2],
            -0.002_079 * xyz[0] + 0.048_952 * xyz[1] + 0.953_127 * xyz[2],
        ];
        let adapted: Vec<f64> = (0..3)
            .map(|i| {
                let d = self.rgb_d[i] * cone[i];
                let factor = (self.fl * d.abs() / 100.0).powf(0.42);
                d.signum() * 400.0 * factor / (factor + 27.13)
            })
            .collect();
        let a = (11.0 * adapted[0] - 12.0 * adapted[1] + adapted[2]) / 11.0;
        let b = (adapted[0] + adapted[1] - 2.0 * adapted[2]) / 9.0;
        let u = (20.0 * adapted[0] + 20.0 * adapted[1] + 21.0 * adapted[2]) / 20.0;
        let p2 = (40.0 * adapted[0] + 20.0 * adapted[1] + adapted[2]) / 20.0;
        let hue = b.atan2(a).to_degrees().rem_euclid(360.0);
        let j = 100.0 * (p2 * self.nbb / self.aw).powf(self.c * self.z);
        let hue_prime = if hue < 20.14 { hue + 360.0 } else { hue };
        let e_hue = 0.25 * ((hue_prime.to_radians() + 2.0).cos() + 3.8);
        let p1 = 50000.0 / 13.0 * e_hue * self.nc * self.ncb;
        let t = p1 * a.hypot(b) / (u + 0.305);
        let alpha = t.powf(0.9) * (1.64 - 0.29_f64.powf(self.n)).powf(0.73);
        (hue, alpha * (j / 100.0).sqrt())
    }

    /// The XYZ of the colour of lightness [j], chroma [chroma] and hue [hue].
    fn xyz(&self, j: f64, chroma: f64, hue: f64) -> [f64; 3] {
        let alpha = if chroma == 0.0 || j == 0.0 {
            0.0
        } else {
            chroma / (j / 100.0).sqrt()
        };
        let t = (alpha / (1.64 - 0.29_f64.powf(self.n)).powf(0.73)).powf(1.0 / 0.9);
        let h = hue.to_radians();
        let e_hue = 0.25 * ((h + 2.0).cos() + 3.8);
        let ac = self.aw * (j / 100.0).powf(1.0 / self.c / self.z);
        let p1 = e_hue * (50000.0 / 13.0) * self.nc * self.ncb;
        let p2 = ac / self.nbb;
        let (sin, cos) = h.sin_cos();
        let gamma = 23.0 * (p2 + 0.305) * t / (23.0 * p1 + 11.0 * t * cos + 108.0 * t * sin);
        let (a, b) = (gamma * cos, gamma * sin);
        let adapted = [
            (460.0 * p2 + 451.0 * a + 288.0 * b) / 1403.0,
            (460.0 * p2 - 891.0 * a - 261.0 * b) / 1403.0,
            (460.0 * p2 - 220.0 * a - 6300.0 * b) / 1403.0,
        ];
        let cone: Vec<f64> = (0..3)
            .map(|i| {
                let base = (27.13 * adapted[i].abs() / (400.0 - adapted[i].abs())).max(0.0);
                adapted[i].signum() * (100.0 / self.fl) * base.powf(1.0 / 0.42) / self.rgb_d[i]
            })
            .collect();
        [
            1.862_067_86 * cone[0] - 1.011_254_63 * cone[1] + 0.149_186_77 * cone[2],
            0.387_526_54 * cone[0] + 0.621_447_44 * cone[1] - 0.008_973_98 * cone[2],
            -0.015_841_50 * cone[0] - 0.034_122_94 * cone[1] + 1.049_964_44 * cone[2],
        ]
    }
}

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.040_45 {
        c / 12.92 * 100.0
    } else {
        ((c + 0.055) / 1.055).powf(2.4) * 100.0
    }
}

fn delinear(value: f64) -> f64 {
    let c = value / 100.0;
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).clamp(0.0, 255.0)
}

fn xyz_of(rgb: u32) -> [f64; 3] {
    let [r, g, b] = [16, 8, 0].map(|shift| linear((rgb >> shift) as u8));
    [
        0.412_338_95 * r + 0.357_620_64 * g + 0.180_510_42 * b,
        0.2126 * r + 0.7152 * g + 0.0722 * b,
        0.019_321_41 * r + 0.119_163_82 * g + 0.950_344_78 * b,
    ]
}

/// The linear sRGB (0 to 100 a channel) of [xyz].
fn linear_of(xyz: [f64; 3]) -> [f64; 3] {
    [
        3.240_634_9 * xyz[0] - 1.537_683_2 * xyz[1] - 0.498_608_6 * xyz[2],
        -0.968_930_8 * xyz[0] + 1.875_755_2 * xyz[1] + 0.041_517_7 * xyz[2],
        0.055_710_1 * xyz[0] - 0.204_021_1 * xyz[1] + 1.056_995_9 * xyz[2],
    ]
}

/// The colour of hue [hue], chroma [chroma] and tone [tone] (L*), the
/// chroma lowered until the colour is one a screen shows (`Hct.from`).
fn hct(viewing: &Viewing, hue: f64, chroma: f64, tone: f64) -> u32 {
    let gray = |tone: f64| {
        let v = delinear(y_from_lstar(tone)).round() as u32;
        (v << 16) | (v << 8) | v
    };
    if chroma < 0.0001 || tone < 0.0001 || tone > 99.9999 {
        return gray(tone.clamp(0.0, 100.0));
    }
    let target = y_from_lstar(tone);
    // The colour of [chroma] at the tone, or none when no lightness gives
    // that tone (or it lies outside the screen's colours).
    let at = |chroma: f64| -> Option<[f64; 3]> {
        let (mut low, mut high) = (0.0, 100.0);
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            if viewing.xyz(mid, chroma, hue)[1] < target {
                low = mid;
            } else {
                high = mid;
            }
        }
        let xyz = viewing.xyz((low + high) / 2.0, chroma, hue);
        let rgb = linear_of(xyz);
        let inside = rgb.iter().all(|c| (-0.5..=100.5).contains(c));
        (inside && (xyz[1] - target).abs() < 0.01).then_some(rgb)
    };
    let (mut low, mut high) = (0.0, chroma);
    let mut best = at(0.0).unwrap_or_else(|| linear_of(xyz_of(gray(tone))));
    if let Some(rgb) = at(chroma) {
        best = rgb;
    } else {
        for _ in 0..30 {
            let mid = (low + high) / 2.0;
            match at(mid) {
                Some(rgb) => {
                    best = rgb;
                    low = mid;
                }
                None => high = mid,
            }
        }
    }
    let [r, g, b] = best.map(|c| delinear(c).round() as u32);
    (r << 16) | (g << 8) | b
}

/// The accent of the palette style [variant] for [seed] (0xRRGGBB), on a
/// light or [dark] page; none for a style that is not one.
pub(crate) fn primary(seed: u32, variant: &str, dark: bool) -> Option<u32> {
    if !VARIANTS.contains(&variant) {
        return None;
    }
    let viewing = Viewing::standard();
    let (hue, chroma) = viewing.hue_chroma(xyz_of(seed));
    let (hue, chroma) = match variant {
        "tonalSpot" => (hue, 36.0),
        "fidelity" | "content" => (hue, chroma),
        "vibrant" => (hue, 200.0),
        "expressive" => ((hue + 240.0).rem_euclid(360.0), 40.0),
        "neutral" => (hue, 12.0),
        "monochrome" => (hue, 0.0),
        "rainbow" => (hue, 48.0),
        _ => ((hue - 50.0).rem_euclid(360.0), 48.0),
    };
    let tone = match (variant == "monochrome", dark) {
        (true, true) => 100.0,
        (true, false) => 0.0,
        (false, true) => 80.0,
        (false, false) => 40.0,
    };
    Some(hct(&viewing, hue, chroma, tone))
}

/// [side] (a skin's light or dark side) with the accent chosen, if one is.
pub(crate) fn apply(side: &mut Value, dark: bool) {
    let chosen = CHOSEN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some((seed, variant)) = chosen {
        accented(side, seed, &variant, dark);
    }
}

/// [side] with the accent of [seed] in palette style [variant].
fn accented(side: &mut Value, seed: u32, variant: &str, dark: bool) {
    let Some(accent) = primary(seed, variant, dark) else {
        return;
    };
    if let Some(colors) = side.get_mut("colors").and_then(Value::as_object_mut) {
        colors.insert("accent".into(), json!(format!("#{accent:06x}")));
        colors.remove("onAccent");
    }
}

/// The accent the Windows settings choose (`readWindowsAccent`), 0xRRGGBB.
#[cfg(windows)]
fn windows_accent() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let key: Vec<u16> = "Software\\Microsoft\\Windows\\DWM\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "AccentColor\0".encode_utf16().collect();
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: NUL-terminated names, and a 4-byte buffer of the size given,
    // for a DWORD value.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    // Stored as 0xAABBGGRR.
    (status == 0).then_some(((value & 0xff) << 16) | (value & 0xff00) | ((value >> 16) & 0xff))
}

#[cfg(not(windows))]
fn windows_accent() -> Option<u32> {
    None
}

/// The colour of the accent.
#[module]
pub struct Accent;

#[module]
impl Accent {
    /// Uses the accent of [seed] (0xRRGGBB) in palette style [variant]
    /// instead of the skin's own, from the next theme on; a negative [seed]
    /// goes back to the skin's. False when the style is not one.
    pub fn choose(seed: f64, variant: String) -> bool {
        let chosen = if seed < 0.0 {
            None
        } else if VARIANTS.contains(&variant.as_str()) {
            Some(((seed as u32) & 0xff_ffff, variant))
        } else {
            return false;
        };
        *CHOSEN.write().unwrap_or_else(PoisonError::into_inner) = chosen;
        crate::skins::forget_side();
        true
    }

    /// The accent [variant] makes of [seed] (0xRRGGBB) on a light or
    /// [dark] page, as 0xRRGGBB; -1 for a style that is not one.
    pub fn primary(seed: f64, variant: String, dark: bool) -> f64 {
        primary((seed as u32) & 0xff_ffff, &variant, dark).map_or(-1.0, f64::from)
    }

    /// The accent colour Windows is set to (0xRRGGBB); -1 where it cannot
    /// be read.
    pub fn system() -> f64 {
        windows_accent().map_or(-1.0, f64::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: u32, wanted: u32) {
        for shift in [16, 8, 0] {
            let (a, b) = ((found >> shift) & 0xff, (wanted >> shift) & 0xff);
            assert!(a.abs_diff(b) <= 2, "{found:06x} is not near {wanted:06x}");
        }
    }

    #[test]
    fn the_baseline_seed_gives_flutters_purple() {
        close(primary(0x6750a4, "tonalSpot", false).unwrap(), 0x65558f);
        close(primary(0x6750a4, "tonalSpot", true).unwrap(), 0xcfbcff);
    }

    #[test]
    fn a_style_makes_its_own_colour() {
        let tonal = primary(0xe53935, "tonalSpot", false).unwrap();
        let vibrant = primary(0xe53935, "vibrant", false).unwrap();
        assert_ne!(tonal, vibrant);
        assert_eq!(primary(0xe53935, "monochrome", false), Some(0));
        assert_eq!(primary(0xe53935, "monochrome", true), Some(0xffffff));
        assert_eq!(primary(0xe53935, "nonsense", false), None);
    }

    #[test]
    fn the_accent_replaces_the_skins_on_both_sides() {
        let mut side = json!({"colors": {"page": "#fff", "accent": "#123456", "onAccent": "#000"}});
        accented(&mut side, 0x6750a4, "tonalSpot", false);
        assert_eq!(side["colors"]["accent"].as_str().map(str::len), Some(7));
        assert_ne!(side["colors"]["accent"], "#123456");
        assert!(side["colors"].get("onAccent").is_none());
    }
}
