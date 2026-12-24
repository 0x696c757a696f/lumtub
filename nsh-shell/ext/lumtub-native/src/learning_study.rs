//! 精学 (lib/study_flow.dart `StudyRun` and `StudyStore`, lib/app/study_actions.dart):
//! a video's subtitle lines cut into stretches (`lumtub_learning::study_flow`)
//! studied in four steps one at a time, and where each video's study
//! stopped (`config/study.json`, the file the Flutter app keeps). The page
//! owns the player: each step here answers what the player does next (a
//! `Move`) and the page reads the run (`view`) for what to draw.
//!
//! Times in lines are microseconds, as the core keeps them; the page's are
//! seconds.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use lumtub_learning::study_flow::{self, Chunk, Line, Unit};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::learning::state;
use crate::learning_shadow::has_take;
use crate::learning_store::{iso_of, now_ms, read_object, write_synced};

/// The steps: listen blind, with subtitles, shadow, listen again.
const BLIND: u8 = 0;
const READ: u8 = 1;
const SHADOW: u8 = 2;
const RELISTEN: u8 = 3;
const STEPS: u8 = 4;

/// How long before a line's end playback pauses at normal speed
/// (`LinePause.lead`), and how early replaying a line starts
/// (`replayEarly`), in microseconds.
const LEAD: i64 = 120_000;
const EARLY: i64 = 80_000;
/// A step longer than this between two positions is a seek.
const SEEK: i64 = 1_500_000;
/// A line played again this often while reading is a hard one.
const HARD_AFTER: u32 = 2;
/// Videos remembered, newest first.
const KEPT: usize = 300;
/// A unit's length by default and at least and most, in seconds.
const UNIT_DEFAULT: i64 = 120;
const UNIT_LEAST: i64 = 60;
const UNIT_MOST: i64 = 180;
/// The most lines a track may have, and the longest title kept.
const MOST_LINES: usize = 200_000;
const MOST_TITLE: usize = 300;

const MICROS: f64 = 1_000_000.0;

fn micros(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64 * 1000
}

fn seconds(micros: i64) -> f64 {
    micros as f64 / MICROS
}

/// Where playback starts for [line] (`lineStart`).
fn line_start(line: &Line) -> i64 {
    if line.0 > EARLY { line.0 - EARLY } else { 0 }
}

/// Where playback pauses for [line] at [speed] (`LinePause.pauseAt`).
fn pause_at(line: &Line, speed: f64) -> i64 {
    let at = line.1 - (LEAD as f64 * speed).round() as i64;
    if at > line.0 { at } else { line.0 }
}

/// The line shown at [position], else the last one before it (`cueIndexAt`).
fn cue_at(lines: &[Line], position: i64) -> Option<usize> {
    lines.partition_point(|l| l.0 <= position).checked_sub(1)
}

/// The line to go to from [position] for the one before (-1), this one
/// again (0) or the next (1) (`lineToStep`).
fn step_to(lines: &[Line], position: i64, skip: i64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let target = match cue_at(lines, position + EARLY * 2) {
        None => 0,
        Some(now) => (now as i64 + skip.signum()).max(0) as usize,
    };
    (target < lines.len()).then_some(target)
}

/// The unit [position] is in: the last one starting at or before it.
fn unit_at(units: &[Unit], position: i64) -> usize {
    units
        .iter()
        .take_while(|u| u.start - EARLY * 2 <= position)
        .count()
        .saturating_sub(1)
}

/// Where playback starts for [chunk] of [line] (`chunkStart`).
fn chunk_start(line: &Line, chunk: &Chunk) -> i64 {
    if chunk.from <= 0.0 {
        return line_start(line);
    }
    let at = line.0 + ((line.1 - line.0) as f64 * chunk.from).round() as i64 - 250_000;
    at.max(line.0)
}

/// What the study file holds, read afresh each time so a sync's changes
/// are seen.
struct Store {
    path: PathBuf,
    doc: Map<String, Value>,
}

impl Store {
    fn open() -> Store {
        let path = state().root.join("config").join("study.json");
        let doc = read_object(&path);
        Store { path, doc }
    }

    fn unit_seconds(&self) -> i64 {
        let seconds = self.doc.get("unitSeconds").and_then(Value::as_f64);
        seconds.map_or(UNIT_DEFAULT, |s| {
            (s.round() as i64).clamp(UNIT_LEAST, UNIT_MOST)
        })
    }

