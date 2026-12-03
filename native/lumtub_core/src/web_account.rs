//! The cookie sign-in: the youtube.com cookies of a browser session, taken
//! from a browser window opened for it (browser_sign_in.rs) or from a
//! cookies.txt, used to make InnerTube requests as the YouTube website
//! signed in, the way yt-dlp's `--cookies` does. It is what liking posts,
//! voting in polls and writing under posts take, which the TV-code sign-in
//! cannot reach.
//!
//! The cookies are sealed on disk by vault.rs (a TPM key behind Windows
//! Hello where the user has it, and DPAPI; the keychain or keyring elsewhere). They are opened the first time
//! a request needs them after the app starts, and from then on kept
//! encrypted in memory, decrypted only while a request is built. Dart never
//! sees them: it asks for a request and gets the answer back.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::{Zeroize, Zeroizing};

use crate::browser_sign_in;
use crate::http::{Item, client, post, runtime};
use crate::taste::{give_json, text};
use crate::vault::{self, Failure, Guard, Sealer, Secret};

/// Cookies by name, in the order they came; wiped when dropped.
#[derive(Default)]
pub struct Jar(Vec<(String, String)>);

impl Jar {
    pub fn set(&mut self, name: &str, value: &str) {
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() || name.contains([' ', ';', '=']) || value.contains(';') {
            return;
        }
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => {
                slot.1.zeroize();
                slot.1 = value.to_owned();
            }
            None => self.0.push((name.to_owned(), value.to_owned())),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether these are a signed-in session: they hold an `SAPISID`.
    pub fn signed_in(&self) -> bool {
        self.get("SAPISID")
            .or_else(|| self.get("__Secure-3PAPISID"))
            .is_some()
    }

    /// The `Cookie` header.
    pub fn header(&self) -> String {
        self.0
            .iter()
            .map(|(n, v)| format!("{n}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

impl Drop for Jar {
    fn drop(&mut self) {
        for (name, value) in &mut self.0 {
            name.zeroize();
            value.zeroize();
        }
    }
}

/// The youtube.com cookies in a Netscape cookies.txt, or in a `Cookie:`
/// header.
pub fn read_cookies(text: &str) -> Jar {
    let mut jar = Jar::default();
    let text = text.trim_start_matches('\u{feff}');
    if text.lines().any(|line| line.split('\t').count() >= 7) {
        for line in text.lines() {
            let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
            if line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
            if fields.len() < 7 {
                continue;
            }
            let domain = fields[0].trim_start_matches('.');
            if domain == "youtube.com" || domain.ends_with(".youtube.com") {
                jar.set(fields[5], fields[6]);
            }
        }
    } else {
        let header = text
            .trim()
            .strip_prefix("Cookie:")
            .or_else(|| text.trim().strip_prefix("cookie:"))
            .unwrap_or(text);
        for pair in header.split(';') {
            if let Some((name, value)) = pair.split_once('=') {
                jar.set(name, value);
            }
        }
    }
    jar
}

fn sha1_hex(text: &str) -> String {
    <sha1::Sha1 as sha1::Digest>::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The `Authorization` header the website sends with [jar] at [seconds]
/// since 1970: `SAPISIDHASH` and, where their cookies are there, the 1P and
/// 3P variants. The hash is SHA-1 because YouTube takes only that; it signs
/// one request and keeps nothing secret.
pub fn authorization(jar: &Jar, seconds: u64, origin: &str) -> Option<String> {
    let hash = |kind: &str, id: &str| {
        format!(
            "{kind} {seconds}_{}",
            sha1_hex(&format!("{seconds} {id} {origin}"))
        )
    };
    let main = jar
        .get("SAPISID")
        .or_else(|| jar.get("__Secure-3PAPISID"))?;
    let mut parts = vec![hash("SAPISIDHASH", main)];
    if let Some(id) = jar.get("__Secure-1PAPISID") {
        parts.push(hash("SAPISID1PHASH", id));
    }
    if let Some(id) = jar.get("__Secure-3PAPISID") {
        parts.push(hash("SAPISID3PHASH", id));
    }
    Some(parts.join(" "))
}

struct Session {
    file: Option<PathBuf>,
    base: String,
    /// What the Windows Hello prompt says.
    reason: String,
    /// The sealed file as read, until it is opened.
    sealed: Option<Vec<u8>>,
    guard: Option<Guard>,
    /// The `Cookie` header, encrypted in memory, and what sealed it.
    open: Option<(Secret, Sealer)>,
    /// The user closed the Windows Hello prompt; asked again only for
    /// something they do.
    declined: bool,
}

static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(|| {
    Mutex::new(Session {
        file: None,
        base: "https://www.youtube.com".into(),
        reason: "Lumtub".into(),
        sealed: None,
        guard: None,
        open: None,
        declined: false,
    })
});

/// Held while the Windows Hello prompt is up, so requests ask once.
static OPENING: Mutex<()> = Mutex::new(());

fn session() -> std::sync::MutexGuard<'static, Session> {
    SESSION.lock().expect("lock poisoned by a panic")
}

fn write_file(file: &Path, sealed: &[u8]) -> Result<(), String> {
    vault::write_private(file, sealed).map_err(|e| e.to_string())
}

/// Keeps [jar] as the sign-in, sealed with a new key; making a Windows
/// Hello key asks the user.
fn keep(jar: &Jar, hello: bool) -> Result<Guard, String> {
    if !jar.signed_in() {
        return Err("not signed in".into());
    }
    let (file, reason) = {
        let session = session();
        (
            session.file.clone().ok_or("the sign-in has no folder")?,
            session.reason.clone(),
        )
    };
    let header = Zeroizing::new(jar.header());
    let sealer =
        Sealer::new(hello, &reason).ok_or("the system keyring did not answer; try again")?;
    let sealed = sealer
        .seal(header.as_bytes())
        .ok_or("Windows could not encrypt the cookies")?;
    write_file(&file, &sealed)?;
    let secret = Secret::new(header.as_bytes()).ok_or("out of memory")?;
    let guard = sealer.guard();
    let mut session = session();
    session.open = Some((secret, sealer));
    session.sealed = None;
    session.guard = Some(guard);
    session.declined = false;
    Ok(guard)
}

enum Shut {
    SignedOut,
    Declined,
    Broken(String),
}

/// Opens the sealed cookies if they are not yet; Windows Hello asks the
/// user first where it guards them. [ask] asks again after the user
/// closed the prompt once.
fn unlock(ask: bool) -> Result<(), Shut> {
    let _opening = OPENING.lock().expect("lock poisoned by a panic");
    let (sealed, reason) = {
        let mut session = session();
        if session.open.is_some() {
            return Ok(());
        }
        if session.declined && !ask {
            return Err(Shut::Declined);
        }
        session.declined = false;
        (
            session.sealed.clone().ok_or(Shut::SignedOut)?,
            session.reason.clone(),
        )
    };
    match vault::open(&sealed, &reason) {
        Ok((plain, sealer)) => {
            let secret = Secret::new(&plain).ok_or_else(|| Shut::Broken("out of memory".into()))?;
            let mut session = session();
            session.open = Some((secret, sealer));
            session.sealed = None;
            Ok(())
        }
        Err(Failure::Cancelled) => {
            session().declined = true;
            Err(Shut::Declined)
        }
        Err(Failure::Broken(why)) => Err(Shut::Broken(why)),
    }
}

/// Cookies YouTube set again in an answer replace the old values, so the
/// session lasts as it does in a browser.
fn renew(answer: &reqwest::Response) {
    let fresh: Vec<(String, Zeroizing<String>)> = answer
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| {
            v.split(';')
                .next()?
                .split_once('=')
                .map(|(n, v)| (n.trim().to_owned(), Zeroizing::new(v.trim().to_owned())))
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    if fresh.is_empty() {
        return;
    }
    let mut session = session();
    let Some((secret, sealer)) = &session.open else {
        return;
    };
    let changed = secret.reveal(|header| {
        let mut jar = read_cookies(std::str::from_utf8(header).unwrap_or(""));
        let mut changed = false;
        for (name, value) in &fresh {
            if jar.get(name).is_some_and(|old| old != value.as_str()) {
                jar.set(name, value);
                changed = true;
            }
        }
        changed.then(|| Zeroizing::new(jar.header()))
    });
    let Some(Some(header)) = changed else { return };
    let (Some(secret), Some(sealed)) = (
        Secret::new(header.as_bytes()),
        sealer.seal(header.as_bytes()),
    ) else {
        return;
    };
    if let Some(file) = &session.file {
        let _ = write_file(file, &sealed);
    }
    if let Some(open) = session.open.as_mut() {
        open.0 = secret;
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    endpoint: String,
    #[serde(default)]
    body: Value,
    #[serde(default)]
    hl: String,
    #[serde(default)]
    language: String,
    client_version: String,
    /// Made for something the user did: Windows Hello may ask again.
    #[serde(default)]
    ask: bool,
}

/// Endpoints Dart may call through the sign-in; anything else is refused.
const ENDPOINTS: [&str; 16] = [
    "next",
    "live_chat/get_live_chat",
    "live_chat/send_message",
    "browse",
    "account/accounts_list",
    "comment/perform_comment_action",
    "comment/create_comment",
    "comment/create_comment_reply",
    "like/like",
    "like/dislike",
    "like/removelike",
    "feedback",
    "subscription/subscribe",
    "subscription/unsubscribe",
    "browse/edit_playlist",
    "playlist/create",
];

/// The website's InnerTube request body: its client and [body]'s fields.
pub fn web_body(body: &Value, hl: &str, version: &str) -> Value {
    let mut out = json!({"context": {"client": {"clientName": "WEB", "clientVersion": version, "hl": if hl.is_empty() { "en" } else { hl }}}});
    if let (Some(out), Some(fields)) = (out.as_object_mut(), body.as_object()) {
        for (key, value) in fields {
            if key != "context" {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    out
}

fn sensitive(text: &str) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(text).ok()?;
    value.set_sensitive(true);
    Some(value)
}

/// The `Cookie` and `Authorization` headers of an open sign-in, made now,
/// and the address requests go to.
fn signed_headers() -> Option<(HeaderValue, HeaderValue, String)> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let session = session();
    let headers = session.open.as_ref().and_then(|(secret, _)| {
        secret.reveal(|header| {
            let jar = read_cookies(std::str::from_utf8(header).unwrap_or(""));
            let cookie = Zeroizing::new(jar.header());
            let authorization =
                Zeroizing::new(authorization(&jar, seconds, "https://www.youtube.com")?);
            Some((sensitive(&cookie)?, sensitive(&authorization)?))
        })
    });
    let (cookie, authorization) = headers.flatten()?;
    Some((cookie, authorization, session.base.clone()))
}

/// Answers on [port]: `[status, body_bytes]`, `[-1]` signed out, `[-4]`
/// Windows Hello was closed, or `[-3, why]`.
async fn innertube(port: i64, request: Request) {
    if !ENDPOINTS.contains(&request.endpoint.as_str()) {
        post(
            port,
            vec![
                Item::Int(-3),
                Item::Text(format!("endpoint {} is not allowed", request.endpoint)),
            ],
        );
        return;
    }
    let ask = request.ask;
    let fail = |code: i64, why: Option<String>| {
        post(
            port,
            std::iter::once(Item::Int(code))
                .chain(why.map(Item::Text))
                .collect(),
        );
    };
    match runtime().spawn_blocking(move || unlock(ask)).await {
        Ok(Ok(())) => {}
        Ok(Err(Shut::SignedOut)) => return fail(-1, None),
        Ok(Err(Shut::Declined)) => return fail(-4, None),
        Ok(Err(Shut::Broken(why))) => return fail(-3, Some(why)),
        Err(e) => return fail(-3, Some(e.to_string())),
    }
    let Some((cookie, authorization, base)) = signed_headers() else {
        return fail(-1, None);
    };
    let body = web_body(&request.body, &request.hl, &request.client_version);
    let sent = client()
        .post(format!(
            "{base}/youtubei/v1/{}?prettyPrint=false",
            request.endpoint
        ))
        .header("Cookie", cookie)
        .header("Authorization", authorization)
        .header("X-Origin", "https://www.youtube.com")
        .header("Origin", "https://www.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", request.client_version.as_str())
        .header(
            "Accept-Language",
            if request.language.is_empty() {
                "en"
            } else {
                request.language.as_str()
            },
        )
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .timeout(Duration::from_secs(20))
        .send()
        .await;
    let response = match sent {
        Ok(response) => response,
        Err(e) => return fail(-3, Some(e.without_url().to_string())),
    };
    renew(&response);
    let status = response.status().as_u16() as i64;
    match response.bytes().await {
        Ok(bytes) => {
            post(port, vec![Item::Int(status), Item::Bytes(bytes.to_vec())]);
        }
        Err(e) => fail(-3, Some(e.without_url().to_string())),
    }
}

fn status() -> Value {
    let session = session();
    json!({
        "signedIn": session.open.is_some() || session.sealed.is_some(),
        "guard": session.guard.map(Guard::name),
        "unlocked": session.open.is_some(),
    })
}

/// Opens the sign-in kept in folder [json] `{"folder", "reason", "base"?}`
/// without asking the user anything, and answers
/// `{"signedIn", "guard", "unlocked"}`. [reason] is what the Windows Hello
/// prompt will say.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_open(
    json: *const u8,
    length: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let Some(folder) = options.get("folder").and_then(Value::as_str) else {
        return give_json(&status());
    };
    let file = PathBuf::from(folder).join("youtube-cookies.bin");
    let sealed = std::fs::read(&file).ok();
    let guard = sealed.as_deref().and_then(vault::guard);
    {
        let mut session = session();
        if let Some(base) = options.get("base").and_then(Value::as_str) {
            session.base = base.trim_end_matches('/').to_owned();
        }
        if let Some(reason) = options.get("reason").and_then(Value::as_str) {
            session.reason = reason.to_owned();
        }
        session.open = None;
        session.declined = false;
        session.sealed = sealed.filter(|_| guard.is_some());
        session.guard = guard;
        session.file = Some(file);
    }
    give_json(&status())
}

/// `{"signedIn", "guard", "unlocked"}`.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_web_status() -> *mut std::os::raw::c_char {
    give_json(&status())
}

fn answer(port: i64, kept: Result<(usize, Guard), String>) {
    match kept {
        Ok((count, guard)) => post(
            port,
            vec![
                Item::Int(0),
                Item::Int(count as i64),
                Item::Text(guard.name().into()),
            ],
        ),
        Err(why) => post(port, vec![Item::Int(-2), Item::Text(why)]),
    };
}

/// Wipes and deletes [file].
fn shred(file: &Path) {
    if let Ok(metadata) = std::fs::metadata(file) {
        let _ = std::fs::write(file, vec![0u8; metadata.len() as usize]);
    }
    let _ = std::fs::remove_file(file);
}

/// Keeps the cookies of the cookies.txt at [json] `{"path", "hello",
/// "delete"}` as the sign-in, and wipes and deletes the file when
/// [delete]. Answers on [port] `[0, cookies, guard]` or `[-2, why]`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_import(port: i64, json: *const u8, length: usize) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let Some(path) = options
        .get("path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
    else {
        return false;
    };
    let hello = options
        .get("hello")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let delete = options
        .get("delete")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    runtime().spawn_blocking(move || {
        let kept = (|| {
            let mut bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let jar = read_cookies(&String::from_utf8_lossy(&bytes));
            bytes.zeroize();
            if jar.is_empty() {
                return Err("no youtube.com cookies".to_owned());
            }
            let guard = keep(&jar, hello)?;
            Ok((jar.len(), guard))
        })();
        // A file meant to go never stays, signed in or not.
        if delete {
            shred(&path);
        }
        answer(port, kept);
    });
    true
}

/// Opens a browser window of its own at Google's sign-in, as
/// browser_sign_in.rs does, and keeps the cookies once the user signed in.
/// [json] is `{"hello", "url"?}`. Answers on [port] `[1, browser]` once the
/// window is up, `[2]` once it was closed and the cookies are read, then
/// `[0, cookies, guard]`, `[-4]` when it was closed
/// first, or `[-2, why]`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_browser_sign_in(
    port: i64,
    json: *const u8,
    length: usize,
) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let hello = options
        .get("hello")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let url = options
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(browser_sign_in::SIGN_IN_URL)
        .to_owned();
    let Some(folder) = session()
        .file
        .as_ref()
        .and_then(|f| f.parent())
        .map(Path::to_path_buf)
    else {
        return false;
    };
    let Some(browser) = browser_sign_in::find_browser() else {
        post(port, vec![Item::Int(-2), Item::Text("no browser".into())]);
        return true;
    };
    std::thread::spawn(move || {
        let name = browser_sign_in::browser_name(&browser);
        let outcome = browser_sign_in::sign_in(
            &browser,
            &folder,
            &url,
            || {
                post(port, vec![Item::Int(1), Item::Text(name)]);
            },
            || {
                post(port, vec![Item::Int(2)]);
            },
        );
        match outcome {
            browser_sign_in::Outcome::SignedIn(jar) => {
                answer(port, keep(&jar, hello).map(|guard| (jar.len(), guard)))
            }
            browser_sign_in::Outcome::Closed => {
                post(port, vec![Item::Int(-4)]);
            }
            browser_sign_in::Outcome::Failed(why) => answer(port, Err(why)),
        }
    });
    true
}

/// Closes a browser sign-in that is waiting.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_web_browser_cancel() {
    browser_sign_in::cancel();
}

/// Forgets the cookies and deletes their file.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_web_sign_out() {
    let mut session = session();
    session.open = None;
    session.sealed = None;
    session.guard = None;
    if let Some(file) = &session.file {
        shred(file);
    }
}

/// Seals the kept sign-in again, behind Windows Hello (or Touch ID) when
/// [json] `{"hello"}` says so, or with the system key alone, so the user
/// can turn the confirmation on or off without signing in again. Opening
/// it first may ask once more. Answers on [port] `[0, cookies, guard]`,
/// `[-4]` when the prompt was closed, `[-1]` signed out, or `[-2, why]`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_reseal(port: i64, json: *const u8, length: usize) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let Some(hello) = options.get("hello").and_then(Value::as_bool) else {
        return false;
    };
    runtime().spawn_blocking(move || {
        match unlock(true) {
            Ok(()) => {}
            Err(Shut::SignedOut) => {
                post(port, vec![Item::Int(-1)]);
                return;
            }
            Err(Shut::Declined) => {
                post(port, vec![Item::Int(-4)]);
                return;
            }
            Err(Shut::Broken(why)) => return answer(port, Err(why)),
        }
        let jar = {
            let session = session();
            session.open.as_ref().and_then(|(secret, _)| {
                secret.reveal(|header| read_cookies(std::str::from_utf8(header).unwrap_or("")))
            })
        };
        let Some(jar) = jar else {
            post(port, vec![Item::Int(-1)]);
            return;
        };
        answer(port, keep(&jar, hello).map(|guard| (jar.len(), guard)));
    });
    true
}

