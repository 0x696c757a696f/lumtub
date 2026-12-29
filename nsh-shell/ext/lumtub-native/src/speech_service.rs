//! 语音识别 services (lib/speech_subtitles.dart `SpeechRecognizer`): how
//! each kind is asked for the timed text of a part of a video's audio and
//! how it answers. The requests are built apart from being sent, so what
//! goes out can be checked without a service; the answers become Whisper's
//! `segments` through `lumtub_learning::speech_cloud`.

use std::time::{Duration, Instant};

use lumtub_learning::speech_cloud;
use lumtub_net::http;
use reqwest::header::HeaderMap;
use reqwest::{Method, Url};
use serde_json::{Value, json};

use crate::search::base64;
use crate::translate_ai::endpoint;
use crate::youtube::message;

pub(crate) type Done<T> = Result<T, String>;

/// How a service is asked and how it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An OpenAI-compatible `/audio/transcriptions` answering `verbose_json`.
    Whisper,
    /// Mistral's `/audio/transcriptions`: Whisper's segments, its own fields.
    Mistral,
    /// The file is uploaded, transcribed and read back as tokens.
    Soniox,
    /// `/listen`: the audio as the body, words come back.
    Deepgram,
    /// The file is uploaded, transcribed and read back as sentences.
    AssemblyAi,
    /// Scribe's `/speech-to-text`: words come back.
    ElevenLabs,
    /// `generateContent`, asked to write timed segments as JSON.
    Gemini,
}

impl Kind {
    pub fn named(name: &str) -> Kind {
        match name {
            "mistral" => Kind::Mistral,
            "soniox" => Kind::Soniox,
            "deepgram" => Kind::Deepgram,
            "assemblyai" => Kind::AssemblyAi,
            "elevenlabs" => Kind::ElevenLabs,
            "gemini" => Kind::Gemini,
            _ => Kind::Whisper,
        }
    }

    /// The name `speech_cloud::speech_segments` reads the answer by.
    fn name(self) -> &'static str {
        match self {
            Kind::Whisper => "whisper",
            Kind::Mistral => "mistral",
            Kind::Soniox => "soniox",
            Kind::Deepgram => "deepgram",
            Kind::AssemblyAi => "assemblyai",
            Kind::ElevenLabs => "elevenlabs",
            Kind::Gemini => "gemini",
        }
    }
}

/// How often a service that works in the background is asked whether it is
/// done, and the longest it is waited for.
const POLL_EVERY: Duration = Duration::from_secs(3);
const LONGEST_WAIT: Duration = Duration::from_secs(30 * 60);
/// The longest one request may take, and one for Gemini.
const TIMEOUT: Duration = Duration::from_secs(5 * 60);
const GEMINI_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const FORGET_TIMEOUT: Duration = Duration::from_secs(30);
/// What Gemini takes inline: a request is 20 MB at most, base64 included.
const GEMINI_INLINE_BYTES: usize = 14 * 1024 * 1024;
/// How many times a file Gemini is still processing is asked after.
const GEMINI_FILE_CHECKS: usize = 20;

/// The longest id of a job or file kept in an address.
const MOST_ID: usize = 200;

fn failed(detail: &str) -> String {
    message("The speech recognition service failed ({0})", &[detail])
}

fn unreadable() -> String {
    message(
        "The speech recognition service answered with something unreadable",
        &[],
    )
}

fn no_timing() -> String {
    message(
        "This speech recognition service returns no timing, so it cannot make subtitles",
        &[],
    )
}

/// One request to a service.
#[derive(Debug)]
pub(crate) struct Req {
    method: Method,
    url: Url,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    timeout: Duration,
}

impl Req {
    fn new(method: Method, url: Url, headers: Vec<(&'static str, String)>) -> Req {
        Req {
            method,
            url,
            headers,
            body: Vec::new(),
            timeout: TIMEOUT,
        }
    }

    fn json(mut self, value: &Value) -> Req {
        self.headers
            .push(("Content-Type", "application/json".to_owned()));
        self.body = value.to_string().into_bytes();
        self
    }

    fn bytes(mut self, media: &str, body: Vec<u8>) -> Req {
        self.headers.push(("Content-Type", media.to_owned()));
        self.body = body;
        self
    }
}

/// One audio part to recognize.
pub(crate) struct Audio<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

impl Audio<'_> {
    /// The audio's media type, from its name.
    fn media_type(&self) -> &'static str {
        let name = self.name.to_lowercase();
        let ends = |extensions: &[&str]| extensions.iter().any(|e| name.ends_with(e));
        if ends(&[".webm", ".weba"]) {
            "audio/webm"
        } else if ends(&[".ogg", ".opus"]) {
            "audio/ogg"
        } else if ends(&[".m4a", ".mp4"]) {
            "audio/mp4"
        } else if ends(&[".mp3"]) {
            "audio/mpeg"
        } else if ends(&[".wav"]) {
            "audio/wav"
        } else if ends(&[".flac"]) {
            "audio/flac"
        } else {
            "application/octet-stream"
        }
    }

    /// The part as a `multipart/form-data` body with [fields] before it:
    /// its content type and its bytes.
    fn multipart(&self, boundary: &str, fields: &[(&str, &str)]) -> (String, Vec<u8>) {
        let mut body = Vec::with_capacity(self.bytes.len() + 1024);
        for (name, value) in fields {
            body.extend(
                format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .into_bytes(),
            );
        }
        let name: String = self
            .name
            .chars()
            .map(|c| {
                if matches!(c, '"' | '\r' | '\n') {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        body.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: {}\r\n\r\n",
                self.media_type()
            )
            .into_bytes(),
        );
        body.extend_from_slice(self.bytes);
        body.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
        (format!("multipart/form-data; boundary={boundary}"), body)
    }
}