    fn slow_rate(&self) -> f64 {
        self.doc
            .get("slowRate")
            .and_then(Value::as_f64)
            .map_or(0.85, |r| r.clamp(0.5, 1.0))
    }

    /// Where [video]'s study stopped: the unit's start in ms and the step.
    fn of(&self, video: &str) -> Option<(i64, u8)> {
        let v = self.doc.get("videos")?.get(video)?;
        v["at"].as_str()?;
        let step = (v["step"].as_f64()?.round() as i64).clamp(0, i64::from(STEPS) - 1);
        Some((v["unitStart"].as_f64()?.round() as i64, step as u8))
    }

    fn videos(&mut self) -> &mut Map<String, Value> {
        let videos = self
            .doc
            .entry("videos")
            .or_insert_with(|| Value::Object(Map::new()));
        if !videos.is_object() {
            *videos = Value::Object(Map::new());
        }
        videos.as_object_mut().expect("an object was just made")
    }

    fn remember(&mut self, video: &str, unit_start_ms: i64, step: u8, title: &str) {
        let videos = self.videos();
        let old = videos
            .remove(video)
            .and_then(|v| v["title"].as_str().map(str::to_owned));
        let mut entry = json!({"unitStart": unit_start_ms, "step": step, "at": iso_of(now_ms())});
        if let Some(title) = (!title.is_empty()).then(|| title.to_owned()).or(old) {
            entry["title"] = json!(title.chars().take(MOST_TITLE).collect::<String>());
        }
        videos.insert(video.to_owned(), entry);
    }

    fn forget(&mut self, video: &str) {
        self.videos().remove(video);
        let forgotten = self
            .doc
            .entry("forgotten")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(map) = forgotten.as_object_mut() {
            map.insert(video.to_owned(), json!(now_ms()));
            if map.len() > KEPT
                && let Some(oldest) = map
                    .iter()
                    .min_by_key(|(_, v)| v.as_i64().unwrap_or(0))
                    .map(|(k, _)| k.clone())
            {
                map.remove(&oldest);
            }
        }
    }

    /// Writes the file with the newest videos only.
    fn save(&mut self) {
        let mut rows: Vec<(String, Value)> = std::mem::take(self.videos()).into_iter().collect();
        rows.sort_by(|a, b| b.1["at"].as_str().cmp(&a.1["at"].as_str()));
        rows.truncate(KEPT);
        *self.videos() = rows.into_iter().collect();
        let text = Value::Object(self.doc.clone()).to_string();
        if let Err(e) = write_synced(&self.path, &text) {
            crate::app_warn!("Could not save where the study stopped: {e}");
        }
    }
}

/// What `observe` saw happen: the stretch of a step ended.
enum Event {
    Blind,
    Read,
    Chunk,
    Relisten,
}

/// One video studied: which unit and step, and what this session learned
/// about its lines (`StudyRun`).
struct Run {
    video: String,
    title: String,
    incognito: bool,
    /// The lines the study was cut from, whatever the page lists later.
    lines: Arc<Vec<Line>>,
    units: Vec<Unit>,
    unit: usize,
    step: u8,
    revealed: bool,
    /// Subtitles are hidden (盲听, 复听).
    hidden: bool,
    /// The step plays slower (跟读).
    slow: bool,
    replays: HashMap<usize, u32>,
    marked: HashMap<usize, bool>,
    shadow_lines: Vec<usize>,
    shadow_at: usize,
    chunk: usize,
    chunks: Vec<Vec<Chunk>>,
    rating: bool,
    done: bool,
    rated: Option<i64>,
    last: Option<i64>,
    target: Option<i64>,
    stale: u32,
}

impl Run {
    fn new(
        video: &str,
        title: &str,
        incognito: bool,
        lines: Arc<Vec<Line>>,
        units: Vec<Unit>,
        unit: usize,
    ) -> Run {
        Run {
            video: video.to_owned(),
            title: title.to_owned(),
            incognito,
            lines,
            units,
            unit,
            step: BLIND,
            revealed: false,
            hidden: false,
            slow: false,
            replays: HashMap::new(),
            marked: HashMap::new(),
            shadow_lines: Vec::new(),
            shadow_at: 0,
            chunk: 0,
            chunks: Vec::new(),
            rating: false,
            done: false,
            rated: None,
            last: None,
            target: None,
            stale: 0,
        }
    }

