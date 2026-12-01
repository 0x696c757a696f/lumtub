//! Rules a certificate chain must pass on top of an authority list:
//! YouTube's and Google's own hosts must chain through one of Google's own
//! keys (the "google" key pins Chromium ships, roots/google-pins.txt), and
//! with 限制 CA 信任范围 no certificate authority of a restricted
//! jurisdiction may appear anywhere in the chain, as root, intermediate or
//! cross-signed copy. Such an authority is known by the country in its
//! subject and by its key: the keys of every root of those countries in
//! Mozilla's and Chrome's lists, so a copy of one under another name is
//! caught too.
//!
//! A key is matched wherever it sits in the verified chain, so a root
//! cross-signed by another (GTS Root R1 under GlobalSign) still counts,
//! and an extra certificate a server sends that is not part of the chain
//! counts for nothing.
//!
//! The pins carry the date Chromium last changed them and are enforced for
//! [LIFETIME] after it: an app left without updates for longer falls back
//! to its authority list alone instead of losing YouTube should Google move
//! to new keys.

use rustls::pki_types::TrustAnchor;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use std::time::Duration;
use webpki::VerifiedPath;

/// How long pins are enforced after Chromium's list was last changed.
pub const LIFETIME: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The jurisdictions whose certificate authorities are refused, as ISO 3166
/// country codes; none refuses nothing. The app chooses them (限制 CA 信任
/// 范围: groups by threat model, or the user's own list), so they say where
/// an authority is, not that it misbehaved.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Restrict(&'static Restricted);

impl Default for Restrict {
    fn default() -> Self {
        Restrict::OFF
    }
}

#[derive(PartialEq, Eq, Hash, Debug)]
pub struct Restricted {
    countries: Vec<String>,
    /// The keys of every root in Mozilla's and Chrome's lists of those
    /// countries.
    keys: Vec<[u8; 32]>,
}

/// Every list asked for so far; settings change seldom, so each distinct
/// one is kept for the life of the app.
static KNOWN: std::sync::Mutex<Vec<&'static Restricted>> = std::sync::Mutex::new(Vec::new());

impl Restrict {
    pub const OFF: Restrict = Restrict(&Restricted {
        countries: Vec::new(),
        keys: Vec::new(),
    });

    /// [countries] as codes: two letters each, any case; anything else is
    /// left out.
    pub fn new<S: AsRef<str>>(countries: &[S]) -> Restrict {
        let mut list: Vec<String> = countries
            .iter()
            .map(|c| c.as_ref().trim().to_ascii_uppercase())
            .filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()))
            .collect();
        list.sort();
        list.dedup();
        if list.is_empty() {
            return Restrict::OFF;
        }
        let mut known = KNOWN.lock().expect("lock poisoned by a panic");
        if let Some(found) = known.iter().find(|r| r.countries == list) {
            return Restrict(found);
        }
        let keys = keys_of(&list);
        let leaked: &'static Restricted = Box::leak(Box::new(Restricted {
            countries: list,
            keys,
        }));
        known.push(leaked);
        Restrict(leaked)
    }

    pub fn is_off(self) -> bool {
        self.0.countries.is_empty()
    }

    pub fn countries(self) -> &'static [String] {
        &self.0.countries
    }

    /// Whether [country] is one of the restricted.
    pub fn has(self, country: &str) -> bool {
        self.0.countries.iter().any(|c| c == country)
    }

    pub fn keys(self) -> &'static [[u8; 32]] {
        &self.0.keys
    }
}

impl<'de> serde::Deserialize<'de> for Restrict {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let list = Option::<Vec<String>>::deserialize(d)?.unwrap_or_default();
        Ok(Restrict::new(&list))
    }
}

