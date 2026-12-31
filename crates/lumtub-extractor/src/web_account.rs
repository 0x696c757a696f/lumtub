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

use reqwest::header::{HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::{Zeroize, Zeroizing};

use crate::browser_sign_in;
use lumtub_ffi::{give_json, text};
use lumtub_net::http::{Item, client, post, read_capped, runtime};
use lumtub_platform::vault::{self, Failure, Guard, Sealer, Secret};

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
    /// The page id of the brand channel requests act as, chosen in
    /// Settings; none acts as the Google account's own channel.
    page_id: Option<String>,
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
        page_id: None,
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
    let guard = sealer.guard();
    note_presence_chosen(&file, guard == Guard::Presence);
    let secret = Secret::new(header.as_bytes()).ok_or("out of memory")?;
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
            let old_default = sealer.guard() == Guard::Presence && !presence_chosen();
            {
                let mut session = session();
                session.open = Some((secret, sealer));
                session.sealed = None;
            }
            if old_default {
                drop_presence(&plain);
            }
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
pub(crate) struct Request {
    pub(crate) endpoint: String,
    #[serde(default)]
    pub(crate) body: Value,
    #[serde(default)]
    pub(crate) hl: String,
    #[serde(default)]
    pub(crate) language: String,
    pub(crate) client_version: String,
    /// Made for something the user did: Windows Hello may ask again.
    #[serde(default)]
    pub(crate) ask: bool,
}

/// Endpoints Dart may call through the sign-in; anything else is refused.
const ENDPOINTS: [&str; 19] = [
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
    "notification/get_notification_menu",
    "notification/get_unseen_count",
    "notification/record_interactions",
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
/// the address requests go to, and the brand channel they act as.
fn signed_headers() -> Option<(HeaderValue, HeaderValue, String, Option<String>)> {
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
    Some((
        cookie,
        authorization,
        session.base.clone(),
        session.page_id.clone(),
    ))
}

/// Why a signed request was not answered.
pub(crate) enum Unsent {
    /// No sign-in, or it could not be opened.
    SignedOut,
    /// The user closed the system's prompt (Windows Hello).
    Declined,
    /// The request failed; the reason, without addresses or cookies.
    Broken(String),
}

impl Unsent {
    /// What Dart gets on its port: `[-1]`, `[-4]` or `[-3, why]`.
    pub(crate) fn items(self) -> Vec<Item> {
        match self {
            Unsent::SignedOut => vec![Item::Int(-1)],
            Unsent::Declined => vec![Item::Int(-4)],
            Unsent::Broken(why) => vec![Item::Int(-3), Item::Text(why)],
        }
    }
}

/// Posts [request] to InnerTube as the signed-in website: the HTTP status
/// and the body, read up to [lumtub_ffi::MAX_BODY]. Only [ENDPOINTS] are
/// sent.
pub(crate) async fn signed(request: Request) -> Result<(u16, Vec<u8>), Unsent> {
    if !ENDPOINTS.contains(&request.endpoint.as_str()) {
        return Err(Unsent::Broken(format!(
            "endpoint {} is not allowed",
            request.endpoint
        )));
    }
    let ask = request.ask;
    match runtime().spawn_blocking(move || unlock(ask)).await {
        Ok(Ok(())) => {}
        Ok(Err(Shut::SignedOut)) => return Err(Unsent::SignedOut),
        Ok(Err(Shut::Declined)) => return Err(Unsent::Declined),
        Ok(Err(Shut::Broken(why))) => return Err(Unsent::Broken(why)),
        Err(e) => return Err(Unsent::Broken(e.to_string())),
    }
    let Some((cookie, authorization, base, page_id)) = signed_headers() else {
        return Err(Unsent::SignedOut);
    };
    let mut body = web_body(&request.body, &request.hl, &request.client_version);
    act_as(&mut body, page_id.as_deref());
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
        .headers(channel_headers(page_id.as_deref()))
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
        Err(e) => return Err(Unsent::Broken(e.without_url().to_string())),
    };
    renew(&response);
    let status = response.status().as_u16();
    match read_capped(response).await {
        Some(bytes) => Ok((status, bytes)),
        None => Err(Unsent::Broken(
            "the answer could not be read or was too large".into(),
        )),
    }
}

/// Answers on [port]: `[status, body_bytes]`, `[-1]` signed out, `[-4]`
/// Windows Hello was closed, or `[-3, why]`.
async fn innertube(port: i64, request: Request) {
    let items = match signed(request).await {
        Ok((status, bytes)) => vec![Item::Int(i64::from(status)), Item::Bytes(bytes)],
        Err(unsent) => unsent.items(),
    };
    post(port, items);
}

fn status() -> Value {
    let session = session();
    json!({
        "signedIn": session.open.is_some() || session.sealed.is_some(),
        "guard": session.guard.map(Guard::name),
        "unlocked": session.open.is_some(),
        "pageId": session.page_id,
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
        session.page_id = std::fs::read_to_string(channel_file(&file))
            .ok()
            .and_then(|text| valid_page_id(text.trim()).map(str::to_owned));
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
            forget_channel();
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
                let kept = keep(&jar, hello);
                if kept.is_ok() {
                    forget_channel();
                }
                answer(port, kept.map(|guard| (jar.len(), guard)))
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
    session.page_id = None;
    if let Some(file) = &session.file {
        shred(file);
        let _ = std::fs::remove_file(channel_file(file));
        let _ = std::fs::remove_file(presence_file(file));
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
        hand_over(&path, &text, |items| post(port, items));
    });
    true
}

/// Writes the clear cookies [text] to [path] and says so with [send]. The
/// system's prompt may be answered after the caller stopped waiting; then
/// nobody takes the answer, nor would wipe the file, so it goes at once.
fn hand_over(path: &Path, text: &str, send: impl FnOnce(Vec<Item>) -> bool) {
    match vault::write_private(path, text.as_bytes()) {
        Ok(()) => {
            if !send(vec![Item::Int(0)]) {
                shred(path);
            }
        }
        Err(e) => {
            send(vec![Item::Int(-3), Item::Text(e.to_string())]);
        }
    }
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
        lumtub_net::http::read_text(response).await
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
    let Some((cookie, authorization, base, page_id)) = signed_headers() else {
        return fail("signed out".into());
    };
    let watched = request.watched;
    let nonce = crate::tv_history::cpn();
    let mut playback = json!({"html5Preference": "HTML5_PREF_WANTS"});
    if let Some(sts) = signature_timestamp().await {
        playback["signatureTimestamp"] = json!(sts);
    }
    let mut body = web_body(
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
    act_as(&mut body, page_id.as_deref());
    let sent = client()
        .post(format!("{base}/youtubei/v1/player?prettyPrint=false"))
        .header("Cookie", cookie.clone())
        .header("Authorization", authorization)
        .header("X-Origin", "https://www.youtube.com")
        .header("Origin", "https://www.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .headers(channel_headers(page_id.as_deref()))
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

/// A YouTube channel the signed-in Google account can act as: its own, or
/// a brand channel it manages, as the website's channel switcher lists them.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub name: String,
    /// The `@handle`, where the channel has one.
    pub handle: Option<String>,
    /// The channel's picture, an https address.
    pub photo: Option<String>,
    /// The brand channel's page id; none for the Google account's own.
    pub page_id: Option<String>,
    /// Whether requests act as this channel now.
    pub chosen: bool,
}

/// Most channels read from one answer; YouTube lets one Google account
/// manage up to 100 brand channels.
const MAX_CHANNELS: usize = 200;

/// Most JSON nodes visited, and how deep, while looking for the channels
/// in one answer, so a hostile answer cannot make the walk unbounded.
const MAX_NODES: usize = 200_000;
const MAX_DEPTH: usize = 64;

/// [text] when it can be a page id: 1 to 64 ASCII letters, digits, `_` or
/// `-`. It goes into a header and a file name never sees it.
pub fn valid_page_id(text: &str) -> Option<&str> {
    (!text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some(text)
}

/// Where it is noted that the user chose Windows Hello (or Touch ID) for
/// the sign-in, next to the sealed cookies [cookies]. Before 0.2.76 every
/// browser sign-in was sealed behind it without being asked, and Windows
/// asked for the PIN at each start; a sign-in sealed so with no note is
/// one of those.
fn presence_file(cookies: &Path) -> PathBuf {
    cookies.with_file_name("youtube-cookies-presence")
}

fn note_presence_chosen(cookies: &Path, chosen: bool) {
    let note = presence_file(cookies);
    if chosen {
        let _ = vault::write_private(&note, b"chosen");
    } else {
        let _ = std::fs::remove_file(note);
    }
}

fn presence_chosen() -> bool {
    session()
        .file
        .as_deref()
        .is_some_and(|file| presence_file(file).exists())
}

/// Seals a sign-in kept behind Windows Hello by the old default again
/// with the system key alone, right after the prompt that opened it, so
/// it was the last. [plain] is the opened `Cookie` header. On failure it
/// stays as it was and is tried again at the next start.
fn drop_presence(plain: &[u8]) {
    let jar = read_cookies(std::str::from_utf8(plain).unwrap_or(""));
    let _ = keep(&jar, false);
}

/// Where the chosen channel is kept, next to the sealed cookies [cookies].
/// It is a page id, not a secret, so it is kept in plain text.
fn channel_file(cookies: &Path) -> PathBuf {
    cookies.with_file_name("youtube-channel.txt")
}

/// A new sign-in may be another Google account: it starts as that
/// account's own channel.
fn forget_channel() {
    let mut session = session();
    session.page_id = None;
    if let Some(file) = &session.file {
        let _ = std::fs::remove_file(channel_file(file));
    }
}

/// Puts [page_id] in an InnerTube body's context, as the website does
/// when it acts as a brand channel.
fn act_as(body: &mut Value, page_id: Option<&str>) {
    let Some(page_id) = page_id else {
        return;
    };
    if let Some(context) = body.get_mut("context").and_then(Value::as_object_mut) {
        context.insert("user".into(), json!({"onBehalfOfUser": page_id}));
    }
}

/// The header that makes a request act as brand channel [page_id], as the
/// website and yt-dlp send it; none for the account's own channel.
fn channel_headers(page_id: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(value) = page_id.and_then(|id| HeaderValue::from_str(id).ok()) {
        headers.insert("X-Goog-PageId", value);
    }
    headers
}

/// The brand channel's page id in an `accountItem`: its `pageIdToken`, or
/// the first half of a `datasyncIdToken` "page||user" (the account's own
/// channel has "user||"). Bounded by [MAX_NODES] and [MAX_DEPTH].
fn page_id_of(item: &Value) -> Option<String> {
    let mut stack = vec![(item, 0usize)];
    let mut visited = 0usize;
    let mut from_sync = None;
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || depth > MAX_DEPTH {
            break;
        }
        match node {
            Value::Object(map) => {
                if let Some(id) = map
                    .get("pageIdToken")
                    .and_then(|token| token.get("pageId"))
                    .and_then(Value::as_str)
                    .and_then(valid_page_id)
                {
                    return Some(id.to_owned());
                }
                if let Some(Value::String(sync)) = map
                    .get("datasyncIdToken")
                    .and_then(|token| token.get("datasyncIdToken"))
                    && let Some((page, user)) = sync.split_once("||")
                    && !user.is_empty()
                {
                    from_sync = from_sync.or(valid_page_id(page).map(str::to_owned));
                }
                for value in map.values() {
                    stack.push((value, depth + 1));
                }
            }
            Value::Array(list) => {
                for value in list {
                    stack.push((value, depth + 1));
                }
            }
            _ => {}
        }
    }
    from_sync
}

/// The channels in an `account/accounts_list` answer of the website's
/// channel switcher, in its order, each once; [chosen] is the page id
/// requests act as now. Linear in the answer, within [MAX_NODES],
/// [MAX_DEPTH] and [MAX_CHANNELS].
pub fn channels(answer: &Value, chosen: Option<&str>) -> Vec<Channel> {
    let mut items = Vec::new();
    let mut stack = vec![(answer, 0usize)];
    let mut visited = 0usize;
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || depth > MAX_DEPTH || items.len() >= MAX_CHANNELS {
            break;
        }
        match node {
            Value::Object(map) => {
                if let Some(item @ Value::Object(_)) = map.get("accountItem") {
                    items.push(item);
                }
                // Pushed in reverse so the walk keeps the answer's order.
                for value in map.values().rev() {
                    stack.push((value, depth + 1));
                }
            }
            Value::Array(list) => {
                for value in list.iter().rev() {
                    stack.push((value, depth + 1));
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<Channel> = Vec::new();
    for item in items {
        if item.get("isDisabled").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let name = crate::innertube::text_of(item.get("accountName"));
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let page_id = page_id_of(item);
        if out.iter().any(|c| c.page_id == page_id) {
            continue;
        }
        let handle = crate::innertube::text_of(item.get("channelHandle"));
        let photo = item
            .get("accountPhoto")
            .and_then(|photo| photo.get("thumbnails"))
            .and_then(Value::as_array)
            .and_then(|list| list.last())
            .and_then(|picture| picture.get("url"))
            .and_then(Value::as_str)
            .filter(|url| url.starts_with("https://") && url.len() <= 2048)
            .map(str::to_owned);
        out.push(Channel {
            name: name.chars().take(200).collect(),
            handle: Some(handle.trim().chars().take(200).collect::<String>())
                .filter(|h| !h.is_empty()),
            photo,
            chosen: page_id.as_deref() == chosen,
            page_id,
        });
    }
    out
}

/// The channels in the `account/accounts_list` answer [body] (the
/// website's channel switcher), as JSON `[{"name", "handle", "photo",
/// "pageId", "chosen"}]`; `[]` when it lists none.
///
/// # Safety
/// [body] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_channels(
    body: *const u8,
    length: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let answer: Value =
        serde_json::from_str(unsafe { lumtub_ffi::outside(body, length) }).unwrap_or_default();
    let chosen = session().page_id.clone();
    give_json(&channels(&answer, chosen.as_deref()))
}

/// Makes requests act as the channel [json] `{"pageId"}` names, a brand
/// channel of the signed-in account, or as the account's own channel when
/// it is null, and keeps the choice; answers `{"signedIn", "guard",
/// "unlocked", "pageId"}`, unchanged when the id is not one.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_set_channel(
    json: *const u8,
    length: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let options: Value = serde_json::from_str(unsafe { text(json, length) }).unwrap_or_default();
    let page_id = match options.get("pageId") {
        Some(Value::String(id)) => match valid_page_id(id) {
            Some(id) => Some(id.to_owned()),
            None => return give_json(&status()),
        },
        Some(Value::Null) | None => None,
        Some(_) => return give_json(&status()),
    };
    {
        let mut session = session();
        if session.open.is_none() && session.sealed.is_none() {
            drop(session);
            return give_json(&status());
        }
        if let Some(file) = &session.file {
            let kept = channel_file(file);
            let _ = match &page_id {
                Some(id) => vault::write_private(&kept, id.as_bytes()).map_err(|e| e.to_string()),
                None => std::fs::remove_file(&kept).map_err(|e| e.to_string()),
            };
        }
        session.page_id = page_id;
    }
    give_json(&status())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of the website's channel switcher answer, cut down.
    fn switcher() -> Value {
        let item = |name: &str, handle: &str, tokens: Value, selected: bool| {
            json!({"accountItem": {
                "accountName": {"simpleText": name},
                "accountPhoto": {"thumbnails": [
                    {"url": "https://yt3.ggpht.com/small", "width": 48},
                    {"url": "https://yt3.ggpht.com/big", "width": 88}
                ]},
                "isSelected": selected,
                "isDisabled": false,
                "hasChannel": true,
                "channelHandle": {"simpleText": handle},
                "serviceEndpoint": {"selectActiveIdentityEndpoint": {"supportedTokens": tokens}}
            }})
        };
        json!({"actions": [{"getMultiPageMenuAction": {"menu": {"multiPageMenuRenderer": {
            "sections": [{"accountSectionListRenderer": {"contents": [{
                "accountItemSectionRenderer": {"contents": [
                    item("Kid", "@kid", json!([
                        {"accountStateToken": {"hasChannel": true, "obfuscatedGaiaId": "111"}},
                        {"datasyncIdToken": {"datasyncIdToken": "111||"}}
                    ]), true),
                    item("Me", "@me", json!([
                        {"pageIdToken": {"pageId": "222"}},
                        {"datasyncIdToken": {"datasyncIdToken": "222||111"}}
                    ]), false),
                    item("Old", "", json!([
                        {"datasyncIdToken": {"datasyncIdToken": "333||111"}}
                    ]), false),
                    item("Me again", "@me", json!([{"pageIdToken": {"pageId": "222"}}]), false),
                    item("Bad", "", json!([{"pageIdToken": {"pageId": "2 2"}}]), false),
                    {"compactLinkRenderer": {"title": {"simpleText": "Add account"}}}
                ]}
            }]}}]
        }}}}]})
    }

    #[test]
    fn lists_the_channels_of_the_switcher() {
        let list = channels(&switcher(), None);
        let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
        // "Me again" repeats a page id and "Bad" has none that is valid, so
        // it reads as the account's own channel, which is listed already.
        assert_eq!(names, ["Kid", "Me", "Old"]);
        assert_eq!(list[0].page_id, None);
        assert!(list[0].chosen);
        assert_eq!(list[1].page_id.as_deref(), Some("222"));
        assert_eq!(list[1].handle.as_deref(), Some("@me"));
        assert_eq!(list[1].photo.as_deref(), Some("https://yt3.ggpht.com/big"));
        assert_eq!(list[2].page_id.as_deref(), Some("333"));
        assert_eq!(list[2].handle, None);
        let list = channels(&switcher(), Some("222"));
        let chosen: Vec<_> = list.iter().map(|c| c.chosen).collect();
        assert_eq!(chosen, [false, true, false]);
    }

    #[test]
    fn lists_nothing_from_other_answers() {
        assert!(channels(&json!({"responseContext": {}}), None).is_empty());
        assert!(channels(&json!([1, "x", null]), None).is_empty());
        let deep = (0..500).fold(
            json!({"accountItem": {"accountName": "x"}}),
            |inner, _| json!({"a": [inner]}),
        );
        assert!(channels(&deep, None).is_empty());
    }

    #[test]
    fn page_ids_are_plain() {
        assert_eq!(valid_page_id("1234567890"), Some("1234567890"));
        for bad in ["", "1 2", "12\r\nX-Evil: 1", "../x", &"9".repeat(65)] {
            assert_eq!(valid_page_id(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn acts_as_the_chosen_channel() {
        let mut body = web_body(&json!({"browseId": "FEchannels"}), "en", "2.0");
        act_as(&mut body, None);
        assert!(body["context"].get("user").is_none());
        act_as(&mut body, Some("222"));
        assert_eq!(body["context"]["user"]["onBehalfOfUser"], "222");
        assert_eq!(body["context"]["client"]["clientName"], "WEB");
        assert_eq!(body["browseId"], "FEchannels");
    }

    #[test]
    fn sends_the_page_id_only_for_a_brand_channel() {
        assert!(channel_headers(None).is_empty());
        let headers = channel_headers(Some("222"));
        assert_eq!(headers.len(), 1);
        assert_eq!(headers["X-Goog-PageId"], "222");
    }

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
    fn cookies_nobody_waits_for_are_not_left_on_disk() {
        let file = std::env::temp_dir().join(format!("lumtub-late-{}.txt", std::process::id()));
        hand_over(&file, "cookies", |_| true);
        assert!(file.exists());
        hand_over(&file, "cookies", |_| false);
        assert!(!file.exists());
    }

    #[test]
    fn keeps_and_reopens_the_cookies() {
        let folder = std::env::temp_dir().join(format!("lumtub-web-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let options = json!({"folder": folder.to_string_lossy()}).to_string();
        // SAFETY: `options` is a live `String` and the pointer and length are its own; the returned
        // string comes from `give` and is freed once.
        unsafe { lumtub_ffi::lumtub_string_free(lumtub_web_open(options.as_ptr(), options.len())) };
        assert_eq!(status()["signedIn"], false);
        let jar = read_cookies("SAPISID=abc; LOGIN_INFO=x");
        let guard = keep(&jar, true).unwrap();
        // Only a sign-in really behind the user's confirmation is noted as
        // chosen; a system without it keeps the sign-in by its key alone.
        let note = folder.join("youtube-cookies-presence");
        assert_eq!(note.exists(), guard == Guard::Presence);
        note_presence_chosen(&folder.join("youtube-cookies.bin"), true);
        assert!(presence_chosen());
        // SAFETY: `options` is a live `String` and the pointer and length are its own; the returned
        // string comes from `give` and is freed once.
        unsafe { lumtub_ffi::lumtub_string_free(lumtub_web_open(options.as_ptr(), options.len())) };
        assert_eq!(
            status(),
            json!({"signedIn": true, "guard": guard.name(), "unlocked": false, "pageId": null})
        );
        // The chosen channel is kept across starts, and a bad id changes nothing.
        let set = |json: &str| {
            // SAFETY: `json` is a live `&str` and the pointer and length are its own; the returned
            // string comes from `give` and is freed once.
            unsafe {
                lumtub_ffi::lumtub_string_free(lumtub_web_set_channel(json.as_ptr(), json.len()))
            };
        };
        set(r#"{"pageId": "1234567890"}"#);
        set(r#"{"pageId": "12 34"}"#);
        // SAFETY: as above.
        unsafe { lumtub_ffi::lumtub_string_free(lumtub_web_open(options.as_ptr(), options.len())) };
        assert_eq!(status()["pageId"], "1234567890");
        assert_eq!(
            std::fs::read_to_string(folder.join("youtube-channel.txt")).unwrap(),
            "1234567890"
        );
        set(r#"{"pageId": null}"#);
        assert_eq!(status()["pageId"], Value::Null);
        assert!(!folder.join("youtube-channel.txt").exists());
        set(r#"{"pageId": "42"}"#);
        forget_channel();
        assert_eq!(status()["pageId"], Value::Null);
        assert!(!folder.join("youtube-channel.txt").exists());
        set(r#"{"pageId": "42"}"#);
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
        assert!(!note.exists());
        assert!(!folder.join("youtube-channel.txt").exists());
        assert_eq!(status()["pageId"], Value::Null);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
