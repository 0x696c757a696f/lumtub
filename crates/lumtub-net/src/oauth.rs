//! Signing in with OAuth in the system's browser (RFC 8252): a page of the
//! service's opens there and returns to a one-shot server on 127.0.0.1,
//! with PKCE (RFC 7636) and a `state` that must come back. Tokens are never
//! logged; an error carries the service's error code only.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use reqwest::Url;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{encoding, http};

/// The characters RFC 7636 allows in a verifier.
const UNRESERVED: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/// The longest request the loopback server reads.
const MAX_REQUEST: usize = 8192;
/// The largest token answer read.
const MAX_ANSWER: usize = 1 << 20;
/// How long the user has to sign in.
const TIMEOUT: Duration = Duration::from_secs(300);
/// Google's sign-in page and where its tokens come from.
pub const GOOGLE_PAGE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKENS: &str = "https://oauth2.googleapis.com/token";

/// The app's registration with a service. The secret of a desktop client is
/// public, so it may ship inside the app; empty when the service gives none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

/// Why a sign-in or a token request came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Canceled,
    TimedOut,
    /// The service sent the browser back with this error code.
    Refused(String),
    /// The token request was answered with this error code.
    Rejected(String),
    /// No answer came.
    Unreachable,
    /// The answer holds no token.
    Malformed,
}

impl Failure {
    /// The refresh token no longer works; the user must sign in again.
    pub fn revoked(&self) -> bool {
        matches!(self, Failure::Rejected(code) if code == "invalid_grant")
    }
}

/// A PKCE verifier and its S256 challenge.
#[derive(Debug, PartialEq)]
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub fn new(verifier: String) -> Pkce {
        let challenge = encoding::base64(&Sha256::digest(verifier.as_bytes()))
            .trim_end_matches('=')
            .replace('+', "-")
            .replace('/', "_");
        Pkce {
            verifier,
            challenge,
        }
    }

    pub fn generate() -> Option<Pkce> {
        random_token(64).map(Pkce::new)
    }
}

/// [length] random unreserved characters; none when the system has no randomness.
fn random_token(length: usize) -> Option<String> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).ok()?;
    // 256 is not a multiple of 66, so the first characters are a little likelier; a
    // verifier or state needs unpredictability, not uniformity.
    Some(
        bytes
            .iter()
            .map(|b| char::from(UNRESERVED[usize::from(*b) % UNRESERVED.len()]))
            .collect(),
    )
}

/// A sign-in the browser is to come back to.
pub struct SignIn {
    listener: TcpListener,
    state: String,
    pkce: Pkce,
    redirect: String,
}

impl SignIn {
    /// Listens on 127.0.0.1 at [port], or a free one for 0; [redirect] is
    /// the address the service is told to return to, by the port.
    pub fn listen(port: u16, redirect: impl Fn(u16) -> String) -> Option<SignIn> {
        let listener = TcpListener::bind(("127.0.0.1", port)).ok()?;
        let port = listener.local_addr().ok()?.port();
        Some(SignIn {
            listener,
            state: random_token(32)?,
            pkce: Pkce::generate()?,
            redirect: redirect(port),
        })
    }

    /// The page the sign-in starts at: [endpoint] asked for a code for
    /// [client], with [more] of the service's own fields.
    pub fn page(&self, endpoint: &str, client: &Client, more: &[(&str, &str)]) -> String {
        let fields = [
            ("client_id", client.id.as_str()),
            ("redirect_uri", &self.redirect),
            ("response_type", "code"),
            ("code_challenge", &self.pkce.challenge),
            ("code_challenge_method", "S256"),
            ("state", &self.state),
        ];
        Url::parse_with_params(endpoint, fields.iter().chain(more))
            .map_or_else(|_| String::new(), String::from)
    }

