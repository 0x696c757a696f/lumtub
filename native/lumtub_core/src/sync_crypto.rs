//! The keys and sealing of a sync folder, so the storage it lives on (a
//! WebDAV server, OneDrive, Dropbox) only ever holds ciphertext.
//!
//! The learner's sync password is stretched with Argon2id under a salt
//! kept in the folder's `key.json`; HKDF-SHA512 splits the result into a
//! key that seals and a key that names. Each file is sealed with
//! XAES-256-GCM (c2sp.org/XAES-256-GCM) under a fresh random 192-bit nonce,
//! long enough that random nonces never repeat however many files a key
//! seals, with its purpose (`state`, or a blob's name) as associated data,
//! so a file moved to another name does not open. Blob names are an HMAC
//! of their content's hash, so the storage cannot tell which word a
//! picture or sound belongs to.
//!
//! Folders of the first format (AES-256-GCM, 96-bit nonces) are not read:
//! [older_password_matches] only confirms the password of one, so that
//! setting up sync again can replace it.

use hmac::Mac;
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};
use xaes_256_gcm::Xaes256Gcm;
use xaes_256_gcm::aead::{AeadInOut, KeyInit};
use zeroize::{Zeroize, Zeroizing};

type HmacSha256 = hmac::Hmac<Sha256>;

/// What every sealed file starts with.
pub const MAGIC: &[u8; 4] = b"LTS2";
/// What a sealed file of the first format started with.
pub const OLDER_MAGIC: &[u8; 4] = b"LTS1";
const NONCE: usize = 24;
const TAG: usize = 16;
/// `key.json`'s format.
const FORMAT: u64 = 2;
const OLDER_FORMAT: u64 = 1;

/// Argon2id costs for a new folder: 64 MiB, three passes, one lane; about
/// a third of a second on a laptop, and within what a phone can spare.
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
const LANES: u32 = 1;

/// Costs a folder may ask for; more would stall or exhaust a phone.
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_PASSES: u32 = 10;

/// The two keys of a sync folder.
pub struct Keys {
    seal: Zeroizing<[u8; 32]>,
    name: Zeroizing<[u8; 32]>,
}

/// What a folder's `key.json` says about how its password is stretched.
pub struct Recipe {
    pub salt: Vec<u8>,
    pub memory: u32,
    pub passes: u32,
    pub lanes: u32,
    /// HMAC of a fixed text under the naming key: tells a wrong password
    /// without opening anything.
    pub check: String,
}

impl Recipe {
    /// A new recipe with a fresh salt; [Recipe::check] is filled in by
    /// [Keys::recipe_for].
    pub fn new() -> Option<Recipe> {
        let mut salt = vec![0u8; 16];
        getrandom::fill(&mut salt).ok()?;
        Some(Recipe {
            salt,
            memory: MEMORY_KIB,
            passes: PASSES,
            lanes: LANES,
            check: String::new(),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "v": FORMAT,
            "kdf": "argon2id",
            "aead": "xaes-256-gcm",
            "m": self.memory,
            "t": self.passes,
            "p": self.lanes,
            "salt": hex(&self.salt),
            "check": self.check,
        })
    }

    /// None for a file that is not a recipe, or asks for costs past the
    /// limits.
    pub fn from_json(value: &Value) -> Option<Recipe> {
        if value.get("v")?.as_u64()? != FORMAT || value.get("aead")?.as_str()? != "xaes-256-gcm" {
            return None;
        }
        Recipe::read(value)
    }

    /// Whether [value] is the `key.json` of a folder of the first format.
    pub fn is_older(value: &Value) -> bool {
        value.get("v").and_then(Value::as_u64) == Some(OLDER_FORMAT)
            && Recipe::read(value).is_some()
    }

    fn read(value: &Value) -> Option<Recipe> {
        if value.get("kdf")?.as_str()? != "argon2id" {
            return None;
        }
        let number = |name| u32::try_from(value.get(name)?.as_u64()?).ok();
        let recipe = Recipe {
            salt: unhex(value.get("salt")?.as_str()?)?,
            memory: number("m")?,
            passes: number("t")?,
            lanes: number("p")?,
            check: value.get("check")?.as_str()?.to_string(),
        };
        let fair = (8..=64).contains(&recipe.salt.len())
            && (8 * 1024..=MAX_MEMORY_KIB).contains(&recipe.memory)
            && (1..=MAX_PASSES).contains(&recipe.passes)
            && (1..=4).contains(&recipe.lanes);
        fair.then_some(recipe)
    }
}

impl Keys {
    /// The keys [password] gives under [recipe]; slow on purpose.
    pub fn derive(password: &str, recipe: &Recipe) -> Result<Keys, String> {
        Ok(Keys::from_master(&*Keys::master(password, recipe)?))
    }

