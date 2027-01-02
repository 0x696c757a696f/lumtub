//! The learning pack's word lists that are plain text, and the tokens a
//! subtitle line is cut into (lib/learning/word_token.dart,
//! packed_lines.dart, chinese_dictionary.dart, japanese_dictionary.dart,
//! latin_language.dart, word_levels.dart): the Chinese (CC-CEDICT) and
//! Japanese (JMdict) dictionaries read into one buffer with a sorted key
//! index, pinyin marks, Japanese deinflection, the guess at which Latin
//! language a line is in, and the word levels read beside a dictionary.

use std::collections::HashMap;

/// A piece of a subtitle line: a word to look up, or what lies between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub text: String,
    /// What is written above it: pinyin, kana or romanization.
    pub reading: Option<String>,
    pub is_word: bool,
    /// What to look up when it differs from the text.
    pub lookup: Option<String>,
    pub language: Option<String>,
}

impl Token {
    pub fn word(
        text: &str,
        reading: Option<String>,
        lookup: Option<String>,
        language: &str,
    ) -> Token {
        Token {
            text: text.to_owned(),
            reading,
            is_word: true,
            lookup,
            language: Some(language.to_owned()).filter(|l| !l.is_empty()),
        }
    }

    pub fn between(text: &str, language: &str) -> Token {
        Token {
            text: text.to_owned(),
            reading: None,
            is_word: false,
            lookup: None,
            language: Some(language.to_owned()).filter(|l| !l.is_empty()),
        }
    }

    pub fn key(&self) -> &str {
        self.lookup.as_deref().unwrap_or(&self.text)
    }

    /// The language of the dictionary it is looked up in.
    pub fn language(&self) -> &str {
        self.language
            .as_deref()
            .unwrap_or(if self.text.chars().next().is_some_and(is_han) {
                "zh"
            } else {
                "en"
            })
    }

    /// The same word without its reading.
    pub fn plain(&self) -> Token {
        Token {
            reading: None,
            ..self.clone()
        }
    }
}

/// What a saved index starts with; another layout takes another name.
const INDEX_MAGIC: &[u8; 8] = b"LTIDX001";
/// Magic, the source's stamp, the counts of lines, keys and data bytes and
/// one number of the dictionary's own.
const HEADER: usize = 32;

/// The bytes of an index: built in memory, or a saved one mapped.
pub(crate) type IndexBytes = Box<dyn AsRef<[u8]> + Send + Sync>;

/// A word list's lines in one buffer, found by the keys each line names
/// (`PackedLines`): the keys sorted, a key's lines in file order. The buffer
/// is what is saved: the header, (start, end) of each line, (start, end,
/// line) of each key sorted by key then line, then the text. Numbers are
/// little-endian; ranges are within the text.
pub(crate) struct TextIndex {
    buffer: IndexBytes,
    lines: usize,
    keys: usize,
}

