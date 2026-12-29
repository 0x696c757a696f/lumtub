//! Timed text from speech recognition services that answer in words or
//! sentences rather than Whisper's segments (Soniox, Deepgram, AssemblyAI,
//! ElevenLabs, Mistral, Gemini), made into Whisper-shaped segments for
//! [lumtub_subtitle::insights::speech_vtt].

use serde_json::{Value, json};
use std::ffi::c_char;

use lumtub_ffi::give;

/// One piece of recognized text: [text] carries a leading space where a
/// word starts after another, times in milliseconds from the part's start.
struct Piece {
    text: String,
    start: u64,
    end: u64,
}

/// A pause this long or more ends a segment.
const PAUSE_MS: u64 = 800;

/// A segment ends at the next word boundary past this long.
const LONGEST_MS: u64 = 7_000;

fn wide(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end()
        .ends_with(['.', '!', '?', '。', '！', '？', '…'])
}

fn ms(value: Option<&Value>, scale: f64) -> Option<u64> {
    let v = value?.as_f64()?;
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    Some((v * scale).min(1e10) as u64)
}

/// The most answer read at once: Dart refuses answers over 32 MiB, and a
/// ten-minute part has a few thousand words.
const MOST_INPUT_BYTES: usize = 64 << 20;

/// The most pieces read from one answer; more are left out.
const MOST_PIECES: usize = 500_000;

/// [pieces] joined into segments `{start, end, text}` in seconds: a
/// segment ends at a sentence end, a pause, or past [LONGEST_MS] or a
/// line's worth of characters at a word boundary. Linear in the text.
fn segments(pieces: Vec<Piece>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut start = 0u64;
    let mut end = 0u64;
    let mut flush = |text: &mut String, start: u64, end: u64| {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() {
            out.push(json!({
                "start": start as f64 / 1000.0,
                "end": end.max(start) as f64 / 1000.0,
                "text": line,
            }));
        }
        text.clear();
    };
    for piece in pieces.into_iter().take(MOST_PIECES) {
        if piece.text.trim().is_empty() && !piece.text.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            continue;
        }
        let boundary = piece.text.starts_with(char::is_whitespace)
            || piece.text.chars().next().is_some_and(wide)
            || text.ends_with(char::is_whitespace);
        if !text.trim().is_empty() {
            let paused = piece.start.saturating_sub(end) >= PAUSE_MS;
            let count = text.chars().count();
            let full = if text.chars().any(wide) {
                count >= 40
            } else {
                count >= 84
            };
            let long = piece.start.saturating_sub(start) >= LONGEST_MS;
            if paused || (boundary && (full || long)) {
                flush(&mut text, start, end);
            }
        }
        if text.trim().is_empty() {
            text.clear();
            start = piece.start;
        }
        text.push_str(&piece.text);
        end = end.max(piece.end).max(piece.start);
        if ends_sentence(&piece.text) {
            flush(&mut text, start, end);
        }
    }
    flush(&mut text, start, end);
    out
}

/// A two-letter tag for the three-letter codes some services answer with.
fn language_tag(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_lowercase();
    if code.is_empty()
        || code.len() > 12
        || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    let base = code.split('-').next().unwrap_or("");
    let two = match base {
        "eng" => "en",
        "zho" | "chi" | "cmn" => "zh",
        "yue" => "yue",
        "jpn" => "ja",
        "kor" => "ko",
        "spa" => "es",
        "fra" | "fre" => "fr",
        "deu" | "ger" => "de",
        "rus" => "ru",
        "por" => "pt",
        "ita" => "it",
        "nld" | "dut" => "nl",
        "ara" => "ar",
        "hin" => "hi",
        "tur" => "tr",
        "vie" => "vi",
        "tha" => "th",
        "ind" => "id",
        "msa" | "may" | "zsm" => "ms",
        "pol" => "pl",
        "ukr" => "uk",
        "swe" => "sv",
        "ces" | "cze" => "cs",
        "ell" | "gre" => "el",
        "heb" => "he",
        "fas" | "per" => "fa",
        "fin" => "fi",
        "dan" => "da",
        "nor" | "nob" | "nno" => "no",
        "hun" => "hu",
        "ron" | "rum" => "ro",
        "fil" | "tgl" => "tl",
        "ben" => "bn",
        "tam" => "ta",
        "urd" => "ur",
        other if other.len() == 2 => other,
        _ => return None,
    };
    Some(two.to_string())
}

