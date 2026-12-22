//! Videos Wander finds by itself: YouTube searches every few hours, drawn
//! at random over topics, languages and words, half of them for the most
//! watched videos of all time and half for little-known ones, so the pool
//! grows without anyone choosing videos. The searches are fixed words,
//! never anything about the user; what they find is kept on the device and
//! still passes the user's block rules and AI filter before it is shown.

use serde::{Deserialize, Serialize};

use crate::wander::{self, Collection, Entry, Problem, Randomness};

/// The id the found videos are kept and turned off under.
pub const FOUND: &str = "found";
/// The most found videos kept; the oldest finds leave first.
pub const MAX_FOUND: usize = 15_000;
/// How long after a round of searches the next one may start.
pub const FOUND_EVERY: i64 = 6 * 60 * 60;
/// How many topic searches one round makes.
pub const PER_ROUND: usize = 24;
/// How many videos one search may add.
pub const PER_SEARCH: usize = 20;
/// While fewer videos than this are kept, a round makes twice
/// [PER_ROUND] topic searches, so a new pool fills in days, not weeks.
pub const FIRST_FILL: usize = 2000;
/// A popular find has at least this many views.
pub const HOT_MIN_VIEWS: u64 = 100_000;
/// A little-known find has at least this many views: fewer is mostly
/// uploads nobody chose to watch.
pub const COLD_MIN_VIEWS: u64 = 1_000;
/// A little-known find has at most this many views, as Explore's 冷门宝藏.
pub const COLD_MAX_VIEWS: u64 = 50_000;
/// A little-known find lasts at least this many seconds, as 冷门宝藏.
pub const COLD_MIN_SECONDS: u64 = 240;
/// A little-known find was published at least this long before it was
/// found, so its views had time to come.
pub const COLD_MIN_AGE: i64 = 30 * 24 * 60 * 60;
/// The topic live cameras are filed under, as the 世界之窗 collection does.
pub const LIVE_TOPIC: &str = "live-cam";
/// How many searches for live cameras a round makes.
pub const LIVE_PER_ROUND: usize = 4;
/// How long a live camera found is kept: a stream that ended is no
/// longer live, and the next rounds find the ones still running.
pub const LIVE_KEPT: i64 = 3 * 24 * 60 * 60;
/// How many searches for old videos (时光胶囊) a round makes.
pub const CAPSULE_PER_ROUND: usize = 4;
/// Of what those searches find, only videos older than this are kept.
pub const CAPSULE_YEARS: u32 = 10;
/// The most searches one round makes.
pub const MOST_PER_ROUND: usize = 2 * PER_ROUND + LIVE_PER_ROUND + CAPSULE_PER_ROUND;

/// Which videos of a topic search are asked for and kept.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Heat {
    /// Any the search finds (live cameras, old videos).
    #[default]
    Any,
    /// The most watched of all time: the search is sorted by views, and
    /// only videos with at least [HOT_MIN_VIEWS] are kept.
    Hot,
    /// Little known: the most relevant, of which only videos between
    /// [COLD_MIN_VIEWS] and [COLD_MAX_VIEWS] views, at least
    /// [COLD_MIN_SECONDS] long and [COLD_MIN_AGE] old are kept.
    Cold,
}

impl Heat {
    fn is_any(&self) -> bool {
        *self == Heat::Any
    }

    /// What a find of this heat needs to be kept.
    pub fn keeps(self) -> Keeps {
        match self {
            Heat::Any => Keeps::default(),
            Heat::Hot => Keeps {
                min_views: Some(HOT_MIN_VIEWS),
                ..Keeps::default()
            },
            Heat::Cold => Keeps {
                min_views: Some(COLD_MIN_VIEWS),
                max_views: Some(COLD_MAX_VIEWS),
                min_seconds: Some(COLD_MIN_SECONDS),
                min_age: Some(COLD_MIN_AGE),
            },
        }
    }

