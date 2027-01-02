//! Words and lines read aloud (lib/learning/word_voice.dart and
//! `sayAloud` in lib/app/learning_actions.dart): the voice services, the
//! sound files they make, each made once, and the player they play on.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine;
use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::learning_license::hex;
use crate::wander::core;
use crate::youtube::message;

/// The neural voice of each language, by the name Azure and Edge's online
/// voices share (`WordVoice.azureVoices`).
const NEURAL_VOICES: [(&str, &str); 15] = [
    ("en", "en-US-JennyNeural"),
    ("zh", "zh-CN-XiaoxiaoNeural"),
    ("ja", "ja-JP-NanamiNeural"),
    ("ko", "ko-KR-SunHiNeural"),
    ("es", "es-ES-ElviraNeural"),
    ("fr", "fr-FR-DeniseNeural"),
    ("de", "de-DE-KatjaNeural"),
    ("it", "it-IT-ElsaNeural"),
    ("ru", "ru-RU-SvetlanaNeural"),
    ("pl", "pl-PL-ZofiaNeural"),
    ("pt", "pt-BR-FranciscaNeural"),
    ("pt-BR", "pt-BR-FranciscaNeural"),
    ("pt-PT", "pt-PT-RaquelNeural"),
    ("es-ES", "es-ES-ElviraNeural"),
    ("es-MX", "es-MX-DaliaNeural"),
];

const FAILED: &str = "Could not read it aloud: {0}";
/// The most a voice service's reply may hold, in bytes.
const MAX_VOICE: usize = 4 << 20;
/// How long a voice service may take.
const VOICE_TIME: Duration = Duration::from_secs(20);
/// The sound files kept in `cache/word-sounds`, the newest, and the most
/// bytes they may take together.
const SOUNDS_KEEP: usize = 1000;
const SOUNDS_BYTES: u64 = 100 << 20;
/// How long a sound file is kept after it was made.
const SOUNDS_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What reading aloud came to; both empty when the voice chosen reads it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Said {
    /// What went wrong, when nothing is heard.
    pub problem: String,
    /// What to know though it is read: another voice does, said once.
    pub note: String,
}

/// Why a service did not read a text (`VoiceException`).
#[derive(Debug, Clone, PartialEq)]
enum Silent {
    /// It has no voice for the language.
    NoVoice,
    Because(String),
}

impl From<&str> for Silent {
    fn from(why: &str) -> Self {
        Silent::Because(why.to_owned())
    }
}

impl Silent {
    /// The sentence to show, when `service` was asked.
    fn problem(self, service: &str) -> String {
        match self {
            Silent::NoVoice if matches!(service, "edge" | "system") => message(
                "This computer has no voice for this language. Add one in the system settings, or pick an online voice in the learning pack settings.",
                &[],
            ),
            Silent::NoVoice => message("This voice service has no voice for this language", &[]),
            Silent::Because(why) => message(FAILED, &[&why]),
        }
    }
}

/// Whether the user was told that Edge's voices are out of reach.
static EDGE_TOLD: AtomicBool = AtomicBool::new(false);

/// `language` as the subtitles' region says it, by their language tags
/// `heard` (`pt-PT`, `es-419`): Portuguese from Portugal or Brazil, Spanish
/// from Spain or Latin America. With no region in them, Brazil and Latin
/// America, whose videos YouTube has most of.
pub(crate) fn variant_of<'a>(language: &'a str, heard: &[String]) -> &'a str {
    if !matches!(language, "pt" | "es") {
        return language;
    }
    let region = heard.iter().find_map(|tag| {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let region = tag.strip_prefix(language)?.strip_prefix('-')?;
        Some(region.to_owned())
    });
    match (language, region.as_deref()) {
        ("pt", Some("pt" | "ao" | "mz")) => "pt-PT",
        ("pt", _) => "pt-BR",
        (_, Some("es")) => "es-ES",
        _ => "es-MX",
    }
}

