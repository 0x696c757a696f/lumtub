//! Google sign-in for a desktop app (lib/google_auth.dart): the system
//! browser shows Google's page and returns to a one-shot server on
//! 127.0.0.1 (RFC 8252), with PKCE (RFC 7636) and a `state` that must come
//! back. Tokens are never logged; errors carry Google's error code only.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lumtub_net::http;
use reqwest::Url;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::youtube::message;

/// Reading the account, and the changes the user makes from Lumtub: likes,
/// comments, playlists and subscriptions.
pub(crate) const SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";
const FULL_SCOPE: &str = "https://www.googleapis.com/auth/youtube";

const AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";

/// The characters RFC 7636 allows in a verifier.
const UNRESERVED: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/// The longest request the loopback server reads.
const MAX_REQUEST: usize = 8192;

/// Whether a grant of [scope] allows changing the account.
pub(crate) fn can_write(scope: Option<&str>) -> bool {
    scope.is_some_and(|s| s.split(' ').any(|part| part == SCOPE || part == FULL_SCOPE))
}

/// A Google OAuth client of the "Desktop app" type. Google treats the
/// secret of a desktop client as public, so it may ship inside the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Client {
    pub id: String,
    pub secret: String,
}

impl Client {
    /// Set at build time with `LUMTUB_GOOGLE_CLIENT_ID` and
    /// `LUMTUB_GOOGLE_CLIENT_SECRET`; empty when the build has none.
    pub fn built_in() -> Client {
        Client {
            id: option_env!("LUMTUB_GOOGLE_CLIENT_ID")
                .unwrap_or_default()
                .to_owned(),
            secret: option_env!("LUMTUB_GOOGLE_CLIENT_SECRET")
                .unwrap_or_default()
                .to_owned(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.id.trim().ends_with(".apps.googleusercontent.com")
    }

    /// The client of `google-client.json` (`{"id", "secret"}`), when it is valid.
    pub fn from_json(raw: &Value) -> Option<Client> {
        let text = |key: &str| {
            raw.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let client = Client {
            id: text("id"),
            secret: text("secret"),
        };
        client.is_valid().then_some(client)
    }
}

/// [bytes] in base64 without padding, with `-` and `_` (RFC 4648 section 5).
fn base64_url(bytes: &[u8]) -> String {
    crate::search::base64(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// A PKCE verifier and its S256 challenge.
#[derive(Debug, PartialEq)]
pub(crate) struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub fn new(verifier: String) -> Pkce {
        let challenge = base64_url(&Sha256::digest(verifier.as_bytes()));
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
pub(crate) fn random_token(length: usize) -> Option<String> {
    let bytes = lumtub_platform::vault::random(length)?;
    // 256 is not a multiple of 66, so the first characters are a little likelier; a
    // verifier or state needs unpredictability, not uniformity.
    Some(
        bytes
            .iter()
            .map(|b| char::from(UNRESERVED[usize::from(*b) % UNRESERVED.len()]))
            .collect(),
    )
}

/// The page Google's sign-in starts at.
pub(crate) fn authorization_url(
    client: &Client,
    redirect: &str,
    pkce: &Pkce,
    state: &str,
) -> String {
    Url::parse_with_params(
        AUTH_ENDPOINT,
        [
            ("client_id", client.id.as_str()),
            ("redirect_uri", redirect),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("code_challenge", pkce.challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state),
            // A refresh token, so the user signs in once rather than hourly.
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    )
    .map_or_else(|_| String::new(), String::from)
}

/// What the browser's request to the loopback address asks of the server.
#[derive(Debug, PartialEq)]
pub(crate) enum Redirect {
    /// Not the result: another path, such as the favicon.
    NotFound,
    /// The result of another sign-in (the `state` differs).
    Refused,
    Code(String),
    /// Google's error code.
    Error(String),
}

/// What [request] (the HTTP request as read) is for sign-in with [state].
pub(crate) fn redirect(request: &str, state: &str) -> Redirect {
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

/// The tokens Google gave.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tokens {
    pub access: String,
    pub expires_at: Instant,
    pub refresh: Option<String>,
    /// The scopes Google granted, separated by spaces.
    pub scope: Option<String>,
}

impl Tokens {
    /// Treated as expired a minute early so a request does not race the expiry.
    pub fn expired(&self) -> bool {
        Instant::now() + Duration::from_secs(60) >= self.expires_at
    }

    /// The tokens in a token endpoint's answer [body]; [previous] is the
    /// refresh token kept when the answer brings none.
    pub fn parse(body: &str, previous: Option<&str>) -> Result<Tokens, String> {
        let data: Value = serde_json::from_str(body).unwrap_or_default();
        let Some(access) = data.get("access_token").and_then(Value::as_str) else {
            return Err(message("Google returned a malformed token", &[]));
        };
        let seconds = data
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600);
        let text = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_owned);
        Ok(Tokens {
            access: access.to_owned(),
            expires_at: Instant::now() + Duration::from_secs(seconds),
            refresh: text("refresh_token").or_else(|| previous.map(str::to_owned)),
            scope: text("scope"),
        })
    }
}

/// An error answer's `error` code, else "HTTP error".
pub(crate) fn error_code(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|data| data.get("error")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "HTTP error".to_owned())
}

/// Why a token request failed.
pub(crate) struct Refused {
    pub message: String,
    /// The refresh token no longer works; the user must sign in again.
    pub revoked: bool,
}

impl From<String> for Refused {
    fn from(message: String) -> Refused {
        Refused {
            message,
            revoked: false,
        }
    }
}

/// The form body of [fields], percent-encoded.
fn form(fields: &[(&str, &str)]) -> String {
    Url::parse_with_params("http://localhost/", fields)
        .ok()
        .and_then(|url| url.query().map(str::to_owned))
        .unwrap_or_default()
}

async fn token(
    client: &Client,
    fields: &[(&str, &str)],
    previous: Option<&str>,
) -> Result<Tokens, Refused> {
    let mut all = fields.to_vec();
    all.push(("client_id", client.id.as_str()));
    if !client.secret.is_empty() {
        all.push(("client_secret", client.secret.as_str()));
    }
    let response = http::client()
        .post(TOKEN_ENDPOINT)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form(&all))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| message("Couldn't connect. Check your network or proxy.", &[]))?;
    let status = response.status();
    let body = http::read_capped(response)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    if !status.is_success() {
        let error = error_code(&body);
        return Err(Refused {
            revoked: error == "invalid_grant",
            message: message("Google sign-in failed ({0})", &[&error]),
        });
    }
    Ok(Tokens::parse(&body, previous)?)
}

/// The tokens for the [code] the browser brought back.
pub(crate) async fn exchange(
    client: &Client,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Tokens, Refused> {
    token(
        client,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect_uri),
        ],
        None,
    )
    .await
}

/// New tokens for [refresh_token], which stays the refresh token.
pub(crate) async fn refresh(client: &Client, refresh_token: &str) -> Result<Tokens, Refused> {
    token(
        client,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ],
        Some(refresh_token),
    )
    .await
}

