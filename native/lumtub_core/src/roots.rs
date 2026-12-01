//! Which certificate authorities the core's HTTPS trusts: Mozilla's list
//! (the one Firefox ships, the default), Google's (the Chrome Root Store),
//! or the system's store. With a list of its own, a root certificate
//! someone added to the system is not trusted, and neither is the root a
//! proxy or security tool that inspects HTTPS installs; the system's store
//! is for networks that need that.
//!
//! 限制 CA 信任范围 (crate::pins::Restrict) takes the roots of restricted
//! jurisdictions out of the list as well.

use crate::pins::Restrict;
use rustls::RootCertStore;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, TrustAnchor};
use serde::Deserialize;
use std::sync::{Arc, LazyLock};

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Roots {
    System,
    #[default]
    Mozilla,
    Google,
}

/// The Chrome Root Store, refreshed with the lockfiles (roots/update-chrome.sh).
const CHROME: &[u8] = include_bytes!("../roots/chrome.pem");

fn store(certs: impl IntoIterator<Item = CertificateDer<'static>>) -> Arc<RootCertStore> {
    let mut store = RootCertStore::empty();
    store.add_parsable_certificates(certs);
    Arc::new(store)
}

static MOZILLA: LazyLock<Arc<RootCertStore>> =
    LazyLock::new(|| store(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().cloned()));
static GOOGLE: LazyLock<Arc<RootCertStore>> =
    LazyLock::new(|| store(CertificateDer::pem_slice_iter(CHROME).flatten()));

/// Android's own authorities, which every app trusts: one PEM file each in
/// /system/etc/security/cacerts (and the APEX copy that replaces it from
/// Android 14). Mozilla's list when neither can be read.
#[cfg(target_os = "android")]
static ANDROID: LazyLock<Arc<RootCertStore>> = LazyLock::new(|| {
    let certs = android_certs();
    if certs.is_empty() {
        return MOZILLA.clone();
    }
    store(certs)
});

#[cfg(target_os = "android")]
fn android_certs() -> Vec<CertificateDer<'static>> {
    let mut certs = Vec::new();
    for folder in [
        "/apex/com.android.conscrypt/cacerts",
        "/system/etc/security/cacerts",
    ] {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(bytes) = std::fs::read(entry.path()) {
                certs.extend(CertificateDer::pem_slice_iter(&bytes).flatten());
            }
        }
        if !certs.is_empty() {
            break;
        }
    }
    certs
}

