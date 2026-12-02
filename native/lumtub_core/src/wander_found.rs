//! Videos Wander finds by itself: a few YouTube searches a day, spread over
//! topics and languages, so the pool grows without anyone choosing videos.
//! The searches are fixed words, never anything about the user; what they
//! find is kept on the device and still passes the user's block rules and
//! AI filter before it is shown.

use serde::{Deserialize, Serialize};

use crate::wander::{self, Collection, Entry};

/// The id the found videos are kept and turned off under.
pub const FOUND: &str = "found";
/// The most found videos kept; the oldest finds leave first.
pub const MAX_FOUND: usize = 5000;
/// How long after a round of searches the next one may start.
pub const FOUND_EVERY: i64 = 24 * 60 * 60;
/// How many searches one round makes.
pub const PER_ROUND: usize = 24;
/// How many videos one search may add.
pub const PER_SEARCH: usize = 15;
/// While fewer videos than this are kept, a round makes twice
/// [PER_ROUND] searches, so a new pool fills in days, not weeks.
pub const FIRST_FILL: usize = 600;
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
}

fn is_zero_years(n: &u32) -> bool {
    *n == 0
}

/// How many searches there are before they repeat.
pub fn searches() -> usize {
    let most = words().iter().flatten().map(Vec::len).max().unwrap_or(0);
    LANGUAGES.len() * TOPICS.len() * most.max(1)
}

/// The [k]th search of the cycle. Each run of [LANGUAGES] covers every
/// language once and each language's topic moves on by one from run to
/// run, so neighbouring searches differ in topic and every language and
/// topic comes once in `LANGUAGES × TOPICS` steps; the next ones take each
/// one's next words.
pub fn search(k: usize) -> Search {
    let pairs = LANGUAGES.len() * TOPICS.len();
    let k = k % searches();
    let pair = k % pairs;
    let language = pair % LANGUAGES.len();
    let topic = (pair / LANGUAGES.len() + language) % TOPICS.len();
    let list = &words()[language][topic];
    Search {
        query: list
            .get((k / pairs) % list.len().max(1))
            .map_or("", String::as_str),
        topic: TOPICS[topic],
        language: LANGUAGES[language],
        live: false,
        older_than_years: 0,
    }
}

/// The next round: [PER_ROUND] searches from [next] on.
pub fn round(next: usize) -> Vec<Search> {
    (0..PER_ROUND)
        .map(|i| search(next.wrapping_add(i)))
        .collect()
}

