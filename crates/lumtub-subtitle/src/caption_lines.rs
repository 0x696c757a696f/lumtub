//! Automatic captions as the lines Lumtub shows them in: YouTube's rolling
//! fragments joined into sentences, a long sentence cut into lines where a
//! reader would pause ([crate::line_breaks]), inside a fragment too. The
//! original and each translation of it are shown in these same lines, so
//! the two always say the same thing. Every step is one pass over the words.

use std::ffi::c_char;

use crate::line_breaks::place;
use crate::subtitles::{Cue, cues};
use crate::vtt::split_like;
use lumtub_ffi::{give, text};

/// How far apart two fragments of one sentence may be.
const GAP: i64 = 1200;
/// How long and how wide a sentence may grow.
const SENTENCE_TIME: i64 = 30_000;
const SENTENCE_WIDTH: usize = 400;
/// How long and how wide a line on screen may grow.
const LINE_TIME: i64 = 7_000;
const LINE_WIDTH: usize = 84;
/// A line this narrow only flashes by: a sentence inside a fragment goes on
/// with the next, and a long one leaves no such rest.
const SHORT: usize = 24;
/// How long a silence between two fragments is a place to end a line.
const PAUSE: i64 = 400;

/// One line: when it shows, which sentence it is part of, and its text.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub start: u64,
    pub end: u64,
    pub sentence: usize,
    pub text: String,
}

/// A letter of a script written without spaces between words, or between
/// syllables as a line runs on: Thai, Lao, Tibetan, Burmese, Khmer, New Tai
/// Lue, kana, CJK, Myanmar extended, Hangul and CJK compatibility.
pub(crate) fn unspaced(c: char) -> bool {
    matches!(c as u32,
        0x0E00..=0x0EFF | 0x0F00..=0x0FFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x19E0..=0x19FF
        | 0x3040..=0x30FF | 0x31F0..=0x31FF | 0x3400..=0x9FFF | 0xAA60..=0xAA7F | 0xAC00..=0xD7AF
        | 0xF900..=0xFAFF)
}

pub(crate) fn hangul(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF)
}

/// Whether [a] and [b] go together without a space. Korean is spaced
/// between words, and automatic captions break between words.
pub(crate) fn joins_unspaced(a: char, b: char) -> bool {
    unspaced(a) && unspaced(b) && !(hangul(a) && hangul(b))
}

/// How wide [text] shows, in Latin letters (UTF-16 units, as Dart counts):
/// a letter of a script written without spaces is about two.
pub(crate) fn width(text: &str) -> usize {
    text.chars()
        .map(|c| c.len_utf16() + usize::from(unspaced(c)))
        .sum()
}

/// Whether [a] and [b] are put together with a space.
pub(crate) fn spaced(a: &str, b: &str) -> bool {
    match (a.chars().next_back(), b.chars().next()) {
        (Some(x), Some(y)) => !joins_unspaced(x, y),
        _ => false,
    }
}

pub(crate) fn join(a: &str, b: &str) -> String {
    let mut out = String::with_capacity(a.len() + b.len() + 1);
    out.push_str(a);
    if spaced(a, b) {
        out.push(' ');
    }
    out.push_str(b);
    out
}

/// Whether [text] ends a sentence, closing quotes and brackets aside.
pub(crate) fn sentence_end(text: &str) -> bool {
    let core = text.trim_end_matches(['"', '”', '’', '」', '』', '»', ')', '）']);
    core.ends_with([
        '.', '!', '?', '。', '！', '？', '…', '؟', '۔', '।', '॥', '։', '።', '။', '།', '‼', '⁇',
    ])
}

/// Whether [text] ends after a clause, where a line may break.
pub(crate) fn clause_tail(text: &str) -> bool {
    text.ends_with([
        ';', ':', ',', '；', '：', '，', '、', '…', ')', '）', '」', '』', '"', '”', '»', '،', '؛',
        '፣', '၊',
    ])
}