/// Whether Android's own certificate check has the app's context
/// (tls::Java_io_github_lumtub_lumtub_MainActivity_initTls).
#[cfg(target_os = "android")]
static ANDROID_VERIFIER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "android")]
pub(crate) fn android_verifier_ready() {
    ANDROID_VERIFIER.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Every root of Mozilla's and Google's lists.
pub(crate) fn every_anchor() -> impl Iterator<Item = &'static TrustAnchor<'static>> {
    let mozilla: &'static RootCertStore = &MOZILLA;
    let google: &'static RootCertStore = &GOOGLE;
    mozilla.roots.iter().chain(google.roots.iter())
}

/// The system's roots (where they can be read) and every root of
/// Mozilla's and Google's lists, read once.
pub(crate) fn system_and_known() -> Arc<RootCertStore> {
    static ALL: LazyLock<Arc<RootCertStore>> = LazyLock::new(|| {
        let mut store = RootCertStore::empty();
        store.add_parsable_certificates(system().unwrap_or_default());
        store.roots.extend(every_anchor().cloned());
        Arc::new(store)
    });
    ALL.clone()
}

/// Whether [restrict] leaves [anchor] out.
fn restricted(anchor: &TrustAnchor<'_>, restrict: Restrict) -> bool {
    if restrict.is_off() {
        return false;
    }
    crate::pins::country(anchor.subject.as_ref()).is_some_and(|c| restrict.has(&c))
        || restrict.keys().contains(&crate::pins::anchor_key(anchor))
}

/// The authorities [roots] names less those [restrict] leaves out; none
/// for the system's own check (rustls-platform-verifier). On Android,
/// before that check is ready, the system's store files.
pub(crate) fn list(roots: Roots, restrict: Restrict) -> Option<Arc<RootCertStore>> {
    let all = full(roots)?;
    if restrict.is_off() {
        return Some(all);
    }
    let mut store = RootCertStore::empty();
    store.roots = all
        .roots
        .iter()
        .filter(|a| !restricted(a, restrict))
        .cloned()
        .collect();
    Some(Arc::new(store))
}

fn full(roots: Roots) -> Option<Arc<RootCertStore>> {
    match roots {
        #[cfg(target_os = "android")]
        Roots::System if !ANDROID_VERIFIER.load(std::sync::atomic::Ordering::SeqCst) => {
            Some(ANDROID.clone())
        }
        Roots::System => None,
        Roots::Mozilla => Some(MOZILLA.clone()),
        Roots::Google => Some(GOOGLE.clone()),
    }
}

/// The authorities [roots] names, less those [restrict] leaves out, as
/// PEM text for programs with a TLS of their own (yt-dlp, dart:io). For
/// the system, the certificates in its store, read now; none where they
/// cannot be read (iOS keeps them to itself).
pub fn pem(roots: Roots, restrict: Restrict) -> Option<String> {
    let mut certs: Vec<CertificateDer<'static>> = match roots {
        Roots::Mozilla => webpki_root_certs::TLS_SERVER_ROOT_CERTS.to_vec(),
        Roots::Google => CertificateDer::pem_slice_iter(CHROME).flatten().collect(),
        Roots::System => system()?,
    };
    let distrust = crate::trust_policy::distrusted();
    if !restrict.is_off() || !distrust.is_empty() {
        certs.retain(|cert| {
            webpki::anchor_from_trusted_cert(cert).is_ok_and(|a| {
                !restricted(&a, restrict) && !distrust.contains(&crate::pins::anchor_key(&a))
            })
        });
    }
    if certs.is_empty() {
        return None;
    }
    Some(to_pem(&certs))
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn system() -> Option<Vec<CertificateDer<'static>>> {
    Some(rustls_native_certs::load_native_certs().certs)
}

#[cfg(target_os = "android")]
fn system() -> Option<Vec<CertificateDer<'static>>> {
    Some(android_certs())
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "linux",
    target_os = "android"
)))]
fn system() -> Option<Vec<CertificateDer<'static>>> {
    None
}

/// The roots of Mozilla's and Google's lists that hold one of Google's
/// pinned keys, as PEM text: for a TLS that can only be told which roots to
/// trust (dart:io), talking to Google's hosts. None once the pins expired.
pub fn pinned_pem() -> Option<String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let pins = crate::pins::google(now);
    let distrust = crate::trust_policy::distrusted();
    if now >= pins.until {
        return None;
    }
    let mut certs: Vec<CertificateDer<'static>> = Vec::new();
    for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .cloned()
        .chain(CertificateDer::pem_slice_iter(CHROME).flatten())
    {
        let pinned = webpki::anchor_from_trusted_cert(&cert)
            .map(|a| crate::pins::anchor_key(&a))
            .is_ok_and(|key| pins.keys.contains(&key) && !distrust.contains(&key));
        if pinned && !certs.contains(&cert) {
            certs.push(cert);
        }
    }
    (!certs.is_empty()).then(|| to_pem(&certs))
}