/// Reads `text` in `language` aloud with the voice `service`, on a player of
/// its own. When Edge's voices cannot be reached, Lumtub's server reads it,
/// or else the computer's own voice, which is said once a run.
pub(crate) async fn say(
    text: &str,
    language: &str,
    service: &str,
    folder: &Path,
    volume: f64,
) -> Said {
    let mut note = String::new();
    let mut made = sound(text, language, service, folder).await;
    if service == "edge"
        && let Err(why) = &made
    {
        crate::app_warn!("Edge's voices did not read a text in {language}: {why:?}");
        // A language Edge has no voice for goes straight to the computer's.
        let unreached = match why {
            Silent::NoVoice => None,
            Silent::Because(why) => Some(why.clone()),
        };
        if unreached.is_some() {
            made = sound(text, language, "lumtub", folder).await;
        }
        if made.is_err() {
            made = sound(text, language, "system", folder).await;
            if made.is_ok()
                && let Some(why) = unreached
                && !EDGE_TOLD.swap(true, Ordering::Relaxed)
            {
                note = message(
                    "Edge's online voices can't be reached right now ({0}), so this computer's voice read it.",
                    &[&why],
                );
            }
        }
    }
    let file = match made {
        Ok(file) => file,
        Err(why) => {
            crate::app_warn!("The {service} voice did not read a text in {language}: {why:?}");
            return Said {
                problem: why.problem(service),
                note: String::new(),
            };
        }
    };
    let problem = http::runtime()
        .spawn_blocking(move || {
            let problem = play(&file, volume);
            if problem.is_empty() && !decodes() {
                // Made again the next time rather than kept as it is.
                let _ = std::fs::remove_file(&file);
                return message(FAILED, &["the sound could not be played"]);
            }
            problem
        })
        .await
        .unwrap_or_else(|_| message(FAILED, &["stopped"]));
    if !problem.is_empty() {
        crate::app_warn!("Could not play the sound of a text in {language}");
        note.clear();
    }
    Said { problem, note }
}

/// The sound file of `text` in `language` from `service` in `folder`, made
/// when it is not kept from before.
async fn sound(
    text: &str,
    language: &str,
    service: &str,
    folder: &Path,
) -> Result<PathBuf, Silent> {
    let file = sound_file(folder, service, language, text);
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 0) {
        return Ok(file);
    }
    let bytes = match service {
        "edge" | "system" => None,
        "azure" | "google" | "lumtub" => Some(cloud_voice(service, text, language).await?),
        _ => return Err("this voice service is not set up here".into()),
    };
    let edge = service == "edge";
    let (text, language) = (text.to_owned(), language.to_owned());
    let folder = folder.to_owned();
    http::runtime()
        .spawn_blocking(move || {
            let _ = std::fs::create_dir_all(&folder);
            match bytes {
                // Written whole, so a stop half way never leaves a file
                // the check above would take for a sound.
                Some(bytes) => {
                    let _ = lumtub_settings::learning_backup::write_atomic(&file, &bytes, None);
                }
                None if edge => edge_voice(&text, &language, &file)?,
                None => computer_voice(&text, &language, &file)?,
            }
            if std::fs::metadata(&file).map_or(0, |m| m.len()) < 100 {
                let _ = std::fs::remove_file(&file);
                return Err("the voice gave no sound".into());
            }
            trim_sounds(&folder, &file);
            Ok(file)
        })
        .await
        .unwrap_or_else(|_| Err("stopped".into()))
}

/// Writes `text` read by Edge's online voices to `out`.
fn edge_voice(text: &str, language: &str, out: &Path) -> Result<(), Silent> {
    let name = neural_voice(language)?;
    let answer = core(
        lumtub_learning::edge_tts::lumtub_speak_online,
        &json!({"text": text, "voice": name, "out": out.to_string_lossy()}),
    );
    answer["error"].as_str().map_or(Ok(()), |e| Err(e.into()))
}

