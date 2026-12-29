//! The translation services (lib/translation_services.dart): Google's free
//! endpoint, Microsoft, DeepL, DeepLX, Tencent Hunyuan, Baidu,
//! LibreTranslate and MyMemory. The AI interface is in `translate_ai`.
//! Requests go through the core's HTTP client, so they follow the app's
//! proxy and TLS rules.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use lumtub_net::http;
use reqwest::Url;
use serde_json::{Value, json};

use crate::translate_ai::Ai;
use crate::translate_lang as lang;
use crate::translate_others::{baidu_batch, hunyuan_batch, libre_batch, mymemory_translate};
use crate::youtube::message;

/// A translation that could not be made: a short message to show, and
/// whether the service only said it was busy (429), so the same request may
/// go through after a pause.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Failure {
    pub message: String,
    pub busy: bool,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub(crate) type Done<T> = Result<T, Failure>;
pub(crate) type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

impl Failure {
    pub fn new(text: &str, args: &[&str]) -> Failure {
        Failure {
            message: message(text, args),
            busy: false,
        }
    }

    pub fn busy() -> Failure {
        Failure {
            message: message(
                "Too many translation requests. Please try again later.",
                &[],
            ),
            busy: true,
        }
    }

    pub fn network() -> Failure {
        Failure::new("Translation failed. Check your network or proxy.", &[])
    }

    pub fn unavailable(status: impl std::fmt::Display) -> Failure {
        Failure::new(
            "Translation service temporarily unavailable ({0})",
            &[&status.to_string()],
        )
    }

    pub fn unrecognized() -> Failure {
        Failure::new("Translation service returned unrecognized content", &[])
    }
}

/// `value` as Dart writes it into a string: text as it is, `null` for none.
pub(crate) fn dart_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "null".to_owned(),
    }
}

/// One request: the status and the body, capped.
pub(crate) async fn send(
    request: reqwest::RequestBuilder,
    timeout: Duration,
) -> Done<(u16, Vec<u8>)> {
    let response = request
        .timeout(timeout)
        .send()
        .await
        .map_err(|_| Failure::network())?;
    let status = response.status().as_u16();
    let body = http::read_capped(response)
        .await
        .ok_or_else(Failure::network)?;
    Ok((status, body))
}

pub(crate) fn utf8(body: &[u8]) -> String {
    String::from_utf8_lossy(body).into_owned()
}

/// The body of a POST answered 200; network failures and statuses shared by
/// every service otherwise, `errors` naming the statuses a service has its
/// own message for.
pub(crate) async fn post(
    url: Url,
    headers: &[(&str, String)],
    body: String,
    errors: &[(u16, String)],
    timeout: Duration,
) -> Done<String> {
    let mut request = http::client().post(url).body(body);
    for (name, value) in headers {
        request = request.header(*name, value.as_str());
    }
    let (status, body) = send(request, timeout).await?;
    if status == 200 {
        return Ok(utf8(&body));
    }
    if let Some((_, text)) = errors.iter().find(|(code, _)| *code == status) {
        return Err(Failure {
            message: text.clone(),
            busy: false,
        });
    }
    if status == 429 {
        return Err(Failure::busy());
    }
    Err(Failure::unavailable(status))
}

pub(crate) fn decode(body: &str) -> Done<Value> {
    serde_json::from_str(body).map_err(|_| Failure::unrecognized())
}

pub(crate) fn url(base: &str, params: &[(&str, &str)]) -> Done<Url> {
    Url::parse_with_params(base, params).map_err(|_| Failure::unrecognized())
}

/// `text` as a form value: spaces as `+`, only unreserved characters kept.
pub(crate) fn form_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A least-recently-used map of translations kept in memory, shared by every
/// service (each answer is keyed by service and settings).
struct Remembered {
    map: HashMap<String, String>,
    order: VecDeque<String>,
}

static REMEMBERED: Mutex<Option<Remembered>> = Mutex::new(None);
const REMEMBER: usize = 600;

fn remembered<T>(f: impl FnOnce(&mut Remembered) -> T) -> T {
    let mut guard = REMEMBERED.lock().expect("lock poisoned by a panic");
    f(guard.get_or_insert_with(|| Remembered {
        map: HashMap::new(),
        order: VecDeque::new(),
    }))
}