fn soniox(answer: &Value) -> (Vec<Piece>, Option<String>) {
    let mut pieces = Vec::new();
    let mut languages: Vec<(String, usize)> = Vec::new();
    for token in answer
        .get("tokens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(text) = token.get("text").and_then(Value::as_str) else {
            continue;
        };
        if let Some(language) = token.get("language").and_then(Value::as_str) {
            match languages.iter_mut().find(|(l, _)| l == language) {
                Some((_, n)) => *n += 1,
                None => languages.push((language.to_string(), 1)),
            }
        }
        let (Some(start), Some(end)) =
            (ms(token.get("start_ms"), 1.0), ms(token.get("end_ms"), 1.0))
        else {
            continue;
        };
        pieces.push(Piece {
            text: text.to_string(),
            start,
            end,
        });
    }
    let language = languages
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .and_then(|(l, _)| language_tag(&l));
    (pieces, language)
}

fn deepgram(answer: &Value) -> (Vec<Piece>, Option<String>) {
    let channel = answer.pointer("/results/channels/0");
    // `detected_language` with `detect_language`; in multilingual mode
    // (`language=multi`) the languages heard, most heard first.
    let language = channel
        .and_then(|c| {
            c.get("detected_language")
                .or_else(|| c.pointer("/alternatives/0/languages/0"))
        })
        .and_then(Value::as_str)
        .and_then(language_tag);
    let mut pieces = Vec::new();
    for word in channel
        .and_then(|c| c.pointer("/alternatives/0/words"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = word
            .get("punctuated_word")
            .or_else(|| word.get("word"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let (Some(start), Some(end)) = (ms(word.get("start"), 1000.0), ms(word.get("end"), 1000.0))
        else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let joined = text.chars().next().is_some_and(wide);
        pieces.push(Piece {
            text: if joined {
                text.to_string()
            } else {
                format!(" {text}")
            },
            start,
            end,
        });
    }
    (pieces, language)
}

fn assemblyai(answer: &Value) -> (Vec<Piece>, Option<String>) {
    let language = answer
        .get("language_code")
        .and_then(Value::as_str)
        .and_then(language_tag);
    let mut pieces = Vec::new();
    for sentence in answer
        .get("sentences")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let words = sentence.get("words").and_then(Value::as_array);
        match words {
            Some(words) if !words.is_empty() => {
                for word in words {
                    let text = word.get("text").and_then(Value::as_str).unwrap_or("");
                    let (Some(start), Some(end)) =
                        (ms(word.get("start"), 1.0), ms(word.get("end"), 1.0))
                    else {
                        continue;
                    };
                    if text.is_empty() {
                        continue;
                    }
                    let joined = text.chars().next().is_some_and(wide);
                    pieces.push(Piece {
                        text: if joined {
                            text.to_string()
                        } else {
                            format!(" {text}")
                        },
                        start,
                        end,
                    });
                }
            }
            _ => {
                let text = sentence.get("text").and_then(Value::as_str).unwrap_or("");
                if let (Some(start), Some(end)) =
                    (ms(sentence.get("start"), 1.0), ms(sentence.get("end"), 1.0))
                {
                    pieces.push(Piece {
                        text: format!(" {text}"),
                        start,
                        end,
                    });
                }
            }
        }
    }
    (pieces, language)
}

fn elevenlabs(answer: &Value) -> (Vec<Piece>, Option<String>) {
    let language = answer
        .get("language_code")
        .and_then(Value::as_str)
        .and_then(language_tag);
    let mut pieces = Vec::new();
    for word in answer
        .get("words")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = word.get("type").and_then(Value::as_str).unwrap_or("word");
        let text = word.get("text").and_then(Value::as_str).unwrap_or("");
        match kind {
            "spacing" => pieces.push(Piece {
                text: " ".to_string(),
                start: 0,
                end: 0,
            }),
            "word" => {
                let (Some(start), Some(end)) =
                    (ms(word.get("start"), 1000.0), ms(word.get("end"), 1000.0))
                else {
                    continue;
                };
                pieces.push(Piece {
                    text: text.to_string(),
                    start,
                    end,
                });
            }
            _ => {}
        }
    }
    // A spacing marks where the next word starts.
    let mut joined: Vec<Piece> = Vec::with_capacity(pieces.len());
    let mut space = false;
    for piece in pieces {
        if piece.text == " " {
            space = true;
            continue;
        }
        joined.push(Piece {
            text: if space {
                format!(" {}", piece.text)
            } else {
                piece.text
            },
            ..piece
        });
        space = false;
    }
    (joined, language)
}

/// Whisper-shaped segments: what Mistral answers already.
fn whisper_like(answer: &Value) -> (Vec<Value>, Option<String>) {
    let language = answer
        .get("language")
        .and_then(Value::as_str)
        .and_then(language_tag);
    let segments = answer
        .get("segments")
        .and_then(Value::as_array)
        .map(|s| {
            s.iter()
                .filter_map(|segment| {
                    let text = segment.get("text").and_then(Value::as_str)?;
                    let start = segment.get("start").and_then(Value::as_f64)?;
                    let end = segment.get("end").and_then(Value::as_f64)?;
                    Some(json!({"start": start, "end": end, "text": text}))
                })
                .collect()
        })
        .unwrap_or_default();
    (segments, language)
}

/// Seconds from a number or a clock: `75.5`, `"01:15.5"`, `"0:01:15"`.
fn seconds(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    let seconds = match value {
        Value::Number(n) => n.as_f64()?,
        Value::String(text) => {
            let mut total = 0.0;
            for field in text.trim().split(':') {
                let n: f64 = field.trim().parse().ok()?;
                total = total * 60.0 + n;
            }
            total
        }
        _ => return None,
    };
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds.min(1e7))
}

