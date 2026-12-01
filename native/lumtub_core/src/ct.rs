//! Certificate Transparency: a site certificate must carry signed
//! certificate timestamps (SCTs) from at least two logs of different
//! operators on Chrome's list (roots/ct-logs.txt, refreshed with the
//! lockfiles, or a newer one from the signed trust policy). A certificate
//! issued in secret, forged or mis-issued, has none, and one that has them
//! is public for anyone to find.
//!
//! The SCTs checked are those embedded in the certificate, which every
//! public authority adds; each is verified against its log's key over the
//! certificate's precertificate form. Only lists of the app's own are
//! checked (an authority added to the system may be private). A log list
//! older than [LIFETIME] is not enforced, so an app left without updates
//! does not refuse new logs it has never heard of.

use sha2::{Digest, Sha256};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

/// How long a log list is enforced after it was published.
pub const LIFETIME: Duration = Duration::from_secs(70 * 24 * 60 * 60);
/// SCTs from this many operators at least.
pub const OPERATORS: usize = 2;

/// The embedded-SCT extension (1.3.6.1.4.1.11129.2.4.2).
const SCT_OID: &[u8] = &[
    0x06, 0x0a, 0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x02,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Usable,
    Qualified,
    ReadOnly,
    Retired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    pub id: [u8; 32],
    pub operator: u32,
    pub state: State,
    /// Seconds since 1970 the log entered [state].
    pub since: u64,
    /// The log's subjectPublicKeyInfo.
    pub key: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Logs {
    /// Seconds since 1970 the list was published.
    pub updated: u64,
    pub logs: Vec<Log>,
}

fn hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

impl Logs {
    /// Reads the format update-ct-logs.sh writes; lines that do not read
    /// are left out.
    pub fn from_text(text: &str) -> Logs {
        let mut logs = Logs::default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["updated", at] => logs.updated = at.parse().unwrap_or(0),
                ["log", id, operator, state, since, key] => {
                    let state = match *state {
                        "usable" => State::Usable,
                        "qualified" => State::Qualified,
                        "readonly" => State::ReadOnly,
                        "retired" => State::Retired,
                        _ => continue,
                    };
                    let (Some(id), Ok(operator), Ok(since), Some(key)) =
                        (hex(id), operator.parse(), since.parse(), hex(key))
                    else {
                        continue;
                    };
                    let Ok(id) = <[u8; 32]>::try_from(id) else {
                        continue;
                    };
                    logs.logs.push(Log {
                        id,
                        operator,
                        state,
                        since,
                        key,
                    });
                }
                _ => {}
            }
        }
        logs
    }

    /// Whether the list is enforced at [now] (seconds since 1970).
    pub fn live(&self, now: u64) -> bool {
        !self.logs.is_empty() && now < self.updated.saturating_add(LIFETIME.as_secs())
    }

    fn find(&self, id: &[u8; 32]) -> Option<&Log> {
        self.logs.iter().find(|l| &l.id == id)
    }
}

static EMBEDDED: LazyLock<Arc<Logs>> =
    LazyLock::new(|| Arc::new(Logs::from_text(include_str!("../roots/ct-logs.txt"))));
static NEWER: RwLock<Option<Arc<Logs>>> = RwLock::new(None);

/// The log list in force: the embedded one, or a newer one from the
/// trust policy.
pub fn current() -> Arc<Logs> {
    let newer = NEWER.read().expect("lock poisoned by a panic").clone();
    match newer {
        Some(logs) if logs.updated > EMBEDDED.updated => logs,
        _ => EMBEDDED.clone(),
    }
}

/// Takes [logs] when they are newer than the embedded list.
pub fn use_newer(logs: Logs) {
    if logs.updated > EMBEDDED.updated && logs.logs.len() >= 10 {
        *NEWER.write().expect("lock poisoned by a panic") = Some(Arc::new(logs));
    }
}