    fn current(&self) -> Unit {
        self.units[self.unit]
    }

    fn last_unit(&self) -> bool {
        self.unit + 1 >= self.units.len()
    }

    fn is_hard(&self, line: usize) -> bool {
        self.marked
            .get(&line)
            .copied()
            .unwrap_or_else(|| self.replays.get(&line).copied().unwrap_or(0) >= HARD_AFTER)
    }

    /// The hard lines of this unit, marked first, then most replayed.
    fn hard_lines(&self) -> Vec<usize> {
        let unit = self.current();
        let mut hard: Vec<usize> = (unit.first..=unit.last)
            .filter(|&i| self.is_hard(i))
            .collect();
        let marked = |i: &usize| self.marked.get(i).copied().unwrap_or(false);
        let replays = |i: &usize| self.replays.get(i).copied().unwrap_or(0);
        hard.sort_by(|a, b| {
            marked(b)
                .cmp(&marked(a))
                .then(replays(b).cmp(&replays(a)))
                .then(a.cmp(b))
        });
        hard
    }

    /// The lines 跟读 goes through: up to three hard ones in the order they
    /// come, else the unit's longest line.
    fn pick_shadow_lines(&self) -> Vec<usize> {
        let mut hard: Vec<usize> = self.hard_lines().into_iter().take(3).collect();
        hard.sort_unstable();
        if !hard.is_empty() {
            return hard;
        }
        let unit = self.current();
        let mut longest = unit.first;
        for i in unit.first..=unit.last {
            if self.lines[i].2.encode_utf16().count() > self.lines[longest].2.encode_utf16().count()
            {
                longest = i;
            }
        }
        vec![longest]
    }

    fn shadow_line(&self) -> Option<usize> {
        self.shadow_lines.get(self.shadow_at).copied()
    }

    fn chunks_now(&self) -> &[Chunk] {
        self.chunks.get(self.shadow_at).map_or(&[], Vec::as_slice)
    }

    /// The line [position] is in, within the unit.
    fn line_at(&self, position: i64) -> Option<usize> {
        let unit = self.current();
        cue_at(&self.lines, position + EARLY * 2).filter(|i| (unit.first..=unit.last).contains(i))
    }

    fn enter(&mut self, step: u8) {
        self.step = step;
        self.done = false;
        self.rated = None;
        self.revealed = false;
        self.rating = false;
        self.last = None;
        self.hidden = step == BLIND || step == RELISTEN;
        self.slow = step == SHADOW;
        if step == SHADOW {
            self.shadow_lines = self.pick_shadow_lines();
            let texts: Vec<&str> = self
                .shadow_lines
                .iter()
                .map(|&i| self.lines[i].2.as_str())
                .collect();
            self.chunks = texts.iter().map(|text| study_flow::chunks(text)).collect();
            self.shadow_at = 0;
            self.chunk = 0;
        }
    }

    /// The flow itself seeks, to [to]: positions until playback is there
    /// are left out, so the jump is not a line played again.
    fn seeked(&mut self, to: Option<i64>) {
        self.last = None;
        self.target = to;
        self.stale = 0;
    }

    fn stop_at(&self, speed: f64) -> Option<i64> {
        let unit = self.current();
        match self.step {
            BLIND => Some(unit.blind),
            READ => Some(pause_at(&self.lines[unit.last], speed)),
            SHADOW => self.shadow_line().map(|i| pause_at(&self.lines[i], speed)),
            _ => Some(unit.end),
        }
    }

    /// Called with each position while playing: counts lines played again
    /// and tells when the step's stretch ended.
    fn observe(&mut self, position: i64, rate: f64) -> Option<Event> {
        if let Some(target) = self.target {
            let there = position >= target - 300_000 && position <= target + 2_000_000;
            if !there {
                self.stale += 1;
                if self.stale < 40 {
                    return None;
                }
            }
            self.target = None;
            self.last = Some(position);
            return None;
        }
        let last = self.last.replace(position)?;
        if self.done || self.rating {
            return None;
        }
        if position < last - 300_000 {
            if self.step == READ
                && let Some(line) = self.line_at(position)
            {
                *self.replays.entry(line).or_default() += 1;
            }
            return None;
        }
        let speed = rate.clamp(0.25, 4.0);
        if position <= last || (position - last) as f64 > SEEK as f64 * speed {
            return None;
        }
        let mut stop = self.stop_at(1.0)?;
        if self.step != RELISTEN && self.step != BLIND {
            stop = stop + LEAD - (LEAD as f64 * speed).round() as i64;
        }
        if !(last < stop && position >= stop) {
            return None;
        }
        Some(match self.step {
            BLIND => Event::Blind,
            READ => Event::Read,
            SHADOW => Event::Chunk,
            _ => Event::Relisten,
        })
    }
}

