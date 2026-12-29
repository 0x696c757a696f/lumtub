//! What Lumtub asks YouTube as, kept apart from the code so a change on
//! YouTube's side can be followed without an app release: the client the
//! quick start's `/player` request goes as (see quick.rs) and the clients
//! yt-dlp is asked to use first.
//!
//! The values built into this library are replaced by a signed
//! `streams.json` from the repository's `streams` release once it is newer.
//! CI writes that file from yt-dlp's own client table (streams.yml), checks
//! it plays, and signs it like the app's packages (see signing.rs). A file
//! taken while the app runs is used from the next request on.

use std::os::raw::c_char;
use std::path::Path;
use std::sync::{Arc, LazyLock, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::lists_update;
use lumtub_ffi::{give_json, text};
use lumtub_net::signing;

/// The name the file is signed under.
pub const NAME: &str = "streams.json";

/// The file a taken download is kept in, laid out like lists.signed.
pub const KEPT: &str = "streams.signed";

/// The version of the values built in: when they were last changed, in
/// seconds since 1970 (2026-11-28). A published file carries the time it
/// was made, so only a file made later replaces them.
pub const BUILT_VERSION: u64 = 1_795_824_000;

/// The largest file read; the real one is under 1 KiB.
pub const MAX_FILE: usize = 16 << 10;

/// The client the quick start asks as.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Client {
    /// YouTube's number for the client, sent as `X-YouTube-Client-Name`.
    pub id: u32,
    /// `context.client` as yt-dlp sends it: `clientName`, `clientVersion`,
    /// `userAgent` and the device fields. Only strings and numbers.
    pub context: Map<String, Value>,
}

impl Client {
    /// The value of [key] in [Client::context] when it is a string.
    fn field(&self, key: &str) -> &str {
        self.context.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn name(&self) -> &str {
        self.field("clientName")
    }

    pub fn version(&self) -> &str {
        self.field("clientVersion")
    }

    pub fn user_agent(&self) -> &str {
        self.field("userAgent")
    }
}

/// Everything the file holds.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u64,
    pub quick: Client,
    /// yt-dlp's `player_client` value asked first, such as `visionos`.
    pub yt_dlp_clients: String,
    /// The newest yt-dlp nightly (its tag, such as `2026.12.06.003813`)
    /// whose challenges the latest app release's own solver answered like
    /// Deno. Phones and tablets, which solve with that solver, update
    /// yt-dlp only up to it; absent, to the newest. Apps before it ignore
    /// the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yt_dlp_phone: Option<String>,
}

/// Whether [tag] reads as a yt-dlp release tag: dot-separated numbers.
fn is_tag(tag: &str) -> bool {
    tag.len() <= 32
        && tag.split('.').count() >= 3
        && tag
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

impl Config {
    /// Problems that make the file unusable, the first one found.
    fn check(&self) -> Result<(), String> {
        let quick = &self.quick;
        if quick.id == 0 || quick.id > 999 {
            return Err(format!("the client number {} is out of range", quick.id));
        }
        if quick.context.len() > 24 {
            return Err("the client has too many fields".into());
        }
        for (key, value) in &quick.context {
            let fine = match value {
                Value::String(s) => s.len() <= 512 && !s.chars().any(char::is_control),
                Value::Number(_) => true,
                _ => false,
            };
            if key.is_empty() || key.len() > 64 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(format!("the client field {key:?} has an unexpected name"));
            }
            if !fine {
                return Err(format!("the client field {key} has an unexpected value"));
            }
        }
        if quick.name().is_empty() || quick.version().is_empty() || quick.user_agent().is_empty() {
            return Err("the client lacks its name, version or User-Agent".into());
        }
        let clients = &self.yt_dlp_clients;
        if clients.is_empty()
            || clients.len() > 200
            || !clients
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_,-".contains(&b))
        {
            return Err(format!(
                "the yt-dlp clients {clients:?} are not a client list"
            ));
        }
        if let Some(tag) = &self.yt_dlp_phone
            && !is_tag(tag)
        {
            return Err(format!("the phone yt-dlp {tag:?} is not a release tag"));
        }
        Ok(())
    }
}

