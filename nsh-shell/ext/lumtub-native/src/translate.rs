//! Text translation (lib/translation.dart, lib/translation_services.dart,
//! lib/translation_cache.dart): the services a person can pick, their
//! settings as the Flutter app saves them (`preferences.translation`), the
//! API keys kept encrypted apart from them, and the cache of translations
//! already made. The services themselves are in `translate_services` and
//! `translate_ai`, what is kept on disk in `translate_store`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use nsh_core::prelude::*;
use serde_json::Value;

use crate::church::{self, Rite};
use crate::speech_service::{Kind, Recognizer};
use crate::title_batches;
use crate::translate_ai::is_local_url;
use crate::translate_ai::{AI_PRESETS, TONES, prompt_presets};
use crate::translate_config::{
    Config, SPEECH_PRESETS, Service, ai_key_for, ai_service_for, engine_for, key_name, masked,
    migrate_key_hosts, speech_key_for, speech_key_name, speech_preset,
};
use crate::translate_lang as lang;
use crate::translate_services::{Boxed, Done, Engine, Failure};
use crate::translate_store as store;
use crate::youtube::{message, on_core};

static CONFIG: std::sync::RwLock<Option<Config>> = std::sync::RwLock::new(None);

fn config_now() -> Config {
    CONFIG
        .read()
        .expect("lock poisoned by a panic")
        .clone()
        .unwrap_or_default()
}

fn keys_now(config: &Config) -> HashMap<String, String> {
    migrate_key_hosts(config, store::keys())
}

/// The AI interface set up, none until it is.
pub(crate) fn ai_now() -> Option<crate::translate_ai::Ai> {
    let config = config_now();
    ai_service_for(&config, &keys_now(&config))
}

/// The 语音识别 service set up, none until it has its address, model and
/// key (`speechReady`).
pub(crate) fn speech_now() -> Option<Recognizer> {
    let config = config_now();
    let key = speech_key_for(&config, &keys_now(&config));
    let base_url = config.effective_speech_base_url();
    let model = config.effective_speech_model();
    let preset = speech_preset(&config.speech_preset);
    let ready = !base_url.is_empty()
        && (!model.is_empty() || preset.model_optional())
        && (!key.is_empty() || is_local_url(&base_url));
    ready.then(|| Recognizer {
        base_url,
        key,
        model,
        kind: Kind::named(preset.kind),
    })
}

fn microsoft_free() -> Engine {
    Engine::Microsoft {
        key: String::new(),
        region: String::new(),
    }
}

/// Where each text goes: the services in turn, the next one only when the
/// one before fails, so one refusing (or out of reach) does not leave the
/// text untranslated.
struct Chains {
    /// Behind comments, descriptions, titles and the 翻译 buttons.
    text: Vec<Engine>,
    /// Behind translated subtitles.
    subtitles: Vec<Engine>,
}

fn chains(config: &Config, keys: &HashMap<String, String>) -> Chains {
    let chosen = engine_for(config, keys);
    let google_first = vec![Engine::Google, microsoft_free()];
    let my_memory = || Engine::MyMemory {
        email: keys.get("mymemory").cloned().unwrap_or_default(),
    };
    let text = match config.service {
        // Microsoft's free endpoint takes a text only while Google refuses
        // or fails, then MyMemory; Google is asked again on the next.
        Service::Google => vec![Engine::Google, microsoft_free(), my_memory()],
        Service::MyMemory => vec![chosen.clone(), Engine::Google, microsoft_free()],
        _ => vec![chosen.clone()],
    };
    // The chosen service, and Google's free endpoint for a stretch it fails
    // or refuses (Tencent Hunyuan refuses some topics), so the subtitle goes
    // on rather than stopping there.
    let subtitles = if config.service.subtitles_on_google() {
        google_first
    } else {
        [vec![chosen], google_first].concat()
    };
    Chains { text, subtitles }
}

/// How long a service that had too many requests is not asked while another
/// can translate, longer each time it says so again (`_cooldowns`).
const COOL_DOWNS: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(45),
    Duration::from_mins(2),
];

/// Which services refused their last text, and which answered last, by
/// `Engine::kind` (`FallbackTranslator.refusing`).
struct Answers {
    refusing: BTreeSet<&'static str>,
    last: Option<&'static str>,
    /// Those that had too many requests: how often in a row, and until when
    /// they are left alone.
    resting: BTreeMap<&'static str, (usize, Instant)>,
}

impl Answers {
    fn note(&mut self, kind: &'static str, answered: bool) {
        if answered {
            self.refusing.remove(kind);
            self.resting.remove(kind);
            self.last = Some(kind);
        } else {
            self.refusing.insert(kind);
        }
    }

    /// Whether `kind` is left alone at `now`.
    fn rests(&self, kind: &'static str, now: Instant) -> bool {
        self.resting
            .get(kind)
            .is_some_and(|(_, until)| now < *until)
    }

