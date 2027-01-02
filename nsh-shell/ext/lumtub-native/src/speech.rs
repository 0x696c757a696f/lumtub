//! 语音识别 (lib/speech_subtitles.dart, `recognizeSpeech` in
//! lib/app/subtitle_actions.dart): subtitles for a video that has none,
//! from its audio sent to the service set up under 翻译与 AI. yt-dlp saves
//! the smallest audio stream, the core cuts a long one by whole clusters,
//! each part goes to the service, and the timed text becomes WebVTT through
//! the core. The subtitles are kept in `data/lumtub.db`, marked as
//! machine-made, so a video is sent once, and a copy is written for the
//! player, which loads it as the video's last subtitle.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumtub_database::store_texts;
use lumtub_subtitle::insights;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::local_video;
use crate::search::is_video_id;
use crate::speech_service::{Audio, Recognizer};
use crate::stream::{self, Subtitle};
use crate::subtitles;
use crate::translate::speech_now;
use crate::translate_lang::{ALL, Lang};
use crate::youtube::{message, on_core};
use crate::{proxy, ytdlp};

/// What one request may carry: the services take 25 MB at most.
const PART_BYTES: u64 = 20 * 1024 * 1024;
/// About ten minutes of the smallest audio YouTube serves (50 kbit/s Opus):
/// short requests answer before a read times out and run side by side.
const PART_SECONDS: f64 = 600.0;
/// Parts sent at once: twice as fast without the burst a free tier answers
/// with 429.
const AT_ONCE: usize = 2;
/// The longest the audio is fetched for.
const FETCH_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Recognized subtitles kept in lumtub.db.
const KEPT_IN_DB: usize = 500;
/// The origins recognized subtitles are kept under.
const ORIGINS: [&str; 2] = ["machine-local", "machine-cloud"];
/// The largest subtitle file of an earlier version that is taken in.
const MOST_OLD: u64 = 4 << 20;
/// The most of a subtitle file read back.
const MOST_VTT: u64 = 16 << 20;

/// Where recognition has got: 0 for nothing, 1 fetching the audio, 2
/// recognizing; the parts done and all.
static PROGRESS: Mutex<(u8, usize, usize)> = Mutex::new((0, 0, 0));
static BUSY: AtomicBool = AtomicBool::new(false);

fn set_progress(stage: u8, done: usize, total: usize) {
    *PROGRESS.lock().expect("lock poisoned by a panic") = (stage, done, total);
}

/// Holds the one recognition at a time, and ends its progress.
struct Running;