impl TextIndex {
    /// Reads `data`'s lines; `keys_of` names the keys of one line as byte
    /// ranges within it, and `note` is asked for a number to keep once all
    /// are read. `stamp` tells which source this was.
    pub fn build(
        data: Vec<u8>,
        stamp: u64,
        keys_of: impl Fn(&[u8]) -> Vec<(usize, usize)>,
        note: impl FnOnce() -> u32,
    ) -> TextIndex {
        let mut lines = Vec::new();
        let mut keys = Vec::new();
        let mut start = 0;
        while start < data.len() {
            let mut end = data[start..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(data.len(), |n| start + n);
            let next = end + 1;
            if end > start && data[end - 1] == b'\r' {
                end -= 1;
            }
            let found: Vec<_> = keys_of(&data[start..end])
                .into_iter()
                .filter(|(from, to)| to > from)
                .collect();
            if !found.is_empty() {
                let line = lines.len() as u32;
                lines.push((start as u32, end as u32));
                keys.extend(
                    found
                        .into_iter()
                        .map(|(from, to)| ((start + from) as u32, (start + to) as u32, line)),
                );
            }
            start = next;
        }
        keys.sort_by(|a: &(u32, u32, u32), b| {
            data[a.0 as usize..a.1 as usize]
                .cmp(&data[b.0 as usize..b.1 as usize])
                .then(a.2.cmp(&b.2))
        });
        keys.dedup_by(|b, a| {
            data[a.0 as usize..a.1 as usize] == data[b.0 as usize..b.1 as usize] && a.2 == b.2
        });
        let mut buffer =
            Vec::with_capacity(HEADER + lines.len() * 8 + keys.len() * 12 + data.len());
        buffer.extend_from_slice(INDEX_MAGIC);
        buffer.extend_from_slice(&stamp.to_le_bytes());
        for n in [lines.len(), keys.len(), data.len(), note() as usize] {
            buffer.extend_from_slice(&(n as u32).to_le_bytes());
        }
        let (line_count, key_count) = (lines.len(), keys.len());
        for (from, to) in lines {
            buffer.extend_from_slice(&from.to_le_bytes());
            buffer.extend_from_slice(&to.to_le_bytes());
        }
        for (from, to, line) in keys {
            for n in [from, to, line] {
                buffer.extend_from_slice(&n.to_le_bytes());
            }
        }
        buffer.extend_from_slice(&data);
        TextIndex {
            buffer: Box::new(buffer),
            lines: line_count,
            keys: key_count,
        }
    }

    /// A saved index, read in place; none when it is not one of this layout
    /// and source, or is cut short. Only the header is read here, so that
    /// opening pages nothing else in.
    pub fn view(buffer: IndexBytes, stamp: u64) -> Option<TextIndex> {
        let bytes: &[u8] = (*buffer).as_ref();
        if bytes.len() < HEADER || &bytes[..8] != INDEX_MAGIC || bytes[8..16] != stamp.to_le_bytes()
        {
            return None;
        }
        let (lines, keys, data) = (number(bytes, 16), number(bytes, 20), number(bytes, 24));
        let length = lines
            .checked_mul(8)?
            .checked_add(keys.checked_mul(12)?)?
            .checked_add(data)?
            .checked_add(HEADER)?;
        (length == bytes.len()).then_some(TextIndex {
            buffer,
            lines,
            keys,
        })
    }

    /// The index as it is saved.
    pub fn saved(&self) -> &[u8] {
        (*self.buffer).as_ref()
    }

    pub fn note(&self) -> u32 {
        number(self.saved(), 28) as u32
    }

    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.lines
    }

    /// The text from `from` to `to`; empty for a range a damaged file names
    /// outside it.
    fn text(&self, from: usize, to: usize) -> &[u8] {
        let data = &self.saved()[HEADER + self.lines * 8 + self.keys * 12..];
        data.get(from..to).unwrap_or_default()
    }

    /// The key and the line of key `i`.
    fn key(&self, i: usize) -> (&[u8], usize) {
        let bytes = self.saved();
        let at = HEADER + self.lines * 8 + i * 12;
        let key = self.text(number(bytes, at), number(bytes, at + 4));
        (key, number(bytes, at + 8))
    }

    /// The first key `below` does not hold for.
    fn first_not(&self, below: impl Fn(&[u8]) -> bool) -> usize {
        let (mut from, mut to) = (0, self.keys);
        while from < to {
            let mid = from + (to - from) / 2;
            if below(self.key(mid).0) {
                from = mid + 1;
            } else {
                to = mid;
            }
        }
        from
    }

    fn range(&self, key: &str) -> std::ops::Range<usize> {
        let key = key.as_bytes();
        if key.is_empty() {
            return 0..0;
        }
        self.first_not(|k| k < key)..self.first_not(|k| k <= key)
    }

    pub fn contains(&self, key: &str) -> bool {
        !self.range(key).is_empty()
    }

    /// The lines `key` names, in file order.
    pub fn lines_of(&self, key: &str) -> Vec<String> {
        self.range(key)
            .map(|i| {
                let line = self.key(i).1;
                if line >= self.lines {
                    return String::new();
                }
                let at = HEADER + line * 8;
                let text = self.text(number(self.saved(), at), number(self.saved(), at + 4));
                String::from_utf8_lossy(text).into_owned()
            })
            .collect()
    }
}

/// The little-endian number at `at`; 0 past the end.
fn number(bytes: &[u8], at: usize) -> usize {
    bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map_or(0, |b| u32::from_le_bytes(b) as usize)
}

