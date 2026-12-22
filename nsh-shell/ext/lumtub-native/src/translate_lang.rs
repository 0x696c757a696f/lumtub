//! The languages text can be translated into and how a language is named
//! to a service (lib/translation.dart `TranslationLanguage`,
//! `GoogleTranslator.sourceCode`, `sourceLanguageOf`, `sureLanguageOf`).

use lumtub_extractor::filter;

/// A language text can be translated into: `code` is Google Translate's,
/// `youtube` is the `tlang` YouTube's auto-translated captions use, and
/// `aliases` are the other tags a subtitle in it may carry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lang {
    pub code: &'static str,
    pub youtube: &'static str,
    pub english: &'static str,
    pub aliases: &'static [&'static str],
}

impl Lang {
    /// `code`, `youtube` and the other tags this language goes by.
    fn has_tag(&self, tag: &str) -> bool {
        self.code == tag || self.youtube == tag || self.aliases.contains(&tag)
    }
}

const fn lang(code: &'static str, english: &'static str) -> Lang {
    Lang {
        code,
        youtube: code,
        english,
        aliases: &[],
    }
}

const fn lang_as(
    code: &'static str,
    english: &'static str,
    youtube: &'static str,
    aliases: &'static [&'static str],
) -> Lang {
    Lang {
        code,
        youtube,
        english,
        aliases,
    }
}

/// The default before the system's language was followed.
pub(crate) const DEFAULT_CODE: &str = "zh-CN";

/// One for each interface language, then the rest in English's order.
pub(crate) const ALL: &[Lang] = &[
    lang_as("zh-CN", "Simplified Chinese", "zh-Hans", &[]),
    lang_as("zh-TW", "Traditional Chinese", "zh-Hant", &[]),
    lang("en", "English"),
    lang("ja", "Japanese"),
    lang("ko", "Korean"),
    lang("fr", "French"),
    lang("de", "German"),
    lang("es", "Spanish"),
    lang("pt", "Portuguese"),
    lang("ru", "Russian"),
    lang("it", "Italian"),
    lang("vi", "Vietnamese"),
    lang("th", "Thai"),
    lang("id", "Indonesian"),
    lang("ar", "Arabic"),
    lang("hi", "Hindi"),
    lang("af", "Afrikaans"),
    lang("sq", "Albanian"),
    lang("am", "Amharic"),
    lang("hy", "Armenian"),
    lang("as", "Assamese"),
    lang("az", "Azerbaijani"),
    lang("eu", "Basque"),
    lang("be", "Belarusian"),
    lang("bn", "Bengali"),
    lang("bs", "Bosnian"),
    lang("bg", "Bulgarian"),
    lang("my", "Burmese"),
    lang("ca", "Catalan"),
    lang("hr", "Croatian"),
    lang("cs", "Czech"),
    lang("da", "Danish"),
    lang("nl", "Dutch"),
    lang("eo", "Esperanto"),
    lang("et", "Estonian"),
    lang_as("tl", "Filipino", "fil", &["fil"]),
    lang("fi", "Finnish"),
    lang("gl", "Galician"),
    lang("ka", "Georgian"),
    lang("el", "Greek"),
    lang("gu", "Gujarati"),
    lang_as("iw", "Hebrew", "iw", &["he"]),
    lang("hu", "Hungarian"),
    lang("is", "Icelandic"),
    lang_as("jw", "Javanese", "jv", &["jv"]),
    lang("kn", "Kannada"),
    lang("kk", "Kazakh"),
    lang("km", "Khmer"),
    lang("ky", "Kyrgyz"),
    lang("lo", "Lao"),
    lang("la", "Latin"),
    lang("lv", "Latvian"),
    lang("lt", "Lithuanian"),
    lang("mk", "Macedonian"),
    lang("ms", "Malay"),
    lang("ml", "Malayalam"),
    lang("mr", "Marathi"),
    lang("mn", "Mongolian"),
    lang("ne", "Nepali"),
    lang_as("no", "Norwegian", "no", &["nb", "nn"]),
    lang("or", "Odia"),
    lang("fa", "Persian"),
    lang("pl", "Polish"),
    lang("pa", "Punjabi"),
    lang("ro", "Romanian"),
    lang("sr", "Serbian"),
    lang("si", "Sinhala"),
    lang("sk", "Slovak"),
    lang("sl", "Slovenian"),
    lang("su", "Sundanese"),
    lang("sw", "Swahili"),
    lang("sv", "Swedish"),
    lang("ta", "Tamil"),
    lang("te", "Telugu"),
    lang("ti", "Tigrinya"),
    lang("tr", "Turkish"),
    lang("tk", "Turkmen"),
    lang("uk", "Ukrainian"),
    lang("ur", "Urdu"),
    lang("uz", "Uzbek"),
    lang("zu", "Zulu"),
];

/// The language for a saved `code`, else simplified Chinese.
pub(crate) fn by_code(code: &str) -> &'static Lang {
    ALL.iter().find(|l| l.code == code).unwrap_or(&ALL[0])
}

