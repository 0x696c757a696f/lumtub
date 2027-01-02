//! The learning pack (lib/learning/learning.dart): its settings in
//! `config/learning.json`, the licence and its activation on this device,
//! the free trial, and the offline dictionaries under `data/learn`
//! (downloaded from the `learning` release, checked against its signed
//! SHA256SUMS, read in place). Subtitle lines and word cards come from
//! [crate::learning_card]; the page asks `state` for what to show and
//! polls its `revision` for what changed.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::learning_japanese::JapaneseDictionary;
use crate::learning_license::{
    License, SUMS_SIGNATURE, SignedSums, device_id, device_label, hex, parse_time, receipt_day,
};
use crate::learning_store::{Book, Known, Learner, Schedule, now_ms, read_object, write_synced};
use crate::learning_text::{ChineseDictionary, LatinGuess, Token, WordLevels, level_scale};
use crate::wander::core;

/// Where the dictionary packs are published: a release of the app's own
/// repository that holds data only, never an app version.
pub(crate) const RELEASE: &str =
    "https://github.com/0x696c757a696f/lumtub/releases/download/learning";

/// Without the pack: the first [TRIAL_TOTAL] word cards free with
/// everything on, then this many a day with the pack's features off.
pub(crate) const TRIAL_PER_DAY: i64 = 3;
const TRIAL_TOTAL: i64 = 30;
/// Free word cards with everything on for someone a friend referred.
const TRIAL_REFERRED: i64 = 100;
/// How long a code works on a device the server could not be asked for.
const GRACE: i64 = 14 * 86_400;
/// How often the server is asked again whether a code is still good.
const RECHECK: i64 = 30 * 86_400;
/// Words cut kept, newest last (`Learning._wordsKept`).
const WORDS_KEPT: usize = 512;
/// Word forms looked up kept (`Learning._basesKept`).
const BASES_KEPT: usize = 8192;

/// The dictionaries the pack downloads, by language: the file published.
pub(crate) const PACKS: [(&str, &str); 11] = [
    ("zh", "zh-cedict.txt.gz"),
    ("en", "en-ecdict.sqlite.gz"),
    ("ja", "ja-jmdict.tsv.gz"),
    ("ko", "ko-wiktionary.sqlite.gz"),
    ("es", "es-wiktionary.sqlite.gz"),
    ("fr", "fr-wiktionary.sqlite.gz"),
    ("de", "de-wiktionary.sqlite.gz"),
    ("it", "it-wiktionary.sqlite.gz"),
    ("ru", "ru-wiktionary.sqlite.gz"),
    ("pt", "pt-wiktionary.sqlite.gz"),
    ("pl", "pl-wiktionary.sqlite.gz"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PackState {
    Missing,
    Downloading,
    /// On disk, read the first time subtitles in its language show up.
    Downloaded,
    Loading,
    Ready,
    Failed,
}

impl PackState {
    fn name(self) -> &'static str {
        match self {
            PackState::Missing => "missing",
            PackState::Downloading => "downloading",
            PackState::Downloaded => "downloaded",
            PackState::Loading => "loading",
            PackState::Ready => "ready",
            PackState::Failed => "failed",
        }
    }

    /// Being downloaded or read, which ends by itself and is followed
    /// until it does. A dictionary on disk waits for a line in its
    /// language, maybe for good: nothing is to follow.
    fn busy(self) -> bool {
        matches!(self, PackState::Downloading | PackState::Loading)
    }
}

/// A dictionary read, kept for lookups.
#[derive(Clone)]
pub(crate) enum Dictionary {
    Chinese(Arc<ChineseDictionary>),
    Japanese(Arc<JapaneseDictionary>),
    /// An SQLite file the core looks words up in.
    Lexicon,
}

pub(crate) struct Pack {
    pub state: PackState,
    pub progress: f64,
    pub error: String,
    pub dictionary: Option<Dictionary>,
}

/// Everything the pack keeps in memory.
pub(crate) struct State {
    pub started: bool,
    pub chinese_interface: bool,
    pub root: PathBuf,
    // The choices.
    pub show_pinyin: bool,
    pub show_romanization: bool,
    pub hover_pause: bool,
    pub word_states: bool,
    pub hard_words_only: bool,
    pub meanings: Option<String>,
    pub voice: String,
    pub voice_picked: bool,
    pub english_level: Option<i64>,
    pub my_levels: BTreeMap<String, i64>,
    // The licence.
    pub(crate) license: Option<License>,
    receipt: String,
    receipt_day: Option<i64>,
    entered: Option<i64>,
    blocked: bool,
    stop_reason: String,
    pub(crate) device: String,
    // The trial.
    trial_day: String,
    trial_taken: i64,
    trial_seen: String,
    trial_used: i64,
    trial_words: Vec<String>,
    last_trial_card: bool,
    looked_up: bool,
    guide_closed: bool,
    pub(crate) friend_referral: String,
    pub(crate) share_codes: Vec<String>,
    /// The devices the server last listed for a code, and how many it
    /// allows (`Learning.devices`, `maxDevices`).
    devices: Vec<DeviceRow>,
    max_devices: i64,
    /// The last refusal was for a refunded order (`Learning.lastRefunded`).
    pub(crate) last_refunded: bool,
    settings_changed: i64,
    /// The keys of learning.json this version does not know.
    extra: Map<String, Value>,
    // The dictionaries.
    pub packs: Vec<Pack>,
    pub levels: HashMap<String, WordLevels>,
    pub own_levels: HashMap<String, WordLevels>,
    pub segmenters: HashSet<String>,
    pub latin: LatinGuess,
    pub words: HashMap<String, Vec<Token>>,
    words_order: VecDeque<String>,
    pub bases: HashMap<String, Vec<String>>,
    // What the learner keeps.
    pub book: Book,
    pub known: Known,
    pub learner: Learner,
    pub schedule: Schedule,
    /// Goes up when what subtitle lines show changes.
    pub revision: f64,
}

impl Default for State {
    fn default() -> Self {
        State {
            started: false,
            chinese_interface: false,
            root: PathBuf::new(),
            show_pinyin: true,
            show_romanization: false,
            hover_pause: true,
            word_states: false,
            hard_words_only: false,
            meanings: None,
            voice: "edge".into(),
            voice_picked: false,
            english_level: Some(2),
            my_levels: BTreeMap::new(),
            license: None,
            receipt: String::new(),
            receipt_day: None,
            entered: None,
            blocked: false,
            stop_reason: String::new(),
            device: String::new(),
            trial_day: String::new(),
            trial_taken: 0,
            trial_seen: String::new(),
            trial_used: 0,
            trial_words: Vec::new(),
            last_trial_card: false,
            looked_up: false,
            guide_closed: false,
            friend_referral: String::new(),
            share_codes: Vec::new(),
            devices: Vec::new(),
            max_devices: 5,
            last_refunded: false,
            settings_changed: 0,
            extra: Map::new(),
            packs: PACKS
                .iter()
                .map(|_| Pack {
                    state: PackState::Missing,
                    progress: -1.0,
                    error: String::new(),
                    dictionary: None,
                })
                .collect(),
            levels: HashMap::new(),
            own_levels: HashMap::new(),
            segmenters: HashSet::new(),
            latin: LatinGuess::default(),
            words: HashMap::new(),
            words_order: VecDeque::new(),
            bases: HashMap::new(),
            book: Book::default(),
            known: Known::default(),
            learner: Learner::default(),
            schedule: Schedule::default(),
            revision: 0.0,
        }
    }
}

/// The keys of learning.json every device of the learner shares.
pub(crate) const SHARED: [&str; 11] = [
    "pinyin",
    "romanization",
    "hoverPause",
    "wordStates",
    "hardWordsOnly",
    "meanings",
    "voice",
    "voicePicked",
    "englishLevel",
    "levels",
    "license",
];

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

pub(crate) fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

pub(crate) fn pack_at(language: &str) -> Option<usize> {
    PACKS.iter().position(|p| p.0 == language)
}

/// The day today is in the computer's time zone, in days since 1970.
pub(crate) fn local_day() -> i64 {
    (now_ms() / 1000 + local_offset()).div_euclid(86_400)
}

/// [local_day] as `yyyy-mm-dd`.
pub(crate) fn today() -> String {
    let (y, m, d) = crate::downloads::civil(local_day());
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
// A C long, 32 bits on armeabi-v7a.
#[allow(
    clippy::useless_conversion,
    reason = "tm_gmtoff is i32 on 32-bit Android"
)]
pub(crate) fn local_offset() -> i64 {
    // SAFETY: `tm` is written by `localtime_r` for a valid time, and read
    // only after it succeeds.
    unsafe {
        let now: libc::time_t = (now_ms() / 1000) as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return 0;
        }
        i64::from(tm.tm_gmtoff)
    }
}

