//! The measured run on a build machine: with `LUMTUB_NSH_BENCH_VIDEO`
//! naming a local video file, the shell opens it in the player at start,
//! so its memory while playing can be compared with the Flutter app's
//! smoke check playing the same file (`.github/workflows/build.yml`).
//! `LUMTUB_NSH_BENCH_AUDIO` names the file with its sound, when that is one
//! of its own as YouTube's is. `LUMTUB_NSH_BENCH_MPV`
//! (`name=value;name=value`) adds libmpv options to that run only, so one
//! build can be measured with other video settings.

use nsh_core::prelude::*;

use crate::stream::{self, Addresses, Playable};

/// The longest path taken from the environment.
const MAX_PATH: usize = 1024;

/// The longest list of extra libmpv options taken from the environment.
const MAX_OPTIONS: usize = 512;

/// The measured run.
#[module]
pub struct Bench;

#[module]
impl Bench {
    /// The local video to play at start, when the build machine asked for
    /// one; none in normal use.
    pub fn video() -> Option<Playable> {
        let path = file("LUMTUB_NSH_BENCH_VIDEO")?;
        let source = stream::keep(Addresses {
            id: String::new(),
            video: path,
            audio: file("LUMTUB_NSH_BENCH_AUDIO"),
            user_agent: String::new(),
            proxy: None,
            subtitles: Vec::new(),
            speech: None,
            loudness: None,
            storyboard: None,
            live: None,
            ended: None,
        });
        Some(Playable {
            source: source as f64,
            title: "Test video".to_owned(),
            height: 0.0,
            codec: String::new(),
            seconds: None,
            qualities: Vec::new(),
            heatmap: String::new(),
            storyboard: None,
            subtitles: Vec::new(),
            language: String::new(),
            audio_languages: Vec::new(),
            sound_only: false,
            note: String::new(),
            software: false,
            live: false,
        })
    }
}

/// The file the environment's [name] names, when there is one.
fn file(name: &str) -> Option<String> {
    let path = std::env::var(name).ok()?;
    (path.len() <= MAX_PATH && std::path::Path::new(&path).is_file()).then_some(path)
}

/// The extra libmpv options of a measured run; none in normal use (without
/// a bench video) and none of a malformed list.
pub(crate) fn mpv_options() -> Vec<(String, String)> {
    if Bench::video().is_none() {
        return Vec::new();
    }
    std::env::var("LUMTUB_NSH_BENCH_MPV")
        .map(|list| parse_options(&list))
        .unwrap_or_default()
}

/// `name=value;name=value` as pairs: names of lowercase letters, digits
/// and dashes; nothing when any entry is malformed or the list too long.
fn parse_options(list: &str) -> Vec<(String, String)> {
    if list.len() > MAX_OPTIONS {
        return Vec::new();
    }
    let mut options = Vec::new();
    for entry in list.split(';').filter(|e| !e.is_empty()) {
        let Some((name, value)) = entry.split_once('=') else {
            return Vec::new();
        };
        let named = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !named {
            return Vec::new();
        }
        options.push((name.to_owned(), value.to_owned()));
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_from_a_list() {
        assert_eq!(
            parse_options("vo=gpu;scale=bilinear"),
            vec![
                ("vo".to_owned(), "gpu".to_owned()),
                ("scale".to_owned(), "bilinear".to_owned())
            ]
        );
        assert!(parse_options("").is_empty());
    }

    #[test]
    fn a_malformed_list_adds_nothing() {
        assert!(parse_options("vo=gpu;novalue").is_empty());
        assert!(parse_options("VO=gpu").is_empty());
        assert!(parse_options("a b=c").is_empty());
        assert!(parse_options(&"a=b;".repeat(200)).is_empty());
    }
}