/// The language for a saved `code`; none for an unknown one.
pub(crate) fn maybe_by_code(code: &str) -> Option<&'static Lang> {
    ALL.iter().find(|l| l.code == code)
}

/// The language a language `tag` (an interface language's, the system's or
/// a subtitle's) names; Chinese by script, none when none is.
pub(crate) fn of_tag(tag: &str) -> Option<&'static Lang> {
    let t = tag.to_lowercase().replace('_', "-");
    if ["zh", "zh-hans", "zh-cn", "zh-sg"].contains(&t.as_str()) {
        return Some(&ALL[0]);
    }
    if ["zh-hant", "zh-tw", "zh-hk", "zh-mo"].contains(&t.as_str()) {
        return Some(&ALL[1]);
    }
    let base = t.split('-').next().unwrap_or_default();
    ALL.iter().find(|l| l.has_tag(base))
}

/// The target a text is translated into: `code` when it is one of the
/// languages, else the language its tag names, else the default.
pub(crate) fn target_of(code: &str) -> &'static str {
    let code = code.trim();
    maybe_by_code(code)
        .or_else(|| of_tag(code))
        .map_or(DEFAULT_CODE, |l| l.code)
}

/// Whether the Chinese `lower` tag names the traditional script.
fn traditional(lower: &str) -> bool {
    lower.contains("hant") || lower.ends_with("-tw") || lower.ends_with("-hk")
}

/// Google's code for the language tagged `tag`: Chinese by script,
/// Norwegian as one language, the rest without their region.
pub(crate) fn google_source_code(tag: &str) -> String {
    let lower = tag.to_lowercase();
    let base = lower.split(['-', '_']).next().unwrap_or_default();
    match base {
        "zh" => if traditional(&lower) {
            "zh-TW"
        } else {
            "zh-CN"
        }
        .to_owned(),
        "nb" | "nn" => "no".to_owned(),
        "fil" => "tl".to_owned(),
        "he" => "iw".to_owned(),
        _ => base.to_owned(),
    }
}

/// The language tag `track` names, as translation services take it:
/// Chinese with its script, every other language without its region or
/// YouTube's suffixes (`en-orig`); none when it names none.
pub(crate) fn source_language_of(track: &str) -> Option<String> {
    let tag = track.trim();
    let mut parts = tag.split(['-', '_']);
    let base = parts.next()?;
    let alpha = |s: &str| s.chars().all(|c| c.is_ascii_alphabetic());
    if !(2..=3).contains(&base.len()) || !alpha(base) {
        return None;
    }
    if !parts.all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric())) {
        return None;
    }
    let base = base.to_lowercase();
    if ["und", "mul", "zxx"].contains(&base.as_str()) {
        return None;
    }
    if base != "zh" {
        return Some(base);
    }
    let lower = tag.to_lowercase();
    Some(
        if traditional(&lower) {
            "zh-Hant"
        } else {
            "zh-Hans"
        }
        .to_owned(),
    )
}

/// The language `text` is surely written in, as the core reads it (a script
/// only it writes, its own letters or small words); none when the reading
/// is not sure, and the service is left to tell.
pub(crate) fn sure_language_of(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    match filter::reading(text) {
        (language, true) if language != filter::Language::Any => {
            let code = format!("{language:?}").to_lowercase();
            source_language_of(&code)
        }
        _ => None,
    }
}

/// `text` without links, addresses and @mentions or #tags, whose letters
/// are no language.
fn without_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let space_end = after
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(after.len());
        let (space, next) = after.split_at(space_end);
        let lower = word.to_lowercase();
        let address = word
            .find('@')
            .is_some_and(|at| at > 0 && word[at..].contains('.') && !word.ends_with('.'));
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
            || address
        {
            out.push(' ');
        } else {
            let mut kept = String::new();
            let mut skipping = false;
            for c in word.chars() {
                if c == '@' || c == '#' {
                    skipping = true;
                } else if skipping && !(c.is_alphanumeric() || c == '_' || c == '.' || c == '-') {
                    skipping = false;
                }
                if skipping {
                    if !kept.ends_with(' ') {
                        kept.push(' ');
                    }
                } else {
                    kept.push(c);
                }
            }
            out.push_str(&kept);
        }
        out.push_str(space);
        rest = next;
    }
    out
}

/// A guess at whether `text` is in `target` already, from its script and,
/// for English, its common words (`looksLike` in lib/language_guess.dart).
pub(crate) fn looks_like(text: &str, target: &str) -> bool {
    lumtub_subtitle::subtitles::looks_like(&without_links(text), target)
}

/// [looks_like], with Simplified and Traditional Chinese taken as one
/// language when `chinese_as_one`: a reader of either reads both.
pub(crate) fn reads_as(text: &str, target: &str, chinese_as_one: bool) -> bool {
    if chinese_as_one && (target == "zh-CN" || target == "zh-TW") {
        return looks_like(text, "zh-CN") || looks_like(text, "zh-TW");
    }
    looks_like(text, target)
}