/// The values built into this library, as yt-dlp's `visionos` client had
/// them on 2026-11-28.
pub fn built_in() -> Config {
    let context = serde_json::json!({
        "clientName": "VISIONOS",
        "clientVersion": "1.02",
        "deviceMake": "Apple",
        "deviceModel": "RealityDevice17,1",
        "userAgent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
        "osName": "visionOS",
        "osVersion": "26.5.23O471"
    });
    let Value::Object(context) = context else {
        unreachable!("the literal above is an object");
    };
    Config {
        version: BUILT_VERSION,
        quick: Client { id: 101, context },
        yt_dlp_clients: "visionos".into(),
        yt_dlp_phone: None,
    }
}

static CURRENT: LazyLock<RwLock<Arc<Config>>> = LazyLock::new(|| RwLock::new(Arc::new(built_in())));

/// The values in use. O(1): a shared copy, so a file taken meanwhile does
/// not change a request half built.
pub fn current() -> Arc<Config> {
    Arc::clone(&CURRENT.read().expect("lock poisoned by a panic"))
}

fn use_config(config: Config) {
    *CURRENT.write().expect("lock poisoned by a panic") = Arc::new(config);
}

/// Reads [json] after checking [signature] against it with [keys].
fn read_signed(keys: &[u8], json: &[u8], signature: &[u8]) -> Result<Config, String> {
    if json.len() > MAX_FILE {
        return Err("it is too large".into());
    }
    if !signing::verify_with(keys, NAME, &lists_update::sha256(json), signature) {
        return Err("the signature does not match".into());
    }
    parse(json)
}

/// The values in [json], when they are usable. O(n) in its length.
pub fn parse(json: &[u8]) -> Result<Config, String> {
    if json.len() > MAX_FILE {
        return Err("it is too large".into());
    }
    let config: Config =
        serde_json::from_slice(json).map_err(|e| format!("it does not read: {e}"))?;
    config.check()?;
    Ok(config)
}

/// The verified download kept in [folder], if any.
fn stored(keys: &[u8], folder: &Path) -> Option<Config> {
    let kept = std::fs::read(folder.join(KEPT)).ok()?;
    let (json, signature) = lists_update::split(&kept)?;
    // A file kept by a version before the `.sig3` may carry a `.sig2`.
    if json.len() > MAX_FILE
        || !signing::verify_kept(keys, NAME, &lists_update::sha256(json), signature)
    {
        return None;
    }
    parse(json).ok()
}

/// The download kept in [folder] when it is newer than [in_use].
fn load_with(keys: &[u8], folder: &Path, in_use: u64) -> Option<Config> {
    stored(keys, folder).filter(|config| config.version > in_use)
}

/// Uses the download kept in [folder] when it is newer than the values in
/// use.
pub fn load(folder: &Path) {
    if let Some(config) = load_with(signing::PUBLIC_KEYS, folder, current().version) {
        use_config(config);
    }
}

/// Checks the downloaded [json] and [signature], keeps a newer one in
/// [folder] and uses it from the next request on.
pub fn take(json: &[u8], signature: &[u8], folder: &Path) -> Result<Taken, String> {
    let (taken, config) = take_with(
        signing::PUBLIC_KEYS,
        json,
        signature,
        folder,
        current().version,
    )?;
    if let Some(config) = config {
        use_config(config);
    }
    Ok(taken)
}

/// What taking a download did.
#[derive(Debug, PartialEq, Serialize)]
pub struct Taken {
    pub version: u64,
    /// False when the file is not newer than the values in use.
    pub newer: bool,
}