fn recall(key: &str) -> Option<String> {
    remembered(|r| {
        let value = r.map.get(key)?.clone();
        r.order.retain(|k| k != key);
        r.order.push_back(key.to_owned());
        Some(value)
    })
}

fn remember(key: String, value: String) {
    remembered(|r| {
        r.order.retain(|k| *k != key);
        r.order.push_back(key.clone());
        r.map.insert(key, value);
        while r.order.len() > REMEMBER {
            if let Some(old) = r.order.pop_front() {
                r.map.remove(&old);
            }
        }
    });
}

/// Forgets what is kept in memory.
pub(crate) fn forget() {
    remembered(|r| {
        r.map.clear();
        r.order.clear();
    });
}

// ---------------------------------------------------------------------
// Google

/// Text beyond this is sent in several requests; the address holds it all.
pub(crate) const GOOGLE_CHUNK: usize = 1200;
const GOOGLE_SPACING: Duration = Duration::from_millis(300);
const GOOGLE_COOLDOWNS: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(45),
    Duration::from_secs(120),
];

/// When the next request to the endpoint may go out: requests are spaced
/// apart, and after a 429 none go out for a while, longer each time it
/// answers so.
struct Pacing {
    next: Option<Instant>,
    cool_until: Option<Instant>,
    refusals: usize,
}

static PACING: Mutex<Pacing> = Mutex::new(Pacing {
    next: None,
    cool_until: None,
    refusals: 0,
});

fn pacing<T>(f: impl FnOnce(&mut Pacing) -> T) -> T {
    f(&mut PACING.lock().expect("lock poisoned by a panic"))
}

fn google_cooling() -> bool {
    pacing(|p| p.cool_until.is_some_and(|until| Instant::now() < until))
}

/// Waits for this request's turn. False while the endpoint is left alone
/// after a 429: the requests that waited behind the refused one are not
/// sent either.
async fn google_turn() -> bool {
    if google_cooling() {
        return false;
    }
    let now = Instant::now();
    let at = pacing(|p| {
        let at = p.next.filter(|next| *next > now).unwrap_or(now);
        p.next = Some(at + GOOGLE_SPACING);
        at
    });
    if at > now {
        tokio::time::sleep(at - now).await;
    }
    !google_cooling()
}

fn google_refused() {
    let now = Instant::now();
    let cooldown = pacing(|p| {
        let cooldown = GOOGLE_COOLDOWNS[p.refusals.min(GOOGLE_COOLDOWNS.len() - 1)];
        p.refusals += 1;
        let until = now + cooldown;
        p.cool_until = Some(until);
        if p.next.is_none_or(|next| until > next) {
            p.next = Some(until);
        }
        cooldown
    });
    crate::app_warn!(
        "Google Translate refused a request (429); pausing {} s",
        cooldown.as_secs()
    );
}

async fn google_ask(chunk: &str, target: &str, source: &str) -> Done<String> {
    let uri = url(
        "https://translate.googleapis.com/translate_a/single",
        &[
            ("client", "gtx"),
            ("sl", source),
            ("tl", target),
            ("dt", "t"),
            ("q", chunk),
        ],
    )?;
    if !google_turn().await {
        return Err(Failure::busy());
    }
    let (status, body) = send(http::client().get(uri), Duration::from_secs(15)).await?;
    if status == 429 {
        google_refused();
        return Err(Failure::busy());
    }
    pacing(|p| p.refusals = 0);
    if status != 200 {
        return Err(Failure::unavailable(status));
    }
    google_parse(&utf8(&body))
}

/// The translated text of the endpoint's `[[["译文","原文",…],…],…]` reply.
pub(crate) fn google_parse(body: &str) -> Done<String> {
    if let Ok(Value::Array(data)) = serde_json::from_str::<Value>(body)
        && let Some(Value::Array(segments)) = data.first()
    {
        return Ok(segments
            .iter()
            .filter_map(|s| s.as_array()?.first()?.as_str())
            .collect());
    }
    Err(Failure::unrecognized())
}

