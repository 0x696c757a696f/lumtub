//! The words an Explore search is made in (docs/specs/explore-language.md,
//! "Finding candidates"). The zones' keywords are Chinese with some English
//! beside them, which finds Chinese videos: a search in another language
//! goes by their English ([english_of]), cut into the pieces a translation
//! keeps the sense of ([phrases_of]), each put into the language and joined
//! again ([words_of]). [put] does all of it, given the translations known,
//! and names those it lacks; [wider] is what a zone searches next.
//!
//! Every function is linear in the words of one search, which the caller
//! caps.

use std::collections::{HashMap, HashSet};
use std::os::raw::c_char;
use std::sync::LazyLock;

use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Serialize};

use lumtub_extractor::filter::{Language, language_at, reading, title_language};
use lumtub_ffi::{give_json, outside};

/// The zones' keywords in English. Translated one by one from Chinese they
/// lose their sense: 体育 alone is "educazione fisica" where sports are
/// meant.
static PIVOTS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("search_pivots.json")).expect("a test reads the bundled file")
});

/// A search word put the same way in every language, as YouTube titles
/// write it.
pub fn glossary(word: &str) -> Option<&'static str> {
    matches!(word, "直播" | "实况" | "直播间" | "live" | "Live" | "LIVE").then_some("live")
}

/// Lower-case words a search keeps in every language.
const KEPT_WORDS: [&str; 42] = [
    "asmr",
    "bhajan",
    "blender",
    "cosplay",
    "esports",
    "haul",
    "hip",
    "hololive",
    "hop",
    "imam",
    "indie",
    "jazz",
    "khutbah",
    "kirtan",
    "lofi",
    "macos",
    "mandala",
    "manga",
    "metal",
    "mukbang",
    "nasheed",
    "nijisanji",
    "podcast",
    "pop",
    "puja",
    "qawwali",
    "rabbi",
    "rap",
    "rock",
    "seerah",
    "speedrun",
    "swami",
    "tafsir",
    "thangka",
    "startup",
    "tutorial",
    "unboxing",
    "vlog",
    "vtuber",
    "walkthrough",
    "writeup",
    "yoga",
];

/// A letter of the Latin alphabet.
fn latin(c: char) -> bool {
    matches!(c,
        'A'..='Z' | 'a'..='z' | 'ª' | 'º'
        | '\u{c0}'..='\u{2b8}'
        | '\u{1d00}'..='\u{1dbf}'
        | '\u{1e00}'..='\u{1eff}'
        | '\u{2c60}'..='\u{2c7f}'
        | '\u{a720}'..='\u{a7ff}'
        | '\u{ab30}'..='\u{ab6f}'
        | '\u{fb00}'..='\u{fb06}'
        | '\u{ff21}'..='\u{ff3a}'
        | '\u{ff41}'..='\u{ff5a}')
}

/// A letter of a script written without spaces between words
/// (lib/scripts.dart `unspacedScript`).
fn unspaced(c: char) -> bool {
    matches!(c,
        '\u{e00}'..='\u{109f}'
        | '\u{1780}'..='\u{17ff}'
        | '\u{19e0}'..='\u{19ff}'
        | '\u{3040}'..='\u{30ff}'
        | '\u{31f0}'..='\u{31ff}'
        | '\u{3400}'..='\u{9fff}'
        | '\u{aa60}'..='\u{aa7f}'
        | '\u{ac00}'..='\u{d7af}'
        | '\u{f900}'..='\u{faff}')
}

/// Whether [phrase] has letters outside the Latin alphabet
///.
pub fn is_translated(phrase: &str) -> bool {
    phrase.chars().any(|c| c.is_alphabetic() && !latin(c))
}

/// A lower-case word of three letters or more: a common word, not a name.
fn common(word: &str) -> bool {
    let mut letters = word.chars();
    letters.next().is_some_and(|c| c.is_ascii_lowercase())
        && word.len() >= 3
        && letters.all(|c| c.is_ascii_lowercase() || c == '\'' || c == '-')
}