/// Everything the module keeps: the lines of the video playing, the study
/// going on.
#[derive(Default)]
struct Held {
    video: String,
    lines: Arc<Vec<Line>>,
    run: Option<Run>,
}

static HELD: LazyLock<Mutex<Held>> = LazyLock::new(Mutex::default);

fn held() -> MutexGuard<'static, Held> {
    HELD.lock().expect("lock poisoned by a panic")
}

/// How far outside a line a moment still counts as in it.
const SLACK: i64 = 300_000;

/// The line of [lines] said at [at] (`_lineAround`).
fn around(lines: &[Line], at: i64) -> Option<&Line> {
    let last = cue_at(lines, at + SLACK)?;
    lines[last.saturating_sub(1)..=last]
        .iter()
        .rev()
        .find(|l| at <= l.1 + SLACK)
}

/// Where the line said at [at] seconds of [video] starts and ends, in
/// seconds; none when that video does not play or no line is there.
pub(crate) fn line_around(video: &str, at: f64) -> Option<(f64, f64)> {
    let h = held();
    if h.video != video {
        return None;
    }
    around(&h.lines, micros(at)).map(|l| (seconds(l.0), seconds(l.1)))
}

/// What the player does next.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StudyMove {
    /// Seconds to seek to.
    pub seek: Option<f64>,
    /// Play, if it is paused.
    pub play: bool,
    /// Pause.
    pub pause: bool,
}

fn go(seek: Option<i64>, play: bool) -> StudyMove {
    StudyMove {
        seek: seek.map(seconds),
        play,
        pause: false,
    }
}

/// A line of the track, and where playing it starts.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LineSpan {
    pub index: f64,
    pub start: f64,
    pub end: f64,
    /// Where to seek to play it from its start.
    pub seek: f64,
}

/// The study going on.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StudyView {
    /// 0 to 3.
    pub step: f64,
    /// The unit, counted from 0, and how many there are.
    pub unit: f64,
    pub units: f64,
    pub unit_start: f64,
    pub unit_end: f64,
    /// How long the blind listening is.
    pub blind_seconds: f64,
    /// The unit's first and last line.
    pub first: f64,
    pub last: f64,
    pub revealed: bool,
    /// The subtitles stay hidden.
    pub hidden: bool,
    /// The step plays at the slow speed.
    pub slow: bool,
    pub slow_rate: f64,
    pub unit_seconds: f64,
    pub rating: bool,
    pub done: bool,
    /// The share understood, from 0 to 100; -1 for none.
    pub rated: f64,
    pub last_unit: bool,
    /// Hard lines in this unit.
    pub hard: f64,
    /// 跟读: the lines, the one now with how many have a take, the part of
    /// it and how many there are, and what it says.
    pub shadow_lines: f64,
    pub shadow_at: f64,
    pub shadow_taken: f64,
    pub chunk: f64,
    pub chunks: f64,
    pub chunk_before: String,
    pub chunk_text: String,
    pub from_hard: bool,
}

/// Where a video's study stopped, and which unit that is.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct StudyIdle {
    pub unit_start: f64,
    pub step: f64,
    /// The unit it is in and how many there are; 0 of 0 before lines are known.
    pub unit: f64,
    pub units: f64,
}

fn cut(lines: &[Line], breaks: &[f64], unit_seconds: i64) -> Vec<Unit> {
    let breaks = breaks.iter().map(|b| micros(*b)).collect();
    study_flow::units(lines, breaks, unit_seconds * 1_000_000)
}