/// Writes `text` read by the computer's own voice to `out`; a region it has
/// no voice for (pt-PT) is read by any of the language's.
fn computer_voice(text: &str, language: &str, out: &Path) -> Result<(), Silent> {
    let base = language.split('-').next().unwrap_or(language);
    let mut why = Silent::NoVoice;
    let other = (base != language).then_some(base);
    for language in [Some(language), other].into_iter().flatten() {
        let answer = core(
            lumtub_learning::speech::lumtub_speak,
            &json!({"text": text, "language": language, "out": out.to_string_lossy()}),
        );
        match answer["error"].as_str() {
            None => return Ok(()),
            Some("no voice") => {}
            Some(other) => {
                why = other.into();
                break;
            }
        }
    }
    Err(why)
}

fn neural_voice(language: &str) -> Result<&'static str, Silent> {
    NEURAL_VOICES
        .iter()
        .find(|(l, _)| *l == language)
        .map(|(_, name)| *name)
        .ok_or(Silent::NoVoice)
}

/// Lumtub's server, once it was found.
static SERVER: Mutex<Option<String>> = Mutex::new(None);

async fn server() -> Option<String> {
    if let Some(known) = SERVER.lock().expect("lock poisoned by a panic").clone() {
        return Some(known);
    }
    let found = crate::learning::server().await?;
    *SERVER.lock().expect("lock poisoned by a panic") = Some(found.clone());
    Some(found)
}

/// `text` read by a service on the network, as MP3: Azure's or Google's
/// voices with the learner's key (`WordVoice._azure`, `_google`), or
/// Lumtub's server (`_lumtub`).
async fn cloud_voice(service: &str, text: &str, language: &str) -> Result<Vec<u8>, Silent> {
    let keys = crate::translate_store::keys();
    let key = |name: &str| keys.get(name).map(|k| k.trim()).unwrap_or_default();
    let (who, request) = match service {
        "azure" => {
            let (secret, region) = (key("azure-tts"), key("azure-tts-region"));
            if secret.is_empty() || region.is_empty() {
                return Err("Azure key or region missing".into());
            }
            let name = neural_voice(language)?;
            if !region
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            {
                return Err("Azure region looks wrong".into());
            }
            let escaped = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let ssml = format!(
                "<speak version=\"1.0\" xml:lang=\"{}\"><voice name=\"{name}\">{escaped}</voice></speak>",
                &name[..5]
            );
            let request = http::client()
                .post(format!(
                    "https://{region}.tts.speech.microsoft.com/cognitiveservices/v1"
                ))
                .header("Ocp-Apim-Subscription-Key", secret)
                .header("Content-Type", "application/ssml+xml")
                .header(
                    "X-Microsoft-OutputFormat",
                    "audio-24khz-48kbitrate-mono-mp3",
                )
                .header("User-Agent", "Lumtub")
                .body(ssml);
            ("Azure", request)
        }
        "google" => {
            let secret = key("google-tts");
            if secret.is_empty() {
                return Err("Google key missing".into());
            }
            let (_, code) = GOOGLE_LANGUAGES
                .iter()
                .find(|(l, _)| *l == language)
                .ok_or(Silent::NoVoice)?;
            let ask = json!({
                "input": {"text": text},
                "voice": {"languageCode": code},
                "audioConfig": {"audioEncoding": "MP3"},
            });
            let request = http::client()
                .post("https://texttospeech.googleapis.com/v1/text:synthesize")
                .header("X-Goog-Api-Key", secret)
                .header("Content-Type", "application/json")
                .body(ask.to_string());
            ("Google", request)
        }
        _ => {
            neural_voice(language)?;
            let server = server().await.ok_or("server unknown")?;
            let device = crate::learning::state().device.clone();
            let request = http::client()
                .post(format!("{}/speak", server.trim_end_matches('/')))
                .header("Content-Type", "application/json")
                .body(json!({"text": text, "language": language, "device": device}).to_string());
            ("Lumtub voice", request)
        }
    };
    let response = request
        .timeout(VOICE_TIME)
        .send()
        .await
        .map_err(|_| "network error")?;
    let status = response.status().as_u16();
    let sound = response
        .headers()
        .get("content-type")
        .and_then(|t| t.to_str().ok())
        .is_some_and(|t| t.starts_with("audio/"));
    if status != 200 || service == "lumtub" && !sound {
        return Err(Silent::Because(format!("{who} HTTP {status}")));
    }
    // One word or line of speech is far under the cap.
    let body = http::read_capped_to(response, MAX_VOICE)
        .await
        .ok_or("network error")?;
    if service != "google" {
        return Ok(body);
    }
    serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v["audioContent"].as_str().map(str::to_owned))
        .and_then(|a| base64::engine::general_purpose::STANDARD.decode(a).ok())
        .ok_or_else(|| "Google sent no sound".into())
}

