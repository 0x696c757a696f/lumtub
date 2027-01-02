//! The language a candidate video is spoken in (lib/video_languages.dart
//! `VideoLanguages.only`): its own `/player` answer tells by its original
//! audio or its automatic captions, else by its title and description when
//! these are not a translation (`lumtub_extractor::innertube::spoken_language`).
//! What audio or captions told is kept in `cache/heard_languages_2.json`,
//! the file the Flutter app keeps, so a video is asked about once; the
//! subtitle tracks of an answer are kept two hours for the pass that reads
//! them. Asked one `/player` request a video, [PARALLEL] at once.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_discover::wander::parse_time;
use lumtub_extractor::filter::Language;
use lumtub_extractor::innertube::{Spoken as Read, spoken_language};
use serde_json::{Map, Value, json};
use tokio::sync::Semaphore;

use crate::learning_store::{read_object, write_atomic};
use crate::search::{self, VideoSummary};
use crate::subtitles::{Kind, Track, from_player};
use crate::youtube::{App, Unanswered, player_for_list};

/// Lookups running at once: phones, on mobile networks and shared
/// addresses, ask half as many.
pub(crate) const PARALLEL: usize = if cfg!(any(target_os = "ios", target_os = "android")) {
    4
} else {
    8
};
/// Answers kept on disk, and those without audio or captions kept this run.
const KEPT: usize = 20_000;
const UNHEARD_KEPT: usize = 5000;
/// How long subtitle tracks stay usable: their addresses stop working after
/// some hours.
const TRACKS_FOR: Duration = Duration::from_secs(2 * 3600);
const TRACKS_KEPT: usize = 1000;
/// Videos of a channel heard, all in one language, before its other videos
/// are taken to be in it too.
const CHANNEL_SURE: i64 = 3;
/// No video is asked about for this long after YouTube left the video out of
/// half of the last twenty answers.
const REST: Duration = Duration::from_secs(600);
const SAVE_AFTER: Duration = Duration::from_secs(5);

/// What a video is spoken in, as the core reads it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spoken {
    /// Explore's index of the language: 0 when nothing tells, -1 for one
    /// explore does not offer.
    pub language: i64,
    /// The uploader's own title.
    pub title: String,
    /// What told: audio, captions, text or guess.
    pub source: String,
    /// For a guess: the languages that write its script.
    pub alike: Vec<i64>,
}

impl Spoken {
    fn by_text(&self) -> bool {
        self.source == "text" || self.source == "guess"
    }

    /// Told by the video's audio or automatic captions, not its text.
    pub fn heard(&self) -> bool {
        self.source == "audio" || self.source == "captions"
    }

    /// Whether a video listed as `listed` and answered with this is shown
    /// for the language at `target` (explore's index): audio or captions
    /// decide when there are any; otherwise the texts do, and only when the
    /// title is not a translation, the same as listed.
    pub fn passes(&self, target: i64, listed: &str) -> bool {
        if self.heard() {
            return self.language == target;
        }
        let read = match self.source.as_str() {
            "text" => self.language == target,
            "guess" => self.language == target || self.alike.contains(&target),
            _ => false,
        };
        read && self.title.trim() == listed.trim()
    }

    fn to_json(&self) -> Value {
        let mut out =
            json!({"language": self.language, "title": self.title, "source": self.source});
        if !self.alike.is_empty() {
            out["alike"] = json!(self.alike);
        }
        out
    }

    fn from_json(value: &Value) -> Option<Spoken> {
        Some(Spoken {
            language: value.get("language").and_then(Value::as_i64).unwrap_or(0),
            title: value.get("title")?.as_str()?.to_owned(),
            source: value
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or("audio")
                .to_owned(),
            alike: value
                .get("alike")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .collect(),
        })
    }
}

/// Explore's index of a learning language, for [Spoken::language].
pub(crate) fn index_of(language: &str) -> Option<i64> {
    named(language).map(|l| l as i64)
}