/// Whether [phrase] of a zone's search is put into [language] before it is
/// searched: words in another script always, and for a language other
/// than English, English words as well. A run of names alone (Minecraft,
/// Plato) or of [KEPT_WORDS] is searched as it is.
pub fn translates_into(phrase: &str, language: Language) -> bool {
    if is_translated(phrase) {
        return true;
    }
    if matches!(language, Language::En | Language::Any) {
        return false;
    }
    phrase
        .split_whitespace()
        .any(|word| common(word) && !KEPT_WORDS.contains(&word))
}

/// [query] with the zones' Chinese keywords in English; words searched
/// the same in every language ([glossary]) stay. A keyword whose English
/// the query already has is left out ("AI 论文解读 paper explained" is "AI
/// paper explained"), and so is a word repeated.
pub fn english_of(query: &str) -> String {
    let pivot = |word: &str| glossary(word).is_none().then(|| PIVOTS.get(word)).flatten();
    let words: Vec<&str> = query.split_whitespace().collect();
    let seen: HashSet<String> = words
        .iter()
        .filter(|w| !is_translated(w))
        .map(|w| w.to_lowercase())
        .collect();
    // An English word the query gives beside its Chinese keyword is that
    // keyword's English, not a name: "基督宗教 Christianity" kept as
    // written was taken for a name by a search in Italian.
    let pivoted: HashSet<&str> = words
        .iter()
        .filter_map(|w| pivot(w))
        .flat_map(|english| english.split(' '))
        .filter(|part| *part == part.to_lowercase())
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut kept: HashSet<String> = HashSet::new();
    let mut written: HashSet<String> = HashSet::new();
    for word in words {
        let Some(english) = pivot(word) else {
            let lower = word.to_lowercase();
            if written.insert(lower.clone()) {
                out.push(if pivoted.contains(lower.as_str()) {
                    lower
                } else {
                    word.to_owned()
                });
            }
            continue;
        };
        let parts: Vec<String> = english.split(' ').map(str::to_lowercase).collect();
        if parts.iter().all(|w| seen.contains(w) || kept.contains(w)) {
            continue;
        }
        kept.extend(parts);
        out.push(english.clone());
    }
    out.join(" ")
}

/// Whether keywords no pivot covers go into English before [language]: a
/// zone of the user's own in Chinese put straight into Italian made 体育
/// school PE. Chinese, Japanese and Korean are put into each other
/// directly.
pub fn pivots_through_english(language: Language) -> bool {
    use Language::*;
    !matches!(language, Any | En | Zh | Ja | Ko)
}

/// A phrase still in another script once the pivots are used, which
/// [glossary] does not hold.
fn unpivoted(phrase: &str) -> bool {
    is_translated(phrase) && glossary(phrase).is_none()
}

/// The phrases of [source] still in another script once the pivots are
/// used: a user's own keywords, which go into English first.
pub fn unpivoted_phrases_of(source: &str) -> Vec<String> {
    let mut phrases = phrases_of(source);
    phrases.retain(|p| unpivoted(p));
    phrases
}

