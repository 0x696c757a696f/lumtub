//! Signatures on Lumtub's own update packages and on the files the app takes
//! from its own releases (block lists, stream settings, packs, the trust
//! policy). Each is signed three times, with Ed448 (RFC 8032), ML-DSA-65
//! (FIPS 204) and SLH-DSA-SHAKE-256s (FIPS 205), and is taken only when all
//! three hold. The three rest on unrelated problems (an elliptic curve, a
//! structured lattice, a hash function), so a forged file needs all three
//! broken; a break of lattices alone, or of curves by a quantum computer or
//! a new classical attack on 256-bit curves, is not enough.
//! Every signature covers the file's name and SHA-256, so a package cannot
//! pass as one for another architecture.
//!
//! The three signatures go in one file, published as `.sig` (and, the same
//! bytes, as `.sig3` for 0.2.79, which reads only that name); below, `.sig3`
//! names this format. Ed448 took the place of Ed25519 after the December
//! 2026 NSA/CISA advisory against 256-bit curves and EdDSA on them. Older
//! formats were the `.sig2` (Ed25519, ML-DSA-65, SLH-DSA-SHAKE-256s) and the
//! first `.sig` (Ed25519, ML-DSA-65); this version downloads only the
//! current format, and reads an older one only on files it kept from before.
//!
//! The release workflows sign with the private seeds in two secrets (see the
//! `lumtub-sign` binary); the public keys ship in the core. The Ed448 key
//! needs no secret of its own: it is derived from the SLH-DSA private seeds
//! with HKDF-SHA-512.

use ed25519_dalek::Signer as _;
use ml_dsa::{EncodedVerifyingKey, ExpandedSigningKey, MlDsa65, Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use slh_dsa::Shake256s;
use std::os::raw::c_char;

use crate::taste::{give_json, text};

/// The context string of ML-DSA and SLH-DSA; for Ed25519 the message's first
/// line does the same, keeping these signatures apart from anything else
/// the keys sign.
const CONTEXT: &[u8] = b"lumtub update";
const ED25519_LENGTH: usize = 64;
const ED448_LENGTH: usize = 114;
/// An ML-DSA-65 signature's length.
const ML_DSA_LENGTH: usize = 3309;
/// An SLH-DSA-SHAKE-256s signature's length.
const SLH_DSA_LENGTH: usize = 29792;
/// A `.sig` file: the Ed25519 signature, then the ML-DSA-65 one.
pub const SIGNATURE_V1_LENGTH: usize = ED25519_LENGTH + ML_DSA_LENGTH;
/// A `.sig2` file: the `.sig` signatures, then the SLH-DSA-SHAKE-256s one.
pub const SIGNATURE_V2_LENGTH: usize = SIGNATURE_V1_LENGTH + SLH_DSA_LENGTH;
/// A `.sig3` file: the Ed448 signature, then the ML-DSA-65 and
/// SLH-DSA-SHAKE-256s ones (the same as in the `.sig2`).
pub const SIGNATURE_LENGTH: usize = ED448_LENGTH + ML_DSA_LENGTH + SLH_DSA_LENGTH;
const ED25519_KEY_LENGTH: usize = 32;
const ED448_KEY_LENGTH: usize = 57;
const ML_DSA_KEY_LENGTH: usize = 1952;
const SLH_DSA_KEY_LENGTH: usize = 64;
const V1_KEYS_LENGTH: usize = ED25519_KEY_LENGTH + ML_DSA_KEY_LENGTH;
const V2_KEYS_LENGTH: usize = V1_KEYS_LENGTH + SLH_DSA_KEY_LENGTH;
/// The public keys: Ed25519 (32 bytes), ML-DSA-65 (1952 bytes),
/// SLH-DSA-SHAKE-256s (64 bytes), then Ed448 (57 bytes).
pub const KEYS_LENGTH: usize = V2_KEYS_LENGTH + ED448_KEY_LENGTH;
/// What the Ed448 secret key is derived for, as HKDF's info.
const ED448_INFO: &[u8] = b"lumtub update ed448 v1";
pub const PUBLIC_KEYS: &[u8] = include_bytes!("../keys/update.pub");
/// The private seeds: Ed25519 (32 bytes), ML-DSA-65 (32 bytes), then the
/// three SLH-DSA-SHAKE-256s seeds SK.seed, SK.prf and PK.seed (32 bytes each).
pub const SECRET_LENGTH: usize = 64 + 96;

pub type Secret = [u8; SECRET_LENGTH];

/// What every scheme signs for the package [name] with SHA-256 [sha256].
pub fn message(name: &str, sha256: &str) -> Vec<u8> {
    format!("lumtub update v1\n{name}\n{}", sha256.to_ascii_lowercase()).into_bytes()
}

struct Seeds<'a> {
    ed: &'a [u8; 32],
    ml: &'a [u8; 32],
    slh: &'a [u8],
}