/// `text` cut into pieces of at most `max` characters, at line ends and
/// then spaces where it can, so that joining the pieces gives `text`.
pub(crate) fn split_text(text: &str, max: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let half = (max / 2) as isize;
    let mut chunks = Vec::new();
    let mut start = 0;
    while chars.len() - start > max {
        let window = &chars[start..start + max];
        let last = |c: char| {
            window
                .iter()
                .rposition(|&x| x == c)
                .map_or(-1, |i| i as isize)
        };
        let mut cut = last('\n');
        if cut < half {
            cut = last(' ');
        }
        let cut = if cut < half { max } else { cut as usize + 1 };
        chunks.push(chars[start..start + cut].iter().collect());
        start += cut;
    }
    if start < chars.len() {
        chunks.push(chars[start..].iter().collect());
    }
    chunks
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The language `text` seems to be written in, other than `target`: from
/// its script, and English from its common words. None when the letters
/// can't tell (French and German share English's).
fn google_guess(text: &str, target: &str) -> Option<&'static str> {
    for code in ["ja", "ko", "ru", "ar", "th", "hi", "zh-CN", "zh-TW", "en"] {
        if code == target || (code.starts_with("zh") && target.starts_with("zh")) {
            continue;
        }
        if lang::looks_like(text, code) {
            return Some(code);
        }
    }
    // Mostly Latin letters but no common English word seen: English is still
    // the likeliest for a YouTube comment.
    (target != "en" && lang::latin(text) && !lang::looks_like(text, target)).then_some("en")
}

async fn google_request(chunk: &str, target: &str) -> Done<String> {
    if chunk.trim().is_empty() {
        return Ok(chunk.to_owned());
    }
    let result = google_ask(chunk, target, "auto").await?;
    // Its guess at the language sometimes goes wrong (chatty text with
    // emoji), and the text comes back as it was: once more, in the language
    // the letters say it is in.
    if squeezed(&result) != squeezed(chunk) {
        return Ok(result);
    }
    match google_guess(chunk, target) {
        Some(source) => google_ask(chunk, target, source).await,
        None => Ok(result),
    }
}