fn keys_of(countries: &[String]) -> Vec<[u8; 32]> {
    let mut keys: Vec<[u8; 32]> = crate::roots::every_anchor()
        .filter(|a| country(a.subject.as_ref()).is_some_and(|c| countries.contains(&c)))
        .map(anchor_key)
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pins {
    /// SHA-256 of each subjectPublicKeyInfo, one of which must be in the chain.
    pub keys: Vec<[u8; 32]>,
    /// Keys none of which may be in the chain.
    pub bad: Vec<[u8; 32]>,
    /// Hosts pinned with all their subdomains.
    pub hosts: Vec<String>,
    /// Seconds since 1970 after which the pins are no longer enforced.
    pub until: u64,
}

fn hex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

impl Pins {
    /// Reads the format update-pins.sh writes; lines that do not read are
    /// left out.
    pub fn from_text(text: &str) -> Pins {
        let mut pins = Pins {
            keys: Vec::new(),
            bad: Vec::new(),
            hosts: Vec::new(),
            until: 0,
        };
        for line in text.lines() {
            let mut words = line.split_whitespace();
            match (words.next(), words.next()) {
                (Some("updated"), Some(at)) => {
                    pins.until = at
                        .parse::<u64>()
                        .unwrap_or(0)
                        .saturating_add(LIFETIME.as_secs());
                }
                (Some("pin"), Some(hash)) => pins.keys.extend(hex32(hash)),
                (Some("bad"), Some(hash)) => pins.bad.extend(hex32(hash)),
                (Some("host"), Some(host)) => pins.hosts.push(host.to_ascii_lowercase()),
                _ => {}
            }
        }
        pins
    }

    /// Whether [host] is pinned at [now] (seconds since 1970).
    pub fn covers(&self, host: &str, now: u64) -> bool {
        if now >= self.until || self.keys.is_empty() {
            return false;
        }
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.hosts.iter().any(|pinned| {
            host == *pinned
                || host
                    .strip_suffix(pinned.as_str())
                    .is_some_and(|rest| rest.ends_with('.'))
        })
    }

    /// Why [keys] (the SHA-256 of every key in a verified chain) do not
    /// pass, or None when they do.
    fn refuse(&self, keys: &[[u8; 32]]) -> Option<Refusal> {
        if keys.iter().any(|k| self.bad.contains(k)) {
            return Some(Refusal::BadKey);
        }
        if !keys.iter().any(|k| self.keys.contains(k)) {
            return Some(Refusal::NotPinned);
        }
        None
    }
}

/// Google's pins, built into the app.
pub static GOOGLE: LazyLock<Pins> =
    LazyLock::new(|| Pins::from_text(include_str!("../roots/google-pins.txt")));

/// [base] with what the signed trust policy (crate::trust_policy) adds at
/// [now]: more Google keys and a later end. Only Google's built-in pins take
/// the policy's additions.
pub fn with_policy(base: &'static Pins, now: u64) -> std::borrow::Cow<'static, Pins> {
    if !std::ptr::eq(base, &*GOOGLE) {
        return std::borrow::Cow::Borrowed(base);
    }
    let keys = crate::trust_policy::google_keys(now);
    let until = crate::trust_policy::pins_until(now).filter(|until| *until > base.until);
    if keys.is_empty() && until.is_none() {
        return std::borrow::Cow::Borrowed(base);
    }
    let mut pins = base.clone();
    for key in keys {
        if !pins.keys.contains(&key) && !pins.bad.contains(&key) {
            pins.keys.push(key);
        }
    }
    if let Some(until) = until {
        pins.until = until;
    }
    std::borrow::Cow::Owned(pins)
}

/// Google's pins in force at [now].
pub fn google(now: u64) -> std::borrow::Cow<'static, Pins> {
    with_policy(&GOOGLE, now)
}

/// Why a chain was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// No key of the host's pins is in the chain.
    NotPinned,
    /// A key the pins refuse is in the chain.
    BadKey,
    /// A certificate authority of a restricted country is in the chain.
    Country(String),
    /// The key of a restricted country's root is in the chain.
    Restricted,
    /// The certificate fails Certificate Transparency.
    Transparency(String),
    /// A key the signed trust policy distrusts is in the chain.
    Distrusted,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotPinned | Refusal::BadKey => write!(
                f,
                "certificate pinning: not issued by Google's own certificate authorities; \
                 the connection may be intercepted"
            ),
            Refusal::Country(country) => write!(
                f,
                "restricted CA trust: a certificate authority from {country} is in the chain"
            ),
            Refusal::Transparency(reason) => {
                write!(f, "certificate transparency: {reason}")
            }
            Refusal::Distrusted => write!(
                f,
                "distrusted key: a key the trust policy distrusts is in the chain"
            ),
            Refusal::Restricted => write!(
                f,
                "restricted CA trust: the key of a restricted certificate authority is in the chain"
            ),
        }
    }
}