    /// The group a video of this heat is counted in; empty for [Heat::Any].
    pub fn as_str(self) -> &'static str {
        match self {
            Heat::Any => "",
            Heat::Hot => "hot",
            Heat::Cold => "cold",
        }
    }

    /// Whether a video with [views], lasting [seconds] and published at
    /// [published] (seconds since 1970) passes this heat at [now].
    fn admits(
        self,
        views: Option<u64>,
        seconds: Option<u64>,
        published: Option<i64>,
        now: i64,
    ) -> bool {
        let keeps = self.keeps();
        let at_least = |least: Option<u64>, value: Option<u64>| {
            least.is_none_or(|l| value.is_some_and(|v| v >= l))
        };
        at_least(keeps.min_views, views)
            && keeps
                .max_views
                .is_none_or(|m| views.is_some_and(|v| v <= m))
            && at_least(keeps.min_seconds, seconds)
            && keeps
                .min_age
                .is_none_or(|a| published.is_some_and(|p| now.saturating_sub(p) >= a))
    }
}

/// Searches for live cameras, with the language each is asked in. What
/// they find is filed under no language: a camera rarely speaks.
const LIVE_SEARCHES: [(&str, &str); 24] = [
    ("live cam", "en"),
    ("webcam live 24/7", "en"),
    ("wildlife live cam", "en"),
    ("beach live cam", "en"),
    ("city live cam", "en"),
    ("train live cam", "en"),
    ("aquarium live cam", "en"),
    ("bird feeder live cam", "en"),
    ("harbour live webcam", "en"),
    ("airport live cam", "en"),
    ("cámara en vivo", "es"),
    ("webcam en vivo playa", "es"),
    ("caméra en direct", "fr"),
    ("Live-Webcam", "de"),
    ("webcam in diretta", "it"),
    ("câmera ao vivo", "pt"),
    ("веб-камера онлайн", "ru"),
    ("ライブカメラ", "ja"),
    ("라이브 캠", "ko"),
    ("实时 摄像头 直播", "zh"),
    ("canlı kamera", "tr"),
    ("kamera na żywo", "pl"),
    ("livecam", "nl"),
    ("kamera live", "id"),
];

/// Searches likely to turn up videos from long ago, with the topic and
/// language their finds are filed under.
const CAPSULE_SEARCHES: [(&str, &str, &str); 24] = [
    ("archive footage 1960s", "history", "en"),
    ("old newsreel", "history", "en"),
    ("vintage film 1930s", "film", "en"),
    ("1980s home video", "daily-life", "en"),
    ("old music video 1990s", "music", "en"),
    ("vintage commercials 1970s", "history", "en"),
    ("classic cartoon 1940s", "film", "en"),
    ("old time radio show", "music", "en"),
    ("poetry reading 1960s", "poetry", "en"),
    ("1950s science film", "science", "en"),
    ("old craftsman documentary", "craft", "en"),
    ("nature documentary 1970s", "nature", "en"),
    ("documental antiguo", "history", "es"),
    ("archives années 60", "history", "fr"),
    ("alte Filmaufnahmen", "history", "de"),
    ("filmato d'epoca", "history", "it"),
    ("filme antigo", "film", "pt"),
    ("старая кинохроника", "history", "ru"),
    ("昔の映像", "history", "ja"),
    ("老电影", "film", "zh"),
    ("옛날 영상", "history", "ko"),
    ("eski Türk filmi", "film", "tr"),
    ("stara kronika filmowa", "history", "pl"),
    ("oude filmbeelden", "history", "nl"),
];

/// The topics searched for, as Wander's topic slugs.
const TOPICS: [&str; 8] = [
    "daily-life",
    "nature",
    "music",
    "poetry",
    "science",
    "craft",
    "history",
    "film",
];

/// The languages searched in, as ISO 639 codes.
const LANGUAGES: [&str; 79] = [
    "en", "zh", "es", "fr", "de", "ja", "ko", "pt", "it", "ru", "ar", "hi", "nl", "pl", "sv", "nb",
    "da", "fi", "is", "cs", "sk", "hu", "ro", "bg", "uk", "be", "el", "hr", "sr", "bs", "sl", "mk",
    "sq", "lt", "lv", "tr", "fa", "he", "ur", "az", "ka", "hy", "kk", "ky", "uz", "tk", "mn", "sw",
    "am", "ti", "zu", "af", "ca", "eu", "gl", "et", "eo", "id", "ms", "vi", "th", "fil", "jv",
    "su", "km", "lo", "my", "bn", "ta", "te", "kn", "ml", "mr", "gu", "pa", "or", "as", "ne", "si",
];