/// Keeps where the study stopped, as 继续精学 goes on from.
fn save(store: &mut Store, run: &Run) {
    if run.incognito {
        return;
    }
    if run.done && run.last_unit() {
        store.forget(&run.video);
    } else if run.done {
        let next = run.units[run.unit + 1].start / 1000;
        store.remember(&run.video, next, BLIND, &run.title);
    } else {
        store.remember(&run.video, run.current().start / 1000, run.step, &run.title);
    }
    store.save();
}

/// Moves the run to [step] of its unit, for the page to play.
fn enter_step(run: &mut Run, store: &mut Store, step: u8, play: bool) -> StudyMove {
    run.enter(step);
    save(store, run);
    if step == SHADOW {
        return if play {
            play_chunk(run)
        } else {
            StudyMove::default()
        };
    }
    let at = line_start(&run.lines[run.current().first]);
    run.seeked(Some(at));
    go(Some(at), play)
}

/// 跟读: plays the part of the line shadowed now, to the line's end.
fn play_chunk(run: &mut Run) -> StudyMove {
    let Some(line) = run.shadow_line() else {
        return StudyMove::default();
    };
    let chunks = run.chunks_now();
    if chunks.is_empty() {
        return StudyMove::default();
    }
    let at = chunk_start(&run.lines[line], &chunks[run.chunk.min(chunks.len() - 1)]);
    run.seeked(Some(at));
    go(Some(at), true)
}

/// Runs [f] on the study going on, with where its stops are kept; nothing
/// to do without one.
fn with_run(f: impl FnOnce(&mut Run, &mut Store) -> StudyMove) -> StudyMove {
    let mut store = Store::open();
    held()
        .run
        .as_mut()
        .map_or_else(StudyMove::default, |run| f(run, &mut store))
}

/// 精学: studying a video in four steps.
#[module]
pub struct Study;

#[module]
impl Study {
    /// Sets the lines of the video playing, `starts`, `ends` and `texts` in
    /// step, in time order; a study of another video stops.
    pub fn set_lines(video: String, starts: Vec<f64>, ends: Vec<f64>, texts: Vec<String>) {
        let n = starts
            .len()
            .min(ends.len())
            .min(texts.len())
            .min(MOST_LINES);
        let lines: Vec<Line> = (0..n)
            .map(|i| Line(micros(starts[i]), micros(ends[i]), texts[i].clone()))
            .collect();
        let mut h = held();
        if h.run.as_ref().is_some_and(|r| r.video != video) {
            h.run = None;
        }
        h.video = video;
        h.lines = Arc::new(lines);
    }

    /// Forgets the lines and any study, for a video closed.
    pub fn clear() {
        let mut h = held();
        h.video.clear();
        h.lines = Arc::default();
        h.run = None;
    }

    /// The line [skip] lines from the one at `position` (-1 before, 0 this
    /// one, 1 after); none when there is none (`lineToStep`).
    pub fn line(position: f64, skip: f64) -> Option<LineSpan> {
        let h = held();
        let i = step_to(&h.lines, micros(position), skip as i64)?;
        let l = &h.lines[i];
        Some(LineSpan {
            index: i as f64,
            start: seconds(l.0),
            end: seconds(l.1),
            seek: seconds(line_start(l)),
        })
    }

    /// Where the study of `video` stopped, with the unit that is when the
    /// lines are known; none when it never did (or was forgotten).
    pub fn idle(video: String, breaks: Vec<f64>) -> Option<StudyIdle> {
        let store = Store::open();
        let (start, step) = store.of(&video)?;
        let h = held();
        if h.run.is_some() {
            return None;
        }
        let (unit, units) = if h.video == video && !h.lines.is_empty() {
            let units = cut(&h.lines, &breaks, store.unit_seconds());
            (unit_at(&units, start * 1000), units.len())
        } else {
            (0, 0)
        };
        Some(StudyIdle {
            unit_start: start as f64 / 1000.0,
            step: f64::from(step),
            unit: unit as f64,
            units: units as f64,
        })
    }

