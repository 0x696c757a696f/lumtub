//! The rows of the subtitle list: main lines paired with what the second
//! subtitle says while they are spoken, the same rows joined into whole
//! sentences, and those rows as a CSV file. See lib/subtitle_cues.dart for
//! the Dart side, which hands over a whole track in one call.
//!
//! Every function is one pass over the lines, apart from a sort of the few
//! lines shown for longer than [LASTING]: O(n + m) for the usual track.

use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::c_char;

use crate::taste::{give_json, outside};
use crate::vtt::dart_trim;

/// The most lines a request may hold on one side.
const MAX_CUES: usize = 500_000;

/// A row never grows longer than this, in milliseconds, however the lines
/// overlap.
const LONGEST_ROW: i64 = 30_000;

/// How long a line may show, in milliseconds, before [pair] looks at it
/// apart.
const LASTING: i64 = 60_000;

/// One line with its time span, in milliseconds: `[start, end, text]`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Cue(pub i64, pub i64, pub String);

impl Cue {
    fn start(&self) -> i64 {
        self.0
    }

    fn end(&self) -> i64 {
        self.1
    }

    fn length(&self) -> i64 {
        self.1.saturating_sub(self.0)
    }
}

/// A main line with what the second subtitle says with it:
/// `[start, end, text, second]`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Row(pub i64, pub i64, pub String, pub Option<String>);

impl Row {
    fn json(&self) -> Value {
        json!([self.0, self.1, self.2, self.3])
    }
}

fn overlap(a: (i64, i64), b: (i64, i64)) -> i64 {
    let end = a.1.min(b.1);
    let start = a.0.max(b.0);
    end.saturating_sub(start).max(0)
}

/// A Chinese or Japanese character, or a full-width form: no space goes
/// beside it.
fn wide(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}

/// [a] and [b] as one line: with a space between words, none between
/// Chinese or Japanese characters.
pub fn join(a: &str, b: &str) -> String {
    match (a.chars().next_back(), b.chars().next()) {
        (Some(last), Some(first)) if !wide(last) && !wide(first) => format!("{a} {b}"),
        _ => format!("{a}{b}"),
    }
}

/// The lines of a list in time order shown for longer than [LASTING].
struct Lasting<'a> {
    cues: &'a [Cue],
    /// Lasting lines not started yet, in time order; `next` is the first.
    waiting: Vec<usize>,
    next: usize,
    /// Lasting lines started and not yet over.
    showing: Vec<usize>,
}

impl<'a> Lasting<'a> {
    fn new(cues: &'a [Cue]) -> Self {
        let waiting = (0..cues.len())
            .filter(|&i| cues[i].length() > LASTING)
            .collect();
        Lasting {
            cues,
            waiting,
            next: 0,
            showing: Vec::new(),
        }
    }

    fn has(&self, i: usize) -> bool {
        self.cues[i].length() > LASTING
    }

    /// The lasting lines that may overlap [span]; spans must come in the
    /// order of their starts. O(lasting lines showing).
    fn during(&mut self, span: (i64, i64)) -> Vec<usize> {
        while let Some(&i) = self.waiting.get(self.next) {
            if self.cues[i].start() >= span.1 {
                break;
            }
            self.showing.push(i);
            self.next += 1;
        }
        let cues = self.cues;
        self.showing.retain(|&i| cues[i].end() > span.0);
        self.showing
            .iter()
            .copied()
            .filter(|&i| cues[i].start() < span.1)
            .collect()
    }
}