fn split(secret: &Secret) -> Seeds<'_> {
    let (ed, rest) = secret.split_at(32);
    let (ml, slh) = rest.split_at(32);
    Seeds {
        ed: ed.try_into().expect("32 bytes"),
        ml: ml.try_into().expect("32 bytes"),
        slh,
    }
}

fn ml_dsa_key(seed: &[u8; 32]) -> ExpandedSigningKey<MlDsa65> {
    ExpandedSigningKey::from_seed(&(*seed).into())
}

/// FIPS 205's key generation from the three seeds, which also works out
/// the public root, so the key always matches its seeds.
fn slh_dsa_key(seeds: &[u8]) -> slh_dsa::SigningKey<Shake256s> {
    let (sk_seed, rest) = seeds.split_at(32);
    let (sk_prf, pk_seed) = rest.split_at(32);
    slh_dsa::SigningKey::slh_keygen_internal(sk_seed, sk_prf, pk_seed)
}

/// The Ed448 key: HKDF-SHA-512 of the SLH-DSA private seeds SK.seed and
/// SK.prf (512 secret bits; PK.seed is public and left out).
fn ed448_key(slh_seeds: &[u8]) -> ed448_goldilocks::SigningKey {
    let mut secret = ed448_goldilocks::SecretKey::default();
    hkdf::Hkdf::<sha2::Sha512>::new(None, &slh_seeds[..64])
        .expand(ED448_INFO, &mut secret)
        .expect("57 bytes is a valid HKDF-SHA-512 length");
    ed448_goldilocks::SigningKey::from(&secret)
}

/// The public keys of [secret], in the order of [PUBLIC_KEYS].
pub fn public_keys(secret: &Secret) -> Vec<u8> {
    let seeds = split(secret);
    let mut keys = ed25519_dalek::SigningKey::from_bytes(seeds.ed)
        .verifying_key()
        .to_bytes()
        .to_vec();
    keys.extend_from_slice(&ml_dsa_key(seeds.ml).verifying_key().encode());
    keys.extend_from_slice(&slh_dsa_key(seeds.slh).as_ref().to_bytes());
    keys.extend_from_slice(ed448_key(seeds.slh).verifying_key().as_bytes());
    keys
}

/// The `.sig` contents for the package [name] with SHA-256 [sha256], for
/// versions that read only Ed25519 and ML-DSA-65.
pub fn sign_v1(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    let seeds = split(secret);
    let message = message(name, sha256);
    let mut signature = ed25519_dalek::SigningKey::from_bytes(seeds.ed)
        .sign(&message)
        .to_bytes()
        .to_vec();
    signature.extend_from_slice(
        &ml_dsa_key(seeds.ml)
            .sign_deterministic(&message, CONTEXT)
            .expect("the context is short enough for ML-DSA")
            .encode(),
    );
    signature
}

/// The `.sig2` contents for the package [name] with SHA-256 [sha256], for
/// versions that read Ed25519, ML-DSA-65 and SLH-DSA-SHAKE-256s.
#[cfg(not(test))]
pub fn sign_v2(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    sign_v2_now(secret, name, sha256)
}

