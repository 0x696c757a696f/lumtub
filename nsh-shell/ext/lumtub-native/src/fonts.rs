//! The font stacks the theme names (`font-sans`, `font-display`,
//! `font-mono`), chosen as lib/appearance_settings.dart and lib/ui/theme.dart
//! choose the Flutter app's: Inter for Latin, Cyrillic and Greek, then the
//! bundled Chinese face, except in Japanese, Korean and traditional Chinese,
//! where the system picks a face with that language's character forms (the
//! app sets its locale, `setLocale`) or a downloaded pack does; the blank
//! face draws invisible characters as nothing, and the system's fonts come
//! last. The families are the names the fonts' files carry, which the
//! bundler registers them under (`App.tsx` imports them).

/// assets/fonts/InterVariable.ttf.
pub(crate) const INTER: &str = "Inter Variable";
/// assets/fonts/NotoSansSC-Regular.ttf, the Flutter app's `Noto Sans CJK SC`.
pub(crate) const BUNDLED: &str = "Noto Sans SC";
/// assets/fonts/LumtubQuotes-Regular.ttf: proportional curly quotes, put
/// before the bundled face, which draws them full width.
pub(crate) const QUOTES: &str = "Lumtub Quotes";
/// assets/fonts/LumtubBlank-Regular.ttf.
pub(crate) const BLANK: &str = "Lumtub Blank";
/// The system's fonts, after every bundled one.
const SYSTEM: &str = "system-ui";

/// The font chosen in Settings (`AppearanceSettings.fontFamily`).
pub(crate) const AUTO: &str = "auto";
/// The Flutter app's name of the bundled face, as Settings stores it.
const BUNDLED_SETTING: &str = "Noto Sans CJK SC";
/// The Flutter app's name of Inter, as Settings stores it.
const INTER_SETTING: &str = "Inter";
/// Settings' "System default".
const SYSTEM_SETTING: &str = "system";

/// Japanese (`ja`), Korean (`ko`) or traditional Chinese (`zh-Hant`) for a
/// language tag in one of them (as YouTube or mpv write it), whose Han
/// characters are drawn differently from simplified Chinese; `None` for any
/// other language (lib/appearance_settings.dart `cjkFormOf`).
pub(crate) fn cjk_form_of(language: &str) -> Option<&'static str> {
    let tag = language.to_ascii_lowercase().replace('_', "-");
    if tag == "ja" || tag == "jpn" || tag.starts_with("ja-") {
        return Some("ja");
    }
    if tag == "ko" || tag == "kor" || tag.starts_with("ko-") {
        return Some("ko");
    }
    let traditional = ["zh-hant", "zh-tw", "zh-hk", "zh-mo"].iter().any(|prefix| {
        tag.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    });
    if traditional || tag == "yue" || tag.starts_with("yue-") {
        return Some("zh-Hant");
    }
    None
}

/// Downloaded faces the stacks include: the Japanese, Korean or traditional
/// Chinese pack for a system without such a face, by [`cjk_form_of`], and
/// packs for scripts the system has no font for.
#[derive(Debug, Default, Clone)]
pub(crate) struct Downloaded {
    pub(crate) cjk: Vec<(String, String)>,
    pub(crate) scripts: Vec<String>,
}

impl Downloaded {
    fn cjk(&self, form: &str) -> Option<&str> {
        self.cjk
            .iter()
            .find(|(f, _)| f == form)
            .map(|(_, family)| family.as_str())
    }
}

/// The fonts after `family` for characters it lacks, before the system's
/// (lib/appearance_settings.dart `fontFallback`).
fn fallback(family: Option<&str>, language: &str, downloaded: &Downloaded) -> Vec<String> {
    let mut out = Vec::new();
    match cjk_form_of(language) {
        Some(form) if family != Some(BUNDLED) => {
            out.extend(downloaded.cjk(form).map(str::to_owned));
        }
        _ => out.push(BUNDLED.to_owned()),
    }
    out.extend(downloaded.scripts.iter().cloned());
    out.push(BLANK.to_owned());
    out
}

/// One stack as a theme font: families in order, comma separated, each
/// once. A name a list cannot hold (one with a comma, quote or
/// semicolon, from a skin) is left out.
fn join(families: &[String]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for family in families {
        let plain = !family.trim().is_empty() && !family.contains([',', '"', '\'', ';', ']', '[']);
        if plain && !seen.iter().any(|s| s.eq_ignore_ascii_case(family)) {
            seen.push(family);
        }
    }
    seen.join(", ")
}

/// What a skin says about type (skin.jsonc `text`).
#[derive(Debug, Default, Clone)]
pub(crate) struct SkinFonts {
    /// The face for all text (`text.font`), over the one chosen in Settings.
    pub(crate) font: Option<String>,
    /// Headings and the app name (`text.displayFont`).
    pub(crate) display: Option<String>,
    /// Numbers: times, durations, the status bar (`text.monoFont`).
    pub(crate) mono: Option<String>,
}

/// Apple's face for the CJK form `language` reads.
fn apple_cjk(language: &str) -> &'static str {
    match cjk_form_of(language) {
        Some("zh-Hant") => "PingFang TC",
        Some("ja") => "Hiragino Sans",
        Some("ko") => "Apple SD Gothic Neo",
        _ => "PingFang SC",
    }
}

