//! The other translation services (lib/translation_services.dart): Tencent
//! Hunyuan, Baidu, LibreTranslate and MyMemory.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_net::http;
use reqwest::Url;
use serde_json::{Value, json};

use crate::translate_services::{
    Boxed, Done, Failure, dart_string, decode, form_encode, post, send, url, utf8,
};

// ---------------------------------------------------------------------
// Tencent Hunyuan

const HUNYUAN: &str = "https://translate.hunyuan.tencent.com";
const HUNYUAN_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
const HUNYUAN_LANGUAGES: [&str; 38] = [
    "zh", "zh-TR", "yue", "en", "ja", "ko", "fr", "de", "es", "pt", "ru", "ar", "it", "th", "tr",
    "vi", "ms", "id", "fil", "hi", "pl", "cs", "nl", "km", "my", "fa", "gu", "ur", "te", "mr",
    "he", "bn", "ta", "uk", "bo", "kk", "mn", "ug",
];

/// Its code for `target`, or none when it does not translate into it.
pub(crate) fn hunyuan_code(target: &str) -> Option<String> {
    let code = match target {
        "zh-CN" | "zh-Hans" | "zh" => "zh",
        "zh-TW" | "zh-HK" | "zh-Hant" => "zh-TR",
        "iw" => "he",
        "tl" => "fil",
        _ => target.split('-').next().unwrap_or_default(),
    };
    HUNYUAN_LANGUAGES.contains(&code).then(|| code.to_owned())
}

#[derive(Clone)]
struct HunyuanAuth {
    id: String,
    token: String,
    expires: Option<Instant>,
}

static HUNYUAN_AUTH: Mutex<Option<HunyuanAuth>> = Mutex::new(None);

/// Only a UUID is accepted; made once for this run.
static DEVICE_ID: LazyLock<String> = LazyLock::new(new_device_id);

