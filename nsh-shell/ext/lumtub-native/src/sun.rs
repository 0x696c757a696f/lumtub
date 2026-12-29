//! Sunrise and sunset where the computer's time zone puts it
//! (lib/sun_times.dart `SunTimes`): the zone's main city, found offline
//! from the zone's name. Nothing is looked up on the network and no
//! location is read. For 日落到日出: the dark theme and the warm light.

use nsh_core::prelude::*;

use std::f64::consts::PI;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::sun_zones::ZONES;
#[cfg(any(windows, test))]
use crate::sun_zones::WINDOWS_ZONES;

const RAD: f64 = PI / 180.0;
const DAY_MS: f64 = 86_400_000.0;

/// The local offset from UTC in minutes, as the app last said it: the
/// place when the zone's name is unknown.
static OFFSET: AtomicI64 = AtomicI64::new(0);

/// A place on the earth, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    latitude: f64,
    longitude: f64,
}

/// The IANA name of the computer's time zone, when it can be told.
fn zone_name() -> Option<String> {
    let known = |name: &str| ZONES.iter().any(|(z, _, _)| *z == name);
    if let Ok(tz) = std::env::var("TZ")
        && known(&tz)
    {
        return Some(tz);
    }
    #[cfg(windows)]
    {
        windows_zone().filter(|z| known(z))
    }
    #[cfg(not(windows))]
    {
        if let Ok(name) = std::fs::read_to_string("/etc/timezone")
            && known(name.trim())
        {
            return Some(name.trim().to_owned());
        }
        let target = std::fs::read_link("/etc/localtime").ok()?;
        let target = target.to_string_lossy();
        let (_, name) = target.split_once("zoneinfo/")?;
        known(name).then(|| name.to_owned())
    }
}

/// The zone Windows names (`TimeZoneKeyName`), as the IANA zone it stands for.
#[cfg(windows)]
fn windows_zone() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let output =
        std::process::Command::new(std::path::Path::new(&system).join("System32\\reg.exe"))
            .args([
                "query",
                "HKLM\\SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation",
                "/v",
                "TimeZoneKeyName",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let name = text
        .split_once("REG_SZ")?
        .1
        .lines()
        .next()?
        .trim()
        .to_owned();
    WINDOWS_ZONES
        .iter()
        .find(|(windows, _)| *windows == name)
        .map(|(_, iana)| (*iana).to_owned())
}

/// The place for this computer's time zone, read once; with only the
/// offset known, the zone's middle meridian at a latitude most people
/// live near.
fn here() -> Place {
    static ZONE: OnceLock<Option<Place>> = OnceLock::new();
    let zone = ZONE.get_or_init(|| {
        let name = zone_name()?;
        ZONES
            .iter()
            .find(|(z, _, _)| *z == name)
            .map(|&(_, latitude, longitude)| Place {
                latitude,
                longitude,
            })
    });
    zone.unwrap_or_else(|| Place {
        latitude: 35.0,
        longitude: OFFSET.load(Ordering::Relaxed) as f64 / 60.0 * 15.0,
    })
}

impl Place {
    /// Sunrise and sunset, as milliseconds since 1970, of the day whose
    /// UTC noon is [noon_ms]; none when the sun stays up or down all day.
    fn on(self, noon_ms: f64) -> Option<(f64, f64)> {
        let julian = noon_ms / DAY_MS + 2_440_587.5;
        let n = (julian - 2_451_545.0 + 0.0008).round();
        let mean_noon = n - self.longitude / 360.0;
        let anomaly = (357.5291 + 0.985_600_28 * mean_noon).rem_euclid(360.0);
        let centre = 1.9148 * (anomaly * RAD).sin()
            + 0.02 * (2.0 * anomaly * RAD).sin()
            + 0.0003 * (3.0 * anomaly * RAD).sin();
        let ecliptic = (anomaly + centre + 180.0 + 102.9372).rem_euclid(360.0);
        let transit = 2_451_545.0 + mean_noon + 0.0053 * (anomaly * RAD).sin()
            - 0.0069 * (2.0 * ecliptic * RAD).sin();
        let declination = ((ecliptic * RAD).sin() * (23.4397 * RAD).sin()).asin();
        let cos_hour = ((-0.833 * RAD).sin() - (self.latitude * RAD).sin() * declination.sin())
            / ((self.latitude * RAD).cos() * declination.cos());
        if cos_hour.abs() > 1.0 {
            return None;
        }
        let hour = cos_hour.acos() / RAD / 360.0;
        let ms = |j: f64| ((j - 2_440_587.5) * DAY_MS).round();
        Some((ms(transit - hour), ms(transit + hour)))
    }

    /// How high the sun stands at [now_ms], in degrees above the horizon.
    fn elevation(self, now_ms: f64) -> f64 {
        let d = now_ms / DAY_MS + 2_440_587.5 - 2_451_545.0;
        let anomaly = (357.529 + 0.985_600_28 * d) * RAD;
        let mean = 280.459 + 0.985_647_36 * d;
        let sun = (mean + 1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin()) * RAD;
        let tilt = (23.439 - 0.000_000_36 * d) * RAD;
        let ascension = (tilt.cos() * sun.sin()).atan2(sun.cos());
        let declination = (tilt.sin() * sun.sin()).asin();
        let sidereal = (18.697_374_558 + 24.065_709_824_419_08 * d) * 15.0 * RAD;
        let hour_angle = sidereal + self.longitude * RAD - ascension;
        ((self.latitude * RAD).sin() * declination.sin()
            + (self.latitude * RAD).cos() * declination.cos() * hour_angle.cos())
        .asin()
            / RAD
    }
}

/// How far into the night now is, 0 by day to 1 by night, as Redshift
/// takes it: day down to 3° above the horizon, night from 6° below.
pub(crate) fn nightness_now() -> f64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64);
    ((3.0 - here().elevation(now)) / 9.0).clamp(0.0, 1.0)
}