/// [main]'s lines with the [given] lines spoken with them. Where one second
/// line spans several main lines, as a translation joined into whole
/// sentences does, those main lines become one row, so each row reads as a
/// sentence beside its translation. Both lists are in time order.
pub fn pair(main: &[Cue], given: &[Cue]) -> Vec<Row> {
    if given.is_empty() {
        return main
            .iter()
            .map(|c| Row(c.0, c.1, c.2.clone(), None))
            .collect();
    }
    // A sentence too short to share out shows whole on each of its lines:
    // those lines are one second line, so the sentence gets one row.
    let mut second: Vec<Cue> = Vec::with_capacity(given.len());
    for cue in given {
        match second.last_mut() {
            Some(last) if last.2 == cue.2 && cue.start().saturating_sub(last.end()) <= 1000 => {
                last.1 = last.1.max(cue.end());
            }
            _ => second.push(cue.clone()),
        }
    }
    // Both lists are in time order and nearly every line ends soon after it
    // starts, so each search starts where the one before ended. A line
    // shown for longer than LASTING (a watermark in a converted ASS file)
    // would hold that start back for the rest of the video, O(n * m): those
    // few are looked at on their own.
    let mut join_next = vec![false; main.len()];
    let mut main_lasting = Lasting::new(main);
    let mut from = 0;
    for other in &second {
        let span = (other.start(), other.end());
        while from < main.len() && (main[from].end() <= span.0 || main_lasting.has(from)) {
            from += 1;
        }
        let mut tied: Option<(usize, usize)> = None;
        let mut tie = |i: usize| {
            let o = overlap((main[i].start(), main[i].end()), span);
            // A brush at either end does not tie a main line to this one.
            if o >= 300 && o.saturating_mul(10) >= main[i].length().saturating_mul(3) {
                tied = Some(match tied {
                    Some((a, b)) => (a.min(i), b.max(i)),
                    None => (i, i),
                });
            }
        };
        let mut i = from;
        while i < main.len() && main[i].start() < span.1 {
            if !main_lasting.has(i) {
                tie(i);
            }
            i += 1;
        }
        for i in main_lasting.during(span) {
            tie(i);
        }
        if let Some((a, b)) = tied {
            for flag in &mut join_next[a..b] {
                *flag = true;
            }
        }
    }
    let mut rows: Vec<Cue> = Vec::with_capacity(main.len());
    let mut i = 0;
    while i < main.len() {
        let mut row = main[i].clone();
        // Overlapping lines could chain on; a row stays a sentence long.
        while join_next[i]
            && i + 1 < main.len()
            && main[i + 1].end().saturating_sub(row.start()) <= LONGEST_ROW
        {
            i += 1;
            row = Cue(row.0, main[i].1, join(&row.2, &main[i].2));
        }
        rows.push(row);
        i += 1;
    }
    let mut out: Vec<Row> = Vec::with_capacity(rows.len());
    let mut from = 0;
    let mut second_lasting = Lasting::new(&second);
    let mut taken = vec![false; second.len()];
    for cue in rows {
        let span = (cue.start(), cue.end());
        while from < second.len() && (second[from].end() <= span.0 || second_lasting.has(from)) {
            from += 1;
        }
        let mut hits: Vec<usize> = Vec::new();
        let mut take = |j: usize, hits: &mut Vec<usize>| {
            if taken[j] {
                return;
            }
            let other = &second[j];
            let o = overlap(span, (other.start(), other.end()));
            // A second line belongs where most of it is spoken.
            if o.saturating_mul(2) >= other.length() || o >= 1000 {
                hits.push(j);
                taken[j] = true;
            }
        };
        let mut j = from;
        while j < second.len() && second[j].start() < span.1 {
            if !second_lasting.has(j) {
                take(j, &mut hits);
            }
            j += 1;
        }
        let before = hits.len();
        for j in second_lasting.during(span) {
            take(j, &mut hits);
        }
        if hits.len() > before {
            hits.sort_unstable();
        }
        let mut said: Option<String> = None;
        for &j in &hits {
            let line = &second[j].2;
            said = Some(match said {
                Some(text) => join(&text, line),
                None => line.clone(),
            });
        }
        out.push(Row(cue.0, cue.1, cue.2, said));
    }
    // YouTube's translation of automatic captions often leaves a line empty
    // and puts its words in the next one: that line joins the next row.
    let mut joined: Vec<Row> = Vec::with_capacity(out.len());
    let mut rows = out.into_iter().peekable();
    while let Some(mut row) = rows.next() {
        while row.3.is_none() {
            let Some(next) = rows.peek() else { break };
            if next.3.is_none()
                || next.0.saturating_sub(row.1) > 1000
                || next.1.saturating_sub(row.0) > LONGEST_ROW
            {
                break;
            }
            let Some(next) = rows.next() else { break };
            row = Row(row.0, next.1, join(&row.2, &next.2), next.3);
        }
        joined.push(row);
    }
    joined
}

/// [text] ends a sentence: a stop, then perhaps closing quotes or brackets.
fn sentence_end(text: &str) -> bool {
    let open = text.trim_end_matches([')', '"', '”', '’', '」', '』', '）']);
    open.ends_with(['.', '!', '?', '。', '！', '？', '…', '؟', '।'])
}