/// [sign_v2] for tests, which sign the same few files again and again: an
/// SLH-DSA-SHAKE-256s signature takes seconds, and every signature here is
/// deterministic, so each one is made once per test run.
#[cfg(test)]
pub fn sign_v2(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex, OnceLock};

    type Made = BTreeMap<(Secret, String, String), Arc<OnceLock<Vec<u8>>>>;
    static MADE: Mutex<Made> = Mutex::new(BTreeMap::new());
    let once = Arc::clone(
        MADE.lock()
            .expect("lock poisoned by a panic")
            .entry((*secret, name.to_owned(), sha256.to_owned()))
            .or_default(),
    );
    once.get_or_init(|| sign_v2_now(secret, name, sha256))
        .clone()
}

fn sign_v2_now(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    let mut signature = sign_v1(secret, name, sha256);
    // The deterministic variant: the randomizer comes from the key alone.
    let slh = slh_dsa_key(split(secret).slh)
        .try_sign_with_context(&message(name, sha256), CONTEXT, None)
        .expect("the context is short enough for SLH-DSA");
    signature.extend_from_slice(&slh.to_bytes());
    signature
}

/// The `.sig3` contents for the package [name] with SHA-256 [sha256]: the
/// Ed448 signature in place of the `.sig2`'s Ed25519 one.
pub fn sign(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    let v2 = sign_v2(secret, name, sha256);
    let ed448 = ed448_key(split(secret).slh)
        .sign_ctx(CONTEXT, &message(name, sha256))
        .expect("the context is short enough for Ed448");
    let mut signature = ed448.to_bytes().to_vec();
    signature.extend_from_slice(&v2[ED25519_LENGTH..]);
    signature
}

fn ed25519_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (
        <[u8; ED25519_KEY_LENGTH]>::try_from(key),
        <[u8; ED25519_LENGTH]>::try_from(signature),
    ) else {
        return false;
    };
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(&key) else {
        return false;
    };
    key.verify_strict(message, &ed25519_dalek::Signature::from_bytes(&signature))
        .is_ok()
}

fn ed448_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    ed448_holds_in(key, CONTEXT, message, signature)
}

/// Whether the Ed448 [signature] (RFC 8032, under the context string
/// [context]) holds for [message] under the public [key].
fn ed448_holds_in(key: &[u8], context: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (
        <&[u8; ED448_KEY_LENGTH]>::try_from(key),
        <&[u8; ED448_LENGTH]>::try_from(signature),
    ) else {
        return false;
    };
    let (Ok(key), Ok(signature)) = (
        ed448_goldilocks::VerifyingKey::from_bytes(key),
        ed448_goldilocks::Signature::from_slice(signature),
    ) else {
        return false;
    };
    key.verify_ctx(&signature, context, message).is_ok()
}

/// Whether the Ed448 [signature] (114 bytes, no context string) holds for
/// [message] under the public [key] (57 bytes): for the learning pack's
/// licenses, activation receipts and dictionary sums, whose messages start
/// with their own context line. Answers 1 when it holds, else 0.
///
/// # Safety
/// Each pointer points to its length of readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_ed448_verify(
    key: *const u8,
    key_len: usize,
    message: *const u8,
    message_len: usize,
    signature: *const u8,
    signature_len: usize,
) -> i32 {
    // A dictionary list is the longest message: a few kilobytes.
    if key.is_null() || message.is_null() || signature.is_null() || message_len > 1 << 20 {
        return 0;
    }
    // SAFETY: Each pointer points to its length of readable bytes, per this
    // function's `# Safety`, and was checked not to be null.
    let (key, message, signature) = unsafe {
        (
            std::slice::from_raw_parts(key, key_len),
            std::slice::from_raw_parts(message, message_len),
            std::slice::from_raw_parts(signature, signature_len),
        )
    };
    i32::from(ed448_holds_in(key, &[], message, signature))
}

fn ml_dsa_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(key) = EncodedVerifyingKey::<MlDsa65>::try_from(key) else {
        return false;
    };
    Signature::<MlDsa65>::try_from(signature).is_ok_and(|signature| {
        VerifyingKey::<MlDsa65>::decode(&key).verify_with_context(message, CONTEXT, &signature)
    })
}