    /// `kind` had too many requests: how long it is left alone, none when it
    /// was already (requests sent before that come back refused too).
    fn busy(&mut self, kind: &'static str, now: Instant) -> Option<Duration> {
        if self.rests(kind, now) {
            return None;
        }
        let before = self.resting.get(kind).map_or(0, |(times, _)| *times);
        let pause = COOL_DOWNS[before.min(COOL_DOWNS.len() - 1)];
        self.resting.insert(kind, (before + 1, now + pause));
        Some(pause)
    }

    /// While the free service `chosen` refuses, which one translates
    /// instead, as a sentence.
    fn stand_in(&self, chosen: Service) -> Option<String> {
        if !matches!(chosen, Service::Google | Service::MyMemory)
            || !self.refusing.contains(chosen.name())
        {
            return None;
        }
        let other = Service::ALL
            .into_iter()
            .find(|s| Some(s.name()) == self.last && *s != chosen);
        Some(match other {
            Some(other) => message(
                "{0} is not answering for now; {1} translates meanwhile.",
                &[chosen.label(), other.label()],
            ),
            None => message(
                "{0} is not answering for now; another free service translates meanwhile.",
                &[chosen.label()],
            ),
        })
    }
}

static ANSWERS: Mutex<Answers> = Mutex::new(Answers {
    refusing: BTreeSet::new(),
    last: None,
    resting: BTreeMap::new(),
});

fn answers() -> std::sync::MutexGuard<'static, Answers> {
    ANSWERS.lock().expect("lock poisoned by a panic")
}

fn note(kind: &'static str, answered: bool) {
    answers().note(kind, answered);
}

async fn run(
    chain: &[Engine],
    text: &str,
    target: &str,
    from: Option<&str>,
    scope: &str,
) -> Done<String> {
    let mut last = None;
    for (at, engine) in chain.iter().enumerate() {
        if at + 1 < chain.len() && answers().rests(engine.kind(), Instant::now()) {
            continue;
        }
        match engine.translate(text, target, from, scope).await {
            Ok(done) => {
                note(engine.kind(), true);
                return Ok(done);
            }
            Err(e) => {
                note(engine.kind(), false);
                let pause = if e.busy {
                    answers().busy(engine.kind(), Instant::now())
                } else {
                    None
                };
                if let Some(pause) = pause {
                    crate::app_info!(
                        "{} had too many requests; others translate for {} s",
                        engine.kind(),
                        pause.as_secs()
                    );
                } else if !e.busy {
                    crate::app_info!(
                        "{} could not translate, passing on: {}",
                        engine.kind(),
                        crate::youtube::plain(&e.message)
                    );
                }
                last = Some(e);
            }
        }
    }
    Err(last.unwrap_or_else(Failure::unrecognized))
}

/// How long a short text waits for others to go with.
const GATHER: Duration = Duration::from_millis(80);
/// The most lines and characters of one batch, and of a text in one.
const BATCH_LINES: usize = 25;
const BATCH_CHARS: usize = 1800;
const LINE_CHARS: usize = 400;

type Waiting = Vec<(String, tokio::sync::oneshot::Sender<Done<String>>)>;

/// The texts waiting to be sent, by cache scope and target.
static GATHERING: LazyLock<Mutex<HashMap<(String, String), Waiting>>> =
    LazyLock::new(Default::default);

/// `text` translated in one request with the others asked within [GATHER].
async fn gathered(chain: &[Engine], text: &str, target: &str, scope: &str) -> Done<String> {
    let (done, answer) = tokio::sync::oneshot::channel();
    let key = (scope.to_owned(), target.to_owned());
    let (first, full) = {
        let mut all = GATHERING.lock().expect("lock poisoned by a panic");
        let queue = all.entry(key.clone()).or_default();
        queue.push((text.to_owned(), done));
        let chars: usize = queue.iter().map(|(t, _)| t.chars().count() + 1).sum();
        (
            queue.len() == 1,
            queue.len() >= BATCH_LINES || chars >= BATCH_CHARS,
        )
    };
    if first || full {
        let chain = chain.to_vec();
        // Its own task: a caller that gives up must not strand the others.
        tokio::spawn(async move {
            if !full {
                tokio::time::sleep(GATHER).await;
            }
            let items = GATHERING
                .lock()
                .expect("lock poisoned by a panic")
                .remove(&key);
            if let Some(items) = items {
                send(&chain, items, &key.1, &key.0).await;
            }
        });
    }
    answer
        .await
        .unwrap_or_else(|_| Err(Failure::unrecognized()))
}

/// The translations of `answer`, one for each of `count` lines sent; none
/// when the service joined, split or dropped any.
fn split_batch(answer: &str, count: usize) -> Option<Vec<String>> {
    let lines: Vec<String> = answer.split('\n').map(|l| l.trim().to_owned()).collect();
    (lines.len() == count && lines.iter().all(|l| !l.is_empty())).then_some(lines)
}

