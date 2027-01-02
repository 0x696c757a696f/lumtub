//! A video's subtitles, as the Flutter app lists them
//! (lib/models.dart `SubtitleOption.listFrom`): the uploader's first, then
//! YouTube's automatic captions in the language spoken, then its machine
//! translations into languages none of those is in. Read from yt-dlp's
//! `subtitles` and `automatic_captions` maps or from YouTube's `/player`
//! answer (`captionTracks`, `translationLanguages`).
//!
//! The addresses stay in Rust with the video's (`stream.rs`); TSX gets the
//! languages and kinds and asks for a subtitle by its place in the list.
//! O(n) in the entries read, at most [MAX_TRACKS].

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use nsh_core::prelude::*;
use serde_json::Value;

/// The most subtitles listed; YouTube offers a few hundred at most.
const MAX_TRACKS: usize = 400;

/// The longest language tag or name kept.
const MAX_TEXT: usize = 120;

/// Who made a subtitle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Uploaded,
    /// YouTube's captions in the language spoken.
    Automatic,
    /// YouTube's machine translation of its captions.
    Translated,
    /// Made from the sound by speech recognition.
    Speech,
}

impl Kind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Kind::Uploaded => "uploaded",
            Kind::Automatic => "automatic",
            Kind::Translated => "translated",
            Kind::Speech => "speech",
        }
    }
}

/// One subtitle the player can add.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Track {
    /// The language tag, without yt-dlp's `-orig`.
    pub(crate) language: String,
    /// YouTube's name for it, for when the language has no name here.
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) kind: Kind,
}

fn short(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// The WebVTT address of one of yt-dlp's subtitle format lists (else SRT
/// or ASS), with its name; https only.
fn vtt(formats: &[Value]) -> Option<(String, String)> {
    let secure: Vec<&Value> = formats
        .iter()
        .filter(|f| {
            f.get("url")
                .and_then(Value::as_str)
                .is_some_and(|u| u.starts_with("https://"))
        })
        .collect();
    fn ext(format: &Value) -> &str {
        format
            .get("ext")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }
    let pick = secure
        .iter()
        .find(|f| ext(f) == "vtt")
        .or_else(|| secure.iter().find(|f| matches!(ext(f), "srt" | "ass")))?;
    let url = pick.get("url").and_then(Value::as_str)?.to_owned();
    let name = pick.get("name").and_then(Value::as_str).unwrap_or_default();
    Some((url, short(name)))
}

/// The language of yt-dlp's entry [key] for [url]. A language with more
/// than one track gets the track's id after it ("en-uYU-mmqFLq8"), and a
/// translation of such a track both: the address says which language it is.
fn tag_of<'a>(key: &'a str, url: &str) -> &'a str {
    let tag = key.strip_suffix("-orig").unwrap_or(key);
    let query = url.split_once('?').map_or("", |(_, q)| q);
    let named = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, v)| *k == name && !v.is_empty())
            .map(|(_, v)| v)
    };
    match named("tlang").or_else(|| named("lang")) {
        Some(named) if tag.strip_prefix(named).is_some_and(|r| r.starts_with('-')) => {
            &tag[..named.len()]
        }
        _ => tag,
    }
}

/// The subtitles of yt-dlp's answer [info].
pub(crate) fn from_info(info: &Value) -> Vec<Track> {
    let read = |key: &str, automatic: bool| -> Vec<Track> {
        let Some(map) = info.get(key).and_then(Value::as_object) else {
            return Vec::new();
        };
        map.iter()
            .filter(|(tag, _)| tag.as_str() != "live_chat")
            .filter_map(|(tag, formats)| {
                let (url, name) = vtt(formats.as_array()?)?;
                let original =
                    tag.ends_with("-orig") || name.contains("(Original)") || name.contains("原始");
                Some(Track {
                    language: short(tag_of(tag, &url)),
                    name,
                    url,
                    kind: match (automatic, original) {
                        (false, _) => Kind::Uploaded,
                        (true, true) => Kind::Automatic,
                        (true, false) => Kind::Translated,
                    },
                })
            })
            .take(MAX_TRACKS)
            .collect()
    };
    let automatic = read("automatic_captions", true);
    // yt-dlp lists the language spoken twice, as "xx-orig" and as "xx"
    // named "(Original)"; the "-orig" entry is kept.
    let orig_url = |language: &str| {
        info.pointer(&format!("/automatic_captions/{language}-orig"))
            .and_then(Value::as_array)
            .and_then(|f| vtt(f))
            .map(|(url, _)| url)
    };
    let mut spoken: Vec<Track> = Vec::new();
    for track in automatic.iter().filter(|t| t.kind == Kind::Automatic) {
        let is_orig = orig_url(&track.language).as_deref() == Some(track.url.as_str());
        match spoken.iter_mut().find(|t| t.language == track.language) {
            Some(kept) if is_orig => *kept = track.clone(),
            Some(_) => {}
            None => spoken.push(track.clone()),
        }
    }
    // yt-dlp names the captions of each automatic dub "-orig" too; its
    // `language` is that of the original sound.
    let code = info
        .get("language")
        .and_then(Value::as_str)
        .and_then(|l| l.split('-').next())
        .filter(|code| spoken.iter().any(|t| same_base(&t.language, code)));
    let (spoken, dubbed) = by_spoken(spoken, code);
    let languages: HashSet<String> = spoken
        .iter()
        .chain(&dubbed)
        .map(|t| t.language.clone())
        .collect();
    let mut uploaded = read("subtitles", false);
    let by_text = match code {
        None if spoken.is_empty() && dubbed.is_empty() => by_text(
            &uploaded,
            info.get("title")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            info.get("description")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        _ => None,
    };
    if let Some(code) = code.or(by_text.as_deref()) {
        uploaded.sort_by_key(|t| !same_base(&t.language, code));
    }
    uploaded
        .into_iter()
        .chain(spoken)
        .chain(dubbed)
        .chain(
            automatic
                .into_iter()
                .filter(|t| t.kind == Kind::Translated && !languages.contains(&t.language)),
        )
        .take(MAX_TRACKS)
        .collect()
}

/// [url] asking YouTube for its translation into [target] (`tlang`).
pub(crate) fn translated_url(url: &str, target: &str) -> String {
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    let mut kept: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("tlang="))
        .collect();
    let tlang = format!("tlang={target}");
    kept.push(&tlang);
    format!("{base}?{}", kept.join("&"))
}

