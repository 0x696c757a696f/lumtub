//! The app's icon (lib/windows_shell.dart `setAppIcon`): on the window and
//! the taskbar on Windows and Linux, in the Dock while Lumtub runs on
//! macOS, on the home screen on Android. The tray's picture is the page's.

use nsh_core::prelude::*;

/// The icon the user picked in Settings, on the app.
#[module]
pub struct AppIcon;

#[module]
impl AppIcon {
    /// Shows the icon `name` (`classic`, `tabor` or `gold`).
    pub async fn show(name: String) {
        #[cfg(target_os = "android")]
        crate::android_phone::home_icon(match name.as_str() {
            "tabor" => "TaborIcon",
            "gold" => "GoldIcon",
            _ => "ClassicIcon",
        });
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let _ = nsh_core::element::run_on_main_thread(move || on_window(&name)).await;
        #[cfg(target_os = "ios")]
        drop(name);
    }
}

#[cfg(windows)]
fn on_window(name: &str) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, EnumThreadWindows, GW_OWNER, GetWindow, HICON, ICON_BIG, ICON_SMALL,
        SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
    };
    use windows::core::BOOL;

    thread_local! {
        /// The icons made for the windows, until others take their place.
        static MADE: std::cell::Cell<Vec<HICON>> = const { std::cell::Cell::new(Vec::new()) };
    }

    /// Gives a window without an owner the two icons.
    unsafe extern "system" fn each(window: HWND, icons: LPARAM) -> BOOL {
        // SAFETY: `icons` is the array below, alive for the enumeration; the
        // window is this thread's and `MADE` keeps the icons.
        unsafe {
            if GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
                return BOOL(1);
            }
            for (which, icon) in &*(icons.0 as *const [(u32, HICON); 2]) {
                let icon = LPARAM(icon.0 as isize);
                SendMessageW(
                    window,
                    WM_SETICON,
                    Some(WPARAM(*which as usize)),
                    Some(icon),
                );
            }
        }
        BOOL(1)
    }

    let file = match name {
        "tabor" => {
            Some(&include_bytes!("../../../../windows/runner/resources/app_icon_tabor.ico")[..])
        }
        "gold" => {
            Some(&include_bytes!("../../../../windows/runner/resources/app_icon_gold.ico")[..])
        }
        _ => None,
    };
    let (Some(large), Some(little)) = (load(file, SM_CXICON), load(file, SM_CXSMICON)) else {
        return;
    };
    let icons = [(ICON_BIG, large), (ICON_SMALL, little)];
    let made = file.map_or_else(Vec::new, |_| vec![large, little]);
    // SAFETY: the callback reads `icons` only during the call, after which
    // no window has the icons made before.
    unsafe {
        let icons = LPARAM(&raw const icons as isize);
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), icons);
        for icon in MADE.replace(made) {
            let _ = DestroyIcon(icon);
        }
    }
}

/// The icon in the .ico [file], or the program's own without one, at the
/// size [metric] has on this screen.
#[cfg(windows)]
fn load(
    file: Option<&[u8]>,
    metric: windows::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX,
) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, LoadImageW,
    };
    use windows::core::PCWSTR;

    /// The only icon format version there is.
    const VERSION: u32 = 0x0003_0000;
    // SAFETY: plain queries, and an icon made from bytes that outlive the call.
    unsafe {
        let dpi =
            crate::smtc::app_window().map_or_else(|| GetDpiForSystem(), |w| GetDpiForWindow(w));
        let side = GetSystemMetricsForDpi(metric, dpi);
        let Some(file) = file else {
            let own = PCWSTR(std::ptr::without_provenance(1));
            let program = GetModuleHandleW(None).ok()?.into();
            let icon = LoadImageW(Some(program), own, IMAGE_ICON, side, side, LR_SHARED).ok()?;
            return Some(HICON(icon.0));
        };
        let picture = picture(file, u32::try_from(side).ok()?)?;
        CreateIconFromResourceEx(picture, true, VERSION, side, side, LR_DEFAULTCOLOR).ok()
    }
}

