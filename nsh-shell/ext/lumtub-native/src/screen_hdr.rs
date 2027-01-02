//! The screen's HDR headroom: how much brighter than standard white it can
//! show, and what it shows now (the Flutter app's `Layer.EdrHeadroom` and
//! `Layer.EdrNow`, and Windows' `DirectOutput::Headroom`). Read where NSH's
//! video output shows HDR as HDR; where a system cannot say, the picture is
//! drawn in standard range and the headroom is 1.
//!
//! The answer is kept: [screen] never blocks the UI thread, and asks again
//! in the background once it is [FRESH] old.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer stands, as the Flutter app reads it again while the
/// decoding status shows.
const FRESH: Duration = Duration::from_secs(3);

/// What the screen can show and shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screen {
    /// The most above standard white it can show; 1 without HDR.
    pub(crate) headroom: f64,
    /// What it shows now; none where the system does not say.
    pub(crate) now: Option<f64>,
}

/// A screen without HDR.
const STANDARD: Screen = Screen {
    headroom: 1.0,
    now: Some(1.0),
};

struct Kept {
    screen: Screen,
    read: Option<Instant>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept {
    screen: STANDARD,
    read: None,
});

/// The screen as last read, standard range before the first answer; asks
/// again in the background when the answer is old.
pub(crate) fn screen() -> Screen {
    let (screen, stale) = {
        let mut kept = KEPT.lock().expect("lock poisoned by a panic");
        let stale = kept.read.is_none_or(|at| at.elapsed() >= FRESH);
        if stale {
            // Asked once until it answers or is old again.
            kept.read = Some(Instant::now());
        }
        (kept.screen, stale)
    };
    if stale {
        refresh();
    }
    screen
}

fn keep(screen: Screen) {
    let mut kept = KEPT.lock().expect("lock poisoned by a panic");
    kept.screen = screen;
    kept.read = Some(Instant::now());
}

/// Reads the screen: now on the main thread, else there a moment later
/// (UIKit and AppKit answer only there).
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(crate) fn refresh() {
    crate::apple_media::on_main(|| {
        if let Some(screen) = apple::read() {
            keep(screen);
        }
    });
}

/// Reads the screen of the app's window, off the calling thread.
#[cfg(windows)]
pub(crate) fn refresh() {
    let spawned = std::thread::Builder::new()
        .name("screen hdr".into())
        .spawn(|| keep(windows_screen::read()));
    if let Err(err) = spawned {
        crate::app_warn!("player: the screen could not be asked about HDR: {err}");
    }
}

/// Asks the display's service, off the calling thread. Android names the
/// kinds of HDR the screen shows, not how bright it gets.
#[cfg(target_os = "android")]
pub(crate) fn refresh() {
    lumtub_net::http::runtime().spawn_blocking(|| {
        keep(if crate::android_output::hdr_kinds().any() {
            Screen {
                headroom: 2.0,
                now: crate::android_output::hdr_ratio(),
            }
        } else {
            STANDARD
        });
    });
}

/// Asks the compositor about the screen the app's window is on.
#[cfg(target_os = "linux")]
pub(crate) fn refresh() {
    nsh_platform_linux::gtk4::glib::idle_add_once(|| {
        let light = crate::linux_hdr::window_light();
        keep(light.map_or(STANDARD, |light| {
            let headroom = light.peak / light.white;
            Screen {
                headroom,
                now: Some(headroom),
            }
        }));
    });
}

/// Asks once after the player is registered, so the first video's formats
/// know the screen and every display's size. Not at once: the app is still
/// starting.
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(crate) fn prime() {
    dispatch2::DispatchQueue::main().exec_async(|| {
        refresh();
        crate::displays::refresh();
    });
}

/// As above; the primary monitor until the window shows.
#[cfg(any(windows, target_os = "android", target_os = "linux"))]
pub(crate) fn prime() {
    refresh();
    #[cfg(not(windows))]
    crate::displays::refresh();
}