impl Running {
    fn start() -> Option<Running> {
        BUSY.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Running)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        set_progress(0, 0, 0);
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Where the subtitle files the player loads are written.
fn folder() -> Option<PathBuf> {
    Some(ytdlp::app_root()?.join("cache").join("speech-subtitles"))
}

/// The subtitle file at [url], when it is one of this module's: its bytes.
pub(crate) fn read(url: &str) -> Option<Vec<u8>> {
    read_from(&folder()?, url)
}

fn read_from(folder: &Path, url: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let path = Path::new(url);
    let ours = path.starts_with(folder)
        && path
            .components()
            .all(|c| !matches!(c, std::path::Component::ParentDir));
    if !ours {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MOST_VTT)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// yt-dlp's arguments that save the smallest audio stream of [id] to
/// [folder] and print its length and path.
fn arguments(id: &str, folder: &Path, cache: &Path, deno: Option<&Path>) -> Vec<String> {
    let mut args: Vec<String> = [
        "--no-warnings",
        "--no-playlist",
        "--no-progress",
        "--no-part",
        // Left as YouTube sends it, which the core cuts.
        "--fixup",
        "never",
        "--cache-dir",
    ]
    .map(str::to_owned)
    .into();
    args.push(cache.to_string_lossy().into_owned());
    if let Some(deno) = deno {
        args.push("--js-runtimes".to_owned());
        args.push(format!("deno:{}", deno.display()));
    }
    args.extend(
        [
            "--extractor-retries",
            "3",
            "--format",
            "wa[acodec=opus]/wa/ba",
            "--output",
        ]
        .map(str::to_owned),
    );
    args.push(folder.join("audio.%(ext)s").to_string_lossy().into_owned());
    args.extend(["--print", "after_move:%(duration)s|%(filepath)s", "--"].map(str::to_owned));
    args.push(format!("https://www.youtube.com/watch?v={id}"));
    args
}

/// The seconds and the path in what yt-dlp printed: the last line with a
/// `|`.
fn printed(output: &str) -> Option<(f64, PathBuf)> {
    let line = output.lines().rev().find(|l| l.contains('|'))?;
    let (seconds, path) = line.split_once('|')?;
    let path = path.trim();
    (!path.is_empty()).then(|| (seconds.trim().parse().unwrap_or(0.0), PathBuf::from(path)))
}

/// In how many parts audio of [bytes] and [seconds] is sent.
fn part_count(bytes: u64, seconds: f64) -> usize {
    let by_size = bytes.div_ceil(PART_BYTES) as usize;
    let by_length = (seconds / PART_SECONDS).ceil().max(0.0) as usize;
    by_size.max(by_length).max(1)
}

fn cannot_download() -> String {
    message("Could not download this video's audio", &[])
}

/// Removes what an earlier try left of the audio, which yt-dlp (with
/// `--no-part`) would take as already downloaded.
async fn remove_audio(folder: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(folder).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        if entry.file_name().to_string_lossy().starts_with("audio.") {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

/// The audio of video [id] in [folder], in parts each of [PART_BYTES] or
/// less: their files and where each starts in the video, in seconds.
async fn fetch(id: &str, folder: &Path) -> Result<Vec<(PathBuf, f64)>, String> {
    tokio::fs::create_dir_all(folder)
        .await
        .map_err(|_| cannot_download())?;
    // What an earlier try fetched.
    let marker = folder.join("audio.txt");
    let kept = tokio::fs::read_to_string(&marker)
        .await
        .ok()
        .and_then(|text| printed(&text))
        .filter(|(_, path)| path.is_file());
    let (seconds, audio) = match kept {
        Some(found) => found,
        None => {
            remove_audio(folder).await;
            let tools = ytdlp::tools().await?;
            let route = proxy::route().await;
            let mut command = tools.command(route.ytdlp.as_deref());
            command.args(arguments(id, folder, &tools.cache, tools.deno.as_deref()));
            let (status, out, _) = ytdlp::output(command, FETCH_TIMEOUT).await?;
            let text = String::from_utf8_lossy(&out).into_owned();
            let found = printed(&text).filter(|_| status.success());
            let Some(found) = found else {
                remove_audio(folder).await;
                return Err(cannot_download());
            };
            let _ = tokio::fs::write(&marker, format!("{}|{}", found.0, found.1.display())).await;
            found
        }
    };
    let size = tokio::fs::metadata(&audio)
        .await
        .map_err(|_| cannot_download())?
        .len();
    let count = part_count(size, seconds);
    if count <= 1 {
        return Ok(vec![(audio, 0.0)]);
    }
    let every = (seconds / count as f64).ceil() + 1.0;
    let stem = folder.join("part").to_string_lossy().into_owned();
    let input = audio.to_string_lossy().into_owned();
    let cut = tokio::task::spawn_blocking(move || lumtub_downloads::cut::cut(&input, &stem, every))
        .await
        .map_err(|_| message("Could not split the audio", &[]))?;
    match cut {
        Ok(parts) => Ok(parts
            .into_iter()
            .map(|p| (PathBuf::from(p.path), p.start))
            .collect()),
        Err(e) => {
            crate::app_warn!("speech recognition: the audio was not cut: {e}");
            Err(message("Could not split the audio", &[]))
        }
    }
}

/// What a recognized part holds: where it starts in the video (in
/// milliseconds) and its Whisper-shaped answer.
type Heard = (u64, Value);

/// Each of [parts] recognized, [AT_ONCE] at a time, in order.
async fn recognize_parts(
    recognizer: &Recognizer,
    parts: Vec<(PathBuf, f64)>,
    language: Option<&str>,
) -> Result<Vec<Heard>, String> {
    let total = parts.len();
    set_progress(2, 0, total);
    let permits = Arc::new(Semaphore::new(AT_ONCE));
    let mut tasks = JoinSet::new();
    // Set by the first part that fails: no further part is sent.
    let failed = Arc::new(AtomicBool::new(false));
    for (i, (path, start)) in parts.into_iter().enumerate() {
        let (recognizer, permits) = (recognizer.clone(), Arc::clone(&permits));
        let language = language.map(str::to_owned);
        let failed = Arc::clone(&failed);
        tasks.spawn(async move {
            let _turn = permits.acquire().await;
            let offset = (start * 1000.0).round().max(0.0) as u64;
            if failed.load(Ordering::Relaxed) {
                return (i, Ok(None));
            }
            let heard = async {
                let bytes = tokio::fs::read(&path)
                    .await
                    .map_err(|_| cannot_download())?;
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let answer = recognizer
                    .transcribe(
                        &Audio {
                            name: &name,
                            bytes: &bytes,
                        },
                        language.as_deref(),
                    )
                    .await?;
                recognizer.segments(&answer)
            }
            .await;
            if heard.is_err() {
                failed.store(true, Ordering::Relaxed);
            }
            (i, heard.map(|answer| Some((offset, answer))))
        });
    }
    every_part(tasks, total).await
}

/// Waits for every task, a failed one's neighbours too, so that each removes
/// what it left with the service; then the parts in order, or the first
/// failure. A part not sent because of that failure answers none.
async fn every_part<T: Clone + 'static>(
    mut tasks: JoinSet<(usize, Result<Option<T>, String>)>,
    total: usize,
) -> Result<Vec<T>, String> {
    let mut parts: Vec<Option<T>> = vec![None; total];
    let mut done = 0;
    let mut failure = None;
    while let Some(finished) = tasks.join_next().await {
        match finished
            .map_err(|_| message("Speech recognition was cancelled", &[]))
            .and_then(|(i, part)| part.map(|part| (i, part)))
        {
            Ok((i, part)) => {
                parts[i] = part;
                done += 1;
                set_progress(2, done, total);
            }
            Err(e) => {
                failure.get_or_insert(e);
            }
        }
    }
    match failure {
        Some(e) => Err(e),
        None => Ok(parts.into_iter().flatten().collect()),
    }
}

/// WebVTT of the answers to each part, by the core.
fn vtt_of(heard: &[Heard]) -> String {
    let parts: Vec<Value> = heard
        .iter()
        .map(|(offset, answer)| json!({"offset": offset, "segments": answer["segments"]}))
        .collect();
    insights::speech_vtt(&json!({"parts": parts}))
}

/// A language tag for what Whisper calls the language it heard ("english"
/// from OpenAI, "English" from Groq, or a tag already).
fn language_tag(language: Option<&Value>) -> Option<String> {
    let name = language?.as_str()?.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    if name.len() <= 3 && name.bytes().all(|b| b.is_ascii_lowercase()) && name.len() >= 2 {
        return Some(name);
    }
    WHISPER_LANGUAGES
        .iter()
        .find(|(english, _)| *english == name)
        .map(|(_, tag)| (*tag).to_owned())
}

const WHISPER_LANGUAGES: [(&str, &str); 35] = [
    ("english", "en"),
    ("chinese", "zh"),
    ("japanese", "ja"),
    ("korean", "ko"),
    ("spanish", "es"),
    ("french", "fr"),
    ("german", "de"),
    ("russian", "ru"),
    ("portuguese", "pt"),
    ("italian", "it"),
    ("dutch", "nl"),
    ("arabic", "ar"),
    ("hindi", "hi"),
    ("turkish", "tr"),
    ("vietnamese", "vi"),
    ("thai", "th"),
    ("indonesian", "id"),
    ("malay", "ms"),
    ("polish", "pl"),
    ("ukrainian", "uk"),
    ("swedish", "sv"),
    ("czech", "cs"),
    ("greek", "el"),
    ("hebrew", "he"),
    ("persian", "fa"),
    ("finnish", "fi"),
    ("danish", "da"),
    ("norwegian", "no"),
    ("hungarian", "hu"),
    ("romanian", "ro"),
    ("tagalog", "tl"),
    ("cantonese", "yue"),
    ("bengali", "bn"),
    ("tamil", "ta"),
    ("urdu", "ur"),
];

/// The file the player loads for video [id]'s subtitles in [language].
fn file_for(id: &str, language: &str, vtt: &str) -> Option<String> {
    write_in(&folder()?, id, language, vtt)
}

fn write_in(folder: &Path, id: &str, language: &str, vtt: &str) -> Option<String> {
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join(format!("{id}.{language}.vtt"));
    std::fs::write(&path, vtt).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// Whether [language] is fit to be part of a file name.
fn plain_tag(language: &str) -> bool {
    !language.is_empty()
        && language.len() <= 35
        && language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The languages a speech subtitle in [language] is offered translated into.
fn targets(language: &str) -> impl Iterator<Item = &'static Lang> {
    let own = subtitles::spoken(language);
    ALL.iter()
        .filter(move |l| subtitles::spoken(l.youtube) != own)
}

/// Place [n] of the speech subtitle at [path] and its translations: the file
/// itself first, then `Speech.translations` in order.
pub(crate) fn address(path: &str, n: usize) -> Option<String> {
    let Some(n) = n.checked_sub(1) else {
        return Some(path.to_owned());
    };
    let target = targets(local_video::language_of(path)).nth(n)?;
    Some(format!("{path}?tlang={}", target.youtube))
}

/// The subtitle in [language] at [path] the player loads for the video
/// playing as [source], listed after its others.
fn listed(source: f64, language: &str, path: String) -> Option<Subtitle> {
    stream::set_speech(source as u64, path).then(|| entry(language))
}

/// How a speech subtitle in [language] is listed.
fn entry(language: &str) -> Subtitle {
    Subtitle {
        language: language.to_owned(),
        name: String::new(),
        kind: "speech".to_owned(),
    }
}

/// The speech subtitle kept for video [id]: its language and the file
/// written for it. Reads the database: not for the UI thread.
pub(crate) fn kept(id: &str) -> Option<(String, String)> {
    let db = crate::summary::database()?;
    let origins = ORIGINS.map(str::to_owned);
    let (language, body) = store_texts::transcripts(&db, id, &origins)
        .map_err(|e| crate::app_warn!("speech recognition: could not read lumtub.db: {e:?}"))
        .ok()?
        .into_iter()
        .find(|t| plain_tag(&t.lang))
        .map(|t| (t.lang, t.body))
        .or_else(|| moved_in(&db, id))?;
    let path = file_for(id, &language, &body)?;
    Some((language, path))
}

/// The 语音识别 of video [id] as it is made and kept.
async fn make(
    id: String,
    source: f64,
    spoken: String,
    recognizer: Recognizer,
) -> Result<Subtitle, String> {
    let hint = spoken
        .split('-')
        .next()
        .map(str::to_lowercase)
        .filter(|l| !l.is_empty() && plain_tag(l));
    let _running = Running::start()
        .ok_or_else(|| message("Another video is being recognized, please wait", &[]))?;
    let folder = ytdlp::app_root()
        .ok_or_else(cannot_download)?
        .join("cache")
        .join(format!("speech-{id}"));
    set_progress(1, 0, 0);
    let done = async {
        let parts = fetch(&id, &folder).await?;
        let heard = recognize_parts(&recognizer, parts, hint.as_deref()).await?;
        let vtt = vtt_of(&heard);
        if !vtt.contains("-->") {
            return Err(message("No speech was recognized", &[]));
        }
        let answered = heard
            .first()
            .and_then(|(_, answer)| language_tag(answer.get("language")));
        let language = label(&spoken, answered.or(hint));
        crate::app_info!("speech recognition: {id} in {} part(s)", heard.len());
        if let Some(db) = crate::summary::database()
            && let Err(e) = store_texts::put_transcript(
                &db,
                &id,
                &language,
                "machine-cloud",
                &recognizer.model,
                &vtt,
                KEPT_IN_DB,
            )
        {
            crate::app_warn!("speech recognition: could not keep subtitles in lumtub.db: {e:?}");
        }
        let path = file_for(&id, &language, &vtt)
            .ok_or_else(|| message("Speech recognition failed: {0}", &["no place to save"]))?;
        // The summary of a video made from its description alone is made
        // again from what was said.
        crate::summary::forget(&id);
        // The player may hold another video by now: what was made is kept
        // and answered all the same.
        Ok(listed(source, &language, path).unwrap_or_else(|| entry(&language)))
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&folder).await;
    done
}

/// The language the subtitles are listed under: the video's own tag when it
/// states one, which keeps the Chinese script, else what was [heard].
fn label(spoken: &str, heard: Option<String>) -> String {
    plain_tag(spoken)
        .then(|| spoken.to_owned())
        .or(heard)
        .unwrap_or_else(|| "und".to_owned())
}

/// Takes the subtitles of video [id] that versions before lumtub.db kept as
/// `speech/<id>.<language>.vtt` beside it into [db]; the language and text.
fn moved_in(db: &str, id: &str) -> Option<(String, String)> {
    let folder = Path::new(db).parent()?.join("speech");
    let prefix = format!("{id}.");
    let (path, language) = std::fs::read_dir(folder).ok()?.find_map(|entry| {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        let language = name.strip_prefix(&prefix)?.strip_suffix(".vtt")?;
        plain_tag(language).then(|| (entry.path(), language.to_owned()))
    })?;
    if std::fs::metadata(&path).ok()?.len() > MOST_OLD {
        return None;
    }
    let body = std::fs::read_to_string(&path).ok()?;
    match store_texts::put_transcript(db, id, &language, "machine-cloud", "", &body, KEPT_IN_DB) {
        Ok(_) => {
            let _ = std::fs::remove_file(&path);
        }
        Err(e) => crate::app_warn!("speech recognition: could not keep subtitles: {e:?}"),
    }
    Some((language, body))
}

/// 语音识别 for TSX.
#[module]
pub struct Speech;

#[module]
impl Speech {
    /// Whether the speech recognition service has its address, model and
    /// key.
    pub fn can() -> bool {
        speech_now().is_some()
    }

    /// Where recognition has got: [stage, done, total]; the stage is 0 when
    /// none runs, 1 while the audio is fetched and 2 while its parts are
    /// recognized.
    pub fn progress() -> Vec<f64> {
        let (stage, done, total) = *PROGRESS.lock().expect("lock poisoned by a panic");
        vec![f64::from(stage), done as f64, total as f64]
    }

    /// The subtitles kept for video [id] playing as [source] (`Playable.source`),
    /// listed after the video's own when it has none; none otherwise.
    pub fn saved(id: String, source: f64) -> Option<Subtitle> {
        if !is_video_id(&id) || stream::addresses(source as u64)?.subtitle(0).is_some() {
            return None;
        }
        let (language, path) = kept(&id)?;
        listed(source, &language, path)
    }

    /// The translations listed after the speech subtitle in `language`.
    pub fn translations(language: String) -> Vec<Subtitle> {
        targets(&language)
            .map(|l| Subtitle {
                language: l.youtube.to_owned(),
                name: String::new(),
                kind: "translated".to_owned(),
            })
            .collect()
    }

    /// Makes subtitles for video [id] playing as [source], in the language
    /// `spoken` when known (`Playable.language`), from its audio
    /// and lists them after the others; rejects with a message to show.
    /// The audio goes to the service only now, when asked.
    pub async fn recognize(id: String, source: f64, spoken: String) -> Result<Subtitle, String> {
        if !is_video_id(&id) {
            return Err(message("No video is playing", &[]));
        }
        let Some(recognizer) = speech_now() else {
            return Err(message(
                "Set up the speech recognition service and key under Translation & AI first",
                &[],
            ));
        };
        on_core(make(id, source, spoken, recognizer)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_videos_own_tag_names_the_recognized_subtitles() {
        assert_eq!(label("zh-Hant", Some("zh".to_owned())), "zh-Hant");
        assert_eq!(label("", Some("ja".to_owned())), "ja");
        assert_eq!(label("", None), "und");
    }

    #[test]
    fn yt_dlp_saves_the_smallest_audio_and_prints_where() {
        let args = arguments(
            "dQw4w9WgXcQ",
            Path::new("/c/speech-x"),
            Path::new("/c/yt"),
            Some(Path::new("/d/deno")),
        );
        let at = |name: &str| args.iter().position(|a| a == name).unwrap();
        assert_eq!(args[at("--format") + 1], "wa[acodec=opus]/wa/ba");
        assert_eq!(args[at("--fixup") + 1], "never");
        assert_eq!(args[at("--cache-dir") + 1], "/c/yt");
        assert_eq!(args[at("--js-runtimes") + 1], "deno:/d/deno");
        assert!(args[at("--output") + 1].ends_with("audio.%(ext)s"));
        assert_eq!(
            args[at("--print") + 1],
            "after_move:%(duration)s|%(filepath)s"
        );
        assert_eq!(
            args[at("--") + 1],
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert_eq!(at("--") + 2, args.len());
        assert!(args.contains(&"--no-part".to_owned()));
        let bare = arguments("x", Path::new("/f"), Path::new("/c"), None);
        assert!(!bare.contains(&"--js-runtimes".to_owned()));
    }

    #[test]
    fn the_printed_line_gives_the_length_and_the_file() {
        assert_eq!(
            printed("noise\n123.5|/f/audio.webm\n"),
            Some((123.5, PathBuf::from("/f/audio.webm")))
        );
        assert_eq!(
            printed("NA|C:\\f\\audio.m4a"),
            Some((0.0, PathBuf::from("C:\\f\\audio.m4a")))
        );
        assert_eq!(printed("no line"), None);
        assert_eq!(printed("5|"), None);
    }

    #[test]
    fn audio_is_cut_by_size_and_by_length() {
        assert_eq!(part_count(5 << 20, 300.0), 1);
        assert_eq!(part_count(5 << 20, 601.0), 2);
        assert_eq!(part_count(41 << 20, 100.0), 3);
        assert_eq!(part_count(0, 0.0), 1);
        assert_eq!(part_count(10 << 20, 3600.0), 6);
    }

    #[test]
    fn a_language_is_named_by_its_tag() {
        let tag = |v: Value| language_tag(Some(&v));
        assert_eq!(tag(json!("english")), Some("en".into()));
        assert_eq!(tag(json!("Chinese")), Some("zh".into()));
        assert_eq!(tag(json!(" yue ")), Some("yue".into()));
        assert_eq!(tag(json!("de")), Some("de".into()));
        assert_eq!(tag(json!("klingon")), None);
        assert_eq!(tag(json!("")), None);
        assert_eq!(tag(json!(3)), None);
        assert_eq!(language_tag(None), None);
    }

    #[test]
    fn the_parts_become_one_subtitle_file() {
        let heard = vec![
            (
                0,
                json!({"segments": [{"start": 0.0, "end": 2.5, "text": " Hello there. "}]}),
            ),
            (
                600_000,
                json!({"segments": [{"start": 1.0, "end": 3.0, "text": "Again."}]}),
            ),
        ];
        let vtt = vtt_of(&heard);
        assert!(vtt.starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:02.500\nHello there.\n\n"));
        assert!(vtt.contains("00:10:01.000 --> 00:10:03.000\nAgain."));
        assert!(!vtt_of(&[]).contains("-->"));
    }

    #[test]
    fn file_names_hold_plain_tags_only() {
        assert!(plain_tag("zh-Hans") && plain_tag("und"));
        assert!(!plain_tag("") && !plain_tag("../x") && !plain_tag("a/b") && !plain_tag("a b"));
    }

    #[test]
    fn one_recognition_runs_at_a_time() {
        let first = Running::start().expect("free");
        assert!(Running::start().is_none());
        set_progress(2, 1, 3);
        drop(first);
        assert_eq!(*PROGRESS.lock().unwrap(), (0, 0, 0));
        drop(Running::start().expect("free again"));
    }

    #[test]
    fn a_failed_part_leaves_the_others_to_finish() {
        let cleaned = Arc::new(AtomicBool::new(false));
        let done = lumtub_net::http::runtime().block_on(async {
            let mut tasks = JoinSet::new();
            tasks.spawn(async { (0, Err::<Option<()>, _>("first".to_owned())) });
            let cleaned = Arc::clone(&cleaned);
            tasks.spawn(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                cleaned.store(true, Ordering::SeqCst);
                (1, Err("second".to_owned()))
            });
            every_part(tasks, 2).await
        });
        assert_eq!(done, Err("first".to_owned()));
        assert!(cleaned.load(Ordering::SeqCst));
    }

    #[test]
    fn only_the_players_own_files_are_read_back() {
        let root = std::env::temp_dir().join(format!("lumtub-speech-{}", std::process::id()));
        let path = write_in(&root, "abcdefghijk", "en", "WEBVTT\n\n").unwrap();
        assert_eq!(read_from(&root, &path), Some(b"WEBVTT\n\n".to_vec()));
        assert!(read_from(&root, "https://x.example/a.vtt").is_none());
        assert!(read_from(&root, "/etc/passwd").is_none());
        let outside = format!("{}/../x", root.display());
        assert!(read_from(&root, &outside).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_speech_subtitle_is_offered_translated() {
        let path = "/s/abc.en.vtt";
        assert_eq!(address(path, 0).as_deref(), Some(path));
        let first = address(path, 1).unwrap();
        assert_eq!(first, "/s/abc.en.vtt?tlang=zh-Hans");
        assert!(crate::subtitle_files::translates_itself(&first));
        assert!(targets("en").all(|l| l.youtube != "en"));
    }
}