/// Whether `c` is a Han character (`ChineseDictionary.isHan`).
pub(crate) fn is_han(c: char) -> bool {
    matches!(c as u32,
        0x4e00..=0x9fff | 0x3400..=0x4dbf | 0x20000..=0x323af | 0xf900..=0xfaff | 0x3007)
}

/// Whether a line is Chinese: Han letters and no kana.
pub(crate) fn looks_chinese(text: &str) -> bool {
    let mut han = false;
    for c in text.chars() {
        if matches!(c as u32, 0x3040..=0x30ff | 0x31f0..=0x31ff) {
            return false;
        }
        han = han || is_han(c);
    }
    han
}

pub(crate) fn looks_japanese(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0x3040..=0x30ff) && !matches!(c as u32, 0x30fb | 0x30fc))
}

pub(crate) fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xac00..=0xd7a3)
}

pub(crate) fn looks_korean(text: &str) -> bool {
    text.chars().filter(|&c| is_hangul(c)).count() >= 2
}

pub(crate) fn looks_cyrillic(text: &str) -> bool {
    text.chars()
        .filter(|&c| matches!(c as u32, 0x0400..=0x04ff))
        .count()
        >= 2
}

/// Latin letters only, two or more (`EnglishDictionary.looksLatin`).
pub(crate) fn looks_latin(text: &str) -> bool {
    let (mut latin, mut other) = (0, 0);
    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            latin += 1;
        } else if matches!(c as u32, 0x2e80..=0x9fff | 0xac00..=0xd7af | 0x0400..=0x06ff) {
            other += 1;
        }
    }
    latin >= 2 && other == 0
}

/// One entry of the Chinese dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChineseEntry {
    pub traditional: String,
    pub simplified: String,
    pub pinyin: String,
    pub senses: Vec<String>,
}