async fn send(chain: &[Engine], items: Waiting, target: &str, scope: &str) {
    if items.len() > 1 {
        let asked: Vec<&str> = items.iter().map(|(t, _)| t.as_str()).collect();
        let answer = run(chain, &asked.join("\n"), target, None, scope).await;
        if let Some(lines) = answer.ok().and_then(|a| split_batch(&a, asked.len())) {
            for ((_, done), line) in items.into_iter().zip(lines) {
                let _ = done.send(Ok(line));
            }
            return;
        }
    }
    // One by one, each failing on its own if it must.
    for (text, done) in items {
        let _ = done.send(run(chain, &text, target, None, scope).await);
    }
}

/// What a request translates with.
pub(crate) struct Job {
    chains: Chains,
    scope: String,
    target: String,
    from: Option<String>,
    /// The rite of the video playing, whose subtitle lines are worded as
    /// the Church words them.
    rite: Option<Rite>,
}

impl Job {
    pub(crate) fn new(target: &str, from: &str) -> Job {
        let config = config_now();
        let keys = keys_now(&config);
        Job {
            chains: chains(&config, &keys),
            scope: config.cache_scope(),
            target: lang::target_of(target).to_owned(),
            from: lang::source_language_of(from),
            rite: church::playing(),
        }
    }

    /// How many characters of subtitle text go in one request.
    #[cfg_attr(
        not(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "ios",
            target_os = "macos"
        )),
        allow(dead_code)
    )]
    pub(crate) fn chunk_length(&self) -> usize {
        self.chains
            .subtitles
            .first()
            .map_or(0, Engine::chunk_length)
    }

    /// The subtitle `texts` of one request translated line for line, the
    /// lines `before` them going along as context for AI.
    #[cfg_attr(
        not(any(
            windows,
            target_os = "linux",
            target_os = "android",
            target_os = "ios",
            target_os = "macos"
        )),
        allow(dead_code)
    )]
    pub(crate) async fn subtitle_lines(
        &self,
        texts: &[String],
        before: &[String],
    ) -> Done<Vec<String>> {
        let lines = patiently(|| translate_lines_of(self, texts, before.to_vec())).await?;
        Ok(lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let original = texts.get(i).map_or("", String::as_str);
                church::apply(line, &self.target, self.rite, original)
            })
            .collect())
    }

    /// `text` through `chain`, from the cache when it was translated before.
    async fn cached(&self, chain: &[Engine], text: &str, from: Option<&str>) -> Done<String> {
        if text.trim().is_empty() {
            return Ok(text.to_owned());
        }
        if let Some(hit) = store::cached(&self.scope, &self.target, text) {
            return Ok(hit);
        }
        // Chat lines and comments whose language is not known share a
        // request, as the Flutter app's batches did.
        let result = if from.is_none() && !text.contains('\n') && text.chars().count() <= LINE_CHARS
        {
            gathered(chain, text, &self.target, &self.scope).await?
        } else {
            run(chain, text, &self.target, from, &self.scope).await?
        };
        store::keep(&self.scope, &self.target, text, &result);
        Ok(result)
    }
}

/// `text` in the job's target, translating only the lines not already in it,
/// so a comment written in two languages gets its foreign half translated
/// instead of coming back unchanged (`translateForeignLines`).
async fn translate_text(job: &Job, text: &str) -> Done<String> {
    translate_foreign_lines(job, text, |line| lang::looks_like(line, &job.target)).await
}

/// [translate_text] leaving alone the lines `is_target` takes as read.
async fn translate_foreign_lines(
    job: &Job,
    text: &str,
    is_target: impl Fn(&str) -> bool,
) -> Done<String> {
    let from_of = |t: &str| job.from.clone().or_else(|| lang::sure_language_of(t));
    let lines: Vec<&str> = text.split('\n').collect();
    let filled = lines.iter().filter(|l| !l.trim().is_empty()).count();
    let foreign: Vec<usize> = (0..lines.len())
        .filter(|&i| !lines[i].trim().is_empty() && !is_target(lines[i]))
        .collect();
    if foreign.is_empty() || foreign.len() == filled {
        return job
            .cached(&job.chains.text, text, from_of(text).as_deref())
            .await;
    }
    let asked = foreign
        .iter()
        .map(|&i| lines[i])
        .collect::<Vec<_>>()
        .join("\n");
    let translated: Vec<String> = job
        .cached(&job.chains.text, &asked, from_of(&asked).as_deref())
        .await?
        .split('\n')
        .map(str::to_owned)
        .collect();
    let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
    if translated.len() == foreign.len() {
        for (k, &i) in foreign.iter().enumerate() {
            out[i] = translated[k].clone();
        }
    } else {
        // The service joined or split lines: its text stands where the first
        // foreign line was.
        out[foreign[0]] = translated.join("\n");
        for &i in foreign.iter().skip(1).rev() {
            out.remove(i);
        }
    }
    Ok(out.join("\n"))
}

/// Pauses before asking a service again that answered it had too many
/// requests; free services refuse a burst for a short while.
const BUSY_PAUSES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];

async fn patiently<T, F, Fut>(ask: F) -> Done<T>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Done<T>>,
{
    for pause in BUSY_PAUSES {
        match ask().await {
            Err(e) if e.busy => {
                crate::app_debug!("Translation service busy; asking again soon");
                tokio::time::sleep(pause).await;
            }
            done => return done,
        }
    }
    ask().await
}

