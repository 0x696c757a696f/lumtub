//! What a finished download gets besides its streams
//! (lib/downloads/download_manager.dart `_finish`,
//! lib/app/download_actions.dart `_saveDownloadSubtitles`,
//! lib/downloads/download_subtitles.dart): the subtitles picked in the
//! download dialog written beside it, with a bilingual track of two of
//! them; inside a joined file those subtitles, the title and the cover;
//! SponsorBlock's segments cut out when the settings ask; and the offline
//! info cut down to what the watch page shows.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lumtub_downloads::join::{Extra, Text};
use lumtub_subtitle::subtitles::{Cue, cues};
use serde_json::{Map, Value, json};

use nsh_core::prelude::*;

use crate::download_choice;
use crate::extras::Extras;
use crate::stream::Subtitle;
use crate::subtitles::{Kind, Track, from_info};

/// The keys of yt-dlp's info the offline sidecar keeps (`_sidecarKeys`).
const SIDECAR_KEYS: [&str; 15] = [
    "id",
    "title",
    "channel",
    "uploader",
    "channel_url",
    "channel_id",
    "upload_date",
    "view_count",
    "like_count",
    "description",
    "duration",
    "chapters",
    "webpage_url",
    "vcodec",
    "language",
];
/// A bilingual line shorter than this, in ms, is a sliver left by lines
/// that end a moment apart.
const SLIVER_MS: u64 = 120;

/// What the settings ask of downloads (`DownloadOptions`).
#[derive(Clone)]
pub(crate) struct Options {
    /// yt-dlp's `--sub-langs` for downloads the dialog picked no subtitles
    /// for; none saves none.
    pub(crate) sub_langs: Option<String>,
    /// Whether those include YouTube's automatic captions.
    pub(crate) auto_subs: bool,
    /// SponsorBlock's categories, empty while it is off.
    pub(crate) sponsor: Vec<String>,
    /// Whether those segments are cut out of joined files.
    pub(crate) cut: bool,
    /// The interface language, which names subtitle tracks.
    pub(crate) ui: String,
    /// `{0} (auto-generated)` and `{0} (auto-translated)` in it.
    pub(crate) automatic: String,
    pub(crate) translated: String,
}

static OPTIONS: Mutex<Options> = Mutex::new(Options {
    sub_langs: None,
    auto_subs: false,
    sponsor: Vec::new(),
    cut: false,
    ui: String::new(),
    automatic: String::new(),
    translated: String::new(),
});

pub(crate) fn set_options(options: Options) {
    *OPTIONS.lock().expect("lock poisoned by a panic") = options;
}

pub(crate) fn options() -> Options {
    OPTIONS.lock().expect("lock poisoned by a panic").clone()
}

/// yt-dlp's `--sub-langs` for subtitle language [tag]: it and English
/// (`SubtitleLanguage.ytDlpLangs`).
pub(crate) fn sub_langs(tag: &str) -> String {
    let primary = tag.split(['-', '_']).next().unwrap_or_default();
    let primary: String = primary
        .chars()
        .filter(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_lowercase();
    if primary.is_empty() || primary == "en" {
        "en.*".to_owned()
    } else {
        format!("({primary}|en).*")
    }
}

/// yt-dlp's arguments that save subtitles beside a download whose
/// selection picked none (`--write-subs`).
pub(crate) fn subtitle_arguments(audio: bool, picked: bool) -> Vec<String> {
    let o = options();
    let Some(langs) = o.sub_langs.filter(|_| !audio && !picked) else {
        return Vec::new();
    };
    let mut args = vec!["--write-subs".to_owned()];
    if o.auto_subs {
        args.push("--write-auto-subs".into());
    }
    args.extend(
        [
            "--sub-langs",
            &langs,
            "--sub-format",
            "vtt/best",
            "--sleep-subtitles",
            "1",
            // A subtitle YouTube refuses (429) is skipped, not the video.
            "--ignore-errors",
        ]
        .map(str::to_owned),
    );
    args
}

/// A subtitle the dialog picked: its language and who made it, saved as
/// `[language, kind]` (`SubtitlePick`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pick {
    pub(crate) language: String,
    pub(crate) kind: String,
}