    /// Starts studying `video` at the unit `position` is in, or where it
    /// stopped last time with `resume`, or from the first unit; none when
    /// there are no lines.
    pub fn begin(
        video: String,
        title: String,
        breaks: Vec<f64>,
        position: f64,
        resume: bool,
        from_start: bool,
        incognito: bool,
    ) -> Option<StudyMove> {
        let mut store = Store::open();
        let mut h = held();
        if h.video != video || h.lines.is_empty() {
            return None;
        }
        let units = cut(&h.lines, &breaks, store.unit_seconds());
        if units.is_empty() {
            return None;
        }
        let saved = if resume { store.of(&video) } else { None };
        let from = if from_start {
            0
        } else {
            saved.map_or(micros(position), |(start, _)| start * 1000)
        };
        let unit = unit_at(&units, from);
        let title: String = title.chars().take(MOST_TITLE).collect();
        let mut run = Run::new(&video, &title, incognito, Arc::clone(&h.lines), units, unit);
        let go = enter_step(&mut run, &mut store, saved.map_or(BLIND, |(_, s)| s), true);
        h.run = Some(run);
        Some(go)
    }

    /// Leaves the study; where it stopped is kept.
    pub fn stop() {
        held().run = None;
    }

    /// Forgets where `video`'s study stopped.
    pub fn forget(video: String) {
        let mut store = Store::open();
        store.forget(&video);
        store.save();
    }

    /// The study going on, none when there is none.
    pub fn view() -> Option<StudyView> {
        let store = Store::open();
        let h = held();
        let run = h.run.as_ref()?;
        let unit = run.current();
        let chunks = run.chunks_now();
        let chunk = chunks.get(run.chunk.min(chunks.len().saturating_sub(1)));
        Some(StudyView {
            step: f64::from(run.step),
            unit: run.unit as f64,
            units: run.units.len() as f64,
            unit_start: seconds(unit.start),
            unit_end: seconds(unit.end),
            blind_seconds: seconds(unit.blind - unit.start).floor(),
            first: unit.first as f64,
            last: unit.last as f64,
            revealed: run.revealed,
            hidden: run.hidden,
            slow: run.slow,
            slow_rate: store.slow_rate(),
            unit_seconds: store.unit_seconds() as f64,
            rating: run.rating,
            done: run.done,
            rated: run.rated.map_or(-1.0, |r| r as f64),
            last_unit: run.last_unit(),
            hard: run.hard_lines().len() as f64,
            shadow_lines: run.shadow_lines.len() as f64,
            shadow_at: run.shadow_at as f64,
            shadow_taken: run
                .shadow_lines
                .iter()
                .filter(|&&i| has_take(run.lines[i].0 / 1000))
                .count() as f64,
            chunk: run.chunk as f64,
            chunks: chunks.len() as f64,
            chunk_before: chunk.map(|c| c.before.clone()).unwrap_or_default(),
            chunk_text: chunk.map(|c| c.text.clone()).unwrap_or_default(),
            from_hard: run.shadow_line().is_some_and(|i| run.is_hard(i)),
        })
    }

    /// Whether the line at `position` is hard: 1 yes, 0 no, -1 no line of the
    /// unit there.
    pub fn hard_at(position: f64) -> f64 {
        let h = held();
        let Some(run) = &h.run else {
            return -1.0;
        };
        run.line_at(micros(position))
            .map_or(-1.0, |i| f64::from(u8::from(run.is_hard(i))))
    }

    /// The line `position` is in, counted from the unit's first (0), for
    /// "3/6 lines"; -1 outside a study.
    pub fn line_in_unit(position: f64) -> f64 {
        let h = held();
        let Some(run) = &h.run else {
            return -1.0;
        };
        let unit = run.current();
        let at = cue_at(&run.lines, micros(position) + EARLY * 2).unwrap_or(0);
        (at.clamp(unit.first, unit.last) - unit.first) as f64
    }

    /// Goes to `step` of the unit now.
    pub fn go_to(step: f64) -> StudyMove {
        with_run(|run, store| enter_step(run, store, (step as u8).min(STEPS - 1), true))
    }

    /// Goes on to the next step; after the last, the unit is done unrated.
    pub fn skip() -> StudyMove {
        with_run(|run, store| {
            if run.step + 1 < STEPS {
                enter_step(run, store, run.step + 1, true)
            } else {
                rate(run, store, -1.0)
            }
        })
    }

    /// The step's stretch again, or the line at `position` while reading.
    pub fn replay(position: f64) -> StudyMove {
        with_run(|run, store| match run.step {
            READ => step_to(&run.lines, micros(position), 0).map_or_else(StudyMove::default, |i| {
                go(Some(line_start(&run.lines[i])), true)
            }),
            SHADOW => play_chunk(run),
            step => enter_step(run, store, step, true),
        })
    }

