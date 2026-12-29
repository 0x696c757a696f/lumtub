//! Keeping Lumtub's window above the others on KDE Plasma under Wayland,
//! where a program cannot do it itself (lib/kwin_keep_above.dart): a short
//! KWin script, loaded over D-Bus, sets `keepAbove` on the windows of this
//! process. Where the window is drawn through X11 or the desktop is not
//! KDE, NSH's own window level does it.

use nsh_core::prelude::*;

/// Whether this is a KDE Plasma desktop.
fn kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktop| desktop.to_uppercase().split(':').any(|name| name == "KDE"))
}

/// Whether the window is drawn through Wayland itself (`AppWindow.onWayland`).
pub(crate) fn on_wayland() -> bool {
    crate::x11_mode::wayland_desktop()
        && !std::env::var("LUMTUB_X11").is_ok_and(|x11| x11 == "1")
        && !std::env::var("GDK_BACKEND").is_ok_and(|backend| backend.starts_with("x11"))
}

/// The KWin script that sets `keepAbove` to [above] on the windows of
/// process [process], for KWin 6 (`windowList`) and 5 (`clientList`).
#[cfg(any(target_os = "linux", test))]
fn script(process: u32, above: bool) -> String {
    format!(
        "const windows = workspace.windowList ? workspace.windowList() : workspace.clientList();\n\
         for (const window of windows) {{\n  \
         if (window.pid === {process}) window.keepAbove = {above};\n}}\n"
    )
}

/// The script number in `loadScript`'s answer.
#[cfg(any(target_os = "linux", test))]
fn script_id(answer: i32) -> Option<u32> {
    u32::try_from(answer).ok()
}

/// Keeps the window above the others on KDE under Wayland.
#[module]
pub struct KeepAbove;

#[module]
impl KeepAbove {
    /// Whether this desktop needs the KWin script: KDE Plasma under Wayland.
    pub fn needed() -> bool {
        cfg!(target_os = "linux") && kde() && on_wayland()
    }

    /// Keeps the window above the others, or lets it go; false when KWin
    /// could not be asked.
    pub async fn set(above: bool) -> bool {
        Self::needed() && ask(above).await
    }
}

#[cfg(target_os = "linux")]
async fn ask(above: bool) -> bool {
    tokio::task::spawn_blocking(move || session::run(above))
        .await
        .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
async fn ask(_above: bool) -> bool {
    false
}

#[cfg(target_os = "linux")]
mod session {
    use std::sync::atomic::{AtomicU32, Ordering};

    use nsh_platform_linux::gtk4::gio::{self, BusType, Cancellable, DBusCallFlags};
    use nsh_platform_linux::gtk4::glib::Variant;
    use nsh_platform_linux::gtk4::glib::prelude::ToVariant;

    use super::{script, script_id};

    const TIMEOUT_MS: i32 = 3000;
    static SERIAL: AtomicU32 = AtomicU32::new(0);

    fn call(
        bus: &gio::DBusConnection,
        path: &str,
        method: &str,
        arguments: Option<Variant>,
    ) -> Option<Variant> {
        let (interface, name) = method.rsplit_once('.')?;
        bus.call_sync(
            Some("org.kde.KWin"),
            path,
            interface,
            name,
            arguments.as_ref(),
            None,
            DBusCallFlags::NONE,
            TIMEOUT_MS,
            Cancellable::NONE,
        )
        .ok()
    }

    /// Loads, runs and unloads the script; blocks on KWin for a moment.
    pub(super) fn run(above: bool) -> bool {
        let Ok(bus) = gio::bus_get_sync(BusType::Session, Cancellable::NONE) else {
            return false;
        };
        let process = std::process::id();
        let name = format!(
            "lumtub-keep-above-{process}-{}",
            SERIAL.fetch_add(1, Ordering::Relaxed)
        );
        // A folder only this user can read or write, so no one else can swap
        // the script before KWin reads it.
        let folder = std::env::temp_dir().join(format!("lumtub-kwin-{name}"));
        let made = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&folder)
        };
        if made.is_err() {
            return false;
        }
        let file = folder.join("keep-above.js");
        let ran = std::fs::write(&file, script(process, above)).is_ok() && {
            let loaded = call(
                &bus,
                "/Scripting",
                "org.kde.kwin.Scripting.loadScript",
                Some((file.to_string_lossy().as_ref(), name.as_str()).to_variant()),
            );
            let id = loaded
                .and_then(|answer| answer.child_value(0).get::<i32>())
                .and_then(script_id);
            let ran = id.is_some_and(|id| {
                call(
                    &bus,
                    &format!("/Scripting/Script{id}"),
                    "org.kde.kwin.Script.run",
                    None,
                )
                .or_else(|| call(&bus, &format!("/{id}"), "org.kde.kwin.Script.run", None))
                .is_some()
            });
            call(
                &bus,
                "/Scripting",
                "org.kde.kwin.Scripting.unloadScript",
                Some((name.as_str(),).to_variant()),
            );
            ran
        };
        let _ = std::fs::remove_dir_all(&folder);
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_sets_keep_above_on_this_process_windows() {
        let text = script(42, true);
        assert!(text.contains("window.pid === 42"));
        assert!(text.contains("window.keepAbove = true;"));
        assert!(
            text.contains("workspace.windowList ? workspace.windowList() : workspace.clientList()")
        );
        assert!(script(7, false).contains("keepAbove = false;"));
    }

    #[test]
    fn a_failed_load_has_no_script_number() {
        assert_eq!(script_id(3), Some(3));
        assert_eq!(script_id(-1), None);
    }
}
