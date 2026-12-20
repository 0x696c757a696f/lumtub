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
                lumtub_core::http::runtime()
                    .spawn_blocking(read)
                    .await
                    .unwrap_or_default()
            })
            .await
            .clone()
    }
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
}