pub(crate) fn named(language: &str) -> Option<Language> {
    Some(match language {
        "zh" => Language::Zh,
        "ja" => Language::Ja,
        "ko" => Language::Ko,
        "en" => Language::En,
        "es" => Language::Es,
        "fr" => Language::Fr,
        "de" => Language::De,
        "pt" => Language::Pt,
        "ru" => Language::Ru,
        "it" => Language::It,
        "pl" => Language::Pl,
        _ => return None,
    })
}

#[derive(Default)]
struct Cache {
    loaded: bool,
    /// Below zero: how often the other apps were asked and told nothing.
    others_told: i32,
    /// The app asked first: the one that last told where another did not.
    first: App,
    known: HashMap<String, Spoken>,
    order: VecDeque<String>,
    published: HashMap<String, i64>,
    /// Exact view counts, for this run.
    views: HashMap<String, i64>,
    unheard: HashMap<String, Spoken>,
    unheard_order: VecDeque<String>,
    /// When the videos told by their texts were asked, in seconds since 1970.
    text_at: HashMap<String, i64>,
    channel_of: HashMap<String, String>,
    /// How many known videos of each channel are spoken in each language.
    channels: HashMap<String, HashMap<i64, i64>>,
    tracks: HashMap<String, (Instant, Vec<Track>)>,
    tracks_order: VecDeque<String>,
    resting: Option<Instant>,
    recent: VecDeque<bool>,
}

/// How long an answer told by a video's texts is kept, in seconds.
const TEXT_KEPT_FOR: i64 = 7 * 24 * 60 * 60;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The file of the answers told by texts, beside [file].
fn text_file() -> Option<std::path::PathBuf> {
    file().map(|path| path.with_file_name("heard_languages_text.json"))
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);
static LOOKUPS: Semaphore = Semaphore::const_new(PARALLEL);
static SAVING: AtomicBool = AtomicBool::new(false);

fn file() -> Option<std::path::PathBuf> {
    crate::ytdlp::app_root().map(|root| root.join("cache").join("heard_languages_2.json"))
}

fn cache() -> MutexGuard<'static, Cache> {
    let mut cache = CACHE.lock().expect("lock poisoned by a panic");
    if !cache.loaded {
        cache.loaded = true;
        if let Some(path) = file() {
            for (id, value) in read_object(&path).iter().take(KEPT) {
                let Some(spoken) = Spoken::from_json(value).filter(Spoken::heard) else {
                    continue;
                };
                if let Some(channel) = value.get("channel").and_then(Value::as_str) {
                    cache.count(id, channel, spoken.language);
                }
                if let Some(at) = value.get("published").and_then(Value::as_i64) {
                    cache.published.insert(id.clone(), at);
                }
                cache.order.push_back(id.clone());
                cache.known.insert(id.clone(), spoken);
            }
        }
        if let Some(path) = text_file() {
            cache.load_texts(&read_object(&path), now());
        }
    }
    cache
}

impl Cache {
    fn count(&mut self, id: &str, channel: &str, language: i64) {
        self.channel_of.insert(id.to_owned(), channel.to_owned());
        *self
            .channels
            .entry(channel.to_owned())
            .or_default()
            .entry(language)
            .or_default() += 1;
    }

    fn forget(&mut self, id: &str) {
        self.published.remove(id);
        self.views.remove(id);
        let language = self.known.remove(id).map(|s| s.language);
        let channel = self.channel_of.remove(id);
        if let (Some(language), Some(channel)) = (language, channel)
            && let Some(counts) = self.channels.get_mut(&channel)
        {
            let left = counts.entry(language).or_insert(1);
            *left -= 1;
            if *left <= 0 {
                counts.remove(&language);
            }
            if counts.is_empty() {
                self.channels.remove(&channel);
            }
        }
    }