/// The most words kept for one language and topic.
const MAX_WORDS: usize = 10;

/// For each language, the words searched for each topic: a JSON object of
/// language code, then topic slug, then a list of searches.
const WORDS: &str = include_str!("wander_searches.json");

/// [WORDS], read once: for each of [LANGUAGES], for each of [TOPICS], the
/// searches. A language or topic the file lacks has none.
fn words() -> &'static [[Vec<String>; 8]; LANGUAGES.len()] {
    static TABLE: std::sync::OnceLock<[[Vec<String>; 8]; LANGUAGES.len()]> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let read: std::collections::HashMap<
            String,
            std::collections::HashMap<String, Vec<String>>,
        > = serde_json::from_str(WORDS).unwrap_or_default();
        std::array::from_fn(|language| {
            std::array::from_fn(|topic| {
                read.get(LANGUAGES[language])
                    .and_then(|topics| topics.get(TOPICS[topic]))
                    .map(|list| {
                        list.iter()
                            .take(MAX_WORDS)
                            .map(|w| plain(w))
                            .filter(|w| !w.is_empty())
                            .collect()
                    })
                    .unwrap_or_default()
            })
        })
    })
}

/// One search to make: the words, and the topic and language its finds
/// are filed under.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Search {
    pub query: &'static str,
    pub topic: &'static str,
    pub language: &'static str,
    /// Only live streams are asked for and kept.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
    /// Only videos older than this many years are kept; 0 for any.
    #[serde(skip_serializing_if = "is_zero_years")]
    pub older_than_years: u32,
    /// Whether the most watched or little-known videos are asked for.
    #[serde(skip_serializing_if = "Heat::is_any")]
    pub heat: Heat,
    /// What [Search::heat] keeps, so the app can leave out the rest before
    /// asking anything more about them; [Found::take] checks it again.
    #[serde(flatten)]
    pub keeps: Keeps,
}

/// The views, length and age a find needs to be kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Keeps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_views: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_views: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_seconds: Option<u64>,
    /// Seconds since publishing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_age: Option<i64>,
}

fn is_zero_years(n: &u32) -> bool {
    *n == 0
}

/// A topic search drawn at random: every language, then every topic,
/// then every word of that language and topic, then hot or cold, equally
/// likely. O(1).
fn topical(random: &mut impl Randomness) -> Result<Search, Problem> {
    let language = wander::uniform(random, LANGUAGES.len() as u64)? as usize;
    let topic = wander::uniform(random, TOPICS.len() as u64)? as usize;
    let list = &words()[language][topic];
    let word = wander::uniform(random, list.len().max(1) as u64)? as usize;
    let heat = if wander::uniform(random, 2)? == 0 {
        Heat::Hot
    } else {
        Heat::Cold
    };
    Ok(Search {
        query: list.get(word).map_or("", String::as_str),
        topic: TOPICS[topic],
        language: LANGUAGES[language],
        live: false,
        older_than_years: 0,
        heat,
        keeps: heat.keeps(),
    })
}

/// [count] different indexes below [below], drawn at random (a partial
/// Fisher-Yates shuffle). O(below).
fn distinct(
    random: &mut impl Randomness,
    below: usize,
    count: usize,
) -> Result<Vec<usize>, Problem> {
    let mut all: Vec<usize> = (0..below).collect();
    let count = count.min(below);
    for i in 0..count {
        let j = i + wander::uniform(random, (below - i) as u64)? as usize;
        all.swap(i, j);
    }
    all.truncate(count);
    Ok(all)
}

