//! PO tokens: the proof of a real browser YouTube asks for on networks it
//! distrusts. Only ever used after YouTube refused this network
//! (lib/po_token.dart); normal playback never makes one.
//!
//! The work is split so that the WebView each platform has does nothing but
//! run Google's BotGuard script in a blank page (assets/botguard/botguard.js):
//! this module fetches the challenge, trades BotGuard's answer for an
//! integrity token, gets the visitor identity the token is bound to, and
//! keeps the token on disk until it expires, so a restarted app or a video
//! played in the background needs no WebView. The steps follow BgUtils
//! (LuanRT/BgUtils, MIT) and yt-dlp's PO Token Guide.

use std::os::raw::c_char;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use lumtub_ffi::{give_json, text};
use lumtub_net::http::{client, runtime};

/// The request key YouTube's web player asks BotGuard with.
const REQUEST_KEY: &str = "O43z0dpjhgX20SCx4KAo";

/// The public key of Google's attestation API, the one the web player sends.
const API_KEY: &str = "AIzaSyDyT5W0Jh49F30Pqqtyfdf7pDLFKLJoAnw";

const WAA: &str = "https://jnn-pa.googleapis.com/$rpc/google.internal.waa.v1.Waa";

/// Where the visitor identity comes from: a small file the web player's
/// service worker reads.
const VISITOR: &str = "https://www.youtube.com/sw.js_data";

/// The largest answer read; a challenge is about 80 KiB.
const MAX_ANSWER: usize = 1 << 20;

/// The file the token is kept in.
pub const KEPT: &str = "po-token.json";

/// A kept token is used for at most this long, however long Google says
/// the integrity token lasts.
const LONGEST: u64 = 6 * 3600;

/// What BotGuard is to run.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    /// The interpreter, JavaScript that defines `globalThis[global_name]`.
    pub script: String,
    /// The program the interpreter runs.
    pub program: String,
    pub global_name: String,
}

/// Bytes of the scrambled challenge, each 97 below the text's own.
fn descramble(scrambled: &str) -> Option<String> {
    let bytes = crate::innertube::base64_any(scrambled)?;
    String::from_utf8(bytes.iter().map(|b| b.wrapping_add(97)).collect()).ok()
}

/// The challenge in the attestation API's `Create` answer [body]. O(n) in
/// the answer's length.
pub fn read_create(body: &[u8]) -> Result<Challenge, String> {
    let outer: Value =
        serde_json::from_slice(body).map_err(|e| format!("Create did not answer JSON: {e}"))?;
    let data = match outer.get(1).and_then(Value::as_str) {
        Some(scrambled) => serde_json::from_str::<Value>(
            &descramble(scrambled).ok_or("Create's challenge does not descramble")?,
        )
        .map_err(|e| format!("Create's challenge is not JSON: {e}"))?,
        None => outer,
    };
    let first_text = |value: Option<&Value>| -> Option<String> {
        value?
            .as_array()?
            .iter()
            .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
            .map(str::to_owned)
    };
    let script = first_text(data.get(1)).ok_or("Create gave no interpreter")?;
    let program = data
        .get(4)
        .and_then(Value::as_str)
        .ok_or("Create gave no program")?;
    let global_name = data
        .get(5)
        .and_then(Value::as_str)
        .filter(|name| name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .ok_or("Create gave no usable global name")?;
    Ok(Challenge {
        script,
        program: program.to_owned(),
        global_name: global_name.to_owned(),
    })
}

/// An integrity token and how long Google says it lasts.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Integrity {
    pub integrity_token: String,
    pub seconds: u64,
}

/// The integrity token in the `GenerateIT` answer [body].
pub fn read_integrity(body: &[u8]) -> Result<Integrity, String> {
    let answer: Value =
        serde_json::from_slice(body).map_err(|e| format!("GenerateIT did not answer JSON: {e}"))?;
    let token = answer
        .get(0)
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty() && t.len() < 4096)
        .ok_or("GenerateIT gave no integrity token")?;
    Ok(Integrity {
        integrity_token: token.to_owned(),
        seconds: answer.get(1).and_then(Value::as_u64).unwrap_or(3600),
    })
}

fn looks_like_visitor(text: &str) -> bool {
    text.len() > 10
        && text.len() < 256
        && text.starts_with("Cg")
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"%-_=".contains(&b))
}

