//! Which faith a title, channel name or description speaks of
//! (lib/faith_traditions.dart `FaithTradition`): the words of each
//! tradition, in `faith_words.txt` as the Flutter app writes them, one
//! tradition a block (`# name parent [strict]`), a strong word as `+word`
//! and a weak one as `-word`. A zone of one tradition keeps the videos that
//! say it at least as much as any other.

use std::collections::HashMap;
use std::sync::LazyLock;

use lumtub_extractor::filter::Language;

/// A strong word counts two, a weak one one.
const STRONG: u32 = 2;
const WEAK: u32 = 1;

const ACCENTED: &str = "áàâäãåąăéèêëęěíìîïóòôöõøúùûüůñńçćčłśšșşźżžțţýřđ";
const PLAIN: &str = "aaaaaaaaeeeeeeiiiioooooouuuuunnccclsssszzzttyrd";
const APOSTROPHES: &str = "'’‘ʼʻ`´";
const SPACES: &str = "-–—_/|·・:,.!?()[]\"“”«»#";

/// [text] in lower case, without Latin accents and apostrophes, with
/// hyphens and other punctuation as spaces: "Greek-Catholic" and "greek
/// catholic", "Jehovah's" and "jehovahs", "católico" and "catolico" read
/// alike (`normalizeFaithText`).
pub(crate) fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        if APOSTROPHES.contains(c) {
            continue;
        }
        match ACCENTED.chars().position(|a| a == c) {
            Some(i) => out.extend(PLAIN.chars().nth(i)),
            None if SPACES.contains(c) => out.push(' '),
            None => out.push(c),
        }
    }
    out
}

/// One word of a tradition: written in a script that leaves spaces between
/// words, it must start a word; ending in `$`, it must be one. In Chinese,
/// Japanese and Korean it may stand anywhere.
struct Marker {
    word: Vec<char>,
    whole: bool,
    anywhere: bool,
}

impl Marker {
    fn new(written: &str) -> Marker {
        let whole = written.ends_with('$');
        let bare = written.strip_suffix('$').unwrap_or(written);
        Marker {
            word: normalize(bare).chars().collect(),
            whole,
            anywhere: written.chars().any(|c| {
                matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'
                    | '\u{f900}'..='\u{faff}' | '\u{ac00}'..='\u{d7af}')
            }),
        }
    }

    /// Whether every text this marker finds, `other` finds as well.
    fn covers(&self, other: &Marker) -> bool {
        if self.whole || self.word.is_empty() {
            return false;
        }
        if self.anywhere {
            other.word.windows(self.word.len()).any(|w| w == self.word)
        } else {
            other.word.starts_with(&self.word) && !other.anywhere
        }
    }

    /// Whether the word, written in `text` from `at` to `end`, counts there.
    fn found_at(&self, text: &[char], at: usize, end: usize) -> bool {
        self.anywhere
            || !(at > 0 && text[at - 1].is_alphanumeric())
                && !(self.whole && text.get(end).is_some_and(|c| c.is_alphanumeric()))
    }
}

struct Tradition {
    name: String,
    parent: Option<usize>,
    strict: bool,
}

#[derive(Default)]
struct Node {
    next: HashMap<char, usize>,
    /// The words that end here, by their place in `Faith::placed`.
    ends: Vec<usize>,
}

/// Every tradition's words, found in one pass over a text.
struct Faith {
    traditions: Vec<Tradition>,
    /// Each tradition and its branches, by index.
    families: Vec<Vec<usize>>,
    /// The branches whose words count against each tradition: every
    /// sibling's family, every ancestor's siblings' families.
    rivals: Vec<Vec<Vec<usize>>>,
    /// A word, the tradition it belongs to and what it scores.
    placed: Vec<(Marker, usize, u32)>,
    trie: Vec<Node>,
}

static FAITH: LazyLock<Faith> = LazyLock::new(|| Faith::parse(include_str!("../faith_words.txt")));