pub(crate) fn new_device_id() -> String {
    let mut b = [0u8; 16];
    match lumtub_platform::vault::random(16) {
        Some(random) => b.copy_from_slice(&random[..16]),
        None => {
            // Without the system's randomness: the clock and the address of a
            // local make an id no one else shares.
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let salt = &b as *const _ as usize as u128;
            b.copy_from_slice(&(nanos ^ salt.rotate_left(64)).to_le_bytes());
        }
    }
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

async fn hunyuan_sign_in() -> Done<HunyuanAuth> {
    let reply = post(
        url(&format!("{HUNYUAN}/api/login/anon"), &[])?,
        &[
            ("Accept", "application/json".to_owned()),
            ("Content-Type", "application/json".to_owned()),
            ("X-Source", "pc_plugin".to_owned()),
            ("User-Agent", HUNYUAN_USER_AGENT.to_owned()),
        ],
        json!({ "deviceId": *DEVICE_ID }).to_string(),
        &[],
        Duration::from_secs(20),
    )
    .await?;
    let data = decode(&reply)?;
    let field = |a: &str, b: &str| {
        data.get(a)
            .or_else(|| data.get(b))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let (Some(id), Some(token)) = (field("userId", "user_id"), field("token", "token")) else {
        return Err(Failure::unrecognized());
    };
    let seconds = data
        .get("maxAge")
        .or_else(|| data.get("max_age"))
        .and_then(Value::as_f64)
        .map_or(0, |n| n as i64);
    Ok(HunyuanAuth {
        id,
        token,
        expires: (seconds > 0)
            .then(|| Instant::now() + Duration::from_secs((seconds - 60).max(0) as u64)),
    })
}

async fn hunyuan_authorize(fresh: bool) -> Done<HunyuanAuth> {
    {
        let mut kept = HUNYUAN_AUTH.lock().unwrap_or_else(PoisonError::into_inner);
        if fresh {
            *kept = None;
        } else if let Some(auth) = kept
            .as_ref()
            .filter(|a| a.expires.is_none_or(|e| Instant::now() < e))
        {
            return Ok(auth.clone());
        }
    }
    let auth = hunyuan_sign_in().await?;
    *HUNYUAN_AUTH.lock().unwrap_or_else(PoisonError::into_inner) = Some(auth.clone());
    Ok(auth)
}

/// The translation in `body`: server-sent events shaped like chat
/// completions, or one JSON answer. Fails when the text was refused.
pub(crate) fn hunyuan_parse(body: &str) -> Done<String> {
    let trimmed = body.trim_start();
    if trimmed.starts_with('{') {
        let data = decode(trimmed)?;
        if data.get("error").is_some_and(|e| !e.is_null()) {
            return Err(Failure::unrecognized());
        }
        let text = data
            .get("translated_text")
            .filter(|v| !v.is_null())
            .or_else(|| data.get("translation"));
        return Ok(text.and_then(Value::as_str).unwrap_or_default().to_owned());
    }
    let mut out = String::new();
    for line in body.split(['\n', '\r']) {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        let Ok(Value::Object(frame)) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        let choice = frame
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .filter(|c| c.is_object());
        if let Some(content) = choice
            .and_then(|c| c.get("delta"))
            .and_then(|d| d.get("content"))
            .and_then(Value::as_str)
        {
            out.push_str(content);
        }
        if choice
            .and_then(|c| c.get("finish_reason"))
            .and_then(Value::as_str)
            == Some("content_filter")
        {
            return Err(Failure::new(
                "Tencent Hunyuan refused to translate this text",
                &[],
            ));
        }
    }
    Ok(out)
}

async fn hunyuan_one(text: &str, code: &str, source: &str) -> Done<String> {
    for attempt in 0.. {
        let auth = hunyuan_authorize(attempt > 0).await?;
        let request = http::client()
            .post(format!("{HUNYUAN}/api/v1/translate"))
            .header("Accept", "text/event-stream")
            .header("Cache-Control", "no-cache")
            .header("Content-Type", "application/json")
            .header("User-Agent", HUNYUAN_USER_AGENT)
            .header("X-Source", "pc_plugin")
            .header("X-ID", auth.id)
            .header("X-Token", auth.token)
            .body(
                json!({
                    "source_text": text,
                    "source_language": source,
                    "target_language": code,
                    "scene": "web_auto",
                })
                .to_string(),
            );
        let (status, body) = send(request, Duration::from_secs(30)).await?;
        // A token it no longer takes, or an empty answer, is what an expired
        // sign-in looks like: sign in again once.
        if (status == 401 || status == 403) && attempt == 0 {
            continue;
        }
        if status == 429 {
            return Err(Failure::busy());
        }
        if status != 200 {
            return Err(Failure::unavailable(status));
        }
        let translated = hunyuan_parse(&utf8(&body))?.trim().to_owned();
        if !translated.is_empty() {
            return Ok(translated);
        }
        if attempt > 0 {
            return Err(Failure::unrecognized());
        }
    }
    Err(Failure::unrecognized())
}

/// The `count` lines of a reply to lines sent as `[1] text`, `[2] text`,
/// without their numbers; none when they are not all there, in order.
pub(crate) fn numbered_lines(reply: &str, count: usize) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for line in reply.split(['\n', '\r']) {
        if line.trim().is_empty() {
            continue;
        }
        let rest = line.trim_start().strip_prefix('[')?;
        let (digits, rest) = rest.split_once(']')?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if digits.parse::<usize>().ok()? != out.len() + 1 {
            return None;
        }
        let mut chars = rest.chars();
        let text = match chars.next() {
            Some(c) if c.is_whitespace() => chars.as_str(),
            _ => rest,
        };
        out.push(text.trim().to_owned());
    }
    (out.len() == count).then_some(out)
}

pub(crate) fn hunyuan_batch<'a>(
    lines: &'a [String],
    target: &'a str,
    from: Option<&'a str>,
) -> Boxed<'a, Done<Vec<String>>> {
    Box::pin(async move {
        let Some(code) = hunyuan_code(target) else {
            return Err(Failure::new(
                "Tencent Hunyuan does not translate into this language",
                &[],
            ));
        };
        let source = from
            .and_then(hunyuan_code)
            .unwrap_or_else(|| "auto".to_owned());
        if lines.len() == 1 {
            return Ok(vec![hunyuan_one(&lines[0], &code, &source).await?]);
        }
        // Lines joined plainly come back as one paragraph; numbered, they keep
        // their places. A reply that still does not fit is asked again in halves.
        let numbered: Vec<String> = lines
            .iter()
            .enumerate()
            .map(|(i, line)| format!("[{}] {line}", i + 1))
            .collect();
        let reply = hunyuan_one(&numbered.join("\n"), &code, &source).await?;
        if let Some(out) = numbered_lines(&reply, lines.len()) {
            return Ok(out);
        }
        let (head, tail) = lines.split_at(lines.len() / 2);
        let (head, tail) = tokio::join!(
            hunyuan_batch(head, target, from),
            hunyuan_batch(tail, target, from)
        );
        Ok([head?, tail?].concat())
    })
}

