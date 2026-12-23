//! Window transparency (docs/specs/window-glass.md): the desktop seen through the
//! window. NSH makes the window see-through (`transparent`) and gives
//! Windows 11 22H2 and macOS their system blur (`backdrop`); Windows 10
//! 1803 and later blur here, with the accent policy the Flutter app's
//! runner uses (windows/runner/window_frame.cpp `SetAccent`), frosted with
//! the skin's page colour as that system's own acrylic is.

use nsh_core::prelude::*;

/// What the window shows of the desktop: what `Glass.apply` answers.
#[derive(Debug, Clone, JsObject)]
pub struct GlassState {
    /// The desktop shows through.
    pub shown: bool,
    /// What lies behind is blurred.
    pub blurred: bool,
    /// How: "backdrop" (the system's material, set on the window),
    /// "acrylic" or "blur" (the accent policy), "clear" or "none".
    pub system: String,
}

/// Windows 11 22H2 and later draw an acrylic backdrop of their own.
#[cfg(windows)]
const SYSTEM_BACKDROP_BUILD: u32 = 22621;
/// Windows 10 1803 and later blur with acrylic through the accent policy.
#[cfg(windows)]
const ACCENT_ACRYLIC_BUILD: u32 = 17134;

#[cfg(windows)]
pub(crate) mod win {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::w;

    /// The Windows build, from `RtlGetVersion` (`GetVersionEx` lies to apps
    /// without a manifest that names the newer systems).
    pub(crate) fn build() -> u32 {
        #[repr(C)]
        struct Version {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            service_pack: [u16; 128],
        }
        type RtlGetVersion = unsafe extern "system" fn(*mut Version) -> i32;
        let mut info = Version {
            size: size_of::<Version>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: ntdll is always loaded; the pointer is checked and has
        // RtlGetVersion's signature; `info` lives for the call.
        unsafe {
            let ntdll = GetModuleHandleW(w!("ntdll.dll"));
            let Some(get) = GetProcAddress(ntdll, c"RtlGetVersion".as_ptr().cast()) else {
                return 0;
            };
            let get: RtlGetVersion = std::mem::transmute(get);
            if get(&mut info) == 0 { info.build } else { 0 }
        }
    }

    /// Settings › Personalisation › Colours › Transparency effects: with
    /// them off, Windows draws its blur as a solid colour.
    pub(super) fn transparency_effects() -> bool {
        let mut value: u32 = 1;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: the out pointers are to locals of the sizes given.
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("EnableTransparency"),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut value).cast::<c_void>(),
                &mut size,
            );
        }
        value != 0
    }

    /// The undocumented accent policy the taskbar uses: [state] 0 none,
    /// 2 clear, 3 blur, 4 acrylic; [frost] is 0xAARRGGBB laid over the
    /// blur.
    pub(super) fn set_accent(window: HWND, state: i32, frost: u32) {
        #[repr(C)]
        struct AccentPolicy {
            state: i32,
            flags: i32,
            gradient: u32,
            animation: i32,
        }
        #[repr(C)]
        struct CompositionData {
            attribute: i32,
            data: *mut c_void,
            size: usize,
        }
        type SetComposition = unsafe extern "system" fn(HWND, *mut CompositionData) -> i32;
        // The policy wants 0xAABBGGRR.
        let abgr = (frost & 0xff00_ff00) | ((frost & 0xff) << 16) | ((frost >> 16) & 0xff);
        let mut accent = AccentPolicy {
            state,
            flags: if state == 0 { 0 } else { 2 },
            gradient: if state == 2 { 0 } else { abgr },
            animation: 0,
        };
        let mut data = CompositionData {
            attribute: 19, // WCA_ACCENT_POLICY
            data: (&raw mut accent).cast(),
            size: size_of::<AccentPolicy>(),
        };
        // SAFETY: user32 is loaded in every GUI process; the pointer is
        // checked and has the function's signature; `data` and `accent`
        // live for the call.
        unsafe {
            let user32 = GetModuleHandleW(w!("user32.dll"));
            let Some(set) =
                GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast())
            else {
                return;
            };
            let set: SetComposition = std::mem::transmute(set);
            set(window, &mut data);
        }
    }
}

/// The desktop seen through the window.
#[module]
pub struct Glass;

#[module]
impl Glass {
    /// Lets the desktop through the app's window (`on`), blurred when
    /// `blur` and the system can, frosted with `tint` (0xAARRGGBB, the
    /// skin's page colour at the glass's alpha) where the system lays a
    /// colour over its blur (Windows 10). The app sets the window's
    /// `transparent` and, where this answers "backdrop", its `backdrop`.
    pub fn apply(on: bool, blur: bool, tint: f64) -> GlassState {
        #[cfg(windows)]
        {
            let build = win::build();
            let blurred = on && blur && win::transparency_effects();
            if let Some(window) = crate::smtc::app_window() {
                let hwnd = window.0;
                if build >= SYSTEM_BACKDROP_BUILD || !blurred {
                    win::set_accent(hwnd, 0, 0);
                } else {
                    let state = if build >= ACCENT_ACRYLIC_BUILD { 4 } else { 3 };
                    win::set_accent(hwnd, state, tint.clamp(0.0, f64::from(u32::MAX)) as u32);
                }
            }
            let system = match (on, blurred) {
                (false, _) => "none",
                (true, false) => "clear",
                _ if build >= SYSTEM_BACKDROP_BUILD => "backdrop",
                _ if build >= ACCENT_ACRYLIC_BUILD => "acrylic",
                _ => "blur",
            };
            GlassState {
                shown: on,
                blurred,
                system: system.to_owned(),
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = tint;
            GlassState {
                shown: on,
                blurred: on && blur,
                system: if on && blur {
                    "backdrop"
                } else if on {
                    "clear"
                } else {
                    "none"
                }
                .to_owned(),
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (blur, tint);
            GlassState {
                shown: on,
                blurred: false,
                system: if on { "clear" } else { "none" }.to_owned(),
            }
        }
    }
}