impl Pick {
    pub(crate) fn of(value: &Value) -> Option<Pick> {
        let [language, kind] = value.as_array()?.as_slice() else {
            return None;
        };
        Some(Pick {
            language: language.as_str()?.to_owned(),
            kind: kind.as_str()?.to_owned(),
        })
    }

    fn matches(&self, track: &Track) -> bool {
        track.language == self.language && track.kind.as_str() == self.kind
    }
}

/// The subtitles a download's selection picked (`DownloadSubtitles`).
struct Picked {
    tracks: Vec<Pick>,
    pair: Option<(Pick, Pick)>,
    srt: bool,
}

fn picked_of(selection: Option<&Value>) -> Option<Picked> {
    let raw = selection?.get("subtitles")?;
    let tracks = raw
        .get("tracks")
        .and_then(Value::as_array)
        .map(|t| t.iter().filter_map(Pick::of).collect())
        .unwrap_or_default();
    let pair = raw
        .get("bilingual")
        .and_then(Value::as_array)
        .and_then(|p| Some((Pick::of(p.first()?)?, Pick::of(p.get(1)?)?)))
        .filter(|(top, bottom)| top != bottom);
    Some(Picked {
        tracks,
        pair,
        srt: raw.get("srt").and_then(Value::as_bool) == Some(true),
    })
}

/// The subtitles the download dialog offers to put inside the video, and
/// what it picks first (`_applySubtitles`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SubtitleOffer {
    /// The video's own subtitles, then translations into the languages
    /// asked for and those picked.
    pub offered: Vec<Subtitle>,
    /// YouTube's translations into the other languages.
    pub translatable: Vec<Subtitle>,
    /// Indexes into [offered] put inside as tracks.
    pub tracks: Vec<f64>,
    pub bilingual: bool,
    pub top: Option<f64>,
    pub bottom: Option<f64>,
    pub srt: bool,
}

fn shown(track: &Track) -> Subtitle {
    Subtitle {
        language: track.language.clone(),
        name: track.name.clone(),
        kind: track.kind.as_str().to_owned(),
    }
}

/// Whether tags [a] and [b] name the same language (`zh` and `zh-Hans`,
/// not `zh-Hans` and `zh-Hant`).
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a == b || a.starts_with(&format!("{b}-")) || b.starts_with(&format!("{a}-"))
}