/// The picture of the .ico [file] to draw at [side] pixels: the smallest
/// that is not smaller, else the largest.
#[cfg(any(windows, test))]
fn picture(file: &[u8], side: u32) -> Option<&[u8]> {
    let long = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let count = usize::from(u16::from_le_bytes(file.get(4..6)?.try_into().ok()?));
    let best = (0..count).map(|i| 6 + 16 * i).min_by_key(|&entry| {
        // 0 stands for 256.
        let width = match file.get(entry) {
            Some(0) => 256,
            width => u32::from(*width.unwrap_or(&0)),
        };
        (width < side, width.abs_diff(side))
    })?;
    let (size, start) = (long(best + 8)? as usize, long(best + 12)? as usize);
    file.get(start..start.checked_add(size)?)
}

#[cfg(target_os = "linux")]
fn on_window(name: &str) {
    use nsh_platform_linux::gtk4::{self as gtk, gdk, glib, prelude::*};
    let file: &'static [u8] = match name {
        "tabor" => include_bytes!("../../../../linux/runner/resources/lumtub-tabor.png"),
        "gold" => include_bytes!("../../../../linux/runner/resources/lumtub-gold.png"),
        _ => include_bytes!("../../../../linux/runner/resources/lumtub.png"),
    };
    let icon = match gdk::Texture::from_bytes(&glib::Bytes::from_static(file)) {
        Ok(icon) => icon,
        Err(err) => return crate::app_warn!("The icon was not read: {err}"),
    };
    let surfaces = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.native()?.surface());
    for window in surfaces.filter_map(|s| s.downcast::<gdk::Toplevel>().ok()) {
        window.set_icon_list(std::slice::from_ref(&icon));
    }
}

/// The app's bundle keeps the classic icon, which the Dock shows when it is
/// closed.
#[cfg(target_os = "macos")]
fn on_window(name: &str) {
    use objc2::msg_send;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    let file: Option<&[u8]> = match name {
        "tabor" => Some(include_bytes!("../../../../assets/app_icons/tabor-mac.png")),
        "gold" => Some(include_bytes!("../../../../assets/app_icons/gold-mac.png")),
        _ => None,
    };
    let (Some(app), Some(data), Some(image)) = (
        AnyClass::get(c"NSApplication"),
        AnyClass::get(c"NSData"),
        AnyClass::get(c"NSImage"),
    ) else {
        return;
    };
    // SAFETY: AppKit's and Foundation's documented API on the main thread;
    // the data copies the bytes.
    unsafe {
        let icon: Option<Retained<AnyObject>> = file.and_then(|file| {
            let bytes = file.as_ptr().cast::<std::ffi::c_void>();
            let data: Retained<AnyObject> =
                msg_send![data, dataWithBytes: bytes, length: file.len()];
            let image: Allocated<AnyObject> = msg_send![image, alloc];
            msg_send![image, initWithData: &*data]
        });
        let app: Retained<AnyObject> = msg_send![app, sharedApplication];
        let _: () = msg_send![&*app, setApplicationIconImage: icon.as_deref()];
    }
}

#[cfg(test)]
mod tests {
    use super::picture;

    #[test]
    fn the_icon_file_gives_the_picture_nearest_above_the_size() {
        for file in [
            &include_bytes!("../../../../windows/runner/resources/app_icon_tabor.ico")[..],
            &include_bytes!("../../../../windows/runner/resources/app_icon_gold.ico")[..],
        ] {
            for (side, width) in [(16, 16), (17, 20), (32, 32), (256, 256), (300, 256)] {
                let png = picture(file, side).unwrap();
                assert!(png.starts_with(b"\x89PNG"));
                assert_eq!(png[16..20], u32::to_be_bytes(width), "for {side}");
            }
        }
        assert!(picture(b"\0\0\x01\0\x02\0", 16).is_none());
        assert!(picture(b"", 16).is_none());
    }
}
