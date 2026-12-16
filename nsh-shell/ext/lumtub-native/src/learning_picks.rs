//! What the learning page searches for: a learner's tier, and the searches
//! for graded listening, native videos and lessons at it
//! (lib/learning/level_videos.dart).

use nsh_core::prelude::*;

/// The English name of each learning language.
fn english_name(language: &str) -> &str {
    match language {
        "en" => "English",
        "zh" => "Chinese",
        "ja" => "Japanese",
        "ko" => "Korean",
        "es" => "Spanish",
        "fr" => "French",
        "de" => "German",
        "it" => "Italian",
        "pt" => "Portuguese",
        "ru" => "Russian",
        other => other,
    }
}

/// The Chinese name of each, for lessons explained in Chinese.
fn chinese_name(language: &str) -> &str {
    match language {
        "en" => "英语",
        "zh" => "中文",
        "ja" => "日语",
        "ko" => "韩语",
        "es" => "西班牙语",
        "fr" => "法语",
        "de" => "德语",
        "it" => "意大利语",
        "pt" => "葡萄牙语",
        "ru" => "俄语",
        other => other,
    }
}

/// Searches for videos made for learners, written as their makers title
/// them, besides the names of channels known for them.
fn graded(language: &str) -> &'static [&'static str] {
    match language {
        "en" => &[
            "VOA Learning English",
            "slow English",
            "graded listening A2 B1",
            "6 minute English",
        ],
        "zh" => &["慢速中文", "可理解输入 中文", "HSK 听力", "汉语 慢速故事"],
        "ja" => &[
            "やさしい日本語",
            "ゆっくり日本語",
            "日本語 聴解 N3",
            "日本語多聴",
        ],
        "ko" => &[
            "쉬운 한국어",
            "천천히 한국어",
            "한국어 듣기 연습",
            "TOPIK 듣기",
        ],
        "es" => &[
            "español comprensible",
            "español lento",
            "comprensión auditiva A2 B1",
            "historias en español",
        ],
        "fr" => &[
            "français facile",
            "français lent",
            "compréhension orale DELF",
            "histoires en français",
        ],
        "de" => &[
            "einfaches Deutsch",
            "langsam gesprochenes Deutsch",
            "Hörverstehen A2 B1",
            "Deutsch lernen Geschichten",
        ],
        "it" => &[
            "italiano lento",
            "italiano comprensibile",
            "comprensione orale italiano",
            "storie in italiano",
        ],
        "pt" => &[
            "português lento",
            "português compreensível",
            "português para estrangeiros",
            "histórias em português",
        ],
        "ru" => &[
            "медленный русский",
            "понятный русский",
            "аудирование РКИ",
            "простые истории на русском",
        ],
        _ => &[],
    }
}

/// What a language's own speakers watch: everyday talk, then news and talks.
fn native(language: &str) -> [&'static [&'static str]; 2] {
    match language {
        "zh" => [
            &["播客 聊天", "日常vlog", "街头采访"],
            &["纪录片", "深度解读", "讲座"],
        ],
        "ja" => [
            &["雑談 ポッドキャスト", "日常 vlog", "街頭インタビュー"],
            &["ドキュメンタリー", "ニュース 解説", "講演"],
        ],
        "ko" => [
            &["팟캐스트 대화", "일상 브이로그", "길거리 인터뷰"],
            &["다큐멘터리", "뉴스 해설", "강연"],
        ],
        "es" => [
            &[
                "podcast conversación",
                "vlog de mi día",
                "entrevistas en la calle",
            ],
            &["documental", "análisis de noticias", "conferencia"],
        ],
        "fr" => [
            &["podcast conversation", "vlog ma journée", "micro-trottoir"],
            &["documentaire", "analyse de l'actualité", "conférence"],
        ],
        "de" => [
            &["Podcast Gespräch", "Vlog mein Alltag", "Straßenumfrage"],
            &["Dokumentation", "Nachrichten Analyse", "Vortrag"],
        ],
        "it" => [
            &[
                "podcast conversazione",
                "vlog la mia giornata",
                "interviste per strada",
            ],
            &["documentario", "analisi delle notizie", "conferenza"],
        ],
        "pt" => [
            &["podcast conversa", "vlog do meu dia", "entrevista na rua"],
            &["documentário", "análise de notícias", "palestra"],
        ],
        "ru" => [
            &["подкаст разговор", "влог мой день", "опрос на улице"],
            &["документальный фильм", "разбор новостей", "лекция"],
        ],
        _ => [
            &[
                "podcast conversation",
                "daily life vlog",
                "street interview",
            ],
            &["documentary", "news analysis", "lecture"],
        ],
    }
}