fn ms(t: u64) -> i64 {
    i64::try_from(t).unwrap_or(i64::MAX)
}

/// A word of a fragment, or what a script written without spaces has for
/// one: the piece the track times.
struct Word<'a> {
    cue: usize,
    /// Its place in the fragment.
    from: usize,
    to: usize,
    text: &'a str,
    /// Whether a space parts it from the word before.
    spaced: bool,
    start: i64,
    end: i64,
}

/// When fragment [i] of [cues] stops being said: YouTube shows it on while
/// the next one rolls in.
fn said_until(cues: &[Cue], i: usize) -> u64 {
    let end = cues[i].end;
    cues.get(i + 1)
        .map_or(end, |next| end.min(next.start))
        .max(cues[i].start)
}

/// The words of [cues], each said when the track tells, else as far into
/// its fragment as its letters are.
fn words_of(cues: &[Cue]) -> Vec<Word<'_>> {
    let mut out: Vec<Word> = Vec::new();
    for (i, cue) in cues.iter().enumerate() {
        let text = cue.text.as_str();
        let until = said_until(cues, i);
        let mut times = cue.words.iter().peekable();
        let mut told = cue.start;
        let first = out.len();
        let mut before = None;
        for (at, c) in text.char_indices() {
            let mut timed = false;
            while let Some(&(_, time)) = times.next_if(|(from, _)| *from <= at) {
                told = time.clamp(told, until);
                timed = true;
            }
            let begins = match before {
                None => true,
                Some(' ') => c != ' ',
                Some(before) => timed && joins_unspaced(before, c),
            };
            if begins && c != ' ' {
                let start = if cue.words.is_empty() {
                    cue.start + (until - cue.start).saturating_mul(at as u64) / text.len() as u64
                } else {
                    told
                };
                out.push(Word {
                    cue: i,
                    from: at,
                    to: at,
                    text: "",
                    spaced: false,
                    start: ms(start),
                    end: ms(cue.end),
                });
            }
            if c != ' '
                && let Some(word) = out[first..].last_mut()
            {
                word.to = at + c.len_utf8();
            }
            before = Some(c);
        }
        for k in first..out.len() {
            let (from, to) = (out[k].from, out[k].to);
            out[k].text = &text[from..to];
            out[k].spaced = match k.checked_sub(1) {
                Some(p) if p >= first => out[p].to < from,
                Some(p) => spaced(out[p].text, out[k].text),
                None => false,
            };
            if k > first {
                out[k - 1].end = out[k].start;
            }
        }
    }
    out
}

/// Whether a sentence ends after [word] inside a fragment: not after an
/// abbreviation or a number ("Mr.", "3."), which are short.
fn stops(word: &str) -> bool {
    sentence_end(word) && (!word.ends_with('.') || word.chars().count() > 4)
}

/// Where the sentences of [words] start and end, as (first, after the last).
/// A short one inside a fragment goes on with the next, or it would only
/// flash by.
fn sentence_spans(words: &[Word]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let start = words[i].start;
        let mut wide = width(words[i].text);
        let mut j = i + 1;
        while j < words.len() {
            let (last, next) = (&words[j - 1], &words[j]);
            let joined = wide + width(next.text) + usize::from(next.spaced);
            let ended = if next.cue == last.cue {
                stops(last.text) && wide > SHORT
            } else {
                sentence_end(last.text)
            };
            if ended
                || next.start - last.end > GAP
                || next.end - start > SENTENCE_TIME
                || joined > SENTENCE_WIDTH
            {
                break;
            }
            wide = joined;
            j += 1;
        }
        out.push((i, j));
        i = j;
    }
    out
}

