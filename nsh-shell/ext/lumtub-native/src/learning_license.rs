//! The learning pack's licence check (lib/learning/license.dart,
//! ed25519.dart, device_id.dart): the same codes, receipts and signed
//! dictionary sums, so a code bought for the Flutter build works here.
//! Codes made since December 2026 (`LT2.`), receipts (`LA2.`) and the
//! dictionary sums are Ed448, checked by the core; the Ed25519 codes sold
//! before (`LT1.`) and the receipts kept by older versions (`LA1.`) are
//! still taken. Nothing is sent anywhere by the check itself.

use sha2::{Digest, Sha256};

use lumtub_net::signing::lumtub_ed448_verify;

/// The author's Ed25519 public key, for LT1 codes.
const KEY: [u8; 32] = [
    92, 203, 159, 16, 74, 151, 175, 115, 174, 26, 30, 150, 154, 75, 64, 178, 245, 5, 87, 31, 181,
    23, 50, 133, 133, 226, 91, 128, 111, 232, 16, 148,
];

/// The author's Ed448 public key, for LT2 codes, activation receipts and
/// the dictionary sums.
const KEY_448: [u8; 57] = [
    123, 185, 71, 88, 26, 230, 27, 94, 139, 36, 25, 242, 13, 10, 64, 1, 245, 47, 92, 142, 107, 43,
    150, 111, 246, 58, 249, 59, 102, 90, 94, 188, 251, 165, 72, 241, 128, 56, 121, 64, 66, 6, 4, 5,
    73, 72, 233, 77, 8, 110, 217, 74, 175, 26, 191, 72, 128,
];

const CODE_V1: &str = "LT1.";
const CODE_V2: &str = "LT2.";
const CODE_CONTEXT_V1: &[u8] = b"lumtub-license-v1\n";
const CODE_CONTEXT_V2: &[u8] = b"lumtub-license-v2\n";
const RECEIPT_V1: &str = "LA1.";
const RECEIPT_V2: &str = "LA2.";
const RECEIPT_CONTEXT_V1: &[u8] = b"lumtub-activation-v1\n";
const RECEIPT_CONTEXT_V2: &[u8] = b"lumtub-activation-v2\n";
const SUMS_CONTEXT: &[u8] = b"lumtub-learning-sums-v2\n";

/// The signature file beside the published SHA256SUMS.
pub(crate) const SUMS_SIGNATURE: &str = "SHA256SUMS.ed448.sig";

/// The keys a check is made against; the author's, except in tests.
#[derive(Clone, Copy)]
pub(crate) struct Keys {
    ed25519: [u8; 32],
    ed448: [u8; 57],
}

pub(crate) const AUTHOR: Keys = Keys {
    ed25519: KEY,
    ed448: KEY_448,
};

/// A learning pack licence: who it was made for and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct License {
    /// The buyer's name as they gave it.
    pub name: String,
    pub issued: String,
    /// The code as it was entered, kept to check again at the next start.
    pub code: String,
}

impl License {
    /// The code's id: how the licence server keeps its devices and names
    /// a code in its list of revoked ones.
    pub fn id(&self) -> String {
        hex(&Sha256::digest(self.code.as_bytes()))[..32].to_owned()
    }

    /// The licence in `text`, or none when it is not one signed by the
    /// author. Spaces and line breaks a message app adds are ignored.
    pub fn parse(text: &str) -> Option<License> {
        License::parse_with(text, &AUTHOR)
    }

    pub(crate) fn parse_with(text: &str, keys: &Keys) -> Option<License> {
        let code: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let newer = code.starts_with(CODE_V2);
        if !newer && !code.starts_with(CODE_V1) {
            return None;
        }
        let context = if newer {
            CODE_CONTEXT_V2
        } else {
            CODE_CONTEXT_V1
        };
        let fields = signed_fields(&code[CODE_V1.len()..], context, newer, keys)?;
        if fields.get("p")?.as_str() != Some("learn") {
            return None;
        }
        let text = |name: &str| match fields.get(name) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        Some(License {
            name: text("n").trim().to_owned(),
            issued: text("d"),
            code,
        })
    }
}