/// The first string under [value] that looks like visitor data, depth first.
/// O(n) in the size of [value].
fn find_visitor(value: &Value) -> Option<&str> {
    match value {
        Value::String(s) if looks_like_visitor(s) => Some(s),
        Value::Array(items) => items.iter().find_map(find_visitor),
        Value::Object(map) => map.values().find_map(find_visitor),
        _ => None,
    }
}

/// The visitor identity in `sw.js_data` [body] (`)]}'` then JSON).
pub fn read_visitor(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let json = text.strip_prefix(")]}'").unwrap_or(text);
    let data: Value = serde_json::from_str(json.trim_start()).ok()?;
    let at = data.pointer("/0/2/0/0/13").and_then(Value::as_str);
    at.filter(|v| looks_like_visitor(v))
        .or_else(|| find_visitor(&data))
        .map(str::to_owned)
}

/// A new visitor id: 11 random letters of YouTube's URL-safe alphabet,
/// the form of its `VISITOR_INFO1_LIVE` cookie.
fn new_visitor_id() -> Result<String, String> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bytes = [0u8; 11];
    getrandom::fill(&mut bytes).map_err(|e| format!("visitor id: {e}"))?;
    Ok(bytes
        .iter()
        .map(|&b| char::from(LETTERS[usize::from(b & 63)]))
        .collect())
}

/// The visitor identity YouTube makes for visitor [id] first seen at [at]
/// (seconds since 1970): protobuf `{1: id, 5: at}`, URL-safe base64 with
/// its padding percent-encoded.
fn visitor_data(id: &str, at: u64) -> String {
    let id = &id.as_bytes()[..id.len().min(127)];
    let mut message = vec![0x0a, id.len() as u8];
    message.extend_from_slice(id);
    message.push(0x28);
    let mut rest = at;
    loop {
        let low = (rest & 0x7f) as u8;
        rest >>= 7;
        if rest == 0 {
            message.push(low);
            break;
        }
        message.push(low | 0x80);
    }
    lumtub_net::encoding::base64(&message)
        .replace('+', "-")
        .replace('/', "_")
        .replace('=', "%3D")
}

async fn read_capped(response: reqwest::Response, what: &str) -> Result<Vec<u8>, String> {
    let status = response.status();
    if !status.is_success() {
        return Err(format!("{what} answered HTTP {}", status.as_u16()));
    }
    let mut response = response;
    let mut body = Vec::new();
    while let Some(piece) = response.chunk().await.map_err(|e| format!("{what}: {e}"))? {
        if piece.len() > MAX_ANSWER - body.len() {
            return Err(format!("{what} answered too much"));
        }
        body.extend_from_slice(&piece);
    }
    Ok(body)
}

async fn waa(method: &str, body: &Value) -> Result<Vec<u8>, String> {
    let response = client()
        .post(format!("{WAA}/{method}"))
        .header("Content-Type", "application/json+protobuf")
        .header("x-goog-api-key", API_KEY)
        .header("x-user-agent", "grpc-web-javascript/0.1")
        .body(body.to_string())
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("{method}: {e}"))?;
    read_capped(response, method).await
}

/// The challenge and the visitor identity, asked at the same time.
fn challenge() -> Result<(Challenge, String), String> {
    runtime().block_on(async {
        let visitor = async {
            // The web player always has a visitor cookie; asked without one,
            // YouTube leaves the identity out on some networks. Where it
            // still does, the identity is made from the same id, as the web
            // player's own is (YouTube.js does the same).
            let id = new_visitor_id()?;
            let response = client()
                .get(VISITOR)
                .header("Cookie", format!("VISITOR_INFO1_LIVE={id}"))
                .header("Referer", "https://www.youtube.com/sw.js")
                .timeout(Duration::from_secs(15))
                .send()
                .await
                .map_err(|e| format!("sw.js_data: {e}"))?;
            let body = read_capped(response, "sw.js_data").await?;
            Ok::<_, String>(read_visitor(&body).unwrap_or_else(|| visitor_data(&id, now())))
        };
        let create =
            async { read_create(&waa("Create", &serde_json::json!([REQUEST_KEY])).await?) };
        let (visitor, create) = tokio::join!(visitor, create);
        Ok((create?, visitor?))
    })
}

/// A token minted for a visitor, as kept on disk.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Kept {
    pub visitor: String,
    pub token: String,
    /// Seconds since 1970 after which it is not used.
    pub expires: u64,
    /// The proxy it was made through: an address elsewhere is another
    /// network to YouTube.
    #[serde(default)]
    pub proxy: String,
}