/// The most earlier lines kept to hand AI as context; it reads as many as
/// its settings say.
const MOST_CONTEXT: usize = 20;

/// `texts` translated line for line. A reply with more or fewer lines (machine
/// translation joins short caption fragments) is asked again in halves, down
/// to single lines.
fn translate_lines_of<'a>(
    job: &'a Job,
    texts: &'a [String],
    before: Vec<String>,
) -> Boxed<'a, Done<Vec<String>>> {
    Box::pin(async move {
        let text = texts.join("\n");
        let from = job.from.as_deref();
        let chain = &job.chains.subtitles;
        let ai = chain.first().and_then(Engine::ai_with_context);
        let reply = match ai {
            Some(ai) if !before.is_empty() => {
                match ai
                    .translate_in_context(&text, &job.target, &before, from)
                    .await
                {
                    Ok(reply) => reply,
                    // Lines it could not keep apart, or a reply it refused:
                    // asked the usual way, which another service stands in for.
                    Err(e) if e.busy => return Err(e),
                    Err(_) => job.cached(chain, &text, from).await?,
                }
            }
            _ => job.cached(chain, &text, from).await?,
        };
        let reply = reply.trim().to_owned();
        if texts.len() == 1 {
            return Ok(vec![reply.replace('\n', " ")]);
        }
        let mut lines: Vec<String> = reply.split('\n').map(str::to_owned).collect();
        if lines.len() == texts.len() {
            // A line left empty (its words moved to a neighbour) is asked
            // alone, so no line goes without its translation.
            for i in 0..lines.len() {
                if lines[i].trim().is_empty() && !texts[i].trim().is_empty() {
                    let context = [before.clone(), texts[..i].to_vec()].concat();
                    let one = translate_lines_of(job, &texts[i..=i], context).await?;
                    lines[i] = one.into_iter().next().unwrap_or_default();
                }
            }
            return Ok(lines);
        }
        let half = texts.len() / 2;
        // Both halves at once: the second reads the first's originals before
        // it, not its translation, so it need not wait.
        let later = [before.clone(), texts[..half].to_vec()].concat();
        let (head, tail) = tokio::join!(
            translate_lines_of(job, &texts[..half], before),
            translate_lines_of(job, &texts[half..], later)
        );
        Ok([head?, tail?].concat())
    })
}

async fn translate_lines(
    lines: Vec<String>,
    target: String,
    from: String,
    before: Vec<String>,
) -> Done<Vec<String>> {
    let job = Job::new(&target, &from);
    let filled: Vec<usize> = (0..lines.len())
        .filter(|&i| !lines[i].trim().is_empty())
        .collect();
    let texts: Vec<String> = filled
        .iter()
        .map(|&i| lines[i].replace("\r\n", " ").replace(['\r', '\n'], " "))
        .collect();
    let mut out = lines;
    let limit = job.chains.subtitles.first().map_or(0, Engine::chunk_length);
    let mut start = 0;
    while start < texts.len() {
        // As many lines as the service takes at a time; the lines before go
        // along as context for AI.
        let mut end = start;
        let mut length = 0;
        while end < texts.len() && (end == start || length + texts[end].chars().count() < limit) {
            length += texts[end].chars().count() + 1;
            end += 1;
        }
        let context = [before.clone(), texts[..start].to_vec()].concat();
        let context = context[context.len().saturating_sub(MOST_CONTEXT)..].to_vec();
        let part = &texts[start..end];
        let done = patiently(|| translate_lines_of(&job, part, context.clone())).await?;
        for (&i, line) in filled[start..end].iter().zip(done) {
            out[i] = line;
        }
        start = end;
    }
    Ok(out)
}

/// The settings the translations are made under, which a track translated
/// under other ones is not kept with.
#[cfg_attr(
    not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "ios",
        target_os = "macos"
    )),
    allow(dead_code)
)]
pub(crate) fn scope() -> String {
    config_now().cache_scope()
}

/// The name of the service that translates subtitles.
pub(crate) fn subtitle_service() -> String {
    config_now().service.subtitle_name().to_owned()
}

/// Whether the chosen service leaves subtitles to Google's free endpoint.
pub(crate) fn subtitles_on_google() -> bool {
    config_now().service.subtitles_on_google()
}

/// What list titles are translated by: Google's free endpoint then
/// Microsoft's while Google is chosen (never MyMemory, whose small daily
/// allowance is kept for what is asked by hand), else the chosen service.
fn title_chain(config: &Config) -> Vec<Engine> {
    if config.service == Service::Google {
        vec![Engine::Google, microsoft_free()]
    } else {
        chains(config, &keys_now(config)).text
    }
}

