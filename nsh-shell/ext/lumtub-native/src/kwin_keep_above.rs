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

/// The KWin script that calls `Minimized` on the bus name [service] when a
/// window of process [process] is minimised, for KWin 6 and 5.
#[cfg(any(target_os = "linux", test))]
fn minimize_script(process: u32, service: &str) -> String {
    format!(
        "function minimized(window) {{\n  \
         if (window.pid === {process} && window.minimized) callDBus('{service}', \
         '/io/github/lumtub/Window', 'io.github.lumtub.Window', 'Minimized');\n}}\n\
         if (workspace.windowList) {{\n  \
         const watch = (window) => {{\n    \
         if (window.pid === {process}) window.minimizedChanged.connect(() => minimized(window));\n  }};\n  \
         workspace.windowList().forEach(watch);\n  \
         workspace.windowAdded.connect(watch);\n\
         }} else {{\n  workspace.clientMinimized.connect(minimized);\n}}\n"
    )
}

/// Makes a folder in [base] that only this user can read or write, so no one
/// else can swap a script in it. Its name is random: one left behind, or
/// made by another user, is not in the way.
#[cfg(target_os = "linux")]
fn private_folder(base: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::hash::{BuildHasher, RandomState};
    use std::os::unix::fs::DirBuilderExt;

    let random = RandomState::new().hash_one(std::process::id());
    let folder = base.join(format!("lumtub-kwin-{random:016x}"));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&folder)
        .ok()?;
    Some(folder)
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

    /// Whether a tray that shows the app's icon runs: GNOME has none. True
    /// off Linux.
    pub async fn tray_runs() -> bool {
        #[cfg(target_os = "linux")]
        {
            tokio::task::spawn_blocking(session::tray_runs)
                .await
                .unwrap_or(false)
        }
        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    }

    /// Loads or unloads the script that reports a minimised window.
    pub async fn watch_minimize(on: bool) -> bool {
        #[cfg(target_os = "linux")]
        {
            Self::needed()
                && tokio::task::spawn_blocking(move || session::watch_minimize(on))
                    .await
                    .unwrap_or(false)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = on;
            false
        }
    }

    /// Answers when KWin next reports the window minimised; false at once
    /// where it never will.
    pub async fn minimized() -> bool {
        #[cfg(target_os = "linux")]
        {
            if !Self::needed() {
                return false;
            }
            session::MINIMIZED.notified().await;
            true
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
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
    use nsh_platform_linux::gtk4::glib::prelude::ToVariant;
    use nsh_platform_linux::gtk4::glib::{MainContext, MainLoop, Variant};

    use super::{minimize_script, private_folder, script, script_id};

    /// The one script that watches, whichever Lumtub loaded it last.
    const WATCH: &str = "lumtub-minimize-to-tray";
    /// KWin's reports; one is kept while nobody waits.
    pub(super) static MINIMIZED: tokio::sync::Notify = tokio::sync::Notify::const_new();
    const WINDOW: &str = r#"<node><interface name="io.github.lumtub.Window">
<method name="Minimized"/></interface></node>"#;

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

    pub(super) fn tray_runs() -> bool {
        let Ok(bus) = gio::bus_get_sync(BusType::Session, Cancellable::NONE) else {
            return false;
        };
        bus.call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            Some(&("org.kde.StatusNotifierWatcher",).to_variant()),
            None,
            DBusCallFlags::NONE,
            TIMEOUT_MS,
            Cancellable::NONE,
        )
        .ok()
        .and_then(|answer| answer.child_value(0).get::<bool>())
        .unwrap_or(false)
    }

    /// Takes KWin's calls on a thread of their own, once.
    fn listen(bus: &gio::DBusConnection) {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            let bus = bus.clone();
            let (ready, wait) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let context = MainContext::new();
                let served = context.with_thread_default(|| {
                    let Some(interface) = gio::DBusNodeInfo::for_xml(WINDOW)
                        .ok()
                        .and_then(|node| node.lookup_interface("io.github.lumtub.Window"))
                    else {
                        return;
                    };
                    let registered = bus
                        .register_object("/io/github/lumtub/Window", &interface)
                        .method_call(|_, _, _, _, _, _, invocation| {
                            MINIMIZED.notify_one();
                            invocation.return_value(None);
                        })
                        .build();
                    let _ = ready.send(());
                    if registered.is_ok() {
                        MainLoop::new(Some(&context), false).run();
                    }
                });
                if let Err(err) = served {
                    crate::app_debug!("minimize watch: {err}");
                }
            });
            let _ = wait.recv_timeout(std::time::Duration::from_secs(1));
        });
    }

    pub(super) fn watch_minimize(on: bool) -> bool {
        let Ok(bus) = gio::bus_get_sync(BusType::Session, Cancellable::NONE) else {
            return false;
        };
        unload(&bus, WATCH);
        if !on {
            return true;
        }
        listen(&bus);
        let Some(service) = bus.unique_name() else {
            return false;
        };
        load(&bus, WATCH, &minimize_script(std::process::id(), &service))
    }

    fn unload(bus: &gio::DBusConnection, name: &str) {
        call(
            bus,
            "/Scripting",
            "org.kde.kwin.Scripting.unloadScript",
            Some((name,).to_variant()),
        );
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
        let ran = load(&bus, &name, &script(process, above));
        unload(&bus, &name);
        ran
    }

    /// Writes [text] as the script [name] and runs it.
    fn load(bus: &gio::DBusConnection, name: &str, text: &str) -> bool {
        let Some(folder) = private_folder(&std::env::temp_dir()) else {
            return false;
        };
        let file = folder.join("script.js");
        let ran = std::fs::write(&file, text).is_ok() && {
            let loaded = call(
                bus,
                "/Scripting",
                "org.kde.kwin.Scripting.loadScript",
                Some((file.to_string_lossy().as_ref(), name).to_variant()),
            );
            let id = loaded
                .and_then(|answer| answer.child_value(0).get::<i32>())
                .and_then(script_id);
            id.is_some_and(|id| {
                call(
                    bus,
                    &format!("/Scripting/Script{id}"),
                    "org.kde.kwin.Script.run",
                    None,
                )
                .or_else(|| call(bus, &format!("/{id}"), "org.kde.kwin.Script.run", None))
                .is_some()
            })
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
    fn the_watch_script_calls_back_for_this_process() {
        let text = minimize_script(42, ":1.7");
        assert!(text.contains("window.pid === 42 && window.minimized"));
        assert!(text.contains("callDBus(':1.7', '/io/github/lumtub/Window'"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_left_behind_is_not_in_the_way() {
        use std::os::unix::fs::PermissionsExt;

        let base = std::env::temp_dir();
        let first = private_folder(&base).unwrap();
        let second = private_folder(&base).unwrap();
        assert_ne!(first, second);
        let mode = std::fs::metadata(&second).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
        std::fs::remove_dir(first).unwrap();
        std::fs::remove_dir(second).unwrap();
    }

    #[test]
    fn a_failed_load_has_no_script_number() {
        assert_eq!(script_id(3), Some(3));
        assert_eq!(script_id(-1), None);
    }
}