fn slh_dsa_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(key) = slh_dsa::VerifyingKey::<Shake256s>::try_from(key) else {
        return false;
    };
    slh_dsa::Signature::<Shake256s>::try_from(signature).is_ok_and(|signature| {
        key.try_verify_with_context(message, CONTEXT, &signature)
            .is_ok()
    })
}

/// Whether the `.sig3` [signature] holds for the package [name] with
/// SHA-256 [sha256] under the Ed448, ML-DSA-65 and SLH-DSA-SHAKE-256s
/// keys of [keys]; all three must.
pub fn verify_with(keys: &[u8], name: &str, sha256: &str, signature: &[u8]) -> bool {
    if keys.len() != KEYS_LENGTH || signature.len() != SIGNATURE_LENGTH {
        return false;
    }
    let ml_key = &keys[ED25519_KEY_LENGTH..V1_KEYS_LENGTH];
    let slh_key = &keys[V1_KEYS_LENGTH..V2_KEYS_LENGTH];
    let ed_key = &keys[V2_KEYS_LENGTH..];
    let (ed_signature, rest) = signature.split_at(ED448_LENGTH);
    let (ml_signature, slh_signature) = rest.split_at(ML_DSA_LENGTH);
    let message = message(name, sha256);
    let ed_ok = ed448_holds(ed_key, &message, ed_signature);
    let ml_ok = ml_dsa_holds(ml_key, &message, ml_signature);
    let slh_ok = slh_dsa_holds(slh_key, &message, slh_signature);
    ed_ok && ml_ok && slh_ok
}

/// Whether [signature] holds for [name] and [sha256], as a `.sig3` or, for
/// a file kept by a version before the `.sig3` and checked when it was
/// downloaded, as a `.sig2`. Never for a download.
pub fn verify_kept(keys: &[u8], name: &str, sha256: &str, signature: &[u8]) -> bool {
    match signature.len() {
        SIGNATURE_V2_LENGTH => verify_v2(keys, name, sha256, signature),
        _ => verify_with(keys, name, sha256, signature),
    }
}

/// Whether the `.sig2` [signature] holds for the package [name] with
/// SHA-256 [sha256] under the Ed25519, ML-DSA-65 and SLH-DSA-SHAKE-256s
/// keys at the start of [keys]; for what `lumtub-sign` writes for older
/// versions and for files kept from before the `.sig3`.
pub fn verify_v2(keys: &[u8], name: &str, sha256: &str, signature: &[u8]) -> bool {
    if keys.len() < V2_KEYS_LENGTH || signature.len() != SIGNATURE_V2_LENGTH {
        return false;
    }
    let (v1_signature, slh_signature) = signature.split_at(SIGNATURE_V1_LENGTH);
    let v1_ok = verify_v1(&keys[..V1_KEYS_LENGTH], name, sha256, v1_signature);
    let slh_ok = slh_dsa_holds(
        &keys[V1_KEYS_LENGTH..V2_KEYS_LENGTH],
        &message(name, sha256),
        slh_signature,
    );
    v1_ok && slh_ok
}

/// Whether the `.sig` [signature] holds for the package [name] with SHA-256
/// [sha256] under the Ed25519 and ML-DSA-65 keys at the start of [keys];
/// for checking what `lumtub-sign` writes for older versions and catalogs
/// kept from before the `.sig2`.
pub fn verify_v1(keys: &[u8], name: &str, sha256: &str, signature: &[u8]) -> bool {
    if keys.len() < V1_KEYS_LENGTH || signature.len() != SIGNATURE_V1_LENGTH {
        return false;
    }
    let (ed_key, ml_key) = keys[..V1_KEYS_LENGTH].split_at(ED25519_KEY_LENGTH);
    let (ed_signature, ml_signature) = signature.split_at(ED25519_LENGTH);
    let message = message(name, sha256);
    let ed_ok = ed25519_holds(ed_key, &message, ed_signature);
    let ml_ok = ml_dsa_holds(ml_key, &message, ml_signature);
    ed_ok && ml_ok
}