/// One DER element of [der]: where it starts, where its contents start and
/// where it ends.
#[derive(Debug, Clone, Copy)]
struct Element {
    tag: u8,
    start: usize,
    content: usize,
    end: usize,
}

impl Element {
    /// The element at [at]; None when it runs past [der].
    fn read(der: &[u8], at: usize) -> Option<Element> {
        let tag = *der.get(at)?;
        let first = *der.get(at.checked_add(1)?)?;
        let mut content = at.checked_add(2)?;
        let length = if first & 0x80 == 0 {
            usize::from(first)
        } else {
            let count = usize::from(first & 0x7f);
            if count == 0 || count > 4 {
                return None;
            }
            let mut length = 0usize;
            for byte in der.get(content..content.checked_add(count)?)? {
                length = (length << 8) | usize::from(*byte);
            }
            content = content.checked_add(count)?;
            length
        };
        let end = content.checked_add(length)?;
        (end <= der.len()).then_some(Element {
            tag,
            start: at,
            content,
            end,
        })
    }

    /// The elements inside this one; None when one runs past it or there
    /// are more than 64 (a certificate's TBS and extension lists have far
    /// fewer).
    fn children(self, der: &[u8]) -> Option<Vec<Element>> {
        let mut out = Vec::new();
        let mut at = self.content;
        while at < self.end {
            let child = Element::read(der, at)?;
            if child.end > self.end || out.len() >= 64 {
                return None;
            }
            at = child.end;
            out.push(child);
        }
        Some(out)
    }

    fn whole(self, der: &[u8]) -> &[u8] {
        &der[self.start..self.end]
    }

    fn inside(self, der: &[u8]) -> &[u8] {
        &der[self.content..self.end]
    }
}

/// A DER header for [tag] and a body of [length] bytes.
fn header(tag: u8, length: usize) -> Vec<u8> {
    let mut out = vec![tag];
    if length < 0x80 {
        out.push(length as u8);
    } else {
        let bytes: Vec<u8> = length
            .to_be_bytes()
            .into_iter()
            .skip_while(|b| *b == 0)
            .collect();
        out.push(0x80 | bytes.len() as u8);
        out.extend(bytes);
    }
    out
}

/// A certificate's embedded SCT list and the precertificate form of its
/// TBSCertificate that logs sign: the same, less the SCT extension
/// (RFC 6962 section 3.2). None when it has no SCTs or does not read.
pub fn split(cert: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let certificate = Element::read(cert, 0)?;
    let tbs = Element::read(cert, certificate.content)?;
    if tbs.end > certificate.end {
        return None;
    }
    let fields = tbs.children(cert)?;
    let tagged = *fields.last().filter(|f| f.tag == 0xa3)?;
    let sequence = Element::read(cert, tagged.content)?;
    if sequence.tag != 0x30 || sequence.end != tagged.end {
        return None;
    }
    let mut kept = Vec::new();
    let mut list = None;
    for extension in sequence.children(cert)? {
        let inner = extension.children(cert)?;
        let is_sct = inner.first().is_some_and(|oid| oid.whole(cert) == SCT_OID);
        if !is_sct {
            kept.extend_from_slice(extension.whole(cert));
            continue;
        }
        // extnID, critical?, extnValue: an OCTET STRING holding an OCTET
        // STRING holding the TLS-encoded list.
        let value = *inner.last().filter(|v| v.tag == 0x04)?;
        let octets =
            Element::read(cert, value.content).filter(|o| o.tag == 0x04 && o.end == value.end)?;
        list = Some(octets.inside(cert).to_vec());
    }
    let list = list?;
    let mut extensions = header(0x30, kept.len());
    extensions.extend(kept);
    let mut wrapped = header(0xa3, extensions.len());
    wrapped.extend(extensions);
    let mut body = cert[tbs.content..tagged.start].to_vec();
    body.extend(wrapped);
    let mut precert = header(0x30, body.len());
    precert.extend(body);
    Some((list, precert))
}