#[cfg(windows)]
pub(crate) fn local_offset() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    // SAFETY: The structure is written by the call.
    unsafe {
        let mut zone: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let id = GetTimeZoneInformation(&mut zone);
        let bias = zone.Bias
            + if id == 2 {
                zone.DaylightBias
            } else {
                zone.StandardBias
            };
        -i64::from(bias) * 60
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
)))]
pub(crate) fn local_offset() -> i64 {
    0
}

impl State {
    fn settings_file(&self) -> PathBuf {
        self.root.join("config").join("learning.json")
    }

    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    /// The saved ja and zh indexes, apart from everything else so that no
    /// other cleanup trips over a file that is mapped.
    fn index_folder(&self) -> PathBuf {
        self.root.join("cache").join("learn-index")
    }

    pub fn folder_of(&self, language: &str) -> PathBuf {
        self.data().join("learn").join(language)
    }

    pub fn file_of(&self, at: usize) -> PathBuf {
        let (language, file) = PACKS[at];
        self.folder_of(language).join(
            file.strip_suffix(".gz")
                .filter(|_| file.ends_with(".sqlite.gz"))
                .unwrap_or(file),
        )
    }

    pub fn licensed(&self) -> bool {
        self.license.is_some()
            && !self.blocked
            && (self.receipt_day.is_some()
                || self.entered.is_some_and(|e| now_ms() / 1000 - e < GRACE))
    }

    pub fn license_stopped(&self) -> bool {
        self.license.is_some() && !self.licensed()
    }

    fn trial_free(&self) -> i64 {
        if self.friend_referral.is_empty() {
            TRIAL_TOTAL
        } else {
            TRIAL_REFERRED
        }
    }

    pub fn trial_total_left(&self) -> i64 {
        (self.trial_free() - self.trial_taken).clamp(0, self.trial_free())
    }

    /// The pack's features are on: bought, or in the free trial.
    pub fn unlocked(&self) -> bool {
        self.licensed() || self.trial_total_left() > 0 || self.last_trial_card
    }

    /// Moves the trial's clock on to the server's `day`.
    fn see_day(&mut self, day: String) {
        if !self.licensed() && day > self.trial_seen {
            self.trial_seen = day;
            self.save();
        }
    }

    fn trial_today(&self) -> String {
        let today = today();
        if today >= self.trial_seen {
            today
        } else {
            self.trial_seen.clone()
        }
    }

    pub fn trial_left(&self) -> i64 {
        if self.licensed() || self.trial_day != self.trial_today() {
            TRIAL_PER_DAY
        } else {
            (TRIAL_PER_DAY - self.trial_used).clamp(0, TRIAL_PER_DAY)
        }
    }

    /// Counts one word card; false when the free ones are used up. A word
    /// already looked up today is free.
    pub fn take_lookup(&mut self, word: &str) -> bool {
        if !self.looked_up {
            self.looked_up = true;
            if self.licensed() {
                self.save();
                self.changed();
            }
        }
        if self.licensed() {
            return true;
        }
        let day = today();
        if day > self.trial_seen {
            self.trial_seen = day;
        }
        let today = self.trial_today();
        if self.trial_day != today {
            self.trial_day = today;
            self.trial_used = 0;
            self.trial_words.clear();
        }
        if self.trial_words.iter().any(|w| w == word) {
            return true;
        }
        if self.trial_total_left() > 0 {
            self.trial_taken += 1;
            self.last_trial_card = self.trial_total_left() == 0;
        } else if self.trial_used >= TRIAL_PER_DAY {
            return false;
        } else {
            self.trial_used += 1;
        }
        self.trial_words.push(word.to_owned());
        self.save();
        self.changed();
        true
    }

    /// Called when a word card closes; true when it was the trial's last.
    pub fn close_trial_card(&mut self) -> bool {
        if !self.last_trial_card {
            return false;
        }
        self.last_trial_card = false;
        self.changed();
        true
    }

    /// Something that changes what subtitle lines show happened.
    pub fn changed(&mut self) {
        self.words.clear();
        self.words_order.clear();
        self.bases.clear();
        self.revision += 1.0;
    }

    pub fn keep_words(&mut self, text: &str, tokens: Vec<Token>) {
        if self.words.len() >= WORDS_KEPT
            && let Some(oldest) = self.words_order.pop_front()
        {
            self.words.remove(&oldest);
        }
        self.words_order.push_back(text.to_owned());
        self.words.insert(text.to_owned(), tokens);
    }

    pub fn keep_bases(&mut self, key: String, bases: Vec<String>) {
        if self.bases.len() >= BASES_KEPT {
            self.bases.clear();
        }
        self.bases.insert(key, bases);
    }

    fn shared(&self) -> Map<String, Value> {
        let mut shared = Map::new();
        shared.insert("pinyin".into(), self.show_pinyin.into());
        shared.insert("romanization".into(), self.show_romanization.into());
        shared.insert("hoverPause".into(), self.hover_pause.into());
        shared.insert("wordStates".into(), self.word_states.into());
        shared.insert("hardWordsOnly".into(), self.hard_words_only.into());
        shared.insert(
            "meanings".into(),
            self.meanings.clone().unwrap_or_default().into(),
        );
        shared.insert("voice".into(), self.voice.clone().into());
        shared.insert("voicePicked".into(), self.voice_picked.into());
        shared.insert(
            "englishLevel".into(),
            self.english_level.unwrap_or(-1).into(),
        );
        shared.insert("levels".into(), json!(self.my_levels));
        shared.insert(
            "license".into(),
            self.license.as_ref().map_or("", |l| l.code.as_str()).into(),
        );
        shared
    }

    /// Writes learning.json: the keys this version knows over any it does not.
    pub fn save(&mut self) {
        let before = self.shared();
        let was: Map<String, Value> = self.extra.clone();
        let changed = SHARED.iter().any(|k| was.get(*k) != before.get(*k));
        if changed {
            self.settings_changed = now_ms();
        }
        let mut doc = self.extra.clone();
        for (key, value) in before {
            doc.insert(key, value);
        }
        let own = [
            ("activation", json!(self.receipt)),
            (
                "entered",
                json!(
                    self.entered
                        .map_or(String::new(), |e| crate::learning_store::iso_of(e * 1000))
                ),
            ),
            ("blocked", json!(self.blocked)),
            ("stopped", json!(self.stop_reason)),
            (
                "trial",
                json!({"taken": self.trial_taken, "seen": self.trial_seen, "day": self.trial_day,
                    "used": self.trial_used, "words": self.trial_words}),
            ),
            ("lookedUp", json!(self.looked_up)),
            ("guideClosed", json!(self.guide_closed)),
            ("friendReferral", json!(self.friend_referral)),
            ("shareCodes", json!(self.share_codes)),
            ("settingsChanged", json!(self.settings_changed)),
        ];
        for (key, value) in own {
            doc.insert(key.into(), value);
        }
        self.extra = doc.clone();
        if let Err(e) = write_synced(&self.settings_file(), &Value::Object(doc).to_string()) {
            crate::app_error!("Could not save the learning settings: {e}");
        }
    }