static KEPT_TOKEN: Mutex<Option<Kept>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The token kept in memory or in [folder] for [proxy], while it lasts.
fn cached(folder: &Path, proxy: &str, at: u64) -> Option<Kept> {
    let mut slot = KEPT_TOKEN.lock().expect("lock poisoned by a panic");
    if slot.is_none() {
        let read = std::fs::read(folder.join(KEPT)).ok();
        *slot = read.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    }
    slot.clone()
        .filter(|kept| kept.expires > at && kept.proxy == proxy)
}

/// Keeps [kept] in memory and in [folder] (written beside the old file,
/// then renamed over it).
fn keep(folder: &Path, kept: Kept) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let temporary = folder.join(format!("{KEPT}.new"));
    let json = serde_json::to_vec(&kept).map_err(|e| e.to_string())?;
    std::fs::write(&temporary, json).map_err(|e| format!("{KEPT}: {e}"))?;
    std::fs::rename(&temporary, folder.join(KEPT)).map_err(|e| format!("{KEPT}: {e}"))?;
    *KEPT_TOKEN.lock().expect("lock poisoned by a panic") = Some(kept);
    Ok(())
}

fn forget(folder: &Path) {
    *KEPT_TOKEN.lock().expect("lock poisoned by a panic") = None;
    // Nothing kept is nothing to forget.
    let _ = std::fs::remove_file(folder.join(KEPT));
}

#[derive(Serialize)]
struct Failed {
    error: String,
}

fn answer<T: Serialize>(result: Result<T, String>) -> *mut c_char {
    match result {
        Ok(value) => give_json(&value),
        Err(error) => give_json(&Failed { error }),
    }
}

#[derive(Deserialize)]
struct Ask {
    #[serde(default)]
    folder: String,
    #[serde(default)]
    proxy: String,
    #[serde(default)]
    answer: String,
    #[serde(default)]
    visitor: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    seconds: u64,
}

fn ask(json: &str) -> Result<Ask, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// One step of making a PO token, [json] being `{step, ...}`:
///
/// - `cached` `{folder, proxy}`: the kept `{visitor, token}`, or `{}`.
/// - `challenge` `{}`: `{script, program, globalName, visitor}` for the
///   WebView, from the network (seconds; call it off the UI isolate).
/// - `integrity` `{answer}`: BotGuard's answer traded for `{integrityToken,
///   seconds}` (network).
/// - `keep` `{folder, proxy, visitor, token, seconds}`: keeps the minted
///   token; `{}`.
/// - `forget` `{folder}`: drops it, after YouTube refused it; `{}`.
///
/// Failures answer `{"error": "..."}`. Free the answer with
/// `lumtub_string_free`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_pot(
    step: *const u8,
    step_length: usize,
    json: *const u8,
    length: usize,
) -> *mut c_char {
    // SAFETY: The caller passes `step` pointing at `step_length` readable bytes, per this
    // function's `# Safety`.
    let step = unsafe { text(step, step_length) };
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's
    // `# Safety`.
    let json = unsafe { text(json, length) };
    answer(run_step(step, json))
}

