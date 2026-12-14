//! Names of languages in each interface language, from CLDR and Lumtub's
//! own additions: one table per interface language under language_names/
//! (see language_names/make.py),
//! stored deflated by build.rs and opened when first asked for.
//!
//! A tag is named the way CLDR's standard display names do: the language's
//! own name, then its script and region in the locale's pattern, so
//! `es-419` is "西班牙语（拉丁美洲）" and `sr-Latn` "塞尔维亚语（拉丁文）".

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex};

include!(concat!(env!("OUT_DIR"), "/language_names.rs"));

/// How many tables stay open: the interface language and English.
const OPEN_TABLES: usize = 2;

/// Old or other tags YouTube and Google use, with the CLDR language each
/// means.
const ALIASES: &[(&str, &str)] = &[
    ("iw", "he"),
    ("jw", "jv"),
    ("in", "id"),
    ("ji", "yi"),
    ("mo", "ro"),
    ("sh", "sr-Latn"),
];

struct Table {
    pattern: String,
    separator: String,
    names: HashMap<String, String>,
}

impl Table {
    fn parse(text: &str) -> Self {
        let mut table = Table {
            pattern: "{0} ({1})".into(),
            separator: "{0}, {1}".into(),
            names: HashMap::new(),
        };
        for line in text.lines() {
            let Some((code, name)) = line.split_once('\t') else {
                continue;
            };
            match code {
                "@pattern" => table.pattern = name.into(),
                "@separator" => table.separator = name.into(),
                _ => {
                    table.names.insert(code.into(), name.into());
                }
            }
        }
        table
    }

    /// [tag]'s name, or None when the table lacks its language or one of
    /// its subtags.
    fn name(&self, tag: &str) -> Option<String> {
        let tag = tag.trim().replace('_', "-");
        let mut subtags = tag.split('-').filter(|s| !s.is_empty());
        let language = subtags.next()?.to_ascii_lowercase();
        let (language, implied) = match ALIASES.iter().find(|(old, _)| *old == language) {
            Some((_, new)) => match new.split_once('-') {
                Some((language, script)) => (language.to_owned(), Some(script)),
                None => ((*new).to_owned(), None),
            },
            None => (language, None),
        };
        let base = self.names.get(&language)?;
        let mut scripts = Vec::new();
        let mut regions = Vec::new();
        for subtag in subtags {
            if subtag.len() == 4 && subtag.bytes().all(|b| b.is_ascii_alphabetic()) {
                let mut script = subtag.to_ascii_lowercase();
                script[..1].make_ascii_uppercase();
                scripts.push(self.names.get(&script)?);
            } else if (subtag.len() == 2 && subtag.bytes().all(|b| b.is_ascii_alphabetic()))
                || (subtag.len() == 3 && subtag.bytes().all(|b| b.is_ascii_digit()))
            {
                regions.push(self.names.get(&subtag.to_ascii_uppercase())?);
            } else {
                return None;
            }
        }
        if scripts.is_empty()
            && let Some(script) = implied
        {
            scripts.push(self.names.get(script)?);
        }
        let parts: Vec<&String> = scripts.into_iter().chain(regions).collect();
        let Some((first, rest)) = parts.split_first() else {
            return Some(base.clone());
        };
        let details = rest.iter().fold((*first).clone(), |joined, next| {
            self.separator.replace("{0}", &joined).replace("{1}", next)
        });
        Some(self.pattern.replace("{0}", base).replace("{1}", &details))
    }
}

/// The tables opened, the latest first, at most [OPEN_TABLES].
static OPEN: Mutex<Vec<(&str, Arc<Table>)>> = Mutex::new(Vec::new());

/// The table for interface language [ui], or None when CLDR has none.
fn table(ui: &str) -> Option<Arc<Table>> {
    let (tag, packed) = TABLES
        .iter()
        .find(|(tag, _)| tag.eq_ignore_ascii_case(ui))?;
    {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = open.iter().position(|(t, _)| t == tag) {
            let entry = open.remove(at);
            let table = Arc::clone(&entry.1);
            open.insert(0, entry);
            return Some(table);
        }
    }
    // Inflated outside the lock; two threads asking at once both inflate,
    // and the second simply replaces the first.
    let mut text = String::new();
    flate2::read::DeflateDecoder::new(*packed)
        .read_to_string(&mut text)
        .ok()?;
    let table = Arc::new(Table::parse(&text));
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    open.retain(|(t, _)| t != tag);
    open.insert(0, (tag, Arc::clone(&table)));
    open.truncate(OPEN_TABLES);
    Some(table)
}

/// The first letter in upper case, as names stand at the start of a menu
/// item; Turkish and Azerbaijani keep the dot on İ.
fn capitalized(name: String, ui: &str) -> String {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return name;
    };
    let dotted = matches!(ui.split(['-', '_']).next(), Some("tr" | "az"));
    let upper: String = if dotted && first == 'i' {
        "İ".into()
    } else {
        first.to_uppercase().collect()
    };
    upper + chars.as_str()
}