impl ChineseEntry {
    pub fn parse(line: &str) -> Option<ChineseEntry> {
        let first = line.find(' ')?;
        let second = first + 1 + line[first + 1..].find(' ')?;
        let open = second + line[second..].find('[')?;
        let close = open + line[open..].find(']')?;
        Some(ChineseEntry {
            traditional: line[..first].to_owned(),
            simplified: line[first + 1..second].to_owned(),
            pinyin: line[open + 1..close].to_owned(),
            senses: line[close + 1..]
                .trim()
                .split('/')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }

    pub fn marked(&self) -> String {
        pinyin_marks(&self.pinyin)
    }
}

/// The pinyin of a line (between its brackets), or empty.
fn pinyin_of(line: &str) -> &str {
    match (line.find('['), line.find(']')) {
        (Some(open), Some(close)) if close > open => &line[open + 1..close],
        _ => "",
    }
}

/// Pinyin with tone numbers (`kan4`) as marks (`kàn`).
pub(crate) fn pinyin_marks(numbered: &str) -> String {
    numbered
        .split(' ')
        .map(syllable)
        .collect::<Vec<_>>()
        .join(" ")
}

fn syllable(s: &str) -> String {
    let mut text = s.replace("u:", "ü").replace("U:", "Ü").replace('v', "ü");
    let Some(last) = text.chars().last() else {
        return text;
    };
    let Some(tone) = last.to_digit(10) else {
        return text;
    };
    text.pop();
    if !(1..=4).contains(&tone) {
        return text;
    }
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let at = if let Some(a) = lower.iter().position(|&c| c == 'a') {
        Some(a)
    } else if let Some(e) = lower.iter().position(|&c| c == 'e') {
        Some(e)
    } else if let Some(o) = lower.windows(2).position(|w| w == ['o', 'u']) {
        Some(o)
    } else {
        lower.iter().rposition(|c| "aeiouü".contains(*c))
    };
    let Some(at) = at else { return text };
    let marks = |c: char| -> Option<[char; 4]> {
        Some(match c {
            'a' => ['ā', 'á', 'ǎ', 'à'],
            'e' => ['ē', 'é', 'ě', 'è'],
            'i' => ['ī', 'í', 'ǐ', 'ì'],
            'o' => ['ō', 'ó', 'ǒ', 'ò'],
            'u' => ['ū', 'ú', 'ǔ', 'ù'],
            'ü' => ['ǖ', 'ǘ', 'ǚ', 'ǜ'],
            'A' => ['Ā', 'Á', 'Ǎ', 'À'],
            'E' => ['Ē', 'É', 'Ě', 'È'],
            'O' => ['Ō', 'Ó', 'Ǒ', 'Ò'],
            _ => return None,
        })
    };
    let Some(marks) = marks(chars[at]).or_else(|| marks(chars[at].to_ascii_lowercase())) else {
        return text;
    };
    let mut out: String = chars[..at].iter().collect();
    out.push(marks[tone as usize - 1]);
    out.extend(&chars[at + 1..]);
    out
}

/// The readings a word has most often, whatever its first entry says.
const USUAL_ZH: &[(&str, &str)] = &[
    ("了", "le5"),
    ("的", "de5"),
    ("得", "de5"),
    ("地", "de5"),
    ("着", "zhe5"),
    ("著", "zhe5"),
    ("都", "dou1"),
    ("还", "hai2"),
    ("還", "hai2"),
    ("和", "he2"),
    ("为", "wei4"),
    ("為", "wei4"),
    ("行", "xing2"),
    ("长", "chang2"),
    ("長", "chang2"),
    ("只", "zhi3"),
    ("要", "yao4"),
    ("会", "hui4"),
    ("會", "hui4"),
    ("种", "zhong3"),
    ("種", "zhong3"),
    ("重", "zhong4"),
    ("便", "bian4"),
    ("觉", "jue2"),
    ("覺", "jue2"),
    ("看", "kan4"),
    ("好", "hao3"),
    ("少", "shao3"),
    ("没", "mei2"),
    ("沒", "mei2"),
    ("说", "shuo1"),
    ("說", "shuo1"),
    ("一", "yi1"),
    ("不", "bu4"),
    ("个", "ge4"),
    ("個", "ge4"),
    ("们", "men5"),
    ("們", "men5"),
    ("吗", "ma5"),
    ("嗎", "ma5"),
    ("呢", "ne5"),
    ("吧", "ba5"),
    ("么", "me5"),
    ("麼", "me5"),
    ("这", "zhe4"),
    ("這", "zhe4"),
    ("那", "na4"),
    ("哪", "na3"),
    ("啊", "a5"),
    ("大", "da4"),
    ("中", "zhong1"),
    ("发", "fa1"),
    ("發", "fa1"),
    ("干", "gan4"),
    ("乐", "le4"),
    ("樂", "le4"),
    ("差", "cha4"),
    ("数", "shu4"),
    ("數", "shu4"),
    ("处", "chu4"),
    ("處", "chu4"),
    ("当", "dang1"),
    ("當", "dang1"),
    ("相", "xiang1"),
    ("空", "kong1"),
    ("教", "jiao1"),
    ("将", "jiang1"),
    ("將", "jiang1"),
    ("给", "gei3"),
    ("給", "gei3"),
    ("把", "ba3"),
    ("被", "bei4"),
    ("也", "ye3"),
    ("是", "shi4"),
    ("我", "wo3"),
    ("你", "ni3"),
    ("他", "ta1"),
    ("她", "ta1"),
    ("它", "ta1"),
    ("有", "you3"),
    ("在", "zai4"),
    ("就", "jiu4"),
    ("都是", "dou1 shi4"),
    ("什么", "shen2 me5"),
    ("什麼", "shen2 me5"),
    ("怎么", "zen3 me5"),
    ("怎麼", "zen3 me5"),
    ("这么", "zhe4 me5"),
    ("這麼", "zhe4 me5"),
    ("那么", "na4 me5"),
    ("那麼", "na4 me5"),
    ("多么", "duo1 me5"),
    ("为什么", "wei4 shen2 me5"),
    ("為什麼", "wei4 shen2 me5"),
    ("觉得", "jue2 de5"),
    ("覺得", "jue2 de5"),
    ("东西", "dong1 xi5"),
    ("東西", "dong1 xi5"),
    ("朋友", "peng2 you5"),
    ("时候", "shi2 hou5"),
    ("時候", "shi2 hou5"),
];

/// The Chinese dictionary (CC-CEDICT).
pub(crate) struct ChineseDictionary {
    index: TextIndex,
    /// The longest word, in characters, 1 to 8.
    longest: usize,
}

impl ChineseDictionary {
    #[cfg(test)]
    pub fn from_bytes(bytes: Vec<u8>) -> ChineseDictionary {
        ChineseDictionary::build(bytes, 0)
    }

    /// The dictionary in `bytes`, its index to be saved under `stamp`.
    pub fn build(bytes: Vec<u8>, stamp: u64) -> ChineseDictionary {
        let longest = std::cell::Cell::new(1);
        let keys_of = |line: &[u8]| {
            if line.is_empty() || line[0] == b'#' {
                return Vec::new();
            }
            let Some(first) = line.iter().position(|&b| b == b' ') else {
                return Vec::new();
            };
            let Some(second) = line[first + 1..].iter().position(|&b| b == b' ') else {
                return Vec::new();
            };
            let second = first + 1 + second;
            if !line[second..].contains(&b'[') {
                return Vec::new();
            }
            let count = line[first + 1..second]
                .iter()
                .filter(|&&b| b & 0xc0 != 0x80)
                .count();
            longest.set(longest.get().max(count));
            vec![(first + 1, second), (0, first)]
        };
        let index = TextIndex::build(bytes, stamp, keys_of, || longest.get().clamp(1, 8) as u32);
        ChineseDictionary::of(index)
    }

    /// The dictionary [Self::saved] wrote, read in place.
    pub fn view(buffer: IndexBytes, stamp: u64) -> Option<ChineseDictionary> {
        TextIndex::view(buffer, stamp).map(ChineseDictionary::of)
    }

    fn of(index: TextIndex) -> ChineseDictionary {
        let longest = (index.note() as usize).clamp(1, 8);
        ChineseDictionary { index, longest }
    }

    pub fn saved(&self) -> &[u8] {
        self.index.saved()
    }

    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.index.size()
    }

    pub fn lookup(&self, word: &str) -> Vec<ChineseEntry> {
        self.index
            .lines_of(word)
            .iter()
            .filter_map(|l| ChineseEntry::parse(l))
            .collect()
    }

    #[cfg(test)]
    pub fn contains(&self, word: &str) -> bool {
        self.index.contains(word)
    }

    pub fn reading_of(&self, word: &str) -> Option<String> {
        if let Some((_, usual)) = USUAL_ZH.iter().find(|(w, _)| *w == word) {
            return Some(pinyin_marks(usual));
        }
        let found = self.index.lines_of(word);
        let mut first: Option<&str> = None;
        for line in &found {
            let pinyin = pinyin_of(line);
            first.get_or_insert(pinyin);
            if pinyin
                .chars()
                .next()
                .is_some_and(|c| c.to_lowercase().next() == Some(c))
            {
                return Some(pinyin_marks(pinyin));
            }
        }
        first.map(pinyin_marks)
    }

    /// The reading of `word`, or of each of its characters.
    pub fn reading_with_chars(&self, word: &str) -> Option<String> {
        self.reading_of(word).or_else(|| {
            let parts: Vec<Option<String>> = word
                .chars()
                .map(|c| self.reading_of(&c.to_string()))
                .collect();
            if parts.iter().all(Option::is_none) {
                None
            } else {
                Some(
                    parts
                        .into_iter()
                        .map(Option::unwrap_or_default)
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            }
        })
    }

    /// `text` cut into words by the longest the dictionary has, the cut
    /// with fewer words (then fewer single characters) of the forward and
    /// the backward one.
    pub fn segment(&self, text: &str) -> Vec<Token> {
        let chars: Vec<char> = text.chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let start = i;
            let han = is_han(chars[i]);
            while i < chars.len() && is_han(chars[i]) == han {
                i += 1;
            }
            let run = &chars[start..i];
            if !han {
                tokens.push(Token::between(&run.iter().collect::<String>(), ""));
                continue;
            }
            for word in self.split(run) {
                let reading = self.reading_with_chars(&word);
                tokens.push(Token::word(&word, reading, None, ""));
            }
        }
        tokens
    }

    fn split(&self, run: &[char]) -> Vec<String> {
        let part = |from: usize, to: usize| run[from..to].iter().collect::<String>();
        let mut forward = Vec::new();
        let mut i = 0;
        while i < run.len() {
            let mut n = self.longest.min(run.len() - i);
            while n > 1 && !self.index.contains(&part(i, i + n)) {
                n -= 1;
            }
            forward.push(part(i, i + n));
            i += n;
        }
        let mut backward = Vec::new();
        let mut end = run.len();
        while end > 0 {
            let mut n = self.longest.min(end);
            while n > 1 && !self.index.contains(&part(end - n, end)) {
                n -= 1;
            }
            backward.push(part(end - n, end));
            end -= n;
        }
        backward.reverse();
        if forward.len() != backward.len() {
            return if forward.len() < backward.len() {
                forward
            } else {
                backward
            };
        }
        let singles = |words: &[String]| words.iter().filter(|w| w.chars().count() == 1).count();
        if singles(&forward) < singles(&backward) {
            forward
        } else {
            backward
        }
    }
}

/// Which Latin-letter language a line is in, with a running tally so a
/// short line follows the lines around it (`LatinLanguageGuess`).
#[derive(Default)]
pub(crate) struct LatinGuess {
    tally: HashMap<String, f64>,
}

/// The learning languages written in Latin letters, which one line may be in.
pub(crate) const LATIN_LANGUAGES: [&str; 7] = ["en", "es", "fr", "de", "it", "pt", "pl"];

const LATIN_WORDS: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "the", "and", "is", "you", "to", "of", "it", "that", "what", "this", "are", "was",
            "have", "with", "i", "i'm", "don't", "we", "they", "not",
        ],
    ),
    (
        "es",
        &[
            "el", "la", "que", "de", "y", "los", "las", "es", "por", "una", "con", "no", "pero",
            "muy", "yo", "lo", "para", "del", "está", "qué", "sé", "nos", "cuando", "como", "más",
            "eso", "esto", "hay", "te", "mi",
        ],
    ),
    (
        "fr",
        &[
            "le", "la", "les", "et", "est", "je", "vous", "que", "des", "une", "pas", "ce",
            "c'est", "dans", "pour", "qui", "nous", "il", "du", "avec", "mais", "on", "tu", "au",
            "sur", "ça", "très", "bien", "fait", "moi",
        ],
    ),
    (
        "de",
        &[
            "der", "die", "und", "ist", "ich", "nicht", "das", "ein", "eine", "zu", "es", "du",
            "wir", "sie", "mit", "auf", "den", "auch", "aber", "wie", "habe", "hat", "mir", "dich",
            "mich", "noch", "schon", "bitte", "kann", "einen",
        ],
    ),
    (
        "pt",
        &[
            "o", "não", "é", "um", "uma", "os", "do", "da", "em", "no", "na", "você", "eu", "mas",
            "isso", "está", "muito", "tem", "ele", "ela", "também", "então", "aqui", "mais",
            "tudo", "foi", "vou", "pra", "meu", "com",
        ],
    ),
    (
        "it",
        &[
            "il", "che", "di", "è", "e", "non", "un", "una", "per", "sono", "mi", "gli", "della",
            "ho", "questo", "ma", "anche", "come", "cosa", "perché", "ci", "siamo", "già", "più",
            "quando", "molto", "così", "sei", "ti", "tutto",
        ],
    ),
    (
        "pl",
        &[
            "nie", "to", "się", "jest", "że", "w", "z", "co", "jak", "ale", "tak", "czy", "już",
            "tylko", "mnie", "mam", "dla", "przez", "bardzo", "jestem", "może", "był", "było",
            "tego", "tym", "kiedy", "też", "wiem", "są", "ze",
        ],
    ),
];