/// The phrases Explore searches with, in `target`. They are not shown as
/// translations, so only the free services are asked, never one the user
/// pays for; Microsoft's first, keeping Google's allowance for what is shown.
pub(crate) async fn translate_search_words(text: &str, target: &str) -> Done<String> {
    let config = config_now();
    let keys = keys_now(&config);
    let chain = [
        microsoft_free(),
        Engine::Google,
        Engine::MyMemory {
            email: keys.get("mymemory").cloned().unwrap_or_default(),
        },
    ];
    let target = lang::target_of(target);
    let from = lang::sure_language_of(text);
    run(&chain, text, target, from.as_deref(), &config.cache_scope()).await
}

/// Requests for titles under way at once, so that a page of them shows soon
/// without asking a free service for all at the same moment.
const TITLE_REQUESTS: usize = 3;

/// The list titles `texts` in `target`, through [title_chain], several to a
/// request ([title_batches]). Each is handed to `done` as soon as it is
/// known. While every service rests from too many requests none is asked.
pub(crate) async fn translate_titles(
    texts: Vec<String>,
    target: &str,
    done: impl Fn(&str, Done<String>),
) {
    let config = config_now();
    let chain = Arc::new(title_chain(&config));
    let scope = config.cache_scope();
    let target = lang::target_of(target);
    let mut asked = Vec::new();
    for text in texts {
        match store::cached_title(&scope, target, &text) {
            Some(hit) => done(&text, Ok(hit)),
            None => asked.push(text),
        }
    }
    let lines: Vec<(String, Option<String>)> = asked
        .iter()
        .map(|t| {
            let line = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let language = lang::sure_language_of(&line);
            (line, language)
        })
        .collect();
    let (length, mixes) = chain
        .first()
        .map_or((0, false), |e| (e.chunk_length(), e.takes_lists()));
    let mut waiting = title_batches::batches(&lines, length, mixes).into_iter();
    let mut running = tokio::task::JoinSet::new();
    loop {
        while running.len() < TITLE_REQUESTS
            && let Some(batch) = waiting.next()
        {
            let titles: Vec<String> = batch.iter().map(|&i| lines[i].0.clone()).collect();
            let from = lines[batch[0]].1.clone();
            let (chain, scope) = (chain.clone(), scope.clone());
            running.spawn(async move {
                let ask = |text: String| {
                    let (chain, from, scope) = (&chain, &from, &scope);
                    async move {
                        if chain
                            .iter()
                            .all(|e| answers().rests(e.kind(), Instant::now()))
                        {
                            return Err(Failure::busy());
                        }
                        run(chain, &text, target, from.as_deref(), scope).await
                    }
                };
                (batch, title_batches::translate(&titles, ask).await)
            });
        }
        let Some(answered) = running.join_next().await else {
            break;
        };
        let Ok((batch, results)) = answered else {
            continue;
        };
        for (i, result) in batch.into_iter().zip(results) {
            if let Ok(translation) = &result {
                store::keep_title(&scope, target, &asked[i], translation);
            }
            done(&asked[i], result);
        }
    }
}

/// A language text can be translated into.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TranslationLanguageRow {
    /// Google's code, which `translate` takes.
    pub code: String,
    /// The tag YouTube's auto-translated captions use.
    pub youtube: String,
    pub english_name: String,
}

/// A translation service for the settings page.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ServiceRow {
    /// The name the settings are saved under (`preferences.translation`).
    pub id: String,
    /// The label, in English, as its key in the translations.
    pub label: String,
    pub needs_key: bool,
    /// What kind of interface it is, in English; empty when the page says it.
    pub kind: String,
    /// The name the subtitle panel shows for who translates a track.
    pub subtitle_name: String,
    /// Whether subtitles stay with Google's free endpoint when it is chosen.
    pub subtitles_on_google: bool,
}

/// A ready-made AI endpoint, prompt or tone.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PresetRow {
    pub id: String,
    /// In English, as its key in the translations.
    pub label: String,
    pub base_url: String,
    pub model: String,
    /// A prompt's text, or a tone's instruction; empty for an endpoint.
    pub text: String,
}

/// A 语音识别 service for the settings page.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SpeechPresetRow {
    pub id: String,
    /// In English, as its key in the translations.
    pub label: String,
    pub base_url: String,
    pub model: String,
    /// How it is asked: `whisper`, `mistral`, `soniox`, `deepgram`,
    /// `assemblyai`, `elevenlabs` or `gemini`.
    pub kind: String,
    /// The AI interface preset whose key works here too; empty for none.
    pub same_key_as: String,
    /// Where a key is made; empty for none.
    pub keys_at: String,
    /// The service picks a model itself when none is named.
    pub model_optional: bool,
}

/// What [Translate::translate_foreign] does, for a text in `from` (empty
/// when not known).
async fn foreign(
    text: String,
    target: String,
    kept: Vec<String>,
    chinese_as_one: bool,
    skip_same: bool,
    rite: String,
    from: String,
) -> Result<String, String> {
    let reads = |line: &str| kept.iter().any(|k| lang::reads_as(line, k, chinese_as_one));
    let read = |line: &str| reads(line) || !lang::has_letters(line);
    if text.trim().is_empty()
        || skip_same && reads(&text) && text.split('\n').all(|l| l.trim().is_empty() || read(l))
    {
        return Ok(String::new());
    }
    let job = Job::new(&target, &from);
    let translated = translate_foreign_lines(&job, &text, read)
        .await
        .map_err(|e| e.message)?;
    let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(if flat(&translated) == flat(&text) {
        String::new()
    } else {
        church::apply(&translated, &target, church::parse(&rite), &text)
    })
}