impl Faith {
    fn parse(data: &str) -> Faith {
        let mut traditions: Vec<Tradition> = Vec::new();
        let mut words: Vec<Vec<(String, u32)>> = Vec::new();
        for line in data.lines() {
            if let Some(head) = line.strip_prefix("# ") {
                let mut parts = head.split(' ');
                let name = parts.next().unwrap_or_default().to_owned();
                let parent = parts
                    .next()
                    .and_then(|p| traditions.iter().position(|t| t.name == p));
                let strict = parts.next() == Some("strict");
                traditions.push(Tradition {
                    name,
                    parent,
                    strict,
                });
                words.push(Vec::new());
            } else if let (Some(list), Some(word)) = (words.last_mut(), line.get(1..)) {
                match line.as_bytes()[0] {
                    b'+' => list.push((word.to_owned(), STRONG)),
                    b'-' => list.push((word.to_owned(), WEAK)),
                    _ => {}
                }
            }
        }
        let line_of = |t: usize| {
            let mut line = vec![t];
            let mut at = t;
            while let Some(parent) = traditions[at].parent {
                line.push(parent);
                at = parent;
            }
            line
        };
        let families: Vec<Vec<usize>> = (0..traditions.len())
            .map(|t| {
                (0..traditions.len())
                    .filter(|&u| line_of(u).contains(&t))
                    .collect()
            })
            .collect();
        let rivals = (0..traditions.len())
            .map(|t| {
                line_of(t)
                    .into_iter()
                    .flat_map(|x| {
                        (0..traditions.len())
                            .filter(|&o| o != x && traditions[o].parent == traditions[x].parent)
                            .map(|o| families[o].clone())
                            .collect::<Vec<_>>()
                    })
                    .collect()
            })
            .collect();
        let mut placed = Vec::new();
        let mut trie = vec![Node::default()];
        for (t, list) in words.iter().enumerate() {
            let markers: Vec<(Marker, u32)> =
                list.iter().map(|(w, s)| (Marker::new(w), *s)).collect();
            // A word another of the tradition's words already finds is left
            // out: "christianity" is found by "christian", "lutheran" by
            // "luther", so a title saying it once counts once. A weak word
            // may be covered by a strong one, not the other way round.
            let kept: Vec<bool> = markers
                .iter()
                .enumerate()
                .map(|(i, (m, score))| {
                    !m.word.is_empty()
                        && !markers.iter().enumerate().any(|(j, (o, other))| {
                            j != i && (*other == STRONG || *score == WEAK) && o.covers(m)
                        })
                })
                .collect();
            for ((marker, score), keep) in markers.into_iter().zip(kept) {
                if !keep {
                    continue;
                }
                let mut node = 0;
                for &c in &marker.word {
                    node = match trie[node].next.get(&c) {
                        Some(&next) => next,
                        None => {
                            trie.push(Node::default());
                            let next = trie.len() - 1;
                            trie[node].next.insert(c, next);
                            next
                        }
                    };
                }
                trie[node].ends.push(placed.len());
                placed.push((marker, t, score));
            }
        }
        Faith {
            traditions,
            families,
            rivals,
            placed,
            trie,
        }
    }

    /// What `text` scores for each tradition: each of its words found
    /// counts once.
    fn scores(&self, text: &str) -> Vec<u32> {
        let chars: Vec<char> = text.chars().collect();
        let mut scores = vec![0; self.traditions.len()];
        let mut found = vec![false; self.placed.len()];
        for at in 0..chars.len() {
            let mut node = self.trie[0].next.get(&chars[at]).copied();
            let mut end = at + 1;
            while let Some(n) = node {
                for &p in &self.trie[n].ends {
                    let (marker, tradition, score) = &self.placed[p];
                    if !found[p] && marker.found_at(&chars, at, end) {
                        found[p] = true;
                        scores[*tradition] += score;
                    }
                }
                node = chars
                    .get(end)
                    .and_then(|c| self.trie[n].next.get(c))
                    .copied();
                end += 1;
            }
        }
        scores
    }
}

/// The place of the tradition named `name` (as lib/faith_traditions.dart
/// names it: `catholic`, `easternCatholic`).
pub(crate) fn find(name: &str) -> Option<usize> {
    FAITH.traditions.iter().position(|t| t.name == name)
}

/// Whether a text, put through [normalize], belongs in a zone of tradition
/// `t`: it says this tradition at least as much as any one other. A video
/// naming none is kept unless `strict`, or the tradition is one of
/// Christianity's churches (`admitsText`).
pub(crate) fn admits_text(t: usize, text: &str, strict: bool) -> bool {
    let faith = &*FAITH;
    let scores = faith.scores(text);
    let sum = |branch: &[usize]| branch.iter().map(|&u| scores[u]).sum::<u32>();
    let own = sum(&faith.families[t]);
    let rival = faith.rivals[t].iter().map(|b| sum(b)).max().unwrap_or(0);
    if own == 0 {
        return rival == 0 && !strict;
    }
    own >= rival
}

