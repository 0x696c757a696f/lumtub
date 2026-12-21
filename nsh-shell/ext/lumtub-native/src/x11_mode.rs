//! X11 compatibility mode (lib/app_window.dart `x11Marker`,
//! linux/runner/main.cc): on a Wayland desktop the window goes through
//! XWayland, where it can be kept on top and placed. The choice is a marker
//! file in the data folder, read before GTK opens the display.

use nsh_core::prelude::*;
use std::path::PathBuf;

/// The marker file the start reads.
fn marker() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("x11-mode"))
}

/// Whether this is a Linux Wayland desktop, whichever way the window draws
/// on it (`AppWindow.waylandDesktop`).
pub(crate) fn wayland_desktop() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
}

/// Before `main`, so before GTK opens the display: with the marker there and
/// no `GDK_BACKEND` chosen, GTK is told to use X11.
#[cfg(target_os = "linux")]
#[used]
#[unsafe(link_section = ".init_array")]
static USE_X11_IF_ASKED: extern "C" fn() = {
    extern "C" fn use_x11_if_asked() {
        if std::env::var_os("GDK_BACKEND").is_some() || !marker().is_some_and(|m| m.exists()) {
            return;
        }
        // SAFETY: both names and values are NUL-terminated, and the process
        // is still single-threaded, as nothing runs before its constructors.
        unsafe {
            libc::setenv(c"GDK_BACKEND".as_ptr(), c"x11".as_ptr(), 1);
            libc::setenv(c"LUMTUB_X11".as_ptr(), c"1".as_ptr(), 1);
        }
    }
    use_x11_if_asked
};

/// The X11 compatibility mode of Settings.
#[module]
pub struct X11Mode;

#[module]
impl X11Mode {
    /// Whether the row is offered: a Linux Wayland desktop.
    pub fn offered() -> bool {
        wayland_desktop() && marker().is_some()
    }

    /// Whether the window is on a Wayland desktop that lets no app keep it
    /// on top (not KDE Plasma, whose KWin script does), where this mode
    /// would (`AppWindow.onWayland` and not `keepsAboveOnWayland`).
    pub fn top_refused() -> bool {
        crate::kwin_keep_above::on_wayland()
            && !crate::kwin_keep_above::KeepAbove::needed()
            && marker().is_some()
    }

    /// Whether the mode is on, for the next start.
    pub fn enabled() -> bool {
        marker().is_some_and(|m| m.exists())
    }

    /// Turns the mode on or off from the next start; false when the marker
    /// could not be written.
    pub fn set(on: bool) -> bool {
        let Some(marker) = marker() else {
            return false;
        };
        if on {
            marker
                .parent()
                .is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
                && std::fs::write(&marker, "").is_ok()
        } else {
            !marker.exists() || std::fs::remove_file(&marker).is_ok()
        }
    }
}