/// [jar] as a Netscape cookies.txt for yt-dlp's `--cookies`.
pub fn cookies_txt(jar: &Jar, expires: u64) -> Zeroizing<String> {
    let mut text = Zeroizing::new(String::from("# Netscape HTTP Cookie File\n"));
    for (name, value) in &jar.0 {
        text.push_str(&format!(
            ".youtube.com\tTRUE\t/\tTRUE\t{expires}\t{name}\t{value}\n"
        ));
    }
    text
}

/// Writes the signed-in cookies to the file [json] `{"path", "ask"}` for one
/// yt-dlp run that needs them, a members-only video's; whoever asked wipes
/// it with [lumtub_web_wipe_cookies] once yt-dlp is done. Answers on [port]
/// `[0]`, `[-1]` signed out, `[-4]` Windows Hello was closed, or `[-3, why]`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_cookies_file(
    port: i64,
    json: *const u8,
    length: usize,
) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let Some(path) = options
        .get("path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
    else {
        return false;
    };
    let ask = options.get("ask").and_then(Value::as_bool).unwrap_or(false);
    runtime().spawn_blocking(move || {
        let fail = |code: i64, why: Option<String>| {
            post(
                port,
                std::iter::once(Item::Int(code))
                    .chain(why.map(Item::Text))
                    .collect(),
            );
        };
        match unlock(ask) {
            Ok(()) => {}
            Err(Shut::SignedOut) => return fail(-1, None),
            Err(Shut::Declined) => return fail(-4, None),
            Err(Shut::Broken(why)) => return fail(-3, Some(why)),
        }
        let expires = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            + 3600;
        let text = {
            let session = session();
            session.open.as_ref().and_then(|(secret, _)| {
                secret.reveal(|header| {
                    cookies_txt(
                        &read_cookies(std::str::from_utf8(header).unwrap_or("")),
                        expires,
                    )
                })
            })
        };
        let Some(text) = text else {
            return fail(-1, None);
        };
        match vault::write_private(&path, text.as_bytes()) {
            Ok(()) => fail(0, None),
            Err(e) => fail(-3, Some(e.to_string())),
        }
    });
    true
}

