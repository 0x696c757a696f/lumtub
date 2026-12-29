//! Why playing, downloading or a request failed, read from the text yt-dlp,
//! libmpv and the network stack print (see lib/playback_failure.dart and
//! lib/friendly_error.dart for the side that words it for people).
//!
//! The text comes from outside programs and servers, so every reader here
//! takes a bounded amount of it ([MAX_TEXT]) and works in linear time
//! (the `regex` crate never backtracks).

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::ffi::c_char;
use std::sync::LazyLock;

use lumtub_ffi::{give_json, outside, text};

/// The most of one message read; yt-dlp's stderr of a failed run is a few
/// kilobytes.
const MAX_TEXT: usize = 256 << 10;

/// The most messages one classification reads.
const MAX_MESSAGES: usize = 200;

/// Why a video could not be resolved or played; the names match Dart's
/// `FailureKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    MembersOnly,
    Unavailable,
    Upcoming,
    RateLimited,
    BotCheck,
    Challenge,
    Forbidden,
    NoFormat,
    Network,
    Unknown,
}

fn pattern(source: &str) -> Regex {
    RegexBuilder::new(source)
        .case_insensitive(true)
        .build()
        .expect("a constant pattern compiles")
}

/// The causes in the order they are looked for, most specific first.
static CAUSES: LazyLock<Vec<(FailureKind, Regex)>> = LazyLock::new(|| {
    use FailureKind::*;
    vec![
        (
            Upcoming,
            pattern(
                r"Premieres in|live event will begin|will begin in|waiting for scheduled stream",
            ),
        ),
        (
            MembersOnly,
            pattern(r"members.only|join this channel|channel's members"),
        ),
        (
            Unavailable,
            pattern(concat!(
                r"Video unavailable|Private video|video is private|has been removed|",
                r"account[^.]{0,40}terminated|copyright|not available in your country|",
                r"geo.?restrict|age.?restrict|confirm your age|",
                r"inappropriate|This live stream recording is not available",
            )),
        ),
        (NoFormat, pattern(r"Requested format is not available")),
        (
            RateLimited,
            pattern(r"(?-u:\b)429(?-u:\b)|Too Many Requests|rate.?limit"),
        ),
        (
            BotCheck,
            pattern(r"not a bot|confirm you.?re not|Sign in to confirm"),
        ),
        (
            Challenge,
            pattern(
                r"n challenge|nsig|signature (solving|extraction|function)|JavaScript runtime|js.?runtime",
            ),
        ),
        (
            Forbidden,
            pattern(r"(?-u:\b)403(?-u:\b)|Forbidden|PO Token"),
        ),
        (
            Network,
            pattern(concat!(
                r"timed? ?out|connection|tcp|tls|ssl|network|unreachable|getaddrinfo|",
                r"resolve host|reset by peer|(?-u:\b)5[0-9][0-9](?-u:\b)|stream ended",
            )),
        ),
    ]
});

static SUBTITLE_ERROR: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"/api/timedtext(?-u:\b)|(?-u:\b)subtitles?(?-u:\b)|(?-u:\b)sub-add(?-u:\b)")
});
static BARE_OPEN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\A\s*(failed to open|loading failed)(?-u:\b)[\s.:]*\z"));
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"https?://|edl://"));
static HTTP_STATUS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?-u:\b)[45][0-9][0-9](?-u:\b)|too many requests|forbidden"));
static ERROR_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A(Bad state: )?ERROR: ").expect("a constant pattern compiles"));

/// Whether [message] is about a subtitle request, which never stands for
/// the video failing.
pub fn is_subtitle_error(message: &str) -> bool {
    SUBTITLE_ERROR.is_match(message)
}

/// Whether [message] is libmpv saying only that it could not open the
/// video, without an address or a cause.
pub fn is_bare_open_failure(message: &str) -> bool {
    BARE_OPEN.is_match(message)
}

/// Whether [message] is FFmpeg's bare HTTP diagnostic, which does not say
/// which request failed; only a later line with an address can.
pub fn is_unattributed_http_error(message: &str) -> bool {
    !ADDRESS.is_match(message) && HTTP_STATUS.is_match(message)
}

/// A cause and the line of the message that names it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Failure {
    pub kind: FailureKind,
    pub detail: String,
}

