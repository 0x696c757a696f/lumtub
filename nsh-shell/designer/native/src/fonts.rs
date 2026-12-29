//! The font stacks of the designer's theme: the skin's own faces, which the
//! page registers from the files it was given, then Inter and the system's.
//! The app's choice of font and its language packs (`fonts.rs` there) are
//! settings the designer does not have.

/// The font chosen in Settings: none here.
pub(crate) const AUTO: &str = "auto";
const INTER: &str = "Inter Variable";
const SYSTEM: &str = "system-ui";

/// Downloaded language packs: none here.
#[derive(Debug, Default, Clone)]
pub(crate) struct Downloaded;

/// What a skin says about type (skin.jsonc `text`).
#[derive(Debug, Default, Clone)]
pub(crate) struct SkinFonts {
    pub(crate) font: Option<String>,
    pub(crate) display: Option<String>,
    pub(crate) mono: Option<String>,
}

/// The stack as CSS, each family once; a name that is not a plain family
/// is left out (`fonts.rs` in the app).
fn join(families: &[&str]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for family in families {
        let plain = !family.trim().is_empty() && !family.contains([',', '"', '\'', ';', ']', '[']);
        if plain && !seen.iter().any(|s| s.eq_ignore_ascii_case(family)) {
            seen.push(family);
        }
    }
    seen.join(", ")
}

/// The theme's `font-sans`, `font-display` and `font-mono` for a skin.
pub(crate) fn stacks(
    skin: &SkinFonts,
    _chosen: &str,
    _language: &str,
    _downloaded: &Downloaded,
) -> [(&'static str, String); 3] {
    let sans: Vec<&str> = skin
        .font
        .as_deref()
        .into_iter()
        .chain([INTER, SYSTEM])
        .collect();
    let with = |face: &Option<String>| {
        let stack: Vec<&str> = face
            .as_deref()
            .into_iter()
            .chain(sans.iter().copied())
            .collect();
        join(&stack)
    };
    [
        ("font-sans", join(&sans)),
        ("font-display", with(&skin.display)),
        ("font-mono", with(&skin.mono)),
    ]
}