/// Whether tradition `t` keeps only the videos that name it.
pub(crate) fn is_strict(t: usize) -> bool {
    FAITH.traditions[t].strict
}

/// Whether the words of the traditions are written for `language`
/// (`faithMarkerLanguages`). In another one a video naming nothing cannot be
/// told from one naming something not listed, so no zone there keeps only
/// the videos that name it.
pub(crate) fn has_words(language: Language) -> bool {
    use Language::*;
    matches!(
        language,
        Any | Zh | Ja | Ko | En | Es | Fr | De | Pt | Ru | It | Pl | Uk | El
    )
}

/// Whether a video with this title, channel and description's start belongs
/// in a zone of tradition `t` (`FaithTradition.admits`).
pub(crate) fn admits(
    t: usize,
    title: &str,
    channel: &str,
    description: &str,
    strict: bool,
) -> bool {
    admits_text(
        t,
        &normalize(&format!("{title}\n{channel}\n{description}")),
        strict,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Faith.admits` as the Flutter tests ask it: strict as the tradition is.
    fn admits_in(tradition: &str, title: &str, channel: &str, description: &str) -> bool {
        let t = find(tradition).expect("a tradition of lib/faith_traditions.dart");
        admits(t, title, channel, description, is_strict(t))
    }

    fn keeps(tradition: &str, title: &str) -> bool {
        admits_in(tradition, title, "", "")
    }

    #[test]
    fn the_catholic_zone_leaves_out_chinese_protestant_videos() {
        for title in [
            "天主教要理讲座 第三讲",
            "玫瑰经 光明五端",
            "聖母無原罪瞻禮 彌撒直播",
            "教宗良十四世公開接見",
            "天主教和基督教的区别是什么？",
        ] {
            assert!(keeps("catholic", title), "{title}");
        }
        assert!(admits_in(
            "catholic",
            "主日弥撒 常年期第三十三主日",
            "台北总教区",
            ""
        ));
        for title in [
            "基督教 主日崇拜 | 牧师讲道",
            "赞美之泉 敬拜赞美诗 合集",
            // Saying neither is not enough in a Catholic zone.
            "约翰福音第三章 查经",
        ] {
            assert!(!keeps("catholic", title), "{title}");
        }
        assert!(!admits_in(
            "catholic",
            "罗马书查经 第五课",
            "基督教灵粮堂",
            ""
        ));
        assert!(!admits_in(
            "catholic",
            "主日信息：因信称义",
            "",
            "欢迎来到我们的团契，经文采用和合本"
        ));
    }

    #[test]
    fn orthodox_eastern_catholic_and_oriental_orthodox_keep_apart() {
        assert!(keeps("orthodox", "东正教神父谈祈祷"));
        assert!(!keeps("catholic", "东正教神父谈祈祷"));
        assert!(!keeps("orthodox", "Byzantine Catholic Divine Liturgy"));
        assert!(keeps(
            "easternCatholic",
            "Byzantine Catholic Divine Liturgy"
        ));
        assert!(keeps(
            "easternCatholic",
            "Ukrainian Greek-Catholic Church: a history"
        ));
        assert!(!keeps("easternCatholic", "Latin Mass at St Peter"));
        assert!(keeps("catholic", "Byzantine Catholic Divine Liturgy"));
        assert!(!keeps("orthodox", "Coptic Orthodox Liturgy of St Basil"));
        assert!(keeps(
            "orientalOrthodox",
            "Coptic Orthodox Liturgy of St Basil"
        ));
        assert!(!keeps("orientalOrthodox", "Coptic Catholic Mass"));
        assert!(!admits_in(
            "orthodox",
            "Orthodox Jewish wedding",
            "Jewish life",
            ""
        ));
        assert!(keeps("orthodox", "Life on Mount Athos"));
    }

    #[test]
    fn protestant_branches_keep_to_themselves() {
        let baptist = |t| admits_in(t, "Sunday sermon", "First Baptist Church", "");
        assert!(baptist("protestant"));
        assert!(baptist("baptist"));
        assert!(!baptist("lutheran"));
        assert!(keeps(
            "lutheran",
            "Evangelical Lutheran Church in America worship"
        ));
        assert!(keeps("lutheran", "信义会 主日崇拜"));
        assert!(keeps("reformed", "长老会 主日讲道"));
        assert!(keeps("anglican", "Choral Evensong from Westminster Abbey"));
        assert!(!admits_in(
            "protestant",
            "Holy Mass from St Peter's Basilica",
            "Vatican News",
            ""
        ));
        assert!(!admits_in(
            "protestant",
            "Book of Mormon study",
            "Latter-day Saints",
            ""
        ));
        assert!(!admits_in(
            "catholic",
            "Jehovah's Witnesses broadcast",
            "JW Broadcasting",
            ""
        ));
    }

    #[test]
    fn other_faiths_keep_their_own_zones() {
        // Not strict: a video naming nothing is kept, one naming another
        // faith is not.
        assert!(keeps("buddhism", "心经讲解 第一集"));
        assert!(!keeps("buddhism", "基督教 牧师 见证"));
        assert!(keeps("pureLand", "净土法门 念佛开示"));
        assert!(!keeps("pureLand", "仁波切 大圆满 开示"));
        assert!(keeps("tibetanBuddhism", "仁波切 大圆满 开示"));
        assert!(keeps("zen", "禅宗公案 讲解"));
        assert!(keeps("zen", "Zendaya interview"));
        assert!(!keeps("chineseBuddhism", "一贯道 道亲 分享"));
        assert!(keeps("taoism", "道德经 第一章 讲解"));
        assert!(!keeps("taoism", "佛教 法师 开示"));
        assert!(keeps("confucianism", "心理学入门"));
        assert!(!keeps("judaism", "Messianic Jews worship Yeshua"));
        assert!(keeps("judaism", "Weekly Torah portion with Rabbi Sacks"));
        assert!(keeps("islam", "Islam and Christianity compared"));
        assert!(!keeps("islam", "Christian pastor reacts to the Quran"));
        assert!(!admits_in(
            "islam",
            "Sunday worship with pastor John",
            "Grace Church",
            ""
        ));
        assert!(!keeps("sunni", "Majlis of Imam Hussain — Muharram night"));
        assert!(keeps("shia", "Majlis of Imam Hussain — Muharram night"));
        assert!(admits_in("hinduism", "Krishna bhajan", "ISKCON", ""));
        assert!(!keeps("sikhism", "Hindu puja aarti"));
    }

    #[test]
    fn words_match_whole_words_or_word_starts_after_accents_and_punctuation() {
        assert_eq!(
            normalize("Jehovah's Witnesses — Católico, Greek-Catholic"),
            "jehovahs witnesses   catolico  greek catholic"
        );
        assert_eq!(ACCENTED.chars().count(), PLAIN.chars().count());
        assert!(admits_in(
            "catholic",
            "Santa Messa e Rosario",
            "Parrocchia San Pio",
            ""
        ));
        assert!(admits_in("catholic", "Misa de hoy", "Iglesia Católica", ""));
        assert!(!keeps("catholic", "Popeye cartoon"));
        assert!(keeps("christianity", "Cristiano Ronaldo goals"));
        assert!(keeps("buddhism", "Christopher Nolan interview"));
        assert!(!keeps("buddhism", "Cristiano Ronaldo goals"));
        let catholic = find("catholic").expect("catholic");
        assert!(admits(catholic, "办公教程 Excel 入门", "", "", false));
    }

    #[test]
    fn traditions_nest_as_the_flutter_app_has_them() {
        let strict: Vec<&str> = FAITH
            .traditions
            .iter()
            .filter(|t| t.strict)
            .map(|t| t.name.as_str())
            .collect();
        for name in [
            "catholic",
            "easternCatholic",
            "orthodox",
            "orientalOrthodox",
            "protestant",
            "lutheran",
            "baptist",
        ] {
            assert!(strict.contains(&name), "{name}");
        }
        assert!(!is_strict(find("christianity").expect("christianity")));
        assert!(!is_strict(find("buddhism").expect("buddhism")));
        assert_eq!(FAITH.traditions.len(), 38);
    }

    #[test]
    fn no_word_is_listed_twice_for_one_tradition_and_none_is_empty() {
        let mut seen = std::collections::HashSet::new();
        for (t, tradition) in FAITH.traditions.iter().enumerate() {
            for line in include_str!("../faith_words.txt")
                .split("\n# ")
                .filter(|block| block.starts_with(&tradition.name))
                .flat_map(|block| block.lines().skip(1))
            {
                assert!(line.len() > 1, "{}", tradition.name);
                assert!(
                    seen.insert((t, line.to_owned())),
                    "{}: {line}",
                    tradition.name
                );
            }
        }
    }
}