/// The language the subtitle list's lines are in, empty when not known.
fn track_language(source: f64, first: f64, second: f64) -> String {
    let index = if first >= 0.0 { first } else { second };
    if index < 0.0 {
        return String::new();
    }
    let Some(url) =
        crate::stream::addresses(source as u64).and_then(|a| a.subtitle(index as usize))
    else {
        return String::new();
    };
    // A translation listed alone shows the lines it was made from.
    let alone = first < 0.0 || second < 0.0;
    let url = match crate::subtitle_files::untranslated(&url) {
        Some(original) if alone => original,
        _ => url,
    };
    crate::subtitle_files::language_of(&url).to_owned()
}

/// Translating text through the service chosen under 翻译服务.
#[module]
pub struct Translate;

#[module]
impl Translate {
    /// Uses this configuration from now on (TranslationConfig's JSON as the
    /// Flutter app saves it under preferences.translation); false when it is
    /// no JSON object, and the earlier one stays.
    pub fn configure(config_json: String) -> bool {
        match serde_json::from_str::<Value>(&config_json) {
            Ok(json) if json.is_object() => {
                let config = Config::from_json(&json);
                *CONFIG.write().expect("lock poisoned by a panic") = Some(config);
                true
            }
            _ => false,
        }
    }

    /// The configuration as JSON with defaults filled (TranslationConfig.toJson).
    pub fn config() -> String {
        config_now().to_json().to_string()
    }

    /// The target language's code a language tag (the interface's, a
    /// subtitle's) names, English when none does
    /// (`interfaceTranslationLanguage`).
    pub fn of_tag(tag: String) -> String {
        lang::of_tag(&tag).map_or("en", |l| l.code).to_owned()
    }

    /// Every target language: code (Google's), youtube tag, English name.
    pub fn languages() -> Vec<TranslationLanguageRow> {
        lang::ALL
            .iter()
            .map(|l| TranslationLanguageRow {
                code: l.code.to_owned(),
                youtube: l.youtube.to_owned(),
                english_name: l.english.to_owned(),
            })
            .collect()
    }

    /// While the free service chosen refuses, which one translates instead,
    /// as a message to show; none while it answers (`standInNotice`).
    pub fn stand_in() -> Option<String> {
        let chosen = config_now().service;
        answers().stand_in(chosen)
    }

    /// The services with label (English l10n key), needs_key, kind text,
    /// subtitle_name.
    pub fn services() -> Vec<ServiceRow> {
        Service::ALL
            .into_iter()
            .map(|s| ServiceRow {
                id: s.name().to_owned(),
                label: s.label().to_owned(),
                needs_key: s.needs_key(),
                kind: s.kind().to_owned(),
                subtitle_name: s.subtitle_name().to_owned(),
                subtitles_on_google: s.subtitles_on_google(),
            })
            .collect()
    }

    /// The ready-made AI endpoints.
    pub fn ai_presets() -> Vec<PresetRow> {
        AI_PRESETS
            .iter()
            .map(|p| PresetRow {
                id: p.id.to_owned(),
                label: p.label.to_owned(),
                base_url: p.base_url.to_owned(),
                model: p.model.to_owned(),
                text: String::new(),
            })
            .collect()
    }

    /// The 语音识别 services.
    pub fn speech_presets() -> Vec<SpeechPresetRow> {
        SPEECH_PRESETS
            .iter()
            .map(|p| SpeechPresetRow {
                id: p.id.to_owned(),
                label: p.label.to_owned(),
                base_url: p.base_url.to_owned(),
                model: p.model.to_owned(),
                kind: p.kind.to_owned(),
                same_key_as: p.same_key_as.unwrap_or_default().to_owned(),
                keys_at: p.keys_at.to_owned(),
                model_optional: p.model_optional(),
            })
            .collect()
    }

    /// The ready-made system prompts.
    pub fn prompt_presets() -> Vec<PresetRow> {
        prompt_presets()
            .into_iter()
            .map(|p| PresetRow {
                id: p.id.to_owned(),
                label: p.label.to_owned(),
                base_url: String::new(),
                model: String::new(),
                text: p.text,
            })
            .collect()
    }

    /// The styles the AI can be asked to write in.
    pub fn tones() -> Vec<PresetRow> {
        TONES
            .iter()
            .map(|t| PresetRow {
                id: t.id.to_owned(),
                label: t.label.to_owned(),
                base_url: String::new(),
                model: String::new(),
                text: t.instruction.to_owned(),
            })
            .collect()
    }