/// [source] with [english] in place of its [unpivoted_phrases_of], in
/// order; a phrase with no English stays.
pub fn with_english_of(source: &str, english: &[String]) -> String {
    let mut next = english.iter();
    phrases_of(source)
        .into_iter()
        .filter_map(|phrase| {
            let put = if unpivoted(&phrase) {
                next.next().map_or(phrase, |e| e.trim().to_owned())
            } else {
                phrase
            };
            (!put.is_empty()).then_some(put)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// [query] in the pieces a translation keeps the sense of: each keyword of
/// a script written without spaces alone, as they are listed apart, and
/// each run of words in a spaced script together, since "stand-up comedy
/// live" word by word is "stare in piedi commedia vivere". Latin words and
/// words to translate run apart.
pub fn phrases_of(query: &str) -> Vec<String> {
    let mut phrases = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let mut translated = false;
    for word in query.split_whitespace() {
        let mine = is_translated(word);
        if word.chars().any(unspaced) || glossary(word).is_some() {
            if !run.is_empty() {
                phrases.push(run.join(" "));
                run.clear();
            }
            phrases.push(word.to_owned());
            continue;
        }
        if !run.is_empty() && translated != mine {
            phrases.push(run.join(" "));
            run.clear();
        }
        translated = mine;
        run.push(word);
    }
    if !run.is_empty() {
        phrases.push(run.join(" "));
    }
    phrases
}

/// One search from words translated one by one: each word kept once, as
/// "园艺 gardening" translates to the same word twice (a search finds by
/// words, in any order).
pub fn words_of<S: AsRef<str>>(translated: &[S]) -> String {
    let mut seen = HashSet::new();
    translated
        .iter()
        .flat_map(|words| words.as_ref().split_whitespace())
        .filter(|word| seen.insert(word.to_lowercase()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words added to a search in a language YouTube has no interface in,
/// which otherwise brings its neighbour's videos: Javanese searches found
/// only Indonesian ones, Turkmen only Turkish.
pub fn anchor(language: Language) -> Option<&'static str> {
    use Language::*;
    Some(match language {
        Eo => "Esperanto",
        La => "Latine",
        Jv => "basa Jawa",
        Su => "basa Sunda",
        Ti => "ትግርኛ",
        Tk => "Türkmenistan",
        _ => return None,
    })
}

/// The language the region `gl` searches in, so a zone's words find its
/// own videos; English where Explore offers no language of the region's,
/// none for no region.
pub fn language_of_region(gl: &str) -> Language {
    use Language::*;
    match gl {
        "" => Any,
        "CN" | "TW" | "HK" => Zh,
        "JP" => Ja,
        "KR" => Ko,
        "MY" => Ms,
        "TH" => Th,
        "VN" => Vi,
        "ID" => Id,
        "PH" => Tl,
        "IN" => Hi,
        "PK" => Ur,
        "BD" => Bn,
        "TR" => Tr,
        "IL" => He,
        "SA" | "AE" | "QA" | "KW" | "BH" | "OM" | "JO" | "LB" | "IQ" | "YE" | "EG" | "MA"
        | "DZ" | "TN" | "LY" => Ar,
        "FR" | "BE" | "LU" | "SN" => Fr,
        "DE" | "AT" | "CH" => De,
        "NL" => Nl,
        "ES" | "MX" | "AR" | "CL" | "CO" | "PE" | "VE" | "EC" | "BO" | "PY" | "UY" | "CR"
        | "PA" | "GT" | "HN" | "SV" | "NI" | "DO" | "PR" => Es,
        "PT" | "BR" => Pt,
        "IT" => It,
        "GR" | "CY" => El,
        "SE" => Sv,
        "NO" => No,
        "DK" => Da,
        "FI" => Fi,
        "PL" => Pl,
        "CZ" => Cs,
        "SK" => Sk,
        "BG" => Bg,
        "MK" => Mk,
        "EE" => Et,
        "LV" => Lv,
        "LT" => Lt,
        "GE" => Ka,
        "AZ" => Az,
        "IS" => Is,
        "KH" => Km,
        "LA" => Lo,
        "LK" => Si,
        "NP" => Ne,
        "TZ" => Sw,
        "HU" => Hu,
        "RO" | "MD" => Ro,
        "UA" => Uk,
        "RU" | "BY" | "KZ" => Ru,
        _ => En,
    }
}

/// Whether a video that cannot be asked about, as YouTube refuses, is
/// taken to be in `language` by its listing: its title reads as it, and is no
/// translation as far as `channel`, the name of its channel, tells. A
/// title in Latin letters of a channel named in another script is likely
/// one: YouTube lists Chinese videos with their titles put into English.
pub fn listed_in(title: &str, channel: &str, language: Language) -> bool {
    title_language(title) == language && (is_translated(title) || !is_translated(channel))
}

/// How soon a listed video is asked what it is spoken in, `language` being
/// looked for: the lower, the likelier it is. Few can be asked at once and
/// each costs a request, so the likely ones go first. It never decides: a
/// listing's titles are often machine translations.
pub fn doubt(title: &str, channel: &str, language: Language) -> u8 {
    match reading(title) {
        // A name of several words is mostly in the language of its videos;
        // "The Art of Thinking" lists its English ones in every language.
        (read, _) if read == language => {
            let named = channel.split_whitespace().nth(1).is_some();
            u8::from(!(named && title_language(channel) == language))
        }
        (_, false) => 2,
        (_, true) => 3,
    }
}

/// The upload period a search for news keeps to unless another is picked:
/// "week", or "year" for its documentaries and investigations; none for a
/// search that is not for news. Read from the zones' own words, before they
/// are put into another language.
pub fn news_period(query: &str) -> Option<&'static str> {
    let query = query.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| query.contains(w));
    if has(&["新闻纪录", "news documentary", "调查报道", "investigative"]) {
        return Some("year");
    }
    let news = query.split_whitespace().any(|w| w == "news")
        || has(&["新闻", "新聞", "时事", "時事", "社会热点"]);
    news.then_some("week")
}

/// The phrases of the bundled file `text` in the language `target`
/// (assets/search_phrases.json: the phrase list once, then each
/// language's translations in its order, "" for none). Only that
/// language's are read into memory.
pub fn bundled_in(text: &str, target: &str) -> HashMap<String, String> {
    struct Wanted<'a>(&'a str);
    impl<'de> Visitor<'de> for Wanted<'_> {
        type Value = (Vec<String>, Vec<String>);

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("the phrases and their translations by language")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let (mut phrases, mut translated) = (Vec::new(), Vec::new());
            while let Some(key) = map.next_key::<String>()? {
                if key == "phrases" {
                    phrases = map.next_value()?;
                } else if key == self.0 {
                    translated = map.next_value()?;
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok((phrases, translated))
        }
    }
    let mut file = serde_json::Deserializer::from_str(text);
    let Ok((phrases, translated)) = file.deserialize_map(Wanted(target)) else {
        return HashMap::new();
    };
    if target == "phrases" || phrases.len() != translated.len() {
        return HashMap::new();
    }
    phrases
        .into_iter()
        .zip(translated)
        .filter(|(_, t)| !t.is_empty())
        .collect()
}

/// The most searches [put] makes at once, and the longest request read.
const SEARCHES_MOST: usize = 64;
const MAX_REQUEST: usize = 1 << 20;

/// Searches to put into a language, and the translations known so far.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Search {
    pub queries: Vec<String>,
    /// The language's number ([Language]).
    pub language: u32,
    /// Traditional Chinese characters, for Taiwan and Hong Kong.
    pub traditional: bool,
    /// Phrases in English, and in the language.
    pub english: HashMap<String, String>,
    pub translated: HashMap<String, String>,
}

/// The searches as far as the translations known go, and the phrases still
/// wanted: first those in English, which decide the rest.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Put {
    pub words: Vec<String>,
    pub english: Vec<String>,
    pub translate: Vec<String>,
}

