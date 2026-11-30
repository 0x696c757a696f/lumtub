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

/// For each language, the words searched for each of [TOPICS], in order.
const SEEDS: [(&str, [&str; 8]); 12] = [
    (
        "en",
        [
            "walking tour",
            "nature documentary",
            "live session",
            "poetry reading",
            "science explained",
            "traditional craftsman",
            "historical archive footage",
            "short film",
        ],
    ),
    (
        "zh",
        [
            "城市漫步",
            "自然纪录片",
            "现场演奏",
            "诗歌朗诵",
            "科普讲解",
            "传统手艺",
            "历史影像",
            "短片",
        ],
    ),
    (
        "es",
        [
            "paseo por la ciudad",
            "documental de naturaleza",
            "sesión en vivo",
            "recital de poesía",
            "ciencia explicada",
            "artesanía tradicional",
            "imágenes de archivo históricas",
            "cortometraje",
        ],
    ),
    (
        "fr",
        [
            "balade en ville",
            "documentaire nature",
            "session live",
            "lecture de poésie",
            "science expliquée",
            "artisanat traditionnel",
            "images d'archives",
            "court métrage",
        ],
    ),
    (
        "de",
        [
            "Stadtspaziergang",
            "Naturdokumentation",
            "Live Session",
            "Gedicht gelesen",
            "Wissenschaft erklärt",
            "traditionelles Handwerk",
            "historische Archivaufnahmen",
            "Kurzfilm",
        ],
    ),
    (
        "ja",
        [
            "散歩",
            "自然ドキュメンタリー",
            "ライブセッション",
            "詩の朗読",
            "科学 解説",
            "伝統工芸",
            "昔の映像",
            "短編映画",
        ],
    ),
    (
        "ko",
        [
            "산책",
            "자연 다큐멘터리",
            "라이브 세션",
            "시 낭송",
            "과학 설명",
            "전통 공예",
            "옛날 영상",
            "단편영화",
        ],
    ),
    (
        "pt",
        [
            "caminhada pela cidade",
            "documentário natureza",
            "sessão ao vivo",
            "poesia declamada",
            "ciência explicada",
            "artesanato tradicional",
            "imagens de arquivo",
            "curta-metragem",
        ],
    ),
    (
        "it",
        [
            "passeggiata in città",
            "documentario natura",
            "sessione live",
            "poesia letta",
            "scienza spiegata",
            "artigianato tradizionale",
            "filmati d'archivio",
            "cortometraggio",
        ],
    ),
    (
        "ru",
        [
            "прогулка по городу",
            "документальный фильм о природе",
            "живое выступление",
            "чтение стихов",
            "наука объясняет",
            "традиционное ремесло",
            "архивные кадры",
            "короткометражный фильм",
        ],
    ),
    (
        "ar",
        [
            "جولة سيرا في المدينة",
            "وثائقي طبيعة",
            "جلسة موسيقية حية",
            "إلقاء شعر",
            "العلوم ببساطة",
            "حرف تقليدية",
            "لقطات أرشيفية",
            "فيلم قصير",
        ],
    ),
    (
        "hi",
        [
            "शहर की सैर",
            "प्रकृति वृत्तचित्र",
            "लाइव सेशन",
            "कविता पाठ",
            "विज्ञान समझाया",
            "पारंपरिक शिल्प",
            "पुराने वीडियो",
            "लघु फिल्म",
        ],
    ),
];

/// One search to make: the words, and the topic and language its finds
/// are filed under.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Search {
    pub query: &'static str,
    pub topic: &'static str,
    pub language: &'static str,
}

/// How many searches there are before they repeat.
pub fn searches() -> usize {
    SEEDS.len() * TOPICS.len()
}

/// The [k]th search of the cycle. Each run of twelve covers every language
/// once and the topics shift from run to run, so every pair comes once in
/// [searches] steps.
pub fn search(k: usize) -> Search {
    let k = k % searches();
    let language = k % SEEDS.len();
    let topic = (k / SEEDS.len() + k) % TOPICS.len();
    let (code, words) = &SEEDS[language];
    Search {
        query: words[topic],
        topic: TOPICS[topic],
        language: code,
    }
}

/// The next round: [PER_ROUND] searches from [next] on.
pub fn round(next: usize) -> Vec<Search> {
    (0..PER_ROUND)
        .map(|i| search(next.wrapping_add(i)))
        .collect()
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
    pub language: String,
}

/// What the searches found so far, newest first.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Found {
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
            let known = TOPICS.contains(&video.topic.as_str())
                && SEEDS.iter().any(|(code, _)| *code == video.language);
            if !known || !wander::is_video_id(&video.video_id) {
                continue;
            }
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
            if *count >= PER_SEARCH {
                continue;
            }
            *count += 1;
            fresh.push(video);
        }
        for old in std::mem::take(&mut self.videos) {
            if seen.insert(old.video_id.clone()) {
                fresh.push(old);
            }
        }
        fresh.truncate(MAX_FOUND);
        self.videos = fresh;
        self.checked = now;
        self.next = (self.next % searches() + asked.min(searches())) % searches();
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
                    languages: vec![v.language.clone()],
                    topics: vec![v.topic.clone()],
                    regions: Vec::new(),
                    published_at: v.published_at.clone(),
                    live: false,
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
        let all: std::collections::HashSet<(&str, &str)> = (0..searches())
            .map(|k| (search(k).topic, search(k).language))
            .collect();
        assert_eq!(all.len(), searches());
        let languages: std::collections::HashSet<&str> =
            round(5).iter().map(|s| s.language).collect();
        assert_eq!(
            languages.len(),
            SEEDS.len(),
            "a round covers every language"
        );
        assert_eq!(search(searches()), search(0));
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