/// Wipes and deletes a file [lumtub_web_cookies_file] wrote.
///
/// # Safety
/// [path] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_wipe_cookies(path: *const u8, length: usize) {
    // SAFETY: `path` points to `length` readable bytes, per this function's `# Safety`.
    shred(Path::new(unsafe { text(path, length) }));
}

/// Makes the InnerTube request [json] `{"endpoint", "body", "hl",
/// "language", "clientVersion", "ask"}` as the signed-in website,
/// answering on [port].
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_innertube(port: i64, json: *const u8, length: usize) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(request) = serde_json::from_str::<Request>(unsafe { text(json, length) }) else {
        return false;
    };
    runtime().spawn(innertube(port, request));
    true
}

/// What is watched, to add to the account's history as the website does.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WatchedRequest {
    #[serde(flatten)]
    watched: crate::tv_history::Watched,
    client_version: String,
}

/// [base] (a `playbackTracking` address) with the website's own fields for
/// one record: `ver`, `cpn`, and where watching stood; [watchtime] adds
/// where it started and stopped.
pub fn stats_url(
    base: &str,
    cpn: &str,
    from: f64,
    to: f64,
    length: f64,
    watchtime: bool,
) -> String {
    let done = length > 0.0 && length - to < 0.05 * length;
    let (from, to) = if done { (length, length) } else { (from, to) };
    let mut url = format!("{base}&ver=2&cpn={cpn}&el=detailpage&cmt={to:.3}");
    if watchtime {
        url.push_str(&format!("&st={from:.3}&et={to:.3}&len={length:.3}"));
    }
    if done {
        url.push_str("&final=1");
    }
    url
}

