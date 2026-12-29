//! A computer's window while a video fills it: the picture moves it, as a
//! title bar would, and it takes the video's shape (lib/window_frame.dart
//! `startDrag` and `keepVideoShape`).

use lumtub_player::window_shape;
use nsh_core::prelude::*;

/// A rectangle on the screen, in points.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ScreenBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The window with the video that fills it.
#[module]
pub struct VideoWindow;

#[module]
impl VideoWindow {
    /// Goes on with the press on the picture as the system's move of the
    /// window. Does nothing once the mouse button is up.
    pub async fn drag() {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let _ = nsh_core::element::run_on_main_thread(drag).await;
    }

    /// The width over height the window keeps for a video of [aspect]; 0
    /// while that is not known.
    pub fn ratio(aspect: f64) -> f64 {
        window_shape::ratio(aspect).unwrap_or(0.0)
    }

    /// Where the [window] around a content of [width] by [height] goes to
    /// have the shape [ratio] on the screen's free [area].
    pub fn fitted(
        window: ScreenBox,
        width: f64,
        height: f64,
        ratio: f64,
        area: ScreenBox,
    ) -> ScreenBox {
        let rect = |b: ScreenBox| [b.x, b.y, b.width, b.height];
        let [x, y, width, height] =
            window_shape::fitted(rect(window), (width, height), ratio, rect(area));
        ScreenBox {
            x,
            y,
            width,
            height,
        }
    }
}

#[cfg(windows)]
fn drag() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        HTCAPTION, PostMessageW, SC_MOVE, WM_SYSCOMMAND,
    };
    let Some(window) = crate::smtc::app_window() else {
        return;
    };
    // SAFETY: plain calls for a window of this thread. Posted, as the system
    // moves the window in a message loop of its own.
    unsafe {
        if GetKeyState(i32::from(VK_LBUTTON.0)) < 0 {
            let _ = ReleaseCapture();
            let how = WPARAM((SC_MOVE | HTCAPTION) as usize);
            let _ = PostMessageW(Some(window), WM_SYSCOMMAND, how, LPARAM(0));
        }
    }
}

#[cfg(target_os = "linux")]
fn drag() {
    use nsh_platform_linux::gtk4::{self as gtk, gdk, prelude::*};
    let active = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.downcast::<gtk::Window>().ok())
        .find(gtk::Window::is_active);
    let Some(surface) = active.and_then(|window| window.surface()) else {
        return;
    };
    let seat = surface.display().default_seat();
    let Some(mouse) = seat.and_then(|seat| seat.pointer()) else {
        return;
    };
    let Some((x, y, held)) = surface.device_position(&mouse) else {
        return;
    };
    if let Ok(window) = surface.downcast::<gdk::Toplevel>()
        && held.contains(gdk::ModifierType::BUTTON1_MASK)
    {
        let button = gdk::BUTTON_PRIMARY as i32;
        window.begin_move(&mouse, button, x, y, gdk::CURRENT_TIME);
    }
}

#[cfg(target_os = "macos")]
fn drag() {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_core_foundation::CGPoint;
    /// `NSEventTypeLeftMouseDown`.
    const PRESS: usize = 1;
    let (Some(app), Some(events), Some(process)) = (
        AnyClass::get(c"NSApplication"),
        AnyClass::get(c"NSEvent"),
        AnyClass::get(c"NSProcessInfo"),
    ) else {
        return;
    };
    // SAFETY: AppKit's and Foundation's documented API on the main thread.
    // The press is made anew: the one that began the drag is gone by now.
    unsafe {
        let held: usize = msg_send![events, pressedMouseButtons];
        let app: Retained<AnyObject> = msg_send![app, sharedApplication];
        let window: Option<Retained<AnyObject>> = msg_send![&*app, keyWindow];
        let Some(window) = window.filter(|_| held & 1 != 0) else {
            return;
        };
        let at: CGPoint = msg_send![&*window, mouseLocationOutsideOfEventStream];
        let number: isize = msg_send![&*window, windowNumber];
        let process: Retained<AnyObject> = msg_send![process, processInfo];
        let now: f64 = msg_send![&*process, systemUptime];
        let press: Option<Retained<AnyObject>> = msg_send![
            events,
            mouseEventWithType: PRESS,
            location: at,
            modifierFlags: 0_usize,
            timestamp: now,
            windowNumber: number,
            context: None::<&AnyObject>,
            eventNumber: 0_isize,
            clickCount: 1_isize,
            pressure: 1.0_f32,
        ];
        if let Some(press) = press {
            let () = msg_send![&*window, performWindowDragWithEvent: &*press];
        }
    }
}
