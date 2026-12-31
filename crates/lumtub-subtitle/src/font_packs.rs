//! The fonts downloaded as data packs where a system lacks them
//! (lib/cjk_font_packs.dart, lib/script_font_packs.dart): Noto Sans JP, KR
//! and TC for a Linux without Noto Sans CJK and for libass on iOS, which
//! draws only in the app's own fonts, and Noto's other scripts for Linux.
//! Windows, macOS and Android have a font for each.

use crate::libass_layout::cjk_form_of;

/// A pack with the face of one language's character forms.
#[derive(Debug, PartialEq, Eq)]
pub struct CjkPack {
    /// The forms it draws, as [cjk_form_of] names them.
    pub form: &'static str,
    pub id: &'static str,
    /// The family inside its font.
    pub family: &'static str,
    /// Its font: one of a single weight, since libass knows a variable font
    /// by its lightest weight's name ("Noto Sans TC Thin") alone and draws
    /// boxes for [CjkPack::family]. Packs before 2.004.1 held those.
    pub file: &'static str,
    /// fontconfig's name of the language.
    pub fontconfig: &'static str,
}

pub const CJK: [CjkPack; 3] = [
    CjkPack {
        form: "ja",
        id: "fonts-noto-sans-jp",
        family: "Noto Sans JP",
        file: "NotoSansJP-Regular.otf",
        fontconfig: "ja",
    },
    CjkPack {
        form: "ko",
        id: "fonts-noto-sans-kr",
        family: "Noto Sans KR",
        file: "NotoSansKR-Regular.otf",
        fontconfig: "ko",
    },
    CjkPack {
        form: "zh-Hant",
        id: "fonts-noto-sans-tc",
        family: "Noto Sans TC",
        file: "NotoSansTC-Regular.otf",
        fontconfig: "zh-tw",
    },
];

/// The pack of the other scripts' fonts, one file each.
pub const SCRIPTS: &str = "fonts-noto-scripts";

/// The pack for text in [language] on [os] (`std::env::consts::OS`); none
/// where the system or the app always has the face: iOS's app carries the
/// Korean one.
pub fn cjk_for(os: &str, language: &str) -> Option<&'static CjkPack> {
    let form = cjk_form_of(language)?;
    match os {
        "linux" => {}
        "ios" if form != "ko" => {}
        _ => return None,
    }
    CJK.iter().find(|pack| pack.form == form)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_is_for_the_systems_without_the_face() {
        let id = |os, language| cjk_for(os, language).map(|pack| pack.id);
        assert_eq!(id("linux", "ja-JP"), Some("fonts-noto-sans-jp"));
        assert_eq!(id("linux", "ko"), Some("fonts-noto-sans-kr"));
        assert_eq!(id("ios", "zh-TW"), Some("fonts-noto-sans-tc"));
        assert_eq!(id("ios", "ko"), None);
        assert_eq!(id("linux", "zh-Hans"), None);
        assert_eq!(id("windows", "ja"), None);
        assert_eq!(id("android", "ja"), None);
    }
}