/// What [tracks] offer, with the picks [remembered] (`defaults.subtitles`)
/// in the languages they were in, else the first of [wants] (the first
/// and second subtitle languages).
pub(crate) fn offer(
    tracks: &[Track],
    wants: &[String],
    remembered: Option<&Value>,
) -> SubtitleOffer {
    let mut offered: Vec<&Track> = tracks
        .iter()
        .filter(|t| t.kind != Kind::Translated)
        .collect();
    let translation = |language: &str| {
        tracks
            .iter()
            .find(|t| t.kind == Kind::Translated && same(&t.language, language))
    };
    for want in wants {
        if !offered.iter().any(|t| same(&t.language, want))
            && let Some(t) = translation(want)
        {
            offered.push(t);
        }
    }
    let mut find = |language: &str| -> Option<usize> {
        let found = [Kind::Uploaded, Kind::Automatic]
            .iter()
            .find_map(|kind| {
                offered
                    .iter()
                    .find(|t| t.kind == *kind && same(&t.language, language))
                    .copied()
            })
            .or_else(|| translation(language))?;
        match offered.iter().position(|t| std::ptr::eq(*t, found)) {
            Some(i) => Some(i),
            None => {
                offered.push(found);
                Some(offered.len() - 1)
            }
        }
    };
    let mut picked: Vec<usize> = Vec::new();
    let (mut top, mut bottom, mut bilingual, mut srt) = (None, None, false, false);
    match remembered.and_then(|r| r.as_object()) {
        Some(r) => {
            for pick in r
                .get("tracks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(i) = Pick::of(pick).and_then(|p| find(&p.language))
                    && !picked.contains(&i)
                {
                    picked.push(i);
                }
            }
            srt = r.get("srt").and_then(Value::as_bool) == Some(true);
            if let Some([t, b]) = r
                .get("bilingual")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
            {
                top = Pick::of(t).and_then(|p| find(&p.language));
                bottom = Pick::of(b).and_then(|p| find(&p.language));
                bilingual = top.is_some() && bottom.is_some() && top != bottom;
            }
        }
        None => {
            if let Some(i) = wants.first().and_then(|w| find(w)) {
                picked.push(i);
            }
        }
    }
    if top.is_none() {
        top = wants.first().and_then(|w| find(w));
    }
    if top.is_none() && !offered.is_empty() {
        top = Some(0);
    }
    let offered: Vec<Subtitle> = offered.iter().map(|t| shown(t)).collect();
    if bottom.is_none() {
        bottom = bottom_for(&offered, top, wants);
    }
    let translatable = tracks
        .iter()
        .filter(|t| {
            t.kind == Kind::Translated && !offered.iter().any(|o| same(&o.language, &t.language))
        })
        .map(shown)
        .collect();
    SubtitleOffer {
        offered,
        translatable,
        tracks: picked.into_iter().map(|i| i as f64).collect(),
        bilingual,
        top: top.map(|i| i as f64),
        bottom: bottom.map(|i| i as f64),
        srt,
    }
}

/// A line under [top] among [offered]: the video's own language, else the
/// second subtitle language of [wants], else anything else (`_bottomFor`).
pub(crate) fn bottom_for(
    offered: &[Subtitle],
    top: Option<usize>,
    wants: &[String],
) -> Option<usize> {
    let original = offered.iter().position(|o| o.kind == "automatic");
    let candidates: Vec<usize> = original
        .into_iter()
        .chain(
            wants
                .iter()
                .skip(1)
                .filter_map(|w| offered.iter().position(|o| same(&o.language, w))),
        )
        .chain(0..offered.len())
        .collect();
    let differs = |i: &&usize| Some(**i) != top;
    candidates
        .iter()
        .filter(differs)
        .find(|&&i| top.is_none_or(|t| !same(&offered[i].language, &offered[t].language)))
        .or_else(|| candidates.iter().find(differs))
        .copied()
}

/// A line of a bilingual track: [top]'s text over [bottom]'s, either
/// empty where only the other has a line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BilingualLine {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) top: String,
    pub(crate) bottom: String,
}

/// The text of `cues` shown from one mark to the next, asked for marks in
/// order: one pass over the cues in all (`_ShownAt`).
struct ShownAt<'a> {
    cues: &'a [Cue],
    by_start: Vec<usize>,
    by_end: Vec<usize>,
    shown: BTreeSet<usize>,
    started: usize,
    ended: usize,
}

impl<'a> ShownAt<'a> {
    fn new(cues: &'a [Cue]) -> Self {
        let real: Vec<usize> = (0..cues.len())
            .filter(|&i| cues[i].end > cues[i].start)
            .collect();
        let mut by_start = real.clone();
        by_start.sort_by_key(|&i| cues[i].start);
        let mut by_end = real;
        by_end.sort_by_key(|&i| cues[i].end);
        ShownAt {
            cues,
            by_start,
            by_end,
            shown: BTreeSet::new(),
            started: 0,
            ended: 0,
        }
    }