/// The signature timestamp of YouTube's current web player, kept for six
/// hours. The website's `player` answer is `UNPLAYABLE` ("The page needs
/// to be reloaded") and has no tracking addresses without it.
async fn signature_timestamp() -> Option<u64> {
    static KNOWN: Mutex<Option<(std::time::Instant, u64)>> = Mutex::new(None);
    const KEPT: Duration = Duration::from_secs(6 * 3600);
    if let Some((at, sts)) = *KNOWN.lock().expect("lock poisoned by a panic")
        && at.elapsed() < KEPT
    {
        return Some(sts);
    }
    let fetch = |url: String| async move {
        let response = client()
            .get(url)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.text().await.ok()
    };
    let api = fetch("https://www.youtube.com/iframe_api".into()).await?;
    let player = player_id(&api)?;
    let script = fetch(format!(
        "https://www.youtube.com/s/player/{player}/player_ias.vflset/en_US/base.js"
    ))
    .await?;
    let sts = find_sts(&script)?;
    *KNOWN.lock().expect("lock poisoned by a panic") = Some((std::time::Instant::now(), sts));
    Some(sts)
}

/// The player's id in the iframe API script: `player\/0123abcd\/`.
pub fn player_id(script: &str) -> Option<String> {
    let start = script
        .find("player\\/")
        .map(|i| i + 8)
        .or_else(|| script.find("/s/player/").map(|i| i + 10))?;
    let id: String = script[start..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    (id.len() == 8).then_some(id)
}

/// `signatureTimestamp:20425` (or `sts:20425`) in the player script.
pub fn find_sts(script: &str) -> Option<u64> {
    for key in ["signatureTimestamp", "sts"] {
        let mut rest = script;
        while let Some(i) = rest.find(key) {
            let before = rest[..i].chars().next_back();
            rest = &rest[i + key.len()..];
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
                continue;
            }
            let value = rest.trim_start();
            let Some(value) = value.strip_prefix(':') else {
                continue;
            };
            let digits: String = value
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if digits.len() == 5 {
                return digits.parse().ok();
            }
        }
    }
    None
}

