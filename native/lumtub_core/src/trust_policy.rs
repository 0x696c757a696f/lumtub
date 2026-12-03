//! The signed trust policy: changes to what the app trusts that arrive
//! between releases. Lumtub's release workflow publishes
//! `lumtub-trust-policy.json`, signed like an update package (Ed25519,
//! ML-DSA-65 and SLH-DSA-SHAKE-256s, crate::signing), and the app takes a
//! policy only when all three signatures hold and its version is newer than the one it has.
//!
//! A policy can:
//! - add Google keys to the pins (Google moving to a key not yet in the
//!   app) and keep pins enforced past the built-in date, for as long as the
//!   policy has not expired, at most two years ahead;
//! - distrust keys: any chain holding one is refused, on every certificate
//!   list, the system's too; a distrust stays after the policy expires;
//! - carry a newer Certificate Transparency log list (crate::ct).
//!
//! It cannot trust anything new: there is no way to add a root or turn a
//! check off.

use crate::ct::Logs;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::{Arc, RwLock};

/// The file name the signature covers.
pub const NAME: &str = "lumtub-trust-policy.json";
/// The most a policy may be read: a log list and a few hundred keys.
pub const MAX_BYTES: usize = 2 << 20;
/// How far ahead a policy may keep pins enforced.
const PINS_AHEAD: u64 = 2 * 365 * 24 * 60 * 60;

#[derive(Deserialize)]
struct Document {
    /// Seconds since 1970 it was made; each policy's is larger.
    version: u64,
    /// Seconds since 1970 its additions stop counting.
    expires: u64,
    #[serde(default)]
    google_keys: Vec<String>,
    #[serde(default)]
    pins_until: Option<u64>,
    #[serde(default)]
    distrust: Vec<String>,
    #[serde(default)]
    ct_logs: Option<String>,
}

/// A policy taken.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Policy {
    pub version: u64,
    pub expires: u64,
    pub google_keys: Vec<[u8; 32]>,
    pub pins_until: Option<u64>,
    pub distrust: Vec<[u8; 32]>,
}

static TAKEN: RwLock<Option<Arc<Policy>>> = RwLock::new(None);

/// What [take] answers, as JSON for Dart.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Whether the policy is the one in force now (newly taken, or the same
    /// version as before).
    pub ok: bool,
    /// Whether it was newer than the one in force.
    pub newer: bool,
    pub version: u64,
    pub error: Option<String>,
}

fn key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn keys(list: &[String]) -> Result<Vec<[u8; 32]>, String> {
    if list.len() > 1000 {
        return Err("too many keys".into());
    }
    list.iter()
        .map(|k| key(k).ok_or_else(|| format!("not a SHA-256 key hash: {k}")))
        .collect()
}

/// Reads the policy [json] at [now] (seconds since 1970), signature
/// unchecked: the policy and the log list it carries.
pub fn read(json: &[u8], now: u64) -> Result<(Policy, Option<Logs>), String> {
    if json.len() > MAX_BYTES {
        return Err("the policy is too large".into());
    }
    let document: Document =
        serde_json::from_slice(json).map_err(|e| format!("the policy does not read: {e}"))?;
    let policy = Policy {
        version: document.version,
        expires: document.expires,
        google_keys: keys(&document.google_keys)?,
        pins_until: document
            .pins_until
            .map(|until| until.min(now.saturating_add(PINS_AHEAD))),
        distrust: keys(&document.distrust)?,
    };
    Ok((policy, document.ct_logs.map(|text| Logs::from_text(&text))))
}

/// Checks [json] against [signature] with the public keys [public], and
/// takes it when it is newer than the policy in force, at [now] (seconds
/// since 1970).
pub fn take_with(public: &[u8], json: &[u8], signature: &[u8], now: u64) -> Outcome {
    let refused = |error: String| Outcome {
        ok: false,
        newer: false,
        version: 0,
        error: Some(error),
    };
    if json.len() > MAX_BYTES {
        return refused("the policy is too large".into());
    }
    let sha256: String = Sha256::digest(json)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if !crate::signing::verify_with(public, NAME, &sha256, signature) {
        return refused("the signature does not hold".into());
    }
    let (policy, ct_logs) = match read(json, now) {
        Ok(read) => read,
        Err(e) => return refused(e),
    };
    // Compared and replaced under one lock, so a slower, older policy
    // cannot replace a newer one taken meanwhile.
    let mut taken = TAKEN.write().expect("lock poisoned by a panic");
    let current = taken.as_ref().map_or(0, |p| p.version);
    if policy.version < current {
        return refused(format!(
            "version {} is older than {current}",
            policy.version
        ));
    }
    if policy.version == current {
        return Outcome {
            ok: true,
            newer: false,
            version: current,
            error: None,
        };
    }
    if let Some(logs) = ct_logs.filter(|_| now < policy.expires) {
        crate::ct::use_newer(logs);
    }
    let version = policy.version;
    *taken = Some(Arc::new(policy));
    Outcome {
        ok: true,
        newer: true,
        version,
        error: None,
    }
}