    /// Keeps the views and publish day a `/player` answer of `id` gives, in
    /// any language it was asked in.
    fn facts_of(&mut self, id: &str, player: &Value) {
        if let Some(views) = player
            .pointer("/videoDetails/viewCount")
            .and_then(Value::as_str)
            .and_then(|v| v.parse().ok())
        {
            self.views.insert(id.to_owned(), views);
        }
        if let Some(at) = player
            .pointer("/microformat/playerMicroformatRenderer/publishDate")
            .and_then(Value::as_str)
            .and_then(parse_time)
        {
            self.published.insert(id.to_owned(), at);
        }
    }

    /// `video` with the views of its answer, exact where a listing may have
    /// written them in a way read wrongly, and its publish day where the
    /// listing lacks it.
    fn give_facts(&self, video: &mut VideoSummary, language: &str) {
        if video.live || video.starts.is_some() {
            return;
        }
        if let Some(&views) = self.views.get(&video.id)
            && video.views != Some(views as f64)
        {
            video.views = Some(views as f64);
            video.count = search::format_count(views as f64, language);
        }
        if video.published.is_none()
            && let Some(&at) = self.published.get(&video.id)
        {
            video.published = Some(at as f64);
        }
    }

    /// The language every video heard of `channel` is spoken in, once at
    /// least [CHANNEL_SURE] were; none while that is not plain.
    fn channel_speaks(&self, channel: &str) -> Option<i64> {
        let counts = self.channels.get(channel)?;
        let mut all = counts.iter();
        match (all.next(), all.next()) {
            (Some((language, count)), None) if *count >= CHANNEL_SURE => Some(*language),
            _ => None,
        }
    }

    /// Takes the answers in [saved] that were told by texts in the last week.
    fn load_texts(&mut self, saved: &Map<String, Value>, now: i64) {
        for (id, value) in saved.iter().take(UNHEARD_KEPT) {
            let at = value.get("at").and_then(Value::as_i64).unwrap_or(0);
            let Some(spoken) = Spoken::from_json(value).filter(Spoken::by_text) else {
                continue;
            };
            if at >= now - TEXT_KEPT_FOR {
                self.text_at.insert(id.clone(), at);
                self.unheard_order.push_back(id.clone());
                self.unheard.insert(id.clone(), spoken);
            }
        }
    }

    fn texts(&self) -> String {
        let mut out = Map::new();
        for (id, at) in &self.text_at {
            if let Some(spoken) = self.unheard.get(id) {
                let mut value = spoken.to_json();
                value["at"] = json!(at);
                out.insert(id.clone(), value);
            }
        }
        Value::Object(out).to_string()
    }

    fn text(&self) -> String {
        let mut out = Map::new();
        for (id, spoken) in &self.known {
            let mut value = spoken.to_json();
            if let Some(channel) = self.channel_of.get(id) {
                value["channel"] = json!(channel);
            }
            if let Some(at) = self.published.get(id) {
                value["published"] = json!(at);
            }
            out.insert(id.clone(), value);
        }
        Value::Object(out).to_string()
    }
}

/// Writes the answers a moment after the first new one.
fn changed() {
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(SAVE_AFTER);
        SAVING.store(false, Ordering::Release);
        let (heard, told) = {
            let cache = cache();
            (cache.text(), cache.texts())
        };
        for (path, text) in [(file(), heard), (text_file(), told)] {
            if let Some(path) = path
                && let Err(e) = write_atomic(&path, &text)
            {
                crate::app_warn!("Could not save video languages: {e}");
            }
        }
    });
}

/// The subtitle tracks of the last answer for `id`, if it came in the last
/// two hours.
pub(crate) fn tracks(id: &str) -> Option<Vec<Track>> {
    let cache = cache();
    let (at, tracks) = cache.tracks.get(id)?;
    (at.elapsed() < TRACKS_FOR).then(|| tracks.clone())
}

/// How many times in a row the other apps may tell nothing before only one
/// video in as many asks them (`_othersGiveUp`): most videos in many
/// languages have no automatic captions in any app.
const OTHERS_GIVE_UP: i32 = 20;