    /// The keys a master key gives; for a master key kept on the device.
    pub fn from_master(master: &[u8; 32]) -> Keys {
        let split = hkdf::Hkdf::<Sha512>::new(None, master);
        let mut seal = Zeroizing::new([0u8; 32]);
        let mut name = Zeroizing::new([0u8; 32]);
        // A 32-byte output is always within HKDF-SHA512's limit.
        split
            .expand(b"lumtub sync v2 seal", seal.as_mut())
            .expect("32 bytes is a valid HKDF length");
        split
            .expand(b"lumtub sync v2 name", name.as_mut())
            .expect("32 bytes is a valid HKDF length");
        Keys { seal, name }
    }

    /// The master key [password] gives under [recipe], to keep on the
    /// device so the password is asked once.
    pub fn master(password: &str, recipe: &Recipe) -> Result<Zeroizing<[u8; 32]>, String> {
        let params = argon2::Params::new(recipe.memory, recipe.passes, recipe.lanes, Some(32))
            .map_err(|e| e.to_string())?;
        let argon =
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        let mut master = Zeroizing::new([0u8; 32]);
        argon
            .hash_password_into(password.as_bytes(), &recipe.salt, master.as_mut())
            .map_err(|e| e.to_string())?;
        Ok(master)
    }

    fn mac(&self, text: &[u8]) -> [u8; 32] {
        let mut mac = <HmacSha256 as hmac::KeyInit>::new_from_slice(self.name.as_ref())
            .expect("HMAC takes a key of any length");
        mac.update(text);
        mac.finalize().into_bytes().into()
    }

    /// The check that goes in `key.json`.
    pub fn check(&self) -> String {
        hex(&self.mac(b"lumtub sync v2 check")[..16])
    }

    /// Whether these keys are the ones [recipe] was made with, in time that
    /// does not depend on where the two differ.
    pub fn matches(&self, recipe: &Recipe) -> bool {
        let ours = self.check();
        ours.len() == recipe.check.len()
            && ours
                .bytes()
                .zip(recipe.check.bytes())
                .fold(0u8, |d, (x, y)| d | (x ^ y))
                == 0
    }

    /// The name a blob with content hash [hash] goes by in the folder.
    pub fn blob_name(&self, hash: &str) -> String {
        let mut text = b"blob ".to_vec();
        text.extend_from_slice(hash.as_bytes());
        hex(&self.mac(&text)[..16])
    }

    /// [plain] sealed for [purpose]: magic, nonce, ciphertext, tag.
    pub fn seal(&self, purpose: &str, plain: &[u8]) -> Option<Vec<u8>> {
        let mut nonce = [0u8; NONCE];
        getrandom::fill(&mut nonce).ok()?;
        let cipher = Xaes256Gcm::new_from_slice(self.seal.as_ref()).ok()?;
        let mut out = Vec::with_capacity(MAGIC.len() + NONCE + plain.len() + TAG);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(plain);
        let aad = aad(purpose);
        let tag = cipher
            .encrypt_inout_detached(
                &xaes_256_gcm::Nonce::from(nonce),
                &aad,
                (&mut out[MAGIC.len() + NONCE..]).into(),
            )
            .ok()?;
        out.extend_from_slice(&tag);
        Some(out)
    }

    /// What [sealed] holds, if it was sealed with these keys for
    /// [purpose] and not changed since.
    pub fn open(&self, purpose: &str, sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < MAGIC.len() + NONCE + TAG || !sealed.starts_with(MAGIC) {
            return None;
        }
        let nonce = <[u8; NONCE]>::try_from(&sealed[MAGIC.len()..MAGIC.len() + NONCE]).ok()?;
        let tag = <[u8; TAG]>::try_from(&sealed[sealed.len() - TAG..]).ok()?;
        let mut data = sealed[MAGIC.len() + NONCE..sealed.len() - TAG].to_vec();
        let cipher = Xaes256Gcm::new_from_slice(self.seal.as_ref()).ok()?;
        let aad = aad(purpose);
        if cipher
            .decrypt_inout_detached(
                &xaes_256_gcm::Nonce::from(nonce),
                &aad,
                (&mut data[..]).into(),
                &tag.into(),
            )
            .is_err()
        {
            data.zeroize();
            return None;
        }
        Some(data)
    }
}

/// Whether [password] opens the folder of the first format whose `key.json`
/// is [value]: its check, as the first format made it. Slow on purpose, like
/// [Keys::derive]. Nothing of such a folder is opened; this only keeps a
/// wrong password from replacing it.
pub fn older_password_matches(password: &str, value: &Value) -> Result<bool, String> {
    if !Recipe::is_older(value) {
        return Ok(false);
    }
    let recipe = Recipe::read(value).ok_or("key.json does not read")?;
    let master = Keys::master(password, &recipe)?;
    let mut name = Zeroizing::new([0u8; 32]);
    hkdf::Hkdf::<Sha256>::new(None, master.as_ref())
        .expand(b"lumtub sync v1 name", name.as_mut())
        .expect("32 bytes is a valid HKDF length");
    let mut mac = <HmacSha256 as hmac::KeyInit>::new_from_slice(name.as_ref())
        .expect("HMAC takes a key of any length");
    mac.update(b"lumtub sync check");
    let check = hex(&mac.finalize().into_bytes()[..16]);
    Ok(check.len() == recipe.check.len()
        && check
            .bytes()
            .zip(recipe.check.bytes())
            .fold(0u8, |d, (x, y)| d | (x ^ y))
            == 0)
}