/// Everything the next round asks, with [kept] videos found so far, all
/// drawn from [random] (the system's secure source in the app): topic
/// searches ([PER_ROUND], twice as many while the pool is young), no two
/// alike, then [LIVE_PER_ROUND] different searches for live cameras and
/// [CAPSULE_PER_ROUND] for old videos. Fails rather than falling back to
/// something predictable when the random source does.
pub fn plan(kept: usize, random: &mut impl Randomness) -> Result<Vec<Search>, Problem> {
    let topical_count = if kept < FIRST_FILL {
        2 * PER_ROUND
    } else {
        PER_ROUND
    };
    let mut all: Vec<Search> = Vec::with_capacity(MOST_PER_ROUND);
    // Several thousand searches to draw from: a repeat is rare, and a few
    // draws more than needed are plenty to replace them.
    for _ in 0..topical_count * 4 {
        if all.len() == topical_count {
            break;
        }
        let next = topical(random)?;
        if next.query.is_empty()
            || all
                .iter()
                .any(|s| s.query == next.query && s.language == next.language)
        {
            continue;
        }
        all.push(next);
    }
    for i in distinct(random, LIVE_SEARCHES.len(), LIVE_PER_ROUND)? {
        let (query, language) = LIVE_SEARCHES[i];
        all.push(Search {
            query,
            topic: LIVE_TOPIC,
            language,
            live: true,
            older_than_years: 0,
            heat: Heat::Any,
            keeps: Keeps::default(),
        });
    }
    for i in distinct(random, CAPSULE_SEARCHES.len(), CAPSULE_PER_ROUND)? {
        let (query, topic, language) = CAPSULE_SEARCHES[i];
        all.push(Search {
            query,
            topic,
            language,
            live: false,
            older_than_years: CAPSULE_YEARS,
            heat: Heat::Any,
            keeps: Keeps::default(),
        });
    }
    Ok(all)
}

/// A video a search found, as kept on the device.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FoundVideo {
    pub video_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    pub channel: String,
    pub channel_id: String,
    pub topic: String,
    /// Filed under no language when empty: a live camera.
    pub language: String,
    /// A live stream when it was found.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
    /// Seconds since 1970 when it was first found; 0 before this was kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub found: i64,
    /// Its views when it was found, as the listing showed them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views: Option<u64>,
    /// How long it lasts in seconds, as the listing showed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// Which kind of search found it.
    #[serde(skip_serializing_if = "Heat::is_any")]
    pub heat: Heat,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// How finds are filed now. Before 2, a find was filed under the language
/// searched in, though listings show titles translated into it; from 2 on
/// the app files a video only once the video itself tells its language.
pub const FOUND_VERSION: u32 = 2;

/// What the searches found so far, newest first.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Found {
    /// How these finds were filed: see [FOUND_VERSION].
    pub version: u32,
    /// Seconds since 1970 of the last round.
    pub checked: i64,
    pub videos: Vec<FoundVideo>,
}

/// One line of plain text of at most [wander::MAX_NAME] characters.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .take(wander::MAX_NAME)
        .collect::<String>()
        .trim()
        .to_string()
}