/// A zone's searches in the language picked. A search already in it stays
/// as it is; a phrase whose translation is not known is searched as written.
pub fn put(search: &Search) -> Put {
    let language = language_at(search.language).unwrap_or(Language::Any);
    let asks = |phrase: &str| translates_into(phrase, language) && glossary(phrase).is_none();
    let mut out = Put::default();
    let mut wanted = HashSet::new();
    for query in search.queries.iter().take(SEARCHES_MOST) {
        if query.trim().is_empty() || (!search.traditional && title_language(query) == language) {
            out.words.push(query.clone());
            continue;
        }
        let mut source = if search.traditional {
            query.clone()
        } else {
            english_of(query)
        };
        if !search.traditional && pivots_through_english(language) {
            let own = unpivoted_phrases_of(&source);
            let english: Vec<String> = own
                .iter()
                .filter_map(|p| search.english.get(p).cloned())
                .collect();
            if english.len() < own.len() {
                for phrase in own {
                    if !search.english.contains_key(&phrase) && !out.english.contains(&phrase) {
                        out.english.push(phrase);
                    }
                }
            } else if !own.is_empty() {
                source = with_english_of(&source, &english);
            }
        }
        let phrases = phrases_of(&source);
        if !phrases.iter().any(|p| asks(p)) && source == *query {
            out.words.push(source);
            continue;
        }
        let words: Vec<&str> = phrases
            .iter()
            .map(|phrase| {
                if let Some(word) = glossary(phrase) {
                    return word;
                }
                if !asks(phrase) {
                    return phrase;
                }
                if let Some(known) = search.translated.get(phrase) {
                    return known;
                }
                if wanted.insert(phrase.clone()) {
                    out.translate.push(phrase.clone());
                }
                phrase
            })
            .collect();
        let words = words_of(&words);
        out.words.push(if words.is_empty() {
            query.clone()
        } else {
            words
        });
    }
    out
}