/// A boundary no part of the audio is likely to hold.
fn boundary() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("lumtub-{now:x}")
}

/// [value] when it is a short name of letters, digits, `-` and `_` (with
/// `prefix` before it, for what lives in a folder of the service): what a
/// service gave to be put back in an address.
fn safe_id(value: Option<&Value>, prefix: &str) -> Done<String> {
    let id = value.and_then(Value::as_str).unwrap_or_default();
    let name = id.strip_prefix(prefix).unwrap_or_default();
    let ok = !name.is_empty()
        && id.len() <= MOST_ID
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(id.to_owned())
    } else {
        Err(unreadable())
    }
}

fn text_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The answer's `status` is one of [ends].
fn is_status(answer: &Value, ends: &[&str]) -> bool {
    answer
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| ends.contains(&s))
}

/// What Gemini is asked for each part of the audio.
fn gemini_prompt(language: Option<&str>) -> String {
    let likely = match language {
        Some(tag) if !tag.is_empty() => format!("(most likely \"{tag}\") "),
        _ => String::new(),
    };
    format!(
        "Transcribe all speech in this audio verbatim, in the language spoken {likely}without translating; when speakers switch languages, write each part in its own language. Split it into subtitle segments of one sentence or at most about 7 seconds each, in order, covering the whole audio. Give each segment its start and end time in seconds from the beginning of the audio, as precisely as you can. Leave out music, noises and silence. Set \"language\" to the BCP-47 tag of the main language spoken."
    )
}

fn gemini_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "language": {"type": "STRING"},
            "segments": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "start": {"type": "NUMBER"},
                        "end": {"type": "NUMBER"},
                        "text": {"type": "STRING"},
                    },
                    "required": ["start", "end", "text"],
                },
            },
        },
        "required": ["segments"],
    })
}

/// A service as set up under 翻译与 AI: where it is, with what key and
/// model, and how it is asked.
#[derive(Clone, Debug)]
pub(crate) struct Recognizer {
    pub base_url: String,
    pub key: String,
    pub model: String,
    pub kind: Kind,
}

impl Recognizer {
    fn uri(&self, path: &str) -> Done<Url> {
        endpoint(&self.base_url, path.trim_start_matches('/'))
            .ok_or_else(|| message("The speech recognition address is not valid", &[]))
    }