/// Deletes the oldest sound files of [folder] until at most [SOUNDS_KEEP]
/// files and [SOUNDS_BYTES] bytes are left; [newest] (just made) stays.
/// O(n log n) in the files in the folder.
fn trim_sounds(folder: &Path, newest: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    files.sort();
    let mut count = files.len();
    let mut bytes: u64 = files.iter().map(|f| f.1).sum();
    for (_, size, path) in &files {
        if count <= SOUNDS_KEEP && bytes <= SOUNDS_BYTES {
            break;
        }
        if path != newest && std::fs::remove_file(path).is_ok() {
            count -= 1;
            bytes -= size;
        }
    }
}

/// Removes the sound files of `folder` made more than [SOUNDS_AGE] before
/// `now`; once a start.
pub(crate) fn drop_old_sounds(folder: &Path, now: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > SOUNDS_AGE));
        if old && let Err(e) = std::fs::remove_file(entry.path()) {
            crate::app_warn!("Could not tidy the word sounds: {e}");
        }
    }
}

/// Where the sound of `text` in `language` from `service` is kept.
fn sound_file(folder: &Path, service: &str, language: &str, text: &str) -> PathBuf {
    let key = hex(&Sha256::digest(format!("{service}\n{language}\n{text}")))[..40].to_owned();
    folder.join(format!(
        "{key}.{}",
        if service == "system" { "wav" } else { "mp3" }
    ))
}

/// Google's language codes (`WordVoice.googleLanguages`).
const GOOGLE_LANGUAGES: [(&str, &str); 15] = [
    ("en", "en-US"),
    ("zh", "cmn-CN"),
    ("ja", "ja-JP"),
    ("ko", "ko-KR"),
    ("es", "es-ES"),
    ("fr", "fr-FR"),
    ("de", "de-DE"),
    ("it", "it-IT"),
    ("ru", "ru-RU"),
    ("pl", "pl-PL"),
    ("pt", "pt-BR"),
    ("pt-BR", "pt-BR"),
    ("pt-PT", "pt-PT"),
    ("es-ES", "es-ES"),
    ("es-MX", "es-US"),
];

/// The player the sounds of cards and takes play on.
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
static SOUND: Mutex<Option<crate::mpv::Mpv>> = Mutex::new(None);

/// Stops the sound playing.
pub(crate) fn stop_sound() {
    #[cfg(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "ios",
        target_os = "macos"
    ))]
    if let Some(mpv) = SOUND.lock().expect("lock poisoned by a panic").as_ref() {
        mpv.command(&["stop"]);
    }
}