/// Notes the app's window, whose monitor is asked. UI thread.
#[cfg(windows)]
pub(crate) fn note_window() {
    windows_screen::note_window();
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
    use objc2::{msg_send, sel};

    use super::Screen;
    use crate::apple_media;

    fn responds(object: &AnyObject, selector: Sel) -> bool {
        // SAFETY: NSObject's documented API.
        let answer: Bool = unsafe { msg_send![object, respondsToSelector: selector] };
        answer.as_bool()
    }

    /// `AVPlayer.eligibleForHDRPlayback` and `UIScreen.main`'s potential
    /// and current EDR headroom. Before iOS 16 only the yes or no is known:
    /// 2 stands for yes. Main thread.
    #[cfg(target_os = "ios")]
    pub(super) fn read() -> Option<Screen> {
        apple_media::frameworks();
        let player: &AnyClass = apple_media::class(c"AVPlayer")?;
        // SAFETY: AVPlayer's documented class property.
        let eligible: Bool = unsafe { msg_send![player, eligibleForHDRPlayback] };
        if !eligible.as_bool() {
            return Some(super::STANDARD);
        }
        let class = apple_media::class(c"UIScreen")?;
        // SAFETY: UIScreen's documented API, on the main thread; the
        // headroom properties (iOS 16) are asked for first.
        unsafe {
            let screen: Retained<AnyObject> = msg_send![class, mainScreen];
            if !responds(&screen, sel!(potentialEDRHeadroom)) {
                return Some(Screen {
                    headroom: 2.0,
                    now: None,
                });
            }
            let headroom: f64 = msg_send![&screen, potentialEDRHeadroom];
            let now: f64 = msg_send![&screen, currentEDRHeadroom];
            Some(Screen {
                headroom,
                now: Some(now),
            })
        }
    }

    /// The most any screen can show, as a window may move there, and what
    /// the main screen (the one with the key window) shows now. Main
    /// thread.
    #[cfg(target_os = "macos")]
    pub(super) fn read() -> Option<Screen> {
        let class: &AnyClass = apple_media::class(c"NSScreen")?;
        // SAFETY: NSScreen's documented API, on the main thread; `screens`
        // is an NSArray of NSScreen, indexed below its count.
        unsafe {
            let screens: Retained<AnyObject> = msg_send![class, screens];
            let count: usize = msg_send![&screens, count];
            let mut headroom = 1.0f64;
            for at in 0..count {
                let screen: Retained<AnyObject> = msg_send![&screens, objectAtIndex: at];
                if responds(
                    &screen,
                    sel!(maximumPotentialExtendedDynamicRangeColorComponentValue),
                ) {
                    let most: f64 = msg_send![
                        &screen,
                        maximumPotentialExtendedDynamicRangeColorComponentValue
                    ];
                    headroom = headroom.max(most);
                }
            }
            let main: Option<Retained<AnyObject>> = msg_send![class, mainScreen];
            let now = main.map(|screen| {
                let now: f64 = msg_send![&screen, maximumExtendedDynamicRangeColorComponentValue];
                now
            });
            Some(Screen { headroom, now })
        }
    }
}

#[cfg(windows)]
mod windows_screen {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
        QueryDisplayConfig,
    };
    use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
    use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
    };
    use windows::core::Interface;

    use super::{STANDARD, Screen};

    /// Windows 10 22H2, the oldest whose HDR composition is settled.
    const FIRST_BUILD: u32 = 19045;
    /// Standard white in nits where Windows does not say.
    const SDR_WHITE: f64 = 80.0;

    /// The app window's handle, 0 before there is one.
    static WINDOW: AtomicUsize = AtomicUsize::new(0);

    pub(super) fn note_window() {
        if let Some(window) = crate::smtc::app_window() {
            WINDOW.store(window.0 as usize, Ordering::Relaxed);
        }
    }

    /// The headroom of the monitor the window is on: its peak over standard
    /// white, with Windows' HDR on for it.
    pub(super) fn read() -> Screen {
        if crate::glass::win::build() < FIRST_BUILD {
            return STANDARD;
        }
        match headroom() {
            Some(headroom) => Screen {
                headroom,
                now: Some(headroom),
            },
            None => STANDARD,
        }
    }

    fn headroom() -> Option<f64> {
        let window = HWND(WINDOW.load(Ordering::Relaxed) as *mut std::ffi::c_void);
        // SAFETY: a window handle or null, both of which the call takes.
        let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY) };
        // SAFETY: plain DXGI calls; every object is owned and released by
        // its wrapper.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut adapter_at = 0;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_at) {
                adapter_at += 1;
                let mut output_at = 0;
                while let Ok(output) = adapter.EnumOutputs(output_at) {
                    output_at += 1;
                    if !output.GetDesc().is_ok_and(|d| d.Monitor == monitor) {
                        continue;
                    }
                    let desc = output.cast::<IDXGIOutput6>().ok()?.GetDesc1().ok()?;
                    if desc.ColorSpace != DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
                        || desc.MaxLuminance <= 0.0
                    {
                        return None;
                    }
                    let mut info = MONITORINFOEXW::default();
                    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
                    let named =
                        GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()).as_bool();
                    let white = if named {
                        sdr_white(&info.szDevice)
                    } else {
                        SDR_WHITE
                    };
                    return Some(f64::from(desc.MaxLuminance) / white);
                }
            }
        }
        None
    }

    /// Windows' standard white level for the display [device] (a GDI name
    /// such as `\\.\DISPLAY1`), in nits.
    fn sdr_white(device: &[u16]) -> f64 {
        let (mut path_count, mut mode_count) = (0, 0);
        // SAFETY: the counts are locals the call writes.
        let sized = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
        };
        if sized != ERROR_SUCCESS {
            return SDR_WHITE;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        // SAFETY: the buffers hold as many entries as the counts given.
        let queried = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if queried != ERROR_SUCCESS {
            return SDR_WHITE;
        }
        for path in paths.iter().take(path_count as usize) {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..Default::default()
            };
            // SAFETY: the header starts a struct of the size and type it
            // names.
            let asked = unsafe { DisplayConfigGetDeviceInfo(&mut source.header) };
            let name = &source.viewGdiDeviceName;
            let until = |s: &[u16]| s.iter().position(|&c| c == 0).unwrap_or(s.len());
            if asked != 0 || name[..until(name)] != device[..until(device)] {
                continue;
            }
            let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                    size: size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                ..Default::default()
            };
            // SAFETY: as above.
            if unsafe { DisplayConfigGetDeviceInfo(&mut white.header) } == 0
                && white.SDRWhiteLevel > 0
            {
                return f64::from(white.SDRWhiteLevel) / 1000.0 * SDR_WHITE;
            }
        }
        SDR_WHITE
    }
}
