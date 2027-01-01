//! What a subtitle track goes through after it is read: font choice for
//! each line, pairing with a second track, sentences, CSV, study-mode (精学) stretches
//! and the parts a line is said back in. Any text, cut into lines with
//! made-up times, and the raw bytes as each JSON request; with the level
//! a video is read at and the lesson titles that name one, and the
//! subtitle taken for the original language by the text's language, and
//! the translations offered beside them.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::study_flow::{self, Line};
use lumtub_core::subtitle_fonts::{self, Fonts, LinesMode};
use lumtub_core::subtitle_rows::{self, Cue, Row};
use lumtub_core::{level, subtitle_language, subtitle_offer, word_chance};
use std::collections::HashMap;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    for answer in [
        subtitle_fonts::answer,
        subtitle_rows::answer,
        study_flow::answer,
        level::answer,
        word_chance::answer,
    ] {
        let _ = answer(&text);
    }
    // Times from the bytes: lines may overlap, last long or go backwards.
    let mut at: i64 = 0;
    let mut main = Vec::new();
    let mut lines = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        let step = i64::from(data.get(i).copied().unwrap_or(1));
        at += step * 97 - 3000;
        let length = step * 1500;
        main.push(Cue(at, at + length, line.to_owned()));
        lines.push(Line(at * 1000, (at + length) * 1000, line.to_owned()));
    }
    let second: Vec<Cue> = main
        .iter()
        .rev()
        .map(|c| Cue(c.1 - 700, c.1 + 900, c.2.clone()))
        .collect();
    let paired = subtitle_rows::pair(&main, &second);
    assert!(paired.len() <= main.len());
    let rows: Vec<Row> = paired.clone();
    let sentences = subtitle_rows::sentences(&rows);
    assert!(sentences.len() <= rows.len());
    let _ = subtitle_rows::csv(&sentences);
    let units = study_flow::units(&lines, vec![at * 1000, 0, -5], 120_000_000);
    for unit in &units {
        assert!(unit.first <= unit.last && unit.last < lines.len());
    }
    for line in text.split('\n') {
        let chunks = study_flow::chunks(line);
        assert!(chunks.len() <= 5);
        assert!(level::lesson_fit(line, Some("HSK 3")) <= 2);
        for language in ["zh", "ja", "ko", "en"] {
            assert!(level::speech_units(language, line, Some(line)) >= 1);
        }
    }
    // Lines as subtitle codes: an answer is always one of them.
    let codes: Vec<&str> = text.split('\n').take(16).collect();
    if let Some(code) = subtitle_language::spoken_by_text(&codes, &text, &text) {
        assert!(codes.contains(&code.as_str()));
    }
    // The same lines as subtitle tags and as target languages.
    let targets: Vec<subtitle_offer::Target> = codes
        .iter()
        .map(|code| subtitle_offer::Target {
            code: *code,
            tags: vec![*code],
        })
        .collect();
    let missing = subtitle_offer::missing(&codes[..codes.len() / 2], &targets);
    assert!(missing.iter().all(|i| *i < targets.len()));
    let fonts = Fonts {
        families: HashMap::from([("Arabic".to_owned(), "Noto Naskh Arabic".to_owned())]),
        cjk: true,
        latin: Some("Roboto".to_owned()),
        cjk_families: HashMap::from([
            ("ja".to_owned(), "Noto Sans JP".to_owned()),
            ("zh".to_owned(), "Noto Sans SC".to_owned()),
        ]),
        covers: HashMap::from([
            ("Noto Sans JP".to_owned(), (0x3040..0x6000).collect()),
            ("Noto Sans SC".to_owned(), (0x5000..0xa000).collect()),
        ]),
    };
    assert!(["ja", "zh"].contains(&fonts.drawn_as(&text, "ja")));
    let texts: Vec<String> = text.split('\n').map(str::to_owned).collect();
    for mode in [LinesMode::Mixed, LinesMode::Against, LinesMode::Stretches] {
        let runs =
            subtitle_fonts::lines_runs(&fonts, &texts, "ja", mode, Some("Roboto"), &fonts.families);
        assert_eq!(runs.len(), texts.len());
    }
});