/// Sentence [from]..[to] of [words] as lines: all of it when it fits
/// [LINE_WIDTH] and [LINE_TIME], else lines that do, each ending at the
/// best place ([place]) in the second half of what fits. The words of one
/// line are looked at twice at most: linear.
fn line_spans(words: &[Word], from: usize, to: usize, out: &mut Vec<(usize, usize)>) {
    let step = |k: usize| width(words[k].text) + usize::from(words[k].spaced);
    let mut left: usize = (from..to).map(step).sum();
    let mut i = from;
    while i < to {
        let mut wide = width(words[i].text);
        let mut j = i + 1;
        while j < to && wide + step(j) <= LINE_WIDTH && words[j].start - words[i].start <= LINE_TIME
        {
            wide += step(j);
            j += 1;
        }
        if j < to {
            let (fits, mut best) = (wide, f64::NEG_INFINITY);
            let mut end = j;
            for k in (i + 1..=j).rev() {
                if wide * 2 < fits {
                    break;
                }
                let (last, next) = (&words[k - 1], &words[k]);
                let paused = next.start - last.end >= PAUSE && next.cue != last.cue;
                let mut good = place(last.text, next.text, next.spaced)
                    + 1.5 * wide as f64 / fits as f64
                    + if paused { 1.0 } else { 0.0 };
                // No word or two left alone for the next line.
                if left.saturating_sub(wide) <= SHORT {
                    good -= 2.0;
                }
                if good > best {
                    (best, end) = (good, k);
                }
                wide -= step(k - 1).min(wide);
            }
            j = end;
        }
        left -= (i..j).map(step).sum::<usize>().min(left);
        out.push((i, j));
        i = j;
    }
}

/// The text of [words], neighbours, as [cues] write it.
fn written(cues: &[Cue], words: &[Word]) -> String {
    let mut out = String::new();
    for part in words.chunk_by(|a, b| a.cue == b.cue) {
        let (first, last) = (&part[0], &part[part.len() - 1]);
        let text = &cues[first.cue].text[first.from..last.to];
        out = if out.is_empty() {
            text.to_owned()
        } else {
            join(&out, text)
        };
    }
    out
}

/// The lines automatic captions [cues] show in. A line ends where the next
/// begins when the fragments run on over it, so two never show at once.
pub fn lines_of(cues: &[Cue]) -> Vec<Line> {
    shown_in(cues, &words_of(cues)).0
}

/// [lines_of] the [words] of [cues], and the word each ends before.
fn shown_in(cues: &[Cue], words: &[Word]) -> (Vec<Line>, Vec<usize>) {
    let mut spans = Vec::new();
    let mut sentence_of = Vec::new();
    for (s, (from, to)) in sentence_spans(words).into_iter().enumerate() {
        line_spans(words, from, to, &mut spans);
        sentence_of.resize(spans.len(), s);
    }
    let mut out = Vec::with_capacity(spans.len());
    for (k, &(a, b)) in spans.iter().enumerate() {
        let (start, mut end) = (words[a].start, words[b - 1].end);
        if let Some(&(next, _)) = spans.get(k + 1) {
            let next = words[next].start;
            if next < end && next > start {
                end = next;
            }
        }
        out.push(Line {
            start: start.unsigned_abs(),
            end: end.unsigned_abs(),
            sentence: sentence_of[k],
            text: written(cues, &words[a..b]),
        });
    }
    (out, spans.into_iter().map(|(_, b)| b).collect())
}

