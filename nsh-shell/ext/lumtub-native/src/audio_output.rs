//! Where the sound goes: the audio output devices libmpv finds, and the
//! one chosen (Settings › Sound › Audio output device, the Flutter app's
//! `audioDevice`).

use nsh_core::prelude::*;
use serde_json::Value;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

/// The longest device name kept (`PlayerSettings.audioDevice`).
const NAME_MAX: usize = 200;
/// How long a device list is used again before libmpv is asked anew:
/// asking starts an audio system, which takes up to a second.
const LIST_KEPT: Duration = Duration::from_secs(60);
/// How much of libmpv's device list is read.
const LIST_MAX: usize = 64 * 1024;

/// An audio output device as libmpv names it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AudioDevice {
    /// mpv's `audio-device` value, such as `wasapi/{…}` or `pulse/…`;
    /// `auto` for the system's default.
    pub name: String,
    /// What the system calls it.
    pub description: String,
}

/// Whether [name] may be handed to libmpv as `audio-device`.
fn usable(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME_MAX && !name.contains(['\r', '\n', '\0'])
}

/// The devices in libmpv's `audio-device-list` [json].
fn read_list(json: &str) -> Vec<AudioDevice> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?;
            usable(name).then(|| AudioDevice {
                name: name.to_owned(),
                description: item
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or(name)
                    .chars()
                    .take(NAME_MAX)
                    .collect(),
            })
        })
        .collect()
}

fn kept() -> &'static RwLock<String> {
    static KEPT: OnceLock<RwLock<String>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new("auto".into()))
}

/// The device chosen, `auto` for the system's default.
pub(crate) fn device() -> String {
    kept().read().expect("lock poisoned by a panic").clone()
}

/// The audio output, handed over from the settings page.
#[module]
pub struct AudioOutput;

#[module]
impl AudioOutput {
    /// The devices libmpv can play to, the system's default first; empty
    /// when libmpv is missing. Asks a libmpv made for the purpose, without
    /// any video, at most once a minute.
    pub async fn devices() -> Vec<AudioDevice> {
        static LAST: Mutex<Option<(Instant, Vec<AudioDevice>)>> = Mutex::new(None);
        if let Some((when, list)) = &*LAST.lock().expect("lock poisoned by a panic")
            && when.elapsed() < LIST_KEPT
        {
            return list.clone();
        }
        let list = tokio::task::spawn_blocking(|| {
            let Some(mpv) = crate::mpv::Mpv::new() else {
                return Vec::new();
            };
            for (name, value) in [
                ("vo", "null"),
                ("config", "no"),
                ("load-scripts", "no"),
                ("terminal", "no"),
                ("idle", "yes"),
            ] {
                mpv.option(name, value);
            }
            #[cfg(target_os = "linux")]
            if let Some(outputs) = crate::engine_options::audio_outputs() {
                mpv.option("ao", outputs);
            }
            let list = if mpv.initialize() {
                mpv.string("audio-device-list", LIST_MAX)
                    .map(|json| read_list(&json))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            mpv.destroy();
            list
        })
        .await
        .unwrap_or_default();
        if !list.is_empty() {
            *LAST.lock().expect("lock poisoned by a panic") = Some((Instant::now(), list.clone()));
        }
        list
    }

    /// Plays to device [name] (`auto` for the system's default), a playing
    /// video at once through the player's `tune` command; false, and
    /// nothing changed, for a name libmpv could not take.
    pub fn set(name: String) -> bool {
        if !usable(&name) {
            return false;
        }
        *kept().write().expect("lock poisoned by a panic") = name;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_read_from_libmpv_list() {
        let list = read_list(
            r#"[{"name":"auto","description":"Autoselect device"},
                {"name":"pulse/alsa_output.usb","description":"USB headset"},
                {"name":"bad\nname","description":"x"},{"description":"none"}]"#,
        );
        assert_eq!(
            list.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            ["auto", "pulse/alsa_output.usb"]
        );
        assert_eq!(list[1].description, "USB headset");
        assert!(read_list("not json").is_empty());
    }

    #[test]
    fn only_usable_names_are_kept() {
        assert!(!AudioOutput::set(String::new()));
        assert!(!AudioOutput::set("a\nb".into()));
        assert!(AudioOutput::set("wasapi/{0.0.0.00000000}".into()));
        assert_eq!(device(), "wasapi/{0.0.0.00000000}");
        assert!(AudioOutput::set("auto".into()));
    }
}
