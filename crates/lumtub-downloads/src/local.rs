//! A finished download as it is played from disk
//! (lib/downloads/download_manager.dart `LocalVideo`): its file, the
//! offline info saved beside it (`<name>.info.json`) and its subtitle
//! files (`<name>.<language>.vtt`).

use std::io::Read;
use std::path::{Path, PathBuf};

use lumtub_player::format_policy::Codec;
use serde_json::{Map, Value};

/// The longest offline info read, in bytes.
const MAX_INFO: u64 = 4 * 1024 * 1024;
/// The most subtitle files listed.
const MAX_SUBTITLES: usize = 400;
/// The file kinds that hold sound only, for a file whose info does not say.
const SOUND: [&str; 9] = [
    "m4a", "mp3", "opus", "ogg", "oga", "aac", "flac", "wav", "weba",
];

/// A stretch SponsorBlock marks, in ms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub start: i64,
    pub end: i64,
    pub category: String,
}

/// A downloaded video.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalVideo {
    pub file: PathBuf,
    /// The offline info; empty when there is none.
    pub info: Map<String, Value>,
}

impl LocalVideo {
    /// The download in [file]; none when the file is gone.
    pub fn read(file: &Path) -> Option<LocalVideo> {
        file.is_file().then(|| LocalVideo {
            file: file.to_owned(),
            info: info(&file.with_extension("info.json")),
        })
    }

    /// Text [key] of the offline info; empty when it has none.
    pub fn text(&self, key: &str) -> &str {
        self.info.get(key).and_then(Value::as_str).unwrap_or("")
    }

    /// The codec of the picture; none when unknown.
    pub fn codec(&self) -> Option<Codec> {
        Codec::of(self.text("vcodec"))
    }

    /// Whether the file holds sound only.
    pub fn sound_only(&self) -> bool {
        match self.text("vcodec") {
            "" => self
                .file
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| SOUND.contains(&e.to_ascii_lowercase().as_str())),
            codec => codec == "none",
        }
    }

    /// The SponsorBlock segments saved with it, their times those of the
    /// file; none when they are to be asked for: nothing was saved, and
    /// nothing was cut out of it either.
    pub fn segments(&self) -> Option<Vec<Segment>> {
        // Downloads made before the rename keep their data under `ytplus`.
        let own = self
            .info
            .get("lumtub")
            .or_else(|| self.info.get("ytplus"))?;
        let segments: Vec<Segment> = own
            .get("sponsorblock")?
            .as_array()?
            .iter()
            .filter_map(|s| {
                Some(Segment {
                    start: s.get("start")?.as_i64()?,
                    end: s.get("end")?.as_i64()?,
                    category: s.get("category")?.as_str()?.to_owned(),
                })
            })
            .collect();
        let cut = own.get("cut").and_then(Value::as_bool) == Some(true);
        (cut || !segments.is_empty()).then_some(segments)
    }

    /// The subtitle files saved with it, one for each language: a file in
    /// two languages (`<a>+<b>`) only when there is no other.
    pub fn subtitles(&self) -> Vec<(PathBuf, String)> {
        let stem = self.file.with_extension("");
        let all = files_beside(&stem, true);
        let (both, own): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, tag)| tag.contains('+'));
        if own.is_empty() { both } else { own }
    }
}

/// The offline info at [path]; empty when it cannot be read.
fn info(path: &Path) -> Map<String, Value> {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(MAX_INFO).read_to_end(&mut bytes));
    match read {
        Ok(_) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Map::new(),
    }
}

/// The subtitle files beside [stem] (`<stem>.en.vtt`), in the order of
/// their names, each with its language.
pub fn side_subtitles(stem: &Path) -> Vec<(PathBuf, String)> {
    files_beside(stem, false)
}

