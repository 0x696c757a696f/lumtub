//! The screen kept on while a picture plays (lib/keep_awake.dart):
//! `SetThreadExecutionState` on Windows and the session bus on Linux, asked
//! from the player's event thread; on Android, iOS and macOS the player's
//! controls ask the system ([Controls::awake]).

use crate::player::Controls;

/// One player's hold on the screen, let go when it is dropped.
#[derive(Default)]
pub(crate) struct Screen {
    on: bool,
    #[cfg(target_os = "linux")]
    cookie: Option<(Service, u32)>,
}

impl Screen {
    /// Keeps the screen on [on], or lets it turn off again. [controls] are
    /// the player's, which Android, iOS and macOS go through.
    pub(crate) fn set(&mut self, on: bool, controls: Option<&dyn Controls>) {
        if self.on == on {
            return;
        }
        if cfg!(any(
            target_os = "android",
            target_os = "ios",
            target_os = "macos"
        )) {
            // Asked again once the controls are there.
            let Some(controls) = controls else { return };
            controls.awake(on);
        }
        self.on = on;
        self.hold(on);
    }

    #[cfg(windows)]
    fn hold(&mut self, on: bool) {
        use windows_sys::Win32::System::Power::{
            ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState,
        };
        let display = if on { ES_DISPLAY_REQUIRED } else { 0 };
        // SAFETY: the call takes flags only; it holds for this thread, the
        // player's event thread, where every call comes from.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | display) };
    }

    #[cfg(target_os = "linux")]
    fn hold(&mut self, on: bool) {
        if on {
            self.cookie = inhibit();
        } else if let Some((service, cookie)) = self.cookie.take() {
            service.call(service.release, &(cookie,).to_variant());
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn hold(&mut self, _on: bool) {}
}

impl Drop for Screen {
    fn drop(&mut self) {
        if self.on && cfg!(any(windows, target_os = "linux")) {
            self.hold(false);
        }
    }
}

#[cfg(target_os = "linux")]
use nsh_platform_linux::gtk4::{gio, glib::Variant, glib::prelude::*};

/// A session service that holds off the screen saver.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy)]
struct Service {
    name: &'static str,
    path: &'static str,
    take: &'static str,
    release: &'static str,
}

#[cfg(target_os = "linux")]
impl Service {
    fn call(&self, method: &str, arguments: &Variant) -> Option<Variant> {
        let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
        bus.call_sync(
            Some(self.name),
            self.path,
            self.name,
            method,
            Some(arguments),
            None,
            gio::DBusCallFlags::NONE,
            1000,
            None::<&gio::Cancellable>,
        )
        .ok()
    }
}

/// Asks the screen saver service, else GNOME's session manager, to stay
/// off; none on a desktop with neither.
#[cfg(target_os = "linux")]
fn inhibit() -> Option<(Service, u32)> {
    const SAVER: Service = Service {
        name: "org.freedesktop.ScreenSaver",
        path: "/org/freedesktop/ScreenSaver",
        take: "Inhibit",
        release: "UnInhibit",
    };
    const SESSION: Service = Service {
        name: "org.gnome.SessionManager",
        path: "/org/gnome/SessionManager",
        take: "Inhibit",
        release: "Uninhibit",
    };
    const REASON: &str = "Playing a video";
    // The session manager's flag 8 holds off the idle state.
    [
        (SAVER, ("Lumtub", REASON).to_variant()),
        (SESSION, ("Lumtub", 0u32, REASON, 8u32).to_variant()),
    ]
    .into_iter()
    .find_map(|(service, arguments)| {
        let reply = service.call(service.take, &arguments)?;
        let (cookie,) = reply.get::<(u32,)>()?;
        Some((service, cookie))
    })
}
