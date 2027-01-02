//! Translated subtitles made by Lumtub rather than by YouTube's `tlang`
//! machine translation (lib/subtitle_files.dart `SubtitleFiles`). A track is
//! translated here when its original is automatic speech recognition, whose
//! rolling fragments YouTube translates a few words at a time, or when the
//! setting "subtitles by service" is on ([crate::subtitles::by_service]).
//!
//! The original is downloaded, cut into sentences (automatic captions into
//! the lines they show in, `lumtub_subtitle::caption_lines`), and the pieces near
//! where playback is are translated first, a few requests at a time. The
//! text so far is written to a file in a temporary folder, which mpv loads;
//! as playback moves on and more is translated the file grows and the track
//! is loaded again (`reload`) in the place it was shown. A track watched in
//! part costs only the requests for what is seen.
//!
//! The work runs on the core's runtime, never on the UI thread: `add` returns
//! at once and adds the track to mpv when its first part is written. It keeps
//! only a weak hold on libmpv, so stopping the player is never kept waiting.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once, Weak};
use std::time::{Duration, Instant};

use lumtub_net::http;
use lumtub_platform::vault;
use lumtub_subtitle::caption_lines::{self, Line};
use lumtub_subtitle::vtt::{self, Cue, Piece};
use lumtub_subtitle::{caption_sync, subtitles as core_cues};
use tokio::sync::OnceCell;
use tokio::task::JoinSet;

use crate::church;
use crate::local_video;
use crate::mpv::Mpv;
use crate::player::{Emit, place_second};
use crate::search::USER_AGENT;
use crate::sub_style;
use crate::subtitle_hold::Hold;
use crate::translate::{self, Job};
use crate::translate_services::{Done, Failure};
use crate::youtube::{message, plain};

/// How far ahead of playback a track is translated, and how far behind it,
/// in microseconds as the times of `vtt` are.
const AHEAD: i64 = 300_000_000;
const BEHIND: i64 = 30_000_000;

/// Translation requests in flight at once for one track.
const CONCURRENCY: usize = 3;

/// How many sentences before a request AI is shown; twice as many lines of
/// automatic captions, which are shorter.
const CONTEXT_SENTENCES: usize = 3;

/// How often a translation following playback looks where it is.
const POLL: Duration = Duration::from_secs(5);

/// After a file is first handed out, how long its track may take to be
/// loaded before its absence is believed.
const GRACE: Duration = Duration::from_secs(30);

/// Pauses before asking again after YouTube answers 429.
const PAUSES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];

/// The longest a download is waited for, and the longest the automatic
/// captions a track is matched with.
const ASK_TIMEOUT: Duration = Duration::from_secs(20);
const SPEECH_WAIT: Duration = Duration::from_secs(8);

/// The most of mpv's track list read, in bytes.
const MAX_TRACK_LIST: usize = 256 * 1024;

/// The subtitle files of this run's tracks, by their key: each is made once
/// and kept while it is complete or shown.
static FILES: LazyLock<Mutex<HashMap<String, Arc<OnceCell<String>>>>> =
    LazyLock::new(Mutex::default);

/// The files holding YouTube's own translations as the player was last
/// given them, by the track's address; at most [MOST_MOVES].
static YOUTUBES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

/// How far a track a channel uploaded is moved to the speech, by its
/// address.
static MOVES: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Mutex::default);

/// The most moves kept.
const MOST_MOVES: usize = 64;

/// The player as the translation reaches it from the runtime.
#[derive(Clone)]
pub(crate) struct Player {
    pub(crate) mpv: Weak<Mpv>,
    pub(crate) stop: Arc<AtomicBool>,
    /// The generation of the file playing, which changes with each video.
    pub(crate) generation: Arc<AtomicU64>,
    pub(crate) emit: Emit,
    /// The video held until its subtitles are loaded.
    pub(crate) held: Arc<Hold>,
}

impl Player {
    /// libmpv while the player is running and still plays the file of
    /// [generation].
    pub(crate) fn live(&self, generation: u64) -> Option<Arc<Mpv>> {
        let playing = !self.stop.load(Ordering::SeqCst)
            && self.generation.load(Ordering::SeqCst) == generation;
        playing.then(|| self.mpv.upgrade()).flatten()
    }

    /// Where playback is, in microseconds; none once the file is gone.
    fn position(&self, generation: u64) -> Option<i64> {
        let mpv = self.live(generation)?;
        Some(
            mpv.double("time-pos")
                .map_or(0, |s| (s.max(0.0) * 1e6) as i64),
        )
    }
}

/// Which subtitle a request is for. A request that is no longer the latest
/// for its slot, because another track was chosen while it was made, adds
/// nothing.
pub(crate) struct Slot(AtomicU64);

impl Slot {
    const fn new() -> Slot {
        Slot(AtomicU64::new(0))
    }