/// [tracks] with a YouTube translation into every language Lumtub
/// translates into that none of them is in: YouTube lists only a few for
/// some videos but takes any (lib/subtitle_translation.dart
/// `translationsToOffer`, which languages are missing decided by the core's
/// `subtitle_offer`). Each is made from the video's own subtitle in the
/// language spoken, else its English one, else the first.
pub(crate) fn with_offers(mut tracks: Vec<Track>) -> Vec<Track> {
    use crate::translate_lang::ALL;
    use lumtub_subtitle::subtitle_offer::{Target, missing};
    let tags: Vec<Vec<&str>> = ALL
        .iter()
        .map(|l| {
            let mut tags = vec![l.code, l.youtube];
            tags.extend(l.aliases);
            tags.dedup();
            tags
        })
        .collect();
    let targets: Vec<Target> = ALL
        .iter()
        .zip(&tags)
        .map(|(l, tags)| Target {
            code: l.code,
            tags: tags.clone(),
        })
        .collect();
    let languages: Vec<String> = tracks.iter().map(|t| t.language.clone()).collect();
    let kinds: Vec<String> = tracks.iter().map(|t| t.kind.as_str().to_owned()).collect();
    let own =
        |i: usize| tracks[i].kind != Kind::Translated && tracks[i].url.starts_with("https://");
    let spoken_in = original(&languages, &kinds).filter(|i| own(*i));
    let language_refs: Vec<&str> = languages.iter().map(String::as_str).collect();
    let mut offered = Vec::new();
    for index in missing(&language_refs, &targets) {
        if tracks.len() + offered.len() >= MAX_TRACKS {
            break;
        }
        let target = &targets[index];
        let from =
            |i: &usize| own(*i) && !lumtub_subtitle::subtitle_offer::speaks(&languages[*i], target);
        let source = spoken_in.filter(from).or_else(|| {
            let others: Vec<usize> = (0..tracks.len()).filter(from).collect();
            others
                .iter()
                .copied()
                .find(|i| speaks(&languages[*i], "en"))
                .or_else(|| others.first().copied())
        });
        if let Some(source) = source {
            offered.push(Track {
                language: ALL[index].youtube.to_owned(),
                name: String::new(),
                url: translated_url(&tracks[source].url, ALL[index].youtube),
                kind: Kind::Translated,
            });
        }
    }
    tracks.extend(offered);
    tracks
}

/// The language the video's text reads as, when a subtitle of the
/// uploader's is in it (`_spokenBySubtitles`): their order says nothing.
fn by_text(uploaded: &[Track], title: &str, description: &str) -> Option<String> {
    let codes: Vec<&str> = uploaded.iter().map(|t| t.language.as_str()).collect();
    lumtub_extractor::subtitle_language::spoken_by_text(&codes, title, description)
}

/// The language spoken in the video of [info]: what it says, else that of
/// YouTube's own captions, else what its text reads as; empty when none
/// tells.
pub(crate) fn language_spoken(
    info: &serde_json::Map<String, Value>,
    menu: &[crate::stream::Subtitle],
) -> String {
    let said = |key| info.get(key).and_then(Value::as_str).unwrap_or_default();
    if !said("language").is_empty() {
        return said("language").to_owned();
    }
    if let Some(captions) = menu.iter().find(|s| s.kind == "automatic") {
        return captions.language.clone();
    }
    let codes: Vec<&str> = menu
        .iter()
        .filter(|s| s.kind == "uploaded")
        .map(|s| s.language.as_str())
        .collect();
    lumtub_extractor::subtitle_language::spoken_by_text(&codes, said("title"), said("description"))
        .unwrap_or_default()
}

/// A `/player` name: `simpleText` or its `runs`.
fn text(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    if let Some(simple) = value.get("simpleText").and_then(Value::as_str) {
        return short(simple);
    }
    let runs = value.get("runs").and_then(Value::as_array);
    short(
        &runs
            .into_iter()
            .flatten()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect::<String>(),
    )
}