/// The theme's `font-sans`, `font-display` and `font-mono` for a skin, the
/// font chosen in Settings and the interface language (lib/ui/theme.dart).
pub(crate) fn stacks(
    skin: &SkinFonts,
    chosen: &str,
    language: &str,
    downloaded: &Downloaded,
) -> [(&'static str, String); 3] {
    let chosen = match chosen {
        AUTO | INTER_SETTING => Some(INTER.to_owned()),
        BUNDLED_SETTING => Some(BUNDLED.to_owned()),
        SYSTEM_SETTING | "" => None,
        other => Some(other.to_owned()),
    };
    let family = skin.font.clone().or(chosen);
    let mut rest: Vec<String> = Vec::new();
    if skin.font.is_some() {
        rest.push(INTER.to_owned());
    }
    rest.extend(fallback(family.as_deref(), language, downloaded));
    rest.push(SYSTEM.to_owned());

    let mut sans = Vec::new();
    match family.as_deref() {
        Some(BUNDLED) => {
            sans.push(QUOTES.to_owned());
            sans.push(BUNDLED.to_owned());
        }
        Some(f) => sans.push(f.to_owned()),
        None => {}
    }
    sans.extend(rest.iter().cloned());
    let with = |face: &Option<String>| {
        let mut stack: Vec<String> = face.iter().cloned().collect();
        stack.extend(sans.iter().cloned());
        // Apple's cascade gives the characters a one-weight face lacks in
        // that face's weight, so a bold heading's CJK came out regular: its
        // family is named, to be asked for in the text's weight.
        if face.is_some() {
            let at = stack.iter().position(|f| f == BLANK).unwrap_or(stack.len());
            stack.insert(at, apple_cjk(language).to_owned());
        }
        join(&stack)
    };
    [
        ("font-sans", join(&sans)),
        ("font-display", with(&skin.display)),
        ("font-mono", with(&skin.mono)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sans(skin: &SkinFonts, chosen: &str, language: &str) -> String {
        stacks(skin, chosen, language, &Downloaded::default())[0]
            .1
            .clone()
    }

    #[test]
    fn cjk_forms_are_told_apart() {
        assert_eq!(cjk_form_of("ja"), Some("ja"));
        assert_eq!(cjk_form_of("ko-KR"), Some("ko"));
        assert_eq!(cjk_form_of("zh-Hant"), Some("zh-Hant"));
        assert_eq!(cjk_form_of("zh_TW"), Some("zh-Hant"));
        assert_eq!(cjk_form_of("yue"), Some("zh-Hant"));
        assert_eq!(cjk_form_of("zh-Hans"), None);
        assert_eq!(cjk_form_of("zh-hantx"), None);
        assert_eq!(cjk_form_of("en"), None);
    }

    #[test]
    fn the_default_is_inter_then_the_bundled_chinese_face() {
        let skin = SkinFonts::default();
        assert_eq!(
            sans(&skin, AUTO, "zh-Hans"),
            "Inter Variable, Noto Sans SC, Lumtub Blank, system-ui"
        );
        assert_eq!(sans(&skin, AUTO, "en"), sans(&skin, AUTO, "de"));
    }

    #[test]
    fn japanese_leaves_han_characters_to_the_system() {
        let skin = SkinFonts::default();
        assert_eq!(
            sans(&skin, AUTO, "ja"),
            "Inter Variable, Lumtub Blank, system-ui"
        );
        let downloaded = Downloaded {
            cjk: vec![("ko".into(), "Lumtub Korean".into())],
            scripts: vec!["Lumtub Tibetan".into()],
        };
        assert_eq!(
            stacks(&skin, AUTO, "ko", &downloaded)[0].1,
            "Inter Variable, Lumtub Korean, Lumtub Tibetan, Lumtub Blank, system-ui"
        );
    }

    #[test]
    fn the_bundled_face_comes_with_its_quotes() {
        let skin = SkinFonts::default();
        assert_eq!(
            sans(&skin, BUNDLED_SETTING, "ja"),
            "Lumtub Quotes, Noto Sans SC, Lumtub Blank, system-ui"
        );
        assert_eq!(
            sans(&skin, SYSTEM_SETTING, "en"),
            "Noto Sans SC, Lumtub Blank, system-ui"
        );
    }

    #[test]
    fn a_skin_face_keeps_inter_behind_it() {
        let skin = SkinFonts {
            font: Some("VT323".into()),
            display: Some("Baloo 2".into()),
            mono: Some("Audiowide".into()),
        };
        let [sans, display, mono] = stacks(&skin, AUTO, "en", &Downloaded::default());
        assert_eq!(
            sans.1,
            "VT323, Inter Variable, Noto Sans SC, Lumtub Blank, system-ui"
        );
        assert!(display.1.starts_with("Baloo 2, VT323, Inter Variable"));
        assert!(mono.1.starts_with("Audiowide, VT323"));
        assert!(display.1.contains("PingFang SC, Lumtub Blank"));
        let [_, display, _] = stacks(&skin, AUTO, "zh-Hant", &Downloaded::default());
        assert!(display.1.contains("PingFang TC"));
    }

    #[test]
    fn odd_names_are_left_out() {
        assert_eq!(
            join(&["A, B".into(), "C".into(), "c".into(), " ".into()]),
            "C"
        );
    }
}