    /// Starts a request, ending the one before.
    pub(crate) fn ask(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is(&self, ask: u64) -> bool {
        self.0.load(Ordering::SeqCst) == ask
    }
}

pub(crate) static MAIN: Slot = Slot::new();
pub(crate) static SECOND: Slot = Slot::new();

/// The file the player was given for the translation of [url], with what
/// is translated so far; none while it has none.
pub(crate) fn made(url: &str) -> Option<String> {
    let youtube = YOUTUBES.lock().expect("lock poisoned by a panic");
    if let Some(path) = youtube.get(url) {
        return Some(path.clone());
    }
    drop(youtube);
    let key = format!("{url}\0{}", translate::scope());
    FILES
        .lock()
        .expect("lock poisoned by a panic")
        .get(&key)
        .and_then(|cell| cell.get().cloned())
}

/// Adds subtitle [url] to mpv with [flag] (`select` or `auto`) for [slot]'s
/// request [ask], then runs [added]. The track is added as Lumtub's copy of
/// it: the first with its lines broken for libass, the second in its own
/// style. A track Lumtub translates is added when its first part is written;
/// if it cannot be made, YouTube's own translation is taken instead, and if
/// no copy can be made the track is added as it is. One that cannot be
/// shown at all says why (`_subtitleFailure`).
pub(crate) fn add(
    player: &Player,
    url: &str,
    flag: &'static str,
    (slot, ask): (&'static Slot, u64),
    added: impl FnOnce(&Mpv) + Send + 'static,
) {
    let generation = player.generation.load(Ordering::SeqCst);
    let (player, url) = (player.clone(), url.to_owned());
    if std::ptr::eq(slot, &MAIN) {
        url.clone_into(&mut MAIN_URL.lock().expect("lock poisoned by a panic"));
    }
    http::runtime().spawn(async move {
        let shown = load(&player, generation, &url, flag, (slot, ask), added).await;
        if slot.is(ask) {
            let second = std::ptr::eq(slot, &SECOND);
            player.subtitle_came(generation, second);
            (player.emit)("subtitleCame", serde_json::json!({"second": second}));
        }
        if let Some(source) = shown {
            fetch_fonts(&player, generation, &source).await;
        }
    });
}

/// Does what [add] says for the file of [generation]; the file and language
/// of the track shown, or none.
async fn load(
    player: &Player,
    generation: u64,
    url: &str,
    flag: &'static str,
    (slot, ask): (&'static Slot, u64),
    added: impl FnOnce(&Mpv) + Send + 'static,
) -> Option<(String, String)> {
    let second = std::ptr::eq(slot, &SECOND);
    let instead = if second {
        in_its_language(url).await
    } else {
        None
    };
    let url = instead.as_deref().unwrap_or(url);
    let made = if translates_itself(url) {
        path_for(player, generation, url).await
    } else if let Some(source) = source_of(url) {
        youtube_or_here(player, generation, url, &source).await
    } else {
        Err(unloaded())
    };
    if let Err(e) = &made
        && source_of(url).is_some()
    {
        let reason = plain(&e.message);
        crate::app_warn!("subtitles: translating a track failed: {reason}");
    }
    let (mut path, failure) = match made {
        Ok(path) => (path, unloaded()),
        // A file's translation falls back to the file itself.
        Err(e) => (
            fetched(url)
                .await
                .unwrap_or_else(|| url.split("?tlang=").next().unwrap_or(url).to_owned()),
            e,
        ),
    };
    if !slot.is(ask) {
        return None;
    }
    let mpv = player.live(generation)?;
    let source = (path.clone(), language_of(url).to_owned());
    let copy = if second {
        style_copy(&mpv, &source)
    } else {
        sub_style::set_main_track(&source.1, "");
        main_copy(&source)
    };
    if let Some((copy, _)) = copy {
        path = copy;
    }
    let kept = if second { &SECOND_SOURCE } else { &MAIN_SOURCE };
    *kept.lock().expect("lock poisoned by a panic") = Some(source.clone());
    if !slot.is(ask) {
        return None;
    }
    if !mpv.command(&["sub-add", &path, flag]) {
        (player.emit)("notice", serde_json::json!({"text": told(failure)}));
        return None;
    }
    if !second {
        main_font(&mpv);
        restyle_second(player, generation);
    }
    added(&mpv);
    Some(source)
}

/// Whether the track at [url] is a translation, made here or by YouTube.
pub(crate) fn translated(url: &str) -> bool {
    source_of(url).is_some()
}

/// The address of the first subtitle asked for last.
static MAIN_URL: Mutex<String> = Mutex::new(String::new());

/// The first subtitle was turned off: the second one is no longer made from
/// it nor placed above its lines.
pub(crate) fn main_off(player: Player) {
    forget_main();
    restyle(player);
}

fn forget_main() {
    MAIN_URL.lock().expect("lock poisoned by a panic").clear();
    *MAIN_SOURCE.lock().expect("lock poisoned by a panic") = None;
}

/// [url], a second subtitle's, made from the first one shown when it is a
/// translation, so that both say the same line for line (`translationOf`
/// with `from`).
pub(crate) fn from_first(url: String) -> String {
    let main = MAIN_URL.lock().expect("lock poisoned by a panic").clone();
    rebased(url, &main)
}

fn rebased(url: String, main: &str) -> String {
    let Some(second) = source_of(&url) else {
        return url;
    };
    let main = untranslated(main).unwrap_or_else(|| main.to_owned());
    let base = |tag: &str| {
        tag.split('-')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    match param(&main, "lang") {
        // The same video's, in a language neither the target nor the one
        // it is made from already.
        Some(from)
            if param(&main, "v") == param(&url, "v")
                && base(from) != base(&second.target)
                && base(from) != base(&second.from) =>
        {
            crate::subtitles::translated_url(&main, &second.target)
        }
        _ => url,
    }
}

/// A translation to show instead of the uploaded track at [url], when what
/// it holds is plainly not in its language: an uploader's English labelled
/// Chinese, or the words of the first subtitle labelled Italian
/// (lib/app/subtitle_actions.dart `_inItsLanguage`). It is made from the
/// first subtitle's track.
async fn in_its_language(url: &str) -> Option<String> {
    if source_of(url).is_some() || is_asr(url) {
        return None;
    }
    let language = param(url, "lang").filter(|l| !l.is_empty())?;
    let main = MAIN_URL.lock().expect("lock poisoned by a panic").clone();
    let main = untranslated(&main).unwrap_or(main);
    let from = param(&main, "lang")?;
    let base = |tag: &str| {
        tag.split('-')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    // Without a first track of the same video in another language there is
    // nothing to translate from.
    if param(&main, "v") != param(url, "v") || base(from) == base(language) {
        return None;
    }
    let text = get(url).await.ok()?;
    let wrong = if core_cues::in_other_script(language) {
        !core_cues::may_be_written_in(&text, language)
    } else {
        core_cues::same_words(&text, &get(&main).await.ok()?)
    };
    wrong.then(|| {
        crate::app_warn!("subtitles: a track is not in its language; showing a translation");
        crate::subtitles::translated_url(&main, language)
    })
}

/// Gets the fonts the track of [source] (its file and language) needs and
/// this system lacks, then shows both subtitles in them.
#[cfg(any(target_os = "linux", target_os = "ios"))]
async fn fetch_fonts(player: &Player, generation: u64, (path, language): &(String, String)) {
    let Some(cues) = cues_of(path) else {
        return;
    };
    let text: String = cues.iter().map(|c| c.text.as_str()).collect();
    if !crate::font_packs::for_subtitle(language, &text).await {
        return;
    }
    sub_style::forget_fonts();
    let folder = crate::font_packs::subtitle_folder();
    let (Some(folder), Some(mpv)) = (folder, player.live(generation)) else {
        return;
    };
    mpv.set_property("sub-fonts-dir", &folder.to_string_lossy());
    for source in [&MAIN_SOURCE, &SECOND_SOURCE] {
        let source = source.lock().expect("lock poisoned by a panic").clone();
        if let Some((path, _)) = source {
            reload(player, generation, &path);
        }
    }
    main_font(&mpv);
    (player.emit)("fonts", serde_json::json!({}));
}

/// Every other system has the fonts.
#[cfg(not(any(target_os = "linux", target_os = "ios")))]
async fn fetch_fonts(_: &Player, _: u64, _: &(String, String)) {}

/// A track that could not be read or written.
fn unloaded() -> Failure {
    Failure::new("Couldn't load these subtitles", &[])
}

/// What to say of a track [failure] kept from showing: services that
/// refused, all of them after their pauses, are busy; another failure
/// gives its own reason.
fn told(failure: Failure) -> String {
    if failure.busy {
        return message(
            "The translation services are busy right now. Try these subtitles again in a minute.",
            &[],
        );
    }
    failure.message
}

/// The language a track at [url] is in, empty when its address names none.
pub(crate) fn language_of(url: &str) -> &str {
    if let Some((_, target)) = file_translation(url) {
        return target;
    }
    param(url, "tlang")
        .or_else(|| param(url, "lang"))
        .unwrap_or_else(|| local_video::language_of(url))
}

/// Asks mpv for the font of the track the first subtitle shows now.
fn main_font(mpv: &Mpv) {
    for (name, value) in sub_style::style().options() {
        if matches!(name, "sub-font" | "sub-font-size") {
            mpv.set_property(name, &value);
        }
    }
    place_second(mpv);
}

/// The file and language the second subtitle shown was made from.
static SECOND_SOURCE: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Those of the first subtitle.
static MAIN_SOURCE: Mutex<Option<(String, String)>> = Mutex::new(None);

/// The most of a subtitle file read for its copy, in bytes.
const MAX_SOURCE: u64 = 8 * 1024 * 1024;

/// The track at [url] as a file of its own, moved to the speech as [get]
/// does; none for a local file or one that cannot be had.
async fn fetched(url: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let text = get(url).await.ok()?;
    let file = file_of(&format!("plain\0{url}")).ok()?;
    save(&file, &text).ok()?;
    Some(file.to_string_lossy().into_owned())
}

/// Where the styled copy of the second subtitle from [source] is.
fn copy_of(source: &str) -> Option<PathBuf> {
    Some(
        file_of(&format!("second\0{source}"))
            .ok()?
            .with_extension("ass"),
    )
}

/// Where the copy of the first subtitle from [source] is.
fn main_copy_of(source: &str) -> Option<PathBuf> {
    Some(
        file_of(&format!("main\0{source}"))
            .ok()?
            .with_extension("srt"),
    )
}

/// The cues of the file at [source] (start and end in ms, text); none for a
/// styled (ASS) file, which keeps its own layout, or one with no cues.
fn cues_of(source: &str) -> Option<Vec<core_cues::Cue>> {
    let mut text = String::new();
    std::fs::File::open(source)
        .ok()?
        .take(MAX_SOURCE)
        .read_to_string(&mut text)
        .ok()?;
    if text
        .trim_start_matches('\u{feff}')
        .starts_with("[Script Info]")
    {
        return None;
    }
    // Automatic and broadcast captions roll on fragment by fragment: shown in
    // whole lines, as their translations are.
    let cues = if core_cues::rolls(&text) {
        caption_lines::lines_of(&core_cues::cues(&text))
            .into_iter()
            .map(|l| core_cues::Cue {
                start: l.start,
                end: l.end,
                text: l.text,
                words: Vec::new(),
            })
            .collect()
    } else {
        core_cues::cues_in(&text, true)
    };
    (!cues.is_empty()).then_some(cues)
}

fn lines(cues: &[core_cues::Cue]) -> Vec<(u64, u64, &str)> {
    cues.iter()
        .map(|c| (c.start, c.end, c.text.as_str()))
        .collect()
}

/// Writes [text] to [copy]: its path, and whether it changed.
fn written(copy: &Path, text: &str) -> Option<(String, bool)> {
    let changed = std::fs::read_to_string(copy).ok().as_deref() != Some(text);
    if changed {
        save(copy, text).ok()?;
    }
    Some((copy.to_string_lossy().into_owned(), changed))
}

/// Writes the styled copy of the second subtitle from [source] (its file and
/// language) as the style is now: its path, and whether it changed. None
/// when there are no cues to copy.
fn style_copy(mpv: &Mpv, (source, language): &(String, String)) -> Option<(String, bool)> {
    let Some(cues) = cues_of(source) else {
        UNDER.store(false, Ordering::Relaxed);
        return None;
    };
    let scaled = mpv.string("secondary-sub-scale", 32).is_some();
    // The first subtitle's lines, when the player shows its copy of them.
    let main = MAIN_SOURCE
        .lock()
        .expect("lock poisoned by a panic")
        .clone()
        .filter(|(main, _)| {
            main_copy_of(main).is_some_and(|c| !tracks_of(mpv, &c.to_string_lossy()).is_empty())
        })
        .and_then(|(main, _)| cues_of(&main));
    let under = main.as_deref().map(lines).unwrap_or_default();
    UNDER.store(!under.is_empty(), Ordering::Relaxed);
    let ass = sub_style::second_ass(&lines(&cues), &under, language, scaled);
    written(&copy_of(source)?, &ass)
}

/// Whether the second subtitle's copy holds the first one's lines.
pub(crate) static UNDER: AtomicBool = AtomicBool::new(false);

/// Makes the second subtitle's copy again for the first one's lines now.
fn restyle_second(player: &Player, generation: u64) {
    let Some(mpv) = player.live(generation) else {
        return;
    };
    let source = SECOND_SOURCE
        .lock()
        .expect("lock poisoned by a panic")
        .clone();
    if let Some(source) = source
        && copy_of(&source.0).is_some_and(|c| !tracks_of(&mpv, &c.to_string_lossy()).is_empty())
        && let Some((copy, true)) = style_copy(&mpv, &source)
    {
        reload_track(player, generation, &copy);
    }
}

/// The same for the first subtitle, with its lines broken for the player now.
fn main_copy((source, language): &(String, String)) -> Option<(String, bool)> {
    let cues = cues_of(source)?;
    let sample: String = cues
        .iter()
        .take(40)
        .flat_map(|c| [c.text.as_str(), "\n"])
        .collect();
    sub_style::set_main_track(language, &sample);
    written(&main_copy_of(source)?, &sub_style::main_copy(&lines(&cues)))
}

/// One worker's work, the latest request winning: at most one runs and at
/// most one waits.
struct Latest<T>(Mutex<(bool, Option<T>)>);

impl<T> Latest<T> {
    const fn new() -> Self {
        Self(Mutex::new((false, None)))
    }

    /// Puts [value] in place of the one waiting; true when no worker runs and
    /// the caller has to start one.
    fn push(&self, value: T) -> bool {
        let mut state = self.0.lock().expect("lock poisoned by a panic");
        state.1 = Some(value);
        !std::mem::replace(&mut state.0, true)
    }

    /// What the worker does next; `None` ends it.
    fn next(&self) -> Option<T> {
        let mut state = self.0.lock().expect("lock poisoned by a panic");
        let value = state.1.take();
        state.0 = value.is_some();
        value
    }
}

static RESTYLE: Latest<(Player, u64)> = Latest::new();

/// Makes the copies again for the style or player size now, off the calling
/// thread, and loads those that changed.
pub(crate) fn restyle(player: Player) {
    let generation = player.generation.load(Ordering::SeqCst);
    if RESTYLE.push((player, generation)) {
        http::runtime().spawn_blocking(|| {
            while let Some((player, generation)) = RESTYLE.next() {
                restyle_now(&player, generation);
            }
        });
    }
}

fn restyle_now(player: &Player, generation: u64) {
    let Some(mpv) = player.live(generation) else {
        return;
    };
    let kept = |source: &Mutex<Option<(String, String)>>| {
        source.lock().expect("lock poisoned by a panic").clone()
    };
    let loaded = |copy: Option<PathBuf>| {
        copy.is_some_and(|c| !tracks_of(&mpv, &c.to_string_lossy()).is_empty())
    };
    if let Some(source) = kept(&MAIN_SOURCE)
        && loaded(main_copy_of(&source.0))
        && let Some((copy, true)) = main_copy(&source)
    {
        reload_track(player, generation, &copy);
    }
    if let Some(source) = kept(&SECOND_SOURCE)
        && loaded(copy_of(&source.0))
        && let Some((copy, true)) = style_copy(&mpv, &source)
    {
        reload_track(player, generation, &copy);
    }
}

/// The query value of [name] in [url].
fn param<'a>(url: &'a str, name: &str) -> Option<&'a str> {
    // A subtitle saved with a download is a path, which may hold a `?`.
    url.strip_prefix("https://")?
        .split_once('?')?
        .1
        .split('&')
        .find_map(|part| part.strip_prefix(name)?.strip_prefix('='))
}

/// [url] without the query parameters [drop] and with [add].
fn edited(url: &str, drop: &[&str], add: &[(&str, &str)]) -> String {
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    let mut parts: Vec<String> = query
        .split('&')
        .filter(|part| {
            !part.is_empty() && !drop.contains(&part.split('=').next().unwrap_or_default())
        })
        .map(str::to_owned)
        .collect();
    parts.extend(add.iter().map(|(name, value)| format!("{name}={value}")));
    if parts.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{}", parts.join("&"))
    }
}

/// A YouTube translation (`tlang`): the original it is of, the language
/// asked for, and the original's language when its address names it.
struct Source {
    url: String,
    target: String,
    from: String,
}

/// The file and the language of the translation of a subtitle file, written
/// `path?tlang=xx`.
fn file_translation(url: &str) -> Option<(&str, &str)> {
    url.rsplit_once("?tlang=")
        .filter(|(path, target)| !path.contains("://") && !target.is_empty())
}

/// The address of the track [url] is a translation of.
pub(crate) fn untranslated(url: &str) -> Option<String> {
    source_of(url).map(|s| s.url)
}

fn source_of(url: &str) -> Option<Source> {
    if let Some((path, target)) = file_translation(url) {
        return Some(Source {
            url: path.to_owned(),
            target: target.to_owned(),
            from: local_video::language_of(path).to_owned(),
        });
    }
    let target = param(url, "tlang").filter(|t| !t.is_empty())?;
    Some(Source {
        url: edited(url, &["tlang"], &[]),
        target: target.to_owned(),
        from: param(url, "lang").unwrap_or_default().to_owned(),
    })
}

fn is_asr(url: &str) -> bool {
    param(url, "kind") == Some("asr")
}

/// Whether [url], a translation, is made here rather than asked of YouTube
/// (`translatesItself`).
pub(crate) fn translates_itself(url: &str) -> bool {
    // YouTube cannot translate a file.
    source_of(url).is_some()
        && (file_translation(url).is_some() || is_asr(url) || crate::subtitles::by_service())
}

/// The automatic captions of the video the track a channel uploaded at
/// [url] is in, in its language; none for other tracks. They time every
/// word to the sound, so they tell how far the uploaded track is off.
fn speech_of(url: &str) -> Option<String> {
    let before = url.split('?').next()?;
    let host = before.strip_prefix("https://")?.split('/').next()?;
    let youtube = host == "youtube.com" || host.ends_with(".youtube.com");
    let lang = param(url, "lang").unwrap_or_default();
    (youtube && before.ends_with("/api/timedtext") && !is_asr(url) && !lang.is_empty())
        .then(|| edited(url, &["tlang", "name", "kind"], &[("kind", "asr")]))
}

/// The whole track at [url] to be saved, as the player shows it: rolling
/// captions in whole lines, and a translation YouTube does not give made
/// here (`wholePathFor`).
pub(crate) async fn whole(url: &str) -> Option<String> {
    let url = url.to_owned();
    http::runtime()
        .spawn(async move { whole_here(&url).await })
        .await
        .ok()
        .flatten()
}

async fn whole_here(url: &str) -> Option<String> {
    let in_lines = |text: String| {
        if is_asr(url) || core_cues::rolls(&text) {
            write(&line_cues(&caption_lines::lines_of(&core_cues::cues(
                &text,
            ))))
        } else {
            text
        }
    };
    let Some(source) = source_of(url) else {
        return get(url).await.ok().map(in_lines);
    };
    let original = get(&source.url).await.ok()?;
    if !translates_itself(url)
        && let Ok(text) = download(url).await
        && core_cues::may_be_written_in(&text, &source.target)
        && (core_cues::in_other_script(&source.target) || !core_cues::same_words(&text, &original))
    {
        let text = in_lines(moved(&source.url, text));
        return Some(church::apply(&text, &source.target, church::playing(), ""));
    }
    let job = Arc::new(Job::new(&source.target, &source.from));
    let rolling = is_asr(&source.url) || core_cues::rolls(&original);
    let mut plan = Plan::new(&original, rolling, job.chunk_length());
    for batch in plan.order(0).chunks(CONCURRENCY) {
        plan.run(&job, batch).await.ok()?;
    }
    Some(plan.file())
}

/// The text at [url]; the status YouTube answered with (0 when there was
/// none) when it refuses. A 429 is asked again after a pause: mpv's own
/// requests are not.
pub(crate) async fn download(url: &str) -> Result<String, u16> {
    let mut attempt = 0;
    loop {
        let answer = tokio::time::timeout(ASK_TIMEOUT, async {
            let response = http::client()
                .get(url)
                .header("User-Agent", USER_AGENT)
                .send()
                .await
                .ok()?;
            let status = response.status().as_u16();
            if status != 200 {
                return Some((status, Vec::new()));
            }
            Some((status, http::read_capped(response).await?))
        })
        .await
        .ok()
        .flatten();
        match answer {
            Some((200, body)) if !body.is_empty() => {
                return Ok(String::from_utf8_lossy(&body).into_owned());
            }
            Some((429, _)) if attempt < PAUSES.len() => {
                tokio::time::sleep(PAUSES[attempt]).await;
                attempt += 1;
            }
            Some((status, _)) => return Err(status),
            None => return Err(0),
        }
    }
}

/// The automatic captions at [speech]; in the language alone (`en` for
/// `en-US`) when YouTube has none in the language and region.
async fn heard(speech: &str) -> Result<String, u16> {
    let first = download(speech).await;
    let Err(refused) = first else {
        return first;
    };
    match param(speech, "lang").and_then(|lang| lang.split_once('-')) {
        Some((base, _)) => download(&edited(speech, &["lang"], &[("lang", base)])).await,
        None => Err(refused),
    }
}

/// The track at [url], moved to when its words are spoken where a channel's
/// own captions run ahead of the speech or behind it (TV captions typed live
/// trail the speaker; others were timed to another cut of the video).
/// YouTube's translation of a track is timed like it and moves with it.
pub(crate) async fn get(url: &str) -> Result<String, u16> {
    match source_of(url).filter(|_| file_translation(url).is_none()) {
        Some(source) => {
            // The original is had for how far it is moved, not for its text.
            let (text, _) = tokio::join!(download(url), get_original(&source.url));
            Ok(moved(&source.url, text?))
        }
        None => get_original(url).await,
    }
}

/// [text], a translation of the track at [original], moved as far as that
/// one was; as it is before the original has been had.
fn moved(original: &str, text: String) -> String {
    let by = MOVES
        .lock()
        .expect("lock poisoned by a panic")
        .get(original)
        .copied()
        .unwrap_or(0);
    if by == 0 {
        text
    } else {
        caption_sync::shifted(&text, by)
    }
}

/// [get] for a track that is not a translation.
async fn get_original(url: &str) -> Result<String, u16> {
    // A speech recognition subtitle is a file written here.
    if let Some(bytes) = crate::speech::read(url) {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    let known = MOVES
        .lock()
        .expect("lock poisoned by a panic")
        .get(url)
        .copied();
    let speech = speech_of(url).filter(|_| known.is_none());
    let (text, heard) = tokio::join!(download(url), async {
        match speech {
            Some(speech) => tokio::time::timeout(SPEECH_WAIT, heard(&speech))
                .await
                .ok()
                .and_then(Result::ok),
            None => None,
        }
    });
    let text = text?;
    let by = match (known, heard) {
        (Some(by), _) => by,
        (None, Some(heard)) => {
            let by = caption_sync::offset(&text, &heard);
            if by != 0 {
                crate::app_info!("subtitles moved by {by} ms to match the speech");
            }
            let mut moves = MOVES.lock().expect("lock poisoned by a panic");
            if moves.len() >= MOST_MOVES {
                moves.clear();
            }
            moves.insert(url.to_owned(), by);
            by
        }
        (None, None) => 0,
    };
    Ok(if by == 0 {
        text
    } else {
        caption_sync::shifted(&text, by)
    })
}

/// The cues the lines of automatic captions show in, each with the times
/// of its line.
fn line_cues(lines: &[Line]) -> Vec<Cue> {
    lines
        .iter()
        .map(|l| Cue {
            timing: format!(
                "{} --> {}",
                vtt::stamp(l.start as i64 * 1000),
                vtt::stamp(l.end as i64 * 1000)
            ),
            text: l.text.clone(),
        })
        .collect()
}

/// [cues] as a WebVTT file.
fn write(cues: &[Cue]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for cue in cues {
        out.push_str(&cue.timing);
        out.push('\n');
        out.push_str(
            &cue.text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;"),
        );
        out.push_str("\n\n");
    }
    out
}

/// The [parts] of a translation cut like [pieces], each at its piece's
/// time; an empty part's piece shows with the next one's words.
fn joined(pieces: &[Piece], parts: &[String]) -> Vec<Cue> {
    let mut out = Vec::new();
    let mut from: Option<String> = None;
    for (piece, part) in pieces.iter().zip(parts) {
        let mut times = piece.timing.split("-->");
        let first = times.next().unwrap_or_default().trim();
        let last = times.last().unwrap_or(first).trim();
        let start = from.take().unwrap_or_else(|| first.to_owned());
        if part.is_empty() {
            from = Some(start);
            continue;
        }
        out.push(Cue {
            timing: format!("{start} --> {last}"),
            text: part.clone(),
        });
    }
    out
}

/// A track's text cut into what is translated, a piece at a time, with what
/// of it is translated so far.
struct Plan {
    /// The sentences, or for automatic captions the lines, to translate.
    cues: Vec<Cue>,
    /// The cues each of them is shown in, with how wide the original is
    /// there.
    pieces: Vec<Vec<Piece>>,
    /// The sentence each cue is part of, for automatic captions.
    sentence_of: Vec<usize>,
    /// The cues of each request, as (first, after the last): line groups of
    /// one request each, so a reply that drops the line break at a
    /// request's end cannot shift every line after it.
    groups: Vec<(usize, usize)>,
    starts: Vec<i64>,
    ends: Vec<i64>,
    translated: Vec<Option<Vec<String>>>,
    /// The cues of each translated group, worked out once: the file is
    /// written again on every stretch that comes in.
    shown: Vec<Option<Vec<Cue>>>,
}

/// The groups of cues whose text is as long as [lengths] say, of about
/// [chunk] characters. The lines of one sentence go in one request, so the
/// translator reads the sentence whole, up to twice the usual length.
fn groups_of(lengths: &[usize], sentence_of: &[usize], chunk: usize) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    let mut start = 0;
    while start < lengths.len() {
        let mut end = start;
        let mut length = 0;
        while end < lengths.len()
            && (end == start
                || length + lengths[end] < chunk
                || sentence_of
                    .get(end)
                    .is_some_and(|s| Some(s) == sentence_of.get(end - 1))
                    && length + lengths[end] < 2 * chunk)
        {
            length += lengths[end] + 1;
            end += 1;
        }
        groups.push((start, end));
        start = end;
    }
    groups
}

impl Plan {
    /// What to translate in [vtt] when requests take about [chunk]
    /// characters: automatic captions in the lines they show in, so a line
    /// and its translation always say the same thing, a track's own in
    /// whole sentences, which a translation cuts back to the cues they
    /// were shown in.
    fn new(text: &str, asr: bool, chunk: usize) -> Plan {
        let (cues, pieces, sentence_of) = if asr {
            let lines = caption_lines::lines_of(&core_cues::cues(text));
            let cues = line_cues(&lines);
            let pieces = cues
                .iter()
                .map(|c| {
                    vec![Piece {
                        timing: c.timing.clone(),
                        weight: 1,
                    }]
                })
                .collect();
            (cues, pieces, lines.iter().map(|l| l.sentence).collect())
        } else {
            let plan = vtt::plan(text);
            (plan.cues, plan.pieces, Vec::new())
        };
        let lengths: Vec<usize> = cues.iter().map(|c| c.text.chars().count()).collect();
        let groups = groups_of(&lengths, &sentence_of, chunk);
        Plan {
            starts: groups
                .iter()
                .map(|&(start, _)| vtt::start_of(&cues[start].timing))
                .collect(),
            ends: groups
                .iter()
                .map(|&(_, end)| vtt::end_of(&cues[end - 1].timing))
                .collect(),
            translated: vec![None; groups.len()],
            shown: vec![None; groups.len()],
            cues,
            pieces,
            sentence_of,
            groups,
        }
    }

    /// The groups from the one playing at [now] onwards, then those before.
    fn order(&self, now: i64) -> Vec<usize> {
        let at = self.starts.iter().rposition(|&s| s <= now).unwrap_or(0);
        (at..self.groups.len()).chain(0..at).collect()
    }

    /// The groups still to do that are near enough to [now] to be needed
    /// soon, in [Plan::order].
    fn wanted(&self, now: i64) -> Vec<usize> {
        self.order(now)
            .into_iter()
            .filter(|&i| {
                self.translated[i].is_none()
                    && self.ends[i] >= now - BEHIND
                    && self.starts[i] <= now + AHEAD
            })
            .collect()
    }

    fn done(&self) -> bool {
        self.translated.iter().all(Option::is_some)
    }

    /// The cues of group [i], translated: a sentence shown as several cues
    /// has its translation cut at the places nearest to where those cues
    /// end, each part at its cue's time.
    fn cut(&self, i: usize) -> Vec<Cue> {
        let (start, end) = self.groups[i];
        let lines = self.translated[i].as_deref().unwrap_or_default();
        let mut out = Vec::new();
        for c in start..end {
            let text = lines.get(c - start).map_or("", |l| l.trim());
            let pieces = &self.pieces[c];
            if text.is_empty() {
                continue;
            }
            let whole = Cue {
                timing: self.cues[c].timing.clone(),
                text: text.to_owned(),
            };
            if pieces.len() < 2 {
                out.push(whole);
                continue;
            }
            let weights: Vec<i64> = pieces.iter().map(|p| p.weight as i64).collect();
            let parts = vtt::split_like(text, &weights);
            if parts.len() == pieces.len() {
                out.extend(joined(pieces, &parts));
            } else {
                out.push(whole);
            }
        }
        out
    }

    /// The file with everything translated so far.
    fn file(&mut self) -> String {
        for i in 0..self.groups.len() {
            if self.translated[i].is_some() && self.shown[i].is_none() {
                self.shown[i] = Some(self.cut(i));
            }
        }
        write(
            &self
                .shown
                .iter()
                .flatten()
                .flatten()
                .cloned()
                .collect::<Vec<_>>(),
        )
    }

    /// Translates groups [pieces] with [job], a few requests at a time: a
    /// long stretch is ready several times sooner, without the burst that
    /// gets a free service to answer 429.
    async fn run(&mut self, job: &Arc<Job>, pieces: &[usize]) -> Done<()> {
        let context = if self.sentence_of.is_empty() {
            CONTEXT_SENTENCES
        } else {
            2 * CONTEXT_SENTENCES
        };
        let texts = |from: usize, to: usize| -> Vec<String> {
            self.cues[from..to].iter().map(|c| c.text.clone()).collect()
        };
        let mut asks = pieces.iter().map(|&i| {
            let (start, end) = self.groups[i];
            // The sentences just before the group go along for AI to read.
            (
                i,
                texts(start, end),
                texts(start.saturating_sub(context), start),
            )
        });
        let mut running = JoinSet::new();
        let mut done = Vec::new();
        loop {
            while running.len() < CONCURRENCY
                && let Some((i, texts, before)) = asks.next()
            {
                let job = Arc::clone(job);
                running.spawn(async move {
                    job.subtitle_lines(&texts, &before)
                        .await
                        .map(|lines| (i, lines))
                });
            }
            match running.join_next().await {
                Some(answer) => done.push(answer.map_err(|_| Failure::unrecognized())??),
                None => break,
            }
        }
        for (i, lines) in done {
            self.translated[i] = Some(lines);
        }
        Ok(())
    }
}

/// The folder of the files, made empty the first time it is used: those of
/// earlier runs have expired addresses anyway.
fn folder() -> std::io::Result<PathBuf> {
    static CLEARED: Once = Once::new();
    let folder = std::env::temp_dir().join("Lumtub subtitles");
    CLEARED.call_once(|| {
        let _ = std::fs::remove_dir_all(&folder);
    });
    let mut made = std::fs::DirBuilder::new();
    made.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut made, 0o700);
    made.create(&folder)?;
    Ok(folder)
}

/// The file of the track with [key]: FNV-1a of the key names it.
fn file_of(key: &str) -> std::io::Result<PathBuf> {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    });
    Ok(folder()?.join(format!("{hash:x}.vtt")))
}