    fn bearer(&self) -> Vec<(&'static str, String)> {
        if self.key.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", format!("Bearer {}", self.key))]
        }
    }

    fn open_ai(&self, audio: &Audio, language: Option<&str>) -> Done<Req> {
        let mut fields = vec![("model", self.model.as_str())];
        if self.kind == Kind::Mistral {
            fields.push(("timestamp_granularities", "segment"));
        } else {
            fields.push(("response_format", "verbose_json"));
            fields.push(("timestamp_granularities[]", "segment"));
        }
        if let Some(tag) = language.filter(|l| !l.is_empty()) {
            fields.push(("language", tag));
        }
        let (media, body) = audio.multipart(&boundary(), &fields);
        Ok(Req::new(
            Method::POST,
            self.uri("audio/transcriptions")?,
            self.bearer(),
        )
        .bytes(&media, body))
    }

    fn soniox_upload(&self, audio: &Audio) -> Done<Req> {
        let (media, body) = audio.multipart(&boundary(), &[]);
        Ok(Req::new(Method::POST, self.uri("files")?, self.bearer()).bytes(&media, body))
    }

    fn soniox_create(&self, file: &str, language: Option<&str>) -> Done<Req> {
        let mut job = json!({
            "model": self.model,
            "file_id": file,
            "enable_language_identification": true,
        });
        if let Some(tag) = language.filter(|l| !l.is_empty()) {
            job["language_hints"] = json!([tag]);
        }
        Ok(Req::new(Method::POST, self.uri("transcriptions")?, self.bearer()).json(&job))
    }

    /// A GET or DELETE of `path` with the service's key.
    fn plain(&self, method: Method, path: &str, headers: Vec<(&'static str, String)>) -> Done<Req> {
        Ok(Req::new(method, self.uri(path)?, headers))
    }

    /// Nova-3's multilingual mode: it follows the speakers from language to
    /// language, which a video mixing languages needs; the video's language
    /// is not passed, as a hint outside its list is refused.
    fn deepgram(&self, audio: &Audio) -> Done<Req> {
        let mut url = self.uri("listen")?;
        url.query_pairs_mut()
            .append_pair("model", &self.model)
            .append_pair("smart_format", "true")
            .append_pair("punctuate", "true")
            .append_pair("language", "multi");
        let headers = if self.key.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", format!("Token {}", self.key))]
        };
        Ok(Req::new(Method::POST, url, headers).bytes(audio.media_type(), audio.bytes.to_vec()))
    }

    fn assembly_headers(&self) -> Vec<(&'static str, String)> {
        if self.key.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", self.key.clone())]
        }
    }

    fn assembly_upload(&self, audio: &Audio) -> Done<Req> {
        Ok(
            Req::new(Method::POST, self.uri("upload")?, self.assembly_headers())
                .bytes("application/octet-stream", audio.bytes.to_vec()),
        )
    }

    fn assembly_create(&self, url: &str) -> Done<Req> {
        let models: Vec<&str> = self
            .model
            .split(',')
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .collect();
        // Detected rather than set: the video's language is what its
        // uploader chose, and a set language holds for the whole audio.
        let mut job = json!({"audio_url": url, "language_detection": true});
        if !models.is_empty() {
            job["speech_models"] = json!(models);
        }
        Ok(Req::new(
            Method::POST,
            self.uri("transcript")?,
            self.assembly_headers(),
        )
        .json(&job))
    }

    /// Scribe detects the language and follows a switch to another one; a
    /// language_code would hold for the whole audio.
    fn eleven_labs(&self, audio: &Audio) -> Done<Req> {
        let fields = [
            ("model_id", self.model.as_str()),
            ("timestamps_granularity", "word"),
            ("tag_audio_events", "false"),
        ];
        let (media, body) = audio.multipart(&boundary(), &fields);
        let mut headers = Vec::new();
        if !self.key.is_empty() {
            headers.push(("xi-api-key", self.key.clone()));
        }
        Ok(Req::new(Method::POST, self.uri("speech-to-text")?, headers).bytes(&media, body))
    }

    fn gemini_headers(&self) -> Vec<(&'static str, String)> {
        if self.key.is_empty() {
            Vec::new()
        } else {
            vec![("x-goog-api-key", self.key.clone())]
        }
    }

    /// The request for [media], an inline or an uploaded part of audio.
    fn gemini_generate(&self, media: &Value, language: Option<&str>) -> Done<Req> {
        let model = if self.model.starts_with("models/") {
            self.model.clone()
        } else {
            format!("models/{}", self.model)
        };
        let body = json!({
            "contents": [{
                "role": "user",
                "parts": [media, {"text": gemini_prompt(language)}],
            }],
            "generation_config": {
                "response_mime_type": "application/json",
                "response_schema": gemini_schema(),
            },
        });
        let mut request = Req::new(
            Method::POST,
            self.uri(&format!("{model}:generateContent"))?,
            self.gemini_headers(),
        )
        .json(&body);
        request.timeout = GEMINI_TIMEOUT;
        Ok(request)
    }

    /// The start of Gemini's resumable upload of [audio].
    fn gemini_start(&self, audio: &Audio) -> Done<Req> {
        let mut root = self.uri("files")?;
        root.set_path(&format!("/upload{}", root.path()));
        let mut headers = self.gemini_headers();
        headers.extend([
            ("X-Goog-Upload-Protocol", "resumable".to_owned()),
            ("X-Goog-Upload-Command", "start".to_owned()),
            (
                "X-Goog-Upload-Header-Content-Length",
                audio.bytes.len().to_string(),
            ),
            (
                "X-Goog-Upload-Header-Content-Type",
                audio.media_type().to_owned(),
            ),
        ]);
        Ok(Req::new(Method::POST, root, headers)
            .json(&json!({"file": {"display_name": audio.name}})))
    }

    /// The bytes of [audio] sent to [at], where the upload [started] goes
    /// on: the same host, over https.
    fn gemini_send(&self, started: &Url, at: &str, audio: &Audio) -> Done<Req> {
        let at = Url::parse(at).map_err(|_| unreadable())?;
        if at.scheme() != "https" || at.host_str() != started.host_str() {
            return Err(unreadable());
        }
        let mut headers = self.gemini_headers();
        headers.extend([
            ("X-Goog-Upload-Offset", "0".to_owned()),
            ("X-Goog-Upload-Command", "upload, finalize".to_owned()),
        ]);
        Ok(Req::new(Method::POST, at, headers)
            .bytes("application/octet-stream", audio.bytes.to_vec()))
    }

    /// Whisper-shaped `{segments, language}` from what the service
    /// answered.
    pub fn segments(&self, answer: &Value) -> Done<Value> {
        let read = if matches!(self.kind, Kind::Whisper) {
            answer.clone()
        } else {
            speech_cloud::speech_segments(self.kind.name(), answer)
        };
        if read.get("segments").is_some_and(Value::is_array) {
            Ok(read)
        } else {
            crate::app_warn!(
                "speech recognition: an answer of {} was not read: {}",
                self.kind.name(),
                read.get("error").unwrap_or(&Value::Null)
            );
            Err(no_timing())
        }
    }

    /// What the service answered for [audio]: Whisper's `verbose_json` for
    /// a Whisper-shaped one, the service's own answer otherwise, which
    /// [Recognizer::segments] reads.
    pub async fn transcribe(&self, audio: &Audio<'_>, language: Option<&str>) -> Done<Value> {
        match self.kind {
            Kind::Whisper | Kind::Mistral => ask(self.open_ai(audio, language)?).await,
            Kind::Soniox => self.soniox(audio, language).await,
            Kind::Deepgram => ask(self.deepgram(audio)?).await,
            Kind::AssemblyAi => self.assemblyai(audio).await,
            Kind::ElevenLabs => ask(self.eleven_labs(audio)?).await,
            Kind::Gemini => self.gemini(audio, language).await,
        }
    }

    async fn soniox(&self, audio: &Audio<'_>, language: Option<&str>) -> Done<Value> {
        let file = safe_id(ask(self.soniox_upload(audio)?).await?.get("id"), "")?;
        let mut job = None;
        let done = async {
            let created = ask(self.soniox_create(&file, language)?).await?;
            let id = safe_id(created.get("id"), "")?;
            job = Some(id.clone());
            let status = self
                .poll(
                    || self.plain(Method::GET, &format!("transcriptions/{id}"), self.bearer()),
                    &["completed", "error"],
                )
                .await?;
            if is_status(&status, &["error"]) {
                crate::app_warn!(
                    "speech recognition: Soniox could not transcribe: {} {}",
                    text_of(status.get("error_type")),
                    text_of(status.get("error_message"))
                );
                let said = ["error_message", "error_type"]
                    .iter()
                    .map(|k| text_of(status.get(*k)))
                    .find(|t| !t.is_empty());
                return Err(failed(&said.unwrap_or_else(|| "error".to_owned())));
            }
            ask(self.plain(
                Method::GET,
                &format!("transcriptions/{id}/transcript"),
                self.bearer(),
            )?)
            .await
        }
        .await;
        if let Some(id) = job {
            self.forget(&format!("transcriptions/{id}"), self.bearer())
                .await;
        }
        self.forget(&format!("files/{file}"), self.bearer()).await;
        done
    }

    async fn assemblyai(&self, audio: &Audio<'_>) -> Done<Value> {
        let uploaded = ask(self.assembly_upload(audio)?).await?;
        let url = text_of(uploaded.get("upload_url"));
        if url.is_empty() {
            return Err(unreadable());
        }
        let mut job = None;
        let done = async {
            let created = ask(self.assembly_create(&url)?).await?;
            let id = safe_id(created.get("id"), "")?;
            job = Some(id.clone());
            let status = self
                .poll(
                    || {
                        self.plain(
                            Method::GET,
                            &format!("transcript/{id}"),
                            self.assembly_headers(),
                        )
                    },
                    &["completed", "error"],
                )
                .await?;
            if is_status(&status, &["error"]) {
                let said = text_of(status.get("error"));
                crate::app_warn!("speech recognition: AssemblyAI could not transcribe: {said}");
                return Err(failed(if said.is_empty() { "error" } else { &said }));
            }
            let mut sentences = ask(self.plain(
                Method::GET,
                &format!("transcript/{id}/sentences"),
                self.assembly_headers(),
            )?)
            .await?;
            sentences["language_code"] =
                status.get("language_code").cloned().unwrap_or(Value::Null);
            Ok(sentences)
        }
        .await;
        // Removes the text and the uploaded audio with it.
        if let Some(id) = job {
            self.forget(&format!("transcript/{id}"), self.assembly_headers())
                .await;
        }
        done
    }

    async fn gemini(&self, audio: &Audio<'_>, language: Option<&str>) -> Done<Value> {
        let mut uploaded = None;
        let done = async {
            let media = if audio.bytes.len() <= GEMINI_INLINE_BYTES {
                json!({"inline_data": {"mime_type": audio.media_type(), "data": base64(audio.bytes)}})
            } else {
                let file = self.gemini_upload(audio).await?;
                uploaded = file.get("name").and_then(Value::as_str).map(str::to_owned);
                json!({"file_data": {"mime_type": audio.media_type(), "file_uri": file["uri"]}})
            };
            ask(self.gemini_generate(&media, language)?).await
        }
        .await;
        if let Some(name) = uploaded {
            self.forget(&name, self.gemini_headers()).await;
        }
        done
    }

    /// [audio] through Gemini's resumable upload; answers its `file`.
    async fn gemini_upload(&self, audio: &Audio<'_>) -> Done<Value> {
        let start = self.gemini_start(audio)?;
        let started = send(&start).await?;
        let at = started
            .headers
            .get("x-goog-upload-url")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        let sent = ask(self.gemini_send(&start.url, at, audio)?).await?;
        let mut file = sent.get("file").cloned().unwrap_or(Value::Null);
        safe_id(file.get("name"), "files/")?;
        if !file.get("uri").is_some_and(Value::is_string) {
            return Err(unreadable());
        }
        // Audio is usually ready at once; a file still being processed is
        // asked after for a minute at most.
        for _ in 0..GEMINI_FILE_CHECKS {
            if file.get("state").and_then(Value::as_str) != Some("PROCESSING") {
                break;
            }
            tokio::time::sleep(POLL_EVERY).await;
            let name = text_of(file.get("name"));
            file = ask(self.plain(Method::GET, &name, self.gemini_headers())?).await?;
            safe_id(file.get("name"), "files/")?;
        }
        if file.get("state").and_then(Value::as_str) == Some("FAILED") {
            return Err(failed("upload"));
        }
        Ok(file)
    }

    /// Asks again every [POLL_EVERY] until the answer's status is one of
    /// [ends].
    async fn poll(&self, request: impl Fn() -> Done<Req>, ends: &[&str]) -> Done<Value> {
        let until = Instant::now() + LONGEST_WAIT;
        loop {
            let answer = ask(request()?).await?;
            if is_status(&answer, ends) {
                return Ok(answer);
            }
            if Instant::now() > until {
                return Err(failed("timeout"));
            }
            tokio::time::sleep(POLL_EVERY).await;
        }
    }

    /// Removes what was left with the service; a failure only costs space
    /// there, which the service clears itself later.
    async fn forget(&self, path: &str, headers: Vec<(&'static str, String)>) {
        let removed = match self.plain(Method::DELETE, path, headers) {
            Ok(mut request) => {
                request.timeout = FORGET_TIMEOUT;
                send(&request).await.map(drop)
            }
            Err(e) => Err(e),
        };
        if let Err(e) = removed {
            crate::app_debug!("speech recognition: could not remove {path} from the service: {e}");
        }
    }
}