/// Checks the downloaded [json] and [signature] and, when newer than the
/// version [in_use], keeps both in [folder] (written beside the old file
/// first, then renamed over it) and answers the values to use.
fn take_with(
    keys: &[u8],
    json: &[u8],
    signature: &[u8],
    folder: &Path,
    in_use: u64,
) -> Result<(Taken, Option<Config>), String> {
    let config = read_signed(keys, json, signature)?;
    let taken = Taken {
        version: config.version,
        newer: config.version > in_use,
    };
    // The same file still replaces one kept with an older signature.
    let same = config.version == in_use && lists_update::kept_older(&folder.join(KEPT));
    if !taken.newer && !same {
        return Ok((taken, None));
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let temporary = folder.join(format!("{KEPT}.new"));
    std::fs::write(&temporary, lists_update::join(json, signature))
        .map_err(|e| format!("{KEPT}: {e}"))?;
    std::fs::rename(&temporary, folder.join(KEPT)).map_err(|e| format!("{KEPT}: {e}"))?;
    Ok((taken, Some(config)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InUse<'a> {
    version: u64,
    yt_dlp_clients: &'a str,
    client: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    yt_dlp_phone: Option<&'a str>,
}

fn in_use() -> *mut c_char {
    let config = current();
    give_json(&InUse {
        version: config.version,
        yt_dlp_clients: &config.yt_dlp_clients,
        client: config.quick.name(),
        yt_dlp_phone: config.yt_dlp_phone.as_deref(),
    })
}

/// Uses the download kept in a folder when newer, [json] being
/// `{"folder": "..."}` (an empty folder only reads). Answers `{version,
/// ytDlpClients, client}` of what is in use. Free it with
/// `lumtub_string_free`. `ytDlpPhone` is there too when the file sets it.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_streams_load(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        folder: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let ask = serde_json::from_str::<Ask>(unsafe { text(json, length) });
    if let Ok(ask) = ask
        && !ask.folder.is_empty()
    {
        load(Path::new(&ask.folder));
    }
    in_use()
}

/// Takes a downloaded `streams.json`, [json] being `{file, signature,
/// folder}` (paths). Answers [Taken] or `{"error": "..."}`. Free it with
/// `lumtub_string_free`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_streams_take(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        file: String,
        signature: String,
        folder: String,
    }
    #[derive(Serialize)]
    struct Failed {
        error: String,
    }
    let read = |path: &str, limit: usize| -> Result<Vec<u8>, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if bytes.len() > limit {
            return Err(format!("{path} is too large"));
        }
        Ok(bytes)
    };
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let answer = serde_json::from_str::<Ask>(unsafe { text(json, length) })
        .map_err(|e| e.to_string())
        .and_then(|ask| {
            let file = read(&ask.file, MAX_FILE)?;
            let signature = read(&ask.signature, signing::SIGNATURE_LENGTH * 2)?;
            take(&file, &signature, Path::new(&ask.folder))
        });
    match answer {
        Ok(taken) => give_json(&taken),
        Err(error) => give_json(&Failed { error }),
    }
}

/// Uses [config] without a signature, for the canary checking a file
/// before it is signed. Not reachable from Dart.
pub fn use_unsigned(json: &[u8]) -> Result<(), String> {
    use_config(parse(json)?);
    Ok(())
}

