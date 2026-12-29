//! The languages the interface can be shown in (lib/l10n/l10n.dart
//! `AppLanguage`): each one's own name, and which one "Follow system"
//! means for the system's locale. The translations themselves are
//! assets/l10n/<tag>.json, packed by tools/l10n.py and read by the TSX
//! side (`src/app/l10n.ts`), which looks strings up where they are shown.

use std::sync::Mutex;

use nsh_core::prelude::*;

/// The longest packed translation unpacked, in bytes; the largest is under
/// 1 MiB.
const MAX_UNPACKED: u64 = 8 * 1024 * 1024;

/// Simplified Chinese, offered first.
const ZH_HANS: &str = "zh-Hans";
/// The source language of every string.
const EN: &str = "en";
/// The most tags named in one call; a subtitle list is a few hundred.
const MAX_NAMED: usize = 400;
/// "Follow system", as Settings stores it.
const SYSTEM: &str = "system";

/// Each language's own name, the same in every language.
const NATIVE_NAMES: &[(&str, &str)] = &[
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("en", "English"),
    ("ar", "العربية"),
    ("bn", "বাংলা"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("es", "Español"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hu", "Magyar"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ms", "Bahasa Melayu"),
    ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("vi", "Tiếng Việt"),
    ("ti", "ትግርኛ"),
    ("tk", "Türkmençe"),
    ("ur", "اردو"),
    ("my", "မြန်မာ"),
    ("eo", "Esperanto"),
    ("la", "Latina"),
    ("zh-HK", "中文（香港）"),
    ("af", "Afrikaans"),
    ("sq", "Shqip"),
    ("am", "አማርኛ"),
    ("hy", "Հայերեն"),
    ("az", "Azərbaycan"),
    ("eu", "Euskara"),
    ("be", "Беларуская"),
    ("bg", "Български"),
    ("km", "ខ្មែរ"),
    ("et", "Eesti"),
    ("fil", "Filipino"),
    ("gl", "Galego"),
    ("ka", "ქართული"),
    ("gu", "ગુજરાતી"),
    ("is", "Íslenska"),
    ("jv", "Basa Jawa"),
    ("kn", "ಕನ್ನಡ"),
    ("lo", "ລາວ"),
    ("lv", "Latviešu"),
    ("lt", "Lietuvių"),
    ("mk", "Македонски"),
    ("ml", "മലയാളം"),
    ("mr", "मराठी"),
    ("mn", "Монгол"),
    ("ne", "नेपाली"),
    ("pa", "ਪੰਜਾਬੀ"),
    ("si", "සිංහල"),
    ("sk", "Slovenčina"),
    ("su", "Basa Sunda"),
    ("sw", "Kiswahili"),
    ("ta", "தமிழ்"),
    ("te", "తెలుగు"),
    ("uz", "Oʻzbek"),
    ("zu", "isiZulu"),
    ("sr", "Српски"),
    ("sr-Latn", "Srpski (latinica)"),
    ("hr", "Hrvatski"),
    ("sl", "Slovenščina"),
    ("bs", "Bosanski"),
    ("ca", "Català"),
    ("kk", "Қазақ"),
    ("ky", "Кыргызча"),
    ("as", "অসমীয়া"),
    ("or", "ଓଡ଼ିଆ"),
];

/// A language in the picker.
#[derive(Debug, Clone, JsObject)]
pub struct LanguageName {
    /// Its tag, the name of its file in assets/l10n without `.json`.
    pub tag: String,
    /// Its name in itself.
    pub name: String,
}

fn native_name(tag: &str) -> &str {
    NATIVE_NAMES
        .iter()
        .find(|(t, _)| *t == tag)
        .map_or(tag, |(_, name)| *name)
}

/// The language AI 总结 is written in, as the prompts name it: the
/// interface's.
pub(crate) fn summary_language(tag: &str) -> String {
    match tag {
        "zh-Hans" => "Simplified Chinese".to_owned(),
        "zh-Hant" => "Traditional Chinese".to_owned(),
        _ => native_name(tag).to_owned(),
    }
}

/// The tags of `locale` (a BCP 47 tag, `zh-Hant-TW`) to try in order:
/// itself, language and region, language and script, then the language
/// alone; Norwegian `no` as `nb`, and Chinese of Taiwan, Hong Kong or Macau
/// as traditional Chinese.
fn candidates(locale: &str) -> Vec<String> {
    let parts: Vec<&str> = locale.split(['-', '_']).filter(|p| !p.is_empty()).collect();
    let Some(language) = parts.first().map(|l| l.to_ascii_lowercase()) else {
        return Vec::new();
    };
    let script = parts[1..]
        .iter()
        .find(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_alphabetic()));
    let region = parts[1..].iter().find(|p| {
        (p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic()))
            || (p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
    });
    let mut out = vec![parts.join("-")];
    if let Some(region) = region {
        out.push(format!("{language}-{}", region.to_ascii_uppercase()));
    }
    if let Some(script) = script {
        let mut s = script.to_ascii_lowercase();
        if let Some(first) = s.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        out.push(format!("{language}-{s}"));
    }
    if language == "no" {
        out.push("nb".to_owned());
    }
    if language == "zh"
        && region.is_some_and(|r| ["TW", "HK", "MO"].contains(&r.to_ascii_uppercase().as_str()))
    {
        out.push("zh-Hant".to_owned());
    }
    out.push(language);
    out
}

static SHOWN: Mutex<String> = Mutex::new(String::new());