/// Everything the next round asks, with [kept] videos found so far: the
/// topic searches from [next] on (twice as many while the pool is
/// young), then [LIVE_PER_ROUND] searches for live cameras and
/// [CAPSULE_PER_ROUND] for old videos, each its round's share of a fixed
/// list. The number of topic searches is what [Found::take] moves on by.
pub fn plan(next: usize, kept: usize) -> Vec<Search> {
    let topical = if kept < FIRST_FILL {
        2 * PER_ROUND
    } else {
        PER_ROUND
    };
    let turn = next / PER_ROUND;
    let mut all: Vec<Search> = (0..topical).map(|i| search(next.wrapping_add(i))).collect();
    all.extend((0..LIVE_PER_ROUND).map(|i| {
        let (query, language) = LIVE_SEARCHES[(turn * LIVE_PER_ROUND + i) % LIVE_SEARCHES.len()];
        Search {
            query,
            topic: LIVE_TOPIC,
            language,
            live: true,
            older_than_years: 0,
        }
    }));
    all.extend((0..CAPSULE_PER_ROUND).map(|i| {
        let (query, topic, language) =
            CAPSULE_SEARCHES[(turn * CAPSULE_PER_ROUND + i) % CAPSULE_SEARCHES.len()];
        Search {
            query,
            topic,
            language,
            live: false,
            older_than_years: CAPSULE_YEARS,
        }
    }));
    all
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
    /// Where the next round starts in the cycle of searches.
    pub next: usize,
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
    /// Takes in what a round found: new videos first, each search adding
    /// at most [PER_SEARCH], then those found before, at most [MAX_FOUND].
    /// Videos already kept, without a valid id or title, or filed under a
    /// topic or language no search uses are left out. Linear.
    pub fn take(&mut self, found: Vec<FoundVideo>, asked: usize, now: i64) {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut per_search: std::collections::HashMap<(String, String), usize> =
            std::collections::HashMap::new();
        let mut fresh = Vec::new();
        for mut video in found {
            let known = if video.live {
                video.topic == LIVE_TOPIC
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
            video.published_at = video
                .published_at
                .as_deref()
                .and_then(wander::parse_time)
                .map(wander::format_time);
            let count = per_search
                .entry((video.topic.clone(), video.language.clone()))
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
        self.next = (self.next % searches() + asked.min(searches())) % searches();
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
            description: "Videos Lumtub found by itself with a few fixed searches a day over \
                          topics and languages. No person chose them."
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

    #[test]
    fn every_search_comes_once_a_cycle() {
        let steps = LANGUAGES.len() * TOPICS.len();
        let pairs: std::collections::HashSet<(&str, &str)> = (0..steps)
            .map(|k| (search(k).topic, search(k).language))
            .collect();
        assert_eq!(pairs.len(), steps, "every language and topic once a pass");
        let all: std::collections::HashSet<(&str, &str)> = (0..searches())
            .map(|k| (search(k).language, search(k).query))
            .collect();
        let words: usize = words().iter().flatten().map(Vec::len).sum();
        assert_eq!(all.len(), words, "every search word comes in a cycle");
        let languages: std::collections::HashSet<&str> =
            round(5).iter().map(|s| s.language).collect();
        assert_eq!(
            languages.len(),
            PER_ROUND,
            "a round asks in as many languages as it can"
        );
        let topics: std::collections::HashSet<&str> = round(5).iter().map(|s| s.topic).collect();
        assert_eq!(topics.len(), TOPICS.len(), "a round asks about every topic");
        assert_eq!(search(searches()), search(0));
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
        let young = plan(0, 0);
        let grown = plan(0, FIRST_FILL);
        let topical = |p: &[Search]| {
            p.iter()
                .filter(|s| !s.live && s.older_than_years == 0)
                .count()
        };
        assert_eq!(topical(&young), 2 * PER_ROUND, "a young pool fills faster");
        assert_eq!(topical(&grown), PER_ROUND);
        assert_eq!(young.iter().filter(|s| s.live).count(), LIVE_PER_ROUND);
        assert!(
            young
                .iter()
                .filter(|s| s.live)
                .all(|s| s.topic == LIVE_TOPIC)
        );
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
        assert_ne!(
            plan(PER_ROUND, FIRST_FILL)[PER_ROUND].query,
            grown[PER_ROUND].query,
            "the next round asks for other cameras"
        );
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
        found.take(vec![camera("EXAMPLE0001")], 1, 1000);
        assert_eq!(found.videos.len(), 1);
        let entry = &found.collection().entries[0];
        assert!(entry.live && entry.languages.is_empty());
        found.take(vec![camera("EXAMPLE0002")], 1, 1000 + LIVE_KEPT);
        assert_eq!(found.videos.len(), 2);
        found.take(Vec::new(), 1, 1001 + LIVE_KEPT);
        assert_eq!(found.videos.len(), 1, "the camera found first is let go");
        let mut not_live = camera("EXAMPLE0003");
        not_live.live = false;
        found.take(vec![not_live], 1, 1002 + LIVE_KEPT);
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
        new.take(Vec::new(), 1, 100);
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
            12,
            100,
        );
        assert_eq!(found.videos.len(), 1);
        assert_eq!(found.videos[0].title, "A walk EXAMPLE0001");
        assert_eq!(found.videos[0].channel_id, "");
        assert_eq!(
            found.videos[0].published_at.as_deref(),
            Some("2026-11-20T08:00:00Z")
        );
        assert_eq!(found.next, 12);
        assert!(!found.due(100 + FOUND_EVERY - 1));
        assert!(found.due(100 + FOUND_EVERY));
        let many: Vec<FoundVideo> = (0..40)
            .map(|i| video(&format!("MUSIC{i:06}"), "music"))
            .collect();
        found.take(many, 12, 200);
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
