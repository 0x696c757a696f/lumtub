//! What translation keeps on disk: the API keys, encrypted, in
//! `<data>/translation-keys.bin` (lib/secure_store.dart `SecureJsonFile`),
//! and the translations already made, in `<cache>/translations.json` (list
//! titles in `title-translations.json`)
//! (lib/translation_cache.dart), the files the Flutter app writes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

// ---------------------------------------------------------------------
// Keys

/// A file of the app's data folder, which the Flutter app keeps in the same place.
pub(crate) fn data_file(name: &str) -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("data").join(name))
}

fn keys_file() -> Option<PathBuf> {
    data_file("translation-keys.bin")
}

/// The marker the sealed file starts with where the core's vault seals it.
#[cfg(not(windows))]
const VAULT_MAGIC: &[u8] = b"LTVH";

/// Windows DPAPI (`CryptProtectData`) for the signed-in user, with the same
/// entropy the Flutter app mixes in, so the file opens in both.
#[cfg(windows)]
mod protector {
    use windows_sys::Win32::Foundation::{HLOCAL, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    /// The app's earlier name; changing it would make saved keys unreadable.
    const ENTROPY: &[u8] = b"YTPlus account v1";

    fn run(data: &[u8], seal: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(data.len()).ok()?,
            pbData: data.as_ptr().cast_mut(),
        };
        let entropy = CRYPT_INTEGER_BLOB {
            cbData: ENTROPY.len() as u32,
            pbData: ENTROPY.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: the blobs point to buffers that live through the call; the
        // output Windows allocates is copied and freed below.
        let ok = unsafe {
            if seal {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    &entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    &entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            }
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        // SAFETY: Windows filled `output` with cbData bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        // SAFETY: `pbData` was allocated by Windows for this call.
        unsafe { LocalFree(output.pbData as HLOCAL) };
        Some(bytes)
    }

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        run(plain, true)
    }

    pub fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        run(sealed, false)
    }
}

/// The core's vault (`lumtub_vault_seal`): AES-256-GCM under a key the
/// system keyring keeps, as `LTVH` and the sealed bytes in hex.
#[cfg(not(windows))]
mod protector {
    use super::VAULT_MAGIC;
    use lumtub_platform::vault;

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        let sealed = vault::Sealer::new(false, "Lumtub")?.seal(plain)?;
        let mut out = VAULT_MAGIC.to_vec();
        out.extend(sealed.iter().flat_map(|b| format!("{b:02x}").into_bytes()));
        Some(out)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        let hex = data.strip_prefix(VAULT_MAGIC)?;
        if hex.len() % 2 != 0 {
            return None;
        }
        let sealed = hex
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        let (plain, _) = vault::open(&sealed, "Lumtub").ok()?;
        Some(plain.to_vec())
    }
}

/// The saved keys by name, read once; none while the file is missing or
/// cannot be decrypted, for example after it was copied from another
/// Windows account.
static KEYS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// The JSON object a sealed file (`SecureJsonFile`) holds; none while the
/// file is missing or cannot be decrypted.
pub(crate) fn read_sealed(file: &Path) -> Option<Map<String, Value>> {
    let plain = protector::unprotect(&std::fs::read(file).ok()?)?;
    match serde_json::from_slice::<Value>(&plain).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// Seals [plain] into [file], readable by this user alone.
pub(crate) fn write_sealed(file: &Path, plain: &[u8]) -> Result<(), String> {
    let sealed = protector::protect(plain).ok_or("could not encrypt")?;
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    lumtub_platform::vault::write_private(file, &sealed).map_err(|e| e.to_string())
}

fn read_keys(file: &Path) -> HashMap<String, String> {
    read_sealed(file)
        .into_iter()
        .flatten()
        .filter_map(|(name, key)| Some((name, key.as_str()?.to_owned())))
        .collect()
}

/// The keys as saved, for `name`s as `Translate.save_key` takes them.
pub(crate) fn keys() -> HashMap<String, String> {
    let mut guard = KEYS.lock().expect("lock poisoned by a panic");
    guard
        .get_or_insert_with(|| keys_file().map_or_else(HashMap::new, |file| read_keys(&file)))
        .clone()
}

/// Saves `keys` encrypted; an empty map removes the file. The keys stay in
/// use for this run when the file cannot be written.
pub(crate) fn save_keys(keys: HashMap<String, String>) -> Result<(), String> {
    *KEYS.lock().expect("lock poisoned by a panic") = Some(keys.clone());
    let failed = || {
        crate::youtube::message(
            "The key could not be saved; it works until Lumtub closes.",
            &[],
        )
    };
    let file = keys_file().ok_or_else(failed)?;
    if keys.is_empty() {
        return match std::fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => {
                crate::app_error!("Could not save the translation key: {e}");
                Err(failed())
            }
        };
    }
    let sorted: BTreeMap<_, _> = keys.iter().collect();
    let plain = serde_json::to_vec(&sorted).map_err(|_| failed())?;
    write_sealed(&file, &plain).map_err(|e| {
        crate::app_error!("Could not save the translation key: {e}");
        failed()
    })
}