/// The subtitle files beside [stem], with those in two languages when
/// [pairs]. O(files in the folder).
fn files_beside(stem: &Path, pairs: bool) -> Vec<(PathBuf, String)> {
    let (Some(folder), Some(name)) = (stem.parent(), stem.file_name().and_then(|n| n.to_str()))
    else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(PathBuf, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let rest = file.strip_prefix(name)?.strip_prefix('.')?;
            let (tag, ext) = rest.rsplit_once('.')?;
            let fine = matches!(ext, "vtt" | "srt")
                && !tag.is_empty()
                && tag.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || (pairs && c == '+')
                });
            fine.then(|| (entry.path(), language(tag).to_owned()))
        })
        .take(MAX_SUBTITLES)
        .collect();
    found.sort();
    found
}

/// The language of a file named for [tag]: without yt-dlp's `-orig`, and
/// without the `-2` of a second file in one language.
fn language(tag: &str) -> &str {
    let tag = tag.strip_suffix("-orig").unwrap_or(tag);
    match tag.rsplit_once('-') {
        Some((language, number)) if number.len() == 1 && number.as_bytes()[0].is_ascii_digit() => {
            language
        }
        _ => tag,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A download named `A [x].<ext>` in a folder of its own for [test].
    fn saved(test: &str, ext: &str, info: Value, beside: &[&str]) -> LocalVideo {
        let folder = std::env::temp_dir().join(format!("lumtub-local-{test}"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("A [x].{ext}"));
        std::fs::write(&file, b"video").unwrap();
        if !info.is_null() {
            std::fs::write(file.with_extension("info.json"), info.to_string()).unwrap();
        }
        for name in beside {
            std::fs::write(folder.join(name), b"WEBVTT").unwrap();
        }
        LocalVideo::read(&file).unwrap()
    }

    fn languages(video: &LocalVideo) -> Vec<String> {
        video.subtitles().into_iter().map(|(_, l)| l).collect()
    }

    #[test]
    fn a_file_that_is_gone_is_no_download() {
        assert_eq!(LocalVideo::read(Path::new("/nowhere/A [x].mp4")), None);
    }

    #[test]
    fn the_info_names_the_codec() {
        let video = saved("codec", "mkv", json!({"vcodec": "av01.0.08M.08"}), &[]);
        assert_eq!(video.codec(), Some(Codec::Av1));
        assert!(!video.sound_only());
        assert!(saved("none", "mkv", json!({"vcodec": "none"}), &[]).sound_only());
        assert!(saved("bare", "m4a", Value::Null, &[]).sound_only());
        assert!(!saved("bare-video", "mp4", Value::Null, &[]).sound_only());
    }

    #[test]
    fn its_own_subtitles_are_one_for_each_language() {
        let video = saved(
            "subtitles",
            "mp4",
            Value::Null,
            &[
                "A [x].en.vtt",
                "A [x].es-419.srt",
                "A [x].ja-orig.vtt",
                "A [x].fr-2.vtt",
                "A [x].en+zh.vtt",
                "A [x].en.ass",
                "Another.de.vtt",
            ],
        );
        assert_eq!(languages(&video), ["en", "es-419", "fr", "ja"]);
        let both = saved("both", "mp4", Value::Null, &["A [x].en+zh.vtt"]);
        assert_eq!(languages(&both), ["en+zh"]);
    }

    #[test]
    fn segments_are_asked_for_unless_saved_or_cut_out() {
        let segment = json!({"start": 1000, "end": 2000, "category": "sponsor"});
        let of = |test: &str, own: Value| saved(test, "mp4", own, &[]).segments();
        assert_eq!(of("no-info", Value::Null), None);
        assert_eq!(of("empty", json!({"lumtub": {"sponsorblock": []}})), None);
        assert_eq!(
            of("cut", json!({"lumtub": {"sponsorblock": [], "cut": true}})),
            Some(Vec::new())
        );
        assert_eq!(
            of("old", json!({"ytplus": {"sponsorblock": [segment]}})),
            Some(vec![Segment {
                start: 1000,
                end: 2000,
                category: "sponsor".to_owned()
            }])
        );
    }
}
