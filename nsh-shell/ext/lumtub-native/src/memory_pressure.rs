//! What Lumtub gives back when the whole computer runs short of memory:
//! the pictures kept for scrolling back and most of what the player read
//! ahead (docs/REQUIREMENTS.md, memory). Windows and Linux tell of it here,
//! through a thread asleep until they do; the phones and macOS tell NSH and
//! the players themselves.

use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

static SHORT: AtomicBool = AtomicBool::new(false);

/// Whether memory is short now: the players keep their small cache then.
pub(crate) fn short() -> bool {
    SHORT.load(Ordering::Relaxed)
}

/// Starts to listen; only the first call counts.
pub(crate) fn watch() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let started = std::thread::Builder::new()
            .name("memory pressure".into())
            .spawn(|| {
                if let Err(err) = platform::watch(&told) {
                    crate::app_debug!("memory: the system tells nothing of a shortage: {err}");
                }
            });
        if let Err(err) = started {
            crate::app_warn!("memory: {err}");
        }
    });
}

fn told(short: bool) {
    if SHORT.swap(short, Ordering::Relaxed) == short {
        return;
    }
    if !short {
        crate::app_info!("memory: enough again");
        return;
    }
    let pictures = nsh_core::image::budget().used() >> 20;
    nsh_core::image::loader::loader().clear();
    nsh_core::image::budget().clear();
    crate::memory_trim::release_freed_memory();
    crate::app_info!("memory: the computer is short of it, {pictures} MB of pictures let go");
}

#[cfg(windows)]
mod platform {
    use std::io::{Error, Result};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Memory::{
        CreateMemoryResourceNotification, HighMemoryResourceNotification,
        LowMemoryResourceNotification, MEMORY_RESOURCE_NOTIFICATION_TYPE,
    };
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};

    struct Notice(HANDLE);

    impl Notice {
        fn new(kind: MEMORY_RESOURCE_NOTIFICATION_TYPE) -> Result<Notice> {
            // SAFETY: takes a plain number; the handle is closed in `drop`.
            let handle = unsafe { CreateMemoryResourceNotification(kind) };
            if handle.is_null() {
                return Err(Error::last_os_error());
            }
            Ok(Notice(handle))
        }

        fn wait(&self) -> Result<()> {
            // SAFETY: a live handle.
            if unsafe { WaitForSingleObject(self.0, INFINITE) } != WAIT_OBJECT_0 {
                return Err(Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for Notice {
        fn drop(&mut self) {
            // SAFETY: made in `new`.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Each notice stays signalled while its state lasts, so the other one
    /// is waited for next.
    pub(super) fn watch(told: &dyn Fn(bool)) -> Result<()> {
        let low = Notice::new(LowMemoryResourceNotification)?;
        let high = Notice::new(HighMemoryResourceNotification)?;
        loop {
            low.wait()?;
            told(true);
            high.wait()?;
            told(false);
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::File;
    use std::io::{Error, ErrorKind, Result, Write};
    use std::os::fd::AsRawFd;

    /// Tells when programs waited for memory for 0.2 s within 2 s, the
    /// shortest time a program without special rights may ask for.
    const STALLED: &[u8] = b"some 200000 2000000\0";
    /// How long after the last such notice memory counts as enough again.
    const QUIET_MS: i32 = 30_000;

    pub(super) fn watch(told: &dyn Fn(bool)) -> Result<()> {
        let mut pressure = File::options()
            .read(true)
            .write(true)
            .open("/proc/pressure/memory")?;
        pressure.write_all(STALLED)?;
        let mut short = false;
        loop {
            let mut waited = libc::pollfd {
                fd: pressure.as_raw_fd(),
                events: libc::POLLPRI,
                revents: 0,
            };
            // SAFETY: one live descriptor.
            let ready = unsafe { libc::poll(&mut waited, 1, if short { QUIET_MS } else { -1 }) };
            short = match ready {
                0 => false,
                -1 => {
                    let err = Error::last_os_error();
                    if err.kind() == ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(err);
                }
                _ if waited.revents & libc::POLLPRI != 0 => true,
                _ => return Err(Error::other("the kernel stopped telling")),
            };
            told(short);
        }
    }
}