/// What Gemini wrote when asked for `{language, segments: [{start, end,
/// text}]}` as JSON: the text of its first answer, fences and all.
fn gemini(answer: &Value) -> Option<(Vec<Value>, Option<String>)> {
    let written: String = answer
        .pointer("/candidates/0/content/parts")?
        .as_array()?
        .iter()
        .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect();
    let body = written.trim();
    let body = body
        .strip_prefix("```json")
        .or_else(|| body.strip_prefix("```"))
        .unwrap_or(body);
    let body = body.strip_suffix("```").unwrap_or(body).trim();
    let parsed: Value = serde_json::from_str(body).ok()?;
    let list = match &parsed {
        Value::Array(_) => &parsed,
        _ => parsed.get("segments")?,
    };
    let language = parsed
        .get("language")
        .and_then(Value::as_str)
        .and_then(language_tag);
    let mut out = Vec::new();
    let mut last = 0.0f64;
    for segment in list.as_array()? {
        let Some(text) = segment.get("text").and_then(Value::as_str) else {
            continue;
        };
        let Some(start) = seconds(segment.get("start")) else {
            continue;
        };
        let end = seconds(segment.get("end"))
            .filter(|e| *e > start)
            .unwrap_or(start + 2.0);
        // A model now and then counts on from zero again or repeats itself.
        if start + 0.001 < last || text.trim().is_empty() {
            continue;
        }
        last = start;
        out.push(json!({"start": start, "end": end, "text": text}));
    }
    Some((out, language))
}

/// `{segments: [{start, end, text}], language}` from what the service
/// [kind] answered, or `{error}` when the answer carries no timed text.
pub fn speech_segments(kind: &str, answer: &Value) -> Value {
    let (segments, language) = match kind {
        "soniox" => {
            let (pieces, language) = soniox(answer);
            (segments(pieces), language)
        }
        "deepgram" => {
            let (pieces, language) = deepgram(answer);
            (segments(pieces), language)
        }
        "assemblyai" => {
            let (pieces, language) = assemblyai(answer);
            (segments(pieces), language)
        }
        "elevenlabs" => {
            let (pieces, language) = elevenlabs(answer);
            (segments(pieces), language)
        }
        "mistral" => whisper_like(answer),
        "gemini" => match gemini(answer) {
            Some(found) => found,
            None => return json!({"error": "no timing"}),
        },
        _ => return json!({"error": format!("unknown service {kind}")}),
    };
    let text_given = match kind {
        "soniox" => answer.get("tokens").is_some(),
        "deepgram" => answer.pointer("/results/channels/0").is_some(),
        "assemblyai" => answer.get("sentences").is_some(),
        "elevenlabs" => answer.get("words").is_some(),
        "gemini" => true,
        _ => answer.get("segments").is_some(),
    };
    if !text_given {
        return json!({"error": "no timing"});
    }
    json!({"segments": segments, "language": language})
}