fn told(read: &Read) -> bool {
    matches!(read.source, "audio" | "captions")
}

/// An answer with the uploader's title, then one that plays, is the better.
fn rank(read: &Read) -> u8 {
    u8::from(!read.title.is_empty()) * 2 + u8::from(read.playable)
}

fn ask_others(read: &Option<Read>) -> bool {
    // A title only guessed at is never left to.
    let whole = read
        .as_ref()
        .is_some_and(|r| rank(r) == 3 && r.source != "guess");
    let mut cache = cache();
    if !whole || cache.others_told > -OTHERS_GIVE_UP {
        return true;
    }
    cache.others_told -= 1;
    cache.others_told % OTHERS_GIVE_UP == 0
}

/// The tracks that are a video's own: no machine translation.
pub(crate) fn own_tracks(player: &Value) -> Vec<Track> {
    from_player(player)
        .into_iter()
        .filter(|t| t.kind != Kind::Translated)
        .collect()
}

fn keep_tracks(cache: &mut Cache, id: &str, found: Vec<Track>) {
    // An answer that lists none may only hold them back: another's is not
    // overwritten by it.
    if found.is_empty() && cache.tracks.contains_key(id) {
        return;
    }
    cache.tracks.remove(id);
    cache.tracks_order.retain(|v| v != id);
    cache.tracks.insert(id.to_owned(), (Instant::now(), found));
    cache.tracks_order.push_back(id.to_owned());
    while cache.tracks_order.len() > TRACKS_KEPT {
        if let Some(oldest) = cache.tracks_order.pop_front() {
            cache.tracks.remove(&oldest);
        }
    }
}

/// Counts an answer, and rests when YouTube left the video out of half of
/// the last twenty.
fn answered(cache: &mut Cache, with_video: bool) {
    cache.recent.push_back(with_video);
    if cache.recent.len() > 20 {
        cache.recent.pop_front();
    }
    if cache.recent.len() == 20 && cache.recent.iter().filter(|v| !**v).count() >= 10 {
        cache.recent.clear();
        cache.resting = Some(Instant::now() + REST);
        crate::app_warn!(
            "Video languages: YouTube left the video out of half of the last 20 answers; asking none for {} minutes",
            REST.as_secs() / 60
        );
    }
}

/// Whether no video is asked about for now, YouTube having refused.
fn resting(cache: &Cache) -> bool {
    crate::list_lookups::resting() || cache.resting.is_some_and(|until| Instant::now() < until)
}

/// Whether no video is asked about for now.
pub(crate) fn rests() -> bool {
    resting(&cache())
}

/// Puts on `videos` what their answers said of their views and publish
/// day, the counts written for `language`.
pub(crate) fn with_facts(videos: &mut [VideoSummary], language: &str) {
    let cache = cache();
    for video in videos {
        cache.give_facts(video, language);
    }
}