    /// Saves or (empty key) removes API key `name` (a service name, `ai` or
    /// `speech` for the one of the host the settings point to now, or a name
    /// already made of a host such as `ai@api.openai.com`), encrypted on disk.
    pub fn save_key(name: String, key: String) -> Result<(), String> {
        let config = config_now();
        let name = key_name(&config, &name);
        if name.is_empty() {
            return Ok(());
        }
        let mut keys = keys_now(&config);
        keys.remove(&name);
        if !key.trim().is_empty() {
            keys.insert(name, key.trim().to_owned());
        }
        store::save_keys(keys)
    }

    /// Whether 语音识别 has no key of its own but uses the AI interface's
    /// for the same host.
    pub fn speech_key_shared() -> bool {
        let config = config_now();
        let keys = keys_now(&config);
        let own = keys
            .get(&speech_key_name(&config))
            .is_none_or(|k| k.trim().is_empty());
        own && !speech_key_for(&config, &keys).is_empty()
    }

    /// The key masked as the settings page does, empty when unset.
    pub fn masked_key(name: String) -> String {
        let config = config_now();
        let keys = keys_now(&config);
        match keys.get(&key_name(&config, &name)).map(|k| k.trim()) {
            // MyMemory's is an e-mail address, not a secret: shown whole,
            // so a typo is seen.
            Some(key) if !key.is_empty() && name == "mymemory" => key.to_owned(),
            Some(key) if !key.is_empty() => masked(key),
            _ => String::new(),
        }
    }

    /// `text` in `target` (a code from languages(); empty = the default,
    /// zh-CN); `from` = BCP 47 tag of the text when known, empty otherwise.
    pub async fn translate(text: String, target: String, from: String) -> Result<String, String> {
        on_core(async move {
            if text.trim().is_empty() {
                return Ok(text);
            }
            let mut job = Job::new(&target, &from);
            // Only "Test translation" asks this way, so the service answers
            // now and not an earlier answer: a key broken since would pass.
            job.scope = format!("test {:?}", std::time::SystemTime::now());
            translate_text(&job, &text).await.map_err(|e| e.message)
        })
        .await
    }

    /// Whether some line of `text` is in none of the `kept` languages, so
    /// 沉浸式翻译 translates it (`needsTranslation`).
    pub fn needs(text: String, kept: Vec<String>, chinese_as_one: bool) -> bool {
        text.split('\n').any(|line| {
            lang::has_letters(line) && !kept.iter().any(|k| lang::reads_as(line, k, chinese_as_one))
        })
    }

    /// `text` translated into `target` for a 翻译 button, leaving alone the
    /// lines in one of the `kept` languages (and lines without words); an
    /// empty answer when the text is in one already: the service gave it
    /// back as it was, or `skip_same` finds it is. A Chinese translation
    /// is in the Catholic Church's wording when `rite` (`latin` or
    /// `byzantine`) is set.
    pub async fn translate_foreign(
        text: String,
        target: String,
        kept: Vec<String>,
        chinese_as_one: bool,
        skip_same: bool,
        rite: String,
    ) -> Result<String, String> {
        on_core(foreign(
            text,
            target,
            kept,
            chinese_as_one,
            skip_same,
            rite,
            String::new(),
        ))
        .await
    }

    /// A whole sentence of the subtitle list, as [translate_foreign] into
    /// `target`, telling the service the language of the track it is from:
    /// video `source`'s subtitle `first`, or `second` without a first
    /// (places in `Playable.subtitles`; -1 for none).
    pub async fn translate_sentence(
        source: f64,
        first: f64,
        second: f64,
        text: String,
        target: String,
        chinese_as_one: bool,
        rite: String,
    ) -> Result<String, String> {
        let from = track_language(source, first, second);
        let kept = vec![target.clone()];
        on_core(foreign(
            text,
            target,
            kept,
            chinese_as_one,
            true,
            rite,
            from,
        ))
        .await
    }

    /// Several lines at once, same count back, through the configured
    /// service (AI keeps the line rule; subtitle context lines given as
    /// `before`).
    pub async fn translate_lines(
        lines: Vec<String>,
        target: String,
        from: String,
        before: Vec<String>,
    ) -> Result<Vec<String>, String> {
        on_core(async move {
            translate_lines(lines, target, from, before)
                .await
                .map_err(|e| e.message)
        })
        .await
    }

    /// The models an AI endpoint lists; the configured endpoint and its key
    /// where `base_url` or `key` is empty.
    pub async fn list_models(base_url: String, key: String) -> Result<Vec<String>, String> {
        on_core(async move {
            let config = config_now();
            let keys = keys_now(&config);
            let base_url = if base_url.trim().is_empty() {
                config.effective_ai_base_url()
            } else {
                base_url
            };
            let key = if key.trim().is_empty() {
                ai_key_for(&config, &keys)
            } else {
                key
            };
            crate::translate_services::ai_models(&base_url, &key)
                .await
                .map_err(|e| e.message)
        })
        .await
    }