/// Writes [text] to [file] for mpv to read.
fn save(file: &Path, text: &str) -> Result<(), String> {
    vault::write_private(file, text.as_bytes()).map_err(|e| e.to_string())
}

/// A file holding the translation of [url] (a track with `tlang`), made
/// once per address and settings: the first part is written before this
/// returns, the rest follows playback.
async fn path_for(player: &Player, generation: u64, url: &str) -> Done<String> {
    let key = format!("{url}\0{}", translate::scope());
    let cell = Arc::clone(
        FILES
            .lock()
            .expect("lock poisoned by a panic")
            .entry(key.clone())
            .or_default(),
    );
    cell.get_or_try_init(|| start(player, generation, url, &key))
        .await
        .cloned()
}

/// The text of YouTube's own translation at [url], for when the service is
/// too busy: in the lines of the original when that is automatic captions,
/// so the two still go together.
async fn youtube_translation(url: &str, original: &str) -> Result<String, u16> {
    let mut text = download(url).await?;
    if let Some(of) = untranslated(url) {
        text = moved(&of, text);
    }
    if !is_asr(url) {
        return Ok(text);
    }
    let lines =
        caption_lines::translation_lines(&core_cues::cues(original), &core_cues::cues(&text));
    Ok(if lines.is_empty() {
        text
    } else {
        write(&line_cues(&lines))
    })
}