/// A caption address of `/player` as WebVTT, on YouTube's own host only.
fn caption_url(base: &str) -> Option<String> {
    let host_ok =
        base.starts_with("https://www.youtube.com/") || base.starts_with("https://youtube.com/");
    host_ok.then(|| format!("{base}&fmt=vtt"))
}

/// Whether [tag] is in the language of the first part [code].
fn same_base(tag: &str, code: &str) -> bool {
    tag.split('-')
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case(code))
}

/// The automatic captions split into those of the language spoken, [code],
/// and those of dubs, listed as translations. All stay as they are when the
/// language is unknown.
fn by_spoken(captions: Vec<Track>, code: Option<&str>) -> (Vec<Track>, Vec<Track>) {
    let Some(code) = code else {
        return (captions, Vec::new());
    };
    let (own, dubs): (Vec<Track>, Vec<Track>) = captions
        .into_iter()
        .partition(|t| same_base(&t.language, code));
    let dubs = dubs
        .into_iter()
        .map(|t| Track {
            kind: Kind::Translated,
            ..t
        })
        .collect();
    (own, dubs)
}

/// The subtitles of YouTube's `/player` answer [player].
pub(crate) fn from_player(player: &Value) -> Vec<Track> {
    let list = player.pointer("/captions/playerCaptionsTracklistRenderer");
    let tracks = list
        .and_then(|l| l.get("captionTracks"))
        .and_then(Value::as_array);
    let mut uploaded = Vec::new();
    let mut spoken = Vec::new();
    for track in tracks.into_iter().flatten().take(MAX_TRACKS) {
        let Some(url) = track
            .get("baseUrl")
            .and_then(Value::as_str)
            .and_then(caption_url)
        else {
            continue;
        };
        let language = short(
            track
                .get("languageCode")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        if language.is_empty() {
            continue;
        }
        let automatic = track.get("kind").and_then(Value::as_str) == Some("asr");
        let made = Track {
            language,
            name: text(track.get("name")),
            url,
            kind: if automatic {
                Kind::Automatic
            } else {
                Kind::Uploaded
            },
        };
        if automatic {
            spoken.push(made);
        } else {
            uploaded.push(made);
        }
    }
    // The captions of a video's automatic dubs are machine translations,
    // where there are captions in the language spoken to tell them from:
    // a video with captions of its dub alone (YouTube makes none for much
    // of what is spoken in Chinese) keeps them as its own, which the
    // translations are made of, as with yt-dlp's answer.
    let code = lumtub_extractor::innertube::spoken_caption_code(player)
        .filter(|code| spoken.iter().any(|t| same_base(&t.language, code)));
    let (spoken, dubbed) = by_spoken(spoken, code.as_deref());
    let by_text = match &code {
        None if spoken.is_empty() && dubbed.is_empty() => by_text(
            &uploaded,
            player
                .pointer("/videoDetails/title")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            player
                .pointer("/videoDetails/shortDescription")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        _ => None,
    };
    if let Some(code) = code.as_ref().or(by_text.as_ref()) {
        uploaded.sort_by_key(|t| !same_base(&t.language, code));
    }
    // Translations are of the captions in the language spoken, else of the
    // first subtitle.
    let source = spoken.first().or(uploaded.first()).cloned();
    let had: HashSet<String> = uploaded
        .iter()
        .chain(&spoken)
        .chain(&dubbed)
        .map(|t| t.language.clone())
        .collect();
    let translations = list
        .and_then(|l| l.get("translationLanguages"))
        .and_then(Value::as_array);
    let translated: Vec<Track> = match &source {
        Some(source) => translations
            .into_iter()
            .flatten()
            .filter_map(|t| {
                let code = t.get("languageCode").and_then(Value::as_str)?;
                let safe = !code.is_empty()
                    && code.len() <= 16
                    && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
                (safe && !had.contains(code)).then(|| Track {
                    language: code.to_owned(),
                    name: text(t.get("languageName")),
                    url: format!("{}&tlang={code}", source.url),
                    kind: Kind::Translated,
                })
            })
            .collect(),
        None => Vec::new(),
    };
    uploaded
        .into_iter()
        .chain(spoken)
        .chain(dubbed)
        .chain(translated)
        .take(MAX_TRACKS)
        .collect()
}

/// The language a tag is in, as subtitles are matched: Chinese by script
/// (`zh-CN` reads as `zh-Hans`, `zh-TW` as `zh-Hant`), the rest by their
/// first part, lowercase.
pub(crate) fn spoken(tag: &str) -> String {
    let tag = tag.to_ascii_lowercase();
    match tag.as_str() {
        "zh" | "zh-hans" | "zh-cn" | "zh-sg" => "zh-hans".to_owned(),
        "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo" => "zh-hant".to_owned(),
        _ => match tag.split(['-', '_']).next().unwrap_or_default() {
            // One language under two codes.
            "fil" => "tl".to_owned(),
            "jv" => "jw".to_owned(),
            "nb" | "nn" => "no".to_owned(),
            "he" => "iw".to_owned(),
            first => first.to_owned(),
        },
    }
}

/// The setting 字幕由翻译服务生成: translated subtitles are made by the
/// translation service rather than asked of YouTube.
static BY_SERVICE: AtomicBool = AtomicBool::new(false);

/// Whether the language tag [tag] is [want].
pub(crate) fn speaks(tag: &str, want: &str) -> bool {
    spoken(tag) == spoken(want)
}

/// The place of the video's own subtitle in the language spoken, which
/// YouTube's captions say: the uploader's in it before the captions; with
/// no captions, the first the uploader made, else 语音识别's.
pub(crate) fn original(languages: &[String], kinds: &[String]) -> Option<usize> {
    let spoken_in = languages
        .iter()
        .zip(kinds)
        .find(|(_, kind)| *kind == "automatic")
        .map(|(tag, _)| tag.as_str());
    match spoken_in {
        Some(tag) => pick(languages, kinds, tag),
        None => kinds
            .iter()
            .position(|kind| kind == "uploaded")
            .or_else(|| kinds.iter().position(|kind| kind == "speech")),
    }
}

/// Whether a video spoken in [language] is in one of the [known] languages
/// (`understands`): by the first part of the tag, Chinese being one language
/// whichever script its subtitles are written in.
pub(crate) fn understands(language: &str, known: &[String]) -> bool {
    let base = |tag: &str| {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let first = tag.split('-').next().unwrap_or_default().to_owned();
        if matches!(first.as_str(), "chi" | "zho" | "cmn") {
            "zh".to_owned()
        } else {
            first
        }
    };
    let spoken_in = base(language);
    !spoken_in.is_empty() && known.iter().any(|code| base(code) == spoken_in)
}

/// The place of the first subtitle a video opens with, as the Flutter app
/// plans it (`_autoSubtitles`): the video's own language when
/// `original_first`; else `want`, unless the `second` subtitle would be in
/// that language too, where the first shows the language spoken instead so
/// that the two still differ. Without one in the language spoken, `want`.
fn first_choice(
    languages: &[String],
    kinds: &[String],
    want: &str,
    second: &str,
    original_first: bool,
) -> Option<usize> {
    let spoken_in = || original(languages, kinds);
    let both_want = !second.is_empty() && second != "original" && speaks(second, want);
    let instead = if original_first {
        spoken_in()
    } else if both_want {
        spoken_in().filter(|&i| languages.get(i).is_some_and(|tag| !speaks(tag, second)))
    } else {
        None
    };
    instead.or_else(|| pick(languages, kinds, want))
}

/// [Subtitles::pick] on slices.
fn pick(languages: &[String], kinds: &[String], want: &str) -> Option<usize> {
    let want = spoken(want);
    let rank = |kind: &str| match kind {
        "uploaded" => 0,
        "automatic" => 1,
        "speech" => 2,
        _ => 3,
    };
    languages
        .iter()
        .zip(kinds)
        .enumerate()
        .take(MAX_TRACKS)
        .filter(|(_, (tag, _))| spoken(tag) == want)
        .min_by_key(|(i, (_, kind))| (rank(kind), *i))
        .map(|(i, _)| i)
}

/// Whether every translated subtitle is made by the chosen service: the
/// setting is on and the service is not one that leaves subtitles to
/// Google's free endpoint (`byTranslator` in the Flutter app).
#[cfg_attr(
    not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "ios",
        target_os = "macos"
    )),
    allow(dead_code)
)]
pub(crate) fn by_service() -> bool {
    BY_SERVICE.load(Ordering::Relaxed) && !crate::translate::subtitles_on_google()
}