    /// Answers requests until one carries the result; none of other paths,
    /// such as the browser's favicon. [pages] are the done title and line,
    /// then the failed ones. Gives up at [timeout] or when [stop] is set.
    fn code(
        &self,
        pages: &[String],
        stop: &AtomicBool,
        timeout: Duration,
    ) -> Result<String, Failure> {
        let _ = self.listener.set_nonblocking(true);
        let deadline = Instant::now() + timeout;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(Failure::Canceled);
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
            let Ok((mut stream, _)) = self.listener.accept() else {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            let _ = stream.set_nonblocking(false);
            let (status, texts, result) = match redirect(&read_request(&mut stream), &self.state) {
                Redirect::NotFound => ("404 Not Found", None, None),
                Redirect::Refused => ("400 Bad Request", None, None),
                Redirect::Code(code) => ("200 OK", pages.get(..2), Some(Ok(code))),
                Redirect::Error(error) => (
                    "200 OK",
                    pages.get(2..4),
                    Some(Err(Failure::Refused(error))),
                ),
            };
            let body = result
                .as_ref()
                .map(|_| page(texts.unwrap_or_default()))
                .unwrap_or_default();
            respond(&mut stream, status, &body);
            if let Some(result) = result {
                return result;
            }
        }
    }

    /// Waits for the browser ([code]), then takes the tokens from
    /// [endpoint].
    pub async fn finish(
        self,
        endpoint: &str,
        client: &Client,
        pages: Vec<String>,
        stop: Arc<AtomicBool>,
    ) -> Result<Tokens, Failure> {
        let waited = http::runtime().spawn_blocking(move || {
            let code = self.code(&pages, &stop, TIMEOUT)?;
            Ok((code, self.pkce.verifier, self.redirect))
        });
        let (code, verifier, redirect) = waited.await.unwrap_or(Err(Failure::Canceled))?;
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect),
        ];
        token(endpoint, client, &fields, None).await
    }
}

/// What the browser's request to the loopback address asks of the server.
#[derive(Debug, PartialEq)]
enum Redirect {
    /// Not the result: another path, such as the favicon.
    NotFound,
    /// The result of another sign-in (the `state` differs).
    Refused,
    Code(String),
    /// The service's error code.
    Error(String),
}

/// What [request] (the HTTP request as read) is for sign-in with [state].
fn redirect(request: &str, state: &str) -> Redirect {
    let target = request
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("GET "))
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default();
    let Ok(url) = Url::parse(&format!("http://127.0.0.1{target}")) else {
        return Redirect::NotFound;
    };
    let query = |key: &str| {
        url.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
    };
    let (code, error) = (query("code"), query("error"));
    if url.path() != "/" || (code.is_none() && error.is_none()) {
        return Redirect::NotFound;
    }
    if query("state").as_deref() != Some(state) {
        return Redirect::Refused;
    }
    match (error, code) {
        (Some(error), _) => Redirect::Error(error),
        (None, Some(code)) => Redirect::Code(code),
        (None, None) => Redirect::NotFound,
    }
}

/// The tokens a service gave.
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub expires_at: Instant,
    pub refresh: Option<String>,
    /// The scopes granted, separated by spaces.
    pub scope: Option<String>,
}

impl Tokens {
    /// Treated as expired a minute early so a request does not race the expiry.
    pub fn expired(&self) -> bool {
        Instant::now() + Duration::from_secs(60) >= self.expires_at
    }

    /// The tokens in a token endpoint's answer [body]; [previous] is the
    /// refresh token kept when the answer brings none.
    fn parse(body: &str, previous: Option<&str>) -> Option<Tokens> {
        let data: Value = serde_json::from_str(body).ok()?;
        let text = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_owned);
        let seconds = data
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600)
            .min(u64::from(u32::MAX));
        Some(Tokens {
            access: text("access_token")?,
            expires_at: Instant::now() + Duration::from_secs(seconds),
            refresh: text("refresh_token").or_else(|| previous.map(str::to_owned)),
            scope: text("scope"),
        })
    }
}

/// An error answer's `error` code, else "HTTP error".
fn error_code(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|data| data.get("error")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "HTTP error".to_owned())
}