/// The [Refusal] as an error rustls can carry.
#[derive(Debug)]
pub struct Refused(pub Refusal);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Refused {}

/// Certificate Transparency for one connection: the server's certificate
/// and the log list it is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Transparency<'a> {
    pub logs: &'a crate::ct::Logs,
    pub certificate: &'a [u8],
    /// Seconds since 1970.
    pub now: u64,
}

/// The checks one connection's chain must pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rules<'a> {
    pub pins: Option<&'a Pins>,
    pub restrict: Restrict,
    pub transparency: Option<Transparency<'a>>,
    /// SHA-256 of keys no certificate in the chain may hold.
    pub distrust: &'a [[u8; 32]],
}

impl Rules<'_> {
    pub fn is_empty(&self) -> bool {
        self.pins.is_none()
            && self.restrict.is_off()
            && self.transparency.is_none()
            && self.distrust.is_empty()
    }

    /// Why [path] does not pass, or None when it does.
    pub fn refuse(&self, path: &VerifiedPath<'_>) -> Option<Refusal> {
        let anchor = path.anchor();
        let subjects = path
            .intermediate_certificates()
            .map(|c| c.subject())
            .chain([anchor.subject.as_ref()]);
        for subject in subjects {
            if let Some(country) = country(subject)
                && self.restrict.has(&country)
            {
                return Some(Refusal::Country(country));
            }
        }
        let authorities: Vec<[u8; 32]> = path
            .intermediate_certificates()
            .map(|c| hash(c.subject_public_key_info().as_ref()))
            .chain([anchor_key(anchor)])
            .collect();
        let leaf = hash(path.end_entity().subject_public_key_info().as_ref());
        if authorities
            .iter()
            .chain([&leaf])
            .any(|k| self.distrust.contains(k))
        {
            return Some(Refusal::Distrusted);
        }
        let restricted = self.restrict.keys();
        if authorities.iter().any(|k| restricted.contains(k)) {
            return Some(Refusal::Restricted);
        }
        if let Some(ct) = self.transparency {
            // The key that signed the certificate: the first intermediate's,
            // or the root's when the root issued it directly.
            let issuer = match path.intermediate_certificates().next() {
                Some(cert) => cert.subject_public_key_info().as_ref().to_vec(),
                None => anchor_spki(anchor),
            };
            let lifetime = crate::ct::lifetime(ct.certificate).unwrap_or(u64::MAX);
            if let Some(reason) =
                crate::ct::refuse(ct.certificate, lifetime, &issuer, ct.logs, ct.now)
            {
                return Some(Refusal::Transparency(reason));
            }
        }
        let pins = self.pins?;
        let mut keys = authorities;
        keys.push(leaf);
        pins.refuse(&keys)
    }
}