/// Plays the sound file on a player of its own.
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
pub(crate) fn play(file: &Path, volume: f64) -> String {
    use crate::mpv::Mpv;
    let mut sound = SOUND.lock().expect("lock poisoned by a panic");
    if sound.is_none() {
        let Some(mpv) = Mpv::new() else {
            return message(FAILED, &["libmpv is missing"]);
        };
        for (name, value) in [
            ("vo", "null"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("terminal", "no"),
            ("idle", "yes"),
            ("audio-display", "no"),
        ] {
            mpv.option(name, value);
        }
        if !mpv.initialize() {
            return message(FAILED, &["the player did not start"]);
        }
        *sound = Some(mpv);
    }
    let Some(mpv) = sound.as_ref() else {
        return String::new();
    };
    // What earlier sounds said is not this one's.
    while mpv.wait(0.0).is_some_and(|e| e.event_id != 0) {}
    mpv.set_property("volume", &format!("{:.0}", volume.clamp(30.0, 100.0)));
    if mpv.command(&["loadfile", &file.to_string_lossy(), "replace"]) {
        String::new()
    } else {
        message(FAILED, &["the sound could not be played"])
    }
}

/// Whether the sound just loaded can be played: mpv only says so after the
/// load command. Waits at most a third of a second, off the UI thread.
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
fn decodes() -> bool {
    use crate::mpv;
    let sound = SOUND.lock().expect("lock poisoned by a panic");
    let Some(player) = sound.as_ref() else {
        return true;
    };
    let until = std::time::Instant::now() + Duration::from_millis(300);
    while std::time::Instant::now() < until {
        let Some(event) = player.wait(0.05) else {
            break;
        };
        match event.event_id {
            mpv::EVENT_FILE_LOADED => return true,
            mpv::EVENT_END_FILE if !event.data.is_null() => {
                // SAFETY: an END_FILE event carries an mpv_event_end_file.
                let end = unsafe { &*(event.data as *const mpv::EventEndFile) };
                if end.reason == mpv::END_FILE_ERROR {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
)))]
fn decodes() -> bool {
    true
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
)))]
pub(crate) fn play(_file: &Path, _volume: f64) -> String {
    message(FAILED, &["no player here"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_cache_drops_its_oldest_files_but_never_the_newest() {
        let dir = std::env::temp_dir().join(format!("lumtub-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        for i in 0..SOUNDS_KEEP + 3 {
            let file = std::fs::File::create(dir.join(format!("{i:05}.mp3"))).unwrap();
            file.set_modified(start + Duration::from_secs(i as u64))
                .unwrap();
        }
        // The oldest file is the one just made: it stays, the next goes.
        let newest = dir.join("00000.mp3");
        trim_sounds(&dir, &newest);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), SOUNDS_KEEP);
        assert!(newest.exists());
        assert!(!dir.join("00001.mp3").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sounds_older_than_a_month_are_removed() {
        let dir = std::env::temp_dir().join(format!("lumtub-old-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = std::time::SystemTime::now();
        for (name, age) in [("old.mp3", SOUNDS_AGE * 2), ("new.mp3", Duration::ZERO)] {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(now - age).unwrap();
        }
        drop_old_sounds(&dir, now);
        assert!(!dir.join("old.mp3").exists());
        assert!(dir.join("new.mp3").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn portuguese_and_spanish_are_read_as_the_subtitles_region_says() {
        let of = |language, heard: &[&str]| {
            let heard: Vec<String> = heard.iter().map(|t| (*t).to_owned()).collect();
            variant_of(language, &heard).to_owned()
        };
        assert_eq!(of("en", &["pt-PT"]), "en");
        assert_eq!(of("pt", &[]), "pt-BR");
        assert_eq!(of("pt", &["en", "pt_PT"]), "pt-PT");
        assert_eq!(of("es", &["es"]), "es-MX");
        assert_eq!(of("es", &["es-ES"]), "es-ES");
        assert_eq!(of("es", &["es-419"]), "es-MX");
    }

    #[test]
    fn a_missing_voice_says_whose_it_is() {
        assert!(
            Silent::NoVoice
                .problem("edge")
                .starts_with("This computer has no voice")
        );
        assert!(
            Silent::NoVoice
                .problem("google")
                .starts_with("This voice service has no voice")
        );
        assert_eq!(
            Silent::from("Google key missing").problem("google"),
            message(FAILED, &["Google key missing"])
        );
    }
}
