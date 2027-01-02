//! The size of every display in physical pixels: automatic quality asks for
//! no taller picture than the largest of them shows, where a taller one
//! would only cost memory, data and power (lib/app/app_controller.dart
//! `_displays`).

#[cfg(not(windows))]
use std::sync::Mutex;

/// Each display's width and height; a window may be moved to any of them.
pub(crate) type Sizes = Vec<[u32; 2]>;

/// As last read: the main thread or a service answers.
#[cfg(not(windows))]
static KEPT: Mutex<Sizes> = Mutex::new(Vec::new());

/// The displays now, none (no cap from them) before they are known.
#[cfg(windows)]
pub(crate) fn sizes() -> Sizes {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::core::BOOL;

    unsafe extern "system" fn each(_: HMONITOR, _: HDC, at: *mut RECT, out: LPARAM) -> BOOL {
        // SAFETY: Windows gives a rectangle that lives through the call, and
        // `out` is the list below, which nothing else touches meanwhile.
        let (at, out) = unsafe { (&*at, &mut *(out.0 as *mut Sizes)) };
        keep_size(out, at.right - at.left, at.bottom - at.top);
        true.into()
    }
    let mut out = Sizes::new();
    // SAFETY: `each` runs before the call returns, while `out` lives.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM((&raw mut out) as isize)) };
    out
}

/// As last read, asked again for the next time: a display may have been
/// plugged in.
#[cfg(not(windows))]
pub(crate) fn sizes() -> Sizes {
    refresh();
    KEPT.lock().expect("lock poisoned by a panic").clone()
}

#[cfg(not(windows))]
fn keep(sizes: Sizes) {
    if !sizes.is_empty() {
        *KEPT.lock().expect("lock poisoned by a panic") = sizes;
    }
}

/// Adds a display of [width] x [height], unless it has no size.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn keep_size(out: &mut Sizes, width: i32, height: i32) {
    if let (Ok(width @ 1..), Ok(height @ 1..)) = (u32::try_from(width), u32::try_from(height)) {
        out.push([width, height]);
    }
}

/// Reads the displays on the main thread, where UIKit and AppKit answer.
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(crate) fn refresh() {
    crate::apple_media::on_main(|| keep(apple::read()));
}

/// Asks the display's service, off the calling thread.
#[cfg(target_os = "android")]
pub(crate) fn refresh() {
    lumtub_net::http::runtime().spawn_blocking(|| {
        keep(crate::android_output::display_size().into_iter().collect());
    });
}

/// Asks GTK, on its thread.
#[cfg(target_os = "linux")]
pub(crate) fn refresh() {
    use nsh_platform_linux::gtk4::{gdk, glib, prelude::*};

    glib::idle_add_once(|| {
        let mut out = Sizes::new();
        if let Some(display) = gdk::Display::default() {
            for monitor in display.monitors().iter::<gdk::Monitor>().flatten() {
                let (at, scale) = (monitor.geometry(), monitor.scale_factor());
                keep_size(&mut out, at.width() * scale, at.height() * scale);
            }
        }
        keep(out);
    });
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_core_foundation::CGRect;

    use super::{Sizes, keep_size};
    use crate::apple_media;

    /// The phone's or tablet's screen. Main thread.
    #[cfg(target_os = "ios")]
    pub(super) fn read() -> Sizes {
        let mut out = Sizes::new();
        if let Some(class) = apple_media::class(c"UIScreen") {
            // SAFETY: UIScreen's documented API, on the main thread.
            let bounds: CGRect = unsafe {
                let screen: Retained<AnyObject> = msg_send![class, mainScreen];
                msg_send![&screen, nativeBounds]
            };
            let size = bounds.size;
            keep_size(&mut out, size.width as i32, size.height as i32);
        }
        out
    }

    /// Every screen of the Mac. Main thread.
    #[cfg(target_os = "macos")]
    pub(super) fn read() -> Sizes {
        let mut out = Sizes::new();
        let Some(class) = apple_media::class(c"NSScreen") else {
            return out;
        };
        // SAFETY: NSScreen's documented API, on the main thread; `screens`
        // is an NSArray of NSScreen, indexed below its count.
        unsafe {
            let screens: Retained<AnyObject> = msg_send![class, screens];
            let count: usize = msg_send![&screens, count];
            for at in 0..count {
                let screen: Retained<AnyObject> = msg_send![&screens, objectAtIndex: at];
                let frame: CGRect = msg_send![&screen, frame];
                let scale: f64 = msg_send![&screen, backingScaleFactor];
                let (width, height) = (frame.size.width * scale, frame.size.height * scale);
                keep_size(&mut out, width as i32, height as i32);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_display_caps_automatic_quality() {
        let mut sizes = Sizes::new();
        keep_size(&mut sizes, 0, -1);
        assert!(sizes.is_empty());
        let most = |sizes: &[[u32; 2]], chosen| {
            let settings = lumtub_player::format_policy::Settings {
                hardware: vec![
                    lumtub_player::format_policy::Codec::Vp9,
                    lumtub_player::format_policy::Codec::Av1,
                ],
                ..Default::default()
            };
            crate::stream::capped(settings, sizes, chosen, true).max_height
        };
        // A phone held upright plays turned sideways: 1179 lines.
        keep_size(&mut sizes, 1179, 2556);
        assert_eq!(most(&sizes, 0), 1440);
        keep_size(&mut sizes, 3840, 2160);
        assert_eq!(most(&sizes, 0), 2160);
        assert_eq!(most(&sizes, 720), 720);
    }
}