fn to_pem(certs: &[CertificateDer<'_>]) -> String {
    let mut text = String::new();
    for cert in certs {
        text.push_str("-----BEGIN CERTIFICATE-----\n");
        let encoded = base64(cert.as_ref());
        for line in encoded.as_bytes().chunks(64) {
            text.push_str(std::str::from_utf8(line).unwrap_or_default());
            text.push('\n');
        }
        text.push_str("-----END CERTIFICATE-----\n");
    }
    text
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// [pem] for the list named in [name] (`system`, `mozilla`, `google`),
/// followed by `:` and the restricted countries (`google:CN,HK`) for 限制
/// CA 信任范围; null when there is none. Free it with lumtub_string_free.
///
/// # Safety
/// [name] points to [len] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_roots_pem(
    name: *const u8,
    len: usize,
) -> *mut std::os::raw::c_char {
    // SAFETY: `name` points to `len` readable bytes, per this function's `# Safety`.
    let name = unsafe { crate::taste::text(name, len) };
    if name == "pinned" {
        return pinned_pem().map_or(std::ptr::null_mut(), crate::taste::give);
    }
    let (roots, countries) = name.split_once(':').unwrap_or((name, ""));
    let countries: Vec<&str> = countries.split(',').collect();
    let restrict = Restrict::new(&countries);
    match serde_json::from_value::<Roots>(serde_json::Value::String(roots.to_string()))
        .ok()
        .and_then(|roots| pem(roots, restrict))
    {
        Some(text) => crate::taste::give(text),
        None => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn reads_both_lists() {
        assert!(MOZILLA.len() > 100, "{}", MOZILLA.len());
        assert!(GOOGLE.len() > 50, "{}", GOOGLE.len());
        assert_eq!(
            GOOGLE.len(),
            String::from_utf8_lossy(CHROME)
                .matches("BEGIN CERTIFICATE")
                .count()
        );
    }

    #[test]
    fn chrome_certificates_match_their_hashes() {
        let text = String::from_utf8_lossy(CHROME);
        let hashes: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("# "))
            .filter(|h| h.len() == 64)
            .collect();
        let certs: Vec<CertificateDer> = CertificateDer::pem_slice_iter(CHROME).flatten().collect();
        assert_eq!(hashes.len(), certs.len());
        for (hash, cert) in hashes.iter().zip(&certs) {
            let digest: String = Sha256::digest(cert.as_ref())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(&digest, hash);
        }
    }

    #[test]
    fn writes_each_list_as_pem() {
        for roots in [Roots::Mozilla, Roots::Google] {
            let text = pem(roots, Restrict::OFF).unwrap();
            let back: Vec<CertificateDer> = CertificateDer::pem_slice_iter(text.as_bytes())
                .flatten()
                .collect();
            let list = list(roots, Restrict::OFF).unwrap();
            assert_eq!(back.len(), list.len(), "{roots:?}");
        }
        let text = pem(Roots::Mozilla, Restrict::OFF).unwrap();
        let back: Vec<CertificateDer> = CertificateDer::pem_slice_iter(text.as_bytes())
            .flatten()
            .collect();
        assert_eq!(back, webpki_root_certs::TLS_SERVER_ROOT_CERTS.to_vec());
        for (bytes, encoded) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes), encoded);
        }
    }

    #[test]
    fn restricting_leaves_out_the_roots_of_those_countries() {
        let all = list(Roots::Mozilla, Restrict::OFF).unwrap();
        let china = Restrict::new(&["CN", "HK", "MO"]);
        let wider = Restrict::new(&["CN", "HK", "MO", "TR", "TN"]);
        let core = list(Roots::Mozilla, china).unwrap();
        let extended = list(Roots::Mozilla, wider).unwrap();
        assert!(all.len() - core.len() >= 13, "{} {}", all.len(), core.len());
        assert!(extended.len() < core.len());
        for anchor in &extended.roots {
            let country = crate::pins::country(anchor.subject.as_ref());
            assert!(
                !country.is_some_and(|c| wider.has(&c)),
                "{:?}",
                anchor.subject
            );
        }
        let text = pem(Roots::Google, china).unwrap();
        let back = CertificateDer::pem_slice_iter(text.as_bytes()).count();
        assert_eq!(back, list(Roots::Google, china).unwrap().len());
        assert!(back < GOOGLE.len());
    }

    #[test]
    fn the_pinned_roots_are_googles() {
        let text = pinned_pem().unwrap();
        let certs: Vec<CertificateDer> = CertificateDer::pem_slice_iter(text.as_bytes())
            .flatten()
            .collect();
        // GTS Root R1, GTS Root R4 and GlobalSign's ECC R4, in both lists.
        assert_eq!(certs.len(), 3, "{text}");
        for cert in &certs {
            let anchor = webpki::anchor_from_trusted_cert(cert).unwrap();
            let subject = anchor.subject.as_ref();
            let named = |name: &[u8]| subject.windows(name.len()).any(|w| w == name);
            assert!(named(b"GTS Root R") || named(b"GlobalSign"), "{subject:?}");
        }
    }

    #[test]
    fn reads_the_setting() {
        for (json, roots) in [
            (r#""system""#, Roots::System),
            (r#""mozilla""#, Roots::Mozilla),
            (r#""google""#, Roots::Google),
        ] {
            assert_eq!(serde_json::from_str::<Roots>(json).unwrap(), roots);
        }
    }
}