/// The subtitle settings a choice in the watch page's subtitle panel
/// leaves (`rememberSubtitleChoice`), in the words `Preferences` keeps.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SubtitleChoice {
    /// `subtitleMode`.
    pub mode: String,
    /// `subtitleOriginal`.
    pub original: bool,
    /// `subtitleLanguage`: a tag, or `interface`.
    pub language: String,
    /// `secondarySubtitleLanguageV2`: a tag, `interface`, `original` or
    /// empty for none.
    pub second: String,
}

/// [now] after subtitle [index] (-1 for off) was picked as the first one
/// (`primary`) or the second, so later videos open the same way; [interface]
/// is the interface's language.
fn remembered(
    languages: &[String],
    kinds: &[String],
    primary: bool,
    index: Option<usize>,
    now: SubtitleChoice,
    interface: &str,
) -> SubtitleChoice {
    let picked = index.and_then(|i| Some((i, languages.get(i)?, kinds.get(i)?)));
    let original = picked.is_some_and(|(i, ..)| original(languages, kinds) == Some(i));
    let known = |tag: &str| {
        crate::translate_lang::ALL
            .iter()
            .find(|l| speaks(tag, l.code))
            .map(|l| l.code.to_owned())
    };
    let mut next = now.clone();
    if primary {
        let Some((_, tag, kind)) = picked else {
            next.mode = "off".to_owned();
            return next;
        };
        // Uploaded subtitles alone would miss an automatic one chosen.
        next.mode = match now.mode.as_str() {
            "manual" if kind == "uploaded" => "manual",
            "foreign" => "foreign",
            _ => "always",
        }
        .to_owned();
        next.original = original;
        let current = if now.language == "interface" {
            interface
        } else {
            &now.language
        };
        if !original
            && !speaks(tag, current)
            && let Some(code) = known(tag)
        {
            next.language = code;
        }
    } else {
        match picked {
            None => next.second = String::new(),
            Some(_) if original => next.second = "original".to_owned(),
            Some((_, tag, _)) => {
                if let Some(code) = known(tag) {
                    next.second = code;
                }
            }
        }
        // A second subtitle needs the first one on to come back by itself.
        if picked.is_some() && now.mode == "off" {
            next.mode = "always".to_owned();
        }
    }
    next
}

