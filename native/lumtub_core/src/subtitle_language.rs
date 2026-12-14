//! The language a video is spoken in when yt-dlp leaves its `language`
//! out: YouTube made no automatic captions (music, silent and many older
//! videos), so only the uploader's subtitles are listed. Their order says
//! nothing (YouTube sorts them by name, which put Arabic first on an
//! English concert), so a subtitle is taken for the original only when the
//! video's own title and description surely read as its language.
//!
//! The work is one pass over at most [MAX_TRACKS] codes and the reading
//! of at most [TITLE_CHARS] plus [DESCRIPTION_CHARS] characters.

use serde::Deserialize;
use std::ffi::c_char;

use crate::filter::Language;
use crate::innertube::{language_of_code, text_language};
use crate::taste::{give_json, outside};

/// The most subtitle codes read; YouTube lists a few dozen at most.
const MAX_TRACKS: usize = 400;

/// The characters of the title read.
const TITLE_CHARS: usize = 300;

/// The characters of the description read, as `spoken_language` reads.
const DESCRIPTION_CHARS: usize = 500;

/// The longest request taken, in bytes; the parts above fit well inside.
const MAX_REQUEST: usize = 64 << 10;

/// The code among [uploaded] (the uploader's subtitle languages, as yt-dlp
/// lists them) of the language [title] and [description] surely read as;
/// None when the text gives no sure language or no subtitle is in it.
pub fn spoken_by_text(uploaded: &[&str], title: &str, description: &str) -> Option<String> {
    let title: String = title.chars().take(TITLE_CHARS).collect();
    let description: String = description.chars().take(DESCRIPTION_CHARS).collect();
    let (read, sure) = text_language(&title, &description);
    let read = read.filter(|language| sure && *language != Language::Any)?;
    // A plain code (`en`) before a regional one (`en-GB`), so the main
    // track of the language is named, whatever order YouTube used.
    let mut best: Option<&str> = None;
    for code in uploaded.iter().take(MAX_TRACKS) {
        if language_of_code(code) != Some(read) {
            continue;
        }
        let plain = !code.contains(['-', '_']);
        if best.is_none() || (plain && best.is_some_and(|b| b.contains(['-', '_']))) {
            best = Some(code);
        }
    }
    best.map(str::to_string)
}

#[derive(Deserialize)]
struct Request<'a> {
    #[serde(borrow, default)]
    uploaded: Vec<&'a str>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
}

/// [spoken_by_text] for the JSON request `{uploaded: [code], title,
/// description}`, answered as a JSON string or `null`. Null (no pointer)
/// when the request is not valid JSON or is longer than [MAX_REQUEST].
/// Free the answer with `lumtub_string_free`. Any thread may call it.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8 that stay valid for the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_subtitle_language(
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
    give_json(&spoken_by_text(
        &request.uploaded,
        &request.title,
        &request.description,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The uploaded subtitles of the video in the report, in YouTube's
    /// order: Arabic first.
    const CONCERT: [&str; 8] = ["ar", "cs", "nl", "en", "fr", "de", "el", "hi"];

    #[test]
    fn an_english_title_names_the_english_subtitle_not_the_first() {
        let title = "Yanni - \"Prelude-Love Is All\"... The \u{201c}Tribute\u{201d} Concerts!...1080p Remastered & Restored";
        let description = "From the album Tribute, recorded live at the Taj Mahal and \
            the Forbidden City. Yanni performs with his orchestra and friends.";
        assert_eq!(
            spoken_by_text(&CONCERT, title, description).as_deref(),
            Some("en")
        );
    }

    #[test]
    fn no_subtitle_in_the_language_read_claims_nothing() {
        let title = "Concerto per pianoforte e orchestra, registrato dal vivo a Milano";
        assert_eq!(spoken_by_text(&CONCERT, title, ""), None);
    }

    #[test]
    fn text_that_tells_nothing_claims_nothing() {
        assert_eq!(spoken_by_text(&CONCERT, "1080p 4K", ""), None);
        assert_eq!(spoken_by_text(&CONCERT, "", ""), None);
        assert_eq!(
            spoken_by_text(&[], "Live at the Royal Albert Hall tonight", ""),
            None
        );
    }

    #[test]
    fn a_plain_code_wins_over_a_regional_one() {
        let codes = ["en-GB", "fr", "en"];
        let title = "The history of the English language, told in ten minutes";
        assert_eq!(spoken_by_text(&codes, title, "").as_deref(), Some("en"));
        let regional = ["en-GB", "fr"];
        assert_eq!(
            spoken_by_text(&regional, title, "").as_deref(),
            Some("en-GB")
        );
    }

    #[test]
    fn a_chinese_title_names_the_chinese_subtitle() {
        let codes = ["en", "zh-Hans", "ja"];
        let title = "在罗马的一天：我们去了梵蒂冈博物馆和圣伯多禄大殿";
        assert_eq!(
            spoken_by_text(&codes, title, "").as_deref(),
            Some("zh-Hans")
        );
    }

    #[test]
    fn the_request_is_read_with_limits() {
        let ask = |body: &str| {
            // SAFETY: `body` is valid UTF-8 for the call.
            let out = unsafe { lumtub_subtitle_language(body.as_ptr(), body.len()) };
            if out.is_null() {
                return None;
            }
            // SAFETY: the pointer came from `give`, which made it with `CString::into_raw`.
            let text = unsafe { std::ffi::CString::from_raw(out) };
            Some(text.into_string().unwrap())
        };
        let body = r#"{"uploaded":["ar","en"],"title":"Live at the Royal Albert Hall with the full orchestra","description":""}"#;
        assert_eq!(ask(body).as_deref(), Some("\"en\""));
        assert_eq!(
            ask(r#"{"uploaded":["ar"],"title":"1080p"}"#).as_deref(),
            Some("null")
        );
        assert_eq!(ask("not json"), None);
        assert_eq!(ask(&" ".repeat(MAX_REQUEST + 1)), None);
    }
}