/// The language of video `id` of `channel` (empty when the listing gave
/// none); none when it could not be asked.
async fn spoken(id: &str, channel: &str) -> Option<Spoken> {
    {
        let mut cache = cache();
        if let Some(found) = cache.known.get(id).cloned() {
            if !channel.is_empty() && !cache.channel_of.contains_key(id) {
                cache.count(id, channel, found.language);
            }
            return Some(found);
        }
        if let Some(found) = cache.unheard.get(id) {
            return Some(found.clone());
        }
        // YouTube stopped answering for now: asking more would only keep it
        // refusing, playback included.
        if resting(&cache) {
            return None;
        }
    }
    let _turn = LOOKUPS.acquire().await.ok()?;
    let first = cache().first;
    let mut read: Option<Read> = None;
    let mut answers = Vec::new();
    // Each app until one tells by captions or audio: YouTube gives them to
    // one and leaves them out for another, and which one changes.
    for app in App::from_first(first) {
        if !answers.is_empty() && !ask_others(&read) {
            break;
        }
        let answer = match player_for_list(id, app).await {
            Ok(answer) => answer,
            Err(Unanswered::Failed) => continue,
            // What an app told before stands.
            Err(Unanswered::Refused) if read.is_some() => break,
            Err(Unanswered::Refused) => return None,
        };
        let next = spoken_language(&answer);
        answers.push(answer);
        if next.as_ref().is_some_and(told) {
            read = next;
            if app != first {
                crate::app_info!(
                    "Video languages: the {app:?} app tells by captions or audio where the {first:?} app does not; asking it first"
                );
                let mut cache = cache();
                cache.first = app;
                cache.others_told = 0;
            }
            break;
        }
        if read.is_some() && next.is_some() {
            cache().others_told -= 1;
        }
        if next.as_ref().map(rank) > read.as_ref().map(rank) {
            read = next;
        }
    }
    let mut cache = cache();
    answered(&mut cache, read.is_some());
    let read = read?;
    for answer in answers.iter().rev() {
        cache.facts_of(id, answer);
    }
    // An app that lists none may only hold them back.
    let tracks = answers.iter().map(own_tracks).find(|t| !t.is_empty());
    keep_tracks(&mut cache, id, tracks.unwrap_or_default());
    let found = Spoken {
        language: match read.language {
            None => 0,
            Some(Language::Any) => -1,
            Some(other) => other as i64,
        },
        title: read.title,
        source: read.source.to_owned(),
        alike: read.alike.iter().map(|l| *l as i64).collect(),
    };
    if found.heard() {
        if cache.known.len() >= KEPT
            && let Some(oldest) = cache.order.pop_front()
        {
            cache.forget(&oldest);
        }
        if !channel.is_empty() {
            cache.count(id, channel, found.language);
        }
        cache.order.push_back(id.to_owned());
        cache.known.insert(id.to_owned(), found.clone());
        changed();
    } else {
        if cache.unheard.len() >= UNHEARD_KEPT
            && let Some(oldest) = cache.unheard_order.pop_front()
        {
            cache.unheard.remove(&oldest);
            cache.text_at.remove(&oldest);
            cache.published.remove(&oldest);
            cache.views.remove(&oldest);
        }
        cache.unheard_order.push_back(id.to_owned());
        cache.unheard.insert(id.to_owned(), found.clone());
        if found.by_text() {
            cache.text_at.insert(id.to_owned(), now());
            changed();
        }
    }
    Some(found)
}

/// What the check made of one video.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Checked {
    /// The uploader's own title; empty when the video was not told.
    pub title: String,
    /// Spoken in the language: kept.
    pub kept: bool,
    /// Told by audio or captions.
    pub heard: bool,
    /// Left out without asking, as its channel is plainly in another language.
    pub by_channel: bool,
    /// Not told, as YouTube refuses and no video is asked about for now.
    pub unanswered: bool,
    /// What told, and which language, for the log: "captions fr".
    pub by: String,
}

/// The language at explore's `index` as the log names it.
fn code_at(index: i64) -> String {
    let language = u32::try_from(index)
        .ok()
        .and_then(lumtub_extractor::filter::language_at)
        .filter(|l| *l != Language::Any);
    language.map_or_else(|| "?".to_owned(), |l| format!("{l:?}").to_ascii_lowercase())
}

/// Whether the videos heard of `channel` were all in the language at
/// `target`, or none was; none when they differ or none was heard.
pub(crate) fn channel_heard_in(channel: &str, target: i64) -> Option<bool> {
    let cache = cache();
    let counts = cache.channels.get(channel)?;
    match (counts.contains_key(&target), counts.len()) {
        (true, 1) => Some(true),
        (false, 1..) => Some(false),
        _ => None,
    }
}