/// Sunrise and sunset today: what `Sun.today` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SunToday {
    /// Minutes after local midnight; none when the sun does not rise.
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    /// The sun stays down all day (else, without times, it stays up).
    pub polar_night: bool,
    /// Before sunrise or from sunset on.
    pub night: bool,
}

/// The sun where this computer's time zone is.
#[module]
pub struct Sun;

#[module]
impl Sun {
    /// Today's sunrise and sunset at [now_ms] (milliseconds since 1970)
    /// with the local time [offset] minutes ahead of UTC.
    pub fn today(now_ms: f64, offset: f64) -> SunToday {
        let offset = if offset.is_finite() {
            offset.clamp(-14.0 * 60.0, 14.0 * 60.0)
        } else {
            0.0
        };
        OFFSET.store(offset as i64, Ordering::Relaxed);
        let now_ms = if now_ms.is_finite() { now_ms } else { 0.0 };
        let local = now_ms + offset * 60_000.0;
        let day = (local / DAY_MS).floor();
        let (_, month, _) = crate::downloads::civil(day as i64);
        let place = here();
        let times = place.on(day * DAY_MS + DAY_MS / 2.0);
        let winter = if place.latitude >= 0.0 {
            month >= 10 || month <= 2
        } else {
            (4..=8).contains(&month)
        };
        let minutes = |ms: f64| {
            ((ms + offset * 60_000.0) / 60_000.0)
                .rem_euclid(24.0 * 60.0)
                .round()
        };
        SunToday {
            sunrise: times.map(|t| minutes(t.0)),
            sunset: times.map(|t| minutes(t.1)),
            polar_night: times.is_none() && winter,
            night: times.map_or(times.is_none() && winter, |(rise, set)| {
                now_ms < rise || now_ms >= set
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rome_sees_the_sun_rise_and_set_on_the_hour_the_flutter_app_does() {
        let rome = Place {
            latitude: 41.9,
            longitude: 12.5,
        };
        // 2026-12-15 at UTC noon.
        let noon = 20_437.0 * DAY_MS + DAY_MS / 2.0;
        let (rise, set) = rome.on(noon).expect("a day with a sunrise");
        let hours = |ms: f64| (ms / 3_600_000.0).rem_euclid(24.0);
        assert!((hours(rise) - 6.6).abs() < 0.2, "{}", hours(rise));
        assert!((hours(set) - 15.65).abs() < 0.2, "{}", hours(set));
        assert!(rome.elevation(noon) > 20.0);
        assert!(rome.elevation(noon + DAY_MS / 2.0) < -6.0);
        assert!(
            Place {
                latitude: 78.2,
                longitude: 15.6
            }
            .on(noon)
            .is_none()
        );
        assert!(ZONES.len() > 300 && WINDOWS_ZONES.len() > 100);
    }
}