/// Days from 1970-01-01 to the date [year]-[month]-[day] (proleptic
/// Gregorian).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// A UTCTime or GeneralizedTime as seconds since 1970.
fn time(element: Element, der: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(element.inside(der)).ok()?;
    let text = text.strip_suffix('Z')?;
    let (year, rest) = match element.tag {
        0x17 if text.len() == 12 => {
            let short: i64 = text.get(..2)?.parse().ok()?;
            (
                if short >= 50 {
                    1900 + short
                } else {
                    2000 + short
                },
                &text[2..],
            )
        }
        0x18 if text.len() == 14 => (text.get(..4)?.parse().ok()?, &text[4..]),
        _ => return None,
    };
    let field = |i: usize| -> Option<i64> { rest.get(i..i + 2)?.parse().ok() };
    let (month, day) = (field(0)?, field(2)?);
    let (hour, minute, second) = (field(4)?, field(6)?, field(8)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    Some(days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// How long a certificate is valid, notBefore to notAfter, in seconds.
pub fn lifetime(cert: &[u8]) -> Option<u64> {
    let certificate = Element::read(cert, 0)?;
    let tbs = Element::read(cert, certificate.content)?;
    let mut fields = tbs.children(cert)?;
    if fields.first().is_some_and(|f| f.tag == 0xa0) {
        fields.remove(0);
    }
    // serialNumber, signature, issuer, validity
    let validity = *fields.get(3).filter(|v| v.tag == 0x30)?;
    let times = validity.children(cert)?;
    let (from, to) = (time(*times.first()?, cert)?, time(*times.get(1)?, cert)?);
    u64::try_from(to.checked_sub(from)?).ok()
}

/// One SCT from a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sct {
    pub log: [u8; 32],
    /// Milliseconds since 1970.
    pub timestamp: u64,
    pub extensions: Vec<u8>,
    pub hash: u8,
    pub algorithm: u8,
    pub signature: Vec<u8>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }

    fn number(&mut self, n: usize) -> Option<u64> {
        Some(
            self.take(n)?
                .iter()
                .fold(0u64, |v, b| (v << 8) | u64::from(*b)),
        )
    }

    fn vector(&mut self, n: usize) -> Option<&'a [u8]> {
        let length = usize::try_from(self.number(n)?).ok()?;
        self.take(length)
    }
}

/// One SCT (RFC 6962 section 3.2); None unless it is a v1 one that reads.
fn sct(item: &[u8]) -> Option<Sct> {
    let mut r = Reader(item);
    if r.number(1)? != 0 {
        return None;
    }
    let log = <[u8; 32]>::try_from(r.take(32)?).ok()?;
    let timestamp = r.number(8)?;
    let extensions = r.vector(2)?.to_vec();
    let hash = u8::try_from(r.number(1)?).ok()?;
    let algorithm = u8::try_from(r.number(1)?).ok()?;
    let signature = r.vector(2)?.to_vec();
    Some(Sct {
        log,
        timestamp,
        extensions,
        hash,
        algorithm,
        signature,
    })
}

/// The SCTs of a TLS-encoded SignedCertificateTimestampList, at most 32.
pub fn scts(list: &[u8]) -> Vec<Sct> {
    let mut out = Vec::new();
    let Some(body) = Reader(list).vector(2) else {
        return out;
    };
    let mut items = Reader(body);
    while let Some(item) = items.vector(2) {
        out.extend(sct(item));
        if out.len() >= 32 {
            break;
        }
    }
    out
}

/// What a log signs for a precertificate entry (RFC 6962 section 3.2):
/// version v1, certificate_timestamp, the time, precert_entry, the
/// issuer's key hash, the TBSCertificate and the SCT's extensions. None when
/// a length does not fit its field.
pub fn signed_data(sct: &Sct, issuer_key_hash: &[u8; 32], precert: &[u8]) -> Option<Vec<u8>> {
    let precert_length = u32::try_from(precert.len()).ok().filter(|l| *l < 1 << 24)?;
    let extensions_length = u16::try_from(sct.extensions.len()).ok()?;
    let mut data = vec![0u8, 0u8];
    data.extend(sct.timestamp.to_be_bytes());
    data.extend([0u8, 1u8]);
    data.extend(issuer_key_hash);
    data.extend(&precert_length.to_be_bytes()[1..]);
    data.extend(precert);
    data.extend(extensions_length.to_be_bytes());
    data.extend(&sct.extensions);
    Some(data)
}