async fn watched(port: i64, request: WatchedRequest) {
    let fail = |why: String| {
        post(port, vec![Item::Int(0), Item::Text(why)]);
    };
    // Never asks the user: it runs after a video, not for something they did.
    match runtime().spawn_blocking(move || unlock(false)).await {
        Ok(Ok(())) => {}
        Ok(Err(Shut::SignedOut)) => return fail("signed out".into()),
        Ok(Err(Shut::Declined)) => return fail("locked".into()),
        Ok(Err(Shut::Broken(why))) => return fail(why),
        Err(e) => return fail(e.to_string()),
    }
    let Some((cookie, authorization, base)) = signed_headers() else {
        return fail("signed out".into());
    };
    let watched = request.watched;
    let nonce = crate::tv_history::cpn();
    let mut playback = json!({"html5Preference": "HTML5_PREF_WANTS"});
    if let Some(sts) = signature_timestamp().await {
        playback["signatureTimestamp"] = json!(sts);
    }
    let body = web_body(
        &json!({
            "videoId": watched.video_id,
            "cpn": nonce,
            "playbackContext": {"contentPlaybackContext": playback},
            "racyCheckOk": true,
            "contentCheckOk": true,
        }),
        &watched.hl,
        &request.client_version,
    );
    let sent = client()
        .post(format!("{base}/youtubei/v1/player?prettyPrint=false"))
        .header("Cookie", cookie.clone())
        .header("Authorization", authorization)
        .header("X-Origin", "https://www.youtube.com")
        .header("Origin", "https://www.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("X-Youtube-Client-Name", "1")
        .header("X-Youtube-Client-Version", request.client_version.as_str())
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .timeout(Duration::from_secs(20))
        .send()
        .await;
    let player = match sent {
        Ok(response) if response.status().is_success() => {
            renew(&response);
            response
                .bytes()
                .await
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        }
        Ok(response) => return fail(format!("player answered {}", response.status().as_u16())),
        Err(e) => return fail(e.without_url().to_string()),
    };
    let address = |key: &str| {
        player
            .as_ref()
            .and_then(|p| crate::innertube::at(p, &["playbackTracking", key, "baseUrl"]))
            .and_then(Value::as_str)
            .filter(|url| url.contains('?') && youtube_https(url))
            .map(str::to_owned)
    };
    let (Some(playback), Some(watchtime)) = (
        address("videostatsPlaybackUrl"),
        address("videostatsWatchtimeUrl"),
    ) else {
        return fail(format!(
            "no tracking in the player answer ({})",
            player
                .as_ref()
                .map(crate::tv_history::why_not)
                .unwrap_or_else(|| "not JSON".into())
        ));
    };
    let length = if watched.length > 0.0 {
        watched.length
    } else {
        player
            .as_ref()
            .and_then(|p| crate::innertube::at(p, &["videoDetails", "lengthSeconds"]))
            .and_then(Value::as_str)
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0)
    };
    for url in [
        stats_url(&playback, &nonce, watched.from, watched.to, length, false),
        stats_url(&watchtime, &nonce, watched.from, watched.to, length, true),
    ] {
        match client()
            .get(url)
            .header("Cookie", cookie.clone())
            .header("Origin", "https://www.youtube.com")
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => {}
            Ok(response) => return fail(format!("stats answered {}", response.status().as_u16())),
            Err(e) => return fail(e.without_url().to_string()),
        }
    }
    post(port, vec![Item::Int(1)]);
}

