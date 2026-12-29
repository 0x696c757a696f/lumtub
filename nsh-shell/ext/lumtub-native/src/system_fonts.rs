//! The fonts installed on the computer, for the app font and the subtitle
//! font in Settings (lib/ui/pages/settings_subpages.dart `_FontPage`,
//! `WindowsShell.systemFontFamilies`). Read once from the system's font
//! folders; phones have no such list.

use nsh_core::prelude::*;

/// The longest family name listed.
const MAX_NAME: usize = 64;
/// The most families listed.
const MAX_FAMILIES: usize = 4000;

/// Whether a family [name] is one a font setting takes: no list or quote
/// characters (a name goes into mpv's options and a font stack), and not
/// one of the system's hidden faces.
fn listed(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.chars().count() <= MAX_NAME
        && !name.starts_with(['.', '@', '#'])
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, ',' | ';' | '"' | '\'' | '\\' | '{' | '}'))
}

/// [names] without repeats or unlisted ones, A to Z regardless of case.
fn tidy(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = names
        .into_iter()
        .map(|n| n.trim().to_owned())
        .filter(|n| listed(n))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by_key(|n| n.to_lowercase());
    names.truncate(MAX_FAMILIES);
    names
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn read() -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    tidy(
        db.faces()
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone())),
    )
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn read() -> Vec<String> {
    Vec::new()
}

/// The installed fonts.
#[module]
pub struct SystemFonts;

#[module]
impl SystemFonts {
    /// The families of the installed fonts, A to Z; empty where the system
    /// has no list to read (phones). The first call reads the folders and
    /// takes a moment.
    pub async fn installed() -> Vec<String> {
        // Calls that come while the folders are read wait for that read.
        static NAMES: tokio::sync::OnceCell<Vec<String>> = tokio::sync::OnceCell::const_new();
        NAMES
            .get_or_init(|| async {
                lumtub_net::http::runtime()
                    .spawn_blocking(read)
                    .await
                    .unwrap_or_default()
            })
            .await
            .clone()
    }
}

/// Whether libass on Android is given the system font [file]: Noto Sans
/// CJK, Roboto for the letters it lacks, and the plain face of Noto for
/// each other script (lib/android_subtitle_fonts.dart).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn for_subtitles(file: &str) -> bool {
    let Some((name, kind)) = file.rsplit_once('.') else {
        return false;
    };
    if file.starts_with("NotoSansCJK-Regular.tt") {
        return true;
    }
    let plain = name.ends_with("-Regular") || name.ends_with("-VF");
    let family = name.starts_with("Roboto-")
        || name.starts_with("NotoSerifTibetan-")
        || name.starts_with("NotoNaskhArabic-")
        || (name.starts_with("NotoSans") && !name.contains("UI-") && !name.contains("CJK"));
    plain && family && matches!(kind, "ttf" | "otf")
}

/// A folder of links to the system fonts [for_subtitles] takes, made once;
/// none where there is no Noto Sans CJK.
#[cfg(target_os = "android")]
pub(crate) fn subtitle_folder() -> Option<std::path::PathBuf> {
    static MADE: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let folder = std::env::temp_dir().join("Lumtub subtitle fonts");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).ok()?;
        let mut cjk = false;
        for entry in std::fs::read_dir("/system/fonts").ok()?.flatten() {
            let name = entry.file_name();
            let Some(file) = name.to_str().filter(|n| for_subtitles(n)) else {
                continue;
            };
            let link = folder.join(file);
            if std::os::unix::fs::symlink(entry.path(), &link).is_ok() {
                cjk |= file.starts_with("NotoSansCJK");
            }
        }
        cjk.then_some(folder)
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_are_sorted_once_and_odd_names_left_out() {
        let names = tidy(
            [
                "Verdana",
                "arial",
                "Arial",
                ".SF Hidden",
                "A,B",
                "",
                " Georgia ",
            ]
            .map(str::to_owned),
        );
        assert_eq!(names, ["arial", "Georgia", "Verdana"]);
    }

    #[test]
    fn subtitle_fonts_are_the_plain_system_faces() {
        for taken in [
            "NotoSansCJK-Regular.ttc",
            "Roboto-Regular.ttf",
            "NotoSansThai-Regular.ttf",
        ] {
            assert!(for_subtitles(taken), "{taken}");
        }
        for left in [
            "NotoSansThaiUI-Regular.ttf",
            "NotoSansThai-Bold.ttf",
            "DroidSans.ttf",
        ] {
            assert!(!for_subtitles(left), "{left}");
        }
    }

    #[test]
    fn the_arabic_naskh_face_is_taken() {
        assert!(super::for_subtitles("NotoNaskhArabic-Regular.ttf"));
    }
}
