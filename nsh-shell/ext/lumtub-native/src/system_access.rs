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

/// Whether the system asks for high contrast (Windows' high contrast
/// themes, iOS's Increase Contrast).
pub(crate) fn high_contrast() -> bool {
    contrast::on()
}

#[cfg(windows)]
mod contrast {
    #[repr(C)]
    struct HighContrast {
        size: u32,
        flags: u32,
        scheme: *mut u16,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut HighContrast, ini: u32)
        -> i32;
    }

    pub(super) fn on() -> bool {
        const GET_HIGH_CONTRAST: u32 = 0x42;
        const HIGH_CONTRAST_ON: u32 = 1;
        let size = size_of::<HighContrast>() as u32;
        let mut found = HighContrast {
            size,
            flags: 0,
            scheme: std::ptr::null_mut(),
        };
        // SAFETY: the documented call with a struct of the size it is told.
        let read = unsafe { SystemParametersInfoW(GET_HIGH_CONTRAST, size, &mut found, 0) };
        read != 0 && found.flags & HIGH_CONTRAST_ON != 0
    }
}

#[cfg(target_os = "ios")]
mod contrast {
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        fn UIAccessibilityDarkerSystemColorsEnabled() -> objc2::runtime::Bool;
    }

    pub(super) fn on() -> bool {
        // SAFETY: UIKit's documented call, which has no arguments.
        unsafe { UIAccessibilityDarkerSystemColorsEnabled() }.as_bool()
    }
}

#[cfg(not(any(windows, target_os = "ios")))]
mod contrast {
    pub(super) fn on() -> bool {
        false
    }
}

/// Makes a theme's colours those of high contrast: a black or white page,
/// borders and second-rank words as strong as the text.
pub(crate) fn contrasted(theme: &mut serde_json::Value) {
    for (mode, page) in [("light", "#ffffff"), ("dark", "#000000")] {
        let Some(side) = theme["cssVars"][mode].as_object_mut() else {
            continue;
        };
        let Some(text) = side.get("foreground").cloned() else {
            continue;
        };
        side.insert("background".into(), page.into());
        side.insert("border".into(), text.clone());
        side.insert("muted-foreground".into(), text.clone());
        // Settings' cards are solid, with a firm edge.
        side.insert("group".into(), page.into());
        side.insert("group-line".into(), text);
    }
}

/// `#rrggbb` as Windows' `COLORREF` (0x00bbggrr).
#[cfg(any(windows, test))]
fn colorref(css: &str) -> Option<u32> {
    let rgb = u32::from_str_radix(css.strip_prefix('#')?.get(..6)?, 16).ok()?;
    Some(rgb.swap_bytes() >> 8)
}

#[cfg(windows)]
fn tint(color: &str) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            window: *mut std::ffi::c_void,
            attribute: u32,
            value: *const u32,
            size: u32,
        ) -> i32;
    }
    /// `DWMWA_CAPTION_COLOR`, Windows 11's.
    const CAPTION_COLOR: u32 = 35;
    if let (Some(color), Some(window)) = (colorref(color), crate::smtc::app_window()) {
        // SAFETY: the window is this thread's own; an older Windows answers
        // with an error and keeps its colour.
        unsafe {
            DwmSetWindowAttribute(window.0, CAPTION_COLOR, &color, size_of::<u32>() as u32);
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

    /// Gives the system's title bar the page colour, `#rrggbb` (Windows).
    pub fn tint_title_bar(color: String) {
        #[cfg(windows)]
        tint(&color);
        #[cfg(not(windows))]
        let _ = color;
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

#[cfg(test)]
mod tests {
    #[test]
    fn high_contrast_and_the_title_bar_colour() {
        assert_eq!(super::colorref("#102030"), Some(0x0030_2010));
        let mut theme = serde_json::json!({"cssVars": {"dark": {"foreground": "#eeeeee"}}});
        super::contrasted(&mut theme);
        assert_eq!(theme["cssVars"]["dark"]["background"], "#000000");
        assert_eq!(theme["cssVars"]["dark"]["border"], "#eeeeee");
    }
}
