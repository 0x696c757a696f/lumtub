//! What the phone's own settings ask of the app: closed captions and their
//! size, described sound, Reduce Transparency (iOS) and whether the system
//! is saving power (Low Power Mode, Battery saver), as the Flutter app reads
//! them (`Accessibility.readSystemSettings`, `Device.captionScale`,
//! `powerSaving` in MainActivity.kt and AppDelegate.swift).

use nsh_core::prelude::*;

/// The system's accessibility settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SystemAccess {
    /// Closed captions are turned on in the system's settings.
    pub captions: bool,
    /// How much larger than usual the system's caption preferences make
    /// subtitles; 1 when captions are off or it is not said.
    pub caption_scale: f64,
    /// The system asks for described sound.
    pub audio_description: bool,
    /// Reduce Transparency is on (iOS).
    pub reduce_transparency: bool,
}

impl Default for SystemAccess {
    fn default() -> SystemAccess {
        SystemAccess {
            captions: false,
            caption_scale: 1.0,
            audio_description: false,
            reduce_transparency: false,
        }
    }
}

/// The phone's accessibility settings.
#[module]
pub struct SystemSettings;

#[module]
impl SystemSettings {
    /// What the system asks for now; nothing on a computer.
    pub fn access() -> SystemAccess {
        access()
    }
}

/// Android's API level, 0 when unknown.
#[cfg(target_os = "android")]
pub(crate) fn android_level() -> i32 {
    platform::level()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn access() -> SystemAccess {
    SystemAccess::default()
}

/// Whether the system is saving power: Low Power Mode or Battery saver, or a
/// phone hot enough that it is about to slow down; false where it cannot be
/// asked.
pub(crate) fn power_saving() -> bool {
    saving()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn saving() -> bool {
    false
}

#[cfg(target_os = "android")]
mod platform {
    use nsh_android::jni::JNIEnv;
    use nsh_android::jni::errors::Error;
    use nsh_android::jni::objects::{JObject, JValue};

    use super::SystemAccess;
    use crate::android_java::app_context;

    /// `PowerManager.THERMAL_STATUS_SEVERE`.
    const THERMAL_SEVERE: i32 = 3;
    /// Android 13, which added `isAudioDescriptionRequested`.
    const AUDIO_DESCRIPTION_SDK: i32 = 33;

    /// The system service [name] of the app.
    fn service<'a>(
        env: &mut JNIEnv<'a>,
        context: &JObject<'_>,
        name: &str,
    ) -> Result<JObject<'a>, Error> {
        let name = env.new_string(name)?;
        env.call_method(
            context,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&name)],
        )?
        .l()
    }

    /// The boolean [method] of [object], false when this Android has no
    /// such method.
    fn flag(env: &mut JNIEnv<'_>, object: &JObject<'_>, method: &str) -> bool {
        let answer = env
            .call_method(object, method, "()Z", &[])
            .and_then(|v| v.z());
        if answer.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        answer.unwrap_or(false)
    }

    fn sdk(env: &mut JNIEnv<'_>) -> i32 {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
            .and_then(|v| v.i())
            .unwrap_or(0)
    }

    /// Android's API level, 0 when unknown.
    pub(super) fn level() -> i32 {
        nsh_android::with_env(|env| Ok(sdk(env))).unwrap_or(0)
    }

    pub(super) fn access() -> SystemAccess {
        let read = nsh_android::with_env(|env| {
            let context = app_context().ok_or(Error::NullPtr("context"))?;
            let mut found = SystemAccess::default();
            let captions = service(env, &context, "captioning")?;
            if !captions.is_null() && flag(env, &captions, "isEnabled") {
                found.captions = true;
                let scale = env
                    .call_method(&captions, "getFontScale", "()F", &[])
                    .and_then(|v| v.f());
                found.caption_scale = scale.map_or(1.0, f64::from);
            }
            if sdk(env) >= AUDIO_DESCRIPTION_SDK {
                let manager = service(env, &context, "accessibility")?;
                found.audio_description =
                    !manager.is_null() && flag(env, &manager, "isAudioDescriptionRequested");
            }
            Ok(found)
        });
        read.unwrap_or_default()
    }

    pub(super) fn saving() -> bool {
        nsh_android::with_env(|env| {
            let context = app_context().ok_or(Error::NullPtr("context"))?;
            let power = service(env, &context, "power")?;
            if power.is_null() {
                return Ok(false);
            }
            if flag(env, &power, "isPowerSaveMode") {
                return Ok(true);
            }
            let thermal = env
                .call_method(&power, "getCurrentThermalStatus", "()I", &[])
                .and_then(|v| v.i());
            if thermal.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            Ok(thermal.is_ok_and(|status| status >= THERMAL_SEVERE))
        })
        .unwrap_or(false)
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use std::ffi::c_void;

    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::NSString;

    use super::SystemAccess;

    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        fn UIAccessibilityIsClosedCaptioningEnabled() -> Bool;
        fn UIAccessibilityIsReduceTransparencyEnabled() -> Bool;
    }

    #[link(name = "MediaAccessibility", kind = "framework")]
    unsafe extern "C" {
        /// A copy (the caller owns it) of the characteristics the user
        /// prefers, an array of strings.
        fn MAAudibleMediaCopyPreferredCharacteristics() -> *mut c_void;
    }

    /// `AVMediaCharacteristicDescribesVideoForAccessibility`.
    const DESCRIBES_VIDEO: &str = "public.accessibility.describes-video";
    /// `ProcessInfo.ThermalState.serious`, and critical after it.
    const THERMAL_SERIOUS: isize = 2;

    /// Settings › Accessibility › Audio Descriptions.
    fn audio_description() -> bool {
        // SAFETY: MediaAccessibility's documented call, which has no
        // arguments.
        let copy = unsafe { MAAudibleMediaCopyPreferredCharacteristics() };
        // SAFETY: a CFArray is an NSArray (toll-free bridged), and a Copy
        // function hands over its one reference, which `Retained` releases.
        let Some(array) = (unsafe { Retained::from_raw(copy.cast::<AnyObject>()) }) else {
            return false;
        };
        let wanted = NSString::from_str(DESCRIBES_VIDEO);
        // SAFETY: NSArray's `containsObject:` takes any object.
        let found: Bool = unsafe { msg_send![&array, containsObject: &*wanted] };
        found.as_bool()
    }

    pub(super) fn access() -> SystemAccess {
        SystemAccess {
            // SAFETY: UIKit's documented calls, which have no arguments.
            captions: unsafe { UIAccessibilityIsClosedCaptioningEnabled() }.as_bool(),
            // SAFETY: as above.
            reduce_transparency: unsafe { UIAccessibilityIsReduceTransparencyEnabled() }.as_bool(),
            audio_description: audio_description(),
            ..SystemAccess::default()
        }
    }

    /// Low Power Mode, or a phone hot enough that iOS is about to slow it.
    pub(super) fn saving() -> bool {
        let Some(class) = AnyClass::get(c"NSProcessInfo") else {
            return false;
        };
        // SAFETY: NSProcessInfo's documented API.
        let info: Retained<AnyObject> = unsafe { msg_send![class, processInfo] };
        // SAFETY: as above.
        let low: Bool = unsafe { msg_send![&info, isLowPowerModeEnabled] };
        // SAFETY: as above.
        let thermal: isize = unsafe { msg_send![&info, thermalState] };
        low.as_bool() || thermal >= THERMAL_SERIOUS
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
use platform::{access, saving};
