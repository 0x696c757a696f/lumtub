//! Whether the device has a battery and runs on it now (lib/power.dart):
//! the playback strategy on battery follows the answer.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer stands before the system is asked again.
const FRESH: Duration = Duration::from_secs(30);

/// On battery, or with the system's battery saver on; read at most every
/// 30 seconds, false where it cannot be asked.
pub(crate) fn saving() -> bool {
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().expect("lock poisoned by a panic");
    if let Some((at, value)) = *last
        && at.elapsed() < FRESH
    {
        return value;
    }
    let value = read().1;
    *last = Some((Instant::now(), value));
    value
}

/// Whether the device has a battery of its own (a laptop, not a desktop
/// PC); true where it cannot be told.
pub(crate) fn has_battery() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| read().0)
}

/// A system battery's (not a mouse's) supply `type`, `status` and `scope`
/// from /sys/class/power_supply: (a battery, discharging).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_supply(kind: &str, status: &str, scope: &str) -> (bool, bool) {
    let battery = kind.trim() == "Battery" && scope.trim() != "Device";
    (battery, battery && status.trim() == "Discharging")
}

#[cfg(target_os = "linux")]
fn read() -> (bool, bool) {
    let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
        return (true, false);
    };
    let field = |path: &std::path::Path, name: &str| {
        std::fs::read_to_string(path.join(name)).unwrap_or_default()
    };
    supplies
        .flatten()
        .fold((false, false), |(battery, saving), supply| {
            let path = supply.path();
            let (b, s) = linux_supply(
                &field(&path, "type"),
                &field(&path, "status"),
                &field(&path, "scope"),
            );
            (battery || b, saving || s)
        })
}

#[cfg(windows)]
fn read() -> (bool, bool) {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: SYSTEM_POWER_STATUS is a plain C struct of integers, for
    // which all zeroes is a valid value.
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` is a plain struct the call fills in.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return (true, false);
    }
    // BatteryFlag 128: no system battery. AC line 0: on battery; system
    // status 1: battery saver on.
    (
        status.BatteryFlag != 128,
        status.ACLineStatus == 0 || status.SystemStatusFlag == 1,
    )
}

#[cfg(target_os = "macos")]
fn read() -> (bool, bool) {
    // By its full path, as every program that comes with the system.
    let Ok(out) = std::process::Command::new("/usr/bin/pmset")
        .args(["-g", "batt"])
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return (true, false);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    (
        text.contains("InternalBattery"),
        text.contains("'Battery Power'"),
    )
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn read() -> (bool, bool) {
    (true, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_system_battery_discharging_saves() {
        assert_eq!(linux_supply("Battery\n", "Discharging\n", ""), (true, true));
        assert_eq!(linux_supply("Battery", "Charging", ""), (true, false));
        assert_eq!(
            linux_supply("Battery", "Discharging", "Device"),
            (false, false)
        );
        assert_eq!(linux_supply("Mains", "", ""), (false, false));
    }
}