    fn at(&mut self, from: u64) -> String {
        while self.started < self.by_start.len()
            && self.cues[self.by_start[self.started]].start <= from
        {
            self.shown.insert(self.by_start[self.started]);
            self.started += 1;
        }
        while self.ended < self.by_end.len() && self.cues[self.by_end[self.ended]].end <= from {
            self.shown.remove(&self.by_end[self.ended]);
            self.ended += 1;
        }
        self.shown
            .iter()
            .map(|&i| self.cues[i].text.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// [top] and [bottom] shown together: the timeline split wherever either
/// changes, each piece with the lines of both shown then. Pieces with the
/// same lines are joined, and slivers left by lines that end a moment
/// apart are dropped (`bilingualLines`).
pub(crate) fn bilingual_lines(top: &[Cue], bottom: &[Cue]) -> Vec<BilingualLine> {
    let marks: Vec<u64> = top
        .iter()
        .chain(bottom)
        .flat_map(|c| [c.start, c.end])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let (mut upper_at, mut lower_at) = (ShownAt::new(top), ShownAt::new(bottom));
    let mut out: Vec<BilingualLine> = Vec::new();
    for pair in marks.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let (upper, lower) = (upper_at.at(from), lower_at.at(from));
        if upper.is_empty() && lower.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.top == upper && last.bottom == lower && last.end == from => {
                last.end = to
            }
            _ => out.push(BilingualLine {
                start: from,
                end: to,
                top: upper,
                bottom: lower,
            }),
        }
    }
    let alone = |i: usize| {
        (i > 0 && out[i - 1].end != out[i].start)
            && (i + 1 == out.len() || out[i + 1].start != out[i].end)
    };
    (0..out.len())
        .filter(|&i| out[i].end - out[i].start >= SLIVER_MS || alone(i))
        .map(|i| out[i].clone())
        .collect()
}

/// [at] (ms) where it lands once the stretches [cut] are left out
/// (`shiftPastCuts`).
pub(crate) fn shift_past_cuts(at: i64, cut: &[(i64, i64)]) -> i64 {
    let mut shifted = at;
    for &(from, to) in cut {
        if at >= to {
            shifted -= to - from;
        } else if at > from {
            shifted -= at - from;
        }
    }
    shifted
}

fn shift_seconds(seconds: f64, cut: &[(i64, i64)]) -> f64 {
    shift_past_cuts((seconds * 1000.0).round() as i64, cut) as f64 / 1000.0
}

/// [cues] as SRT or WebVTT.
fn written_cues(cues: &[Cue], srt: bool) -> String {
    let stamp = |ms: u64| {
        let separator = if srt { ',' } else { '.' };
        format!(
            "{:02}:{:02}:{:02}{separator}{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    };
    let mut out = if srt {
        String::new()
    } else {
        "WEBVTT\n\n".to_owned()
    };
    for (i, c) in cues.iter().enumerate() {
        if srt {
            out.push_str(&format!("{}\n", i + 1));
        }
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            stamp(c.start),
            stamp(c.end),
            c.text
        ));
    }
    out
}

/// The subtitle files beside [stem] (`stem.en.vtt`), each with its
/// language (`subtitleFilesOf`).
fn side_subtitles(stem: &str) -> Vec<(PathBuf, String)> {
    let path = Path::new(stem);
    let (Some(folder), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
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
            let (language, ext) = rest.rsplit_once('.')?;
            let fine = matches!(ext, "vtt" | "srt")
                && !language.is_empty()
                && language
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
            fine.then(|| {
                (
                    entry.path(),
                    language
                        .strip_suffix("-orig")
                        .unwrap_or(language)
                        .to_owned(),
                )
            })
        })
        .collect();
    found.sort();
    found
}