    /// 盲听: shows the subtitles, for a stretch too hard to follow.
    pub fn reveal() {
        if let Some(run) = held().run.as_mut().filter(|r| r.step == BLIND) {
            run.revealed = true;
            run.hidden = false;
        }
    }

    /// Marks the line at `position` hard, or not.
    pub fn toggle_hard(position: f64) {
        if let Some(run) = held().run.as_mut()
            && let Some(line) = run.line_at(micros(position))
        {
            let hard = !run.is_hard(line);
            run.marked.insert(line, hard);
        }
    }

    /// 跟读: a longer part of the line, up to the whole of it.
    pub fn longer() -> StudyMove {
        with_run(|run, _| {
            if run.step != SHADOW {
                return StudyMove::default();
            }
            if run.chunk + 1 < run.chunks_now().len() {
                run.chunk += 1;
            }
            play_chunk(run)
        })
    }

    /// 跟读: the next hard line; after the last, 复听.
    pub fn next_line() -> StudyMove {
        with_run(|run, store| {
            if run.step != SHADOW {
                return StudyMove::default();
            }
            if run.shadow_at + 1 >= run.shadow_lines.len() {
                return enter_step(run, store, RELISTEN, true);
            }
            run.shadow_at += 1;
            run.chunk = 0;
            play_chunk(run)
        })
    }

    /// 复听: how much of the unit was understood, 30, 70 or 90 percent, or
    /// below 0 when skipped. The unit is done.
    pub fn rate(percent: f64) -> StudyMove {
        with_run(|run, store| rate(run, store, percent))
    }

    /// The next unit, from its first step.
    pub fn next_unit() -> StudyMove {
        with_run(|run, store| {
            if run.last_unit() {
                return StudyMove::default();
            }
            run.unit += 1;
            enter_step(run, store, BLIND, true)
        })
    }

    /// The length of a unit, 60 to 180 s; a study going on is cut anew and
    /// starts the unit the position is in.
    pub fn set_unit_length(seconds_long: f64, breaks: Vec<f64>, playing: bool) -> StudyMove {
        let mut store = Store::open();
        let length = (seconds_long.round() as i64).clamp(UNIT_LEAST, UNIT_MOST);
        store.doc.insert("unitSeconds".into(), json!(length));
        store.save();
        let mut h = held();
        let Some(old) = h.run.as_ref() else {
            return StudyMove::default();
        };
        let units = cut(&old.lines, &breaks, length);
        if units.is_empty() {
            return StudyMove::default();
        }
        let at = unit_at(&units, old.current().start);
        let mut run = Run::new(
            &old.video,
            &old.title,
            old.incognito,
            Arc::clone(&old.lines),
            units,
            at,
        );
        run.replays.clone_from(&old.replays);
        run.marked.clone_from(&old.marked);
        let go = enter_step(&mut run, &mut store, BLIND, playing);
        h.run = Some(run);
        go
    }

    /// The speed 跟读 plays at, 0.5 to 1.
    pub fn set_slow_rate(rate: f64) {
        let mut store = Store::open();
        store.doc.insert(
            "slowRate".into(),
            json!((rate.clamp(0.5, 1.0) * 100.0).round() / 100.0),
        );
        store.save();
    }

    /// Called with each position while playing: moves the study on as a
    /// step's stretch ends, and says what the player does then.
    pub fn tick(position: f64, rate: f64) -> Option<StudyMove> {
        let mut store = Store::open();
        let mut h = held();
        let run = h.run.as_mut()?;
        let event = run.observe(micros(position), rate)?;
        Some(match event {
            Event::Blind => enter_step(run, &mut store, READ, true),
            Event::Read => enter_step(run, &mut store, SHADOW, true),
            Event::Chunk => StudyMove {
                pause: true,
                ..StudyMove::default()
            },
            Event::Relisten => {
                run.rating = true;
                StudyMove {
                    pause: true,
                    ..StudyMove::default()
                }
            }
        })
    }
}