/// A service's answer: its status, headers and body.
struct Reply {
    headers: HeaderMap,
    body: Vec<u8>,
}

/// The first 300 characters of [body], for the log.
fn head(body: &[u8]) -> String {
    String::from_utf8_lossy(body).chars().take(300).collect()
}

/// [request] sent, answered with a status in 200..300; else the sentence
/// for what went wrong.
async fn send(request: &Req) -> Done<Reply> {
    let mut sending = http::client()
        .request(request.method.clone(), request.url.clone())
        .timeout(request.timeout);
    for (name, value) in &request.headers {
        sending = sending.header(*name, value.as_str());
    }
    if !request.body.is_empty() {
        sending = sending.body(request.body.clone());
    }
    let response = sending.send().await.map_err(|e| {
        message(
            "Could not reach the speech recognition service: {0}",
            &[&e.without_url().to_string()],
        )
    })?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = http::read_capped(response).await.ok_or_else(unreadable)?;
    match status {
        200..300 => Ok(Reply { headers, body }),
        401 | 403 => Err(message("The speech recognition key is not valid", &[])),
        404 => Err(message(
            "The speech recognition address or model name is wrong",
            &[],
        )),
        413 => Err(message(
            "The audio is too large for the speech recognition service",
            &[],
        )),
        429 => Err(message(
            "Too many speech recognition requests or the quota is used up; try again later",
            &[],
        )),
        _ => {
            crate::app_warn!(
                "speech recognition: {} {} answered {status}: {}",
                request.method,
                request.url.path(),
                head(&body)
            );
            Err(failed(&status.to_string()))
        }
    }
}