/// YouTube's own translation at [url] of an uploaded track, in the lines
/// of its original and the Church's words; translated here when YouTube
/// refuses it or gives it back untranslated.
async fn youtube_or_here(
    player: &Player,
    generation: u64,
    url: &str,
    source: &Source,
) -> Done<String> {
    keep_youtube(url, None);
    if let Ok(text) = download(url).await {
        let original = get(&source.url).await.ok();
        let untranslated = !core_cues::may_be_written_in(&text, &source.target)
            || !core_cues::in_other_script(&source.target)
                && original
                    .as_deref()
                    .is_some_and(|o| core_cues::same_words(&text, o));
        if !untranslated {
            let text = moved(&source.url, text);
            let lines = match &original {
                Some(o) if core_cues::rolls(o) => {
                    caption_lines::translation_lines(&core_cues::cues(o), &core_cues::cues(&text))
                }
                _ => Vec::new(),
            };
            let text = if lines.is_empty() {
                text
            } else {
                write(&line_cues(&lines))
            };
            let text = church::apply(&text, &source.target, church::playing(), "");
            if let Ok(file) = file_of(&format!("youtube\0{url}"))
                && save(&file, &text).is_ok()
            {
                let file = file.to_string_lossy().into_owned();
                keep_youtube(url, Some(file.clone()));
                return Ok(file);
            }
        }
    }
    path_for(player, generation, url).await
}