/// Checks the downloaded package [file] (its name as the release lists it,
/// [name]) against the `.sig3` file [signature].
pub fn verify_file(file: &str, name: &str, signature: &str) -> Result<(), String> {
    let signature =
        std::fs::read(signature).map_err(|e| format!("Could not read the signature: {e}"))?;
    let sha256 =
        crate::hashes::file_sha256(file).map_err(|e| format!("Could not read the package: {e}"))?;
    if verify_with(PUBLIC_KEYS, name, &sha256, &signature) {
        Ok(())
    } else {
        Err("The update's signature does not match".into())
    }
}

/// Opens the package [file] so that nothing else can write, rename or
/// delete it while the returned handle lives (on Windows; elsewhere it is
/// only opened), and checks it against the `.sig3` file [signature] through
/// that handle. Kept open while the installer starts, the file that runs
/// is the file that was checked.
pub fn hold_verified(file: &str, name: &str, signature: &str) -> Result<std::fs::File, String> {
    hold_verified_with(PUBLIC_KEYS, file, name, signature)
}

fn hold_verified_with(
    keys: &[u8],
    file: &str,
    name: &str,
    signature: &str,
) -> Result<std::fs::File, String> {
    let signature =
        std::fs::read(signature).map_err(|e| format!("Could not read the signature: {e}"))?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ alone: others may read, as the installer does.
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let mut package = options
        .open(file)
        .map_err(|e| format!("Could not open the package: {e}"))?;
    let sha256 = crate::hashes::sha256_of(&mut package)
        .map_err(|e| format!("Could not read the package: {e}"))?;
    if verify_with(keys, name, &sha256, &signature) {
        Ok(package)
    } else {
        Err("The update's signature does not match".into())
    }
}