/// Lines as Dart's `LineSplitter` cuts them: at `\n`, `\r\n` and `\r`.
fn lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\n' => {
                lines.push(&text[start..at]);
                start = at + 1;
            }
            b'\r' => {
                lines.push(&text[start..at]);
                if bytes.get(at + 1) == Some(&b'\n') {
                    at += 1;
                }
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    if start < bytes.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// The line of [message] that names the cause: yt-dlp's stderr starts with
/// warnings that the error line after them explains.
fn line_of(message: &str, cause: &Regex) -> String {
    let trimmed = message.trim();
    let all = lines(trimmed);
    if all.len() < 2 {
        return trimmed.to_owned();
    }
    let line = all
        .into_iter()
        .find(|line| cause.is_match(line))
        .unwrap_or(message);
    ERROR_PREFIX.replace(line.trim(), "").into_owned()
}

/// The first cause any of [messages] names, most specific first. Subtitle
/// errors are left out, and libmpv's bare "Failed to open" comes after
/// the lines that say why. Linear in the length of the messages.
pub fn classify<S: AsRef<str>>(messages: &[S]) -> Failure {
    let given: Vec<&str> = messages
        .iter()
        .map(AsRef::as_ref)
        .filter(|m| !m.trim().is_empty() && !is_subtitle_error(m))
        .collect();
    let (bare, said): (Vec<&str>, Vec<&str>) =
        given.into_iter().partition(|m| is_bare_open_failure(m));
    let all: Vec<&str> = said.into_iter().chain(bare).collect();
    for (kind, cause) in CAUSES.iter() {
        if let Some(hit) = all.iter().find(|m| cause.is_match(m)) {
            return Failure {
                kind: *kind,
                detail: line_of(hit, cause),
            };
        }
    }
    Failure {
        kind: FailureKind::Unknown,
        detail: all.first().map(|m| m.trim().to_owned()).unwrap_or_default(),
    }
}

/// What a request's error says went wrong, for a sentence a person can act
/// on; the names match Dart's `friendlyError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    Timeout,
    RateLimited,
    NotPinned,
    RestrictedCa,
    NotLogged,
    DistrustedCa,
    Tls,
    Unreachable,
    GithubLimited,
    Forbidden,
    Other,
}

static TIMED_OUT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(operation|connection|request|read|connect) timed out|",
        r"timed out (connecting|waiting)|deadline has elapsed",
    ))
});
static STATUS_429: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?-u:\b)(http|status|code|error)[^0-9A-Za-z_]{0,3}429(?-u:\b)|(?-u:\b)429 too many")
});
static GITHUB_STATUS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?-u:\b)(http|status|code|error)[^0-9A-Za-z_]{0,3}(403|429)(?-u:\b)")
});
static STATUS_403: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?-u:\b)(http|status|code|error)[^0-9A-Za-z_]{0,3}403(?-u:\b)|(?-u:\b)403 forbidden")
});
static THREE_DIGITS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"403|429").expect("a constant pattern compiles"));

/// What the program already knows of an error from its type, which the
/// text alone does not say.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ErrorTypes {
    /// A timeout of the program's own.
    pub timeout: bool,
    /// A failed secure handshake.
    pub tls: bool,
    /// A socket that could not connect.
    pub socket: bool,
}

/// The kind of the request error [raw], with the HTTP status GitHub gave
/// for [ErrorKind::GithubLimited].
pub fn error_kind(raw: &str, types: &ErrorTypes) -> (ErrorKind, Option<u16>) {
    let text = raw.to_lowercase();
    let has = |phrase: &str| text.contains(phrase);
    if types.timeout || TIMED_OUT.is_match(&text) {
        return (ErrorKind::Timeout, None);
    }
    if STATUS_429.is_match(&text) || has("too many requests") {
        return (ErrorKind::RateLimited, None);
    }
    if has("certificate pinning") || has("notpinned") || has("refused(badkey") {
        return (ErrorKind::NotPinned, None);
    }
    if has("restricted ca trust") || has("refused(country") || has("refused(restricted") {
        return (ErrorKind::RestrictedCa, None);
    }
    if has("certificate transparency") || has("refused(transparency") {
        return (ErrorKind::NotLogged, None);
    }
    if has("distrusted key") || has("refused(distrusted") {
        return (ErrorKind::DistrustedCa, None);
    }
    if types.tls
        || has("certificate_verify_failed")
        || has("certificate verify failed")
        || has("handshake failed")
        || has("unknown ca")
    {
        return (ErrorKind::Tls, None);
    }
    if types.socket
        || has("could not connect")
        || has("connection refused")
        || has("connection reset")
        || has("failed host lookup")
        || has("network is unreachable")
        || has("dns error")
        || has("error sending request")
    {
        return (ErrorKind::Unreachable, None);
    }
    if has("github") && GITHUB_STATUS.is_match(&text) {
        let status = THREE_DIGITS
            .find(&text)
            .and_then(|m| m.as_str().parse().ok());
        return (ErrorKind::GithubLimited, status);
    }
    if STATUS_403.is_match(&text) {
        return (ErrorKind::Forbidden, None);
    }
    (ErrorKind::Other, None)
}