/// Notes that the player is given [file] as the translation of [url], or,
/// with none, that YouTube's file of it is no longer the one.
fn keep_youtube(url: &str, file: Option<String>) {
    let mut kept = YOUTUBES.lock().expect("lock poisoned by a panic");
    let Some(file) = file else {
        kept.remove(url);
        return;
    };
    if kept.len() >= MOST_MOVES {
        kept.clear();
    }
    kept.insert(url.to_owned(), file);
}

/// Makes the file of [url] and writes its first part.
async fn start(player: &Player, generation: u64, url: &str, key: &str) -> Done<String> {
    // Why a file could not be read or written is for the log only.
    let internal = |reason: String| {
        crate::app_warn!("subtitles: {reason}");
        unloaded()
    };
    let source = source_of(url).ok_or_else(unloaded)?;
    let job = Arc::new(Job::new(&source.target, &source.from));
    let original = if file_translation(url).is_some() {
        let mut text = String::new();
        std::fs::File::open(&source.url)
            .and_then(|f| f.take(MAX_SOURCE).read_to_string(&mut text))
            .map_err(|e| internal(e.kind().to_string()))?;
        text
    } else {
        get(&source.url)
            .await
            .map_err(|status| internal(format!("the track was refused (HTTP {status})")))?
    };
    let file = file_of(key).map_err(|e| internal(e.to_string()))?;
    let path = file.to_string_lossy().into_owned();
    let rolling = is_asr(&source.url) || core_cues::rolls(&original);
    let mut plan = Plan::new(&original, rolling, job.chunk_length());
    if plan.groups.is_empty() {
        save(&file, &original).map_err(internal)?;
        return Ok(path);
    }
    // Enough to start with: the piece playing now and the next few.
    let now = player.position(generation).unwrap_or(0);
    let wanted = plan.wanted(now);
    let first = if wanted.is_empty() {
        plan.order(now)
    } else {
        wanted
    };
    match plan.run(&job, &first[..first.len().min(CONCURRENCY)]).await {
        Ok(()) => {}
        // The service still refuses after its pauses: YouTube's own
        // translation, fragment by fragment, rather than none.
        Err(e) if e.busy => {
            crate::app_warn!(
                "subtitles: the translation service is busy; using YouTube's translation"
            );
            let text = youtube_translation(url, &original).await.map_err(|_| e)?;
            let text = church::apply(&text, &source.target, church::playing(), "");
            save(&file, &text).map_err(internal)?;
            return Ok(path);
        }
        Err(e) => return Err(e),
    }
    save(&file, &plan.file()).map_err(internal)?;
    if !plan.done() {
        let player = player.clone();
        http::runtime().spawn(follow(
            player,
            generation,
            (plan, job),
            file,
            key.to_owned(),
        ));
    }
    Ok(path)
}