    pub(crate) fn read_settings(&mut self) {
        let json = read_object(&self.settings_file());
        // Nothing kept yet: the defaults hold, the English level's too.
        if json.is_empty() {
            self.keep_baseline();
            return;
        }
        self.apply_shared(&json);
        self.settings_changed = json
            .get("settingsChanged")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let text = |name: &str| {
            json.get(name)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        if let Some(license) = License::parse(&text("license")) {
            self.license = Some(license);
        }
        self.receipt = text("activation");
        self.entered = parse_time(&text("entered"));
        self.blocked = json.get("blocked") == Some(&Value::Bool(true));
        self.stop_reason = text("stopped");
        self.looked_up = json.get("lookedUp") == Some(&Value::Bool(true));
        self.guide_closed = json.get("guideClosed") == Some(&Value::Bool(true));
        let friend = text("friendReferral");
        if is_referral_code(&friend) {
            self.friend_referral = friend;
        }
        if let Some(Value::Array(share)) = json.get("shareCodes") {
            self.share_codes = share
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(Value::Object(trial)) = json.get("trial") {
            let t = |name: &str| {
                trial
                    .get(name)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            let n = |name: &str| trial.get(name).and_then(Value::as_i64).unwrap_or(0);
            self.trial_day = t("day");
            self.trial_taken = n("taken");
            self.trial_seen = if trial.contains_key("seen") {
                t("seen")
            } else {
                t("day")
            };
            self.trial_used = n("used");
            if let Some(Value::Array(words)) = trial.get("words") {
                self.trial_words = words
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
            }
        }
        self.extra = json;
        self.keep_baseline();
    }

    /// The choices as read are no change: only a later one is stamped, so
    /// that a new device's defaults never win over another's choices.
    fn keep_baseline(&mut self) {
        let shared = self.shared();
        self.extra.extend(shared);
    }

    /// The choices every device of the learner shares.
    fn apply_shared(&mut self, json: &Map<String, Value>) {
        self.show_pinyin = json.get("pinyin") != Some(&Value::Bool(false));
        self.show_romanization = json.get("romanization") == Some(&Value::Bool(true));
        self.hover_pause = json.get("hoverPause") != Some(&Value::Bool(false));
        self.word_states = json.get("wordStates") == Some(&Value::Bool(true));
        self.hard_words_only = json.get("hardWordsOnly") == Some(&Value::Bool(true));
        self.meanings = json
            .get("meanings")
            .and_then(Value::as_str)
            .filter(|m| matches!(*m, "chineseFirst" | "chinese" | "english"))
            .map(str::to_owned);
        self.voice_picked = json.get("voicePicked") == Some(&Value::Bool(true));
        // Lumtub's server is now only what Edge's voices fall back on.
        if self.voice_picked {
            self.voice = json
                .get("voice")
                .and_then(Value::as_str)
                .filter(|v| matches!(*v, "edge" | "system" | "azure" | "google"))
                .unwrap_or("edge")
                .to_owned();
        }
        self.english_level = json
            .get("englishLevel")
            .and_then(Value::as_i64)
            .filter(|l| (0..7).contains(l));
        self.my_levels.clear();
        if let Some(Value::Object(levels)) = json.get("levels") {
            for (language, value) in levels {
                let top = level_scale(language).map(|s| s.0.len() as i64);
                if let (Some(top), Some(level)) = (top, value.as_i64())
                    && (1..=top).contains(&level)
                {
                    self.my_levels.insert(language.clone(), level);
                }
            }
        }
    }

    /// The learner's level in `language`: for English an index into the
    /// English levels, otherwise 1 to the scale's top.
    pub fn level_in(&self, language: &str) -> Option<i64> {
        if language == "en" {
            self.english_level
        } else {
            self.my_levels.get(language).copied()
        }
    }

    pub fn meanings(&self) -> &str {
        self.meanings
            .as_deref()
            .unwrap_or(if self.chinese_interface {
                "chineseFirst"
            } else {
                "english"
            })
    }

    /// Reads the dictionary `at`, which is on disk, on a thread of its own.
    pub fn start_load(&mut self, at: usize) {
        if self.packs[at].state != PackState::Downloaded {
            return;
        }
        self.packs[at].state = PackState::Loading;
        self.revision += 1.0;
        std::thread::spawn(move || load(at));
    }

    /// Whether `language`'s dictionary is on disk, read or not; reading it
    /// starts now when it has not been read.
    pub fn on_disk(&mut self, language: &str) -> bool {
        let Some(at) = pack_at(language) else {
            return false;
        };
        let state = self.packs[at].state;
        if state == PackState::Downloaded {
            self.start_load(at);
        }
        matches!(
            state,
            PackState::Downloaded | PackState::Loading | PackState::Ready
        )
    }

    pub fn any_dictionary(&self) -> bool {
        self.packs.iter().any(|p| {
            matches!(
                p.state,
                PackState::Downloaded | PackState::Loading | PackState::Ready
            )
        })
    }

    pub fn dictionary(&self, language: &str) -> Option<Dictionary> {
        self.packs[pack_at(language)?].dictionary.clone()
    }

    pub fn chinese(&self) -> Option<Arc<ChineseDictionary>> {
        match self.dictionary("zh")? {
            Dictionary::Chinese(d) => Some(d),
            _ => None,
        }
    }

    pub fn japanese(&self) -> Option<Arc<JapaneseDictionary>> {
        match self.dictionary("ja")? {
            Dictionary::Japanese(d) => Some(d),
            _ => None,
        }
    }

    /// Whether the SQLite dictionary for `language` is open in the core.
    pub fn lexicon(&self, language: &str) -> bool {
        matches!(self.dictionary(language), Some(Dictionary::Lexicon))
    }

    fn own_levels_file(&self, language: &str) -> PathBuf {
        self.folder_of(language).join("levels-mine.tsv")
    }

    fn open_own_levels(&mut self) {
        for (language, _) in PACKS {
            if level_scale(language).is_none() {
                continue;
            }
            if let Ok(text) = std::fs::read(self.own_levels_file(language)) {
                self.own_levels.insert(
                    language.to_owned(),
                    WordLevels::parse(&String::from_utf8_lossy(&text)),
                );
            }
        }
    }
}

/// Six letters and digits that cannot be mistaken for each other.
fn is_referral_code(code: &str) -> bool {
    code.chars().count() == 6
        && code
            .chars()
            .all(|c| "23456789ABCDEFGHJKLMNPQRSTUVWXYZ".contains(c))
}

/// Reads `at`'s dictionary on another thread, once.
pub(crate) fn load_in_background(at: usize) {
    state().start_load(at);
}

/// Reads `at`'s dictionary, which is on disk, and opens what goes with it.
fn load(at: usize) {
    let (language, file, indexes) = {
        let s = state();
        (PACKS[at].0, s.file_of(at), s.index_folder())
    };
    let sqlite = PACKS[at].1.ends_with(".sqlite.gz");
    let opened: Result<Dictionary, String> = if sqlite {
        let answer = core(
            lumtub_learning::lexicon::lumtub_lexicon_open,
            &json!({"language": language, "path": file.to_string_lossy()}),
        );
        match answer.get("error").and_then(Value::as_str) {
            Some(error) => Err(error.to_owned()),
            None => Ok(Dictionary::Lexicon),
        }
    } else {
        read_text(language, &file, &indexes)
    };
    let mut s = state();
    match opened {
        Ok(dictionary) => {
            s.packs[at].dictionary = Some(dictionary);
            s.packs[at].state = PackState::Ready;
            crate::learning_card::forget_found();
            s.changed();
            drop(s);
            open_segmenter(at);
            open_levels(at);
        }
        Err(error) => {
            crate::app_error!("Could not read the {language} dictionary: {error}");
            // An update that does not open: back to the version before it.
            let previous = PathBuf::from(format!("{}.prev", file.display()));
            if previous.exists() {
                let _ = std::fs::remove_file(format!("{}.sha256", file.display()));
                if std::fs::rename(&previous, &file).is_ok() {
                    crate::app_warn!("Went back to the previous {language} dictionary");
                    s.packs[at].state = PackState::Downloaded;
                    drop(s);
                    load_in_background(at);
                    return;
                }
            }
            s.packs[at].error = error;
            s.packs[at].state = PackState::Failed;
            s.changed();
        }
    }
}

/// A text dictionary (ja, zh). Its index is built once, saved in `indexes`
/// and from then on read in place through a file map, which the system pages
/// in as words are looked up instead of the app holding 15 to 30 MB of it.
/// One that is missing, damaged or of an older layout is built again; when
/// it cannot be saved it stays in memory.
fn read_text(language: &str, file: &Path, indexes: &Path) -> Result<Dictionary, String> {
    use std::io::Read;
    let about = std::fs::metadata(file).map_err(|e| e.to_string())?;
    let modified = about
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    let stamp = ((about.len() & 0xff_ffff) << 40) | (modified & 0xff_ffff_ffff);
    let index = indexes.join(format!("{language}-{stamp:016x}.index"));
    if let Some(dictionary) = map_index(language, &index, stamp) {
        return Ok(dictionary);
    }
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(std::fs::File::open(file).map_err(|e| e.to_string())?)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let built = match language {
        "zh" => Dictionary::Chinese(Arc::new(ChineseDictionary::build(bytes, stamp))),
        _ => Dictionary::Japanese(Arc::new(JapaneseDictionary::build(bytes, stamp))),
    };
    let saved = match &built {
        Dictionary::Chinese(d) => d.saved(),
        Dictionary::Japanese(d) => d.saved(),
        Dictionary::Lexicon => return Ok(built),
    };
    if let Err(e) = lumtub_platform::atomic::write_atomic(&index, saved, None) {
        crate::app_warn!("Could not save the {language} index: {e}");
        return Ok(built);
    }
    drop_indexes(indexes, language, Some(&index));
    Ok(map_index(language, &index, stamp).unwrap_or(built))
}

/// The saved index at `index`, when it is one of the source `stamp` names.
fn map_index(language: &str, index: &Path, stamp: u64) -> Option<Dictionary> {
    // SAFETY: an index is never changed once it has its name: it is written
    // beside it and renamed.
    let map = unsafe { lumtub_learning::mapped::map(index) }?;
    match language {
        "zh" => {
            ChineseDictionary::view(Box::new(map), stamp).map(|d| Dictionary::Chinese(Arc::new(d)))
        }
        _ => JapaneseDictionary::view(Box::new(map), stamp)
            .map(|d| Dictionary::Japanese(Arc::new(d))),
    }
}

/// Deletes `language`'s saved indexes but `keep`. One still mapped cannot be
/// deleted on Windows; it goes the next time.
fn drop_indexes(indexes: &Path, language: &str, keep: Option<&Path>) {
    let prefix = format!("{language}-");
    let Ok(entries) = std::fs::read_dir(indexes) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with(&prefix) && Some(path.as_path()) != keep
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The Lindera dictionary the core cuts a language's lines with, kept
/// beside its dictionary and downloaded after it.
fn segmenter_of(language: &str) -> Option<String> {
    matches!(language, "ja" | "ko" | "zh").then(|| format!("{language}-segmenter.zip"))
}

/// Whether pack `at`'s broken segmenter has not been fetched again yet.
fn first_refetch(at: usize) -> bool {
    static REFETCHED: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());
    let mut refetched = REFETCHED.lock().expect("lock poisoned by a panic");
    refetched.insert(at)
}

fn open_segmenter(at: usize) {
    let language = PACKS[at].0;
    let Some(name) = segmenter_of(language) else {
        return;
    };
    let folder = state().folder_of(language).join("segmenter");
    if state().segmenters.contains(language) {
        return;
    }
    if folder.join("metadata.json").exists() {
        let answer = core(
            lumtub_learning::words::lumtub_words_open,
            &json!({"language": language, "path": folder.to_string_lossy()}),
        );
        if answer.get("error").is_none() {
            let mut s = state();
            s.segmenters.insert(language.to_owned());
            s.changed();
            return;
        }
        crate::app_warn!("Could not open the {language} segmenter: {answer}");
        // One that will not open is fetched again only once a run.
        if !first_refetch(at) {
            return;
        }
    }
    http::runtime().spawn(async move {
        if let Err(e) = download_segmenter(at, &name).await {
            crate::app_warn!("Could not download the {language} segmenter: {e}");
        }
    });
}

async fn download_segmenter(at: usize, name: &str) -> Result<(), String> {
    let language = PACKS[at].0;
    let folder = state().folder_of(language).join("segmenter");
    let Some(expected) = signed_sums().await?.of(name) else {
        // Not published yet: the dictionary cuts lines itself meanwhile.
        return Ok(());
    };
    let archive = folder.with_extension("zip");
    let unpacked = folder.with_extension("new");
    let result = async {
        std::fs::create_dir_all(folder.parent().unwrap_or(&folder)).map_err(|e| e.to_string())?;
        fetch_to(&format!("{RELEASE}/{name}"), &archive, &expected, None).await?;
        let _ = std::fs::remove_dir_all(&unpacked);
        crate::zip::extract(&archive, &unpacked, crate::zip::Budget::LARGE)?;
        core(
            lumtub_learning::words::lumtub_words_close,
            &json!({"language": language}),
        );
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::rename(&unpacked, &folder).map_err(|e| e.to_string())
    }
    .await;
    let _ = std::fs::remove_file(&archive);
    let _ = std::fs::remove_dir_all(&unpacked);
    result?;
    open_segmenter(at);
    Ok(())
}

/// The word levels read beside a dictionary (English has its own in the
/// dictionary), fetched first when they are not there.
fn open_levels(at: usize) {
    let language = PACKS[at].0;
    if language == "en" || state().levels.contains_key(language) {
        return;
    }
    let file = state().folder_of(language).join("levels.tsv.gz");
    http::runtime().spawn(async move {
        if !file.exists()
            && let Err(e) = download_levels(language, &file).await
        {
            crate::app_warn!("Could not download the {language} word levels: {e}");
            return;
        }
        let read = (|| {
            use std::io::Read;
            let mut text = String::new();
            flate2::read::GzDecoder::new(std::fs::File::open(&file).ok()?)
                .read_to_string(&mut text)
                .ok()?;
            Some(WordLevels::parse(&text))
        })();
        let mut s = state();
        if let (
            Some(levels),
            Some(Dictionary::Lexicon | Dictionary::Chinese(_) | Dictionary::Japanese(_)),
        ) = (read, s.dictionary(language))
        {
            s.levels.insert(language.to_owned(), levels);
            s.changed();
        }
    });
}

async fn download_levels(language: &str, file: &std::path::Path) -> Result<(), String> {
    let name = format!("{language}-levels.tsv.gz");
    let Some(expected) = signed_sums().await?.of(&name) else {
        return Err("not published yet".into());
    };
    std::fs::create_dir_all(file.parent().unwrap_or(file)).map_err(|e| e.to_string())?;
    fetch_to(&format!("{RELEASE}/{name}"), file, &expected, Some(8 << 20)).await
}

static SUMS: Mutex<Option<(Instant, Arc<SignedSums>)>> = Mutex::new(None);

/// The published SHA256SUMS, checked against its signature. Kept for a few
/// minutes, as one dictionary's download asks for it several times.
/// The local day of an HTTP `Date`, such as `Tue, 15 Nov 1994 08:12:31 GMT`,
/// `offset` seconds east of Greenwich.
fn http_day(date: &str, offset: i64) -> Option<String> {
    let mut parts = date.split_whitespace().skip(1);
    let day: u32 = parts.next()?.parse().ok()?;
    let month = parts.next()?;
    let year: u32 = parts.next()?.parse().ok()?;
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| *m == month)?
        + 1;
    let time = parts.next()?;
    let at = parse_time(&format!("{year:04}-{month:02}-{day:02}T{time}"))?;
    let (year, month, day) = crate::downloads::civil((at + offset).div_euclid(86_400));
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

pub(crate) async fn signed_sums() -> Result<Arc<SignedSums>, String> {
    if let Some((at, sums)) = SUMS.lock().expect("lock poisoned by a panic").as_ref()
        && at.elapsed() < Duration::from_secs(300)
    {
        return Ok(sums.clone());
    }
    let client = http::client();
    let get = |name: &'static str| {
        let request = client
            .get(format!("{RELEASE}/{name}"))
            .timeout(Duration::from_secs(30));
        async move {
            let response = request.send().await.map_err(|e| e.to_string())?;
            if !response.status().is_success() {
                return Err(format!("{name} HTTP {}", response.status().as_u16()));
            }
            let date = response.headers().get(reqwest::header::DATE);
            if let Some(day) = date.and_then(|d| http_day(d.to_str().ok()?, local_offset())) {
                state().see_day(day);
            }
            http::read_capped(response)
                .await
                .ok_or_else(|| "too big".to_owned())
        }
    };
    let sums = get("SHA256SUMS").await?;
    let signature = String::from_utf8_lossy(&get(SUMS_SIGNATURE).await?).into_owned();
    let signed = SignedSums::verify(&sums, &signature)
        .ok_or("The dictionary list is not signed by Lumtub")?;
    let signed = Arc::new(signed);
    *SUMS.lock().expect("lock poisoned by a panic") = Some((Instant::now(), signed.clone()));
    Ok(signed)
}

/// Downloads `url` into `file`, checked against `sha256`; progress (0 to
/// 1) goes to `pack` when given a pack's index through `progress`.
pub(crate) async fn fetch_to(
    url: &str,
    file: &std::path::Path,
    sha256: &str,
    limit: Option<usize>,
) -> Result<(), String> {
    fetch_progress(url, file, sha256, limit, |_| {}).await
}

async fn fetch_progress(
    url: &str,
    file: &std::path::Path,
    sha256: &str,
    limit: Option<usize>,
    progress: impl Fn(f64),
) -> Result<(), String> {
    use std::io::Write;
    let mut response = http::client()
        .get(url)
        .timeout(Duration::from_secs(3600))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Download HTTP {}", response.status().as_u16()));
    }
    let total = response.content_length().unwrap_or(0);
    let part = PathBuf::from(format!("{}.part", file.display()));
    let result = async {
        let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut received = 0u64;
        let mut percent = -1i64;
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(60), response.chunk())
            .await
            .map_err(|_| "the download stalled".to_owned())?
            .map_err(|e| e.to_string())?
        {
            received += chunk.len() as u64;
            if limit.is_some_and(|l| received as usize > l) {
                return Err("The download is too big".to_owned());
            }
            hasher.update(&chunk);
            out.write_all(&chunk).map_err(|e| e.to_string())?;
            if let Some(now) = (received * 100).checked_div(total).map(|n| n as i64) {
                // Once a percent, not once a network chunk.
                if now != percent {
                    percent = now;
                    progress(received as f64 / total as f64);
                }
            }
        }
        drop(out);
        if hex(&hasher.finalize()) != sha256 {
            return Err("The download is damaged; try again".to_owned());
        }
        std::fs::rename(&part, file).map_err(|e| e.to_string())
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Downloads `language`'s dictionary, checks it against the published sum
/// and reads it. `quiet`, for an update of one on disk, keeps the old one
/// in use until the new one is in place.
async fn download_pack(at: usize, quiet: bool) -> Result<(), String> {
    let (language, name) = PACKS[at];
    let (file, unlocked) = {
        let mut s = state();
        if s.packs[at].state == PackState::Downloading {
            return Ok(());
        }
        let unlocked = s.unlocked();
        if unlocked && !quiet {
            s.packs[at].state = PackState::Downloading;
            s.packs[at].progress = -1.0;
            s.packs[at].error.clear();
            s.revision += 1.0;
        }
        (s.file_of(at), unlocked)
    };
    if !unlocked {
        return Ok(());
    }
    let was_read = state().packs[at].dictionary.is_some();
    let sqlite = name.ends_with(".sqlite.gz");
    let part = PathBuf::from(format!("{}.dl", file.display()));
    let result: Result<(), String> = async {
        let expected = signed_sums()
            .await?
            .of(name)
            .ok_or("The dictionary is not listed in SHA256SUMS")?;
        std::fs::create_dir_all(file.parent().unwrap_or(&file)).map_err(|e| e.to_string())?;
        fetch_progress(&format!("{RELEASE}/{name}"), &part, &expected, None, |p| {
            if !quiet {
                state().packs[at].progress = p;
            }
        })
        .await?;
        // Unpacked beside the old one while that is still in use: a large
        // dictionary takes a while, and this may fail.
        let ready = if sqlite {
            let unpacked = PathBuf::from(format!("{}.new", file.display()));
            let (from, to) = (part.clone(), unpacked.clone());
            let written = http::runtime()
                .spawn_blocking(move || unpack(&from, &to))
                .await
                .map_err(|e| e.to_string())
                .and_then(|written| written);
            let _ = std::fs::remove_file(&part);
            if let Err(error) = written {
                let _ = std::fs::remove_file(&unpacked);
                return Err(error);
            }
            unpacked
        } else {
            part.clone()
        };
        let mut s = state();
        // The open copy is let go first so it can be replaced.
        s.packs[at].dictionary = None;
        s.levels.remove(language);
        if sqlite {
            core(
                lumtub_learning::lexicon::lumtub_lexicon_close,
                &json!({"language": language}),
            );
        }
        if segmenter_of(language).is_some() {
            core(
                lumtub_learning::words::lumtub_words_close,
                &json!({"language": language}),
            );
            s.segmenters.remove(language);
        }
        let indexes = s.index_folder();
        drop(s);
        drop_indexes(&indexes, language, None);
        let previous = PathBuf::from(format!("{}.prev", file.display()));
        if file.exists() {
            let _ = std::fs::rename(&file, &previous);
        }
        if let Err(e) = std::fs::rename(&ready, &file) {
            let _ = std::fs::rename(&previous, &file);
            return Err(e.to_string());
        }
        let _ = std::fs::write(format!("{}.sha256", file.display()), expected);
        Ok(())
    }
    .await;
    match result {
        Ok(()) => {
            let mut s = state();
            if quiet && !was_read {
                s.packs[at].state = PackState::Downloaded;
                s.revision += 1.0;
            } else {
                s.packs[at].state = PackState::Downloaded;
                s.packs[at].progress = -1.0;
                drop(s);
                load_in_background(at);
            }
            Ok(())
        }
        Err(error) => {
            crate::app_error!("Could not download the {language} dictionary: {error}");
            let error = crate::failures::fetched(&error);
            let _ = std::fs::remove_file(&part);
            let mut s = state();
            if !quiet {
                s.packs[at].error = error.clone();
                s.packs[at].state = PackState::Failed;
            } else if s.packs[at].state == PackState::Ready && s.packs[at].dictionary.is_none() {
                // Let go for a new one that did not get into place: the old
                // one is read again when a line next needs it.
                s.packs[at].state = PackState::Downloaded;
            }
            s.revision += 1.0;
            Err(error)
        }
    }
}

/// Unpacked once, then looked up in place.
fn unpack(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let from = std::fs::File::open(from).map_err(|e| e.to_string())?;
    std::io::copy(&mut flate2::read::GzDecoder::new(from), &mut out).map_err(|e| e.to_string())?;
    out.sync_all().map_err(|e| e.to_string())
}

/// Downloads again, in the background, each dictionary on disk whose
/// published file has changed since (one at a time, a little after start).
async fn update_all() {
    // Started at launch and again when a code is entered: one at a time.
    static UPDATING: AtomicBool = AtomicBool::new(false);
    if UPDATING.swap(true, Ordering::AcqRel) {
        return;
    }
    update_packs().await;
    UPDATING.store(false, Ordering::Release);
}

async fn update_packs() {
    tokio::time::sleep(Duration::from_secs(20)).await;
    let sums = match signed_sums().await {
        Ok(sums) => sums,
        Err(e) => {
            crate::app_warn!("Could not check for dictionary updates: {e}");
            return;
        }
    };
    for (at, (language, name)) in PACKS.iter().enumerate() {
        let file = state().file_of(at);
        let Some(expected) = sums.of(name) else {
            continue;
        };
        // No sum beside it (rolled back, or copied in): not the published one.
        let have =
            std::fs::read_to_string(format!("{}.sha256", file.display())).unwrap_or_default();
        if !file.exists() || have.trim() == expected || !state().unlocked() {
            continue;
        }
        if state().packs[at].state == PackState::Downloading {
            continue;
        }
        if crate::ahead::metered() {
            return;
        }
        crate::app_info!("A newer {} dictionary is out; updating it", language);
        let _ = download_pack(at, true).await;
    }
}

/// What the license server said about a code on this device.
pub(crate) enum Activation {
    Ok(String),
    Revoked,
    Devices,
    Offline,
}

/// The license server's address, published on the `learning` release so
/// it can move without an app update.
pub(crate) async fn server() -> Option<String> {
    let answer = http::client()
        .get(format!("{RELEASE}/license-server.txt"))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .ok()?;
    let text = if answer.status().is_success() {
        http::read_text(answer).await?
    } else {
        return None;
    };
    let url = reqwest::Url::parse(text.trim()).ok()?;
    (url.scheme() == "https").then(|| url.to_string())
}

/// Keeps the list of devices and the most the server allows, when an
/// answer has them (`Learning._takeDevices`).
pub(crate) fn take_devices(answer: &Value) {
    let mut s = state();
    if let Some(list) = answer.get("devices").and_then(Value::as_array) {
        let text = |d: &Value, name: &str| match &d[name] {
            Value::Null => String::new(),
            Value::String(t) => t.clone(),
            other => other.to_string(),
        };
        s.devices = list
            .iter()
            .filter(|d| d.is_object())
            .map(|d| DeviceRow {
                here: false,
                id: text(d, "id"),
                label: text(d, "label"),
                seen: text(d, "seen"),
            })
            .collect();
    }
    if let Some(max) = answer.get("max").and_then(Value::as_i64) {
        s.max_devices = max;
    }
}

/// Asks the server to count this device for `license`; the receipt when
/// it does.
pub(crate) async fn activate(license: &License) -> Activation {
    let device = state().device.clone();
    let Some(server) = server().await else {
        return Activation::Offline;
    };
    let ask = json!({"code": license.code, "device": device, "label": device_label()});
    let response = http::client()
        .post(format!("{}/activate", server.trim_end_matches('/')))
        .header("content-type", "application/json")
        .body(ask.to_string())
        .timeout(Duration::from_secs(20))
        .send()
        .await;
    let Ok(response) = response else {
        return Activation::Offline;
    };
    let status = response.status().as_u16();
    let answer: Value = response
        .text()
        .await
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    take_devices(&answer);
    if status == 403 && answer.get("error").and_then(Value::as_str) == Some("revoked") {
        state().last_refunded = answer.get("reason").and_then(Value::as_str) == Some("refunded");
        return Activation::Revoked;
    }
    if status == 409 {
        return Activation::Devices;
    }
    // receipt2 is Ed448; `receipt` (Ed25519) is for older versions.
    let Some(receipt) = answer.get("receipt2").and_then(Value::as_str) else {
        return Activation::Offline;
    };
    if status != 200 || receipt_day(receipt, &license.id(), &device, false).is_none() {
        return Activation::Offline;
    }
    Activation::Ok(receipt.to_owned())
}

/// Asks the server again whether the kept code is still good here. Out of
/// reach changes nothing; revoked, or this device taken off a full code,
/// stops it here.
pub(crate) async fn check_in() {
    let Some(license) = state().license.clone() else {
        return;
    };
    let answer = activate(&license).await;
    let mut s = state();
    if s.license.as_ref() != Some(&license) {
        return;
    }
    let was = s.licensed();
    match answer {
        Activation::Ok(receipt) => {
            s.receipt_day = receipt_day(&receipt, &license.id(), &s.device, false);
            s.receipt = receipt;
            s.entered = None;
            s.blocked = false;
        }
        Activation::Revoked => {
            s.blocked = true;
            s.stop_reason = if s.last_refunded {
                "refunded".into()
            } else {
                "revoked".into()
            };
            crate::app_warn!("The learning pack code was revoked");
        }
        Activation::Devices => {
            s.blocked = true;
            s.stop_reason = "devices".into();
            crate::app_warn!("This device is no longer among the learning pack code's devices");
        }
        Activation::Offline => return,
    }
    s.save();
    s.changed();
    let now = s.licensed();
    drop(s);
    if !was && now {
        http::runtime().spawn(update_all());
    }
}

/// How the learning pack stands, for the page.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LearningState {
    pub licensed: bool,
    pub license_name: String,
    pub license_issued: String,
    pub license_stopped: bool,
    pub stop_reason: String,
    pub unlocked: bool,
    pub in_trial: bool,
    pub trial_total_left: f64,
    pub trial_left: f64,
    pub show_pinyin: bool,
    pub show_romanization: bool,
    pub hover_pause: bool,
    pub word_states: bool,
    pub hard_words_only: bool,
    pub meanings: String,
    pub voice: String,
    /// An index into the English levels; -1 for none.
    pub english_level: f64,
    pub levels: Vec<LevelChoice>,
    pub packs: Vec<PackRow>,
    pub any_dictionary: bool,
    /// A dictionary is being downloaded or read: the state is to be read
    /// again until it is not.
    pub busy: bool,
    /// Goes up whenever what subtitle lines show changes.
    pub revision: f64,
    pub words_saved: f64,
    /// A word card was opened once.
    pub looked_up: bool,
    /// The first steps card was closed.
    pub guide_closed: bool,
    /// The free word cards with everything on (more for a referred friend).
    pub trial_free: f64,
    /// The other codes of a two-person pack bought here.
    pub share_codes: Vec<String>,
    /// The devices the server last listed for the code, this one marked.
    pub devices: Vec<DeviceRow>,
    pub max_devices: f64,
    /// The last refusal was for a refunded order.
    pub last_refunded: bool,
    /// The code kept, shown whole for the devices list's code id.
    pub code_id: String,
    /// Words saved in the last 7 days.
    pub words_week: f64,
}

/// A device a code is active on.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DeviceRow {
    pub id: String,
    pub label: String,
    pub seen: String,
    pub here: bool,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LevelChoice {
    pub language: String,
    pub level: f64,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PackRow {
    pub language: String,
    pub file: String,
    pub state: String,
    /// 0 to 1 while downloading; -1 when not known.
    pub progress: f64,
    pub error: String,
}

/// The learning pack: its choices, licence and dictionaries.
#[module]
pub struct Learning;

#[module]
impl Learning {
    /// Reads the saved licence and choices and what the learner keeps;
    /// the licence is checked with the server in the background. Once.
    pub fn start(chinese_interface: bool) -> LearningState {
        {
            let mut s = state();
            // Read on every call: the interface's language can change.
            if s.chinese_interface != chinese_interface {
                s.chinese_interface = chinese_interface;
                s.changed();
            }
            if !s.started {
                s.started = true;
                if let Some(root) = crate::ytdlp::app_root() {
                    s.root = root;
                }
                s.read_settings();
                s.open_own_levels();
                let data = s.data();
                s.device = device_id(&data);
                s.book = Book::open(data.join("vocabulary.json"));
                s.known = Known::open(data.join("known.json"));
                s.learner = Learner::open(data.join("learner.json"));
                s.schedule = Schedule::open(&data.join("review.json"), &s.device.clone());
                for at in 0..PACKS.len() {
                    if s.file_of(at).exists() {
                        s.packs[at].state = PackState::Downloaded;
                    }
                }
                if let Some(license) = s.license.clone() {
                    let device = s.device.clone();
                    s.receipt_day = receipt_day(&s.receipt, &license.id(), &device, true);
                    // A code kept before devices were counted gets the
                    // same grace as one entered offline.
                    if s.receipt_day.is_none() && s.entered.is_none() {
                        s.entered = Some(now_ms() / 1000);
                        s.save();
                    }
                    // Asked again now and then, and at once when never
                    // confirmed here.
                    if s.receipt_day.is_none_or(|d| now_ms() / 1000 - d > RECHECK) {
                        http::runtime().spawn(check_in());
                    }
                }
                s.changed();
                let sounds = s.root.join("cache").join("word-sounds");
                http::runtime().spawn_blocking(move || {
                    crate::learning_voice::drop_old_sounds(&sounds, std::time::SystemTime::now());
                });
                http::runtime().spawn(update_all());
            }
        }
        Learning::state()
    }

    /// Lets go of every dictionary and segmenter, for when learning is
    /// turned off; each opens again when a line next needs it.
    pub fn sleep() {
        let mut s = state();
        for at in 0..PACKS.len() {
            if s.packs[at].dictionary.take().is_none() {
                continue;
            }
            if PACKS[at].1.ends_with(".sqlite.gz") {
                core(
                    lumtub_learning::lexicon::lumtub_lexicon_close,
                    &json!({"language": PACKS[at].0}),
                );
            }
            s.packs[at].state = PackState::Downloaded;
        }
        for language in std::mem::take(&mut s.segmenters) {
            core(
                lumtub_learning::words::lumtub_words_close,
                &json!({"language": language}),
            );
        }
        s.levels.clear();
        s.changed();
    }

    /// The names of `language`'s levels, the easiest first; none when it has no scale.
    pub fn level_names(language: String) -> Vec<String> {
        level_scale(&language).map_or_else(Vec::new, |(names, official)| {
            // An estimate does not read as an exam's level.
            let mark = if official { "" } else { "≈ " };
            names.iter().map(|n| format!("{mark}{n}")).collect()
        })
    }

    /// Whether `language`'s word levels are here, the estimate or the
    /// learner's own list (`Learning.hasLevels`; English has its own).
    pub fn has_levels(language: String) -> bool {
        let s = state();
        language == "en" || s.levels.contains_key(&language) || s.own_levels.contains_key(&language)
    }

    /// How the pack stands now: licence, choices, dictionaries.
    pub fn state() -> LearningState {
        let s = state();
        LearningState {
            licensed: s.licensed(),
            license_name: s
                .license
                .as_ref()
                .map_or_else(String::new, |l| l.name.clone()),
            license_issued: s
                .license
                .as_ref()
                .map_or_else(String::new, |l| l.issued.clone()),
            license_stopped: s.license_stopped(),
            stop_reason: if s.blocked {
                s.stop_reason.clone()
            } else {
                "offline".into()
            },
            unlocked: s.unlocked(),
            in_trial: !s.licensed() && s.trial_total_left() > 0,
            trial_total_left: s.trial_total_left() as f64,
            trial_left: s.trial_left() as f64,
            show_pinyin: s.show_pinyin,
            show_romanization: s.show_romanization,
            hover_pause: s.hover_pause,
            word_states: s.word_states,
            hard_words_only: s.hard_words_only,
            meanings: s.meanings().to_owned(),
            voice: s.voice.clone(),
            english_level: s.english_level.unwrap_or(-1) as f64,
            levels: s
                .my_levels
                .iter()
                .map(|(language, level)| LevelChoice {
                    language: language.clone(),
                    level: *level as f64,
                })
                .collect(),
            packs: PACKS
                .iter()
                .zip(&s.packs)
                .map(|((language, file), pack)| PackRow {
                    language: (*language).to_owned(),
                    file: (*file).to_owned(),
                    state: pack.state.name().to_owned(),
                    progress: pack.progress,
                    error: pack.error.clone(),
                })
                .collect(),
            any_dictionary: s.any_dictionary(),
            busy: s.packs.iter().any(|p| p.state.busy()),
            revision: s.revision,
            words_saved: s.book.word_count() as f64,
            looked_up: s.looked_up,
            guide_closed: s.guide_closed,
            trial_free: s.trial_free() as f64,
            share_codes: s.share_codes.clone(),
            devices: s
                .devices
                .iter()
                .map(|d| DeviceRow {
                    here: d.id == s.device,
                    ..d.clone()
                })
                .collect(),
            max_devices: s.max_devices as f64,
            last_refunded: s.last_refunded,
            code_id: s.license.as_ref().map_or_else(String::new, License::id),
            words_week: {
                let week = now_ms() / 1000 - 7 * 86_400;
                s.book
                    .words()
                    .iter()
                    .filter(|w| {
                        w.get("added")
                            .and_then(Value::as_str)
                            .and_then(parse_time)
                            .is_some_and(|at| at > week)
                    })
                    .count() as f64
            },
        }
    }

    /// Sets a yes or no choice: `pinyin`, `romanization`, `hoverPause`,
    /// `wordStates` or `hardWordsOnly`.
    pub fn set_flag(name: String, on: bool) {
        let mut s = state();
        match name.as_str() {
            "pinyin" => s.show_pinyin = on,
            "romanization" => s.show_romanization = on,
            "hoverPause" => s.hover_pause = on,
            "wordStates" => s.word_states = on,
            "hardWordsOnly" => s.hard_words_only = on,
            _ => return,
        }
        s.changed();
        s.save();
    }

    /// The count that goes up with everything that changes what subtitle
    /// lines show, as `state` gives it: asked while a line shows, to read
    /// the state again only when it moved.
    pub fn revision() -> f64 {
        state().revision
    }

    /// Closes the first steps card for good.
    pub fn close_guide() {
        let mut s = state();
        if !s.guide_closed {
            s.guide_closed = true;
            s.changed();
            s.save();
        }
    }

    /// Which meanings a word card shows where a dictionary has both:
    /// `chineseFirst`, `chinese` or `english`.
    pub fn set_meanings(meanings: String) {
        if matches!(meanings.as_str(), "chineseFirst" | "chinese" | "english") {
            let mut s = state();
            s.meanings = Some(meanings);
            s.changed();
            s.save();
        }
    }

    /// Who reads words aloud: `edge`, `system`, `azure` or `google`.
    pub fn set_voice(voice: String) {
        if matches!(voice.as_str(), "edge" | "system" | "azure" | "google") {
            let mut s = state();
            s.voice = voice;
            s.voice_picked = true;
            s.save();
        }
    }

    /// The learner's level in `language`; none (below 1, or -1 for
    /// English) marks nothing.
    pub fn set_level(language: String, level: f64) {
        let mut s = state();
        let level = level as i64;
        if language == "en" {
            s.english_level = (0..7).contains(&level).then_some(level);
        } else {
            let Some((names, _)) = level_scale(&language) else {
                return;
            };
            if (1..=names.len() as i64).contains(&level) {
                s.my_levels.insert(language, level);
            } else {
                s.my_levels.remove(&language);
            }
        }
        s.changed();
        s.save();
    }

    /// Checks `code`, activates it on this device and keeps it when it is
    /// a licence: `ok`, `invalid`, `revoked`, `devices` or `offline`.
    pub async fn enter_license(code: String) -> String {
        let Some(license) = License::parse(&code) else {
            return "invalid".into();
        };
        let answer = activate(&license).await;
        let receipt = match answer {
            Activation::Revoked => return "revoked".into(),
            Activation::Devices => return "devices".into(),
            Activation::Ok(receipt) => Some(receipt),
            Activation::Offline => None,
        };
        let ok = receipt.is_some();
        let mut s = state();
        let was = s.licensed();
        s.blocked = false;
        s.stop_reason.clear();
        s.receipt_day = receipt.as_ref().map(|_| now_ms() / 1000);
        s.entered = if ok { None } else { Some(now_ms() / 1000) };
        s.receipt = receipt.unwrap_or_default();
        s.license = Some(license);
        s.save();
        s.changed();
        drop(s);
        if !was {
            http::runtime().spawn(update_all());
        }
        if ok { "ok" } else { "offline" }.into()
    }

    /// Forgets the code here, and frees this device's slot when the
    /// server can be reached.
    pub async fn remove_license() {
        let (license, device) = {
            let s = state();
            (s.license.clone(), s.device.clone())
        };
        if let (Some(license), Some(server)) = (license, server().await) {
            let _ = http::client()
                .post(format!("{}/deactivate", server.trim_end_matches('/')))
                .header("content-type", "application/json")
                .body(json!({"code": license.code, "device": device}).to_string())
                .timeout(Duration::from_secs(20))
                .send()
                .await;
        }
        let mut s = state();
        s.license = None;
        s.receipt.clear();
        s.receipt_day = None;
        s.entered = None;
        s.blocked = false;
        s.stop_reason.clear();
        s.save();
        s.changed();
    }

    /// Downloads `language`'s dictionary; the problem, or empty.
    pub async fn download(language: String) -> String {
        match pack_at(&language) {
            Some(at) => download_pack(at, false).await.err().unwrap_or_default(),
            None => "unknown language".into(),
        }
    }

    /// Deletes `language`'s dictionary and what goes with it.
    pub fn delete(language: String) {
        let Some(at) = pack_at(&language) else {
            return;
        };
        let mut s = state();
        s.packs[at].dictionary = None;
        s.packs[at].state = PackState::Missing;
        s.packs[at].error.clear();
        if PACKS[at].1.ends_with(".sqlite.gz") {
            core(
                lumtub_learning::lexicon::lumtub_lexicon_close,
                &json!({"language": language}),
            );
        }
        if segmenter_of(&language).is_some() {
            core(
                lumtub_learning::words::lumtub_words_close,
                &json!({"language": language}),
            );
            s.segmenters.remove(&language);
        }
        s.levels.remove(&language);
        let folder = s.folder_of(&language);
        let indexes = s.index_folder();
        s.changed();
        drop(s);
        drop_indexes(&indexes, &language, None);
        // The learner's own word list stays.
        if let Ok(entries) = std::fs::read_dir(&folder) {
            for entry in entries.flatten() {
                if entry.file_name() != "levels-mine.tsv" {
                    let path = entry.path();
                    let _ = if path.is_dir() {
                        std::fs::remove_dir_all(path)
                    } else {
                        std::fs::remove_file(path)
                    };
                }
            }
        }
    }

    /// Counts one word card; false when the free ones are used up.
    pub fn take_lookup(word: String) -> bool {
        state().take_lookup(&word)
    }

    /// Called when a word card closes; true when it was the trial's last,
    /// so the learner can be told the trial is over.
    pub fn close_trial_card() -> bool {
        state().close_trial_card()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_referral_code_is_six_letters_and_digits_that_cannot_be_mistaken() {
        assert!(is_referral_code("ABC234"));
        assert!(!is_referral_code("ABC10O"));
        assert!(!is_referral_code("ABC23"));
    }

    #[test]
    fn the_trial_gives_thirty_cards_then_three_a_day_and_counts_a_word_once() {
        let mut s = State::default();
        let dir = std::env::temp_dir().join(format!("lumtub-trial-{}", std::process::id()));
        s.root = dir.clone();
        assert!(!s.licensed());
        assert!(s.unlocked());
        for i in 0..30 {
            assert!(s.take_lookup(&format!("w{i}")));
        }
        // The last free card is still open, then the trial is over.
        assert!(s.unlocked());
        assert!(s.close_trial_card());
        assert!(!s.unlocked());
        assert_eq!(s.trial_total_left(), 0);
        for word in ["a", "b", "c"] {
            assert!(s.take_lookup(word));
        }
        assert!(s.take_lookup("a"), "a word looked up today is free");
        assert!(!s.take_lookup("d"));
        assert_eq!(s.trial_left(), 0);
        // What was kept is read back.
        let again = read_object(&dir.join("config").join("learning.json"));
        assert_eq!(again["trial"]["taken"], 30);
        assert_eq!(again["trial"]["used"], 3);
        assert_eq!(again["lookedUp"], true);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_learner_starts_at_the_default_level() {
        let mut s = State {
            root: std::env::temp_dir().join(format!("lumtub-no-settings-{}", std::process::id())),
            ..State::default()
        };
        s.read_settings();
        assert_eq!(s.english_level, Some(2));
        assert!(s.show_pinyin && s.hover_pause);
    }

    #[test]
    fn a_dictionary_on_disk_and_not_read_is_not_followed() {
        for state in [
            PackState::Missing,
            PackState::Downloaded,
            PackState::Ready,
            PackState::Failed,
        ] {
            assert!(!state.busy(), "{state:?}");
        }
        assert!(PackState::Downloading.busy());
        assert!(PackState::Loading.busy());
    }

    #[test]
    fn the_settings_keep_what_this_version_does_not_know_and_the_flutter_keys() {
        let dir = std::env::temp_dir().join(format!("lumtub-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config").join("learning.json"),
            r#"{"pinyin":false,"hoverPause":false,"englishLevel":4,"levels":{"ja":3,"xx":2,"zh":9},"meanings":"english","voice":"azure","voicePicked":true,"future":1,"shareCodes":["LT1.x"]}"#,
        )
        .unwrap();
        let mut s = State {
            root: dir.clone(),
            ..State::default()
        };
        s.read_settings();
        assert!(!s.show_pinyin && !s.hover_pause && !s.word_states);
        assert_eq!(s.english_level, Some(4));
        assert_eq!(s.my_levels.get("ja"), Some(&3));
        assert!(!s.my_levels.contains_key("zh") && !s.my_levels.contains_key("xx"));
        assert_eq!(s.meanings(), "english");
        assert_eq!(s.voice, "azure");
        s.show_romanization = true;
        s.save();
        let saved = read_object(&dir.join("config").join("learning.json"));
        assert_eq!(saved["future"], 1);
        assert_eq!(saved["romanization"], true);
        assert_eq!(saved["pinyin"], false);
        assert_eq!(saved["englishLevel"], 4);
        assert_eq!(saved["shareCodes"][0], "LT1.x");
        assert!(saved["settingsChanged"].as_i64().unwrap() > 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_device_stamps_no_choice_it_did_not_make() {
        let dir = std::env::temp_dir().join(format!("lumtub-new-{}", std::process::id()));
        let mut s = State {
            root: dir.clone(),
            ..State::default()
        };
        s.read_settings();
        s.save();
        let file = dir.join("config").join("learning.json");
        assert_eq!(read_object(&file)["settingsChanged"], 0);
        s.show_romanization = true;
        s.save();
        assert!(read_object(&file)["settingsChanged"].as_i64().unwrap() > 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_text_dictionary_is_indexed_once_and_a_damaged_index_built_again() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("lumtub-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("zh-cedict.txt.gz");
        let mut gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&file).unwrap(),
            flate2::Compression::fast(),
        );
        gz.write_all("中國 中国 [Zhong1 guo2] /China/\n".as_bytes())
            .unwrap();
        gz.finish().unwrap();
        let indexes = dir.join("learn-index");
        let found = |d: Result<Dictionary, String>| match d {
            Ok(Dictionary::Chinese(d)) => d.lookup("中国").len(),
            _ => 0,
        };
        assert_eq!(found(read_text("zh", &file, &indexes)), 1);
        let index = std::fs::read_dir(&indexes)
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path();
        std::fs::write(&index, b"damaged").unwrap();
        assert_eq!(found(read_text("zh", &file, &indexes)), 1);
        assert!(std::fs::metadata(&index).unwrap().len() > 32);
        drop_indexes(&indexes, "zh", None);
        assert!(!index.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn packs_are_kept_where_the_flutter_app_keeps_them() {
        let s = State {
            root: PathBuf::from("/data"),
            ..State::default()
        };
        assert!(
            s.file_of(pack_at("en").unwrap())
                .ends_with("learn/en/en-ecdict.sqlite")
        );
        assert!(
            s.file_of(pack_at("zh").unwrap())
                .ends_with("learn/zh/zh-cedict.txt.gz")
        );
        assert_eq!(segmenter_of("ja").as_deref(), Some("ja-segmenter.zip"));
        assert_eq!(segmenter_of("en"), None);
    }
}

#[cfg(test)]
mod date_tests {
    use super::http_day;

    #[test]
    fn the_day_of_a_server_date() {
        let day = http_day("Tue, 15 Nov 1994 08:12:31 GMT", 0);
        assert_eq!(day.as_deref(), Some("1994-11-15"));
        assert_eq!(http_day("soon", 0), None);
        // West of Greenwich it is still the day before.
        let west = http_day("Tue, 15 Nov 1994 03:00:00 GMT", -5 * 3600);
        assert_eq!(west.as_deref(), Some("1994-11-14"));
    }
}