const LATIN_LETTERS: &[(&str, &str)] = &[
    ("es", "ñ¿¡"),
    ("fr", "çœêèàùâîôû"),
    ("de", "ßäöü"),
    ("it", "ìò"),
    ("pt", "ãõ"),
    ("pl", "ąćęłńśźż"),
];

impl LatinGuess {
    pub fn guess(&mut self, text: &str, languages: &[&str]) -> Option<String> {
        match languages {
            [] => return None,
            [only] => return Some((*only).to_owned()),
            _ => {}
        }
        for value in self.tally.values_mut() {
            *value *= 0.9;
        }
        let lower = text.to_lowercase();
        let normal = lower.replace('’', "'");
        let words: Vec<&str> = normal
            .split(|c: char| !(c.is_alphabetic() || c == '\''))
            .filter(|w| !w.is_empty())
            .collect();
        let mut line: Vec<(&str, f64)> = Vec::new();
        for &language in languages {
            let common = LATIN_WORDS
                .iter()
                .find(|(l, _)| *l == language)
                .map_or(&[][..], |(_, w)| w);
            let mut score = words.iter().filter(|w| common.contains(w)).count() as f64;
            let letters = LATIN_LETTERS
                .iter()
                .find(|(l, _)| *l == language)
                .map_or("", |(_, l)| l);
            score += letters.chars().filter(|&c| lower.contains(c)).count() as f64 * 2.0;
            line.push((language, score));
        }
        let mut ranked = line.clone();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (top, top_score) = ranked[0];
        let second = ranked.get(1).map_or(0.0, |r| r.1);
        let highest = self.tally.values().copied().fold(0.0, f64::max);
        if top_score >= 3.0
            && top_score >= 2.0 * second
            && self.tally.get(top).copied().unwrap_or(0.0) < highest
        {
            for (key, value) in &mut self.tally {
                if key != top {
                    *value *= 0.2;
                }
            }
        }
        for (language, value) in line {
            if value > 0.0 {
                *self.tally.entry(language.to_owned()).or_default() += value;
            }
        }
        let mut best: Option<&str> = None;
        for &language in languages {
            let score = self.tally.get(language).copied().unwrap_or(0.0);
            if score > 0.0 && best.is_none_or(|b| score > self.tally.get(b).copied().unwrap_or(0.0))
            {
                best = Some(language);
            }
        }
        best.map(str::to_owned)
    }
}