// ---------------------------------------------------------------------
// Baidu

fn baidu_code(target: &str) -> &str {
    match target {
        "zh-CN" => "zh",
        "zh-TW" => "cht",
        "ja" => "jp",
        "ko" => "kor",
        "fr" => "fra",
        "es" => "spa",
        "vi" => "vie",
        "ar" => "ara",
        _ => target,
    }
}

/// MD5 of `data` as lower-case hex, for Baidu's signature.
pub(crate) fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for block in padded.chunks(64) {
        let m: Vec<u32> = block
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(k[i])
                .wrapping_add(m[g])
                .rotate_left(S[i]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
    state
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) async fn baidu_batch(
    app_id: &str,
    key: &str,
    lines: &[String],
    target: &str,
    from: Option<&str>,
) -> Done<Vec<String>> {
    if app_id.trim().is_empty() {
        return Err(Failure::new(
            "Fill in the Baidu Translate APP ID in Settings first",
            &[],
        ));
    }
    let query = lines.join("\n");
    let salt = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        .to_string();
    let sign = md5_hex(format!("{}{query}{salt}{}", app_id.trim(), key.trim()).as_bytes());
    let body = [
        ("q", query.as_str()),
        ("from", from.map_or("auto", baidu_code)),
        ("to", baidu_code(target)),
        ("appid", app_id.trim()),
        ("salt", salt.as_str()),
        ("sign", sign.as_str()),
    ]
    .iter()
    .map(|(name, value)| format!("{name}={}", form_encode(value)))
    .collect::<Vec<_>>()
    .join("&");
    let reply = post(
        url("https://fanyi-api.baidu.com/api/trans/vip/translate", &[])?,
        &[(
            "Content-Type",
            "application/x-www-form-urlencoded".to_owned(),
        )],
        body,
        &[],
        Duration::from_secs(30),
    )
    .await?;
    let data = decode(&reply)?;
    if let Some(code) = data.get("error_code").filter(|c| !c.is_null()) {
        let code = dart_string(Some(code));
        if code != "52000" {
            if code == "54003" || code == "54005" {
                return Err(Failure::busy());
            }
            return Err(match code.as_str() {
                "52003" | "54001" => {
                    Failure::new("The Baidu Translate APP ID or key is invalid", &[])
                }
                "54004" => Failure::new("The Baidu Translate account is out of credit", &[]),
                other => Failure::unavailable(other),
            });
        }
    }
    let Some(list) = data.get("trans_result").and_then(Value::as_array) else {
        return Err(Failure::unrecognized());
    };
    Ok(list
        .iter()
        .filter_map(|item| item.get("dst")?.as_str().map(str::to_owned))
        .collect())
}

// ---------------------------------------------------------------------
// LibreTranslate

/// The codes LibreTranslate may know `target` (Google's code) by, the
/// current one first: servers before 1.6 call Chinese `zh` and `zt`.
pub(crate) fn libre_codes(target: &str) -> Vec<String> {
    let list: &[&str] = match target {
        "zh-CN" => &["zh-Hans", "zh", "zh-CN"],
        "zh-TW" => &["zh-Hant", "zt", "zh-TW"],
        "iw" => &["he", "iw"],
        "jw" => &["jv", "jw"],
        "no" => &["nb", "no"],
        "tl" => &["tl", "fil"],
        "pt" => &["pt", "pt-BR"],
        _ => {
            let mut out = vec![target.to_owned()];
            if let Some((base, _)) = target.split_once('-') {
                out.push(base.to_owned());
            }
            return out;
        }
    };
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// Every code a `/languages` answer lists, as a language or a target.
pub(crate) fn libre_parse_languages(data: &Value) -> Option<HashSet<String>> {
    let mut out = HashSet::new();
    for item in data.as_array()? {
        if let Some(code) = item.get("code").and_then(Value::as_str) {
            out.insert(code.to_owned());
        }
        if let Some(targets) = item.get("targets").and_then(Value::as_array) {
            out.extend(targets.iter().filter_map(Value::as_str).map(str::to_owned));
        }
    }
    Some(out)
}

type KnownLanguages = Mutex<HashMap<String, HashSet<String>>>;
static LIBRE_LANGUAGES: LazyLock<KnownLanguages> = LazyLock::new(Mutex::default);
static LIBRE_FAILED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

fn libre_base(server: &str) -> String {
    server.trim().trim_end_matches('/').to_owned()
}

fn libre_endpoint(server: &str) -> Done<Url> {
    match Url::parse(&format!("{}/translate", libre_base(server))) {
        Ok(uri) if matches!(uri.scheme(), "http" | "https") && uri.host_str().is_some() => Ok(uri),
        _ => Err(Failure::new(
            "Fill in the LibreTranslate server address",
            &[],
        )),
    }
}

/// The target languages each server lists at `/languages`, asked once; a
/// failed ask is tried again after ten minutes.
async fn libre_known(base: &str) -> Option<HashSet<String>> {
    if let Some(have) = LIBRE_LANGUAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(base)
    {
        return Some(have.clone());
    }
    if LIBRE_FAILED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(base)
        .is_some_and(|at| at.elapsed() < Duration::from_secs(600))
    {
        return None;
    }
    let asked = async {
        let uri = Url::parse(&format!("{base}/languages")).ok()?;
        let (status, body) = send(http::client().get(uri), Duration::from_secs(15))
            .await
            .ok()?;
        let data = (status == 200).then(|| serde_json::from_slice::<Value>(&body).ok())??;
        libre_parse_languages(&data).filter(|codes| !codes.is_empty())
    }
    .await;
    match asked {
        Some(codes) => {
            LIBRE_LANGUAGES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(base.to_owned(), codes.clone());
            Some(codes)
        }
        None => {
            LIBRE_FAILED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(base.to_owned(), Instant::now());
            None
        }
    }
}

/// The code this server knows `target` by: the first of [libre_codes] its
/// `/languages` lists, or the first when the list can't be had. None when
/// the server lists languages and this one is not among them.
async fn libre_code_for(base: &str, target: &str) -> Option<String> {
    let codes = libre_codes(target);
    match libre_known(base).await {
        None => codes.into_iter().next(),
        Some(known) => codes.into_iter().find(|code| known.contains(code)),
    }
}

pub(crate) async fn libre_batch(
    server: &str,
    key: &str,
    lines: &[String],
    target: &str,
    from: Option<&str>,
) -> Done<Vec<String>> {
    let uri = libre_endpoint(server)?;
    let base = libre_base(server);
    let Some(code) = libre_code_for(&base, target).await else {
        return Err(Failure::new(
            "{0} does not support this language",
            &["LibreTranslate"],
        ));
    };
    let source = match from {
        Some(from) => libre_code_for(&base, from).await,
        None => None,
    };
    let mut body = json!({
        "q": lines,
        "source": source.unwrap_or_else(|| "auto".to_owned()),
        "target": code,
        "format": "text",
    });
    if !key.trim().is_empty() {
        body["api_key"] = json!(key.trim());
    }
    let reply = post(
        uri,
        &[("Content-Type", "application/json".to_owned())],
        body.to_string(),
        &[],
        Duration::from_secs(60),
    )
    .await?;
    let data = decode(&reply)?;
    match data.get("translatedText") {
        Some(Value::String(text)) => Ok(vec![text.clone()]),
        Some(Value::Array(list)) if list.iter().all(Value::is_string) => Ok(list
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()),
        _ => Err(Failure::unrecognized()),
    }
}

// ---------------------------------------------------------------------
// MyMemory

/// The most bytes a request may carry, and a text may have in all.
pub(crate) const MYMEMORY_REQUEST: usize = 500;
pub(crate) const MYMEMORY_TEXT: usize = 1500;

/// Until when the allowance is used up, in seconds since the epoch: the
/// next midnight UTC, when it starts again.
static MYMEMORY_COOL_UNTIL: AtomicU64 = AtomicU64::new(0);

fn epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether MyMemory said its allowance is used up, until midnight UTC.
pub(crate) fn mymemory_cooling() -> bool {
    epoch_seconds() < MYMEMORY_COOL_UNTIL.load(Ordering::Relaxed)
}

fn mymemory_code(target: &str) -> &str {
    match target {
        "iw" => "he",
        "jw" => "jv",
        _ => target,
    }
}

/// `text` in requests of at most [MYMEMORY_REQUEST] bytes: by line, and a
/// line by sentence. None when a sentence alone is too long.
pub(crate) fn mymemory_pieces(text: &str) -> Option<Vec<String>> {
    let ends = ['.', '!', '?', '。', '！', '？'];
    let mut pieces = Vec::new();
    for line in text.split('\n') {
        if line.len() <= MYMEMORY_REQUEST {
            pieces.push(line.to_owned());
            continue;
        }
        let mut part = String::new();
        let mut rest = line;
        loop {
            // A sentence is letters up to its end marks and the space after;
            // marks before any letter belong to no sentence.
            rest = rest.trim_start_matches(ends);
            if rest.is_empty() {
                break;
            }
            let body = rest.find(ends).unwrap_or(rest.len());
            let marks = rest[body..]
                .find(|c| !ends.contains(&c))
                .unwrap_or(rest.len() - body);
            let spaces = rest[body + marks..]
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len() - body - marks);
            let (sentence, next) = rest.split_at(body + marks + spaces);
            rest = next;
            if sentence.len() > MYMEMORY_REQUEST {
                return None;
            }
            if part.len() + sentence.len() > MYMEMORY_REQUEST {
                pieces.push(std::mem::take(&mut part));
            }
            part.push_str(sentence);
        }
        if !part.is_empty() {
            pieces.push(part);
        }
    }
    Some(pieces)
}

fn mymemory_used_up() -> Failure {
    MYMEMORY_COOL_UNTIL.store((epoch_seconds() / 86_400 + 1) * 86_400, Ordering::Relaxed);
    Failure::busy()
}

async fn mymemory_one(email: &str, text: &str, target: &str, from: Option<&str>) -> Done<String> {
    let email = email.trim();
    let langpair = format!(
        "{}|{}",
        from.map_or("autodetect", mymemory_code),
        mymemory_code(target)
    );
    let mut params = vec![("q", text), ("langpair", langpair.as_str())];
    if email.contains('@') {
        params.push(("de", email));
    }
    let uri = url("https://api.mymemory.translated.net/get", &params)?;
    let (status, body) = send(http::client().get(uri), Duration::from_secs(20)).await?;
    let data = if matches!(status, 200 | 429 | 403) {
        Some(decode(&utf8(&body))?)
    } else {
        None
    };
    let Some(data) = data.filter(Value::is_object) else {
        return Err(if status == 429 {
            mymemory_used_up()
        } else {
            Failure::unavailable(status)
        });
    };
    let status = dart_string(data.get("responseStatus"));
    let details = data
        .get("responseDetails")
        .filter(|d| !d.is_null())
        .map_or_else(String::new, |d| dart_string(Some(d)));
    if data.get("quotaFinished") == Some(&Value::Bool(true))
        || status == "429"
        || details
            .to_uppercase()
            .contains("USED ALL AVAILABLE FREE TRANSLATIONS")
    {
        return Err(mymemory_used_up());
    }
    let translated = data
        .get("responseData")
        .and_then(|d| d.get("translatedText"))
        .and_then(Value::as_str);
    match translated {
        Some(text) if status == "200" => Ok(text.to_owned()),
        _ => Err(Failure::unavailable(status)),
    }
}

pub(crate) async fn mymemory_translate(
    email: &str,
    text: &str,
    target: &str,
    from: Option<&str>,
) -> Done<String> {
    if mymemory_cooling() {
        return Err(Failure::busy());
    }
    let too_long = || Failure::new("This text is too long for {0}", &["MyMemory"]);
    if text.len() > MYMEMORY_TEXT {
        return Err(too_long());
    }
    let pieces = mymemory_pieces(text).ok_or_else(too_long)?;
    let mut out = Vec::new();
    // Lines that end up in one request stay joined; the rest keep their breaks.
    for piece in pieces {
        out.push(if piece.trim().is_empty() {
            piece
        } else {
            mymemory_one(email, &piece, target, from).await?
        });
    }
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::message;

    #[test]
    fn hunyuan_codes() {
        assert_eq!(hunyuan_code("zh-CN").as_deref(), Some("zh"));
        assert_eq!(hunyuan_code("zh-TW").as_deref(), Some("zh-TR"));
        assert_eq!(hunyuan_code("iw").as_deref(), Some("he"));
        assert_eq!(hunyuan_code("pt-BR").as_deref(), Some("pt"));
        assert_eq!(hunyuan_code("sw"), None);
    }
    #[test]
    fn hunyuan_replies() {
        let events = "data: {\"choices\":[{\"delta\":{\"content\":\"你\"}}]}\n\n\
            data: {\"choices\":[{\"delta\":{\"content\":\"好\"}}]}\r\n\
            data: [DONE]\ndata: {\"choices\":[{\"delta\":{\"content\":\"!\"}}]}";
        assert_eq!(hunyuan_parse(events).as_deref(), Ok("你好"));
        assert_eq!(
            hunyuan_parse(" {\"translated_text\": \"hi\"}").as_deref(),
            Ok("hi")
        );
        assert_eq!(
            hunyuan_parse("{\"translation\": \"yo\"}").as_deref(),
            Ok("yo")
        );
        assert!(hunyuan_parse("{\"error\": {\"code\": 1}}").is_err());
        let refused = "data: {\"choices\":[{\"finish_reason\":\"content_filter\"}]}";
        assert_eq!(
            hunyuan_parse(refused).unwrap_err().message,
            message("Tencent Hunyuan refused to translate this text", &[])
        );
        assert_eq!(hunyuan_parse("").as_deref(), Ok(""));
    }
    #[test]
    fn numbered_replies_keep_their_places() {
        let reply = "[1] 一\n\n[2]二\n [3]  三 ";
        assert_eq!(
            numbered_lines(reply, 3),
            Some(vec!["一".into(), "二".into(), "三".into()])
        );
        assert_eq!(numbered_lines("[1] a\n[3] c", 2), None);
        assert_eq!(numbered_lines("[1] a\nplain", 2), None);
        assert_eq!(numbered_lines("[1] a", 2), None);
        assert_eq!(numbered_lines("", 0), Some(vec![]));
    }
    #[test]
    fn a_device_id_is_a_uuid() {
        let id = new_device_id();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!("89ab".contains(&id[19..20]));
        assert_ne!(id, new_device_id());
    }
    #[test]
    fn md5_matches_known_digests() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog"),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
        let long = "a".repeat(1000);
        assert_eq!(md5_hex(long.as_bytes()), "cabe45dcc9ae5b66ba86600cca6b8ba8");
    }
    #[test]
    fn baidu_codes() {
        assert_eq!(baidu_code("zh-CN"), "zh");
        assert_eq!(baidu_code("zh-TW"), "cht");
        assert_eq!(baidu_code("ja"), "jp");
        assert_eq!(baidu_code("de"), "de");
    }
    #[test]
    fn libre_codes_try_the_current_one_first() {
        assert_eq!(libre_codes("zh-CN"), ["zh-Hans", "zh", "zh-CN"]);
        assert_eq!(libre_codes("zh-TW"), ["zh-Hant", "zt", "zh-TW"]);
        assert_eq!(libre_codes("iw"), ["he", "iw"]);
        assert_eq!(libre_codes("fr"), ["fr"]);
        assert_eq!(libre_codes("en-GB"), ["en-GB", "en"]);
    }
    #[test]
    fn libre_lists_languages_and_targets() {
        let data = json!([
            {"code": "en", "name": "English", "targets": ["de", "zh-Hans"]},
            {"code": "de", "targets": ["en"]},
            "junk"
        ]);
        let codes = libre_parse_languages(&data).unwrap_or_default();
        for code in ["en", "de", "zh-Hans"] {
            assert!(codes.contains(code), "{code}");
        }
        assert_eq!(codes.len(), 3);
        assert!(libre_parse_languages(&json!({})).is_none());
        assert_eq!(libre_base(" http://a.b/c// "), "http://a.b/c");
        assert!(libre_endpoint("ftp://x").is_err());
        assert!(libre_endpoint("").is_err());
        assert_eq!(
            libre_endpoint("https://lt.example/").map(|u| u.to_string()),
            Ok("https://lt.example/translate".to_owned())
        );
    }
    #[test]
    fn mymemory_pieces_follow_lines_and_sentences() {
        assert_eq!(
            mymemory_pieces("one\ntwo\n\nthree"),
            Some(vec!["one".into(), "two".into(), "".into(), "three".into()])
        );
        let sentence = format!("{}. ", "a".repeat(300));
        let long = sentence.repeat(3);
        let pieces = mymemory_pieces(&long).unwrap_or_default();
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces.concat(), long);
        assert!(pieces.iter().all(|p| p.len() <= MYMEMORY_REQUEST));
        let two = format!("{}。", "字".repeat(100));
        let pieces = mymemory_pieces(&two.repeat(3)).unwrap_or_default();
        assert!(pieces.len() >= 2);
        assert!(pieces.iter().all(|p| p.len() <= MYMEMORY_REQUEST));
        assert_eq!(mymemory_pieces(&"b".repeat(600)), None);
        assert_eq!(mymemory_code("iw"), "he");
    }
}