/// The unit is done, understood by `percent` (below 0 for skipped).
fn rate(run: &mut Run, store: &mut Store, percent: f64) -> StudyMove {
    run.rating = false;
    run.done = true;
    run.rated = (percent >= 0.0).then_some(percent.round() as i64);
    run.hidden = false;
    run.slow = false;
    save(store, run);
    StudyMove::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    fn talk(count: i64) -> Vec<Line> {
        (0..count)
            .map(|i| {
                let text = if (i + 1) % 3 == 0 {
                    "and so it ends."
                } else {
                    "some words go here"
                };
                Line(i * 4 * S, i * 4 * S + 4 * S - 200_000, text.to_owned())
            })
            .collect()
    }

    fn run_of(lines: &[Line]) -> Run {
        let units = study_flow::units(lines, Vec::new(), 120 * S);
        Run::new(
            "abcdefghijk",
            "A video",
            false,
            Arc::new(lines.to_vec()),
            units,
            0,
        )
    }

    #[test]
    fn lines_are_stepped_through_from_the_one_just_heard() {
        let lines = talk(10);
        assert_eq!(step_to(&lines, 5 * S, 0), Some(1));
        assert_eq!(step_to(&lines, 5 * S, 1), Some(2));
        assert_eq!(step_to(&lines, 5 * S, -1), Some(0));
        assert_eq!(step_to(&lines, 0, -1), Some(0));
        assert_eq!(step_to(&lines, 39 * S, 1), None);
        // A moment before a line's start counts as that line.
        assert_eq!(step_to(&lines, 8 * S - 100_000, 0), Some(2));
        assert_eq!(line_start(&lines[2]), 8 * S - EARLY);
    }

    #[test]
    fn the_blind_listening_ends_then_reading_pauses_after_the_unit() {
        let lines = talk(60);
        let mut run = run_of(&lines);
        run.enter(BLIND);
        run.seeked(None);
        let blind = run.current().blind;
        let mut event = None;
        let mut position = 0;
        while position < blind + S && event.is_none() {
            position += 250_000;
            event = run.observe(position, 1.0);
        }
        assert!(matches!(event, Some(Event::Blind)));
        run.enter(READ);
        assert!(!run.hidden);
        assert_eq!(
            run.stop_at(1.0),
            Some(pause_at(&lines[run.current().last], 1.0))
        );
    }

    #[test]
    fn a_line_played_again_twice_while_reading_is_hard() {
        let lines = talk(60);
        let mut run = run_of(&lines);
        run.enter(READ);
        run.last = Some(0);
        for _ in 0..2 {
            run.observe(6 * S, 1.0);
            run.observe(4 * S, 1.0);
        }
        assert_eq!(run.hard_lines(), vec![1]);
        run.enter(SHADOW);
        assert_eq!(run.shadow_lines, vec![1]);
        assert!(!run.chunks_now().is_empty());
        assert!(run.slow);
    }

    #[test]
    fn without_hard_lines_the_longest_is_shadowed() {
        let mut lines = talk(60);
        lines[2].2 = "the longest line of the whole part by far, yes.".into();
        let mut run = run_of(&lines);
        run.enter(SHADOW);
        assert_eq!(run.shadow_lines, vec![2]);
    }

    #[test]
    fn a_seek_the_flow_made_is_not_a_line_played_again() {
        let lines = talk(60);
        let mut run = run_of(&lines);
        run.enter(READ);
        run.last = Some(30 * S);
        run.seeked(Some(0));
        assert!(run.observe(20 * S, 1.0).is_none());
        assert!(run.replays.is_empty());
    }

    #[test]
    fn the_study_file_keeps_what_the_flutter_app_does() {
        let path = std::env::temp_dir().join(format!("study-test-{}.json", now_ms()));
        let mut store = Store {
            path: path.clone(),
            doc: Map::new(),
        };
        store.remember("abcdefghijk", 61_000, SHADOW, "A video");
        store.remember("abcdefghijk", 122_000, READ, "");
        store.save();
        let again = Store {
            path: path.clone(),
            doc: read_object(&path),
        };
        assert_eq!(again.of("abcdefghijk"), Some((122_000, READ)));
        assert_eq!(again.doc["videos"]["abcdefghijk"]["title"], "A video");
        assert_eq!(again.unit_seconds(), 120);
        let mut forgotten = again;
        forgotten.forget("abcdefghijk");
        assert!(forgotten.of("abcdefghijk").is_none());
        assert!(forgotten.doc["forgotten"]["abcdefghijk"].is_number());
        let _ = std::fs::remove_file(path);
    }
}