/// Checks a downloaded update, [json] being `{file, name, signature}`
/// (paths, and the package's name as the release lists it). Answers JSON
/// `{"ok": true}` or `{"error": "..."}`. It reads the whole package, so
/// call it off the UI thread.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_update_verify(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        file: String,
        name: String,
        signature: String,
        /// The version offered and the one running: when both are given the
        /// package must be that version and newer than this build.
        version: Option<String>,
        current: Option<String>,
    }
    #[derive(Serialize)]
    struct Answer {
        #[serde(skip_serializing_if = "Option::is_none")]
        ok: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, as this function
    // requires.
    let answer = match serde_json::from_str::<Ask>(unsafe { text(json, length) }) {
        Ok(ask) => match (|| {
            if let (Some(version), Some(current)) = (&ask.version, &ask.current) {
                crate::update::check_package(&ask.name, version, current)?;
            }
            verify_file(&ask.file, &ask.name, &ask.signature)
        })() {
            Ok(()) => Answer {
                ok: Some(true),
                error: None,
            },
            Err(error) => Answer {
                ok: None,
                error: Some(error),
            },
        },
        Err(e) => Answer {
            ok: None,
            error: Some(e.to_string()),
        },
    };
    give_json(&answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: Secret = [7; SECRET_LENGTH];
    const SHA: &str = "9F86D081884C7D659A2FEAA0C55AD015A3BF4F1B2B0B822CD15D6C15B0F00A08";
    const NAME: &str = "Lumtub_0.2.4-abcdef0_windows-x64-setup.exe";

    #[test]
    fn a_signature_holds_for_its_own_package() {
        let keys = public_keys(&SECRET);
        let signature = sign(&SECRET, NAME, SHA);
        assert_eq!(signature.len(), SIGNATURE_LENGTH);
        assert!(verify_with(&keys, NAME, SHA, &signature));
        assert!(verify_with(&keys, NAME, &SHA.to_lowercase(), &signature));
    }

    #[test]
    fn another_package_or_architecture_fails() {
        let keys = public_keys(&SECRET);
        let signature = sign(&SECRET, NAME, SHA);
        assert!(!verify_with(
            &keys,
            &NAME.replace("x64", "arm64"),
            SHA,
            &signature
        ));
        assert!(!verify_with(
            &keys,
            NAME,
            &SHA.replace('9', "8"),
            &signature
        ));
    }

    #[test]
    fn every_signature_must_hold() {
        let keys = public_keys(&SECRET);
        let good = sign(&SECRET, NAME, SHA);
        let other = sign(&SECRET, NAME, &SHA.replace('9', "8"));
        // Each part in turn taken from the other package's signature.
        let parts = [
            0,
            ED448_LENGTH,
            ED448_LENGTH + ML_DSA_LENGTH,
            SIGNATURE_LENGTH,
        ];
        for part in parts.windows(2) {
            let mut mixed = good.clone();
            mixed[part[0]..part[1]].copy_from_slice(&other[part[0]..part[1]]);
            assert!(!verify_with(&keys, NAME, SHA, &mixed), "{part:?}");
        }
        assert!(!verify_with(
            &keys,
            NAME,
            SHA,
            &good[..SIGNATURE_LENGTH - 1]
        ));
        // The older `.sig2` or `.sig` is not enough for a download.
        let v2 = sign_v2(&SECRET, NAME, SHA);
        assert!(!verify_with(&keys, NAME, SHA, &v2));
        assert!(!verify_with(&keys, NAME, SHA, &v2[..SIGNATURE_V1_LENGTH]));
        // Nor is a `.sig2`'s Ed25519 signature in place of the Ed448 one.
        let mut padded = v2[..ED25519_LENGTH].to_vec();
        padded.resize(ED448_LENGTH, 0);
        padded.extend_from_slice(&good[ED448_LENGTH..]);
        assert!(!verify_with(&keys, NAME, SHA, &padded));
    }

    #[test]
    fn the_older_signatures_still_hold_for_older_versions() {
        let keys = public_keys(&SECRET);
        let v1 = sign_v1(&SECRET, NAME, SHA);
        let v2 = sign_v2(&SECRET, NAME, SHA);
        assert_eq!(v1.len(), SIGNATURE_V1_LENGTH);
        assert_eq!(v2.len(), SIGNATURE_V2_LENGTH);
        assert_eq!(v1, v2[..SIGNATURE_V1_LENGTH]);
        // The post-quantum signatures are the same in the `.sig2` and `.sig3`.
        assert_eq!(
            v2[ED25519_LENGTH..],
            sign(&SECRET, NAME, SHA)[ED448_LENGTH..]
        );
        assert!(verify_v1(&keys, NAME, SHA, &v1));
        assert!(!verify_v1(&keys, NAME, &SHA.replace('9', "8"), &v1));
        assert!(verify_v2(&keys, NAME, SHA, &v2));
        assert!(!verify_v2(&keys, NAME, &SHA.replace('9', "8"), &v2));
        // Versions before the `.sig3` read only the first 2048 bytes of keys.
        assert!(verify_v2(&keys[..V2_KEYS_LENGTH], NAME, SHA, &v2));
    }

    #[test]
    fn a_kept_file_may_carry_the_older_signature() {
        let keys = public_keys(&SECRET);
        let v2 = sign_v2(&SECRET, NAME, SHA);
        assert!(verify_kept(&keys, NAME, SHA, &v2));
        assert!(verify_kept(&keys, NAME, SHA, &sign(&SECRET, NAME, SHA)));
        assert!(!verify_kept(&keys, NAME, &SHA.replace('9', "8"), &v2));
        assert!(!verify_kept(&keys, NAME, SHA, &v2[..SIGNATURE_V1_LENGTH]));
        let mut forged = v2;
        forged[0] ^= 1;
        assert!(!verify_kept(&keys, NAME, SHA, &forged));
    }

    fn hex(text: &str) -> Vec<u8> {
        let text: String = text.split_whitespace().collect();
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn ed448_signs_as_rfc_8032_says() {
        // RFC 8032 section 7.4, "1 octet (with context)".
        let secret = hex(
            "c4eab05d357007c632f3dbb48489924d552b08fe0c353a0d4a1f00acda2c463a
             fbea67c5e8d2877c5e3bc397a659949ef8021e954e0a12274e",
        );
        let public = hex(
            "43ba28f430cdff456ae531545f7ecd0ac834a55d9358c0372bfa0c6c6798c086
             6aea01eb00742802b8438ea4cb82169c235160627b4c3a9480",
        );
        let expected = hex(
            "d4f8f6131770dd46f40867d6fd5d5055de43541f8c5e35abbcd001b32a89f7d2
             151f7647f11d8ca2ae279fb842d607217fce6e042f6815ea000c85741de5c8da
             1144a6a1aba7f96de42505d7a7298524fda538fccbbb754f578c1cad10d54d0d
             5428407e85dcbc98a49155c13764e66c3c00",
        );
        let key = ed448_goldilocks::SigningKey::try_from(secret.as_slice()).unwrap();
        assert_eq!(key.verifying_key().as_bytes().as_slice(), public);
        let signature = key.sign_ctx(&hex("666f6f"), &hex("03")).unwrap();
        assert_eq!(signature.to_bytes().as_slice(), expected);
        assert!(
            key.verifying_key()
                .verify_ctx(&signature, &hex("666f6f"), &hex("03"))
                .is_ok()
        );
        assert!(
            key.verifying_key()
                .verify_ctx(&signature, &hex("666f6f"), &hex("04"))
                .is_err()
        );
        // Lumtub's own context: what it signs holds, a signature under
        // another context does not.
        let ours = key.sign_ctx(CONTEXT, &hex("03")).unwrap().to_bytes();
        assert!(ed448_holds(&public, &hex("03"), &ours));
        assert!(!ed448_holds(&public, &hex("04"), &ours));
        assert!(!ed448_holds(&public, &hex("03"), &expected));
    }

    #[test]
    fn the_ed448_check_for_the_learning_pack_uses_no_context() {
        // RFC 8032 section 7.4, "1 octet".
        let public = hex(
            "43ba28f430cdff456ae531545f7ecd0ac834a55d9358c0372bfa0c6c6798c086
             6aea01eb00742802b8438ea4cb82169c235160627b4c3a9480",
        );
        let signature = hex(
            "26b8f91727bd62897af15e41eb43c377efb9c610d48f2335cb0bd0087810f435
             2541b143c4b981b7e18f62de8ccdf633fc1bf037ab7cd779805e0dbcc0aae1cb
             cee1afb2e027df36bc04dcecbf154336c19f0af7e0a6472905e799f1953d2a0f
             f3348ab21aa4adafd1d234441cf807c03a00",
        );
        let check = |message: &[u8], signature: &[u8]| {
            // SAFETY: Each slice is passed with its own length.
            unsafe {
                lumtub_ed448_verify(
                    public.as_ptr(),
                    public.len(),
                    message.as_ptr(),
                    message.len(),
                    signature.as_ptr(),
                    signature.len(),
                )
            }
        };
        assert_eq!(check(&[3], &signature), 1);
        assert_eq!(check(&[4], &signature), 0);
        assert_eq!(check(&[3], &signature[..113]), 0);
    }

    #[test]
    fn the_ed448_key_is_what_openssl_works_out_from_the_same_seed() {
        // HKDF-SHA-512 (RFC 5869) of SK.seed and SK.prf, done in Python's
        // hmac, and the Ed448 public key of that from `openssl pkey`.
        assert_eq!(
            public_keys(&SECRET)[V2_KEYS_LENGTH..],
            hex(
                "b86d691c213bddba0ae9d6a0f191d55f473ffc2857acfe5e35305fa3cd69e818
                 594861f3fe3aa17b7e49bd14ef5ad5167725b776c1bfe89e00"
            )
        );
    }

    #[test]
    fn the_ed448_key_comes_from_the_secret_slh_dsa_seeds_only() {
        let mut other = SECRET;
        // Another Ed25519 or ML-DSA seed, or PK.seed: the same Ed448 key.
        other[0] ^= 1;
        other[40] ^= 1;
        other[SECRET_LENGTH - 1] ^= 1;
        assert_eq!(
            public_keys(&SECRET)[V2_KEYS_LENGTH..],
            public_keys(&other)[V2_KEYS_LENGTH..]
        );
        // Another SK.seed or SK.prf: another one.
        for at in [64, 64 + 32] {
            let mut other = SECRET;
            other[at] ^= 1;
            assert_ne!(
                public_keys(&SECRET)[V2_KEYS_LENGTH..],
                public_keys(&other)[V2_KEYS_LENGTH..]
            );
        }
    }

    #[test]
    fn signs_as_fips_205_says() {
        // The SLH-DSA key from the seeds works out the same public root as
        // a key generated at random and stored whole would carry.
        let seeds = &SECRET[64..];
        let key = slh_dsa_key(seeds);
        let stored = slh_dsa::SigningKey::<Shake256s>::try_from(key.to_bytes().as_slice()).unwrap();
        assert_eq!(key.as_ref().to_bytes(), stored.as_ref().to_bytes());
        let message = message(NAME, SHA);
        let signature = key.try_sign_with_context(&message, CONTEXT, None).unwrap();
        assert_eq!(signature.to_bytes().len(), SLH_DSA_LENGTH);
        assert!(slh_dsa_holds(
            &key.as_ref().to_bytes(),
            &message,
            &signature.to_bytes()
        ));
        // Another context string is another signature.
        let other = key.try_sign_with_context(&message, b"other", None).unwrap();
        assert!(!slh_dsa_holds(
            &key.as_ref().to_bytes(),
            &message,
            &other.to_bytes()
        ));
    }

    #[test]
    fn another_key_fails() {
        let signature = sign(&[8; SECRET_LENGTH], NAME, SHA);
        assert!(!verify_with(&public_keys(&SECRET), NAME, SHA, &signature));
    }

    #[test]
    fn the_shipped_keys_are_whole() {
        assert_eq!(PUBLIC_KEYS.len(), KEYS_LENGTH);
        assert!(
            slh_dsa::VerifyingKey::<Shake256s>::try_from(
                &PUBLIC_KEYS[V1_KEYS_LENGTH..V2_KEYS_LENGTH]
            )
            .is_ok()
        );
        assert!(
            ed25519_dalek::VerifyingKey::from_bytes(PUBLIC_KEYS[..32].try_into().unwrap()).is_ok()
        );
        assert!(
            ed448_goldilocks::VerifyingKey::from_bytes(
                PUBLIC_KEYS[V2_KEYS_LENGTH..].try_into().unwrap()
            )
            .is_ok()
        );
    }

    #[test]
    fn checks_a_file() {
        let folder = std::env::temp_dir().join(format!("lumtub-sign-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("package.exe");
        std::fs::write(&file, b"test").unwrap();
        let signature = folder.join("package.exe.sig3");
        std::fs::write(&signature, vec![0; SIGNATURE_LENGTH]).unwrap();
        let result = verify_file(file.to_str().unwrap(), NAME, signature.to_str().unwrap());
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(result, Err("The update's signature does not match".into()));
    }

    #[test]
    fn holds_a_checked_package_that_others_cannot_change() {
        let folder = std::env::temp_dir().join(format!("lumtub-hold-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("package.exe");
        std::fs::write(&file, b"test").unwrap();
        let sha256 = crate::hashes::file_sha256(file.to_str().unwrap()).unwrap();
        let signature = folder.join("package.exe.sig3");
        std::fs::write(&signature, sign(&SECRET, NAME, &sha256)).unwrap();
        let keys = public_keys(&SECRET);
        let (path, sig) = (file.to_str().unwrap(), signature.to_str().unwrap());
        let held = hold_verified_with(&keys, path, NAME, sig).unwrap();
        #[cfg(windows)]
        {
            assert!(std::fs::write(&file, b"swapped").is_err());
            assert!(std::fs::remove_file(&file).is_err());
        }
        drop(held);
        std::fs::write(&file, b"swapped").unwrap();
        assert!(hold_verified_with(&keys, path, NAME, sig).is_err());
        assert!(hold_verified(path, NAME, sig).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