/// The subjectPublicKey bits of a subjectPublicKeyInfo.
fn public_key(spki: &[u8]) -> Option<&[u8]> {
    let parts = Element::read(spki, 0)?.children(spki)?;
    let bits = parts.get(1).filter(|b| b.tag == 0x03)?;
    // The first byte counts unused bits, always 0 for a key.
    spki.get(bits.content.checked_add(1)?..bits.end)
}

fn verify(log: &Log, sct: &Sct, message: &[u8]) -> bool {
    use ring::signature;
    let Some(key) = public_key(&log.key) else {
        return false;
    };
    let algorithm: &dyn signature::VerificationAlgorithm = match (sct.hash, sct.algorithm) {
        (4, 3) => &signature::ECDSA_P256_SHA256_ASN1,
        (4, 1) => &signature::RSA_PKCS1_2048_8192_SHA256,
        _ => return false,
    };
    signature::UnparsedPublicKey::new(algorithm, key)
        .verify(message, &sct.signature)
        .is_ok()
}

/// Whether an SCT made at [at] (seconds since 1970) by [log] counts:
/// usable, qualified and read-only logs always, retired ones only for SCTs
/// made before they retired.
fn counts(log: &Log, at: u64) -> bool {
    match log.state {
        State::Usable | State::Qualified | State::ReadOnly => true,
        State::Retired => at < log.since,
    }
}

/// How many SCTs a certificate valid for [lifetime] seconds needs under
/// Chrome's CT policy: 2 up to 180 days, 3 beyond.
pub fn needed(lifetime: u64) -> usize {
    if lifetime <= 180 * 24 * 60 * 60 { 2 } else { 3 }
}

/// Why the certificate [cert], valid for [lifetime] seconds and issued by
/// the key [issuer_spki], fails Chrome's CT policy under [logs] at [now]
/// (seconds since 1970); None when it passes. The policy: [needed] valid
/// embedded SCTs from logs that count, from at least [OPERATORS] operators,
/// and at least one from a log that has not retired.
pub fn refuse(
    cert: &[u8],
    lifetime: u64,
    issuer_spki: &[u8],
    logs: &Logs,
    now: u64,
) -> Option<String> {
    let Some((list, precert)) = split(cert) else {
        return Some("no signed certificate timestamps".into());
    };
    let issuer: [u8; 32] = Sha256::digest(issuer_spki).into();
    let mut valid = 0usize;
    let mut operators: Vec<u32> = Vec::new();
    let mut current = false;
    let mut seen: Vec<[u8; 32]> = Vec::new();
    for sct in scts(&list) {
        if seen.contains(&sct.log) {
            continue;
        }
        let Some(log) = logs.find(&sct.log) else {
            continue;
        };
        let at = sct.timestamp / 1000;
        if at > now.saturating_add(300) || !counts(log, at) {
            continue;
        }
        let Some(message) = signed_data(&sct, &issuer, &precert) else {
            continue;
        };
        if !verify(log, &sct, &message) {
            continue;
        }
        seen.push(sct.log);
        valid += 1;
        current |= log.state != State::Retired;
        if !operators.contains(&log.operator) {
            operators.push(log.operator);
        }
    }
    let needed = needed(lifetime);
    if valid >= needed && operators.len() >= OPERATORS && current {
        return None;
    }
    Some(format!(
        "{valid} valid signed certificate timestamps from {} log operators; Chrome's policy needs \
         {needed} from {OPERATORS} operators",
        operators.len()
    ))
}

#[cfg(test)]
#[path = "ct_tests.rs"]
mod tests;