/// The JSON fields of `payload.signature` when its signature holds under
/// `context`.
fn signed_fields(
    parts: &str,
    context: &[u8],
    newer: bool,
    keys: &Keys,
) -> Option<serde_json::Map<String, serde_json::Value>> {
    let (payload, signature) = parts.split_once('.')?;
    if signature.contains('.') {
        return None;
    }
    let payload = base64_url(payload)?;
    let signature = base64_url(signature)?;
    let message = [context, &payload].concat();
    let holds = if newer {
        ed448_holds(&keys.ed448, &message, &signature)
    } else {
        ed25519_holds(&keys.ed25519, &message, &signature)
    };
    if !holds {
        return None;
    }
    match serde_json::from_slice(&payload).ok()? {
        serde_json::Value::Object(fields) => Some(fields),
        _ => None,
    }
}

fn ed448_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    // SAFETY: Each pointer points to its length of readable bytes, which
    // the call only reads.
    unsafe {
        lumtub_ed448_verify(
            key.as_ptr(),
            key.len(),
            message.as_ptr(),
            message.len(),
            signature.as_ptr(),
            signature.len(),
        ) == 1
    }
}

fn ed25519_holds(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (<[u8; 32]>::try_from(key), <[u8; 64]>::try_from(signature))
    else {
        return false;
    };
    ed25519_dalek::VerifyingKey::from_bytes(&key).is_ok_and(|key| {
        key.verify_strict(message, &ed25519_dalek::Signature::from_bytes(&signature))
            .is_ok()
    })
}

/// The day (seconds since 1970) an activation receipt says the server
/// last confirmed a code on a device, when it is signed and is for that
/// code and device. An Ed25519 receipt counts only when `kept`: one saved
/// by an earlier version, until the next check-in replaces it.
pub(crate) fn receipt_day(text: &str, code_id: &str, device: &str, kept: bool) -> Option<i64> {
    receipt_day_with(text, code_id, device, kept, &AUTHOR)
}