async fn google_translate(text: &str, target: &str, from: Option<&str>) -> Done<String> {
    let source = from.map(lang::google_source_code);
    let mut out = String::new();
    for chunk in split_text(text, GOOGLE_CHUNK) {
        out.push_str(&match &source {
            None => google_request(&chunk, target).await?,
            Some(source) => google_ask(&chunk, target, source).await?,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// DeepL

fn deepl_code(target: &str) -> Option<String> {
    Some(
        match target {
            "zh-CN" => "ZH-HANS",
            "zh-TW" => "ZH-HANT",
            "en" => "EN-US",
            "pt" => "PT-BR",
            "iw" => "HE",
            "no" => "NB",
            "ar" | "bg" | "cs" | "da" | "de" | "el" | "es" | "et" | "fi" | "fr" | "hu" | "id"
            | "it" | "ja" | "ko" | "lt" | "lv" | "nl" | "pl" | "ro" | "ru" | "sk" | "sv" | "tr"
            | "uk" => return Some(target.to_uppercase()),
            _ => return None,
        }
        .to_owned(),
    )
}

/// DeepL names a source language without its variant.
fn deepl_source(from: Option<&str>) -> Option<String> {
    Some(deepl_code(from?)?.split('-').next()?.to_owned())
}

fn deepl_endpoint(key: &str) -> &'static str {
    if key.trim().ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    }
}

async fn deepl_batch(
    key: &str,
    lines: &[String],
    target: &str,
    from: Option<&str>,
) -> Done<Vec<String>> {
    let Some(code) = deepl_code(target) else {
        return Err(Failure::new("DeepL does not support this language", &[]));
    };
    let mut parts: Vec<String> = lines
        .iter()
        .map(|line| format!("text={}", form_encode(line)))
        .collect();
    parts.push(format!("target_lang={code}"));
    if let Some(source) = deepl_source(from) {
        parts.push(format!("source_lang={source}"));
    }
    let reply = post(
        url(deepl_endpoint(key), &[])?,
        &[
            ("Authorization", format!("DeepL-Auth-Key {}", key.trim())),
            (
                "Content-Type",
                "application/x-www-form-urlencoded".to_owned(),
            ),
        ],
        parts.join("&"),
        &[
            (403, message("The DeepL key is not valid", &[])),
            (
                456,
                message("The DeepL quota for this month is used up", &[]),
            ),
        ],
        Duration::from_secs(30),
    )
    .await?;
    let data = decode(&reply)?;
    let Some(list) = data.get("translations").and_then(Value::as_array) else {
        return Err(Failure::unrecognized());
    };
    Ok(list
        .iter()
        .filter_map(|item| item.get("text")?.as_str().map(str::to_owned))
        .collect())
}

// ---------------------------------------------------------------------
// Microsoft

fn microsoft_code(target: &str) -> &str {
    match target {
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "iw" => "he",
        "tl" => "fil",
        "jw" => "jv",
        "no" => "nb",
        _ => target,
    }
}

/// A browser's, which the keyless address asks for.
const EDGE_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36 Edg/142.0.0.0";

/// The translated texts of a reply: Translator v3's
/// `[{"translations": [{"text": …}]}, …]`, or plain strings.
pub(crate) fn microsoft_parse(data: &Value) -> Option<Vec<String>> {
    let items = data.as_array()?;
    let mut out = Vec::new();
    for item in items {
        if let Some(text) = item.as_str() {
            out.push(text.to_owned());
            continue;
        }
        let first = item
            .get("translations")
            .and_then(Value::as_array)
            .and_then(|t| t.first())
            .and_then(|t| t.get("text"))
            .and_then(Value::as_str);
        if let Some(text) = first {
            out.push(text.to_owned());
        } else if let Some(text) = item.get("text").and_then(Value::as_str) {
            out.push(text.to_owned());
        }
    }
    Some(out)
}

async fn microsoft_batch(
    key: &str,
    region: &str,
    lines: &[String],
    target: &str,
    from: Option<&str>,
) -> Done<Vec<String>> {
    let free = key.trim().is_empty();
    // Without a key: the address Microsoft Edge translates pages with. It
    // takes the texts as a JSON array of strings, needs no token, and
    // detects the source itself (a `from` of auto is refused).
    let source = from.map(microsoft_code);
    let to = microsoft_code(target);
    let mut params = Vec::new();
    if let Some(source) = source {
        params.push(("from", source));
    }
    params.push(("to", to));
    let uri = if free {
        params.push(("isEnterpriseClient", "false"));
        url(
            "https://edge.microsoft.com/translate/translatetext",
            &params,
        )?
    } else {
        params.insert(0, ("api-version", "3.0"));
        url(
            "https://api.cognitive.microsofttranslator.com/translate",
            &params,
        )?
    };
    let mut headers = Vec::new();
    if free {
        headers.push(("User-Agent", EDGE_USER_AGENT.to_owned()));
    } else {
        headers.push(("Ocp-Apim-Subscription-Key", key.trim().to_owned()));
        if !region.trim().is_empty() {
            headers.push(("Ocp-Apim-Subscription-Region", region.trim().to_owned()));
        }
    }
    headers.push(("Content-Type", "application/json".to_owned()));
    let body = if free {
        json!(lines)
    } else {
        Value::Array(lines.iter().map(|line| json!({ "Text": line })).collect())
    };
    let reply = post(
        uri,
        &headers,
        body.to_string(),
        &[(
            401,
            message("The Microsoft Translator key is not valid", &[]),
        )],
        Duration::from_secs(30),
    )
    .await?;
    microsoft_parse(&decode(&reply)?).ok_or_else(Failure::unrecognized)
}

// ---------------------------------------------------------------------
// DeepLX

fn deeplx_endpoint(server: &str) -> Done<Url> {
    match Url::parse(server.trim()) {
        Ok(mut uri) if matches!(uri.scheme(), "http" | "https") && uri.host_str().is_some() => {
            if uri.path().is_empty() || uri.path() == "/" {
                uri.set_path("/translate");
            }
            Ok(uri)
        }
        _ => Err(Failure::new("Fill in the DeepLX server address", &[])),
    }
}

fn deeplx_batch<'a>(
    server: &'a str,
    key: &'a str,
    lines: &'a [String],
    target: &'a str,
    from: Option<&'a str>,
) -> Boxed<'a, Done<Vec<String>>> {
    Box::pin(async move {
        let Some(code) = deepl_code(target) else {
            return Err(Failure::new("DeepL does not support this language", &[]));
        };
        let one = |text: String| async move {
            let mut headers = vec![("Content-Type", "application/json".to_owned())];
            if !key.trim().is_empty() {
                headers.push(("Authorization", format!("Bearer {}", key.trim())));
            }
            let target_lang = if code == "ZH-HANS" || code == "ZH-HANT" {
                "ZH"
            } else {
                code.split('-').next().unwrap_or(&code)
            };
            let reply = post(
                deeplx_endpoint(server)?,
                &headers,
                json!({
                    "text": text,
                    "source_lang": deepl_source(from).unwrap_or_else(|| "auto".to_owned()),
                    "target_lang": target_lang,
                })
                .to_string(),
                &[(401, message("The DeepLX key is invalid", &[]))],
                Duration::from_secs(30),
            )
            .await?;
            match decode(&reply)?.get("data").and_then(Value::as_str) {
                Some(text) => Ok(text.to_owned()),
                None => Err(Failure::unrecognized()),
            }
        };
        if lines.len() == 1 {
            return Ok(vec![one(lines[0].clone()).await?]);
        }
        let joined: Vec<String> = one(lines.join("\n"))
            .await?
            .split('\n')
            .map(str::to_owned)
            .collect();
        if joined.len() == lines.len() {
            return Ok(joined);
        }
        // Asked again in halves side by side, not line after line.
        let (head, tail) = lines.split_at(lines.len() / 2);
        let (head, tail) = tokio::join!(
            deeplx_batch(server, key, head, target, from),
            deeplx_batch(server, key, tail, target, from)
        );
        Ok([head?, tail?].concat())
    })
}