/// The name of each of [tags] in interface language [ui] (a tag of
/// assets/l10n, or `en`): None for a tag the language's table cannot name,
/// and for all when CLDR has no table for [ui].
pub fn language_names<'a>(
    ui: &str,
    tags: impl IntoIterator<Item = &'a str>,
) -> Vec<Option<String>> {
    let table = table(ui);
    tags.into_iter()
        .map(|tag| {
            let name = table.as_ref()?.name(tag)?;
            Some(capitalized(name, ui))
        })
        .collect()
}

/// [language_names] for Dart: [tags] one per line, the answer one name per
/// line in the same order, an empty line for a tag not named. Free the text
/// with `lumtub_string_free`.
///
/// # Safety
/// [ui] and [tags] must point to [ui_length] and [tags_length] bytes of
/// UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_language_names(
    ui: *const u8,
    ui_length: usize,
    tags: *const u8,
    tags_length: usize,
) -> *mut std::ffi::c_char {
    // SAFETY: the caller passes `ui_length` bytes at `ui`, as `# Safety`
    // asks.
    let ui = unsafe { crate::taste::text(ui, ui_length) };
    // SAFETY: the caller passes `tags_length` bytes at `tags`, as `# Safety`
    // asks.
    let tags = unsafe { crate::taste::text(tags, tags_length) };
    let names = language_names(ui, tags.split('\n'));
    let lines: Vec<String> = names
        .into_iter()
        .map(|name| name.unwrap_or_default().replace(['\n', '\0'], " "))
        .collect();
    crate::taste::give(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(ui: &str, tag: &str) -> Option<String> {
        language_names(ui, [tag]).remove(0)
    }

    #[test]
    fn names_every_language_youtube_translates_into_in_chinese() {
        // YouTube's auto-translate list, as one video offered it.
        for (tag, chinese) in [
            ("mfe", "毛里求斯克里奥尔语"),
            ("new", "尼瓦尔语"),
            ("nso", "北索托语"),
            ("ny", "齐切瓦语"),
            ("oc", "奥克语"),
            ("om", "奥罗莫语"),
            ("os", "奥塞梯语"),
            ("pam", "邦板牙语"),
            ("ne", "尼泊尔语"),
            ("iw", "希伯来语"),
            ("jw", "爪哇语"),
            ("kri", "克里奥语"),
            ("jam", "牙买加克里奥尔英语"),
        ] {
            assert_eq!(name("zh-Hans", tag).as_deref(), Some(chinese), "{tag}");
        }
    }

    #[test]
    fn scripts_and_regions_follow_the_language() {
        assert_eq!(
            name("zh-Hans", "es-419").as_deref(),
            Some("西班牙语（拉丁美洲）")
        );
        assert_eq!(name("zh-Hans", "fr_CA").as_deref(), Some("法语（加拿大）"));
        assert_eq!(name("zh-Hans", "zh-Hans").as_deref(), Some("中文（简体）"));
        assert_eq!(
            name("zh-Hans", "sr-Latn").as_deref(),
            Some("塞尔维亚语（拉丁文）")
        );
        assert_eq!(
            name("zh-Hans", "sh").as_deref(),
            Some("塞尔维亚语（拉丁文）")
        );
        assert_eq!(
            name("zh-Hans", "zh-Hant-HK").as_deref(),
            Some("中文（繁体，中国香港特别行政区）")
        );
        assert_eq!(
            name("zh-Hant", "pt-BR").as_deref(),
            Some("葡萄牙文（巴西）")
        );
        assert_eq!(
            name("en", "es-419").as_deref(),
            Some("Spanish (Latin America)")
        );
    }

    #[test]
    fn names_start_with_a_capital() {
        assert_eq!(
            name("it", "es-419").as_deref(),
            Some("Spagnolo (America Latina)")
        );
        assert_eq!(name("fr", "de").as_deref(), Some("Allemand"));
        assert_eq!(name("az", "en").as_deref(), Some("İngilis"));
    }

    #[test]
    fn unknown_tags_and_languages_get_none() {
        assert_eq!(name("zh-Hans", "xyz"), None);
        assert_eq!(name("zh-Hans", "en-orig"), None);
        assert_eq!(name("zh-Hans", ""), None);
        assert_eq!(name("not-a-ui", "en"), None);
    }

    #[test]
    fn every_interface_language_has_a_table() {
        let tags = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/l10n"))
            .expect("assets/l10n")
            .filter_map(Result::ok)
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(".json")
                    .map(str::to_owned)
            });
        for tag in tags {
            // Google Translate's newer languages too, which CLDR lacks.
            for asked in ["fr", "kri", "jam", "yua", "es-419"] {
                assert!(name(&tag, asked).is_some(), "{asked} in {tag}");
            }
        }
    }

    #[test]
    fn keeps_two_tables_open() {
        for ui in ["de", "fr", "ja", "zh-Hans"] {
            assert!(name(ui, "en").is_some());
        }
        assert!(
            OPEN.lock()
                .map(|open| open.len() <= OPEN_TABLES)
                .unwrap_or(false)
        );
    }
}