    /// One chat completion on the configured AI interface
    /// (AiTranslator.complete), for summaries.
    pub async fn complete(
        system: String,
        user: String,
        temperature: f64,
    ) -> Result<String, String> {
        on_core(async move {
            let Some(ai) = ai_now() else {
                return Err(message(
                    "Fill in the AI interface address, model and key first",
                    &[],
                ));
            };
            let temperature = if temperature.is_finite() {
                temperature.clamp(0.0, 2.0)
            } else {
                0.3
            };
            ai.complete(&system, &user, temperature)
                .await
                .map_err(|e| e.message)
        })
        .await
    }

    /// Whether translations made from now on are saved; off in incognito
    /// mode, where they are only held while the app runs.
    pub fn keep_on_disk(on: bool) {
        store::set_persist(on);
    }

    /// Forgets the cached translations (the file in the cache folder).
    pub fn clear_cache() {
        crate::translate_services::forget();
        store::clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_with_too_many_requests_is_left_alone_longer_each_time() {
        let mut answers = Answers {
            refusing: BTreeSet::new(),
            last: None,
            resting: BTreeMap::new(),
        };
        let mut now = Instant::now();
        for pause in COOL_DOWNS.into_iter().chain([COOL_DOWNS[3]]) {
            assert!(!answers.rests("hunyuan", now));
            assert_eq!(answers.busy("hunyuan", now), Some(pause));
            assert_eq!(answers.busy("hunyuan", now), None);
            assert!(answers.rests("hunyuan", now) && !answers.rests("google", now));
            now += pause;
        }
        answers.note("hunyuan", true);
        assert_eq!(answers.busy("hunyuan", now), Some(COOL_DOWNS[0]));
    }

    #[test]
    fn a_refusing_service_names_the_one_that_stands_in() {
        let mut answers = Answers {
            refusing: BTreeSet::new(),
            last: None,
            resting: BTreeMap::new(),
        };
        assert_eq!(answers.stand_in(Service::Google), None);
        answers.note("google", false);
        assert!(
            answers
                .stand_in(Service::Google)
                .is_some_and(|m| m.contains("another free service"))
        );
        answers.note("microsoft", true);
        assert_eq!(
            answers.stand_in(Service::Google),
            Some(message(
                "{0} is not answering for now; {1} translates meanwhile.",
                &[Service::Google.label(), Service::Microsoft.label()]
            ))
        );
        assert_eq!(answers.stand_in(Service::Ai), None);
        answers.note("google", true);
        assert_eq!(answers.stand_in(Service::Google), None);
    }

    #[test]
    fn subtitles_fall_back_to_google() {
        let mut config = Config::default();
        let keys = HashMap::new();
        assert_eq!(chains(&config, &keys).text.len(), 3);
        assert_eq!(chains(&config, &keys).subtitles.len(), 2);
        config.service = Service::Hunyuan;
        assert_eq!(chains(&config, &keys).text.len(), 1);
        assert_eq!(chains(&config, &keys).subtitles.len(), 3);
        config.service = Service::MyMemory;
        let chain = chains(&config, &keys);
        assert!(matches!(chain.text[0], Engine::MyMemory { .. }));
        assert_eq!(chain.subtitles.len(), 2);
    }
    #[test]
    fn services_and_presets_are_listed() {
        let services = Translate::services();
        assert_eq!(services.len(), 9);
        assert_eq!(services[0].id, "google");
        assert!(services.iter().filter(|s| s.needs_key).count() == 3);
        assert_eq!(services[8].subtitle_name, "Google Translate");
        assert_eq!(Translate::languages().len(), lang::ALL.len());
        assert_eq!(Translate::ai_presets().len(), 17);
        assert_eq!(Translate::prompt_presets().len(), 3);
        assert_eq!(Translate::tones().len(), 10);
        assert!(!Translate::prompt_presets()[0].text.is_empty());
    }
    #[test]
    fn configuring_takes_json_objects_only() {
        assert!(!Translate::configure("nope".into()));
        assert!(!Translate::configure("[1]".into()));
        assert!(Translate::configure(
            "{\"service\":\"deepl\",\"aiContext\":4}".into()
        ));
        let back: Value = serde_json::from_str(&Translate::config()).unwrap_or_default();
        assert_eq!(back["service"], "deepl");
        assert_eq!(back["aiContext"], 4);
        assert!(Translate::configure("{}".into()));
        let back: Value = serde_json::from_str(&Translate::config()).unwrap_or_default();
        assert_eq!(back["service"], "google");
    }

    /// Google's free endpoint, the one service reachable without a key.
    #[test]
    #[ignore = "needs the network"]
    fn google_translates_a_sentence_into_japanese() {
        Translate::configure("{}".into());
        let done = lumtub_net::http::runtime().block_on(async {
            let job = Job::new("ja", "");
            translate_text(&job, "Subtitles and comments can be translated here.").await
        });
        let text = done.unwrap_or_else(|e| panic!("{e}"));
        assert!(text.contains("字幕"), "{text}");
    }

    #[test]
    fn a_batch_answer_must_keep_its_lines() {
        assert_eq!(split_batch("a \n b", 2), Some(vec!["a".into(), "b".into()]));
        assert_eq!(split_batch("a b", 2), None);
        assert_eq!(split_batch("a\n", 2), None);
    }
}
