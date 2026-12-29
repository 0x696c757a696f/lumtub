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
        "pl" => "Polish",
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
        "pl" => "波兰语",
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
        "pl" => &[
            "polski dla obcokrajowców",
            "wolny polski",
            "rozumienie ze słuchu A2 B1",
            "opowiadania po polsku",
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
        "pl" => [
            &["podcast rozmowa", "vlog dzień z życia", "sonda uliczna"],
            &["film dokumentalny", "komentarz do wydarzeń", "wykład"],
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
        "es" | "fr" | "de" | "it" | "ru" | "pt" | "pl" => Some((2, 4)),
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
            "es" | "fr" | "de" | "it" | "ru" | "pt" | "pl" => [2, 3, 5][at],
            _ => return None,
        };
        Some(f64::from(level))
    }
}

/// The searches for videos of `kind` (`graded`, `native` or `lessons`) in
/// `language` at `tier`, in steps: the next step is searched when the one
/// before runs out. Lessons are explained in Chinese when `chinese`, and
/// name the level `tag` where it helps.
pub(crate) fn searches(
    language: &str,
    tier: u32,
    kind: &str,
    chinese: bool,
    tag: Option<&str>,
) -> Vec<Vec<String>> {
    let step = tier.min(2) as usize;
    let name = english_name(language);
    let tagged = |words: String| match tag {
        Some(tag) => format!("{words} {tag}"),
        None => words,
    };
    match kind {
        "graded" => {
            let first = format!(
                "{name} comprehensible input {}",
                ["beginner", "intermediate", "advanced"][step]
            );
            vec![
                std::iter::once(first)
                    .chain(graded(language).iter().map(|q| (*q).to_owned()))
                    .collect(),
            ]
        }
        "native" => {
            let [everyday, serious] = native(language);
            let steps = if tier >= 2 {
                [serious, everyday]
            } else {
                [everyday, serious]
            };
            steps
                .iter()
                .map(|queries| queries.iter().map(|q| (*q).to_owned()).collect())
                .collect()
        }
        _ if chinese => {
            let name = chinese_name(language);
            vec![vec![
                tagged(format!("{name}{} 教程", ["入门", "中级", "高级"][step])),
                tagged(format!("{name} 语法 讲解")),
                format!("{name} 发音"),
            ]]
        }
        _ => vec![vec![
            tagged(format!(
                "learn {name} {}",
                ["for beginners", "intermediate", "advanced"][step]
            )),
            tagged(format!("{name} grammar lesson")),
            format!("{name} pronunciation"),
        ]],
    }
}

/// What lessons of `language` at `level` call their level: the exam's own
/// name where the language has one (N5, HSK 3, TOPIK I), else CEFR; none
/// without a level.
pub(crate) fn level_tag(language: &str, level: Option<i64>) -> Option<String> {
    let level = level?;
    if language == "en" {
        return Some(
            ["A2", "B1", "B1", "B2", "B2", "C1", "C2"][level.clamp(0, 6) as usize].to_owned(),
        );
    }
    match language {
        "zh" => Some(format!("HSK {}", level.clamp(1, 7))),
        "ja" => Some(format!("N{}", 6 - level.clamp(1, 5))),
        "ko" => Some(if level <= 1 { "TOPIK I" } else { "TOPIK II" }.to_owned()),
        "es" | "fr" | "de" | "it" | "ru" | "pt" | "pl" => {
            Some(["A1", "A2", "B1", "B2", "C1", "C2"][level.clamp(1, 6) as usize - 1].to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_and_levels_agree() {
        for language in ["en", "zh", "ja", "ko", "es", "pl"] {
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
        let graded = searches("ja", 0, "graded", false, None);
        assert_eq!(graded[0][0], "Japanese comprehensible input beginner");
        assert_eq!(graded[0].len(), 5);
        let advanced = searches("ja", 2, "native", false, None);
        assert_eq!(advanced[0][0], "ドキュメンタリー");
        assert_eq!(advanced.len(), 2);
        let lessons = searches("ja", 1, "lessons", true, Some("N3"));
        assert_eq!(lessons[0][0], "日语中级 教程 N3");
        assert_eq!(lessons[0][2], "日语 发音");
        let english = searches("de", 0, "lessons", false, None);
        assert_eq!(english[0][0], "learn German for beginners");
    }

    #[test]
    fn levels_are_named_as_their_exam_does() {
        assert_eq!(level_tag("ja", Some(5)).as_deref(), Some("N1"));
        assert_eq!(level_tag("zh", Some(3)).as_deref(), Some("HSK 3"));
        assert_eq!(level_tag("ko", Some(2)).as_deref(), Some("TOPIK II"));
        assert_eq!(level_tag("en", Some(2)).as_deref(), Some("B1"));
        assert_eq!(level_tag("es", Some(4)).as_deref(), Some("B2"));
        assert_eq!(level_tag("es", None), None);
    }
}