/// Asks Google to invalidate [token]; failures are ignored because the
/// local copy is deleted either way.
pub(crate) async fn revoke(token: &str) {
    let sent = http::client()
        .post(REVOKE_ENDPOINT)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form(&[("token", token)]))
        .timeout(Duration::from_secs(10))
        .send()
        .await;
    if sent.is_err() {
        crate::app_warn!("Could not revoke the sign-in token");
    }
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

/// Answers requests to [listener] (127.0.0.1) until one carries the result
/// for [state]; none of other paths, such as the browser's favicon. [pages]
/// are the done title and line, then the failed ones. Gives up at
/// [timeout] or when [stop] is set.
pub(crate) fn wait_for_code(
    listener: &TcpListener,
    state: &str,
    pages: &[String],
    stop: &AtomicBool,
    timeout: Duration,
) -> Result<String, String> {
    let _ = listener.set_nonblocking(true);
    let deadline = Instant::now() + timeout;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(message("Sign-in canceled", &[]));
        }
        if Instant::now() >= deadline {
            return Err(message("Sign-in timed out. Please try again", &[]));
        }
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let found = redirect(&read_request(&mut stream), state);
        match found {
            Redirect::NotFound => respond(&mut stream, "404 Not Found", ""),
            Redirect::Refused => respond(&mut stream, "400 Bad Request", ""),
            Redirect::Code(code) => {
                respond(
                    &mut stream,
                    "200 OK",
                    &page(pages.get(..2).unwrap_or_default()),
                );
                return Ok(code);
            }
            Redirect::Error(error) => {
                respond(
                    &mut stream,
                    "200 OK",
                    &page(pages.get(2..4).unwrap_or_default()),
                );
                return Err(if error == "access_denied" {
                    message("Authorization revoked", &[])
                } else {
                    message("Google refused the sign-in: {0}", &[&error])
                });
            }
        }
    }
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

    fn client() -> Client {
        Client {
            id: "1.apps.googleusercontent.com".into(),
            secret: "s".into(),
        }
    }

    #[test]
    fn the_authorization_url_asks_offline_with_pkce_and_state() {
        let pkce = Pkce::new("v".repeat(43));
        let url = Url::parse(&authorization_url(
            &client(),
            "http://127.0.0.1:5000",
            &pkce,
            "st",
        ))
        .unwrap();
        assert_eq!(url.host_str(), Some("accounts.google.com"));
        let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query["client_id"], "1.apps.googleusercontent.com");
        assert_eq!(query["redirect_uri"], "http://127.0.0.1:5000");
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["scope"], SCOPE);
        assert_eq!(query["code_challenge"], pkce.challenge);
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(query["state"], "st");
        assert_eq!(query["access_type"], "offline");
        assert_eq!(query["prompt"], "consent");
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
        assert!(Tokens::parse("{}", None).is_err());
        assert!(Tokens::parse("not json", None).is_err());
    }

    #[test]
    fn an_error_answer_names_its_code() {
        assert_eq!(
            error_code(r#"{"error":"invalid_grant","error_description":"x"}"#),
            "invalid_grant"
        );
        assert_eq!(error_code("<html>"), "HTTP error");
    }

    #[test]
    fn writing_needs_the_force_ssl_or_the_full_scope() {
        assert!(can_write(Some(&format!("openid {SCOPE}"))));
        assert!(can_write(Some(FULL_SCOPE)));
        assert!(!can_write(Some(
            "https://www.googleapis.com/auth/youtube.readonly"
        )));
        assert!(!can_write(None));
    }

    #[test]
    fn only_a_client_ending_in_the_google_domain_is_valid() {
        assert!(client().is_valid());
        let json = serde_json::json!({"id": " 1.apps.googleusercontent.com ", "secret": " s "});
        assert_eq!(Client::from_json(&json), Some(client()));
        assert_eq!(
            Client::from_json(&serde_json::json!({"id": "x", "secret": "s"})),
            None
        );
    }

    #[test]
    fn the_form_body_is_percent_encoded() {
        assert_eq!(form(&[("a", "b c"), ("d", "e&f")]), "a=b+c&d=e%26f");
    }

    #[test]
    fn the_loopback_server_takes_the_code_and_ignores_the_favicon() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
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
        let pages: Vec<String> = ["Done", "Close", "Failed", "Retry"]
            .map(str::to_owned)
            .to_vec();
        let code = wait_for_code(&listener, "st", &pages, &stop, Duration::from_secs(10));
        asker.join().unwrap();
        assert_eq!(code, Ok("c".to_owned()));
    }

    #[test]
    fn the_loopback_server_stops_when_asked_or_late() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stop = AtomicBool::new(true);
        assert!(wait_for_code(&listener, "s", &[], &stop, Duration::from_secs(5)).is_err());
        let stop = AtomicBool::new(false);
        assert!(wait_for_code(&listener, "s", &[], &stop, Duration::from_millis(1)).is_err());
    }
}