/// Why a download failed, from what yt-dlp printed; the names match Dart's
/// `friendlyDownloadError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadError {
    DiskFull,
    Denied,
    AgeRestricted,
    BotCheck,
    Private,
    MembersOnly,
    NoFfmpeg,
    NoFormat,
    Region,
    Unavailable,
    RateLimited,
    Forbidden,
    Unreachable,
    Other,
}

static DOWNLOAD_429: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?-u:\b)(http error|status|code)[^0-9A-Za-z_]{0,3}429(?-u:\b)"));
static DOWNLOAD_403: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?-u:\b)(http error|status|code)[^0-9A-Za-z_]{0,3}403(?-u:\b)"));

/// The cause of a failed download in yt-dlp's output [raw], the more exact
/// causes first.
pub fn download_error(raw: &str) -> DownloadError {
    use DownloadError::*;
    let text = raw.to_lowercase();
    let has = |phrase: &str| text.contains(phrase);
    if has("no space left") || has("not enough space") {
        return DiskFull;
    }
    if has("permission denied") || has("access is denied") {
        return Denied;
    }
    if has("confirm your age") || has("age-restricted") || has("inappropriate for some users") {
        return AgeRestricted;
    }
    if has("confirm you") && has("not a bot") || has("sign in to confirm") {
        return BotCheck;
    }
    if has("private video") {
        return Private;
    }
    if has("members-only") || has("join this channel") {
        return MembersOnly;
    }
    if has("ffmpeg") && (has("not found") || has("not installed") || has("is not available")) {
        return NoFfmpeg;
    }
    if has("requested format is not available") || has("no video formats found") {
        return NoFormat;
    }
    if has("not available in your country")
        || has("available in your country")
        || has("blocked it in your country")
        || has("geo restricted")
        || has("geo-restricted")
    {
        return Region;
    }
    if has("video unavailable")
        || has("is not available")
        || has("has been removed")
        || has("video is unavailable")
    {
        return Unavailable;
    }
    if DOWNLOAD_429.is_match(&text) || has("too many requests") {
        return RateLimited;
    }
    if DOWNLOAD_403.is_match(&text) {
        return Forbidden;
    }
    if has("timed out")
        || has("getaddrinfo failed")
        || has("name or service not known")
        || has("temporary failure in name resolution")
        || has("network is unreachable")
        || has("connection refused")
        || has("connection reset")
        || has("error sending request")
        || has("unable to download")
    {
        return Unreachable;
    }
    Other
}

/// What Dart asks: one of `classify` (with `messages`), `error` (with
/// `text` and `types`) or `download` (with `text`).
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    Classify {
        messages: Vec<String>,
    },
    Error {
        text: String,
        #[serde(default)]
        types: ErrorTypes,
    },
    Download {
        text: String,
    },
}

fn bounded(text: &str) -> &str {
    if text.len() <= MAX_TEXT {
        return text;
    }
    let mut end = MAX_TEXT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The answer to [request] (see [Ask]) as JSON: `{kind, detail}` for
/// `classify`, `{kind, status?}` for `error`, `{kind}` for `download`,
/// `{}` for a request it cannot read.
pub fn answer(request: &str) -> serde_json::Value {
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return serde_json::json!({});
    };
    match ask {
        Ask::Classify { messages } => {
            let messages: Vec<&str> = messages
                .iter()
                .take(MAX_MESSAGES)
                .map(|m| bounded(m))
                .collect();
            serde_json::to_value(classify(&messages)).unwrap_or_default()
        }
        Ask::Error { text, types } => {
            let (kind, status) = error_kind(bounded(&text), &types);
            serde_json::json!({ "kind": kind, "status": status })
        }
        Ask::Download { text } => {
            serde_json::json!({ "kind": download_error(bounded(&text)) })
        }
    }
}

/// [answer] for Dart. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_failure(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

/// Which test [lumtub_message_is] runs.
const TEST_SUBTITLE: u32 = 0;
const TEST_BARE_OPEN: u32 = 1;
const TEST_UNATTRIBUTED_HTTP: u32 = 2;

