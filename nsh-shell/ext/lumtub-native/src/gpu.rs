//! 显卡 (`gpuPreference`, Windows): the graphics card the app draws and
//! decodes on from its next start, as Windows' Graphics settings keep it
//! per program (HKCU\Software\Microsoft\DirectX\UserGpuPreferences).

use nsh_core::prelude::*;
use nsh_core::storage::Storage;

/// The choices: as Windows decides, integrated, dedicated.
const CHOICES: [&str; 3] = ["system", "low-power", "high-performance"];

/// The registry value for [choice], none for `system`.
fn value_of(choice: &str) -> Option<&'static str> {
    match choice {
        "low-power" => Some("GpuPreference=1;"),
        "high-performance" => Some("GpuPreference=2;"),
        _ => None,
    }
}

/// The choice a registry value holds.
fn choice_of(value: &str) -> &'static str {
    match value
        .split(';')
        .find_map(|part| part.strip_prefix("GpuPreference="))
    {
        Some("1") => CHOICES[1],
        Some("2") => CHOICES[2],
        _ => CHOICES[0],
    }
}

#[cfg(windows)]
mod registry {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW,
    };

    const KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn program() -> Option<Vec<u16>> {
        Some(wide(std::env::current_exe().ok()?.to_str()?))
    }

    pub(super) fn read() -> String {
        let (Some(name), key) = (program(), wide(KEY)) else {
            return String::new();
        };
        let mut buffer = [0u16; 128];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the strings end in 0 and `size` is the buffer's size in bytes.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if read != ERROR_SUCCESS {
            return String::new();
        }
        let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..length])
    }

    pub(super) fn write(value: Option<&str>) -> bool {
        let (Some(name), key) = (program(), wide(KEY)) else {
            return false;
        };
        let mut opened: HKEY = std::ptr::null_mut();
        // SAFETY: the key name ends in 0; `opened` is closed below.
        let created = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut opened,
                std::ptr::null_mut(),
            )
        };
        if created != ERROR_SUCCESS {
            return false;
        }
        let done = match value {
            Some(value) => {
                let data = wide(value);
                // SAFETY: `data` is a 0-ended UTF-16 string of the length given in bytes.
                unsafe {
                    RegSetValueExW(
                        opened,
                        name.as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr().cast(),
                        (data.len() * 2) as u32,
                    )
                }
            }
            // SAFETY: the value name ends in 0.
            None => match unsafe { RegDeleteValueW(opened, name.as_ptr()) } {
                windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                other => other,
            },
        };
        // SAFETY: `opened` was opened above.
        unsafe { RegCloseKey(opened) };
        done == ERROR_SUCCESS
    }
}

#[cfg(not(windows))]
mod registry {
    pub(super) fn read() -> String {
        String::new()
    }

    pub(super) fn write(_value: Option<&str>) -> bool {
        false
    }
}

/// The graphics card the app uses from its next start (Windows).
#[module]
pub struct GraphicsCard;

#[module]
impl GraphicsCard {
    /// `system`, `low-power` or `high-performance`.
    pub fn preference() -> String {
        choice_of(&registry::read()).to_owned()
    }

    /// Uses [choice] from the next start; false, and nothing changed, when
    /// it is not offered or Windows refused it (elsewhere always).
    pub fn set(choice: String) -> bool {
        CHOICES.contains(&choice.as_str()) && registry::write(value_of(&choice))
    }

    /// The card chosen in the app before this one (`config\gpu.txt`), once;
    /// a choice Windows holds already stays. Not a plain function: the
    /// storage is only there for a task of the engine's.
    pub async fn adopt() {
        const MARK: &str = "gpuAdopted";
        if Storage::get_item(MARK).is_some() {
            return;
        }
        let kept = crate::ytdlp::app_root()
            .and_then(|root| std::fs::read_to_string(root.join("config").join("gpu.txt")).ok());
        if let Some(choice) = kept
            && registry::read().is_empty()
        {
            Self::set(choice.trim().to_owned());
        }
        if Storage::set_item(MARK, "1").is_err() {
            crate::app_warn!("could not mark the graphics card as brought over");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_value_reads_back_as_the_choice() {
        for choice in CHOICES {
            assert_eq!(choice_of(value_of(choice).unwrap_or("")), choice);
        }
        assert_eq!(
            choice_of("SwapEffectUpgradeEnable=1;GpuPreference=2;"),
            "high-performance"
        );
        assert!(!GraphicsCard::set("fastest".into()));
    }
}
