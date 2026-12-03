//! Signatures on Lumtub's own update packages and on the files the app takes
//! from its own releases (block lists, stream settings, packs, the trust
//! policy). Each is signed three times, with Ed25519, ML-DSA-65 (FIPS 204)
//! and SLH-DSA-SHAKE-256s (FIPS 205), and is taken only when all three hold.
//! The three rest on unrelated problems (an elliptic curve, a structured
//! lattice, a hash function), so a forged file needs all three broken; a
//! break of lattices alone, or of curves by a quantum computer, is not
//! enough. Every signature covers the file's name and SHA-256, so a package
//! cannot pass as one for another architecture.
//!
//! The three signatures go in a `.sig2` file. Releases still carry the older
//! `.sig` (Ed25519 and ML-DSA-65 only) for versions that predate the `.sig2`;
//! this version reads only the `.sig2`.
//!
//! The release workflows sign with the private seeds in two secrets (see the
//! `lumtub-sign` binary); the public keys ship in the core.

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
/// An ML-DSA-65 signature's length.
const ML_DSA_LENGTH: usize = 3309;
/// An SLH-DSA-SHAKE-256s signature's length.
const SLH_DSA_LENGTH: usize = 29792;
/// A `.sig` file: the Ed25519 signature, then the ML-DSA-65 one.
pub const SIGNATURE_V1_LENGTH: usize = ED25519_LENGTH + ML_DSA_LENGTH;
/// A `.sig2` file: the `.sig` signatures, then the SLH-DSA-SHAKE-256s one.
pub const SIGNATURE_LENGTH: usize = SIGNATURE_V1_LENGTH + SLH_DSA_LENGTH;
const ED25519_KEY_LENGTH: usize = 32;
const ML_DSA_KEY_LENGTH: usize = 1952;
const SLH_DSA_KEY_LENGTH: usize = 64;
const V1_KEYS_LENGTH: usize = ED25519_KEY_LENGTH + ML_DSA_KEY_LENGTH;
/// The public keys: Ed25519 (32 bytes), ML-DSA-65 (1952 bytes), then
/// SLH-DSA-SHAKE-256s (64 bytes).
pub const KEYS_LENGTH: usize = V1_KEYS_LENGTH + SLH_DSA_KEY_LENGTH;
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

/// The public keys of [secret], in the order of [PUBLIC_KEYS].
pub fn public_keys(secret: &Secret) -> Vec<u8> {
    let seeds = split(secret);
    let mut keys = ed25519_dalek::SigningKey::from_bytes(seeds.ed)
        .verifying_key()
        .to_bytes()
        .to_vec();
    keys.extend_from_slice(&ml_dsa_key(seeds.ml).verifying_key().encode());
    keys.extend_from_slice(&slh_dsa_key(seeds.slh).as_ref().to_bytes());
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

/// The `.sig2` contents for the package [name] with SHA-256 [sha256].
pub fn sign(secret: &Secret, name: &str, sha256: &str) -> Vec<u8> {
    let mut signature = sign_v1(secret, name, sha256);
    // The deterministic variant: the randomizer comes from the key alone.
    let slh = slh_dsa_key(split(secret).slh)
        .try_sign_with_context(&message(name, sha256), CONTEXT, None)
        .expect("the context is short enough for SLH-DSA");
    signature.extend_from_slice(&slh.to_bytes());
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

/// Whether the `.sig2` [signature] holds for the package [name] with
/// SHA-256 [sha256] under all three of [keys].
pub fn verify_with(keys: &[u8], name: &str, sha256: &str, signature: &[u8]) -> bool {
    if keys.len() != KEYS_LENGTH || signature.len() != SIGNATURE_LENGTH {
        return false;
    }
    let (v1_signature, slh_signature) = signature.split_at(SIGNATURE_V1_LENGTH);
    let v1_ok = verify_v1(&keys[..V1_KEYS_LENGTH], name, sha256, v1_signature);
    let slh_ok = slh_dsa_holds(
        &keys[V1_KEYS_LENGTH..],
        &message(name, sha256),
        slh_signature,
    );
    v1_ok && slh_ok
}

/// Whether the `.sig` [signature] holds for the package [name] with SHA-256
/// [sha256] under the Ed25519 and ML-DSA-65 keys at the start of [keys];
/// only for checking what `lumtub-sign` writes for older versions.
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
/// [name]) against the `.sig2` file [signature].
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
/// only opened), and checks it against the `.sig2` file [signature] through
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
        let parts = [0, ED25519_LENGTH, SIGNATURE_V1_LENGTH, SIGNATURE_LENGTH];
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
        // An older `.sig` alone is not enough.
        assert!(!verify_with(&keys, NAME, SHA, &good[..SIGNATURE_V1_LENGTH]));
    }

    #[test]
    fn the_older_signature_is_the_start_of_the_new_one() {
        let keys = public_keys(&SECRET);
        let v1 = sign_v1(&SECRET, NAME, SHA);
        assert_eq!(v1.len(), SIGNATURE_V1_LENGTH);
        assert_eq!(v1, sign(&SECRET, NAME, SHA)[..SIGNATURE_V1_LENGTH]);
        assert!(verify_v1(&keys, NAME, SHA, &v1));
        assert!(!verify_v1(&keys, NAME, &SHA.replace('9', "8"), &v1));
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
            slh_dsa::VerifyingKey::<Shake256s>::try_from(&PUBLIC_KEYS[V1_KEYS_LENGTH..]).is_ok()
        );
        assert!(
            ed25519_dalek::VerifyingKey::from_bytes(PUBLIC_KEYS[..32].try_into().unwrap()).is_ok()
        );
    }

    #[test]
    fn checks_a_file() {
        let folder = std::env::temp_dir().join(format!("lumtub-sign-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("package.exe");
        std::fs::write(&file, b"test").unwrap();
        let signature = folder.join("package.exe.sig2");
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
        let signature = folder.join("package.exe.sig2");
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