/// [request] sent and its answer read as a JSON object (none is `{}`).
async fn ask(request: Req) -> Done<Value> {
    let reply = send(&request).await?;
    if reply.body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice::<Value>(&reply.body)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recognizer(kind: &str, base_url: &str, model: &str) -> Recognizer {
        Recognizer {
            base_url: base_url.into(),
            key: "k3y".into(),
            model: model.into(),
            kind: Kind::named(kind),
        }
    }

    fn audio() -> Audio<'static> {
        Audio {
            name: "audio.webm",
            bytes: b"OPUS",
        }
    }

    fn header<'a>(request: &'a Req, name: &str) -> Option<&'a str> {
        request
            .headers
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }

    fn text(request: &Req) -> String {
        String::from_utf8_lossy(&request.body).into_owned()
    }

    #[test]
    fn media_types_come_from_the_name() {
        let of = |name| Audio { name, bytes: b"" }.media_type();
        assert_eq!(of("a.WEBM"), "audio/webm");
        assert_eq!(of("a.opus"), "audio/ogg");
        assert_eq!(of("a.m4a"), "audio/mp4");
        assert_eq!(of("a.mp3"), "audio/mpeg");
        assert_eq!(of("a.wav"), "audio/wav");
        assert_eq!(of("a.flac"), "audio/flac");
        assert_eq!(of("a.bin"), "application/octet-stream");
    }

    #[test]
    fn a_multipart_body_holds_the_fields_then_the_file() {
        let (media, body) = Audio {
            name: "a\"b.webm",
            bytes: b"DATA",
        }
        .multipart("B", &[("model", "m")]);
        assert_eq!(media, "multipart/form-data; boundary=B");
        assert_eq!(
            String::from_utf8_lossy(&body),
            "--B\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nm\r\n--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a_b.webm\"\r\nContent-Type: audio/webm\r\n\r\nDATA\r\n--B--\r\n"
        );
    }

    #[test]
    fn whisper_asks_for_verbose_json_segments() {
        let r = recognizer(
            "whisper",
            "https://api.groq.com/openai/v1/",
            "whisper-large-v3-turbo",
        );
        let request = r.open_ai(&audio(), Some("en")).unwrap();
        assert_eq!(
            request.url.as_str(),
            "https://api.groq.com/openai/v1/audio/transcriptions"
        );
        assert_eq!(header(&request, "Authorization"), Some("Bearer k3y"));
        let body = text(&request);
        for field in [
            "name=\"model\"\r\n\r\nwhisper-large-v3-turbo",
            "name=\"response_format\"\r\n\r\nverbose_json",
            "name=\"timestamp_granularities[]\"\r\n\r\nsegment",
            "name=\"language\"\r\n\r\nen",
            "filename=\"audio.webm\"",
        ] {
            assert!(body.contains(field), "{field}");
        }
        let none = text(&r.open_ai(&audio(), None).unwrap());
        assert!(!none.contains("name=\"language\""));
    }

    #[test]
    fn mistral_names_its_granularity_its_own_way() {
        let r = recognizer(
            "mistral",
            "https://api.mistral.ai/v1",
            "voxtral-mini-latest",
        );
        let body = text(&r.open_ai(&audio(), None).unwrap());
        assert!(body.contains("name=\"timestamp_granularities\"\r\n\r\nsegment"));
        assert!(!body.contains("response_format"));
    }

    #[test]
    fn a_key_stays_off_plain_http_to_other_hosts() {
        let remote = recognizer("whisper", "http://stt.example.com/v1", "m");
        assert_eq!(
            remote.open_ai(&audio(), None).unwrap().url.scheme(),
            "https"
        );
        let local = recognizer("whisper", "http://localhost:8000/v1", "m");
        assert_eq!(local.open_ai(&audio(), None).unwrap().url.scheme(), "http");
        assert!(
            recognizer("whisper", "nothing", "m")
                .open_ai(&audio(), None)
                .is_err()
        );
        assert!(
            recognizer("whisper", "", "m")
                .open_ai(&audio(), None)
                .is_err()
        );
    }

    #[test]
    fn soniox_uploads_then_creates_and_reads_the_job() {
        let r = recognizer("soniox", "https://api.soniox.com/v1", "stt-async-v6");
        assert_eq!(r.soniox_upload(&audio()).unwrap().url.path(), "/v1/files");
        let created = r.soniox_create("f-1", Some("de")).unwrap();
        assert_eq!(created.url.path(), "/v1/transcriptions");
        let body: Value = serde_json::from_slice(&created.body).unwrap();
        assert_eq!(
            body,
            json!({"model": "stt-async-v6", "file_id": "f-1", "enable_language_identification": true, "language_hints": ["de"]})
        );
        let plain: Value =
            serde_json::from_slice(&r.soniox_create("f-1", None).unwrap().body).unwrap();
        assert!(plain.get("language_hints").is_none());
        let status = r
            .plain(Method::GET, "transcriptions/j-1/transcript", r.bearer())
            .unwrap();
        assert_eq!(status.url.path(), "/v1/transcriptions/j-1/transcript");
        assert_eq!(header(&status, "Authorization"), Some("Bearer k3y"));
    }

    #[test]
    fn soniox_tokens_become_segments() {
        let r = recognizer("soniox", "https://api.soniox.com/v1", "m");
        let answer = json!({"tokens": [
            {"text": "Hello", "start_ms": 100, "end_ms": 600, "language": "en"},
            {"text": " world.", "start_ms": 650, "end_ms": 900, "language": "en"},
        ]});
        let read = r.segments(&answer).unwrap();
        assert_eq!(read["segments"][0]["text"], "Hello world.");
        assert_eq!(read["language"], "en");
    }

    #[test]
    fn deepgram_sends_the_audio_as_the_body() {
        let r = recognizer("deepgram", "https://api.deepgram.com/v1", "nova-3");
        let request = r.deepgram(&audio()).unwrap();
        assert_eq!(request.body, b"OPUS");
        assert_eq!(
            request.url.as_str(),
            "https://api.deepgram.com/v1/listen?model=nova-3&smart_format=true&punctuate=true&language=multi"
        );
        assert_eq!(header(&request, "Authorization"), Some("Token k3y"));
        assert_eq!(header(&request, "Content-Type"), Some("audio/webm"));
    }

    #[test]
    fn deepgram_words_become_segments() {
        let r = recognizer("deepgram", "https://api.deepgram.com/v1", "nova-3");
        let answer = json!({"results": {"channels": [{"alternatives": [{"languages": ["de"], "words": [
            {"word": "ja", "punctuated_word": "Ja", "start": 0.0, "end": 0.3},
            {"word": "gut", "punctuated_word": "gut", "start": 0.4, "end": 0.7},
        ]}]}]}});
        let read = r.segments(&answer).unwrap();
        assert_eq!(read["segments"][0]["text"], "Ja gut");
        assert_eq!(read["language"], "de");
    }

    #[test]
    fn assemblyai_names_models_and_detects_the_language() {
        let r = recognizer(
            "assemblyai",
            "https://api.assemblyai.com/v2",
            " universal-3-5-pro, ,universal-2 ",
        );
        let upload = r.assembly_upload(&audio()).unwrap();
        assert_eq!(upload.url.path(), "/v2/upload");
        assert_eq!(header(&upload, "Authorization"), Some("k3y"));
        assert_eq!(
            header(&upload, "Content-Type"),
            Some("application/octet-stream")
        );
        let created: Value =
            serde_json::from_slice(&r.assembly_create("https://u/x").unwrap().body).unwrap();
        assert_eq!(
            created,
            json!({"audio_url": "https://u/x", "language_detection": true, "speech_models": ["universal-3-5-pro", "universal-2"]})
        );
        let bare = recognizer("assemblyai", "https://api.assemblyai.com/v2", "");
        let created: Value =
            serde_json::from_slice(&bare.assembly_create("u").unwrap().body).unwrap();
        assert!(created.get("speech_models").is_none());
    }

    #[test]
    fn assemblyai_sentences_become_segments() {
        let r = recognizer("assemblyai", "https://api.assemblyai.com/v2", "");
        let answer = json!({"language_code": "en", "sentences": [
            {"text": "Hi there.", "start": 0, "end": 1500, "words": [
                {"text": "Hi", "start": 0, "end": 500},
                {"text": "there.", "start": 600, "end": 1500},
            ]},
        ]});
        let read = r.segments(&answer).unwrap();
        assert_eq!(read["segments"][0]["text"], "Hi there.");
    }

    #[test]
    fn elevenlabs_asks_for_words() {
        let r = recognizer("elevenlabs", "https://api.elevenlabs.io/v1", "scribe_v2");
        let request = r.eleven_labs(&audio()).unwrap();
        assert_eq!(request.url.path(), "/v1/speech-to-text");
        assert_eq!(header(&request, "xi-api-key"), Some("k3y"));
        assert_eq!(header(&request, "Authorization"), None);
        let body = text(&request);
        for field in [
            "name=\"model_id\"\r\n\r\nscribe_v2",
            "name=\"timestamps_granularity\"\r\n\r\nword",
            "name=\"tag_audio_events\"\r\n\r\nfalse",
        ] {
            assert!(body.contains(field), "{field}");
        }
        assert!(!body.contains("language_code"));
    }

    #[test]
    fn elevenlabs_words_become_segments() {
        let r = recognizer("elevenlabs", "https://api.elevenlabs.io/v1", "m");
        let answer = json!({"language_code": "eng", "words": [
            {"text": "Hi", "start": 2.1, "end": 2.3, "type": "word"},
            {"text": " ", "start": 2.3, "end": 2.4, "type": "spacing"},
            {"text": "there", "start": 2.4, "end": 2.6, "type": "word"},
        ]});
        assert_eq!(
            r.segments(&answer).unwrap()["segments"][0]["text"],
            "Hi there"
        );
    }

    #[test]
    fn gemini_asks_for_json_segments_inline() {
        let r = recognizer(
            "gemini",
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-flash-latest",
        );
        let media = json!({"inline_data": {"mime_type": "audio/webm", "data": base64(b"OPUS")}});
        let request = r.gemini_generate(&media, Some("en")).unwrap();
        assert_eq!(
            request.url.as_str(),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-flash-latest:generateContent"
        );
        assert_eq!(header(&request, "x-goog-api-key"), Some("k3y"));
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        let parts = &body["contents"][0]["parts"];
        assert_eq!(parts[0]["inline_data"]["data"], "T1BVUw==");
        assert!(
            parts[1]["text"]
                .as_str()
                .unwrap()
                .contains("(most likely \"en\") without translating")
        );
        assert_eq!(
            body["generation_config"]["response_mime_type"],
            "application/json"
        );
        assert_eq!(
            body["generation_config"]["response_schema"]["required"],
            json!(["segments"])
        );
        let named = recognizer("gemini", "https://g.example/v1beta", "models/m");
        assert!(
            named
                .gemini_generate(&media, None)
                .unwrap()
                .url
                .path()
                .ends_with("/models/m:generateContent")
        );
        assert!(!gemini_prompt(None).contains("most likely"));
    }

    #[test]
    fn gemini_uploads_a_large_part_in_two_steps() {
        let r = recognizer(
            "gemini",
            "https://generativelanguage.googleapis.com/v1beta",
            "m",
        );
        let start = r.gemini_start(&audio()).unwrap();
        assert_eq!(start.url.path(), "/upload/v1beta/files");
        assert_eq!(header(&start, "X-Goog-Upload-Command"), Some("start"));
        assert_eq!(
            header(&start, "X-Goog-Upload-Header-Content-Length"),
            Some("4")
        );
        assert_eq!(
            header(&start, "X-Goog-Upload-Header-Content-Type"),
            Some("audio/webm")
        );
        let body: Value = serde_json::from_slice(&start.body).unwrap();
        assert_eq!(body["file"]["display_name"], "audio.webm");
        let go = "https://generativelanguage.googleapis.com/upload/v1beta/files?upload_id=1";
        let send = r.gemini_send(&start.url, go, &audio()).unwrap();
        assert_eq!(send.body, b"OPUS");
        assert_eq!(
            header(&send, "X-Goog-Upload-Command"),
            Some("upload, finalize")
        );
        for refused in [
            "https://evil.example/up",
            "http://generativelanguage.googleapis.com/up",
            "",
            "x",
        ] {
            assert!(
                r.gemini_send(&start.url, refused, &audio()).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn gemini_segments_are_read_from_its_json() {
        let r = recognizer("gemini", "https://g.example/v1beta", "m");
        let written = "{\"language\": \"ja\", \"segments\": [{\"start\": 1.5, \"end\": 3, \"text\": \"こんにちは\"}]}";
        let answer = json!({"candidates": [{"content": {"parts": [{"text": written}]}}]});
        let read = r.segments(&answer).unwrap();
        assert_eq!(read["segments"][0]["text"], "こんにちは");
        assert_eq!(read["language"], "ja");
    }

    #[test]
    fn whisper_answers_pass_through_and_others_without_timing_are_refused() {
        let whisper = recognizer("whisper", "https://x.test/v1", "m");
        let answer =
            json!({"language": "english", "segments": [{"start": 0.0, "end": 1.0, "text": "Hi"}]});
        assert_eq!(whisper.segments(&answer).unwrap(), answer);
        assert!(whisper.segments(&json!({"text": "Hi"})).is_err());
        let deepgram = recognizer("deepgram", "https://x.test/v1", "m");
        assert!(deepgram.segments(&json!({"text": "Hi"})).is_err());
    }

    #[test]
    fn what_a_service_names_goes_in_an_address_only_when_plain() {
        assert_eq!(safe_id(Some(&json!("a1-B_2")), "").unwrap(), "a1-B_2");
        assert_eq!(
            safe_id(Some(&json!("files/abc-1")), "files/").unwrap(),
            "files/abc-1"
        );
        for bad in [
            json!(""),
            json!("../x"),
            json!("a/b"),
            json!("a?b"),
            json!(3),
            json!("files/"),
            json!("x/abc"),
        ] {
            assert!(safe_id(Some(&bad), "files/").is_err(), "{bad}");
        }
        assert!(safe_id(None, "").is_err());
        assert!(safe_id(Some(&json!("x".repeat(201))), "").is_err());
    }

    #[test]
    fn a_background_job_is_done_at_its_end_status() {
        assert!(is_status(
            &json!({"status": "completed"}),
            &["completed", "error"]
        ));
        assert!(!is_status(
            &json!({"status": "processing"}),
            &["completed", "error"]
        ));
        assert!(!is_status(&json!({}), &["completed"]));
    }
}