/// Translates the rest of a track as playback reaches it, writing what is
/// done to [file] and loading the track again, until it is all done or the
/// track is no longer shown (what is translated stays in the cache, and the
/// track is followed again when it is next added).
async fn follow(
    player: Player,
    generation: u64,
    (mut plan, job): (Plan, Arc<Job>),
    file: PathBuf,
    key: String,
) {
    let handed_out = Instant::now();
    while let Some(now) = player.position(generation) {
        let pieces = plan.wanted(now);
        if pieces.is_empty() {
            tokio::time::sleep(POLL).await;
            continue;
        }
        if let Err(e) = plan.run(&job, &pieces).await {
            crate::app_debug!("subtitles: translating on failed: {e}");
            break;
        }
        if let Err(e) = save(&file, &plan.file()) {
            crate::app_debug!("subtitles: writing the translation failed: {e}");
            break;
        }
        let shown = reload(&player, generation, &file.to_string_lossy());
        (player.emit)("subtitleGrew", serde_json::json!({}));
        if plan.done() {
            return;
        }
        if !shown && handed_out.elapsed() >= GRACE {
            break;
        }
    }
    FILES.lock().expect("lock poisoned by a panic").remove(&key);
}

/// The subtitle tracks mpv loaded from [path]: id, title and language.
fn tracks_of(mpv: &Mpv, path: &str) -> Vec<(i64, String, String)> {
    let list = mpv
        .string("track-list", MAX_TRACK_LIST)
        .and_then(|text| serde_json::from_str::<Vec<serde_json::Value>>(&text).ok())
        .unwrap_or_default();
    let text = |t: &serde_json::Value, key: &str| {
        t.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    list.iter()
        .filter(|t| {
            t.get("type").and_then(serde_json::Value::as_str) == Some("sub")
                && t.get("external-filename")
                    .and_then(serde_json::Value::as_str)
                    == Some(path)
        })
        .filter_map(|t| {
            let id = t.get("id").and_then(serde_json::Value::as_i64)?;
            Some((id, text(t, "title"), text(t, "lang")))
        })
        .collect()
}

/// Loads [path], which grew, again: as the second subtitle's styled copy
/// when that is what is shown of it.
fn reload(player: &Player, generation: u64, path: &str) -> bool {
    let Some(mpv) = player.live(generation) else {
        return false;
    };
    let mut copied = false;
    for (copy, second) in [(main_copy_of(path), false), (copy_of(path), true)] {
        let Some(copy) = copy.map(|c| c.to_string_lossy().into_owned()) else {
            continue;
        };
        if tracks_of(&mpv, &copy).is_empty() {
            continue;
        }
        let kept = if second { &SECOND_SOURCE } else { &MAIN_SOURCE };
        let language = kept
            .lock()
            .expect("lock poisoned by a panic")
            .as_ref()
            .map_or_else(String::new, |s| s.1.clone());
        let source = (path.to_owned(), language);
        if second {
            style_copy(&mpv, &source);
        } else {
            main_copy(&source);
        }
        copied |= reload_track(player, generation, &copy);
        if !second {
            restyle_second(player, generation);
        }
    }
    copied || reload_track(player, generation, path)
}

/// Swaps the loaded track of [path] for the file's new contents, keeping it
/// where it was shown: main, second or not at all (mpv's `sub-reload` would
/// select it as the main one). False when no track of it is loaded.
fn reload_track(player: &Player, generation: u64, path: &str) -> bool {
    let Some(mpv) = player.live(generation) else {
        return false;
    };
    let Some((old, title, lang)) = tracks_of(&mpv, path).into_iter().next() else {
        return false;
    };
    let (main, second) = (mpv.int64("sid"), mpv.int64("secondary-sid"));
    if !mpv.command(&["sub-add", path, "auto", &title, &lang]) {
        return true;
    }
    let Some((now, ..)) = tracks_of(&mpv, path).into_iter().rfind(|t| t.0 != old) else {
        return true;
    };
    let keep = |was: Option<i64>| match was {
        Some(id) if id == old => now.to_string(),
        Some(id) => id.to_string(),
        None => "no".to_owned(),
    };
    mpv.set_property("sid", &keep(main));
    mpv.set_property("secondary-sid", &keep(second));
    mpv.command(&["sub-remove", &old.to_string()]);
    if second == Some(old) {
        place_second(&mpv);
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_second_translation_is_made_from_the_first_subtitle() {
        let second = "https://y.example/t?v=1&lang=en&tlang=fr".to_owned();
        let chinese = "https://y.example/t?v=1&lang=zh&fmt=vtt";
        assert_eq!(
            super::rebased(second.clone(), chinese),
            "https://y.example/t?v=1&lang=zh&fmt=vtt&tlang=fr"
        );
        // The first is itself translated from the same source, or another video's.
        let same = "https://y.example/t?v=1&lang=en&tlang=de";
        assert_eq!(super::rebased(second.clone(), same), second);
        let other = "https://y.example/t?v=2&lang=zh";
        assert_eq!(super::rebased(second.clone(), other), second);
    }

    use super::*;

    #[test]
    fn youtubes_own_translation_is_the_file_the_list_reads() {
        keep_youtube("https://t/made?tlang=zh", Some("a.vtt".to_owned()));
        assert_eq!(made("https://t/made?tlang=zh").as_deref(), Some("a.vtt"));
        keep_youtube("https://t/made?tlang=zh", None);
        assert_eq!(made("https://t/made?tlang=zh"), None);
    }

    #[test]
    fn a_first_subtitle_turned_off_is_forgotten() {
        let second = "https://y.example/t?v=1&lang=en&tlang=fr".to_owned();
        "https://y.example/t?v=1&lang=zh"
            .clone_into(&mut MAIN_URL.lock().expect("lock poisoned by a panic"));
        *MAIN_SOURCE.lock().expect("lock poisoned by a panic") =
            Some(("a.vtt".to_owned(), "zh".to_owned()));
        assert_ne!(from_first(second.clone()), second);
        forget_main();
        assert_eq!(from_first(second.clone()), second);
        assert!(
            MAIN_SOURCE
                .lock()
                .expect("lock poisoned by a panic")
                .is_none()
        );
    }

    const OWN: &str = "WEBVTT\n\n00:00:00.000 --> 00:00:02.000\nHello there, my\n\n00:00:02.000 --> 00:00:04.000\nfriend. How are you?\n\n00:00:10.000 --> 00:00:12.000\nFine & dandy.\n\n00:20:00.000 --> 00:20:02.000\nMuch later.\n";

    const ROLLING: &str = "WEBVTT\nKind: captions\n\n00:00:00.000 --> 00:00:03.000 align:start position:0%\n \nhello<00:00:00.500><c> everyone</c><00:00:01.000><c> welcome.</c>\n\n00:00:03.000 --> 00:00:03.010 align:start position:0%\nhello everyone welcome.\n \n\n00:00:03.010 --> 00:00:06.000 align:start position:0%\nhello everyone welcome.\nthis<00:00:04.000><c> is</c><00:00:05.000><c> a test.</c>\n";

    const TRACK: &str =
        "https://www.youtube.com/api/timedtext?v=abc&lang=en&kind=asr&fmt=vtt&tlang=zh-Hans";

    #[test]
    fn quick_restyles_run_at_most_twice_and_the_last_wins() {
        let latest = Latest::new();
        assert!(latest.push(1));
        assert_eq!(latest.next(), Some(1));
        // While that one runs.
        for size in 2..=20 {
            assert!(!latest.push(size));
        }
        assert_eq!(latest.next(), Some(20));
        assert_eq!(latest.next(), None);
        assert!(latest.push(21));
    }

    #[test]
    fn a_translation_is_told_from_its_original() {
        let source = source_of(TRACK).expect("a translation");
        assert_eq!(
            source.url,
            "https://www.youtube.com/api/timedtext?v=abc&lang=en&kind=asr&fmt=vtt"
        );
        assert_eq!(
            (source.target.as_str(), source.from.as_str()),
            ("zh-Hans", "en")
        );
        assert!(source_of(&source.url).is_none());
        assert!(source_of("https://www.youtube.com/api/timedtext?v=a&tlang=").is_none());
        assert_eq!(param("https://x/?a=1&ab=2", "ab"), Some("2"));
        assert_eq!(param("https://x/?a=1&ab=2", "b"), None);
    }

    #[test]
    fn automatic_captions_always_translate_here() {
        assert!(translates_itself(TRACK));
        assert!(!translates_itself(
            "https://www.youtube.com/api/timedtext?v=abc&lang=en&kind=asr"
        ));
        assert!(!translates_itself(
            "https://www.youtube.com/api/timedtext?v=abc&lang=en&tlang=de"
        ));
    }

    #[test]
    fn a_translation_moves_with_its_original() {
        let original = "https://www.youtube.com/api/timedtext?v=moved&lang=en";
        MOVES.lock().unwrap().insert(original.to_owned(), 1500);
        let text = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nBonjour\n".to_owned();
        assert!(moved(original, text.clone()).contains("00:00:02.500 --> 00:00:03.500"));
        assert_eq!(moved("https://y.example/other", text.clone()), text);
    }

    #[test]
    fn the_speech_of_an_uploaded_track_is_its_automatic_captions() {
        let url = "https://www.youtube.com/api/timedtext?v=abc&lang=en-US&name=x&fmt=vtt&tlang=de";
        assert_eq!(
            speech_of(url).as_deref(),
            Some("https://www.youtube.com/api/timedtext?v=abc&lang=en-US&fmt=vtt&kind=asr")
        );
        assert_eq!(speech_of(TRACK), None);
        assert_eq!(
            speech_of("https://evil.example/api/timedtext?lang=en"),
            None
        );
        assert_eq!(
            speech_of("https://www.youtube.com/api/timedtext?v=abc"),
            None
        );
    }

    #[test]
    fn requests_hold_a_chunk_and_keep_a_sentence_together() {
        let lengths = [10, 10, 10, 10];
        assert_eq!(groups_of(&lengths, &[], 25), [(0, 2), (2, 4)]);
        assert_eq!(
            groups_of(&lengths, &[], 5),
            [(0, 1), (1, 2), (2, 3), (3, 4)]
        );
        // Lines of one sentence run on up to twice the chunk.
        assert_eq!(groups_of(&lengths, &[0, 0, 0, 1], 25), [(0, 3), (3, 4)]);
        assert!(groups_of(&[], &[], 25).is_empty());
    }

    #[test]
    fn the_part_near_playback_goes_first_and_far_parts_wait() {
        let plan = Plan::new(OWN, false, 20);
        assert_eq!(plan.groups.len(), 3);
        assert_eq!(plan.order(0), [0, 1, 2]);
        assert_eq!(plan.order(11_000_000), [1, 2, 0]);
        // The last stretch is 20 minutes on: not wanted from the start.
        assert_eq!(plan.wanted(0), [0, 1]);
        assert_eq!(plan.wanted(1_195_000_000), [2]);
    }

    #[test]
    fn the_file_grows_with_what_is_translated() {
        let mut plan = Plan::new(OWN, false, 20);
        assert_eq!(plan.file(), "WEBVTT\n\n");
        plan.translated[1] = Some(vec!["好 & <好>".to_owned()]);
        assert_eq!(
            plan.file(),
            "WEBVTT\n\n00:00:10.000 --> 00:00:12.000\n好 &amp; &lt;好&gt;\n\n"
        );
        plan.translated[0] = Some(vec!["你好，我的朋友。你好吗？".to_owned()]);
        let file = plan.file();
        // A sentence of two cues is cut to them, each at its cue's time.
        let cues = vtt::cues(&file);
        assert!(cues.len() >= 2, "{file}");
        assert!(cues[0].timing.starts_with("00:00:00.000"), "{file}");
        assert!(
            cues[cues.len() - 2].timing.ends_with("00:00:04.000"),
            "{file}"
        );
        let said: String = cues
            .iter()
            .take(cues.len() - 1)
            .map(|c| c.text.as_str())
            .collect();
        assert_eq!(said.replace(' ', ""), "你好，我的朋友。你好吗？");
        assert!(!plan.done());
    }

    #[test]
    fn a_cut_with_nowhere_to_cut_shows_whole() {
        let pieces = [
            Piece {
                timing: "00:00:00.000 --> 00:00:01.000".to_owned(),
                weight: 3,
            },
            Piece {
                timing: "00:00:01.000 --> 00:00:02.000".to_owned(),
                weight: 3,
            },
            Piece {
                timing: "00:00:02.000 --> 00:00:03.000".to_owned(),
                weight: 3,
            },
        ];
        let parts = ["one".to_owned(), String::new(), "three".to_owned()];
        let cues = joined(&pieces, &parts);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].timing, "00:00:00.000 --> 00:00:01.000");
        assert_eq!(cues[1].timing, "00:00:01.000 --> 00:00:03.000");
        assert_eq!(cues[1].text, "three");
    }

    #[test]
    fn automatic_captions_are_translated_in_the_lines_they_show_in() {
        let plan = Plan::new(ROLLING, true, 1500);
        assert!(!plan.cues.is_empty());
        assert_eq!(plan.sentence_of.len(), plan.cues.len());
        assert_eq!(plan.pieces.len(), plan.cues.len());
        let said: Vec<&str> = plan.cues.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(said.join(" "), "hello everyone welcome. this is a test.");
        // Each line is its own piece, so it shows as one cue.
        assert!(plan.pieces.iter().all(|p| p.len() == 1));
    }

    #[test]
    fn a_file_is_named_by_its_key() {
        let a = file_of("a\0b").expect("a folder");
        assert_eq!(a, file_of("a\0b").expect("a folder"));
        assert_ne!(a, file_of("a\0c").expect("a folder"));
        assert_eq!(a.extension().and_then(|e| e.to_str()), Some("vtt"));
    }

    /// Google's free endpoint translates the lines of automatic captions.
    #[test]
    #[ignore = "needs the network"]
    fn automatic_captions_are_translated_through_google() {
        translate::Translate::configure("{}".into());
        let file = http::runtime().block_on(async {
            let job = Arc::new(Job::new("ja", "en"));
            let mut plan = Plan::new(ROLLING, true, job.chunk_length());
            let all: Vec<usize> = (0..plan.groups.len()).collect();
            plan.run(&job, &all).await.map_err(|e| e.message)?;
            Ok::<_, String>(plan.file())
        });
        let file = file.unwrap_or_else(|e| panic!("{e}"));
        assert!(
            file.contains("-->")
                && file.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)
                    || ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "{file}"
        );
    }
}