fn is_channel_id(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Found {
    /// Takes in what a round found at [now]: new videos first, each search
    /// adding at most [PER_SEARCH], then those found before, at most
    /// [MAX_FOUND]. Videos already kept, without a valid id or title,
    /// filed under a topic or language no search uses, or short of the
    /// [Heat] their search asked for are left out. Linear.
    pub fn take(&mut self, found: Vec<FoundVideo>, now: i64) {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut per_search: std::collections::HashMap<(String, String, Heat), usize> =
            std::collections::HashMap::new();
        let mut fresh = Vec::new();
        for mut video in found {
            let known = if video.live {
                video.topic == LIVE_TOPIC
                    && video.heat == Heat::Any
                    && (video.language.is_empty() || LANGUAGES.contains(&video.language.as_str()))
            } else {
                TOPICS.contains(&video.topic.as_str())
                    && LANGUAGES.contains(&video.language.as_str())
            };
            if !known || !wander::is_video_id(&video.video_id) {
                continue;
            }
            video.found = now;
            video.title = plain(&video.title);
            video.channel = plain(&video.channel);
            if video.title.is_empty() || !seen.insert(video.video_id.clone()) {
                continue;
            }
            if !is_channel_id(&video.channel_id) {
                video.channel_id.clear();
            }
            let published = video.published_at.as_deref().and_then(wander::parse_time);
            if !video
                .heat
                .admits(video.views, video.seconds, published, now)
            {
                continue;
            }
            video.published_at = published.map(wander::format_time);
            let count = per_search
                .entry((video.topic.clone(), video.language.clone(), video.heat))
                .or_default();
            let most = if video.live {
                PER_SEARCH * LIVE_PER_ROUND
            } else {
                PER_SEARCH
            };
            if *count >= most {
                continue;
            }
            *count += 1;
            fresh.push(video);
        }
        for old in std::mem::take(&mut self.videos) {
            // A camera found days ago may have stopped; newer rounds find
            // the ones still running.
            if old.live && now.saturating_sub(old.found) > LIVE_KEPT {
                continue;
            }
            if seen.insert(old.video_id.clone()) {
                fresh.push(old);
            }
        }
        fresh.truncate(MAX_FOUND);
        self.videos = fresh;
        self.checked = now;
        self.version = FOUND_VERSION;
    }

    /// Drops finds filed the way before [FOUND_VERSION], so a new round
    /// starts at once and files them again.
    pub fn renew(&mut self) {
        if self.version < FOUND_VERSION {
            *self = Found {
                version: FOUND_VERSION,
                ..Found::default()
            };
        }
    }

    /// Whether a round is due at [now].
    pub fn due(&self, now: i64) -> bool {
        now.saturating_sub(self.checked) >= FOUND_EVERY
    }

    /// The found videos as a collection to pick from.
    pub fn collection(&self) -> Collection {
        Collection {
            schema_version: wander::SCHEMA_VERSION,
            title: "Found on YouTube".into(),
            author: "Lumtub".into(),
            description: "Videos Lumtub found by itself with searches drawn at random over \
                          topics and languages: the most watched of all time, and little-known \
                          ones. No person chose them."
                .into(),
            entries: self
                .videos
                .iter()
                .map(|v| Entry {
                    video_id: v.video_id.clone(),
                    title: v.title.clone(),
                    note: String::new(),
                    languages: if v.language.is_empty() {
                        Vec::new()
                    } else {
                        vec![v.language.clone()]
                    },
                    topics: vec![v.topic.clone()],
                    regions: Vec::new(),
                    published_at: v.published_at.clone(),
                    live: v.live,
                    channel: v.channel.clone(),
                    channel_id: v.channel_id.clone(),
                    heat: v.heat.as_str().to_string(),
                })
                .collect(),
            channels: Vec::new(),
            related: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's source, as the app uses.
    fn system() -> wander::SystemRandom {
        wander::SystemRandom
    }

    #[test]
    fn rounds_are_drawn_at_random_and_spread() {
        let round = plan(FIRST_FILL, &mut system()).unwrap();
        let topical: Vec<&Search> = round
            .iter()
            .filter(|s| !s.live && s.older_than_years == 0)
            .collect();
        assert_eq!(topical.len(), PER_ROUND);
        let distinct: std::collections::HashSet<(&str, &str)> =
            topical.iter().map(|s| (s.language, s.query)).collect();
        assert_eq!(distinct.len(), PER_ROUND, "no search twice in a round");
        assert!(
            topical
                .iter()
                .all(|s| s.heat != Heat::Any && !s.query.is_empty())
        );
        // Over many rounds every language, topic and both heats come, each
        // about as often as the others.
        let mut languages = std::collections::HashMap::new();
        let mut topics = std::collections::HashMap::new();
        let mut hot = 0usize;
        let rounds = 400;
        for _ in 0..rounds {
            for s in plan(FIRST_FILL, &mut system()).unwrap() {
                if s.live || s.older_than_years > 0 {
                    continue;
                }
                *languages.entry(s.language).or_insert(0usize) += 1;
                *topics.entry(s.topic).or_insert(0usize) += 1;
                hot += usize::from(s.heat == Heat::Hot);
            }
        }
        let n = rounds * PER_ROUND;
        assert_eq!(languages.len(), LANGUAGES.len());
        assert_eq!(topics.len(), TOPICS.len());
        let each = n as f64 / TOPICS.len() as f64;
        for count in topics.values() {
            assert!((*count as f64 - each).abs() < each * 0.15, "{topics:?}");
        }
        assert!((hot as f64 / n as f64 - 0.5).abs() < 0.05, "{hot} of {n}");
        assert_ne!(
            plan(FIRST_FILL, &mut system()).unwrap(),
            plan(FIRST_FILL, &mut system()).unwrap(),
            "two rounds differ"
        );
    }

    #[test]
    fn a_failing_random_source_makes_no_round() {
        struct Broken;
        impl Randomness for Broken {
            fn fill(&mut self, _: &mut [u8]) -> Result<(), Problem> {
                Err(Problem("no".into()))
            }
        }
        assert!(plan(0, &mut Broken).is_err());
    }

    #[test]
    fn every_language_has_words_for_every_topic() {
        for (language, topics) in LANGUAGES.iter().zip(words()) {
            for (topic, list) in TOPICS.iter().zip(topics) {
                assert!(
                    (5..=MAX_WORDS).contains(&list.len()),
                    "{language} {topic}: {}",
                    list.len()
                );
                let unique: std::collections::HashSet<String> =
                    list.iter().map(|w| w.to_lowercase()).collect();
                assert_eq!(
                    unique.len(),
                    list.len(),
                    "{language} {topic} repeats a search"
                );
            }
        }
    }

    #[test]
    fn a_round_also_asks_for_live_cameras_and_old_videos() {
        let young = plan(0, &mut system()).unwrap();
        let grown = plan(FIRST_FILL, &mut system()).unwrap();
        let topical = |p: &[Search]| {
            p.iter()
                .filter(|s| !s.live && s.older_than_years == 0)
                .count()
        };
        assert_eq!(topical(&young), 2 * PER_ROUND, "a young pool fills faster");
        assert_eq!(topical(&grown), PER_ROUND);
        assert!(young.len() <= MOST_PER_ROUND);
        let live: Vec<&Search> = young.iter().filter(|s| s.live).collect();
        assert_eq!(live.len(), LIVE_PER_ROUND);
        assert!(
            live.iter()
                .all(|s| s.topic == LIVE_TOPIC && s.heat == Heat::Any)
        );
        let cameras: std::collections::HashSet<&str> = live.iter().map(|s| s.query).collect();
        assert_eq!(cameras.len(), LIVE_PER_ROUND, "different cameras");
        assert_eq!(
            young
                .iter()
                .filter(|s| s.older_than_years == CAPSULE_YEARS)
                .count(),
            CAPSULE_PER_ROUND
        );
        for (_, topic, language) in CAPSULE_SEARCHES {
            assert!(TOPICS.contains(&topic) && LANGUAGES.contains(&language));
        }
        for (_, language) in LIVE_SEARCHES {
            assert!(LANGUAGES.contains(&language));
        }
    }

    #[test]
    fn finds_are_kept_only_when_they_are_as_hot_or_cold_as_asked() {
        let now = 1_800_000_000;
        let old = wander::format_time(now - COLD_MIN_AGE - 1);
        let new = wander::format_time(now - 60);
        let video = |id: &str, heat: Heat, views: u64, seconds: u64, published: &str| FoundVideo {
            video_id: id.into(),
            title: "T".into(),
            published_at: Some(published.into()),
            topic: "nature".into(),
            language: "en".into(),
            views: Some(views),
            seconds: Some(seconds),
            heat,
            ..FoundVideo::default()
        };
        let mut found = Found::default();
        found.take(
            vec![
                video("HOT00000001", Heat::Hot, HOT_MIN_VIEWS, 100, &new),
                video("HOT00000002", Heat::Hot, HOT_MIN_VIEWS - 1, 100, &new),
                video("COLD0000001", Heat::Cold, 20_000, 600, &old),
                video("COLD0000002", Heat::Cold, COLD_MAX_VIEWS + 1, 600, &old),
                video("COLD0000003", Heat::Cold, COLD_MIN_VIEWS - 1, 600, &old),
                video(
                    "COLD0000004",
                    Heat::Cold,
                    20_000,
                    COLD_MIN_SECONDS - 1,
                    &old,
                ),
                video("COLD0000005", Heat::Cold, 20_000, 600, &new),
            ],
            now,
        );
        let kept: Vec<&str> = found.videos.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(kept, ["HOT00000001", "COLD0000001"]);
        let mut unknown = video("COLD0000006", Heat::Cold, 0, 600, &old);
        unknown.views = None;
        found.take(vec![unknown], now);
        assert_eq!(found.videos.len(), 2, "a cold find needs its views");
        let heats: Vec<String> = found
            .collection()
            .entries
            .iter()
            .map(|e| e.heat.clone())
            .collect();
        assert_eq!(heats, ["hot", "cold"]);
    }

    #[test]
    fn live_cameras_are_kept_a_few_days() {
        let camera = |id: &str| FoundVideo {
            video_id: id.into(),
            title: "Harbour".into(),
            topic: LIVE_TOPIC.into(),
            live: true,
            ..FoundVideo::default()
        };
        let mut found = Found::default();
        found.take(vec![camera("EXAMPLE0001")], 1000);
        assert_eq!(found.videos.len(), 1);
        let entry = &found.collection().entries[0];
        assert!(entry.live && entry.languages.is_empty());
        found.take(vec![camera("EXAMPLE0002")], 1000 + LIVE_KEPT);
        assert_eq!(found.videos.len(), 2);
        found.take(Vec::new(), 1001 + LIVE_KEPT);
        assert_eq!(found.videos.len(), 1, "the camera found first is let go");
        let mut not_live = camera("EXAMPLE0003");
        not_live.live = false;
        found.take(vec![not_live], 1002 + LIVE_KEPT);
        assert_eq!(found.videos.len(), 1, "only live finds go under live-cam");
    }

    #[test]
    fn finds_filed_the_old_way_are_dropped() {
        let mut old: Found = serde_json::from_str(
            r#"{"checked":100,"next":7,"videos":[{"video_id":"EXAMPLE0001","title":"T","topic":"nature","language":"nl"}]}"#,
        )
        .unwrap();
        old.renew();
        assert!(old.videos.is_empty());
        assert!(old.due(FOUND_EVERY), "a new round starts at once");
        let mut new = Found::default();
        new.take(Vec::new(), 100);
        new.renew();
        assert_eq!(new.checked, 100, "finds filed the new way stay");
    }

    #[test]
    fn finds_are_kept_newest_first_and_bounded() {
        let video = |id: &str, topic: &str| FoundVideo {
            video_id: id.into(),
            title: format!("A\u{202E} walk {id}\n"),
            published_at: Some("2026-11-20T08:00:00+00:00".into()),
            channel: "C".into(),
            channel_id: "bad".into(),
            topic: topic.into(),
            language: "en".into(),
            ..FoundVideo::default()
        };
        let mut found = Found::default();
        found.take(
            vec![
                video("EXAMPLE0001", "nature"),
                video("EXAMPLE0001", "nature"),
                video("EXAMPLE0002", "gossip"),
                video("short", "nature"),
            ],
            100,
        );
        assert_eq!(found.videos.len(), 1);
        assert_eq!(found.videos[0].title, "A walk EXAMPLE0001");
        assert_eq!(found.videos[0].channel_id, "");
        assert_eq!(
            found.videos[0].published_at.as_deref(),
            Some("2026-11-20T08:00:00Z")
        );
        assert!(!found.due(100 + FOUND_EVERY - 1));
        assert!(found.due(100 + FOUND_EVERY));
        let many: Vec<FoundVideo> = (0..40)
            .map(|i| video(&format!("MUSIC{i:06}"), "music"))
            .collect();
        found.take(many, 200);
        assert_eq!(
            found.videos.len(),
            PER_SEARCH + 1,
            "one search adds at most PER_SEARCH"
        );
        assert_eq!(found.videos.last().unwrap().video_id, "EXAMPLE0001");
        let collection = found.collection();
        assert!(wander::parse(wander::write(&collection).unwrap().as_bytes()).is_ok());
    }
}