/// Whether `video`, listed in the language wanted, is spoken in the one at
/// `target` (explore's index). A video its answer does not tell, of a
/// channel whose videos were all heard in the language, is in it too.
pub(crate) async fn check(video: &VideoSummary, target: i64) -> Checked {
    let channel = video.channel_id.as_str();
    if !channel.is_empty()
        && let Some(other) = cache().channel_speaks(channel)
        && other != target
    {
        return Checked {
            by_channel: true,
            by: format!("channel {}", code_at(other)),
            ..Checked::default()
        };
    }
    let Some(found) = spoken(&video.id, channel).await else {
        let unanswered = resting(&cache());
        return Checked {
            unanswered,
            by: if unanswered { "listing" } else { "no answer" }.to_owned(),
            ..Checked::default()
        };
    };
    let by_channel =
        !found.heard() && !channel.is_empty() && cache().channel_speaks(channel) == Some(target);
    let passes = found.passes(target, &video.title);
    Checked {
        kept: passes || by_channel,
        heard: found.heard(),
        by: if by_channel && !passes {
            "channel kept".to_owned()
        } else {
            format!("{} {}", found.source, code_at(found.language))
        },
        title: found.title,
        ..Checked::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(source: &str, language: i64, title: &str) -> Spoken {
        Spoken {
            language,
            title: title.to_owned(),
            source: source.to_owned(),
            alike: vec![4, 5],
        }
    }

    #[test]
    fn audio_and_captions_decide_and_texts_must_not_be_translations() {
        let (en, es) = (index_of("en").unwrap(), index_of("es").unwrap());
        assert!(told("audio", en, "Hello").passes(en, "Hola"));
        assert!(!told("captions", en, "Hello").passes(es, "Hello"));
        assert!(told("text", es, "Hola").passes(es, " Hola "));
        assert!(!told("text", es, "Hola").passes(es, "Hello"));
        assert!(told("guess", en, "Hi").passes(es, "Hi"));
        assert!(!told("none", 0, "Hi").passes(en, "Hi"));
    }

    #[test]
    fn a_channel_is_plainly_in_one_language_after_three_videos() {
        let mut cache = Cache::default();
        for id in ["a", "b"] {
            cache.count(id, "UCx", 4);
        }
        assert_eq!(cache.channel_speaks("UCx"), None);
        cache.count("c", "UCx", 4);
        assert_eq!(cache.channel_speaks("UCx"), Some(4));
        cache.count("d", "UCx", 5);
        assert_eq!(cache.channel_speaks("UCx"), None);
    }

    #[test]
    fn half_empty_answers_make_it_rest() {
        let mut cache = Cache::default();
        for i in 0..20 {
            answered(&mut cache, i % 2 == 0);
        }
        assert!(cache.resting.is_some());
    }

    #[test]
    fn a_checked_video_takes_the_views_and_day_of_its_answer() {
        let mut cache = Cache::default();
        cache.facts_of(
            "a",
            &json!({
                "videoDetails": {"viewCount": "1200"},
                "microformat": {"playerMicroformatRenderer": {"publishDate": "1970-01-02T00:00:00Z"}}
            }),
        );
        let mut video = VideoSummary {
            id: "a".into(),
            views: Some(1.0),
            ..VideoSummary::default()
        };
        cache.give_facts(&mut video, "en");
        assert_eq!(video.views, Some(1200.0));
        assert_eq!(video.count, "1.2K");
        assert_eq!(video.published, Some(86_400.0));
    }

    #[test]
    fn an_answer_told_by_texts_is_kept_a_week() {
        let saved = json!({
            "new": {"title": "a", "source": "text", "language": 1, "at": TEXT_KEPT_FOR},
            "old": {"title": "b", "source": "text", "language": 1, "at": 0},
        });
        let mut cache = Cache::default();
        cache.load_texts(saved.as_object().unwrap(), TEXT_KEPT_FOR + 1);
        assert_eq!(cache.unheard.keys().collect::<Vec<_>>(), ["new"]);
    }

    #[test]
    fn the_log_names_languages_by_their_code() {
        let fr = index_of("fr").expect("French");
        assert_eq!(code_at(fr), "fr");
        assert_eq!(code_at(0), "?");
        assert_eq!(code_at(-1), "?");
    }
}