/// The form body of [fields], percent-encoded.
pub fn form(fields: &[(&str, &str)]) -> String {
    Url::parse_with_params("http://localhost/", fields)
        .ok()
        .and_then(|url| url.query().map(str::to_owned))
        .unwrap_or_default()
}

async fn token(
    endpoint: &str,
    client: &Client,
    fields: &[(&str, &str)],
    previous: Option<&str>,
) -> Result<Tokens, Failure> {
    let mut all = fields.to_vec();
    all.push(("client_id", client.id.as_str()));
    if !client.secret.is_empty() {
        all.push(("client_secret", client.secret.as_str()));
    }
    let response = http::client()
        .post(endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form(&all))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| Failure::Unreachable)?;
    let status = response.status();
    let body = http::read_capped_to(response, MAX_ANSWER)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    if !status.is_success() {
        return Err(Failure::Rejected(error_code(&body)));
    }
    Tokens::parse(&body, previous).ok_or(Failure::Malformed)
}

/// New tokens from [endpoint] for [refresh_token], which stays the refresh
/// token unless another comes.
pub async fn refresh(
    endpoint: &str,
    client: &Client,
    refresh_token: &str,
) -> Result<Tokens, Failure> {
    let fields = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ];
    token(endpoint, client, &fields, Some(refresh_token)).await
}

/// A page that tells the browser the result; [texts] are the title and the line under it.
fn page(texts: &[String]) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let text = |i: usize| escape(texts.get(i).map_or("", String::as_str));
    format!(
        "<!doctype html><html><meta charset=\"utf-8\"><title>Lumtub</title><body style=\"font-family:system-ui,sans-serif;display:grid;place-items:center;height:90vh;margin:0\"><div style=\"text-align:center\"><h2>{}</h2><p>{}</p></div></body></html>",
        text(0),
        text(1)
    )
}

fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(answer.as_bytes());
}