/// Whether [url] is https on youtube.com or a host under it: the only
/// places the sign-in's cookies are sent.
fn youtube_https(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .host_str()
                .is_some_and(|host| host == "youtube.com" || host.ends_with(".youtube.com"))
    })
}

/// Adds [json] `{"video_id", "from", "to", "length", "hl", "clientVersion"}`
/// to the signed-in account's watch history, answering `[1]` on [port], or
/// `[0, why]`. It never brings up the system's prompt to open the cookies.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_watched(port: i64, json: *const u8, length: usize) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(request) = serde_json::from_str::<WatchedRequest>(unsafe { text(json, length) }) else {
        return false;
    };
    runtime().spawn(watched(port, request));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_player_and_its_signature_timestamp() {
        let api = r#"var scriptUrl = 'https:\/\/www.youtube.com\/s\/player\/4fcd6e4a\/www-widgetapi.vflset\/www-widgetapi.js';"#;
        assert_eq!(player_id(api).as_deref(), Some("4fcd6e4a"));
        assert_eq!(
            player_id("src=\"/s/player/0123abcd/player_ias.vflset/en_US/base.js\"").as_deref(),
            Some("0123abcd")
        );
        assert_eq!(player_id("nothing here"), None);
        assert_eq!(
            find_sts("a.sts:123,b={signatureTimestamp:20425,c:1}"),
            Some(20425)
        );
        assert_eq!(find_sts("var x={sts:20431};"), Some(20431));
        assert_eq!(
            find_sts("mysts:12345;signatureTimestamp: 20400"),
            Some(20400)
        );
        assert_eq!(find_sts("signatureTimestamp:void 0"), None);
    }

    #[test]
    fn cookies_go_only_to_youtube() {
        assert!(youtube_https(
            "https://s.youtube.com/api/stats/watchtime?ns=yt"
        ));
        for url in [
            "http://s.youtube.com/api/stats?x",
            "https://evil.example/api?x",
            "https://youtube.com.evil.example/?x",
            "https://evilyoutube.com/?x",
            "https://s.youtube.com:8443/?x",
            "https://s.youtube.com@evil.example/?x",
        ] {
            assert!(!youtube_https(url), "{url}");
        }
    }

    #[test]
    fn stats_addresses_say_where_watching_stood() {
        let url = stats_url(
            "https://s.youtube.com/api/stats/watchtime?ns=yt&docid=x",
            "CPN",
            10.0,
            70.5,
            600.0,
            true,
        );
        assert_eq!(
            url,
            "https://s.youtube.com/api/stats/watchtime?ns=yt&docid=x&ver=2&cpn=CPN&el=detailpage&cmt=70.500&st=10.000&et=70.500&len=600.000"
        );
        let done = stats_url(
            "https://s.youtube.com/api/stats/playback?ns=yt",
            "C",
            0.0,
            595.0,
            600.0,
            false,
        );
        assert!(done.ends_with("&cmt=600.000&final=1"), "{done}");
    }

    #[test]
    fn writes_cookies_txt_that_reads_back() {
        let jar = read_cookies("SID=a; SAPISID=b; HSID=c");
        let text = cookies_txt(&jar, 1_900_000_000);
        assert!(text.starts_with("# Netscape HTTP Cookie File\n"));
        assert!(text.contains(".youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tb\n"));
        let again = read_cookies(&text);
        assert_eq!(again.header(), "SID=a; SAPISID=b; HSID=c");
        assert!(again.signed_in());
    }

    #[test]
    fn reads_cookies_txt_and_headers() {
        let file = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\tabc/def\n\
            #HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tsid1\n\
            .google.com\tTRUE\t/\tTRUE\t0\tSID\tother\n\
            www.youtube.com\tFALSE\t/\tFALSE\t0\tPREF\thl=en\r\n";
        let jar = read_cookies(file);
        assert_eq!(jar.header(), "SAPISID=abc/def; SID=sid1; PREF=hl=en");
        assert!(jar.signed_in());
        assert_eq!(
            read_cookies("Cookie: a=1; SAPISID=x; b=2=3").header(),
            "a=1; SAPISID=x; b=2=3"
        );
        assert!(!read_cookies("PREF=hl=en").signed_in());
    }

    #[test]
    fn signs_requests_as_the_website_does() {
        let mut jar = Jar::default();
        jar.set("SAPISID", "abc");
        jar.set("__Secure-3PAPISID", "abc");
        let hash = sha1_hex("1700000000 abc https://www.youtube.com");
        assert_eq!(
            authorization(&jar, 1_700_000_000, "https://www.youtube.com").unwrap(),
            format!("SAPISIDHASH 1700000000_{hash} SAPISID3PHASH 1700000000_{hash}")
        );
        assert_eq!(sha1_hex("abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(authorization(&Jar::default(), 1, "o"), None);
    }

    #[test]
    fn builds_the_websites_request() {
        let body = web_body(
            &json!({"continuation": "C", "context": "ignored"}),
            "zh-CN",
            "2.2026",
        );
        assert_eq!(
            body,
            json!({"context": {"client": {"clientName": "WEB", "clientVersion": "2.2026", "hl": "zh-CN"}}, "continuation": "C"})
        );
    }

    #[test]
    fn keeps_and_reopens_the_cookies() {
        let folder = std::env::temp_dir().join(format!("lumtub-web-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let options = json!({"folder": folder.to_string_lossy()}).to_string();
        // SAFETY: `options` is a live `String` and the pointer and length are its own; the returned
        // string comes from `give` and is freed once.
        unsafe {
            crate::taste::lumtub_string_free(lumtub_web_open(options.as_ptr(), options.len()))
        };
        assert_eq!(status()["signedIn"], false);
        let jar = read_cookies("SAPISID=abc; LOGIN_INFO=x");
        let guard = keep(&jar, true).unwrap();
        // SAFETY: `options` is a live `String` and the pointer and length are its own; the returned
        // string comes from `give` and is freed once.
        unsafe {
            crate::taste::lumtub_string_free(lumtub_web_open(options.as_ptr(), options.len()))
        };
        assert_eq!(
            status(),
            json!({"signedIn": true, "guard": guard.name(), "unlocked": false})
        );
        assert!(unlock(false).is_ok());
        let header = session()
            .open
            .as_ref()
            .unwrap()
            .0
            .reveal(|h| String::from_utf8(h.to_vec()).unwrap());
        assert_eq!(header.as_deref(), Some("SAPISID=abc; LOGIN_INFO=x"));
        lumtub_web_sign_out();
        assert!(!folder.join("youtube-cookies.bin").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