/// [rows] joined into whole sentences for reading, as automatic captions
/// cut a sentence into many short lines: a row ends at the end of a
/// sentence once it has some length, at a pause, or when it grows past
/// about 320 letters (a Chinese or Japanese character counting three) or
/// 20 seconds. The second subtitle's words of each row are joined the same
/// way. One pass over the rows; the size of the growing row is kept, not
/// counted again.
pub fn sentences(rows: &[Row]) -> Vec<Row> {
    const ENOUGH: usize = 60;
    const MOST: usize = 320;
    const LONGEST: i64 = 20_000;
    const PAUSE: i64 = 1500;
    // Size as Dart counts it: UTF-16 units, plus two for each wide
    // character, which says about as much as three letters.
    fn size(text: &str) -> usize {
        text.chars()
            .map(|c| c.len_utf16() + if wide(c) { 2 } else { 0 })
            .sum()
    }
    let mut out = Vec::new();
    let mut cue: Option<(i64, i64, String, usize)> = None;
    let mut second: Option<String> = None;
    for (i, row) in rows.iter().enumerate() {
        let now = match cue.take() {
            None => (row.0, row.1, row.2.clone(), size(&row.2)),
            Some((start, _, text, grown)) => {
                let spaced = matches!(
                    (text.chars().next_back(), row.2.chars().next()),
                    (Some(a), Some(b)) if !wide(a) && !wide(b)
                );
                (
                    start,
                    row.1,
                    join(&text, &row.2),
                    grown + size(&row.2) + usize::from(spaced),
                )
            }
        };
        if let Some(words) = &row.3 {
            second = Some(match second.take() {
                Some(said) => join(&said, words),
                None => words.clone(),
            });
        }
        let ended = now.3 >= ENOUGH && sentence_end(&now.2);
        let paused = rows
            .get(i + 1)
            .is_none_or(|next| next.0.saturating_sub(row.1) >= PAUSE);
        if ended || paused || now.3 >= MOST || now.1.saturating_sub(now.0) >= LONGEST {
            out.push(Row(now.0, now.1, now.2, second.take()));
        } else {
            cue = Some(now);
        }
    }
    if let Some((start, end, text, _)) = cue {
        out.push(Row(start, end, text, second));
    }
    out
}