// ---------------------------------------------------------------------
// The services together

/// A service ready to translate, with the settings it needs.
#[derive(Clone)]
pub(crate) enum Engine {
    Google,
    Microsoft {
        key: String,
        region: String,
    },
    DeepL {
        key: String,
    },
    DeepLx {
        server: String,
        key: String,
    },
    Hunyuan,
    Baidu {
        app_id: String,
        key: String,
    },
    Libre {
        server: String,
        key: String,
    },
    MyMemory {
        email: String,
    },
    Ai(Ai),
    /// A service whose key is not filled in: every text fails with `message`.
    Failing(String),
}

impl Engine {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Engine::Google => "google",
            Engine::Microsoft { .. } => "microsoft",
            Engine::DeepL { .. } => "deepl",
            Engine::DeepLx { .. } => "deeplx",
            Engine::Hunyuan => "hunyuan",
            Engine::Baidu { .. } => "baidu",
            Engine::Libre { .. } => "libre",
            Engine::MyMemory { .. } => "mymemory",
            Engine::Ai(_) => "ai",
            Engine::Failing(_) => "failing",
        }
    }

    /// How many lines go in one request, for the services that take lines.
    fn batch_size(&self) -> usize {
        match self {
            Engine::Microsoft { .. } => 100,
            Engine::DeepL { .. } | Engine::Baidu { .. } => 50,
            Engine::DeepLx { .. } => 30,
            Engine::Hunyuan => 20,
            Engine::Libre { .. } => 25,
            _ => 1,
        }
    }

    /// Whether it takes a list of lines, each in a language of its own.
    pub fn takes_lists(&self) -> bool {
        self.batch_size() > 1
    }

    /// How many characters of text to hand this service at a time.
    pub fn chunk_length(&self) -> usize {
        match self {
            // A model writes its answer a word at a time: half as much text
            // starts subtitles twice as soon, and the lines before go along.
            Engine::Ai(_) => 1500,
            Engine::Hunyuan | Engine::DeepLx { .. } | Engine::Libre { .. } => 1000,
            Engine::Baidu { .. } => 2000,
            Engine::DeepL { .. } | Engine::Microsoft { .. } => 5000,
            _ => GOOGLE_CHUNK,
        }
    }

    /// The AI interface, when it reads earlier lines as context.
    pub fn ai_with_context(&self) -> Option<&Ai> {
        match self {
            Engine::Ai(ai) if ai.context_lines > 0 => Some(ai),
            _ => None,
        }
    }

    /// `text` in `target`; `scope` names the settings, so another service or
    /// setup translates afresh. Empty text comes back as it is.
    pub async fn translate(
        &self,
        text: &str,
        target: &str,
        from: Option<&str>,
        scope: &str,
    ) -> Done<String> {
        if text.trim().is_empty() {
            return Ok(text.to_owned());
        }
        if let Engine::Failing(message) = self {
            return Err(Failure {
                message: message.clone(),
                busy: false,
            });
        }
        let key = format!(
            "{}\0{scope}\0{target}\0{}\0{text}",
            self.kind(),
            from.unwrap_or_default()
        );
        if let Some(hit) = recall(&key) {
            return Ok(hit);
        }
        let result = self.uncached(text, target, from).await?;
        remember(key, result.clone());
        Ok(result)
    }

    async fn uncached(&self, text: &str, target: &str, from: Option<&str>) -> Done<String> {
        match self {
            Engine::Google => google_translate(text, target, from).await,
            Engine::MyMemory { email } => mymemory_translate(email, text, target, from).await,
            Engine::Ai(ai) => ai.translate_uncached(text, target, from).await,
            Engine::Failing(_) => Err(Failure::unrecognized()),
            _ => self.by_lines(text, target, from).await,
        }
    }

    /// A service that translates a list of lines at a time. Empty lines are
    /// not sent and stay where they are, so the line count never changes.
    async fn by_lines(&self, text: &str, target: &str, from: Option<&str>) -> Done<String> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
        let indexes: Vec<usize> = (0..lines.len())
            .filter(|&i| !lines[i].trim().is_empty())
            .collect();
        for part in indexes.chunks(self.batch_size()) {
            let asked: Vec<String> = part.iter().map(|&i| lines[i].to_owned()).collect();
            let result = self.batch(&asked, target, from).await?;
            if result.len() != part.len() {
                return Err(Failure::unrecognized());
            }
            for (&i, line) in part.iter().zip(result) {
                out[i] = line.replace("\r\n", " ").replace(['\r', '\n'], " ");
            }
        }
        Ok(out.join("\n"))
    }

    async fn batch(&self, lines: &[String], target: &str, from: Option<&str>) -> Done<Vec<String>> {
        match self {
            Engine::DeepL { key } => deepl_batch(key, lines, target, from).await,
            Engine::Microsoft { key, region } => {
                microsoft_batch(key, region, lines, target, from).await
            }
            Engine::DeepLx { server, key } => deeplx_batch(server, key, lines, target, from).await,
            Engine::Hunyuan => hunyuan_batch(lines, target, from).await,
            Engine::Baidu { app_id, key } => baidu_batch(app_id, key, lines, target, from).await,
            Engine::Libre { server, key } => libre_batch(server, key, lines, target, from).await,
            _ => Err(Failure::unrecognized()),
        }
    }
}

