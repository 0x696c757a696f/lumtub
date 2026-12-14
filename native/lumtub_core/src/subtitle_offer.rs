//! Which translations the subtitle panel offers beside the ones YouTube
//! lists. YouTube lists only a few target languages for some videos (a
//! music video with uploaded subtitles alone had 18), while its
//! translation, and the chosen service when YouTube refuses one, takes any
//! language. So every language Lumtub translates into is offered, except
//! those a subtitle of the video's (its own or a listed translation)
//! already is in. The Dart side builds the options (lib/subtitle_translation.dart).
//!
//! O(t·n) for t target languages (at most [MAX_TARGETS]) and n subtitles
//! (at most [MAX_TRACKS]).

use serde::Deserialize;
use std::ffi::c_char;

use crate::taste::{give_json, outside};

/// The most subtitles read; YouTube lists a few hundred at most.
const MAX_TRACKS: usize = 2_000;

/// The most target languages read; Lumtub has about a hundred.
const MAX_TARGETS: usize = 400;

/// The longest request taken, in bytes.
const MAX_REQUEST: usize = 256 << 10;

/// Simplified Chinese tags: a subtitle in one is in the `zh-CN` target.
const SIMPLIFIED: [&str; 6] = ["zh", "zh-hans", "zh-cn", "zh-sg", "chi", "zho"];

/// Traditional Chinese tags: a subtitle in one is in the `zh-TW` target.
const TRADITIONAL: [&str; 4] = ["zh-hant", "zh-tw", "zh-hk", "zh-mo"];

/// A language subtitles can be translated into: its code (`zh-CN`, `en`)
/// and every tag it goes by (`zh-Hans`, `iw`, `he`).
#[derive(Debug, Deserialize)]
pub struct Target<'a> {
    #[serde(borrow)]
    pub code: &'a str,
    #[serde(borrow, default)]
    pub tags: Vec<&'a str>,
}

/// Whether a subtitle tagged [tag] (YouTube's or mpv's) is in [target].
/// Chinese is told apart by script, as `speaks` in
/// lib/subtitle_translation.dart does.
pub fn speaks(tag: &str, target: &Target) -> bool {
    let tag = tag.to_lowercase().replace('_', "-");
    if tag.is_empty() {
        return false;
    }
    match target.code {
        "zh-CN" => return SIMPLIFIED.contains(&tag.as_str()),
        "zh-TW" => return TRADITIONAL.contains(&tag.as_str()),
        _ => {}
    }
    target.tags.iter().any(|code| {
        let code = code.to_lowercase();
        tag == code
            || tag
                .strip_prefix(&code)
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

/// The indexes of [targets] no subtitle in [languages] is in, in order.
pub fn missing(languages: &[&str], targets: &[Target]) -> Vec<usize> {
    let languages = &languages[..languages.len().min(MAX_TRACKS)];
    let targets = &targets[..targets.len().min(MAX_TARGETS)];
    let mut out = Vec::new();
    for (index, target) in targets.iter().enumerate() {
        if !languages.iter().any(|language| speaks(language, target)) {
            out.push(index);
        }
    }
    out
}

#[derive(Deserialize)]
struct Request<'a> {
    #[serde(borrow, default)]
    languages: Vec<&'a str>,
    #[serde(borrow, default)]
    targets: Vec<Target<'a>>,
}

/// [missing] for the JSON request `{languages: [tag], targets: [{code,
/// tags}]}` (the languages of every subtitle the video lists, translations
/// included), answered as a JSON list of target indexes. Null (no pointer)
/// when the request is not valid JSON or is longer than [MAX_REQUEST].
/// Free the answer with `lumtub_string_free`. Any thread may call it.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8 that stay valid for the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_translation_targets(
    request: *const u8,
    length: usize,
) -> *mut c_char {
    if length > MAX_REQUEST {
        return std::ptr::null_mut();
    }
    // SAFETY: `request` points to `length` readable bytes, per this function's `# Safety`.
    let text = unsafe { outside(request, length) };
    let Ok(request) = serde_json::from_str::<Request>(text) else {
        return std::ptr::null_mut();
    };
    give_json(&missing(&request.languages, &request.targets))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target<'a>(code: &'a str, tags: &[&'a str]) -> Target<'a> {
        Target {
            code,
            tags: tags.to_vec(),
        }
    }

    #[test]
    fn tags_match_by_language_and_chinese_by_script() {
        let english = target("en", &["en"]);
        assert!(speaks("en", &english));
        assert!(speaks("en-GB", &english));
        assert!(speaks("EN_us", &english));
        assert!(!speaks("eo", &english));
        assert!(!speaks("", &english));
        let hebrew = target("iw", &["iw", "he"]);
        assert!(speaks("he", &hebrew));
        let simplified = target("zh-CN", &["zh-CN", "zh-Hans"]);
        let traditional = target("zh-TW", &["zh-TW", "zh-Hant"]);
        assert!(speaks("zh", &simplified) && speaks("zh-Hans", &simplified));
        assert!(!speaks("zh-Hant", &simplified));
        assert!(speaks("zh-HK", &traditional) && !speaks("zh", &traditional));
    }

    #[test]
    fn languages_the_video_has_are_left_out() {
        let targets = [
            target("zh-CN", &["zh-CN", "zh-Hans"]),
            target("en", &["en"]),
            target("ja", &["ja"]),
            target("es", &["es"]),
            target("ar", &["ar"]),
        ];
        // The concert: Arabic, English and Latin American Spanish subtitles,
        // YouTube's translation into Japanese.
        let languages = ["ar", "en", "es-419", "ja"];
        assert_eq!(missing(&languages, &targets), vec![0]);
        assert_eq!(missing(&[], &targets), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_request_is_read_with_limits() {
        let ask = |body: &str| {
            // SAFETY: `body` is valid UTF-8 for the call.
            let out = unsafe { lumtub_translation_targets(body.as_ptr(), body.len()) };
            if out.is_null() {
                return None;
            }
            // SAFETY: the pointer came from `give`, which made it with `CString::into_raw`.
            let text = unsafe { std::ffi::CString::from_raw(out) };
            Some(text.into_string().unwrap())
        };
        let body = r#"{"languages":["en"],"targets":[{"code":"en","tags":["en"]},{"code":"fr","tags":["fr"]}]}"#;
        assert_eq!(ask(body).as_deref(), Some("[1]"));
        assert_eq!(ask("{}").as_deref(), Some("[]"));
        assert_eq!(ask("not json"), None);
        assert_eq!(ask(&" ".repeat(MAX_REQUEST + 1)), None);
    }
}
