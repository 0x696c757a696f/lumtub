//! PO tokens, the proof of a real browser YouTube asks for on networks it
//! distrusts (lib/po_token.dart). Made only after YouTube refused this
//! network, never for normal playback, and kept for hours by the core
//! (`lumtub_extractor::pot`) so a later video needs no WebView. Making one runs
//! Google's BotGuard script (assets/botguard/botguard.js) in a hidden web
//! view on Android (`BotGuardPage.java`), iOS and macOS
//! (`apple_botguard.rs`); the core makes every request. Where there is no web
//! view, or it fails, there is no token and playback goes on as before.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use lumtub_extractor::pot::run_step;
use lumtub_player::resolve_order::{Lane, Situation, Way, next};
use serde_json::{Value, json};

/// After this many failed tries no more are made until the app restarts:
/// the WebView or Google's flow is not working here.
const TRIES: u32 = 3;
/// The longest making one may take.
const MAKING: Duration = Duration::from_secs(40);
/// How long foreground runs ask with a token first, after one played.
const FIRST_FOR: Duration = Duration::from_secs(30 * 60);

const SCRIPT: &str = include_str!("../../../../assets/botguard/botguard.js");

static FAILURES: AtomicU32 = AtomicU32::new(0);
static FIRST_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
/// At most one token is made at a time.
static MAKING_NOW: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A PO token and the visitor identity it was minted for; yt-dlp asks
/// YouTube as that visitor with it.
pub(crate) struct Token {
    visitor: String,
    token: String,
}

impl Token {
    /// yt-dlp's `--extractor-args` value that asks as mobile web with the
    /// token, the client YouTube checks PO tokens for, as its visitor.
    pub(crate) fn extractor_args(&self) -> String {
        format!(
            "youtube:player_client=mweb;player_skip=webpage,configs;visitor_data={};po_token=mweb.gvs+{}",
            self.visitor, self.token
        )
    }

    fn from_json(value: &Value) -> Option<Self> {
        Some(Self {
            visitor: value.get("visitor")?.as_str()?.to_owned(),
            token: value.get("token")?.as_str()?.to_owned(),
        })
    }
}

/// Whether a failed run's [error] is one a token may get through
/// (`resolve_order`'s rule), on a platform that can make tokens.
pub(crate) fn wanted(error: &str) -> bool {
    cfg!(any(
        target_os = "android",
        target_os = "ios",
        target_os = "macos"
    )) && next(&Situation {
        lane: Lane::Others,
        error: error.to_owned(),
        tokens: true,
        ..Situation::default()
    }) == Some(Way::Token)
}

/// The token to ask with from the start: one kept, while the last runs
/// only played with one.
pub(crate) fn first(folder: &Path, proxy: &str) -> Option<Token> {
    let until = (*FIRST_UNTIL.lock().expect("lock poisoned by a panic"))?;
    if until <= Instant::now() {
        return None;
    }
    kept(folder, proxy)
}

/// A run with [token] played: tokens come first for a while.
pub(crate) fn played() {
    *FIRST_UNTIL.lock().expect("lock poisoned by a panic") = Some(Instant::now() + FIRST_FOR);
}

/// Drops the kept token and the token-first window, after YouTube refused
/// the token.
pub(crate) fn forget(folder: &Path) {
    *FIRST_UNTIL.lock().expect("lock poisoned by a panic") = None;
    let _ = run_step("forget", &json!({ "folder": folder }).to_string());
}

fn kept(folder: &Path, proxy: &str) -> Option<Token> {
    let asked = json!({ "folder": folder, "proxy": proxy }).to_string();
    Token::from_json(&run_step("cached", &asked).ok()?)
}

/// A token for this network: the kept one while it lasts, else a new one;
/// none when none can be made.
pub(crate) async fn get(folder: PathBuf, proxy: String) -> Option<Token> {
    let _one = MAKING_NOW.lock().await;
    let found = kept(&folder, &proxy);
    if found.is_some() || FAILURES.load(Ordering::Relaxed) >= TRIES {
        return found;
    }
    let started = Instant::now();
    let made = tokio::time::timeout(
        MAKING,
        tokio::task::spawn_blocking(move || make(&folder, &proxy)),
    )
    .await;
    close_page();
    match made {
        Ok(Ok(Ok(token))) => {
            FAILURES.store(0, Ordering::Relaxed);
            crate::app_info!("Made a PO token in {} ms", started.elapsed().as_millis());
            Some(token)
        }
        failed => {
            let tries = FAILURES.fetch_add(1, Ordering::Relaxed) + 1;
            let why = match failed {
                Ok(Ok(Err(why))) => why,
                _ => "it took too long".to_owned(),
            };
            crate::app_warn!("Could not make a PO token ({tries} of {TRIES} tries): {why}");
            None
        }
    }
}

/// The steps of making a token (blocking: network and the WebView).
fn make(folder: &Path, proxy: &str) -> Result<Token, String> {
    let step = |name: &str, request: Value| run_step(name, &request.to_string());
    let text = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("no {key}"))
    };
    let challenge = step("challenge", json!({}))?;
    let visitor = text(&challenge, "visitor")?;
    let given = json!({
        "script": challenge.get("script"),
        "program": challenge.get("program"),
        "globalName": challenge.get("globalName"),
    });
    let answer = run_page(&format!("return await lumtubPot.answer({given});"))?;
    let integrity = step("integrity", json!({ "answer": answer }))?;
    let mint = format!(
        "return await lumtubPot.mint({}, {});",
        json!(text(&integrity, "integrityToken")?),
        json!(visitor)
    );
    let token = run_page(&mint)?;
    step(
        "keep",
        json!({
            "folder": folder,
            "proxy": proxy,
            "visitor": visitor,
            "token": token,
            "seconds": integrity.get("seconds"),
        }),
    )?;
    Ok(Token { visitor, token })
}

/// Runs the async function [body] in the BotGuard page, after the script
/// that defines `lumtubPot`, and answers its string.
fn run_page(body: &str) -> Result<String, String> {
    let script = format!("{SCRIPT}\n{body}");
    #[cfg(target_os = "android")]
    let answer = crate::android_phone::run_botguard(&script)?;
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    let answer = crate::apple_botguard::run(script)?;
    #[cfg(any(windows, target_os = "linux"))]
    let answer = {
        drop(script);
        String::new()
    };
    if answer.is_empty() {
        return Err("The BotGuard page answered nothing".to_owned());
    }
    Ok(answer)
}

fn close_page() {
    #[cfg(target_os = "android")]
    crate::android_phone::close_botguard();
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    crate::apple_botguard::close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_is_asked_as_mobile_web_with_its_visitor() {
        let token = Token {
            visitor: "CgtWSVNJVE9S".to_owned(),
            token: "TOKEN".to_owned(),
        };
        assert_eq!(
            token.extractor_args(),
            "youtube:player_client=mweb;player_skip=webpage,configs;visitor_data=CgtWSVNJVE9S;po_token=mweb.gvs+TOKEN"
        );
    }

    #[test]
    fn a_kept_token_is_read_from_the_core_answer() {
        let found = Token::from_json(&json!({"visitor": "V", "token": "T"})).unwrap();
        assert_eq!((found.visitor.as_str(), found.token.as_str()), ("V", "T"));
        assert!(Token::from_json(&json!({})).is_none());
    }
}