/// Whether `line` has a word in it, not just emoji, digits or a link.
pub(crate) fn has_letters(line: &str) -> bool {
    line.split_whitespace()
        .map(|w| {
            let link = [w.find("http://"), w.find("https://")];
            &w[..link.into_iter().flatten().min().unwrap_or(w.len())]
        })
        .any(|w| {
            let mut run = 0;
            w.chars().any(|c| {
                run = if c.is_alphabetic() { run + 1 } else { 0 };
                run >= 2
            })
        })
}

/// Mostly Latin letters, as English is written.
pub(crate) fn latin(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let ascii = text.chars().filter(char::is_ascii_alphabetic).count();
    letters >= 4 && ascii as f64 >= letters as f64 * 0.8
}

/// Whether `host` is this computer or on the local network: loopback,
/// private, link-local, `0.0.0.0/8`, shared (`100.64.0.0/10`),
/// `localhost` or `.local`, as `isLocalHost` in the app.
pub(crate) fn is_local_host(host: &str) -> bool {
    use std::net::IpAddr;
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    match bare.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || a == 0
                || (a == 100 && (b & 0xc0) == 0x40)
        }
        Ok(IpAddr::V6(ip)) => match ip.to_ipv4_mapped() {
            Some(v4) => is_local_host(&v4.to_string()),
            None => {
                let first = ip.segments()[0];
                ip.is_loopback()
                    || ip.is_unspecified()
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80
            }
        },
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_takes_the_language_without_its_region() {
        assert_eq!(google_source_code("fil"), "tl");
        assert_eq!(google_source_code("pt-BR"), "pt");
        assert_eq!(google_source_code("nn"), "no");
        assert_eq!(google_source_code("he"), "iw");
        assert_eq!(google_source_code("zh-Hant"), "zh-TW");
        assert_eq!(google_source_code("zh-HK"), "zh-TW");
        assert_eq!(google_source_code("zh-Hans"), "zh-CN");
    }

    #[test]
    fn a_track_tag_names_its_language() {
        assert_eq!(source_language_of("en-orig").as_deref(), Some("en"));
        assert_eq!(source_language_of("zh-TW").as_deref(), Some("zh-Hant"));
        assert_eq!(source_language_of("zh").as_deref(), Some("zh-Hans"));
        assert_eq!(source_language_of("Norwegian"), None);
        assert_eq!(source_language_of("und"), None);
        assert_eq!(source_language_of(""), None);
        assert_eq!(source_language_of("pt_BR").as_deref(), Some("pt"));
    }

    #[test]
    fn tags_find_their_language() {
        assert_eq!(of_tag("zh-Hant").map(|l| l.code), Some("zh-TW"));
        assert_eq!(of_tag("nb").map(|l| l.code), Some("no"));
        assert_eq!(of_tag("he").map(|l| l.code), Some("iw"));
        assert_eq!(of_tag("jv").map(|l| l.code), Some("jw"));
        assert!(of_tag("xx").is_none());
        assert_eq!(by_code("nope").code, "zh-CN");
        assert_eq!(target_of("ja"), "ja");
        assert_eq!(target_of("zh-Hant"), "zh-TW");
        assert_eq!(target_of(""), DEFAULT_CODE);
    }

    #[test]
    fn words_are_letters_outside_links() {
        assert!(has_letters("ok 👍"));
        assert!(!has_letters("12:30 👍 https://example.com/watch"));
        assert!(!has_letters("a 1 b"));
        assert!(has_letters("你好"));
        assert!(reads_as("這是一個繁體中文的句子", "zh-CN", true));
        assert!(!reads_as("這是一個繁體中文的句子", "zh-CN", false));
    }

    #[test]
    fn links_are_not_a_language() {
        assert_eq!(
            without_links("see https://a.b/c now").trim(),
            "see   now".trim()
        );
        assert!(!without_links("mail me@x.org please").contains('@'));
        assert!(!without_links("hi @bob #tag").contains("bob"));
        assert_eq!(without_links("plain words"), "plain words");
    }

    #[test]
    fn local_addresses_are_told_apart() {
        for host in [
            "localhost",
            "127.0.0.1",
            "[::1]",
            "192.168.1.5",
            "100.64.0.1",
            "a.local",
        ] {
            assert!(is_local_host(host), "{host}");
        }
        for host in ["example.com", "8.8.8.8", "100.128.0.1"] {
            assert!(!is_local_host(host), "{host}");
        }
    }

    #[test]
    fn the_table_has_no_repeated_code() {
        let mut codes: Vec<_> = ALL.iter().map(|l| l.code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ALL.len());
        assert_eq!(ALL.len(), 81);
    }

    #[test]
    fn latin_text_is_told() {
        assert!(latin("Hello world"));
        assert!(!latin("你好世界"));
        assert!(!latin("abc"));
    }
}
