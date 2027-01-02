//! Whether the Right arrow is still down, for the video that plays faster
//! while it is held: NSH's shortcuts tell of a press, not of its end.
//! Nothing is asked between presses.

use std::time::Duration;

use lumtub_net::http;
use nsh_core::prelude::*;

/// How often a held key is looked at: the first while, when a short press
/// is still to be told from a hold, and after that.
const LOOK: Duration = Duration::from_millis(10);
const LOOK_HELD: Duration = Duration::from_millis(30);
/// A press shorter than this is a step, a longer one a hold.
const HOLD: Duration = Duration::from_millis(300);
/// A key that seems held for longer is taken as let go: the computer may
/// have slept over its end.
const LONGEST: Duration = Duration::from_secs(600);

/// The Right arrow, as held on a computer's keyboard.
#[module]
pub struct RightArrow;

#[module]
impl RightArrow {
    /// Gets ready to follow the key in the app's window.
    pub fn follow(cx: &mut ModuleCx) {
        #[cfg(target_os = "linux")]
        drop(cx.run_on_main_thread(keys::follow));
        #[cfg(not(target_os = "linux"))]
        let _ = cx;
    }

    /// Settles once the key just pressed is let go or has become a hold;
    /// whether it is a hold.
    pub async fn held() -> bool {
        !released(HOLD, LOOK).await
    }

    /// Settles once the held key is let go.
    pub async fn let_go() {
        released(LONGEST, LOOK_HELD).await;
    }
}

/// Waits for the key's end, at most [most]; whether it came.
async fn released(most: Duration, look: Duration) -> bool {
    let wait = async move {
        let mut passed = Duration::ZERO;
        while keys::down() {
            if passed >= most {
                return false;
            }
            tokio::time::sleep(look).await;
            passed += look;
        }
        true
    };
    http::runtime().spawn(wait).await.unwrap_or(true)
}

#[cfg(windows)]
mod keys {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RIGHT};

    pub(super) fn down() -> bool {
        // SAFETY: a plain query of the keyboard; the top bit says down.
        unsafe { GetAsyncKeyState(i32::from(VK_RIGHT.0)) < 0 }
    }
}

#[cfg(target_os = "macos")]
mod keys {
    /// `kCGEventSourceStateCombinedSessionState` and `kVK_RightArrow`.
    const SESSION: i32 = 0;
    const RIGHT: u16 = 0x7c;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    }

    pub(super) fn down() -> bool {
        // SAFETY: a plain query of the keyboard, callable from any thread.
        unsafe { CGEventSourceKeyState(SESSION, RIGHT) }
    }
}

/// Wayland tells an app of its keys only as they come, so the window's own
/// are followed.
#[cfg(target_os = "linux")]
mod keys {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};

    use nsh_platform_linux::gtk4::{self as gtk, gdk, glib, prelude::*};

    static DOWN: AtomicBool = AtomicBool::new(false);

    pub(super) fn down() -> bool {
        DOWN.load(Ordering::Relaxed)
    }

    /// Follows the key in each of the app's windows, once (main thread).
    pub(super) fn follow() {
        thread_local!(static FOLLOWED: RefCell<Vec<glib::WeakRef<gtk::Window>>> =
            const { RefCell::new(Vec::new()) });
        FOLLOWED.with_borrow_mut(|followed| {
            followed.retain(|window| window.upgrade().is_some());
            for window in gtk::Window::list_toplevels() {
                let Ok(window) = window.downcast::<gtk::Window>() else {
                    continue;
                };
                if followed
                    .iter()
                    .all(|old| old.upgrade().as_ref() != Some(&window))
                {
                    follow_in(&window);
                    followed.push(window.downgrade());
                }
            }
        });
    }

    fn follow_in(window: &gtk::Window) {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(|_, key, _, _| {
            if key == gdk::Key::Right {
                DOWN.store(true, Ordering::Relaxed);
            }
            glib::Propagation::Proceed
        });
        keys.connect_key_released(|_, key, _, _| {
            if key == gdk::Key::Right {
                DOWN.store(false, Ordering::Relaxed);
            }
        });
        window.add_controller(keys);
        window.connect_is_active_notify(|_| DOWN.store(false, Ordering::Relaxed));
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod keys {
    pub(super) fn down() -> bool {
        false
    }
}