fn aad(purpose: &str) -> Vec<u8> {
    let mut aad = MAGIC.to_vec();
    aad.extend_from_slice(purpose.as_bytes());
    aad
}

/// SHA-256 of [data] in hex.
pub fn content_hash(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || text.len() > 256 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick() -> Recipe {
        Recipe {
            salt: vec![7; 16],
            memory: 8 * 1024,
            passes: 1,
            lanes: 1,
            check: String::new(),
        }
    }

    #[test]
    fn seals_and_opens_only_for_its_purpose() {
        let keys = Keys::derive("correct horse", &quick()).unwrap();
        let sealed = keys.seal("state", b"hello").unwrap();
        assert_eq!(keys.open("state", &sealed).unwrap(), b"hello");
        assert!(keys.open("blob", &sealed).is_none());
        let mut changed = sealed.clone();
        changed[20] ^= 1;
        assert!(keys.open("state", &changed).is_none());
        let other = Keys::derive("wrong horse", &quick()).unwrap();
        assert!(other.open("state", &sealed).is_none());
        assert!(keys.open("state", b"LTS2").is_none());
        assert_eq!(sealed.len(), 4 + 24 + 5 + 16);
        assert!(sealed.starts_with(b"LTS2"));
    }

    #[test]
    fn seals_with_xaes_256_gcm() {
        // c2sp.org/XAES-256-GCM's test vectors, through the same cipher.
        let cases: [(&[u8; 32], &[u8], &str); 2] = [
            (
                &[1; 32],
                b"",
                "ce546ef63c9cc60765923609b33a9a1974e96e52daf2fcf7075e2271",
            ),
            (
                &[3; 32],
                b"c2sp.org/XAES-256-GCM",
                "986ec1832593df5443a179437fd083bf3fdb41abd740a21f71eb769d",
            ),
        ];
        for (key, aad, expected) in cases {
            let cipher = Xaes256Gcm::new_from_slice(key).unwrap();
            let nonce = xaes_256_gcm::Nonce::from(*b"ABCDEFGHIJKLMNOPQRSTUVWX");
            let mut sealed = b"XAES-256-GCM".to_vec();
            let tag = cipher
                .encrypt_inout_detached(&nonce, aad, (&mut sealed[..]).into())
                .unwrap();
            sealed.extend_from_slice(&tag);
            assert_eq!(hex(&sealed), expected);
        }
    }

    #[test]
    fn confirms_the_password_of_a_first_format_folder_without_opening_it() {
        // A first-format key.json, as the first format wrote it.
        let mut older = quick().to_json();
        older["v"] = json!(1);
        older.as_object_mut().unwrap().remove("aead");
        let recipe = Recipe::read(&older).unwrap();
        let master = Keys::master("pw", &recipe).unwrap();
        let mut name = [0u8; 32];
        hkdf::Hkdf::<Sha256>::new(None, master.as_ref())
            .expand(b"lumtub sync v1 name", &mut name)
            .unwrap();
        let mut mac = <HmacSha256 as hmac::KeyInit>::new_from_slice(&name).unwrap();
        mac.update(b"lumtub sync check");
        older["check"] = json!(hex(&mac.finalize().into_bytes()[..16]));
        assert!(Recipe::is_older(&older));
        assert!(Recipe::from_json(&older).is_none());
        assert_eq!(older_password_matches("pw", &older), Ok(true));
        assert_eq!(older_password_matches("pW", &older), Ok(false));
        assert!(!Recipe::is_older(&quick().to_json()));
    }

    #[test]
    fn a_wrong_password_fails_the_check() {
        let mut recipe = quick();
        recipe.check = Keys::derive("pw", &recipe).unwrap().check();
        let back = Recipe::from_json(&recipe.to_json()).unwrap();
        assert!(Keys::derive("pw", &back).unwrap().matches(&back));
        assert!(!Keys::derive("pW", &back).unwrap().matches(&back));
        let master = Keys::master("pw", &back).unwrap();
        assert!(Keys::from_master(&master).matches(&back));
    }

    #[test]
    fn refuses_costly_recipes() {
        let mut recipe = quick();
        recipe.memory = 4 << 20;
        assert!(Recipe::from_json(&recipe.to_json()).is_none());
        assert!(Recipe::from_json(&json!({"v": 1})).is_none());
        assert!(Recipe::from_json(&json!({"v": 2})).is_none());
    }

    #[test]
    fn blob_names_hide_the_hash() {
        let keys = Keys::derive("pw", &quick()).unwrap();
        let hash = content_hash(b"picture");
        let name = keys.blob_name(&hash);
        assert_eq!(name.len(), 32);
        assert_ne!(&hash[..32], name);
        assert_eq!(name, keys.blob_name(&hash));
    }
}
