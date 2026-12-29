//! Ends the app once its window has gone and the app has not. NSH stops
//! the interface's engine before it drops what the window showed, so an
//! engine that never stops would leave a video playing in a program
//! without a window. Awake only while a player lives.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow, IsWindowVisible};

/// How often the window is looked at while a video is open.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long the app has to end by itself once the window has gone.
const GRACE: Duration = Duration::from_secs(5);

/// The app's window as last seen with a player in it, 0 before.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static WATCHING: Mutex<bool> = Mutex::new(false);

fn gone() -> bool {
    let window = HWND(WINDOW.load(Ordering::Relaxed) as *mut std::ffi::c_void);
    // SAFETY: the call takes any value and says whether it is a window.
    !window.is_invalid() && !unsafe { IsWindow(Some(window)) }.as_bool()
}

/// Whether the window a player is shown in is minimised or in the tray.
pub(crate) fn out_of_sight() -> bool {
    let window = HWND(WINDOW.load(Ordering::Relaxed) as *mut std::ffi::c_void);
    // SAFETY: the calls take any value and answer no for one that is no
    // window.
    !window.is_invalid()
        && unsafe {
            IsIconic(window).as_bool()
                || (IsWindow(Some(window)).as_bool() && !IsWindowVisible(window).as_bool())
        }
}

/// Notes the window a player is shown in. UI thread.
pub(crate) fn watch(window: HWND) {
    WINDOW.store(window.0 as usize, Ordering::Relaxed);
    let mut watching = WATCHING.lock().expect("lock poisoned by a panic");
    if *watching {
        return;
    }
    *watching = std::thread::Builder::new()
        .name("quit guard".into())
        .spawn(run)
        .is_ok();
}

fn run() {
    loop {
        std::thread::sleep(LOOK_EVERY);
        if !gone() {
            let mut watching = WATCHING.lock().expect("lock poisoned by a panic");
            if crate::player::any_live() {
                continue;
            }
            *watching = false;
            return;
        }
        crate::player::hush_all();
        std::thread::sleep(GRACE);
        // A window made anew has been noted meanwhile.
        if gone() {
            crate::app_warn!("The window closed but the app did not end; ending it");
            std::process::exit(0);
        }
    }
}