/// The tag of the interface language shown; empty before one is.
pub(crate) fn shown() -> String {
    SHOWN.lock().expect("lock poisoned by a panic").clone()
}

/// Lumtub's interface languages.
#[module]
pub struct Languages;

#[module]
impl Languages {
    /// The text of a gzipped translation file (tools/l10n.py); none when
    /// it is not gzip, not UTF-8 or unpacks past [MAX_UNPACKED].
    pub fn unpack(packed: Vec<u8>) -> Option<String> {
        use std::io::Read;
        let mut text = String::new();
        let mut reader = flate2::read::GzDecoder::new(packed.as_slice()).take(MAX_UNPACKED + 1);
        reader.read_to_string(&mut text).ok()?;
        (text.len() as u64 <= MAX_UNPACKED).then_some(text)
    }

    /// What Settings offers among `offered` (the tags of the translation
    /// files): simplified Chinese, English, then the rest by tag, each with
    /// its own name.
    pub fn list(offered: Vec<String>) -> Vec<LanguageName> {
        let mut tags: Vec<String> = offered
            .into_iter()
            .filter(|t| t != ZH_HANS && t != EN && t.len() <= 16)
            .collect();
        tags.sort();
        tags.dedup();
        [ZH_HANS.to_owned(), EN.to_owned()]
            .into_iter()
            .chain(tags)
            .map(|tag| LanguageName {
                name: native_name(&tag).to_owned(),
                tag,
            })
            .collect()
    }

    /// The names of `tags` (subtitle languages) in interface language
    /// `ui`, from the core's CLDR tables; empty for a tag it cannot name.
    pub fn names(ui: String, tags: Vec<String>) -> Vec<String> {
        let tags: Vec<&str> = tags.iter().take(MAX_NAMED).map(String::as_str).collect();
        lumtub_subtitle::language_names::language_names(&ui, tags)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect()
    }

    /// The interface is shown in `language` from now on.
    pub fn show(language: String) {
        // YouTube's counts are read as this language writes them.
        lumtub_extractor::counts::set_language(&crate::web_session::youtube_hl(&language));
        *SHOWN.lock().expect("lock poisoned by a panic") = language;
    }

    /// The language to show for `choice` (a tag, or `"system"`) when the
    /// system's locale is `locale`: the choice when it is offered, else the
    /// first of the locale's [`candidates`] that is, else simplified Chinese
    /// for any Chinese and English for the rest.
    pub fn resolve(choice: String, locale: String, offered: Vec<String>) -> String {
        let has = |tag: &str| tag == EN || offered.iter().any(|t| t == tag);
        if choice != SYSTEM && has(&choice) {
            return choice;
        }
        if let Some(found) = candidates(&locale).into_iter().find(|c| has(c)) {
            return found;
        }
        if locale.to_ascii_lowercase().starts_with("zh") {
            ZH_HANS.to_owned()
        } else {
            EN.to_owned()
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn unpacks_gzipped_text_only() {
        use std::io::Write;
        let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        packer.write_all("[\"你好\"]".as_bytes()).unwrap();
        let packed = packer.finish().unwrap();
        assert_eq!(Languages::unpack(packed).as_deref(), Some("[\"你好\"]"));
        assert_eq!(Languages::unpack(b"not gzip".to_vec()), None);
    }

    use super::*;

    fn offered() -> Vec<String> {
        ["zh-Hans", "zh-Hant", "de", "nb", "pt", "pt-BR", "sr-Latn"]
            .map(str::to_owned)
            .to_vec()
    }

    fn resolve(choice: &str, locale: &str) -> String {
        Languages::resolve(choice.into(), locale.into(), offered())
    }

    #[test]
    fn follow_system_picks_the_closest_translation() {
        assert_eq!(resolve("system", "de-AT"), "de");
        assert_eq!(resolve("system", "pt-BR"), "pt-BR");
        assert_eq!(resolve("system", "pt-PT"), "pt");
        assert_eq!(resolve("system", "no-NO"), "nb");
        assert_eq!(resolve("system", "zh-TW"), "zh-Hant");
        assert_eq!(resolve("system", "zh-Hant-HK"), "zh-Hant");
        assert_eq!(resolve("system", "zh-CN"), "zh-Hans");
        assert_eq!(resolve("system", "sr-Latn-RS"), "sr-Latn");
        assert_eq!(resolve("system", "zh-SG"), "zh-Hans");
        assert_eq!(resolve("system", "xx"), "en");
        assert_eq!(resolve("system", ""), "en");
    }

    #[test]
    fn subtitle_languages_are_named_in_the_interface_language() {
        let names = Languages::names("en".into(), vec!["de".into(), "zz-Qq".into()]);
        assert_eq!(names[0], "German");
        assert_eq!(names[1], "");
    }

    #[test]
    fn a_choice_wins_when_offered() {
        assert_eq!(resolve("de", "zh-CN"), "de");
        assert_eq!(resolve("en", "de-DE"), "en");
        assert_eq!(resolve("fr", "de-DE"), "de");
    }

    #[test]
    fn the_list_starts_with_chinese_and_english_in_their_own_names() {
        let list = Languages::list(offered());
        assert_eq!(list[0].tag, "zh-Hans");
        assert_eq!(list[0].name, "简体中文");
        assert_eq!(list[1].tag, "en");
        assert_eq!(list[2].name, "Deutsch");
        assert_eq!(list.len(), offered().len() + 1);
    }
}