// ---------------------------------------------------------------------
// The cache of translations

/// How many translations are kept, and for how long.
pub(crate) const MAX_ENTRIES: usize = 3000;
pub(crate) const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Translations kept on this computer for a week, so the same comment, title
/// or subtitle line is not sent again. Insertion order is recency: a hit
/// moves the entry to the end.
pub(crate) struct Cache {
    entries: HashMap<String, (String, i64, u64)>,
    by_use: BTreeMap<u64, String>,
    tick: u64,
    max_entries: usize,
    max_age_ms: i64,
    /// Made in incognito mode: used, never written.
    private: HashSet<String>,
    /// Off in incognito mode (lib/translation_cache.dart `persist`).
    persist: bool,
}

impl Cache {
    pub fn new(max_entries: usize, max_age: Duration) -> Cache {
        Cache {
            entries: HashMap::new(),
            by_use: BTreeMap::new(),
            tick: 0,
            max_entries,
            max_age_ms: i64::try_from(max_age.as_millis()).unwrap_or(i64::MAX),
            private: HashSet::new(),
            persist: true,
        }
    }

    pub fn key_of(scope: &str, target: &str, text: &str) -> String {
        format!("{scope}\0{target}\0{text}")
    }

    fn touch(&mut self, key: &str, value: String, at: i64) {
        if let Some((_, _, old)) = self.entries.remove(key) {
            self.by_use.remove(&old);
        }
        self.tick += 1;
        self.by_use.insert(self.tick, key.to_owned());
        self.entries.insert(key.to_owned(), (value, at, self.tick));
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The translation kept for `key` as of `now` (milliseconds since the
    /// epoch); one older than the age limit is dropped instead.
    pub fn get(&mut self, key: &str, now: i64) -> Option<String> {
        let (value, at, tick) = self.entries.remove(key)?;
        self.by_use.remove(&tick);
        if now.saturating_sub(at) > self.max_age_ms {
            self.private.remove(key);
            return None;
        }
        self.touch(key, value.clone(), at);
        Some(value)
    }

    pub fn put(&mut self, key: &str, value: String, now: i64) {
        if self.persist {
            self.private.remove(key);
        } else {
            self.private.insert(key.to_owned());
        }
        self.touch(key, value, now);
        self.trim();
    }

    fn trim(&mut self) {
        while self.entries.len() > self.max_entries {
            let Some((_, oldest)) = self.by_use.pop_first() else {
                break;
            };
            self.entries.remove(&oldest);
            self.private.remove(&oldest);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.by_use.clear();
        self.private.clear();
    }

    /// Adds what a saved file holds that is not too old and not already
    /// here; a damaged file only costs the translations it held.
    pub fn load(&mut self, bytes: &[u8], now: i64) {
        let Ok(Value::Object(data)) = serde_json::from_slice::<Value>(bytes) else {
            return;
        };
        let oldest = now.saturating_sub(self.max_age_ms);
        // Oldest first, so recency is kept.
        let mut found: Vec<(i64, String, String)> = data
            .into_iter()
            .filter_map(|(key, value)| {
                let pair = value.as_array().filter(|p| p.len() == 2)?;
                let at = pair[1].as_i64()?;
                (at >= oldest).then(|| Some((at, key, pair[0].as_str()?.to_owned())))?
            })
            .collect();
        found.sort_by_key(|(at, _, _)| *at);
        for (at, key, value) in found {
            if !self.entries.contains_key(&key) {
                self.touch(&key, value, at);
            }
        }
        self.trim();
    }

    /// The file's JSON: each key to its translation and when it was made.
    pub fn to_json(&self) -> String {
        let mut ordered: Vec<_> = self
            .entries
            .iter()
            .filter(|(key, _)| !self.private.contains(*key))
            .collect();
        ordered.sort_by_key(|(_, (_, _, tick))| *tick);
        let map: Map<String, Value> = ordered
            .into_iter()
            .map(|(key, (value, at, _))| {
                (
                    key.clone(),
                    Value::Array(vec![value.clone().into(), (*at).into()]),
                )
            })
            .collect();
        Value::Object(map).to_string()
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// What a kept translation is of: list titles have a cache of their own, so
/// they do not push subtitles and comments out (`_titleCache`).
#[derive(Clone, Copy)]
enum Kind {
    Lines = 0,
    Titles = 1,
}

const KINDS: [Kind; 2] = [Kind::Lines, Kind::Titles];
const MAX_TITLES: usize = 6000;

fn cache_file(kind: Kind) -> Option<PathBuf> {
    let name = match kind {
        Kind::Lines => "translations.json",
        Kind::Titles => "title-translations.json",
    };
    Some(crate::ytdlp::app_root()?.join("cache").join(name))
}

struct Shared {
    cache: Cache,
    loaded: bool,
}

static SHARED: [Mutex<Option<Shared>>; 2] = [Mutex::new(None), Mutex::new(None)];
static SAVE_PENDING: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

fn shared<T>(kind: Kind, f: impl FnOnce(&mut Shared) -> T) -> T {
    let mut guard = SHARED[kind as usize]
        .lock()
        .expect("lock poisoned by a panic");
    let shared = guard.get_or_insert_with(|| Shared {
        cache: Cache::new(
            match kind {
                Kind::Lines => MAX_ENTRIES,
                Kind::Titles => MAX_TITLES,
            },
            MAX_AGE,
        ),
        loaded: false,
    });
    if !shared.loaded {
        shared.loaded = true;
        if let Some(bytes) = cache_file(kind).and_then(|file| std::fs::read(file).ok()) {
            shared.cache.load(&bytes, now_ms());
        }
    }
    f(shared)
}

fn get(kind: Kind, scope: &str, target: &str, text: &str) -> Option<String> {
    let key = Cache::key_of(scope, target, text);
    shared(kind, |s| s.cache.get(&key, now_ms()))
}

/// Keeps `translation`, and writes the file a few seconds later.
fn put(kind: Kind, scope: &str, target: &str, text: &str, translation: &str) {
    let key = Cache::key_of(scope, target, text);
    let persist = shared(kind, |s| {
        s.cache.put(&key, translation.to_owned(), now_ms());
        s.cache.persist
    });
    if persist && !SAVE_PENDING[kind as usize].swap(true, Ordering::AcqRel) {
        lumtub_net::http::runtime().spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            SAVE_PENDING[kind as usize].store(false, Ordering::Release);
            save(kind);
        });
    }
}

/// The translation kept for `text` in `target` under `scope`.
pub(crate) fn cached(scope: &str, target: &str, text: &str) -> Option<String> {
    get(Kind::Lines, scope, target, text)
}

/// Keeps `translation` of a subtitle line, comment or the like.
pub(crate) fn keep(scope: &str, target: &str, text: &str, translation: &str) {
    put(Kind::Lines, scope, target, text, translation);
}

/// [cached] for a title shown in a list.
pub(crate) fn cached_title(scope: &str, target: &str, text: &str) -> Option<String> {
    get(Kind::Titles, scope, target, text)
}

/// [keep] for a title shown in a list.
pub(crate) fn keep_title(scope: &str, target: &str, text: &str, translation: &str) {
    put(Kind::Titles, scope, target, text, translation);
}

/// Writes a cache by way of a temporary file; the cache is only a saving,
/// so a failure costs nothing but translating again.
fn save(kind: Kind) {
    let Some(file) = cache_file(kind) else { return };
    // The write happens under the lock, so a clear cannot be followed by a
    // save of what it cleared.
    shared(kind, |s| {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let temporary = file.with_extension("json.tmp");
        if std::fs::write(&temporary, s.cache.to_json()).is_ok()
            && std::fs::rename(&temporary, &file).is_err()
        {
            let _ = std::fs::remove_file(&temporary);
        }
    });
}

/// Whether translations made from now on are written to the file; not in
/// incognito mode.
pub(crate) fn set_persist(on: bool) {
    for kind in KINDS {
        shared(kind, |s| s.cache.persist = on);
    }
}

/// Forgets every translation and deletes the files.
pub(crate) fn clear() {
    for kind in KINDS {
        shared(kind, |s| {
            s.cache.clear();
            if let Some(file) = cache_file(kind) {
                for path in [file.with_extension("json.tmp"), file] {
                    let _ = std::fs::remove_file(path);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;

    #[test]
    fn a_hit_is_kept_and_an_old_entry_is_not() {
        let mut cache = Cache::new(10, MAX_AGE);
        let key = Cache::key_of("scope", "zh-CN", "hello");
        cache.put(&key, "你好".into(), 0);
        assert_eq!(cache.get(&key, 6 * DAY).as_deref(), Some("你好"));
        assert_eq!(cache.get(&key, 8 * DAY), None);
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.get("missing", 0), None);
    }

    #[test]
    fn a_private_translation_is_used_but_not_written() {
        let mut cache = Cache::new(10, MAX_AGE);
        cache.put("seen", "A".into(), 0);
        cache.persist = false;
        cache.put("private", "B".into(), 0);
        assert_eq!(cache.get("private", 1).as_deref(), Some("B"));
        assert!(!cache.to_json().contains("private"));
        cache.persist = true;
        assert!(cache.to_json().contains("seen"));
        assert!(!cache.to_json().contains("private"));
        cache.put("private", "B".into(), 2);
        assert!(cache.to_json().contains("private"));
    }

    #[test]
    fn the_least_recently_used_entries_go_first() {
        let mut cache = Cache::new(3, MAX_AGE);
        for (i, text) in ["a", "b", "c"].into_iter().enumerate() {
            cache.put(text, text.to_uppercase(), i as i64);
        }
        assert_eq!(cache.get("a", 10).as_deref(), Some("A"));
        cache.put("d", "D".into(), 11);
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.get("b", 12), None);
        assert!(cache.get("a", 12).is_some());
        assert!(cache.get("c", 12).is_some());
        assert!(cache.get("d", 12).is_some());
    }

    #[test]
    fn the_file_round_trips_and_drops_what_is_stale_or_broken() {
        let mut cache = Cache::new(10, MAX_AGE);
        cache.put("x", "one".into(), 9 * DAY);
        cache.put("y", "two".into(), 10 * DAY);
        let json = cache.to_json();
        let mut other = Cache::new(10, MAX_AGE);
        other.load(json.as_bytes(), 10 * DAY);
        assert_eq!(other.get("x", 10 * DAY).as_deref(), Some("one"));
        assert_eq!(other.get("y", 10 * DAY).as_deref(), Some("two"));
        let mut late = Cache::new(10, MAX_AGE);
        late.load(json.as_bytes(), 16 * DAY + DAY / 2);
        assert_eq!(late.len(), 1);
        let mut broken = Cache::new(10, MAX_AGE);
        broken.load(b"not json", 0);
        broken.load(br#"{"a": ["x"], "b": [1, 2], "c": ["ok", 5]}"#, 5);
        assert_eq!(broken.len(), 1);
        assert_eq!(broken.get("c", 5).as_deref(), Some("ok"));
        let mut small = Cache::new(1, MAX_AGE);
        small.load(json.as_bytes(), 10 * DAY);
        assert_eq!(small.len(), 1);
        assert!(small.get("y", 10 * DAY).is_some());
    }

    #[test]
    fn a_file_the_flutter_app_wrote_is_read() {
        let key = Cache::key_of("[\"google\"]", "zh-CN", "hi");
        let text = serde_json::json!({ key.clone(): ["你好", 1_700_000_000_000_i64] }).to_string();
        assert!(text.contains("\\u0000"));
        let mut cache = Cache::new(MAX_ENTRIES, MAX_AGE);
        cache.load(text.as_bytes(), 1_700_000_000_000);
        assert_eq!(cache.get(&key, 1_700_000_000_001).as_deref(), Some("你好"));
    }

    #[test]
    fn the_size_and_age_match_the_app() {
        assert_eq!(MAX_ENTRIES, 3000);
        assert_eq!(MAX_AGE, Duration::from_secs(7 * 86_400));
    }

    #[cfg(not(windows))]
    #[test]
    fn sealed_keys_come_back() {
        // Where no keyring is set up the vault still seals for the file.
        let Some(sealed) = protector::protect(b"{\"a\":\"b\"}") else {
            return;
        };
        assert!(sealed.starts_with(b"LTVH"));
        assert_eq!(
            protector::unprotect(&sealed).as_deref(),
            Some(&b"{\"a\":\"b\"}"[..])
        );
        assert_eq!(protector::unprotect(b"nope"), None);
    }
}