/// The models `base_url` lists at `/models`, for picking one.
pub(crate) async fn ai_models(base_url: &str, key: &str) -> Done<Vec<String>> {
    crate::translate_ai::list_models(base_url, key).await
}

/// The sorted ids of a `/models` answer.
pub(crate) fn model_ids(data: &Value) -> Option<Vec<String>> {
    let list = match data {
        Value::Object(map) => map
            .get("data")
            .filter(|v| !v.is_null())
            .or_else(|| map.get("models"))?,
        other => other,
    };
    let ids: BTreeSet<String> = list
        .as_array()?
        .iter()
        .filter_map(|item| {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                Some(id.to_owned())
            } else {
                item.get("name")
                    .and_then(Value::as_str)
                    .map(|name| name.replacen("models/", "", 1))
            }
        })
        .collect();
    Some(ids.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_waiting_behind_a_refused_one_are_not_sent() {
        let rested = || Pacing {
            next: None,
            cool_until: None,
            refusals: 0,
        };
        pacing(|p| {
            *p = Pacing {
                next: Some(Instant::now() + Duration::from_millis(60)),
                ..rested()
            }
        });
        let (waited, later) = http::runtime().block_on(async {
            tokio::join!(google_turn(), async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                google_refused();
                google_turn().await
            })
        });
        pacing(|p| *p = rested());
        assert!(!waited && !later);
    }
    #[test]
    fn google_reply_segments_are_joined() {
        let body = r#"[[["你好，","Hello, ",null],["世界\n","world\n"]],null,"en"]"#;
        assert_eq!(google_parse(body).as_deref(), Ok("你好，世界\n"));
        assert!(google_parse("<html>").is_err());
        assert!(google_parse("{}").is_err());
    }
    #[test]
    fn long_text_is_cut_at_line_ends_and_joins_back() {
        let text: String = (0..30)
            .map(|i| format!("line number {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let chunks = split_text(&text, 100);
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.chars().count() <= 100));
        assert_eq!(chunks.concat(), text);
        let x = "x".repeat(250);
        assert_eq!(split_text(&x, 100).concat(), x);
        assert_eq!(split_text("short", 100), vec!["short"]);
        assert!(split_text("", 100).is_empty());
    }
    #[test]
    fn form_values_are_percent_encoded() {
        assert_eq!(form_encode("a b&c=é~"), "a+b%26c%3D%C3%A9~");
    }
    #[test]
    fn deepl_codes() {
        assert_eq!(deepl_code("zh-CN").as_deref(), Some("ZH-HANS"));
        assert_eq!(deepl_code("en").as_deref(), Some("EN-US"));
        assert_eq!(deepl_code("ja").as_deref(), Some("JA"));
        assert_eq!(deepl_code("no").as_deref(), Some("NB"));
        assert_eq!(deepl_code("th"), None);
        assert_eq!(deepl_source(Some("pt")).as_deref(), Some("PT"));
        assert_eq!(deepl_source(Some("zh-Hans")), None);
        assert_eq!(deepl_source(None), None);
        assert!(deepl_endpoint("abc:fx").contains("api-free"));
        assert!(!deepl_endpoint("abc").contains("api-free"));
    }
    #[test]
    fn microsoft_codes_and_replies() {
        assert_eq!(microsoft_code("zh-CN"), "zh-Hans");
        assert_eq!(microsoft_code("iw"), "he");
        assert_eq!(microsoft_code("fr"), "fr");
        let v3 = json!([
            {"translations": [{"text": "a", "to": "fr"}]},
            {"translations": []},
            {"text": "c"},
            "d"
        ]);
        assert_eq!(
            microsoft_parse(&v3),
            Some(vec!["a".into(), "c".into(), "d".into()])
        );
        assert_eq!(microsoft_parse(&json!({})), None);
    }
    #[test]
    fn deeplx_address_gets_its_path() {
        let path = |s: &str| deeplx_endpoint(s).map(|u| u.path().to_owned());
        assert_eq!(path("http://localhost:1188"), Ok("/translate".to_owned()));
        assert_eq!(path("http://h/custom"), Ok("/custom".to_owned()));
        assert!(path("localhost").is_err());
    }
    #[test]
    fn model_lists_are_sorted_and_cleaned() {
        let data = json!({"data": [{"id": "b"}, {"id": "a"}, {"name": "models/c"}, {"id": "a"}]});
        assert_eq!(
            model_ids(&data),
            Some(vec!["a".into(), "b".into(), "c".into()])
        );
        assert_eq!(model_ids(&json!([{"id": "z"}])), Some(vec!["z".into()]));
        assert_eq!(
            model_ids(&json!({"models": [{"name": "models/m"}]})),
            Some(vec!["m".into()])
        );
        assert_eq!(model_ids(&json!({"x": 1})), None);
    }
    #[test]
    fn dart_strings() {
        assert_eq!(dart_string(Some(&json!(200))), "200");
        assert_eq!(dart_string(Some(&json!("200"))), "200");
        assert_eq!(dart_string(None), "null");
    }
    #[test]
    fn failures_carry_their_messages() {
        assert!(Failure::busy().busy);
        assert!(!Failure::network().busy);
        assert!(Failure::unavailable(503).message.contains("503"));
    }
}