/// Subtitle choices for TSX.
#[module]
pub struct Subtitles;

#[module]
impl Subtitles {
    /// Turns the setting "subtitles by service" on or off for the subtitles
    /// added from now on.
    pub fn set_by_service(on: bool) {
        BY_SERVICE.store(on, Ordering::Relaxed);
    }

    /// The settings `mode`, `original`, `language` and `second` after
    /// subtitle `index` (-1 for off) was picked in the watch page's panel as
    /// the first one (`primary`) or the second ([SubtitleChoice]).
    pub fn remember(
        languages: Vec<String>,
        kinds: Vec<String>,
        primary: bool,
        index: f64,
        now: SubtitleChoice,
        shown: String,
    ) -> SubtitleChoice {
        let languages: Vec<String> = languages.into_iter().take(MAX_TRACKS).collect();
        let index = (index >= 0.0).then_some(index as usize);
        remembered(&languages, &kinds, primary, index, now, &shown)
    }

    /// Who translates subtitle `index` of the video `source`
    /// (`Playable.source`): the chosen service, by its English name; none
    /// for one YouTube translates or that is no translation
    /// (`subtitleTranslatorName`).
    pub fn translator(source: f64, index: f64) -> Option<String> {
        let url = crate::stream::addresses(source as u64)?.subtitle(index as usize)?;
        crate::subtitle_files::translates_itself(&url).then(crate::translate::subtitle_service)
    }

    /// The place, in a video's subtitles given by their `languages` and
    /// `kinds` (`Playable.subtitles`), of the one to turn on for `want` (a
    /// language tag): the uploader's before YouTube's captions before a
    /// machine translation; -1 when none is in that language.
    pub fn pick(languages: Vec<String>, kinds: Vec<String>, want: String) -> f64 {
        pick(&languages, &kinds, &want).map_or(-1.0, |i| i as f64)
    }

    /// The place of the subtitle to turn on by itself when a video starts
    /// (`_autoSubtitles`), by Settings' mode: `off` none; `manual` (on when
    /// human-made subtitles exist) only the uploader's in `want`; `always`
    /// any in `want`, YouTube's captions included; `foreign` as `always`
    /// unless the language `spoken` (`Playable.language`) is one of the
    /// `understood` languages. The video's own language stands in for
    /// `want` when `original_first` (Settings' "Video's own language"), or
    /// when the `second` subtitle is wanted in the same language (see
    /// [first_choice]). -1 for none.
    #[allow(clippy::too_many_arguments)]
    pub fn auto(
        languages: Vec<String>,
        kinds: Vec<String>,
        want: String,
        mode: String,
        understood: Vec<String>,
        second: String,
        original_first: bool,
        spoken: String,
    ) -> f64 {
        let languages: Vec<String> = languages.into_iter().take(MAX_TRACKS).collect();
        let choice = || first_choice(&languages, &kinds, &want, &second, original_first);
        // Speech recognition's, made before, stands for a video with none
        // of its own.
        let recognized = kinds.iter().any(|k| k == "speech")
            && !kinds.iter().any(|k| k == "uploaded" || k == "automatic");
        let found = match mode.as_str() {
            "manual" => {
                choice().filter(|&i| recognized || kinds.get(i).is_some_and(|k| k == "uploaded"))
            }
            "always" => choice(),
            "foreign" => {
                if !spoken.is_empty() && understands(&spoken, &understood) {
                    None
                } else {
                    choice()
                }
            }
            _ => None,
        };
        found.map_or(-1.0, |i| i as f64)
    }