/// YouTube's translation [translated] of automatic captions [original], in
/// the lines the original shows in: each translated fragment goes into the
/// line it starts in; where the original's words said with it go on over
/// more lines, it is cut as they are. Lines nothing went into are left out.
pub fn translation_lines(original: &[Cue], translated: &[Cue]) -> Vec<Line> {
    if original.is_empty() || translated.is_empty() {
        return lines_of(translated);
    }
    let words = words_of(original);
    let (mut lines, ends) = shown_in(original, &words);
    let mut texts = vec![String::new(); lines.len()];
    let (mut k, mut word) = (0, 0);
    for (i, piece) in translated.iter().enumerate() {
        while k + 1 < lines.len() && lines[k + 1].start <= piece.start {
            k += 1;
        }
        let (from, until) = (ms(piece.start), ms(said_until(translated, i)));
        while words.get(word).is_some_and(|w| w.start < from) {
            word += 1;
        }
        // How much of the original said with it each line from [k] on has.
        let mut shares = vec![0i64];
        while let Some(w) = words.get(word).filter(|w| w.start < until) {
            while word >= ends[k + shares.len() - 1] {
                shares.push(0);
            }
            if let Some(share) = shares.last_mut() {
                *share += width(w.text) as i64;
            }
            word += 1;
        }
        let first = shares.iter().position(|&share| share > 0).unwrap_or(0);
        let parts = split_like(&piece.text, &shares[first..]);
        for (text, part) in texts[k + first..].iter_mut().zip(parts) {
            if text.is_empty() {
                *text = part;
            } else if !part.is_empty() {
                *text = join(text, &part);
            }
        }
    }
    for (line, text) in lines.iter_mut().zip(texts) {
        line.text = text;
    }
    lines.retain(|l| !l.text.is_empty());
    lines
}

fn json(lines: Vec<Line>) -> String {
    serde_json::Value::Array(
        lines
            .into_iter()
            .map(|l| serde_json::json!([l.start, l.end, l.sentence, l.text]))
            .collect(),
    )
    .to_string()
}

/// [lines_of] the cues of [source] for Dart, as JSON
/// `[[start_ms, end_ms, sentence, "text"], …]`. Free the text with
/// `lumtub_string_free`.
///
/// # Safety
/// [source] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_caption_lines(source: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `source` pointing at `length` readable bytes, per this function's
    // `# Safety`.
    give(json(lines_of(&cues(unsafe { text(source, length) }))))
}