/// A zone, or a sub-category of it, as it is searched.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Zone {
    /// What is searched first, with the filters' words.
    pub query: String,
    /// The zone's own words, the sub-category's around the one shown, and
    /// the zone's sub-categories' when the whole zone is shown.
    pub topic: String,
    pub sub: Option<String>,
    pub subs: Vec<String>,
    /// The words of the type and viewpoint filters.
    pub filters: String,
    /// Whether a language is picked.
    pub language: bool,
}

/// Wider searches than the zone's, the narrowest first, read once it runs
/// out: the sub-category's, then the zone's, then the zone's without the
/// filters' words. With a language picked, the zone's own words put into it
/// may find few videos or none ("知识 科普" as "conoscenza Scienza
/// popolare" found none in a month, seen on 2026-11-16): the whole zone
/// then goes on with its sub-categories'.
pub fn wider(zone: &Zone) -> Vec<String> {
    let filtered = |query: &str| format!("{query} {}", zone.filters).trim().to_owned();
    let subs = zone
        .subs
        .iter()
        .take(SEARCHES_MOST)
        .filter(|_| zone.language);
    let mut seen = HashSet::from([zone.query.trim().to_owned()]);
    zone.sub
        .iter()
        .map(|sub| filtered(sub))
        .chain([filtered(&zone.topic), zone.topic.trim().to_owned()])
        .chain(subs.map(|sub| filtered(sub)))
        .filter(|query| !query.is_empty() && seen.insert(query.clone()))
        .collect()
}

/// [put] for a JSON [Search], as a JSON [Put]; null when the request does
/// not read or is longer than [MAX_REQUEST]. Free the answer with
/// `lumtub_string_free`. Any thread may call it.
///
/// # Safety
/// `request` points to `length` bytes of UTF-8 that stay valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_search_words(request: *const u8, length: usize) -> *mut c_char {
    if length > MAX_REQUEST {
        return std::ptr::null_mut();
    }
    // SAFETY: `request` points to `length` readable bytes, per this function's `# Safety`.
    let text = unsafe { outside(request, length) };
    serde_json::from_str::<Search>(text)
        .map_or(std::ptr::null_mut(), |search| give_json(&put(&search)))
}