/// [lumtub_pot] for Rust callers: the step's answer, or its error. The
/// `challenge` and `integrity` steps block on the network.
pub fn run_step(step: &str, json: &str) -> Result<Value, String> {
    match step {
        "cached" => ask(json).map(|ask| {
            cached(Path::new(&ask.folder), &ask.proxy, now()).map_or(
                serde_json::json!({}),
                |kept| serde_json::json!({"visitor": kept.visitor, "token": kept.token}),
            )
        }),
        "challenge" => challenge().map(|(challenge, visitor)| {
            serde_json::json!({
                "script": challenge.script,
                "program": challenge.program,
                "globalName": challenge.global_name,
                "visitor": visitor,
            })
        }),
        "integrity" => ask(json).and_then(|ask| {
            if ask.answer.is_empty() || ask.answer.len() > MAX_ANSWER {
                return Err("no BotGuard answer".into());
            }
            runtime().block_on(async {
                let body = waa("GenerateIT", &serde_json::json!([REQUEST_KEY, ask.answer])).await?;
                let integrity = read_integrity(&body)?;
                Ok(serde_json::json!({
                    "integrityToken": integrity.integrity_token,
                    "seconds": integrity.seconds,
                }))
            })
        }),
        "keep" => ask(json).and_then(|ask| {
            let fine = |s: &str| {
                !s.is_empty()
                    && s.len() < 4096
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"%-_=".contains(&b))
            };
            if !fine(&ask.visitor) || !fine(&ask.token) {
                return Err("not a visitor and token".into());
            }
            let seconds = ask.seconds.clamp(60, LONGEST);
            keep(
                Path::new(&ask.folder),
                Kept {
                    visitor: ask.visitor,
                    token: ask.token,
                    expires: now() + seconds,
                    proxy: ask.proxy,
                },
            )
            .map(|()| serde_json::json!({}))
        }),
        "forget" => ask(json).map(|ask| {
            forget(Path::new(&ask.folder));
            serde_json::json!({})
        }),
        _ => Err(format!("unknown step {step}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scramble(text: &str) -> String {
        lumtub_net::encoding::base64(&text.bytes().map(|b| b.wrapping_sub(97)).collect::<Vec<_>>())
    }

    #[test]
    fn reads_the_scrambled_challenge() {
        let inner = serde_json::json!([
            "id",
            [null, null, "", "var x = 1;"],
            null,
            "hash",
            "PROGRAM",
            "trayride",
            null,
            "[]"
        ]);
        let body = serde_json::json!([null, scramble(&inner.to_string())]).to_string();
        let challenge = read_create(body.as_bytes()).unwrap();
        assert_eq!(challenge.script, "var x = 1;");
        assert_eq!(challenge.program, "PROGRAM");
        assert_eq!(challenge.global_name, "trayride");
        // The unscrambled shape older answers had reads the same.
        assert_eq!(
            read_create(inner.to_string().as_bytes()).unwrap(),
            challenge
        );
    }

    #[test]
    fn refuses_a_global_name_that_is_not_one() {
        let inner = serde_json::json!(["id", ["s"], null, "h", "P", "a;alert(1)"]);
        assert!(read_create(inner.to_string().as_bytes()).is_err());
        assert!(read_create(b"not json").is_err());
    }

    #[test]
    fn reads_the_integrity_token() {
        let it = read_integrity(br#"["abc_-123", 43200, 39600, "fallback"]"#).unwrap();
        assert_eq!(it.integrity_token, "abc_-123");
        assert_eq!(it.seconds, 43200);
        assert!(read_integrity(br#"[null]"#).is_err());
    }

    #[test]
    fn makes_visitor_data_as_youtube_does() {
        // 2^31 seconds: five varint bytes.
        let made = visitor_data("ABCDEFGHIJK", 0x8000_0000);
        assert_eq!(made, "CgtBQkNERUZHSElKSyiAgICACA%3D%3D");
        assert!(looks_like_visitor(&made));
        let id = new_visitor_id().unwrap();
        assert_eq!(id.len(), 11);
        assert!(looks_like_visitor(&visitor_data(&id, now())));
    }

    #[test]
    fn finds_the_visitor_where_it_is_or_anywhere() {
        let visitor = "CgtBQkNERUZHSElKSyiAgICABg%3D%3D";
        let mut deep = serde_json::json!([[0, 1, [[vec![0; 14]]]]]);
        deep[0][2][0][0][13] = visitor.into();
        let body = format!(")]}}'\n{deep}");
        assert_eq!(read_visitor(body.as_bytes()).as_deref(), Some(visitor));
        let moved = format!(")]}}'\n[[\"x\", {{\"v\": \"{visitor}\"}}]]");
        assert_eq!(read_visitor(moved.as_bytes()).as_deref(), Some(visitor));
        assert_eq!(read_visitor(b")]}'\n[[\"nothing\"]]"), None);
    }

    #[test]
    fn keeps_a_token_for_its_network_until_it_expires() {
        let folder = std::env::temp_dir().join(format!("lumtub-pot-{}", std::process::id()));
        let kept = Kept {
            visitor: "CgtWSVNJVE9S".into(),
            token: "TOKEN".into(),
            expires: 1_000,
            proxy: String::new(),
        };
        keep(&folder, kept.clone()).unwrap();
        // Read back from disk, as after a restart.
        *KEPT_TOKEN.lock().unwrap() = None;
        assert_eq!(cached(&folder, "", 999), Some(kept));
        assert_eq!(cached(&folder, "socks5://127.0.0.1:1080", 999), None);
        assert_eq!(cached(&folder, "", 1_000), None);
        forget(&folder);
        assert_eq!(cached(&folder, "", 0), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
