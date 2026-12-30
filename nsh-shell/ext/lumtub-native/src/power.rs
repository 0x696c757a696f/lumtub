//! Whether the device has a battery and runs on it now (lib/power.dart):
//! the playback strategy on battery follows the answer.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use nsh_core::prelude::*;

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

/// The device's power settings.
#[module]
pub struct Power;

#[module]
impl Power {
    /// Android: opens the system's list of apps with battery limits, where
    /// Lumtub can be let run without them so background playback is not cut
    /// off. False where there is no such list.
    pub fn ask_unrestricted() -> bool {
        ask_unrestricted()
    }

    /// Android: whether Lumtub may already run without battery limits
    /// (`batteryUnrestricted`); true where there is no such limit or it
    /// cannot be asked.
    pub fn unrestricted() -> bool {
        unrestricted()
    }
}

#[cfg(target_os = "android")]
fn unrestricted() -> bool {
    nsh_android::with_env(|env| {
        let context = crate::android_java::app_context()
            .ok_or(nsh_android::jni::errors::Error::NullPtr("context"))?;
        let name = env
            .call_method(&context, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let service = env.new_string("power")?;
        let manager = env
            .call_method(
                &context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[nsh_android::jni::objects::JValue::Object(&service)],
            )?
            .l()?;
        env.call_method(
            &manager,
            "isIgnoringBatteryOptimizations",
            "(Ljava/lang/String;)Z",
            &[nsh_android::jni::objects::JValue::Object(&name)],
        )?
        .z()
    })
    .unwrap_or(true)
}

#[cfg(not(target_os = "android"))]
fn unrestricted() -> bool {
    true
}

#[cfg(target_os = "android")]
fn ask_unrestricted() -> bool {
    use nsh_android::jni::JNIEnv;
    use nsh_android::jni::objects::{JObject, JValue};
    // Intent.FLAG_ACTIVITY_NEW_TASK: the Context is not an activity.
    const NEW_TASK: i32 = 0x1000_0000;
    /// Starts [action] (with the app's package as data when [ask]).
    fn open(
        env: &mut JNIEnv<'_>,
        context: &JObject<'_>,
        action: &str,
        ask: bool,
    ) -> nsh_android::jni::errors::Result<()> {
        let action = env.new_string(action)?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        if ask {
            let name = env
                .call_method(context, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?;
            let name: String = env.get_string(&name.into())?.into();
            let uri = env.new_string(format!("package:{name}"))?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&uri)],
                )?
                .l()?;
            env.call_method(
                &intent,
                "setData",
                "(Landroid/net/Uri;)Landroid/content/Intent;",
                &[JValue::Object(&uri)],
            )?;
        }
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(NEW_TASK)],
        )?;
        env.call_method(
            context,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    }
    // Asked for this app first, then the list (`askBatteryUnrestricted`).
    let ways = [
        (
            "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
            true,
        ),
        (
            "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS",
            false,
        ),
    ];
    nsh_android::with_env(|env| {
        let context = crate::android_java::app_context()
            .ok_or(nsh_android::jni::errors::Error::NullPtr("context"))?;
        for (action, ask) in ways {
            if open(env, &context, action, ask).is_ok() {
                return Ok(());
            }
            // Not on this phone: the next way.
            let _ = env.exception_clear();
        }
        Err(nsh_android::jni::errors::Error::NullPtr("battery settings"))
    })
    .inspect_err(|err| crate::app_warn!("battery settings could not be opened: {err}"))
    .is_ok()
}

#[cfg(not(target_os = "android"))]
fn ask_unrestricted() -> bool {
    false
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

/// A phone has a battery; it saves power in Low Power Mode or Battery
/// saver, or when it is hot enough to slow down.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn read() -> (bool, bool) {
    // A television is never on battery.
    (!crate::tv::is_tv(), crate::system_access::power_saving())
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
