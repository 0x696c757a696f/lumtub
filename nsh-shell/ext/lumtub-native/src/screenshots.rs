//! Screenshots of the playing video (lib/screenshot.dart): Lumtub in the
//! user's pictures folder, each named after the video, the time in it and
//! when it was taken. libmpv writes the file (the player's `screenshot`
//! command); this names it and shows it in its folder.

use nsh_core::prelude::*;
use std::path::Path;

/// The longest part of the title a name keeps, in characters.
const MAX_TITLE: usize = 40;
/// The largest screenshot put on the clipboard, in bytes.
const MAX_IMAGE: u64 = 32 * 1024 * 1024;

/// 截图.
#[module]
pub struct Screenshots;

#[module]
impl Screenshots {
    /// Where a screenshot of `title` at `position` seconds taken at
    /// `local_ms` (milliseconds since 1970 in local time) goes; the folder
    /// is made. Empty when there is no pictures folder.
    pub fn path(title: String, position: f64, local_ms: f64) -> String {
        // Android has no user folders to ask for; its pictures are here.
        let android = cfg!(target_os = "android").then(|| "/storage/emulated/0/Pictures".into());
        let Some(pictures) = crate::downloads::user_folder("PICTURES", "Pictures").or(android)
        else {
            return String::new();
        };
        let folder = Path::new(&pictures).join("Lumtub");
        if std::fs::create_dir_all(&folder).is_err() {
            return String::new();
        }
        folder
            .join(name(&title, position, local_ms))
            .to_string_lossy()
            .into_owned()
    }

    /// Screenshot `path` as a `data:` URL for the clipboard
    /// (`Clipboard.writeImage`); empty while it is not written yet, or when
    /// it is not a screenshot or larger than [MAX_IMAGE].
    pub fn image(path: String) -> String {
        let path = Path::new(&path);
        let ours = path.extension().is_some_and(|e| e == "png")
            && path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|f| f == "Lumtub");
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if !ours || size == 0 || size > MAX_IMAGE {
            return String::new();
        }
        std::fs::read(path)
            .map(|bytes| format!("data:image/png;base64,{}", crate::search::base64(&bytes)))
            .unwrap_or_default()
    }

    /// Shows screenshot `path` in its folder.
    pub fn reveal(path: String) -> bool {
        let folder = Path::new(&path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        crate::downloads::reveal(Some(&path), &folder)
    }
}

/// `title_HH-MM-SS_YYYYMMDD-HHMMSS.png` (`screenshotName`): the title cut to
/// [MAX_TITLE] characters, cleaned of what Windows does not allow in names
/// and of leading dots.
fn name(title: &str, position: f64, local_ms: f64) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let visible = clean.trim_start_matches(['.', ' ']);
    let short: String = visible.chars().take(MAX_TITLE).collect();
    let short = short.trim();
    let at = if position.is_finite() {
        position.max(0.0) as u64
    } else {
        0
    };
    let time = format!("{:02}-{:02}-{:02}", at / 3600, at / 60 % 60, at % 60);
    let seconds = if local_ms.is_finite() {
        (local_ms / 1000.0).floor() as i64
    } else {
        0
    };
    let (year, month, day) = crate::downloads::civil(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    let stamp = format!(
        "{year}{month:02}{day:02}-{:02}{:02}{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    );
    format!(
        "{}_{time}_{stamp}.png",
        if short.is_empty() { "Lumtub" } else { short }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_as_the_flutter_app_does() {
        // 2026-12-15 21:30:05 local.
        let at = 1_797_370_205_000.0;
        assert_eq!(
            name("a/b: c?", 3725.4, at),
            "a b c_01-02-05_20261215-213005.png"
        );
        assert_eq!(name("..", 0.0, at), "Lumtub_00-00-00_20261215-213005.png");
        assert_eq!(
            name(&"x".repeat(60), 0.0, at).len(),
            40 + "_00-00-00_20261215-213005.png".len()
        );
    }
}