/// The file for yt-dlp's client [context] (`INNERTUBE_CONTEXT.client`),
/// number [id] and the `player_client` list [yt_dlp_clients], made at
/// [version]. Fails when it would not be taken.
pub fn make(
    context: Map<String, Value>,
    id: u32,
    yt_dlp_clients: &str,
    version: u64,
) -> Result<Config, String> {
    let config = Config {
        version,
        quick: Client { id, context },
        yt_dlp_clients: yt_dlp_clients.into(),
        yt_dlp_phone: None,
    };
    config.check()?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: lumtub_net::signing::Secret = [9; lumtub_net::signing::SECRET_LENGTH];

    fn signed(config: &Config) -> (Vec<u8>, Vec<u8>) {
        let json = serde_json::to_vec(config).unwrap();
        let signature = signing::sign(&SECRET, NAME, &lists_update::sha256(&json));
        (json, signature)
    }

    fn newer(version: u64, client_version: &str) -> Config {
        let mut config = built_in();
        config.version = version;
        config
            .quick
            .context
            .insert("clientVersion".into(), client_version.into());
        config
    }

    #[test]
    fn the_phone_yt_dlp_is_a_tag_and_optional() {
        let mut config = built_in();
        let plain = serde_json::to_string(&config).unwrap();
        assert!(!plain.contains("ytDlpPhone"));
        config.yt_dlp_phone = Some("2026.12.06.003813".into());
        let json = serde_json::to_vec(&config).unwrap();
        assert_eq!(
            parse(&json).unwrap().yt_dlp_phone.as_deref(),
            Some("2026.12.06.003813")
        );
        for bad in ["latest", "2026.12", "2026.12.06; rm", "2026..06.1", ""] {
            config.yt_dlp_phone = Some(bad.into());
            assert!(config.check().is_err(), "{bad}");
        }
        // A file from before the field reads as before.
        assert_eq!(parse(plain.as_bytes()).unwrap().yt_dlp_phone, None);
    }

    #[test]
    fn built_in_values_pass_their_own_check() {
        built_in().check().unwrap();
        assert_eq!(built_in().quick.name(), "VISIONOS");
    }

    #[test]
    fn takes_only_signed_newer_files_and_keeps_them() {
        let keys = signing::public_keys(&SECRET);
        let folder = std::env::temp_dir().join(format!("lumtub-streams-{}", std::process::id()));
        let folder = folder.as_path();
        let (json, signature) = signed(&newer(BUILT_VERSION + 10, "1.03"));
        let mut forged = json.clone();
        let at = forged.len() - 3;
        forged[at] ^= 1;
        assert!(take_with(&keys, &forged, &signature, folder, BUILT_VERSION).is_err());
        assert!(
            take_with(
                signing::PUBLIC_KEYS,
                &json,
                &signature,
                folder,
                BUILT_VERSION
            )
            .is_err()
        );
        let (taken, config) = take_with(&keys, &json, &signature, folder, BUILT_VERSION).unwrap();
        assert!(taken.newer);
        assert_eq!(config.unwrap().quick.version(), "1.03");
        // The same file again, and an older one, change nothing.
        let version = BUILT_VERSION + 10;
        assert!(
            !take_with(&keys, &json, &signature, folder, version)
                .unwrap()
                .0
                .newer
        );
        let (old, old_signature) = signed(&newer(BUILT_VERSION + 5, "1.01"));
        assert!(
            !take_with(&keys, &old, &old_signature, folder, version)
                .unwrap()
                .0
                .newer
        );
        let kept = load_with(&keys, folder, BUILT_VERSION).unwrap();
        assert_eq!(kept.quick.version(), "1.03");
        assert!(load_with(&keys, folder, version).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_kept_with_the_older_signature_counts_until_replaced() {
        let keys = signing::public_keys(&SECRET);
        let folder =
            std::env::temp_dir().join(format!("lumtub-streams-old-{}", std::process::id()));
        let folder = folder.as_path();
        std::fs::create_dir_all(folder).unwrap();
        let version = BUILT_VERSION + 10;
        let json = serde_json::to_vec(&newer(version, "1.03")).unwrap();
        let v2 = signing::sign_v2(&SECRET, NAME, &lists_update::sha256(&json));
        std::fs::write(folder.join(KEPT), lists_update::join(&json, &v2)).unwrap();
        assert_eq!(
            load_with(&keys, folder, BUILT_VERSION).unwrap().version,
            version
        );
        // A download needs the `.sig3`.
        assert!(take_with(&keys, &json, &v2, folder, version).is_err());
        // An older file does not replace it; the same one does.
        let (old, old_signature) = signed(&newer(BUILT_VERSION + 5, "1.01"));
        take_with(&keys, &old, &old_signature, folder, version).unwrap();
        assert!(lists_update::kept_older(&folder.join(KEPT)));
        let (_, signature) = signed(&newer(version, "1.03"));
        take_with(&keys, &json, &signature, folder, version).unwrap();
        assert!(!lists_update::kept_older(&folder.join(KEPT)));
        assert_eq!(
            load_with(&keys, folder, BUILT_VERSION).unwrap().version,
            version
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn refuses_values_that_would_break_requests() {
        let mut bad = built_in();
        bad.quick
            .context
            .insert("userAgent".into(), "a\r\nX-Evil: 1".into());
        assert!(bad.check().is_err());
        let mut bad = built_in();
        bad.yt_dlp_clients = "visionos;cookies=x".into();
        assert!(bad.check().is_err());
        let mut bad = built_in();
        bad.quick
            .context
            .insert("nested".into(), serde_json::json!({"a": 1}));
        assert!(bad.check().is_err());
        let mut bad = built_in();
        bad.quick.context.remove("clientVersion");
        assert!(bad.check().is_err());
    }
}