/// How the scale of `language` splits its levels into three steps: the
/// highest level of the first and of the second.
fn steps(language: &str) -> Option<(i32, i32)> {
    match language {
        "zh" => Some((2, 4)),
        "ja" => Some((2, 3)),
        "ko" => Some((1, 2)),
        "es" | "fr" | "de" | "it" | "ru" | "pt" => Some((2, 4)),
        _ => None,
    }
}

/// Learner-facing picks.
#[module]
pub struct LevelPicks;

#[module]
impl LevelPicks {
    /// Three steps (0 beginner, 1 intermediate, 2 advanced): which one `level` is in `language`; `level` is an index of the English levels for English, else counts from 1, none being -1.
    pub fn tier_of(language: String, level: f64) -> u32 {
        let level = level as i32;
        if level < 0 || (language != "en" && level < 1) {
            return 0;
        }
        if language == "en" {
            return match level {
                ..=0 => 0,
                1..=4 => 1,
                _ => 2,
            };
        }
        match steps(&language) {
            Some((_, _)) if language == "ko" => (level - 1).clamp(0, 2) as u32,
            Some((first, second)) => u32::from(level > first) + u32::from(level > second),
            None => 0,
        }
    }

    /// The level to set for a learner of `language` who says they are at `tier` (0 just starting, 1 beginner, 2 intermediate, 3 advanced), on the low side of each band; none for just starting.
    pub fn level_for_tier(language: String, tier: u32) -> Option<f64> {
        if tier == 0 {
            return None;
        }
        let at = (tier.clamp(1, 3) - 1) as usize;
        let level = match language.as_str() {
            "en" => [0, 2, 5][at],
            "zh" => [2, 4, 6][at],
            "ja" => [2, 3, 4][at],
            "ko" => at as i32 + 1,
            "es" | "fr" | "de" | "it" | "ru" | "pt" => [2, 3, 5][at],
            _ => return None,
        };
        Some(f64::from(level))
    }

    /// The searches for videos of `kind` (`graded`, `native` or `lessons`) in `language` at `tier`; lessons are explained in Chinese when `chinese`.
    pub fn queries(language: String, tier: u32, kind: String, chinese: bool) -> Vec<String> {
        let step = tier.min(2) as usize;
        let name = english_name(&language);
        match kind.as_str() {
            "graded" => {
                let first = format!(
                    "{name} comprehensible input {}",
                    ["beginner", "intermediate", "advanced"][step]
                );
                std::iter::once(first)
                    .chain(graded(&language).iter().map(|q| (*q).to_owned()))
                    .collect()
            }
            "native" => {
                let [everyday, serious] = native(&language);
                let (first, second) = if tier >= 2 {
                    (serious, everyday)
                } else {
                    (everyday, serious)
                };
                first
                    .iter()
                    .chain(second)
                    .map(|q| (*q).to_owned())
                    .collect()
            }
            _ if chinese => {
                let name = chinese_name(&language);
                vec![
                    format!("{name}{} 教程", ["入门", "中级", "高级"][step]),
                    format!("{name} 语法 讲解"),
                    format!("{name} 发音"),
                ]
            }
            _ => vec![
                format!(
                    "learn {name} {}",
                    ["for beginners", "intermediate", "advanced"][step]
                ),
                format!("{name} grammar lesson"),
                format!("{name} pronunciation"),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_and_levels_agree() {
        for language in ["en", "zh", "ja", "ko", "es"] {
            for tier in 1..=3 {
                let level = LevelPicks::level_for_tier(language.into(), tier).unwrap();
                assert_eq!(
                    LevelPicks::tier_of(language.into(), level),
                    tier - 1,
                    "{language} {tier}"
                );
            }
            assert_eq!(LevelPicks::level_for_tier(language.into(), 0), None);
        }
        assert_eq!(LevelPicks::tier_of("en".into(), -1.0), 0);
        assert_eq!(LevelPicks::tier_of("ja".into(), 5.0), 2);
    }

    #[test]
    fn searches_follow_the_kind() {
        let graded = LevelPicks::queries("ja".into(), 0, "graded".into(), false);
        assert_eq!(graded[0], "Japanese comprehensible input beginner");
        assert_eq!(graded.len(), 5);
        let advanced = LevelPicks::queries("ja".into(), 2, "native".into(), false);
        assert_eq!(advanced[0], "ドキュメンタリー");
        let lessons = LevelPicks::queries("ja".into(), 1, "lessons".into(), true);
        assert_eq!(lessons[0], "日语中级 教程");
    }
}