/// [translation_lines] for Dart, as [lumtub_caption_lines] gives.
///
/// # Safety
/// [original] and [translated] must point to their lengths of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_caption_translation_lines(
    original: *const u8,
    original_length: usize,
    translated: *const u8,
    translated_length: usize,
) -> *mut c_char {
    // SAFETY: The caller passes `original` pointing at `original_length` readable bytes, per this
    // function's `# Safety`.
    let original = cues(unsafe { text(original, original_length) });
    // SAFETY: The caller passes `translated` pointing at `translated_length` readable bytes, per
    // this function's `# Safety`.
    let translated = cues(unsafe { text(translated, translated_length) });
    give(json(translation_lines(&original, &translated)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: u64, end: u64, text: &str) -> Cue {
        Cue {
            start,
            end,
            text: text.into(),
            words: Vec::new(),
        }
    }

    #[test]
    fn sentences_and_lines_broken_at_commas() {
        let words = [
            "Io conoscevo tutte le parole,",
            "tutte, ma ho pensato così tanto alla",
            "risposta",
            "che lui ha ripetuto la domanda",
            "più lentamente,",
            "molto più lentamente,",
            "come se stesse parlando con una bambina.",
            "Io ho sorriso.",
        ];
        let cues: Vec<Cue> = words
            .iter()
            .enumerate()
            .map(|(i, w)| cue(77_000 + i as u64 * 2000, 80_000 + i as u64 * 2000, w))
            .collect();
        let lines = lines_of(&cues);
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Io conoscevo tutte le parole, tutte, ma ho pensato così tanto alla risposta",
                "che lui ha ripetuto la domanda più lentamente, molto più lentamente,",
                "come se stesse parlando con una bambina.",
                "Io ho sorriso.",
            ]
        );
        for w in lines.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
        assert_eq!(
            lines.iter().map(|l| l.sentence).collect::<Vec<_>>(),
            [0, 0, 0, 1]
        );
    }

    /// [text]'s words in fragments of seven, rolling over each other.
    fn rolling(text: &str) -> Vec<Cue> {
        let words: Vec<&str> = text.split(' ').collect();
        (0..)
            .zip(words.chunks(7))
            .map(|(i, words)| cue(i * 2600, i * 2600 + 4500, &words.join(" ")))
            .collect()
    }

    /// The same for a script without spaces, whose [words] the track times.
    fn rolling_timed(words: &[&str]) -> Vec<Cue> {
        (0..)
            .zip(words.chunks(8))
            .map(|(i, words)| {
                let mut cue = cue(i * 2600, i * 2600 + 4500, words[0]);
                for (k, word) in (1..).zip(&words[1..]) {
                    cue.words.push((cue.text.len(), cue.start + k * 320));
                    cue.text.push_str(word);
                }
                cue
            })
            .collect()
    }

    #[test]
    fn a_long_sentence_ends_its_lines_between_phrases_in_any_language() {
        for lines in [
            "alors aujourd'hui je vais vous raconter l'histoire d'un homme|\
             qui vivait dans un petit village et qui un jour a commis une erreur très grave|\
             que personne n'a jamais oubliée parce qu'elle a changé la vie de tous les habitants",
            "allora oggi vi racconto la storia di un uomo che viveva in un piccolo paese|\
             e che un giorno ha commesso un errore molto grave che nessuno ha mai dimenticato|\
             perché ha cambiato la vita di tutti gli abitanti",
            "hoy les voy a contar la historia de un hombre que vivía en un pequeño pueblo|\
             y que un día cometió un error muy grave que nadie ha olvidado|\
             porque cambió la vida de todos",
            "сегодня я расскажу вам историю о человеке который жил в маленькой деревне|\
             и однажды совершил очень серьёзную ошибку которую никто не забыл|\
             потому что она изменила жизнь всех жителей",
            "오늘은 작은 마을에 살던 한 남자의 이야기를 들려드리겠습니다|\
             그는 어느 날 아주 큰 실수를 저질렀고 아무도 그것을 잊지 못했습니다|\
             왜냐하면 모든 사람의 삶을 바꾸었기 때문입니다",
            "आज मैं आपको एक आदमी की कहानी सुनाऊँगा जो एक छोटे से गाँव में रहता था|\
             और एक दिन उसने बहुत बड़ी गलती की जिसे कोई नहीं भूला|\
             क्योंकि उसने सब लोगों की ज़िंदगी बदल दी",
        ] {
            let found = lines_of(&rolling(&lines.replace('|', " ")));
            let texts: Vec<&str> = found.iter().map(|l| l.text.as_str()).collect();
            assert_eq!(texts.join("|"), lines);
            assert!(found.windows(2).all(|w| w[0].end == w[1].start));
        }
        for (words, lines) in [
            (
                "今天 我 给 大家 讲 一个 很 小 的 村子 的 故事 但是 有 一天 村子 里 的 人 犯 了 一个 很 严重 的 错误 \
                 因为 它 改变 了 所有 人 的 生活 所以 没有 人 忘记",
                "今天我给大家讲一个很小的村子的故事|但是有一天村子里的人犯了一个很严重的错误|\
                 因为它改变了所有人的生活所以没有人忘记",
            ),
            (
                "วันนี้ ผม จะ เล่า เรื่อง ของ ผู้ชาย คน หนึ่ง ที่ อาศัย อยู่ ใน หมู่บ้าน เล็กๆ และ วันหนึ่ง เขา ทำ ผิดพลาด \
                 ครั้ง ใหญ่",
                "วันนี้ผมจะเล่าเรื่องของผู้ชายคนหนึ่ง|ที่อาศัยอยู่ในหมู่บ้านเล็กๆ|และวันหนึ่งเขาทำผิดพลาดครั้งใหญ่",
            ),
        ] {
            let words: Vec<&str> = words.split(' ').collect();
            let found = lines_of(&rolling_timed(&words));
            let texts: Vec<&str> = found.iter().map(|l| l.text.as_str()).collect();
            assert_eq!(texts.join("|"), lines);
        }
    }

    #[test]
    fn a_line_starts_when_its_first_word_is_said() {
        let source = "WEBVTT\n\n00:00:01.000 --> 00:00:06.000\nthis whole story ends right here.\
                      <00:00:03.200><c> And</c><00:00:03.500><c> then</c><00:00:03.900><c> one</c>\n\n\
                      00:00:04.500 --> 00:00:08.000\nmore begins.\n";
        let lines = lines_of(&cues(source));
        let shown: Vec<_> = lines.iter().map(|l| (l.start, l.text.as_str())).collect();
        assert_eq!(
            shown,
            [
                (1000, "this whole story ends right here."),
                (3200, "And then one more begins."),
            ]
        );
        // Its translation is cut with it, in YouTube's fragments.
        let translated = [
            cue(1000, 6000, "tutta la storia finisce qui. E poi ne"),
            cue(4500, 8000, "comincia un'altra."),
        ];
        let lines = translation_lines(&cues(source), &translated);
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "tutta la storia finisce qui.",
                "E poi ne comincia un'altra.",
            ]
        );
    }

    #[test]
    fn scripts_join_as_they_are_written() {
        let ko = lines_of(&[
            cue(0, 1000, "오늘은 자막에"),
            cue(1000, 2000, "대해 이야기"),
        ]);
        assert_eq!(ko[0].text, "오늘은 자막에 대해 이야기");
        let zh = lines_of(&[cue(0, 1000, "今天我们"), cue(1000, 2000, "来聊字幕")]);
        assert_eq!(zh[0].text, "今天我们来聊字幕");
        let hi = lines_of(&[cue(0, 1000, "यह लंबी कहानी है।"), cue(1000, 2000, "ठीक है।")]);
        assert_eq!(hi.len(), 2);
        let ar = lines_of(&[cue(0, 1000, "إنها قصة طويلة؟"), cue(1000, 2000, "حسنا.")]);
        assert_eq!(ar.len(), 2);
    }

    #[test]
    fn a_translation_goes_into_the_lines_of_its_original() {
        let original = [
            cue(0, 2000, "uno."),
            cue(2000, 4000, "due"),
            cue(4000, 6000, "tre."),
        ];
        let translated = [
            cue(0, 2000, "一。"),
            cue(2000, 4000, ""),
            cue(4000, 6000, "二三。"),
        ];
        let lines = translation_lines(&original, &translated);
        let shown = lines_of(&original);
        assert_eq!(lines.len(), shown.len());
        assert!(
            lines
                .iter()
                .zip(&shown)
                .all(|(a, b)| a.start == b.start && a.end == b.end)
        );
    }

    #[test]
    fn roll_up_captions_show_in_whole_lines() {
        let cues = cues(include_str!("../testdata/rollup-captions.vtt"));
        let lines = lines_of(&cues);
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        // Not the cues' half-sentence lines, which a translation cut to fit
        // them could never match.
        assert_eq!(
            texts,
            [
                "POLICIES THAT WE'VE SEEN SPRING UP THROUGHOUT NEW YORK",
                "AND OTHER PARTS OF THE COUNTRY.",
                "WHAT WE REALLY HAVE SEEN IS A SOFT BIGOTRY OF LOW EXPECTATIONS IN OUR COMMUNITIES",
                "THAT CREATED POLICY FAILURES THAT LED TO THE DEATH OF JACKY LIANG.",
                "ONE IN WHICH EVERYONE SHOULD BE OUTRAGED BY.",
                ">> Harris: I FOLLOW YOU ON SOCIAL MEDIA.",
                "YOU U ARE SEEING THE PUSHBACK N AND MEMBERS OF THE BLACK COMMUNITIES YOU ARE TALKING",
            ]
        );
        for w in lines.windows(2) {
            assert!(w[0].end <= w[1].start);
        }
    }

    #[test]
    fn many_fragments_take_one_pass() {
        let cues: Vec<Cue> = (0..200_000u64)
            .map(|i| cue(i * 500, i * 500 + 600, "parola"))
            .collect();
        let started = std::time::Instant::now();
        let lines = lines_of(&cues);
        assert!(lines.iter().all(|l| width(&l.text) <= LINE_WIDTH));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}