fn hash(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The SHA-256 of a trust anchor's subjectPublicKeyInfo, which rustls keeps
/// without its outer SEQUENCE.
pub fn anchor_key(anchor: &TrustAnchor<'_>) -> [u8; 32] {
    hash(&anchor_spki(anchor))
}

/// A trust anchor's subjectPublicKeyInfo with its outer SEQUENCE.
pub fn anchor_spki(anchor: &TrustAnchor<'_>) -> Vec<u8> {
    let inner = anchor.subject_public_key_info.as_ref();
    let mut der = vec![0x30];
    let len = inner.len();
    if len < 0x80 {
        der.push(len as u8);
    } else {
        let bytes: Vec<u8> = len
            .to_be_bytes()
            .into_iter()
            .skip_while(|b| *b == 0)
            .collect();
        der.push(0x80 | bytes.len() as u8);
        der.extend(bytes);
    }
    der.extend_from_slice(inner);
    der
}

/// The countryName of a certificate's subject (its DER contents), upper
/// case, if it has one.
pub fn country(subject: &[u8]) -> Option<String> {
    // AttributeTypeAndValue: OID 2.5.4.6, then a PrintableString or
    // UTF8String of two letters.
    const OID: &[u8] = &[0x06, 0x03, 0x55, 0x04, 0x06];
    let at = subject.windows(OID.len()).position(|w| w == OID)? + OID.len();
    let rest = subject.get(at..)?;
    match rest {
        [0x13 | 0x0c, 2, a, b, ..] if a.is_ascii_alphabetic() && b.is_ascii_alphabetic() => {
            Some(String::from_utf8_lossy(&[*a, *b]).to_ascii_uppercase())
        }
        _ => None,
    }
}

/// The checks as JSON for the TLS outside the core (yt-dlp's plugin):
/// `{"hosts": [...], "keys": [hex...], "bad": [hex...], "until": seconds,
/// "distrust": [hex...], "restricted": [hex...]}`. No keys once they have
/// expired, or when not [pinned] (the system's store); `distrust` is the
/// trust policy's, `restricted` the keys of [restrict]'s roots.
pub fn json(now: u64, pinned: bool, restrict: Restrict) -> serde_json::Value {
    let pins = google(now);
    let hex = |keys: &[[u8; 32]]| -> Vec<String> {
        keys.iter()
            .map(|k| k.iter().map(|b| format!("{b:02x}")).collect())
            .collect()
    };
    let live = pinned && now < pins.until;
    serde_json::json!({
        "hosts": pins.hosts,
        "keys": if live { hex(&pins.keys) } else { Vec::new() },
        "bad": hex(&pins.bad),
        "until": pins.until,
        "distrust": hex(&crate::trust_policy::distrusted()),
        "restricted": hex(restrict.keys()),
    })
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// [json] for now, pinned, no country restricted. Free it with
/// lumtub_string_free.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_tls_pins() -> *mut std::os::raw::c_char {
    crate::taste::give(json(now(), true, Restrict::OFF).to_string())
}

/// [json] for now: [pinned] unless the system's store is used, [countries]
/// the restricted codes separated by commas. Free it with
/// lumtub_string_free.
///
/// # Safety
/// [countries] points to [countries_len] readable bytes, or is null when
/// [countries_len] is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_tls_checks(
    pinned: bool,
    countries: *const u8,
    countries_len: usize,
) -> *mut std::os::raw::c_char {
    let text = if countries.is_null() || countries_len == 0 || countries_len > 4096 {
        ""
    } else {
        // SAFETY: `countries` points to `countries_len` readable bytes, per
        // this function's `# Safety`, and was checked not to be null.
        let bytes = unsafe { std::slice::from_raw_parts(countries, countries_len) };
        std::str::from_utf8(bytes).unwrap_or("")
    };
    let list: Vec<&str> = text.split(',').collect();
    crate::taste::give(json(now(), pinned, Restrict::new(&list)).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_googles_pins() {
        let pins = &*GOOGLE;
        assert!(pins.keys.len() >= 4, "{}", pins.keys.len());
        assert!(pins.hosts.contains(&"googlevideo.com".to_string()));
        assert!(pins.until > 1_790_000_000);
        // GTS Root R1, as Chromium lists it.
        assert!(pins.keys.contains(
            &hex32("871a9194f4eed5b312ff40c84c1d524aed2f778bbff25f138cf81f680a7adc67").unwrap()
        ));
    }

    #[test]
    fn covers_hosts_and_their_subdomains_until_the_pins_expire() {
        let pins = &*GOOGLE;
        let now = pins.until - 1;
        for host in [
            "youtube.com",
            "www.youtube.com",
            "rr3---sn-abc.googlevideo.com",
            "i.ytimg.com",
            "YT3.GGPHT.COM.",
            "www.googleapis.com",
            "accounts.google.com",
        ] {
            assert!(pins.covers(host, now), "{host}");
        }
        for host in [
            "notyoutube.com",
            "youtube.com.evil.example",
            "github.com",
            "sponsor.ajay.app",
            "",
        ] {
            assert!(!pins.covers(host, now), "{host}");
        }
        assert!(!pins.covers("www.youtube.com", pins.until));
    }

    #[test]
    fn the_anchor_key_of_gts_root_r1_matches_its_pin() {
        let gts = webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .filter_map(|c| webpki::anchor_from_trusted_cert(c).ok())
            .find(|a| {
                anchor_key(a)
                    == hex32("871a9194f4eed5b312ff40c84c1d524aed2f778bbff25f138cf81f680a7adc67")
                        .unwrap()
            });
        assert!(gts.is_some());
        assert_eq!(
            country(gts.unwrap().subject.as_ref()).as_deref(),
            Some("US")
        );
    }

    #[test]
    fn reads_the_country_of_a_subject() {
        // C=CN, O=x
        let subject = [
            0x31, 0x0b, 0x30, 0x09, 0x06, 0x03, 0x55, 0x04, 0x06, 0x13, 0x02, b'C', b'N', 0x31,
            0x0a, 0x30, 0x08, 0x06, 0x03, 0x55, 0x04, 0x0a, 0x0c, 0x01, b'x',
        ];
        assert_eq!(country(&subject).as_deref(), Some("CN"));
        assert_eq!(country(&subject[13..]), None);
    }

    #[test]
    fn restricted_keys_cover_the_mainland_and_hong_kong_roots() {
        // 12 mainland and 1 Hong Kong root in Mozilla's list on 2026-12-01;
        // Chrome's are a subset of the same keys.
        let china = Restrict::new(&["cn", "HK", " MO ", "zzz", ""]);
        assert_eq!(china.countries(), ["CN", "HK", "MO"]);
        assert!(china.keys().len() >= 13, "{}", china.keys().len());
        assert_eq!(Restrict::new(&["MO", "HK", "CN"]), china);
        let more = Restrict::new(&["CN", "HK", "MO", "TR"]);
        assert!(more.keys().len() > china.keys().len());
        assert!(Restrict::OFF.keys().is_empty());
        assert!(Restrict::new::<&str>(&[]).is_off());
        let us = Restrict::new(&["US"]);
        let gts =
            hex32("871a9194f4eed5b312ff40c84c1d524aed2f778bbff25f138cf81f680a7adc67").unwrap();
        assert!(us.keys().contains(&gts));
        assert!(!more.keys().contains(&gts));
        let read: Restrict = serde_json::from_str(r#"["hk","cn","mo"]"#).unwrap();
        assert_eq!(read, china);
        assert!(serde_json::from_str::<Restrict>("null").unwrap().is_off());
    }

    #[test]
    fn json_drops_keys_once_expired() {
        let pins = &*GOOGLE;
        let at = |now| {
            json(now, true, Restrict::OFF)["keys"]
                .as_array()
                .unwrap()
                .len()
        };
        assert!(at(pins.until - 1) > 0);
        assert_eq!(at(pins.until), 0);
        assert_eq!(
            json(pins.until - 1, false, Restrict::OFF)["keys"],
            serde_json::json!([])
        );
        let china = json(0, true, Restrict::new(&["CN"]));
        assert!(!china["restricted"].as_array().unwrap().is_empty());
    }
}