pub(crate) fn receipt_day_with(
    text: &str,
    code_id: &str,
    device: &str,
    kept: bool,
    keys: &Keys,
) -> Option<i64> {
    let newer = text.starts_with(RECEIPT_V2);
    if !newer && !(kept && text.starts_with(RECEIPT_V1)) {
        return None;
    }
    let context = if newer {
        RECEIPT_CONTEXT_V2
    } else {
        RECEIPT_CONTEXT_V1
    };
    let fields = signed_fields(&text[RECEIPT_V1.len()..], context, newer, keys)?;
    if fields.get("c")?.as_str() != Some(code_id) || fields.get("v")?.as_str() != Some(device) {
        return None;
    }
    parse_time(&match fields.get("t")? {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

/// The list of SHA-256 sums the learning pack's workflow publishes,
/// taken only when its Ed448 signature holds.
pub(crate) struct SignedSums(String);

impl SignedSums {
    /// `sums` when `signature` (base64) signs it, else none.
    pub fn verify(sums: &[u8], signature: &str) -> Option<SignedSums> {
        let signature = base64_std(signature.trim())?;
        let message = [SUMS_CONTEXT, sums].concat();
        if !ed448_holds(&KEY_448, &message, &signature) {
            return None;
        }
        String::from_utf8(sums.to_vec()).ok().map(SignedSums)
    }

    /// The SHA-256 sum listed for `name`.
    pub fn of(&self, name: &str) -> Option<String> {
        self.0.lines().find_map(|line| {
            let (sum, rest) = line.split_at_checked(64)?;
            if !sum.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return None;
            }
            let rest = rest.strip_prefix(' ')?;
            let listed = rest.strip_prefix([' ', '*']).unwrap_or(rest);
            (listed.trim_end() == name).then(|| sum.to_owned())
        })
    }
}

/// This installation, as the licence server counts it: a random id made
/// once and kept in `data`, hashed before it leaves the computer. Nothing
/// is read from the hardware or the system. 32 hex digits.
pub(crate) fn device_id(data: &std::path::Path) -> String {
    let file = data.join("device-id");
    let mut raw = std::fs::read_to_string(&file)
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    if raw.is_empty() {
        raw = lumtub_platform::vault::random(16)
            .map(|bytes| hex(&bytes))
            .unwrap_or_default();
        let _ = std::fs::create_dir_all(data);
        let _ = std::fs::write(&file, &raw);
    }
    hex(&Sha256::digest(format!("lumtub-device-v1:{raw}")))[..32].to_owned()
}

/// What the device list shows for this computer: the system only, never
/// its name.
pub(crate) fn device_label() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "ios") {
        "iOS"
    } else {
        "Linux"
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Base64 in the URL alphabet, with or without its padding.
fn base64_url(text: &str) -> Option<Vec<u8>> {
    decode(text.trim_end_matches('='), |c| match c {
        b'-' => Some(62),
        b'_' => Some(63),
        _ => letter(c),
    })
}

/// Base64 in the standard alphabet.
fn base64_std(text: &str) -> Option<Vec<u8>> {
    decode(text.trim_end_matches('='), |c| match c {
        b'+' => Some(62),
        b'/' => Some(63),
        _ => letter(c),
    })
}

fn letter(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        _ => None,
    }
}

fn decode(text: &str, value: impl Fn(u8) -> Option<u8>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0);
    for c in text.bytes() {
        bits = bits << 6 | u32::from(value(c)?);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    // A leftover of one sextet is no whole byte.
    (text.len() % 4 != 1).then_some(out)
}

/// An ISO 8601 date, with or without a time and zone, as seconds since
/// 1970 (a bare date is read as UTC).
pub(crate) fn parse_time(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, time) = text.split_once(['T', ' ']).unwrap_or((text, ""));
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut seconds = days * 86_400;
    if !time.is_empty() {
        let clock = time.trim_end_matches('Z');
        let (clock, offset) = match clock.rfind(['+', '-']) {
            Some(at) if at > 0 => (&clock[..at], Some(&clock[at..])),
            _ => (clock, None),
        };
        let mut fields = clock.split(':');
        let hours: i64 = fields.next()?.parse().ok()?;
        let minutes: i64 = fields.next().map_or(Some(0), |m| m.parse().ok())?;
        let secs: f64 = fields.next().map_or(Some(0.0), |s| s.parse().ok())?;
        seconds += hours * 3600 + minutes * 60 + secs as i64;
        if let Some(offset) = offset {
            let sign = if offset.starts_with('-') { -1 } else { 1 };
            let mut zone = offset[1..].split(':');
            let h: i64 = zone.next()?.parse().ok()?;
            let m: i64 = zone.next().map_or(Some(0), |m| m.parse().ok())?;
            seconds -= sign * (h * 3600 + m * 60);
        }
    }
    Some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "LT1.eyJuIjoiSmF5IEV4YW1wbGUiLCJwIjoibGVhcm4iLCJkIjoiMjAyNi0xMS0yMCJ9.K_ZBIyNpn-gFlz4yVnU7WQfOU_93o9OFgLIBUXceMwGY92TqVAAuHesfCRUjM_XOoUEqPA2hh_-7f2x4wc_kBQ";
    const OTHER: &str = "LT1.eyJuIjoiSmF5IiwicCI6Im90aGVyIiwiZCI6IjIwMjYtMTEtMjAifQ.YO1lbd-051i6oiTkncF_3HkHMyK5Y1wyV3MhSv9i4CIBQsancuCal9_gzu1p-u_aBlZVCP1ArpdE8sJqZdVmBw";
    const TEST_KEY: [u8; 32] = [
        3, 161, 7, 191, 243, 206, 16, 190, 29, 112, 221, 24, 231, 75, 192, 153, 103, 228, 214, 48,
        155, 165, 13, 95, 29, 220, 134, 100, 18, 85, 49, 184,
    ];
    const KEY448: [u8; 57] = [
        132, 107, 125, 201, 251, 230, 155, 78, 168, 111, 215, 244, 51, 201, 7, 128, 24, 140, 174,
        235, 80, 135, 21, 89, 123, 183, 228, 203, 59, 117, 151, 109, 35, 164, 254, 192, 227, 73,
        142, 178, 116, 189, 182, 85, 125, 84, 123, 78, 139, 203, 74, 208, 207, 41, 162, 188, 128,
    ];
    const CODE2: &str = "LT2.eyJuIjoiSmF5IEV4YW1wbGUiLCJwIjoibGVhcm4iLCJkIjoiMjAyNi0xMi0wNSIsIm0iOjV9.8A5AGKrNf-a23rxT4PrRUJsIg_B-Zh34hXykzmcwV0Rvz2VyMfrQGUZPdcG_R07IDY1AP58JRPAAEN4ebWl8hH8ejAIChZ8SdYjlvNdMjuzP3vLvWcdkl7IBB_v-TZMWC6pHT6W91dTPsvCrJGWi2RoA";
    const RECEIPT1: &str = "LA1.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMS0yMSJ9.VHJam8_1fGVgC_dDkL-3TiCYf8C17rdDd9R8mVG0-5cwNRo7yFmNdiWQfErXpUSecmdRY6l4ZWkf_R7Ij1KZBw";
    const RECEIPT2: &str = "LA2.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMi0wNSJ9.dRqMoFeZ3RksczSQkRump6Bgk0zSkC1ZkgZBbnXNNlNznI-ri-BwnHUGYJbIFvJsfRvflhkOWVKA8S1jOfp_hbb7WPGgOElDOSUSYzqksiMaeKglHzH49eWiytXNI0PGoxxEcN1gvHSOfbyNZkLI7x0A";
    const CROSSED: &str = "LA2.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMi0wNSJ9.dH9Ck3mU9CyYu1bcfBWcN9AhMh33HaJWxK2zWXyHn_zM12VqXITjRrsoaLqAjIloO7928jddfeSABrQFKrcpoi9xazdoNy2cpYzs6HVbL8Su6Gx_rM_pOsohx9d3BWQJ8xjTozB72s4zSYqL3tzB5ykA";
    const KEY1: [u8; 32] = [
        20, 8, 140, 165, 60, 26, 206, 148, 234, 252, 228, 161, 119, 136, 152, 186, 144, 179, 30,
        117, 254, 110, 148, 214, 83, 62, 77, 48, 233, 223, 170, 60,
    ];
    const OTHER2: &str = "LT2.eyJuIjoiSmF5IiwicCI6Im90aGVyIiwiZCI6IjIwMjYtMTItMDUifQ.FNsQIA3WHW73PDHL7Rvd9t00wvmmGEUWlHWs5cP0ju4rw7YQhUOBYbZUOWIzLqyvejYAYV_7rNUAp4zyyU6tP2Cqy2rfw3N6EvTvaTK30A7BbJKjcGksUEvDL9j5VjWT97ks8r1RmTkXtuCTMAIUSwUA";

    fn test_keys() -> Keys {
        Keys {
            ed25519: TEST_KEY,
            ed448: KEY448,
        }
    }

    fn from_hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    const CODE_ID: &str = "0123456789abcdef0123456789abcdef";
    const DEVICE: &str = "fedcba9876543210fedcba9876543210";

    #[test]
    fn rfc_8032_vectors_verify() {
        let key = from_hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let signature = from_hex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        assert!(ed25519_holds(&key, b"", &signature));
        let key = from_hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
        let signature = from_hex(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        assert!(ed25519_holds(&key, &[0x72], &signature));
        assert!(!ed25519_holds(&key, &[0x73], &signature));
        let mut bent = signature;
        bent[63] ^= 1;
        assert!(!ed25519_holds(&key, &[0x72], &bent));
    }

    #[test]
    fn a_license_signed_by_the_key_is_read_with_the_line_breaks_a_chat_app_adds() {
        let spaced = format!("  {}\n{} ", &GOOD[..40], &GOOD[40..]);
        let license = License::parse_with(&spaced, &test_keys()).unwrap();
        assert_eq!(license.name, "Jay Example");
        assert_eq!(license.issued, "2026-11-20");
        assert_eq!(license.id().len(), 32);
        assert!(license.id().bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn changed_foreign_or_other_product_codes_are_refused() {
        let keys = test_keys();
        assert!(License::parse_with(&GOOD.replacen("SmF5", "SmF6", 1), &keys).is_none());
        assert!(License::parse(GOOD).is_none());
        assert!(License::parse_with(OTHER, &keys).is_none());
        assert!(License::parse_with("hello", &keys).is_none());
        assert!(License::parse_with("LT1.!!!.???", &keys).is_none());
    }

    #[test]
    fn an_ed25519_receipt_counts_only_for_its_code_and_device_when_kept() {
        let keys = Keys {
            ed25519: KEY1,
            ed448: KEY448,
        };
        assert_eq!(
            receipt_day_with(RECEIPT1, CODE_ID, DEVICE, false, &keys),
            None
        );
        let day = parse_time("2026-11-21");
        assert!(day.is_some());
        assert_eq!(
            receipt_day_with(RECEIPT1, CODE_ID, DEVICE, true, &keys),
            day
        );
        let zeros = "0".repeat(32);
        assert_eq!(
            receipt_day_with(RECEIPT1, CODE_ID, &zeros, true, &keys),
            None
        );
        let ones = "1".repeat(32);
        assert_eq!(receipt_day_with(RECEIPT1, &ones, DEVICE, true, &keys), None);
        assert_eq!(receipt_day(RECEIPT1, CODE_ID, DEVICE, true), None);
        let bent = RECEIPT1.replacen("LA1.e", "LA1.f", 1);
        assert_eq!(receipt_day_with(&bent, CODE_ID, DEVICE, true, &keys), None);
    }

    #[test]
    fn ed448_codes_and_receipts_are_read() {
        let keys = test_keys();
        let license =
            License::parse_with(&format!(" {}\n{}", &CODE2[..50], &CODE2[50..]), &keys).unwrap();
        assert_eq!(license.name, "Jay Example");
        assert_eq!(license.issued, "2026-12-05");
        assert!(License::parse(CODE2).is_none());
        assert!(License::parse_with(&CODE2.replacen("SmF5", "SmF6", 1), &keys).is_none());
        assert!(License::parse_with(OTHER2, &keys).is_none());
        assert!(License::parse_with(&GOOD.replacen("LT1.", "LT2.", 1), &keys).is_none());
        assert!(License::parse_with(&CODE2.replacen("LT2.", "LT1.", 1), &keys).is_none());
        let day = parse_time("2026-12-05");
        assert_eq!(
            receipt_day_with(RECEIPT2, CODE_ID, DEVICE, false, &keys),
            day
        );
        assert_eq!(
            receipt_day_with(RECEIPT2, CODE_ID, &"0".repeat(32), false, &keys),
            None
        );
        assert_eq!(receipt_day(RECEIPT2, CODE_ID, DEVICE, false), None);
        assert_eq!(
            receipt_day_with(CROSSED, CODE_ID, DEVICE, false, &keys),
            None
        );
    }

    #[test]
    fn times_are_read_as_dart_reads_them() {
        assert_eq!(parse_time("1970-01-02"), Some(86_400));
        assert_eq!(parse_time("2026-12-05T10:00:00Z"), Some(1_796_464_800));
        assert_eq!(parse_time("2026-12-05T10:00:00+02:00"), Some(1_796_457_600));
        assert_eq!(parse_time("later"), None);
    }

    #[test]
    fn signed_sums_list_a_file_by_its_name() {
        let sums = SignedSums(format!(
            "{} en-ecdict.sqlite.gz\n{} *ja-jmdict.tsv.gz\n",
            "a".repeat(64),
            "b".repeat(64)
        ));
        assert_eq!(sums.of("en-ecdict.sqlite.gz"), Some("a".repeat(64)));
        assert_eq!(sums.of("ja-jmdict.tsv.gz"), Some("b".repeat(64)));
        assert_eq!(sums.of("zh-cedict.txt.gz"), None);
        assert!(SignedSums::verify(b"x", "AAAA").is_none());
    }

    #[test]
    fn a_device_id_is_kept_and_hashed() {
        let folder = std::env::temp_dir().join(format!("lumtub-device-{}", std::process::id()));
        let first = device_id(&folder);
        assert_eq!(first.len(), 32);
        assert_eq!(first, device_id(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