/// The subtitles video [id] offers, from the info yt-dlp left beside
/// [stem], else read again.
async fn tracks_of(id: &str, stem: &str) -> Vec<Track> {
    let beside = std::fs::read(format!("{stem}.info.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|info| from_info(&info))
        .unwrap_or_default();
    if !beside.is_empty() {
        return beside;
    }
    if download_choice::DownloadFormats::read(id.to_owned())
        .await
        .is_err()
    {
        return Vec::new();
    }
    download_choice::tracks(id)
}

/// The subtitles of a download beside [stem]: those its [selection]
/// picked, written now, else those yt-dlp saved (`_subtitlesFor`).
/// [styled] writes ASS copies too, for a file joined into MKV or MP4.
async fn subtitles_for(id: &str, stem: &str, selection: Option<&Value>, styled: bool) -> Vec<Text> {
    let Some(picked) = picked_of(selection) else {
        return side_subtitles(stem)
            .into_iter()
            .map(|(path, language)| Text {
                path: path.to_string_lossy().into_owned(),
                language,
                ..Text::default()
            })
            .collect();
    };
    if picked.tracks.is_empty() && picked.pair.is_none() {
        return Vec::new();
    }
    let tracks = tracks_of(id, stem).await;
    let o = options();
    let mut loaded: HashMap<usize, Option<String>> = HashMap::new();
    let mut load = async |pick: &Pick| -> Option<(Track, String)> {
        let index = tracks.iter().position(|t| pick.matches(t))?;
        if let std::collections::hash_map::Entry::Vacant(slot) = loaded.entry(index) {
            let body = download_choice::fetched(&tracks[index].url).await;
            if body.is_none() {
                crate::app_warn!(
                    "downloads: subtitle {} of {id} not downloaded",
                    pick.language
                );
            }
            slot.insert(body.map(|b| String::from_utf8_lossy(&b).into_owned()));
        }
        Some((tracks[index].clone(), loaded[&index].clone()?))
    };
    let names = |tracks: &[&Track]| {
        lumtub_subtitle::language_names::language_names(
            &o.ui,
            tracks
                .iter()
                .map(|t| t.language.as_str())
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .zip(tracks)
        .map(|(name, t)| {
            name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
                if t.name.is_empty() {
                    t.language.clone()
                } else {
                    t.name.clone()
                }
            })
        })
        .collect::<Vec<_>>()
    };
    let label = |t: &Track, name: String| match t.kind {
        Kind::Automatic => o.automatic.replace("{0}", &name),
        Kind::Translated => o.translated.replace("{0}", &name),
        Kind::Uploaded => name,
    };
    let mut taken: HashSet<String> = HashSet::new();
    let mut file_for = |tag: &str| {
        // The tags come from YouTube; only these characters reach a name.
        let safe: String = tag
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let mut name = format!("{stem}.{safe}");
        let mut i = 2;
        while taken.contains(&name) {
            name = format!("{stem}.{safe}-{i}");
            i += 1;
        }
        taken.insert(name.clone());
        format!("{name}.{}", if picked.srt { "srt" } else { "vtt" })
    };
    let write = |path: &str, text: &str| {
        std::fs::write(path, text)
            .map_err(|e| crate::app_warn!("downloads: subtitle file of {id} not written: {e}"))
            .is_ok()
    };
    // Styled as the subtitle settings show subtitles, for the file only.
    let styled_copy = |path: &str, lines: &[(u64, u64, &str, &str)]| {
        let ass = format!("{path}.ass.part");
        (styled && write(&ass, &crate::sub_style::styled_ass(lines))).then_some(ass)
    };
    let mut saved = Vec::new();
    if let Some((top, bottom)) = &picked.pair
        && let (Some(top), Some(bottom)) = (load(top).await, load(bottom).await)
    {
        let lines = bilingual_lines(&cues(&top.1), &cues(&bottom.1));
        if !lines.is_empty() {
            let joined: Vec<Cue> = lines
                .iter()
                .map(|l| Cue {
                    start: l.start,
                    end: l.end,
                    text: [l.top.as_str(), l.bottom.as_str()]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n"),
                })
                .collect();
            let path = file_for(&format!("{}+{}", top.0.language, bottom.0.language));
            if write(&path, &written_cues(&joined, picked.srt)) {
                let named = names(&[&top.0, &bottom.0]);
                let shown: Vec<(u64, u64, &str, &str)> = lines
                    .iter()
                    .map(|l| (l.start, l.end, l.top.as_str(), l.bottom.as_str()))
                    .collect();
                let ass = styled_copy(&path, &shown);
                saved.push(Text {
                    path,
                    language: top.0.language.clone(),
                    name: format!("{} / {}", named[0], named[1]),
                    lines: true,
                    ass,
                });
            }
            // Each language also on its own beside the file, not in it:
            // played offline they show as first and second subtitle.
            for (track, text) in [&top, &bottom] {
                if picked.tracks.iter().any(|t| t.language == track.language) {
                    continue;
                }
                let single = file_for(&track.language);
                let body = if picked.srt {
                    written_cues(&cues(text), true)
                } else {
                    text.clone()
                };
                write(&single, &body);
            }
        }
    }
    for pick in &picked.tracks {
        let Some((track, text)) = load(pick).await else {
            continue;
        };
        let path = file_for(&track.language);
        let parsed = cues(&text);
        let body = if picked.srt {
            written_cues(&parsed, true)
        } else {
            text
        };
        if write(&path, &body) {
            let name = names(&[&track]).remove(0);
            let lines: Vec<(u64, u64, &str, &str)> = parsed
                .iter()
                .map(|c| (c.start, c.end, c.text.as_str(), ""))
                .collect();
            let ass = styled_copy(&path, &lines);
            saved.push(Text {
                path,
                language: track.language.clone(),
                name: label(&track, name),
                lines: false,
                ass,
            });
        }
    }
    saved
}

/// SponsorBlock's segments of [id] in the settings' categories, as
/// `(start, end, category)` in seconds; none while it is off.
async fn segments(id: &str) -> Vec<(f64, f64, String)> {
    let categories = options().sponsor;
    if categories.is_empty() {
        return Vec::new();
    }
    Extras::skip_segments(id.to_owned(), categories)
        .await
        .into_iter()
        .map(|s| (s.start, s.end, s.category))
        .collect()
}

/// Moves the subtitle files beside [stem] that are not in [moved] past
/// the stretches [cut] out of the video (`_shiftSideSubtitles`).
fn shift_side_subtitles(stem: &str, moved: &HashSet<String>, cut: &[(i64, i64)]) {
    for (path, _) in side_subtitles(stem) {
        if moved.contains(&*path.to_string_lossy()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let shifted: Vec<Cue> = cues(&text)
            .into_iter()
            .filter_map(|c| {
                let start = shift_past_cuts(c.start as i64, cut);
                let end = shift_past_cuts(c.end as i64, cut);
                (end > start).then_some(Cue {
                    start: start as u64,
                    end: end as u64,
                    text: c.text,
                })
            })
            .collect();
        let srt = path.extension().is_some_and(|e| e == "srt");
        let _ = std::fs::write(&path, written_cues(&shifted, srt));
    }
}

/// Cuts yt-dlp's `.info.json` beside [media] down to what the watch page
/// shows and adds the SponsorBlock [segments], times moved past [cut]
/// (`_writeSidecar`).
fn write_sidecar(media: &str, segments: &[(f64, f64, String)], cut: &[(i64, i64)]) {
    let path = Path::new(media).with_extension("info.json");
    let full: Map<String, Value> = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut out = Map::new();
    for key in SIDECAR_KEYS {
        let Some(value) = full.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let value = match (key, value) {
            ("chapters", Value::Array(chapters)) if !cut.is_empty() => Value::Array(
                chapters
                    .iter()
                    .filter_map(|c| {
                        let start = shift_seconds(c.get("start_time")?.as_f64()?, cut);
                        let end = shift_seconds(c.get("end_time")?.as_f64()?, cut);
                        let mut c = c.as_object()?.clone();
                        c.insert("start_time".into(), json!(start));
                        c.insert("end_time".into(), json!(end));
                        (end > start).then_some(Value::Object(c))
                    })
                    .collect(),
            ),
            ("duration", Value::Number(n)) if !cut.is_empty() => {
                json!(shift_seconds(n.as_f64().unwrap_or_default(), cut))
            }
            _ => value.clone(),
        };
        out.insert(key.to_owned(), value);
    }
    let kept: Vec<Value> = segments
        .iter()
        .filter_map(|(start, end, category)| {
            let start = shift_past_cuts((start * 1000.0).round() as i64, cut);
            let end = shift_past_cuts((end * 1000.0).round() as i64, cut);
            (end > start).then(|| json!({"start": start, "end": end, "category": category}))
        })
        .collect();
    out.insert("lumtub".into(), json!({"sponsorblock": kept}));
    if let Err(e) = std::fs::write(&path, Value::Object(out).to_string()) {
        crate::app_warn!("downloads: the offline info of {media} could not be saved: {e}");
    }
}

/// Finishes a download of video [id] titled [title] whose run saved
/// [files]: joins the two streams of a joined one with its subtitles,
/// title and cover into [container], writes the subtitles picked beside a
/// single file and the offline info; the file's path.
pub(crate) async fn finish(
    id: &str,
    title: &str,
    selection: Option<&Value>,
    files: Vec<String>,
    joins: bool,
    container: &str,
    stem_of: fn(&str) -> Option<&str>,
) -> Result<String, String> {
    let (path, cut, fetched) = match files.as_slice() {
        [single] if !joins => {
            if picked_of(selection).is_some() {
                let stem = Path::new(single).with_extension("");
                subtitles_for(id, &stem.to_string_lossy(), selection, false).await;
            }
            (single.clone(), Vec::new(), None)
        }
        [video, audio, ..] => {
            let stem = stem_of(video).unwrap_or(video).to_owned();
            let segments = if options().cut {
                segments(id).await
            } else {
                Vec::new()
            };
            let cover = if container == "webm" {
                None
            } else {
                match download_choice::cover_bytes(id).await {
                    Ok(bytes) => {
                        let file = format!("{stem}.cover.jpg");
                        std::fs::write(&file, bytes).ok().map(|()| file)
                    }
                    Err(e) => {
                        crate::app_warn!(
                            "downloads: no cover for {id} inside the file: {}",
                            crate::youtube::plain(&e)
                        );
                        None
                    }
                }
            };
            let subtitles = subtitles_for(id, &stem, selection, container != "webm").await;
            let styled: Vec<(String, String)> = subtitles
                .iter()
                .filter_map(|s| Some((s.path.clone(), s.ass.clone()?)))
                .collect();
            let moved: HashSet<String> = subtitles.iter().map(|s| s.path.clone()).collect();
            let extra = Extra {
                subtitles,
                title: Some(title.to_owned()),
                cover: cover.clone(),
                cut: segments.iter().map(|(s, e, _)| (*s, *e)).collect(),
            };
            let (video, audio, container, at) = (
                video.clone(),
                audio.clone(),
                container.to_owned(),
                stem.clone(),
            );
            let joined = tokio::task::spawn_blocking(move || {
                let joined = lumtub_downloads::join::join(&video, &audio, &at, &container, &extra);
                if joined.is_ok() {
                    let _ = std::fs::remove_file(&video);
                    let _ = std::fs::remove_file(&audio);
                }
                joined
            })
            .await
            .map_err(|_| "The files could not be joined.".to_owned())?;
            if let Some(cover) = cover {
                let _ = std::fs::remove_file(cover);
            }
            let joined = joined.map_err(|e| format!("The files could not be joined: {e}"));
            // Beside an MP4, whose own subtitle tracks hold little of the
            // style, the styled ASS stays, named so other players load it
            // with the video, its times moved past stretches cut out.
            let kept = joined
                .as_ref()
                .ok()
                .filter(|j| !j.path.to_lowercase().ends_with(".mkv"));
            for (path, ass) in &styled {
                if let Some(joined) = kept {
                    if !joined.cut.is_empty()
                        && let Ok(text) = std::fs::read_to_string(ass)
                    {
                        let shifted = crate::sub_style::shift_ass(&text, |at| {
                            shift_past_cuts(at, &joined.cut)
                        });
                        let _ = std::fs::write(ass, shifted);
                    }
                    let side = format!(
                        "{}.ass",
                        path.trim_end_matches(".srt").trim_end_matches(".vtt")
                    );
                    if std::fs::rename(ass, &side).is_ok() {
                        continue;
                    }
                }
                let _ = std::fs::remove_file(ass);
            }
            let joined = joined?;
            if !joined.cut.is_empty() {
                shift_side_subtitles(&stem, &moved, &joined.cut);
            }
            (
                joined.path,
                joined.cut,
                Some(segments).filter(|s| !s.is_empty()),
            )
        }
        [single] => (single.clone(), Vec::new(), None),
        [] => return Err("yt-dlp saved no file.".to_owned()),
    };
    let segments = match fetched {
        Some(segments) => segments,
        None => segments(id).await,
    };
    write_sidecar(&path, &segments, &cut);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: u64, end: u64, text: &str) -> Cue {
        Cue {
            start,
            end,
            text: text.to_owned(),
        }
    }

    #[test]
    fn bilingual_lines_split_where_either_changes() {
        let top = [cue(0, 2000, "Hello"), cue(2000, 4000, "World")];
        let bottom = [cue(0, 3000, "你好世界"), cue(3000, 3050, "x")];
        let lines = bilingual_lines(&top, &bottom);
        let texts: Vec<(u64, u64, &str, &str)> = lines
            .iter()
            .map(|l| (l.start, l.end, l.top.as_str(), l.bottom.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                (0, 2000, "Hello", "你好世界"),
                (2000, 3000, "World", "你好世界"),
                (3050, 4000, "World", ""),
            ]
        );
    }

    fn track(language: &str, kind: Kind) -> Track {
        Track {
            language: language.into(),
            name: String::new(),
            url: format!("https://x/{language}"),
            kind,
        }
    }

    #[test]
    fn the_dialog_offers_translations_into_the_languages_asked() {
        let tracks = [
            track("en", Kind::Uploaded),
            track("en", Kind::Automatic),
            track("de", Kind::Translated),
            track("zh-Hans", Kind::Translated),
        ];
        let wants = ["zh-Hans".to_owned(), "en".to_owned()];
        let offer = offer(&tracks, &wants, None);
        let languages: Vec<&str> = offer.offered.iter().map(|o| o.language.as_str()).collect();
        assert_eq!(languages, ["en", "en", "zh-Hans"]);
        assert_eq!(offer.tracks, [2.0]);
        assert_eq!((offer.top, offer.bottom), (Some(2.0), Some(1.0)));
        assert_eq!(offer.translatable.len(), 1);
        let remembered = json!({"tracks": [["en", "uploaded"]], "bilingual": [["en", "uploaded"], ["zh-Hans", "translated"]], "srt": true});
        let again = super::offer(&tracks, &wants, Some(&remembered));
        assert_eq!(again.tracks, [0.0]);
        assert!(again.bilingual && again.srt);
        assert_eq!((again.top, again.bottom), (Some(0.0), Some(2.0)));
    }

    #[test]
    fn times_move_past_cuts() {
        let cut = [(1000, 2000), (5000, 6000)];
        assert_eq!(shift_past_cuts(500, &cut), 500);
        assert_eq!(shift_past_cuts(1500, &cut), 1000);
        assert_eq!(shift_past_cuts(3000, &cut), 2000);
        assert_eq!(shift_past_cuts(7000, &cut), 5000);
    }

    #[test]
    fn subtitle_languages_add_english() {
        assert_eq!(sub_langs("zh-Hans"), "(zh|en).*");
        assert_eq!(sub_langs("en-GB"), "en.*");
        assert_eq!(sub_langs("de"), "(de|en).*");
    }

    #[test]
    fn picks_read_as_flutter_saves_them() {
        let selection = json!({"subtitles": {"tracks": [["en", "uploaded"]], "bilingual": [["zh-Hans", "translated"], ["en", "uploaded"]], "srt": true}});
        let picked = picked_of(Some(&selection)).unwrap();
        assert_eq!(
            picked.tracks,
            [Pick {
                language: "en".into(),
                kind: "uploaded".into()
            }]
        );
        assert!(picked.srt);
        assert_eq!(picked.pair.unwrap().0.language, "zh-Hans");
    }
}