/// The request [stream] sent, up to the end of its head.
fn read_request(stream: &mut TcpStream) -> String {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    while head.len() < MAX_REQUEST && !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    String::from_utf8_lossy(&head).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pkce_challenge_is_rfc_7636s_example() {
        let pkce = Pkce::new("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned());
        assert_eq!(
            pkce.challenge,
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_generated_verifier_is_64_unreserved_characters() {
        let pkce = Pkce::generate().expect("randomness");
        assert_eq!(pkce.verifier.len(), 64);
        assert!(pkce.verifier.bytes().all(|b| UNRESERVED.contains(&b)));
        assert_ne!(pkce, Pkce::generate().expect("randomness"));
    }

    fn sign_in() -> SignIn {
        SignIn {
            listener: TcpListener::bind("127.0.0.1:0").unwrap(),
            state: "st".into(),
            pkce: Pkce::new("v".repeat(43)),
            redirect: "http://127.0.0.1:5000".into(),
        }
    }

    #[test]
    fn the_page_is_asked_with_pkce_state_and_the_services_fields() {
        let signing = sign_in();
        let client = Client {
            id: "id".into(),
            secret: "s".into(),
        };
        let page = signing.page("https://example.com/auth", &client, &[("scope", "a b")]);
        let url = Url::parse(&page).unwrap();
        assert_eq!(url.host_str(), Some("example.com"));
        let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query["client_id"], "id");
        assert_eq!(query["redirect_uri"], "http://127.0.0.1:5000");
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["scope"], "a b");
        assert_eq!(query["code_challenge"], signing.pkce.challenge);
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(query["state"], "st");
        assert!(!page.contains("secret"));
    }

    #[test]
    fn it_listens_on_a_free_port_it_tells() {
        let signing = SignIn::listen(0, |port| format!("http://localhost:{port}/")).unwrap();
        let port = signing.listener.local_addr().unwrap().port();
        assert_eq!(signing.redirect, format!("http://localhost:{port}/"));
        assert!(SignIn::listen(port, |_| String::new()).is_none(), "taken");
    }

    #[test]
    fn the_redirect_must_carry_the_state() {
        let get = |target: &str| format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        assert_eq!(
            redirect(&get("/?code=abc%2F1&state=st"), "st"),
            Redirect::Code("abc/1".into())
        );
        assert_eq!(
            redirect(&get("/?code=abc&state=other"), "st"),
            Redirect::Refused
        );
        assert_eq!(redirect(&get("/?code=abc"), "st"), Redirect::Refused);
        assert_eq!(
            redirect(&get("/?error=access_denied&state=st"), "st"),
            Redirect::Error("access_denied".into())
        );
        assert_eq!(redirect(&get("/favicon.ico"), "st"), Redirect::NotFound);
        assert_eq!(
            redirect(&get("/other?code=abc&state=st"), "st"),
            Redirect::NotFound
        );
        assert_eq!(redirect(&get("/?state=st"), "st"), Redirect::NotFound);
        assert_eq!(redirect("POST / HTTP/1.1", "st"), Redirect::NotFound);
    }

    #[test]
    fn tokens_are_read_with_the_previous_refresh_token_kept() {
        let body = r#"{"access_token":"a","expires_in":3599,"scope":"x y","token_type":"Bearer"}"#;
        let tokens = Tokens::parse(body, Some("old")).unwrap();
        assert_eq!(tokens.access, "a");
        assert_eq!(tokens.refresh.as_deref(), Some("old"));
        assert_eq!(tokens.scope.as_deref(), Some("x y"));
        assert!(!tokens.expired());
        let fresh = Tokens::parse(
            r#"{"access_token":"a","refresh_token":"new","expires_in":30}"#,
            Some("old"),
        )
        .unwrap();
        assert_eq!(fresh.refresh.as_deref(), Some("new"));
        assert!(fresh.expired());
        assert!(Tokens::parse("{}", None).is_none());
        assert!(Tokens::parse("not json", None).is_none());
        let endless = r#"{"access_token":"a","expires_in":18446744073709551615}"#;
        assert!(Tokens::parse(endless, None).is_some());
    }

    #[test]
    fn an_error_answer_names_its_code() {
        let code = error_code(r#"{"error":"invalid_grant","error_description":"x"}"#);
        assert!(Failure::Rejected(code).revoked());
        assert_eq!(error_code("<html>"), "HTTP error");
        assert!(!Failure::Rejected("HTTP error".into()).revoked());
    }

    #[test]
    fn the_form_body_is_percent_encoded() {
        assert_eq!(form(&[("a", "b c"), ("d", "e&f")]), "a=b+c&d=e%26f");
    }

    #[test]
    fn the_loopback_server_takes_the_code_and_ignores_the_favicon() {
        let signing = sign_in();
        let port = signing.listener.local_addr().unwrap().port();
        let stop = AtomicBool::new(false);
        let asker = std::thread::spawn(move || {
            let ask = |target: &str| {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(stream, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut answer = String::new();
                stream.read_to_string(&mut answer).unwrap();
                answer
            };
            assert!(ask("/favicon.ico").starts_with("HTTP/1.1 404"));
            assert!(ask("/?code=c&state=wrong").starts_with("HTTP/1.1 400"));
            let done = ask("/?code=c&state=st");
            assert!(done.starts_with("HTTP/1.1 200") && done.contains("<h2>Done</h2>"));
        });
        let pages = ["Done", "Close", "Failed", "Retry"].map(str::to_owned);
        let code = signing.code(&pages, &stop, Duration::from_secs(10));
        asker.join().unwrap();
        assert_eq!(code, Ok("c".to_owned()));
    }

    #[test]
    fn the_loopback_server_stops_when_asked_or_late() {
        let signing = sign_in();
        let stop = AtomicBool::new(true);
        let stopped = signing.code(&[], &stop, Duration::from_secs(5));
        assert_eq!(stopped, Err(Failure::Canceled));
        let late = signing.code(&[], &AtomicBool::new(false), Duration::from_millis(1));
        assert_eq!(late, Err(Failure::TimedOut));
    }
}