/// [wider] for a JSON [Zone], as a JSON list; null when the request does
/// not read or is longer than [MAX_REQUEST]. Free the answer with
/// `lumtub_string_free`. Any thread may call it.
///
/// # Safety
/// `request` points to `length` bytes of UTF-8 that stay valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_search_wider(request: *const u8, length: usize) -> *mut c_char {
    if length > MAX_REQUEST {
        return std::ptr::null_mut();
    }
    // SAFETY: `request` points to `length` readable bytes, per this function's `# Safety`.
    let text = unsafe { outside(request, length) };
    serde_json::from_str::<Zone>(text).map_or(std::ptr::null_mut(), |zone| give_json(&wider(&zone)))
}

/// A video as a listing shows it, for [lumtub_listed_in].
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Listed {
    title: String,
    channel: String,
    language: u32,
}

/// [listed_in] for the JSON request `{title, channel, language}`; false
/// when it does not read. Any thread may call it.
///
/// # Safety
/// `request` points to `length` bytes of UTF-8 that stay valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_listed_in(request: *const u8, length: usize) -> bool {
    if length > MAX_REQUEST {
        return false;
    }
    // SAFETY: `request` points to `length` readable bytes, per this function's `# Safety`.
    let text = unsafe { outside(request, length) };
    serde_json::from_str::<Listed>(text).is_ok_and(|listed| {
        language_at(listed.language)
            .is_some_and(|language| listed_in(&listed.title, &listed.channel, language))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_are_cut_where_a_translation_keeps_their_sense() {
        assert_eq!(phrases_of("มวยไทย สด"), ["มวยไทย", "สด"]);
        assert_eq!(
            phrases_of("живая музыка Blender"),
            ["живая музыка", "Blender"]
        );
        assert_eq!(
            phrases_of("游戏 直播 Minecraft"),
            ["游戏", "直播", "Minecraft"]
        );
        assert_eq!(phrases_of("科技 数码 评测"), ["科技", "数码", "评测"]);
        assert_eq!(
            phrases_of("stand-up comedy live"),
            ["stand-up comedy", "live"]
        );
        assert_eq!(
            phrases_of("议会 国会 parliament live"),
            ["议会", "国会", "parliament", "live"]
        );
        assert_eq!(
            phrases_of(" ゲーム 実況  live stream "),
            ["ゲーム", "実況", "live", "stream"]
        );
        assert!(
            !phrases_of("blender 3D modeling live")
                .iter()
                .any(|p| is_translated(p))
        );
    }

    #[test]
    fn english_words_are_translated_too_but_names_are_not() {
        let italian = |query: &str| -> Vec<String> {
            let mut phrases = phrases_of(query);
            phrases.retain(|p| translates_into(p, Language::It));
            phrases
        };
        assert_eq!(
            italian("哲学 philosophy lecture"),
            ["哲学", "philosophy lecture"]
        );
        assert_eq!(
            italian("Presocratic philosophers"),
            ["Presocratic philosophers"]
        );
        assert_eq!(italian("游戏 直播 Minecraft"), ["游戏", "直播"]);
        assert!(italian("Minecraft speedrun vlog").is_empty());
        assert!(!translates_into("philosophy lecture", Language::En));
        assert!(translates_into("哲学", Language::En));
    }

    #[test]
    fn translated_words_are_searched_once_each() {
        assert_eq!(words_of(&["giardinaggio", "giardinaggio"]), "giardinaggio");
        assert_eq!(
            words_of(&["tavola rotonda", "discussione", "Tavola rotonda ", ""]),
            "tavola rotonda discussione"
        );
        assert_eq!(
            words_of(&["forma fisica", "live", "forma fisica dal vivo"]),
            "forma fisica live dal vivo"
        );
    }

    #[test]
    fn chinese_keywords_go_by_their_english() {
        assert_eq!(
            english_of("后端 backend Java Go"),
            "back-end backend Java Go"
        );
        assert_eq!(english_of("基督宗教 Christianity"), "christianity");
        assert!(translates_into(
            &phrases_of(&english_of("基督宗教 Christianity"))[0],
            Language::It
        ));
        assert_eq!(english_of("天主教 Catholic"), "catholic");
        assert_eq!(english_of("体育 直播"), "sports 直播");
        assert_eq!(
            english_of("AI 论文解读 paper explained"),
            "AI paper explained"
        );
        assert_eq!(english_of("聊天 直播 just chatting"), "直播 just chatting");
        assert_eq!(
            english_of("妇产科学 lecture"),
            "obstetrics and gynecology lecture"
        );
        assert_eq!(
            words_of(&phrases_of(&english_of("健身 训练 workout"))),
            "fitness training workout"
        );
    }

    #[test]
    fn keywords_no_pivot_covers_go_into_english_first() {
        let source = "攀岩 直播 bouldering 中世纪 历史";
        assert_eq!(unpivoted_phrases_of(source), ["攀岩", "中世纪", "历史"]);
        let english = ["rock climbing", "medieval", "history"].map(str::to_owned);
        assert_eq!(
            with_english_of(source, &english),
            "rock climbing 直播 bouldering medieval history"
        );
        assert!(pivots_through_english(Language::It));
        assert!(!pivots_through_english(Language::Ja));
    }

    #[test]
    fn a_listing_tells_its_language_where_youtube_does_not() {
        let english = |title, channel| listed_in(title, channel, Language::En);
        assert!(english(
            "What is the history of Christianity",
            "Epic History"
        ));
        assert!(!english("什么是基督教", "Discover Christianity"));
        assert!(!english(
            "The history of Christianity explained",
            "信仰的咖啡"
        ));
        assert!(!english("La storia del cristianesimo in Italia", "Storia"));
        assert!(listed_in(
            "什么是基督教",
            "Discover Christianity",
            Language::Zh
        ));
        assert!(listed_in("История христианства", "Лекторий", Language::Ru));
    }

    fn known(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    #[test]
    fn a_search_names_the_translations_it_lacks_and_goes_with_those_it_has() {
        let mut search = Search {
            queries: vec!["基督宗教 Christianity".into(), "攀岩 直播".into()],
            language: Language::It as u32,
            ..Search::default()
        };
        let first = put(&search);
        assert_eq!(first.english, ["攀岩"]);
        assert_eq!(first.words, ["christianity", "攀岩 live"]);
        search.english = known(&[("攀岩", "rock climbing")]);
        let second = put(&search);
        assert!(second.english.is_empty());
        assert_eq!(second.translate, ["christianity", "rock climbing"]);
        search.translated = known(&[
            ("christianity", "cristianesimo"),
            ("rock climbing", "arrampicata"),
        ]);
        let last = put(&search);
        assert_eq!(last.words, ["cristianesimo", "arrampicata live"]);
        assert!(last.translate.is_empty());
    }

    #[test]
    fn a_search_in_the_language_or_of_names_stays() {
        let search = |query: &str, language, traditional| {
            put(&Search {
                queries: vec![query.into()],
                language: language as u32,
                traditional,
                ..Search::default()
            })
        };
        assert_eq!(
            search("Minecraft", Language::It, false).words,
            ["Minecraft"]
        );
        assert_eq!(search("", Language::It, false).words, [""]);
        let chinese = search("科技 数码", Language::Zh, false);
        assert_eq!(chinese.words, ["科技 数码"]);
        assert!(chinese.translate.is_empty());
        let taiwan = search("科技 数码", Language::Zh, true);
        assert_eq!(taiwan.translate, ["科技", "数码"]);
        assert_eq!(
            search("体育 直播", Language::En, false).words,
            ["sports live"]
        );
    }

    #[test]
    fn a_zone_that_runs_out_goes_on_with_wider_searches() {
        let mut zone = Zone {
            query: "知识 科普".into(),
            topic: "知识 科普".into(),
            subs: vec!["科普".into(), "历史 纪录片".into()],
            ..Zone::default()
        };
        assert!(wider(&zone).is_empty(), "the zone in its own words");
        zone.language = true;
        assert_eq!(wider(&zone), ["科普", "历史 纪录片"]);
        let leaf = Zone {
            query: "罗马 历史 纪录片 讲座".into(),
            topic: "知识 科普".into(),
            sub: Some("历史 纪录片".into()),
            filters: "讲座".into(),
            ..Zone::default()
        };
        assert_eq!(
            wider(&leaf),
            ["历史 纪录片 讲座", "知识 科普 讲座", "知识 科普"]
        );
    }

    #[test]
    fn the_requests_are_read_with_limits() {
        // SAFETY: each request is a live string of the length given, and each answer came from
        // `CString::into_raw` and is taken back once.
        unsafe {
            let ask = |request: &str| {
                let out = lumtub_search_words(request.as_ptr(), request.len());
                (!out.is_null()).then(|| std::ffi::CString::from_raw(out).into_string().unwrap())
            };
            assert_eq!(
                ask(r#"{"queries":["天主教 Catholic"],"language":4}"#).unwrap(),
                r#"{"words":["catholic"],"english":[],"translate":[]}"#
            );
            assert!(ask("not JSON").is_none());
            assert!(ask(&" ".repeat(MAX_REQUEST + 1)).is_none());
            let zone = r#"{"query":"a b","topic":"a"}"#;
            let out = lumtub_search_wider(zone.as_ptr(), zone.len());
            assert_eq!(
                std::ffi::CString::from_raw(out).to_str().unwrap(),
                r#"["a"]"#
            );
            let listed = r#"{"title":"What is Christianity","channel":"History","language":4}"#;
            assert!(lumtub_listed_in(listed.as_ptr(), listed.len()));
            assert!(!lumtub_listed_in(listed.as_ptr(), 3));
        }
    }

    #[test]
    fn a_region_searches_in_its_language() {
        assert_eq!(language_of_region(""), Language::Any);
        assert_eq!(language_of_region("IT"), Language::It);
        assert_eq!(language_of_region("TW"), Language::Zh);
        assert_eq!(language_of_region("US"), Language::En);
        assert_eq!(anchor(Language::La), Some("Latine"));
        assert_eq!(anchor(Language::It), None);
    }

    #[test]
    fn the_bundled_phrases_are_read_for_one_language() {
        let file = r#"{"phrases":["a","b","c"],"it":["uno","","tre"],"fr":["un","deux"]}"#;
        let italian = bundled_in(file, "it");
        assert_eq!(italian.len(), 2);
        assert_eq!(italian["a"], "uno");
        assert_eq!(italian["c"], "tre");
        assert!(bundled_in(file, "fr").is_empty());
        assert!(bundled_in(file, "phrases").is_empty());
        assert!(bundled_in(file, "de").is_empty());
        assert!(bundled_in("not the file", "it").is_empty());
    }

    #[test]
    fn likely_videos_are_asked_about_first() {
        let doubt = |title, channel| doubt(title, channel, Language::Fr);
        let sure = doubt(
            "Les plus beaux villages de la France",
            "Les voyages de Paul",
        );
        let titled = doubt("Les plus beaux villages de la France", "TravelTube");
        let unread = doubt("Minecraft Speedrun", "TravelTube");
        let other = doubt("Die schönsten Städte und ihre Geschichte", "TravelTube");
        assert_eq!([sure, titled, unread, other], [0, 1, 2, 3]);
    }

    #[test]
    fn only_searches_for_news_keep_to_a_period() {
        for query in [
            "新闻",
            "社会热点",
            "AI 新闻 AI news",
            "Italy news",
            "Vatican News 梵蒂冈",
        ] {
            assert_eq!(news_period(query), Some("week"), "{query}");
        }
        for query in [
            "新闻纪录 news documentary",
            "调查报道 investigative journalism",
        ] {
            assert_eq!(news_period(query), Some("year"), "{query}");
        }
        for query in ["科普", "newsies musical", "documentary 纪录片", ""] {
            assert_eq!(news_period(query), None, "{query}");
        }
    }
}