/// Whether the libmpv or yt-dlp [message] is a subtitle error (`test` 0),
/// a bare open failure (1) or an HTTP status with no address (2). It runs
/// for each message libmpv logs, so it takes no JSON. Any thread may call
/// it; nothing is allocated for the caller.
///
/// # Safety
/// [message] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_message_is(test: u32, message: *const u8, length: usize) -> bool {
    // SAFETY: The caller passes `message` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    let message = bounded(unsafe { text(message, length) });
    match test {
        TEST_SUBTITLE => is_subtitle_error(message),
        TEST_BARE_OPEN => is_bare_open_failure(message),
        TEST_UNATTRIBUTED_HTTP => is_unattributed_http_error(message),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(messages: &[&str]) -> FailureKind {
        classify(messages).kind
    }

    #[test]
    fn names_the_cause() {
        use FailureKind::*;
        assert_eq!(
            kind(&["ERROR: [youtube] x: Private video. Sign in if you've been granted access"]),
            Unavailable
        );
        assert_eq!(
            kind(&["ERROR: [youtube] x: Join this channel to get access to members-only content"]),
            MembersOnly
        );
        assert_eq!(
            kind(&["ERROR: [youtube] x: Sign in to confirm you’re not a bot."]),
            BotCheck
        );
        assert_eq!(kind(&["HTTP Error 429: Too Many Requests"]), RateLimited);
        assert_eq!(kind(&["n challenge solving failed"]), Challenge);
        assert_eq!(
            kind(&["Failed to open edl://…", "HTTP error 403 Forbidden"]),
            Forbidden
        );
        assert_eq!(kind(&["tcp: Connection reset by peer"]), Network);
        assert_eq!(kind(&["something odd"]), Unknown);
        assert_eq!(kind(&["code 4290"]), Unknown);
        assert_eq!(kind(&["é429é"]), RateLimited);
    }

    #[test]
    fn subtitle_errors_and_bare_failures() {
        let failure = classify(&[
            "Unable to download video subtitles: HTTP Error 429: Too Many Requests",
            "Failed to open https://rr1.googlevideo.com/videoplayback: HTTP 403 Forbidden",
        ]);
        assert_eq!(failure.kind, FailureKind::Forbidden);
        let failure = classify(&["Failed to open.", "tcp: timed out"]);
        assert_eq!(failure.kind, FailureKind::Network);
        assert_eq!(classify(&["  Failed to open  "]).detail, "Failed to open");
        assert!(is_bare_open_failure(" loading failed: "));
        assert!(!is_bare_open_failure("loading failed for x"));
        assert!(is_unattributed_http_error("HTTP error 404 Not Found"));
        assert!(!is_unattributed_http_error("https://x/ 404"));
    }

    #[test]
    fn keeps_the_line_that_names_the_cause() {
        let failure =
            classify(&["WARNING: No title found\r\nERROR: [youtube] x: Video unavailable\nmore"]);
        assert_eq!(failure.detail, "[youtube] x: Video unavailable");
        assert_eq!(
            classify(&["Bad state: ERROR: Video unavailable"]).detail,
            "Bad state: ERROR: Video unavailable"
        );
    }

    #[test]
    fn request_errors() {
        let none = ErrorTypes::default();
        assert_eq!(
            error_kind("Connection timed out", &none).0,
            ErrorKind::Timeout
        );
        assert_eq!(
            error_kind("GitHub API: HTTP 403", &none),
            (ErrorKind::GithubLimited, Some(403))
        );
        assert_eq!(error_kind("status: 403", &none).0, ErrorKind::Forbidden);
        assert_eq!(error_kind("weird", &none).0, ErrorKind::Other);
        let socket = ErrorTypes {
            socket: true,
            ..ErrorTypes::default()
        };
        assert_eq!(error_kind("weird", &socket).0, ErrorKind::Unreachable);
    }

    #[test]
    fn download_errors() {
        assert_eq!(
            download_error("ERROR: Private video"),
            DownloadError::Private
        );
        assert_eq!(
            download_error("HTTP Error 403: x"),
            DownloadError::Forbidden
        );
        assert_eq!(download_error("odd"), DownloadError::Other);
    }

    #[test]
    fn answers_dart() {
        let answer = answer(r#"{"ask":"classify","messages":["HTTP Error 429"]}"#);
        assert_eq!(answer["kind"], "rateLimited");
        assert_eq!(super::answer("not json"), serde_json::json!({}));
    }

    #[test]
    fn long_text_stays_linear() {
        let long = "a".repeat(MAX_TEXT * 4);
        let started = std::time::Instant::now();
        assert_eq!(classify(&[bounded(&long)]).kind, FailureKind::Unknown);
        assert!(started.elapsed().as_secs() < 2);
    }
}