/// [rows] as a CSV file: start, end, the line and what the second subtitle
/// says with it, one row each, times as `h:mm:ss.mmm`. Starts with a byte
/// order mark, so spreadsheet programs read it as UTF-8.
pub fn csv(rows: &[Row]) -> String {
    fn time(out: &mut String, ms: i64) {
        let ms = ms.max(0);
        out.push_str(&format!(
            "{}:{:02}:{:02}.{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        ));
    }
    fn field(out: &mut String, text: &str) {
        let clean = text.replace("\r\n", "\n");
        if clean.contains(['"', ',', '\n', '\r']) || dart_trim(&clean) != clean {
            out.push('"');
            out.push_str(&clean.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(&clean);
        }
    }
    let mut out = String::from("\u{feff}start,end,text,translation\r\n");
    for row in rows {
        time(&mut out, row.0);
        out.push(',');
        time(&mut out, row.1);
        out.push(',');
        field(&mut out, &row.2);
        out.push(',');
        field(&mut out, row.3.as_deref().unwrap_or_default());
        out.push_str("\r\n");
    }
    out
}

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    Pair { main: Vec<Cue>, second: Vec<Cue> },
    Sentences { rows: Vec<Row> },
    Csv { rows: Vec<Row> },
    Join { a: String, b: String },
}

fn rows_json(rows: &[Row]) -> Value {
    Value::Array(rows.iter().map(Row::json).collect())
}

/// The answer to one JSON [request] from Dart: `{"ask": "pair", "main",
/// "second"}`, `{"ask": "sentences", "rows"}`, `{"ask": "csv", "rows"}` or
/// `{"ask": "join", "a", "b"}`. `{}` for anything else, or for a list
/// longer than [MAX_CUES].
pub fn answer(request: &str) -> Value {
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return json!({});
    };
    match ask {
        Ask::Pair { main, second } if main.len() <= MAX_CUES && second.len() <= MAX_CUES => {
            json!({ "rows": rows_json(&pair(&main, &second)) })
        }
        Ask::Sentences { rows } if rows.len() <= MAX_CUES => {
            json!({ "rows": rows_json(&sentences(&rows)) })
        }
        Ask::Csv { rows } if rows.len() <= MAX_CUES => json!({ "csv": csv(&rows) }),
        Ask::Join { a, b } => json!({ "text": join(&a, &b) }),
        _ => json!({}),
    }
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_subtitle_rows(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn cue(start: i64, end: i64, text: &str) -> Cue {
        Cue(start, end, text.to_owned())
    }

    fn row(start: i64, end: i64, text: &str, second: Option<&str>) -> Row {
        Row(start, end, text.to_owned(), second.map(str::to_owned))
    }

    #[test]
    fn second_lines_land_beside_their_main_line() {
        let paired = pair(
            &[
                cue(0, 2000, "Hello"),
                cue(2000, 4000, "World"),
                cue(9000, 10000, "Alone"),
            ],
            &[
                cue(100, 1900, "你好"),
                cue(1800, 4100, "世界"),
                cue(5000, 6000, "多余"),
            ],
        );
        let said: Vec<_> = paired.iter().map(|r| r.3.as_deref()).collect();
        assert_eq!(said, [Some("你好"), Some("世界"), None]);
    }

    #[test]
    fn one_translated_sentence_makes_one_row() {
        let paired = pair(
            &[
                cue(0, 2000, "will continue to strengthen line"),
                cue(2000, 4000, "management. By the time we got there,"),
                cue(4000, 6000, "they were already at the front"),
            ],
            &[
                cue(0, 4000, "将继续加强一线管理。当我们到达那里时，"),
                cue(4000, 6000, "他们已经到了最前面"),
            ],
        );
        assert_eq!(paired.len(), 2);
        assert_eq!(
            paired[0].2,
            "will continue to strengthen line management. By the time we got there,"
        );
        assert_eq!(paired[0].1, 4000);
    }

    #[test]
    fn an_untranslated_line_joins_the_next() {
        let paired = pair(
            &[
                cue(0, 3000, "Avete davvero fatto pulizia nelle vostre"),
                cue(3000, 6000, "relazioni oppure avete semplicemente"),
                cue(20000, 22000, "Alone"),
            ],
            &[cue(
                3000,
                6000,
                "你是否真的清理了你们的人际关系，还是刚刚停止",
            )],
        );
        assert_eq!(paired.len(), 2);
        assert_eq!(
            paired[0].3.as_deref(),
            Some("你是否真的清理了你们的人际关系，还是刚刚停止")
        );
    }

    #[test]
    fn joins_words_with_spaces_and_chinese_without() {
        assert_eq!(join("hello", "world"), "hello world");
        assert_eq!(join("你好", "世界"), "你好世界");
        assert_eq!(join("时，", "and"), "时，and");
        assert_eq!(join("", "and"), "and");
    }

    #[test]
    fn a_lasting_line_does_not_slow_pairing() {
        let n = 20_000;
        let lines: Vec<Cue> = (0..n)
            .map(|i| cue(i * 2000, i * 2000 + 1800, &format!("line {i}")))
            .collect();
        let translated: Vec<Cue> = (0..n)
            .map(|i| cue(i * 2000 + 100, i * 2000 + 1700, &format!("行 {i}")))
            .collect();
        let started = Instant::now();
        let mut main = vec![cue(0, n * 2000, "watermark")];
        main.extend(lines.iter().cloned());
        assert_eq!(pair(&main, &translated).len(), n as usize + 1);
        let mut second = vec![cue(0, n * 2000, "水印")];
        second.extend(translated);
        let over = pair(&lines, &second);
        assert!(over[0].3.as_deref().is_some_and(|s| s.starts_with("水印")));
        assert!(started.elapsed().as_millis() < 1000);
    }

    #[test]
    fn sentences_end_at_a_stop_a_pause_or_a_size() {
        let rows = sentences(&[
            row(
                0,
                1000,
                "this is the start of a long sentence that keeps",
                Some("这"),
            ),
            row(
                1000,
                2000,
                "on going until it finally ends here.",
                Some("是"),
            ),
            row(2000, 3000, "Short.", None),
            row(5000, 6000, "After a pause", None),
        ]);
        let texts: Vec<_> = rows.iter().map(|r| r.2.as_str()).collect();
        assert_eq!(
            texts,
            [
                "this is the start of a long sentence that keeps on going until it finally ends here.",
                "Short.",
                "After a pause"
            ]
        );
        assert_eq!(rows[0].3.as_deref(), Some("这是"));
    }

    #[test]
    fn the_kept_size_is_the_size_of_the_text() {
        let lines = ["word", "你好", "next", "（", "x"];
        let mut text = String::new();
        let mut kept = 0;
        for line in lines {
            let spaced = matches!(
                (text.chars().next_back(), line.chars().next()),
                (Some(a), Some(b)) if !wide(a) && !wide(b)
            );
            kept += line
                .chars()
                .map(|c| c.len_utf16() + if wide(c) { 2 } else { 0 })
                .sum::<usize>()
                + usize::from(spaced);
            text = if text.is_empty() {
                line.to_owned()
            } else {
                join(&text, line)
            };
            let counted: usize = text
                .chars()
                .map(|c| c.len_utf16() + if wide(c) { 2 } else { 0 })
                .sum();
            assert_eq!(kept, counted);
        }
    }

    #[test]
    fn csv_quotes_what_needs_it() {
        let out = csv(&[
            row(3_723_004, 3_724_000, "a, b", Some(" x")),
            row(0, 1, "plain", None),
        ]);
        assert_eq!(
            out,
            "\u{feff}start,end,text,translation\r\n1:02:03.004,1:02:04.000,\"a, b\",\" x\"\r\n0:00:00.000,0:00:00.001,plain,\r\n"
        );
    }
}