    /// The place of the second subtitle (`secondary-sid`, shown above the
    /// first) for `want`: empty for none, `original` for the video's own
    /// in the language spoken (the uploader's in it before YouTube's
    /// captions), else a language tag as for [pick], a translation when
    /// the video has none of its own. -1 for none, and when it would be in
    /// the language of subtitle `first` (-1 for none shown).
    pub fn second(languages: Vec<String>, kinds: Vec<String>, first: f64, want: String) -> f64 {
        let languages: Vec<String> = languages.into_iter().take(MAX_TRACKS).collect();
        let index = if want.is_empty() {
            -1.0
        } else if want == "original" {
            original(&languages, &kinds).map_or(-1.0, |i| i as f64)
        } else {
            Self::pick(languages.clone(), kinds, want)
        };
        let language = |i: f64| {
            (i >= 0.0)
                .then(|| languages.get(i as usize))
                .flatten()
                .map(|tag| spoken(tag))
        };
        match (language(index), language(first)) {
            (Some(second), Some(first)) if second == first => -1.0,
            (Some(_), _) => index,
            _ => -1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_dubbed_video_keeps_its_own_language_as_the_original() {
        let track = |code: &str| {
            json!({"baseUrl": format!("https://www.youtube.com/api/timedtext?v=x&lang={code}&kind=asr"),
                   "languageCode": code, "kind": "asr"})
        };
        let player = json!({
            "videoDetails": {"title": "Walkthrough", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "ar.3", "displayName": "Arabic"}, "xtags": "acont=dubbed-auto"},
                {"audioTrack": {"id": "en.4", "displayName": "English original"}, "xtags": "acont=original"}
            ]},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [track("ar"), track("en")]}}
        });
        let tracks = from_player(&player);
        let tags: Vec<String> = tracks.iter().map(|t| t.language.clone()).collect();
        let kinds: Vec<String> = tracks.iter().map(|t| t.kind.as_str().to_owned()).collect();
        assert_eq!(
            original(&tags, &kinds).map(|i| tags[i].as_str()),
            Some("en")
        );
        assert_eq!(tracks[1].kind, Kind::Translated);

        let formats = |url: &str| json!([{"ext": "vtt", "url": url}]);
        let info = json!({"language": "en-US", "automatic_captions": {
            "ar-orig": formats("https://y.example/ar"),
            "en-orig": formats("https://y.example/en"),
        }});
        let tracks = from_info(&info);
        assert_eq!(
            (tracks[0].language.as_str(), tracks[0].kind),
            ("en", Kind::Automatic)
        );
        assert_eq!(
            (tracks[1].language.as_str(), tracks[1].kind),
            ("ar", Kind::Translated)
        );
    }

    #[test]
    fn a_video_with_captions_of_its_dub_alone_is_still_translated() {
        let player = json!({
            "videoDetails": {"title": "Why", "shortDescription": ""},
            "streamingData": {"adaptiveFormats": [
                {"audioTrack": {"id": "zh.4", "displayName": "Chinese original"}, "xtags": "acont=original"},
                {"audioTrack": {"id": "en.3", "displayName": "English"}, "xtags": "acont=dubbed-auto"}
            ]},
            "captions": {"playerCaptionsTracklistRenderer": {
                "captionTracks": [{
                    "baseUrl": "https://www.youtube.com/api/timedtext?v=x&lang=en&kind=asr",
                    "languageCode": "en", "kind": "asr"}],
                "translationLanguages": [
                    {"languageCode": "zh-Hans", "languageName": {"simpleText": "Chinese (Simplified)"}},
                    {"languageCode": "en", "languageName": {"simpleText": "English"}}]
            }}
        });
        let tracks = from_player(&player);
        let tags: Vec<String> = tracks.iter().map(|t| t.language.clone()).collect();
        let kinds: Vec<String> = tracks.iter().map(|t| t.kind.as_str().to_owned()).collect();
        assert_eq!(tags, ["en", "zh-Hans"]);
        assert_eq!(kinds, ["automatic", "translated"]);
        assert!(tracks[1].url.ends_with("&kind=asr&fmt=vtt&tlang=zh-Hans"));
        // The first subtitle in the interface's language, the video's
        // captions above it.
        let first = Subtitles::pick(tags.clone(), kinds.clone(), "zh-Hans".to_owned());
        assert_eq!(first, 1.0);
        let second = Subtitles::second(tags, kinds, first, "original".to_owned());
        assert_eq!(second, 0.0);
    }

    #[test]
    fn subtitles_turn_on_by_the_mode() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let languages = tags(&["en", "en", "fr"]);
        let kinds = tags(&["automatic", "uploaded", "translated"]);
        let auto = |mode: &str, want: &str, known: &[&str]| {
            Subtitles::auto(
                languages.clone(),
                kinds.clone(),
                want.to_owned(),
                mode.to_owned(),
                tags(known),
                String::new(),
                false,
                "en".to_owned(),
            )
        };
        assert_eq!(auto("off", "en", &[]), -1.0);
        // The uploader's before YouTube's captions.
        assert_eq!(auto("always", "en", &[]), 1.0);
        assert_eq!(auto("manual", "en", &[]), 1.0);
        // A translation is not human-made.
        assert_eq!(auto("manual", "fr", &[]), -1.0);
        // Recognized before, for a video with no subtitles of its own.
        let recognized = Subtitles::auto(
            vec!["en".to_owned()],
            vec!["speech".to_owned()],
            "en".to_owned(),
            "manual".to_owned(),
            Vec::new(),
            String::new(),
            false,
            String::new(),
        );
        assert_eq!(recognized, 0.0);
        assert_eq!(auto("always", "fr", &[]), 2.0);
        // A language the user understands is left alone.
        assert_eq!(auto("foreign", "en", &["en"]), -1.0);
        assert_eq!(auto("foreign", "en", &["de"]), 1.0);
        let captions_only = Subtitles::auto(
            tags(&["en"]),
            tags(&["automatic"]),
            "en".to_owned(),
            "manual".to_owned(),
            Vec::new(),
            String::new(),
            false,
            "en".to_owned(),
        );
        assert_eq!(captions_only, -1.0);
        assert!(understands("zh-TW", &tags(&["zh-CN"])));
        assert!(understands("zho", &tags(&["zh"])));
        assert!(!understands("", &tags(&["en"])));
    }

    #[test]
    fn what_the_panel_picks_is_kept_for_the_next_video() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let languages = tags(&["ja", "ja", "fr", "zh-Hans"]);
        let kinds = tags(&["uploaded", "automatic", "translated", "translated"]);
        let now = |mode: &str| SubtitleChoice {
            mode: mode.to_owned(),
            original: false,
            language: "interface".to_owned(),
            second: "interface".to_owned(),
        };
        let pick = |primary, index, mode: &str| {
            remembered(&languages, &kinds, primary, index, now(mode), "zh-CN")
        };
        assert_eq!(pick(true, None, "always").mode, "off");
        // The language of the interface stays "interface".
        let chinese = pick(true, Some(3), "off");
        assert_eq!(
            (chinese.mode.as_str(), chinese.language.as_str()),
            ("always", "interface")
        );
        let french = pick(true, Some(2), "manual");
        assert_eq!(
            (french.mode.as_str(), french.language.as_str()),
            ("always", "fr")
        );
        assert_eq!(pick(true, Some(0), "manual").mode, "manual");
        assert_eq!(pick(true, Some(2), "foreign").mode, "foreign");
        let spoken = pick(true, Some(0), "always");
        assert!(spoken.original && spoken.language == "interface");
        assert_eq!(pick(false, None, "off").second, "");
        assert_eq!(pick(false, None, "off").mode, "off");
        assert_eq!(pick(false, Some(0), "off").second, "original");
        let second = pick(false, Some(2), "off");
        assert_eq!(
            (second.second.as_str(), second.mode.as_str()),
            ("fr", "always")
        );
    }

    #[test]
    fn bilingual_subtitles_start_with_the_video_s_own_language() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let languages = tags(&["ja", "zh-Hans", "en"]);
        let kinds = tags(&["automatic", "translated", "translated"]);
        let first = |want: &str, second: &str, original_first: bool| {
            Subtitles::auto(
                languages.clone(),
                kinds.clone(),
                want.to_owned(),
                "always".to_owned(),
                Vec::new(),
                second.to_owned(),
                original_first,
                "ja".to_owned(),
            )
        };
        // Both wanted in Chinese: the first shows the language spoken.
        assert_eq!(first("zh-CN", "zh-CN", false), 0.0);
        // Different languages, or no second one: each as set.
        assert_eq!(first("en", "zh-CN", false), 2.0);
        assert_eq!(first("zh-CN", "", false), 1.0);
        assert_eq!(first("zh-CN", "original", false), 1.0);
        // Settings' "Video's own language" for the first.
        assert_eq!(first("zh-CN", "", true), 0.0);
        // Spoken in the language wanted: it stays.
        assert_eq!(first("ja", "ja", false), 0.0);
    }

    #[test]
    fn the_original_is_the_uploaders_in_the_language_the_captions_are() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let kinds = tags(&["uploaded", "uploaded", "automatic", "translated"]);
        let languages = tags(&["de", "en", "en", "fr"]);
        assert_eq!(original(&languages, &kinds), Some(1));
        let no_captions = tags(&["uploaded", "translated"]);
        assert_eq!(original(&tags(&["de", "fr"]), &no_captions), Some(0));
        assert_eq!(original(&tags(&["fr"]), &tags(&["translated"])), None);
        assert!(speaks("zh-CN", "zh-Hans") && !speaks("zh-TW", "zh"));
    }

    #[test]
    fn speech_recognition_ranks_after_the_captions_and_is_the_original_of_a_silent_video() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let kinds = tags(&["translated", "speech", "automatic"]);
        let languages = tags(&["en", "en", "en"]);
        assert_eq!(pick(&languages, &kinds, "en"), Some(2));
        let without = tags(&["translated", "speech"]);
        assert_eq!(pick(&languages[..2], &without, "en"), Some(1));
        assert_eq!(original(&languages[..2], &without), Some(1));
        let uploaded = tags(&["uploaded", "speech"]);
        assert_eq!(original(&languages[..2], &uploaded), Some(0));
    }

    #[test]
    fn the_second_subtitle_is_never_the_first_one_s_language() {
        let tags = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let languages = tags(&["ja", "en", "zh-Hans", "de"]);
        let kinds = tags(&["uploaded", "automatic", "translated", "translated"]);
        let second = |first: f64, want: &str| {
            Subtitles::second(languages.clone(), kinds.clone(), first, want.to_owned())
        };
        assert_eq!(second(2.0, "original"), 1.0);
        assert_eq!(second(1.0, "original"), -1.0);
        assert_eq!(second(1.0, "zh-CN"), 2.0);
        assert_eq!(second(2.0, "zh"), -1.0);
        assert_eq!(second(-1.0, "de"), 3.0);
        assert_eq!(second(0.0, "fr"), -1.0);
        assert_eq!(second(0.0, ""), -1.0);
        let only_uploaded =
            Subtitles::second(tags(&["ja"]), tags(&["uploaded"]), -1.0, "original".into());
        assert_eq!(only_uploaded, 0.0);
    }

    #[test]
    fn every_other_language_is_offered_as_a_translation_of_the_spoken_one() {
        let track = |language: &str, kind, url: &str| Track {
            language: language.to_owned(),
            name: String::new(),
            url: url.to_owned(),
            kind,
        };
        let tracks = with_offers(vec![
            track(
                "ja",
                Kind::Uploaded,
                "https://y.example/t?lang=ja&tlang=x&v=1",
            ),
            track(
                "fr",
                Kind::Translated,
                "https://y.example/t?lang=ja&tlang=fr",
            ),
        ]);
        let german = tracks.iter().find(|t| t.language == "de").expect("de");
        assert_eq!(german.kind, Kind::Translated);
        assert_eq!(german.url, "https://y.example/t?lang=ja&v=1&tlang=de");
        // Nothing is added for what the video already has.
        assert_eq!(tracks.iter().filter(|t| t.language == "ja").count(), 1);
        assert_eq!(tracks.iter().filter(|t| t.language == "fr").count(), 1);
        assert!(with_offers(Vec::new()).is_empty());
    }

    #[test]
    fn yt_dlp_lists_come_in_the_app_s_order() {
        let info = json!({
            "subtitles": {
                "de": [{"ext": "json3", "url": "https://s.example/de.json3"}, {"ext": "vtt", "url": "https://s.example/de.vtt", "name": "German"}],
                "live_chat": [{"ext": "vtt", "url": "https://s.example/chat"}]
            },
            "automatic_captions": {
                "en-orig": [{"ext": "vtt", "url": "https://s.example/en-orig.vtt", "name": "English (Original)"}],
                "en": [{"ext": "vtt", "url": "https://s.example/en.vtt", "name": "English (Original)"}],
                "fr": [{"ext": "vtt", "url": "https://s.example/fr.vtt", "name": "French"}],
                "it": [{"ext": "vtt", "url": "http://s.example/it.vtt", "name": "Italian"}]
            }
        });
        let tracks = from_info(&info);
        let seen: Vec<(&str, Kind, &str)> = tracks
            .iter()
            .map(|t| (t.language.as_str(), t.kind, t.url.as_str()))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("de", Kind::Uploaded, "https://s.example/de.vtt"),
                ("en", Kind::Automatic, "https://s.example/en-orig.vtt"),
                ("fr", Kind::Translated, "https://s.example/fr.vtt"),
            ]
        );
        assert_eq!(tracks[0].name, "German");
    }

    #[test]
    fn player_answers_list_captions_and_translations() {
        let player = json!({"captions": {"playerCaptionsTracklistRenderer": {
            "captionTracks": [
                {"baseUrl": "https://www.youtube.com/api/timedtext?v=x&lang=en&kind=asr", "languageCode": "en", "kind": "asr", "name": {"runs": [{"text": "English (auto-generated)"}]}},
                {"baseUrl": "https://www.youtube.com/api/timedtext?v=x&lang=ja", "languageCode": "ja", "name": {"simpleText": "Japanese"}},
                {"baseUrl": "https://evil.example/t", "languageCode": "ru"}
            ],
            "translationLanguages": [
                {"languageCode": "ja", "languageName": {"simpleText": "Japanese"}},
                {"languageCode": "zh-Hans", "languageName": {"simpleText": "Chinese (Simplified)"}},
                {"languageCode": "x&y", "languageName": {"simpleText": "Bad"}}
            ]
        }}});
        let tracks = from_player(&player);
        let seen: Vec<(&str, Kind)> = tracks
            .iter()
            .map(|t| (t.language.as_str(), t.kind))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("ja", Kind::Uploaded),
                ("en", Kind::Automatic),
                ("zh-Hans", Kind::Translated)
            ]
        );
        assert_eq!(
            tracks[2].url,
            "https://www.youtube.com/api/timedtext?v=x&lang=en&kind=asr&fmt=vtt&tlang=zh-Hans"
        );
        assert_eq!(tracks[1].name, "English (auto-generated)");
    }

    #[test]
    fn the_uploaders_subtitle_in_the_language_wins() {
        let tags = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let languages = tags(&["en", "zh-CN", "zh-Hans", "zh-TW"]);
        let kinds = tags(&["automatic", "translated", "uploaded", "uploaded"]);
        assert_eq!(
            Subtitles::pick(languages.clone(), kinds.clone(), "zh-Hans".into()),
            2.0
        );
        assert_eq!(
            Subtitles::pick(languages.clone(), kinds.clone(), "zh-HK".into()),
            3.0
        );
        assert_eq!(
            Subtitles::pick(languages.clone(), kinds.clone(), "en-GB".into()),
            0.0
        );
        assert_eq!(Subtitles::pick(languages, kinds, "de".into()), -1.0);
    }

    #[test]
    fn answers_without_subtitles_list_none() {
        assert!(from_info(&json!({})).is_empty());
        assert!(from_player(&json!({"captions": 3})).is_empty());
    }

    #[test]
    fn uploaded_only_subtitles_are_ordered_by_the_language_of_the_text() {
        let vtt = json!([{"ext": "vtt", "url": "https://example.com/a"}]);
        let tracks = from_info(&json!({
            "title": "Live at the Royal Albert Hall tonight",
            "subtitles": {"ar": vtt, "en": vtt},
        }));
        assert_eq!(tracks[0].language, "en");
    }

    #[test]
    fn a_tracks_id_is_not_its_language_and_two_codes_are_one() {
        let url = "https://s.example/t?lang=en&tlang=zh-Hans";
        assert_eq!(tag_of("zh-Hans-en-uYU", url), "zh-Hans");
        assert_eq!(tag_of("en-GB", "https://s.example/t?lang=en-GB"), "en-GB");
        assert!(speaks("fil", "tl") && speaks("jv", "jw") && speaks("nb", "no"));
    }
}