/// The source a policy is built from (roots/trust-policy.json): what it
/// changes, without the times and the log list the build adds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    /// Days the additions count from the build.
    lifetime_days: u64,
    #[serde(default)]
    google_keys: Vec<String>,
    #[serde(default)]
    pins_until: Option<u64>,
    #[serde(default)]
    distrust: Vec<String>,
}

/// The policy to publish at [now], built from [source] (the contents of
/// roots/trust-policy.json) and the log list [ct_logs] (ct-logs.txt): read
/// back as the app reads it before it is given.
pub fn build(source: &str, ct_logs: &str, now: u64) -> Result<String, String> {
    let source: Source =
        serde_json::from_str(source).map_err(|e| format!("the source does not read: {e}"))?;
    if !(1..=365).contains(&source.lifetime_days) {
        return Err("lifetime_days must be 1 to 365".into());
    }
    let logs = Logs::from_text(ct_logs);
    if logs.logs.len() < 10 || !logs.live(now) {
        return Err("the log list is too short or too old".into());
    }
    let json = serde_json::json!({
        "version": now,
        "expires": now + source.lifetime_days * 24 * 60 * 60,
        "google_keys": source.google_keys,
        "pins_until": source.pins_until,
        "distrust": source.distrust,
        "ct_logs": ct_logs,
    })
    .to_string();
    let (policy, read_logs) = read(json.as_bytes(), now)?;
    if policy.version != now || read_logs.map(|l| l.logs.len()) != Some(logs.logs.len()) {
        return Err("the policy does not read back as built".into());
    }
    if let Some(until) = source.pins_until
        && policy.pins_until != Some(until)
    {
        return Err("pins_until is more than two years ahead".into());
    }
    Ok(json)
}

/// [take_with] the app's own update keys.
pub fn take(json: &[u8], signature: &[u8], now: u64) -> Outcome {
    take_with(crate::signing::PUBLIC_KEYS, json, signature, now)
}

/// The policy in force, if one was taken.
pub fn taken() -> Option<Arc<Policy>> {
    TAKEN.read().expect("lock poisoned by a panic").clone()
}

/// Google keys the policy adds at [now].
pub fn google_keys(now: u64) -> Vec<[u8; 32]> {
    match taken() {
        Some(policy) if now < policy.expires => policy.google_keys.clone(),
        _ => Vec::new(),
    }
}

/// Until when the policy keeps pins enforced, at [now].
pub fn pins_until(now: u64) -> Option<u64> {
    taken()
        .filter(|policy| now < policy.expires)
        .and_then(|policy| policy.pins_until)
}

/// Keys no chain may hold, expired policy or not.
pub fn distrusted() -> Vec<[u8; 32]> {
    taken().map(|p| p.distrust.clone()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn forget() {
    *TAKEN.write().expect("lock poisoned by a panic") = None;
}

/// Checks and takes the policy [json] signed by [signature] (both whole
/// files); answers JSON `{"ok", "newer", "version", "error"}`. Free it with
/// lumtub_string_free.
///
/// # Safety
/// [json] points to [json_len] readable bytes and [signature] to
/// [signature_len] readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_trust_policy(
    json: *const u8,
    json_len: usize,
    signature: *const u8,
    signature_len: usize,
) -> *mut std::os::raw::c_char {
    if json.is_null() || signature.is_null() || json_len > MAX_BYTES || signature_len > 1 << 16 {
        return crate::taste::give_json(&Outcome {
            ok: false,
            newer: false,
            version: 0,
            error: Some("no policy".into()),
        });
    }
    // SAFETY: `json` points to `json_len` readable bytes, per this
    // function's `# Safety`, and was checked not to be null.
    let json = unsafe { std::slice::from_raw_parts(json, json_len) };
    // SAFETY: `signature` points to `signature_len` readable bytes, per
    // this function's `# Safety`, and was checked not to be null.
    let signature = unsafe { std::slice::from_raw_parts(signature, signature_len) };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    crate::taste::give_json(&take(json, signature, now))
}

#[cfg(test)]
#[path = "trust_policy_tests.rs"]
mod tests;