/// A language's word levels, 1 the easiest (`WordLevels`).
#[derive(Default, Clone)]
pub(crate) struct WordLevels(HashMap<String, u8>);

impl WordLevels {
    pub fn parse(text: &str) -> WordLevels {
        let mut levels = HashMap::new();
        for line in text.lines() {
            let Some(tab) = line.find('\t') else { continue };
            if tab == 0 || tab > 64 || line.len() != tab + 2 {
                continue;
            }
            let level = line.as_bytes()[tab + 1].wrapping_sub(b'0');
            if (1..=9).contains(&level) {
                levels.insert(line[..tab].to_owned(), level);
            }
        }
        WordLevels(levels)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn of(&self, word: &str) -> Option<u8> {
        self.0
            .get(word)
            .or_else(|| self.0.get(&word.to_lowercase()))
            .copied()
    }

    /// A Chinese word made of listed ones is as hard as its hardest part.
    pub fn of_parts(&self, word: &str) -> Option<u8> {
        let chars: Vec<char> = word.chars().collect();
        if word.chars().count() < 2 || word.chars().count() > 12 {
            return None;
        }
        let (mut hardest, mut at) = (0, 0);
        while at < chars.len() {
            let mut end = chars.len();
            let mut found = None;
            while end > at {
                found = self.0.get(&chars[at..end].iter().collect::<String>());
                if found.is_some() {
                    break;
                }
                end -= 1;
            }
            hardest = hardest.max(*found?);
            at = end;
        }
        Some(hardest)
    }
}

/// The scale a language's levels are on (`LevelScale`): its names, the
/// easiest first, and whether they are an exam's own.
pub(crate) fn level_scale(language: &str) -> Option<(&'static [&'static str], bool)> {
    Some(match language {
        "zh" => (
            &[
                "HSK 1",
                "HSK 2",
                "HSK 3",
                "HSK 4",
                "HSK 5",
                "HSK 6",
                "HSK 7–9",
            ],
            true,
        ),
        "ja" => (&["N5", "N4", "N3", "N2", "N1"], true),
        "ko" => (&["Beginner", "Intermediate", "Advanced"], true),
        "es" | "fr" | "de" | "it" | "ru" | "pt" | "pl" => {
            (&["A1", "A2", "B1", "B2", "C1", "C2"], false)
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_index_is_read_in_place_and_a_wrong_one_refused() {
        let built = ChineseDictionary::build("中國 中国 [Zhong1 guo2] /China/\n".into(), 7);
        let saved = built.saved().to_vec();
        let read = ChineseDictionary::view(Box::new(saved.clone()), 7).expect("read back");
        assert_eq!(read.longest, 2);
        assert_eq!(read.lookup("中国"), built.lookup("中国"));
        assert!(ChineseDictionary::view(Box::new(saved.clone()), 8).is_none());
        let cut = saved[..saved.len() - 1].to_vec();
        assert!(ChineseDictionary::view(Box::new(cut), 7).is_none());
        let mut old = saved;
        old[7] = b'0';
        assert!(ChineseDictionary::view(Box::new(old), 7).is_none());
    }

    const CEDICT: &str = "# comment\n\
        你好 你好 [ni3 hao3] /hello/hi/\n\
        看 看 [kan4] /to see/to look at/\n\
        看 看 [kan1] /to guard/\n\
        朋友 朋友 [peng2 you5] /friend/\n\
        學習 学习 [xue2 xi2] /to learn/to study/\n";

    fn zh() -> ChineseDictionary {
        ChineseDictionary::from_bytes(CEDICT.as_bytes().to_vec())
    }

    #[test]
    fn pinyin_gets_its_tone_marks() {
        assert_eq!(pinyin_marks("ni3 hao3"), "nǐ hǎo");
        assert_eq!(pinyin_marks("lu:e4"), "lüè");
        assert_eq!(pinyin_marks("dou1 shi4"), "dōu shì");
        assert_eq!(pinyin_marks("gui4"), "guì");
        assert_eq!(pinyin_marks("r5"), "r");
    }

    #[test]
    fn the_chinese_dictionary_finds_words_by_either_script() {
        let zh = zh();
        assert_eq!(zh.size(), 5);
        assert_eq!(zh.lookup("看").len(), 2);
        assert_eq!(zh.lookup("學習")[0].simplified, "学习");
        assert_eq!(zh.lookup("学习")[0].marked(), "xué xí");
        assert!(zh.contains("你好"));
        assert!(!zh.contains("#"));
        assert_eq!(zh.reading_of("看").as_deref(), Some("kàn"));
        assert_eq!(zh.reading_of("朋友").as_deref(), Some("péng you"));
        assert_eq!(zh.reading_with_chars("你们").as_deref(), Some("nǐ men"));
    }

    #[test]
    fn a_chinese_line_is_cut_into_the_longest_words() {
        let tokens = zh().segment("你好，朋友");
        let words: Vec<_> = tokens
            .iter()
            .map(|t| (t.text.as_str(), t.is_word))
            .collect();
        assert_eq!(words, [("你好", true), ("，", false), ("朋友", true)]);
        assert_eq!(tokens[0].reading.as_deref(), Some("nǐ hǎo"));
    }

    #[test]
    fn scripts_are_told_apart() {
        assert!(looks_chinese("你好"));
        assert!(!looks_chinese("こんにちは 世界"));
        assert!(looks_japanese("こんにちは"));
        assert!(looks_korean("안녕하세요"));
        assert!(looks_cyrillic("привет"));
        assert!(looks_latin("hello"));
        assert!(!looks_latin("hello 你好"));
    }

    #[test]
    fn the_latin_language_follows_the_lines() {
        let mut guess = LatinGuess::default();
        let all = LATIN_LANGUAGES;
        assert_eq!(
            guess.guess("what is this and that", &all).as_deref(),
            Some("en")
        );
        assert_eq!(
            guess.guess("¿Qué es eso, no lo sé?", &all).as_deref(),
            Some("es")
        );
        assert_eq!(
            guess
                .guess("Nie wiem, co się stało, ale już jest późno", &all)
                .as_deref(),
            Some("pl")
        );
        assert_eq!(guess.guess("anything", &["de"]).as_deref(), Some("de"));
        assert_eq!(guess.guess("anything", &[]), None);
    }

    #[test]
    fn word_levels_are_read_and_chained() {
        let levels = WordLevels::parse("你好\t1\n朋友\t2\nbad\t12\n学习\t4\n");
        assert_eq!(levels.len(), 3);
        assert_eq!(levels.of("你好"), Some(1));
        assert_eq!(levels.of_parts("你好朋友"), Some(2));
        assert_eq!(levels.of_parts("你好x"), None);
        assert_eq!(level_scale("ja").map(|s| s.0.len()), Some(5));
        assert!(level_scale("en").is_none());
    }
}