/// [speech_segments] for Dart, from `{kind, answer}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_speech_segments(json: *const u8, length: usize) -> *mut c_char {
    if length > MOST_INPUT_BYTES {
        return give(json!({"error": "answer too large"}).to_string());
    }
    // serde_json stops at 128 levels of nesting.
    let input: Value =
        // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
        serde_json::from_str(unsafe { lumtub_ffi::outside(json, length) }).unwrap_or(Value::Null);
    let kind = input.get("kind").and_then(Value::as_str).unwrap_or("");
    give(speech_segments(kind, input.get("answer").unwrap_or(&Value::Null)).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(answer: &Value) -> Vec<String> {
        answer["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["text"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn soniox_tokens_join_into_sentences() {
        let answer = json!({"tokens": [
            {"text": "Hel", "start_ms": 100, "end_ms": 200, "language": "en"},
            {"text": "lo", "start_ms": 200, "end_ms": 300, "language": "en"},
            {"text": " world", "start_ms": 320, "end_ms": 600, "language": "en"},
            {"text": ".", "start_ms": 600, "end_ms": 620, "language": "en"},
            {"text": " Next", "start_ms": 900, "end_ms": 1100, "language": "en"},
            {"text": " one", "start_ms": 1100, "end_ms": 1300, "language": "en"},
        ]});
        let out = speech_segments("soniox", &answer);
        assert_eq!(texts(&out), ["Hello world.", "Next one"]);
        assert_eq!(out["language"], "en");
        assert_eq!(out["segments"][0]["start"], 0.1);
        assert_eq!(out["segments"][0]["end"], 0.62);
        assert_eq!(out["segments"][1]["start"], 0.9);
    }

    #[test]
    fn a_pause_ends_a_segment() {
        let answer = json!({"results": {"channels": [{"alternatives": [{"languages": ["de", "en"], "words": [
            {"word": "ja", "punctuated_word": "Ja", "start": 0.0, "end": 0.3},
            {"word": "gut", "punctuated_word": "gut", "start": 0.4, "end": 0.7},
            {"word": "dann", "punctuated_word": "Dann", "start": 2.0, "end": 2.3},
        ]}]}]}});
        let out = speech_segments("deepgram", &answer);
        assert_eq!(texts(&out), ["Ja gut", "Dann"]);
        assert_eq!(out["language"], "de");
    }

    #[test]
    fn wide_text_joins_without_spaces() {
        let answer = json!({"language_code": "cmn", "words": [
            {"text": "你好", "start": 0.0, "end": 0.5, "type": "word"},
            {"text": "世界", "start": 0.5, "end": 1.0, "type": "word"},
            {"text": "。", "start": 1.0, "end": 1.0, "type": "word"},
            {"text": "(laughter)", "start": 1.0, "end": 2.0, "type": "audio_event"},
            {"text": "Hi", "start": 2.1, "end": 2.3, "type": "word"},
            {"text": " ", "start": 2.3, "end": 2.4, "type": "spacing"},
            {"text": "there", "start": 2.4, "end": 2.6, "type": "word"},
        ]});
        let out = speech_segments("elevenlabs", &answer);
        assert_eq!(texts(&out), ["你好世界。", "Hi there"]);
        assert_eq!(out["language"], "zh");
    }

    #[test]
    fn long_speech_is_cut_at_word_boundaries() {
        let words: Vec<Value> = (0..60)
            .map(|i| json!({"text": "word", "start": i * 300, "end": i * 300 + 250}))
            .collect();
        let answer = json!({"language_code": "en", "sentences": [{"text": "", "start": 0, "end": 18000, "words": words}]});
        let out = speech_segments("assemblyai", &answer);
        let segments = out["segments"].as_array().unwrap();
        assert!(segments.len() >= 3);
        for s in segments {
            assert!(s["text"].as_str().unwrap().split(' ').all(|w| w == "word"));
            assert!(s["end"].as_f64().unwrap() - s["start"].as_f64().unwrap() <= 7.5);
        }
    }

    #[test]
    fn whisper_shaped_answers_pass_through() {
        let answer =
            json!({"language": null, "segments": [{"start": 1.0, "end": 2.5, "text": " Bonjour"}]});
        let out = speech_segments("mistral", &answer);
        assert_eq!(texts(&out), [" Bonjour"]);
        assert!(out["language"].is_null());
    }

    #[test]
    fn gemini_writes_json_with_clock_times() {
        let written = "```json\n{\"language\": \"ja\", \"segments\": [{\"start\": \"00:01.5\", \"end\": \"00:03\", \"text\": \"こんにちは\"}, {\"start\": 64, \"end\": 66.5, \"text\": \"はい\"}, {\"start\": \"00:02\", \"text\": \"again\"}]}\n```";
        let answer = json!({"candidates": [{"content": {"parts": [
            {"text": "thinking", "thought": true},
            {"text": written},
        ]}}]});
        let out = speech_segments("gemini", &answer);
        assert_eq!(texts(&out), ["こんにちは", "はい"]);
        assert_eq!(out["segments"][0]["start"], 1.5);
        assert_eq!(out["segments"][0]["end"], 3.0);
        assert_eq!(out["segments"][1]["start"], 64.0);
        assert_eq!(out["language"], "ja");
        assert!(
            speech_segments(
                "gemini",
                &json!({"candidates": [{"content": {"parts": [{"text": "sorry"}]}}]})
            )["error"]
                .is_string()
        );
    }

    #[test]
    fn answers_without_timing_are_refused() {
        assert!(speech_segments("deepgram", &json!({"text": "x"}))["error"].is_string());
        assert!(speech_segments("nope", &json!({}))["error"].is_string());
    }
}
