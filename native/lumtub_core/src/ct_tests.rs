use super::*;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;

const LOGS: &str = include_str!("../testdata/ct/logs.txt");
/// 2026-11-30, when every test log but the retired one is in service.
const NOW: u64 = 1_796_000_000;

fn root_spki() -> Vec<u8> {
    let root = CertificateDer::pem_slice_iter(include_bytes!("../testdata/ct/root.pem"))
        .flatten()
        .next()
        .unwrap();
    let anchor = webpki::anchor_from_trusted_cert(&root).unwrap();
    crate::pins::anchor_spki(&anchor)
}

fn check(cert: &[u8]) -> Option<String> {
    let logs = Logs::from_text(LOGS);
    refuse(cert, lifetime(cert).unwrap(), &root_spki(), &logs, NOW)
}

#[test]
fn reads_the_log_lists() {
    let test = Logs::from_text(LOGS);
    assert_eq!(test.logs.len(), 3);
    assert_eq!(test.logs[2].state, State::Retired);
    let chrome = &*EMBEDDED;
    assert!(chrome.logs.len() >= 20, "{}", chrome.logs.len());
    let operators: std::collections::HashSet<u32> =
        chrome.logs.iter().map(|l| l.operator).collect();
    assert!(operators.len() >= 3);
    assert!(chrome.live(chrome.updated));
    assert!(!chrome.live(chrome.updated + LIFETIME.as_secs()));
    assert!(!Logs::default().live(0));
}

#[test]
fn the_precertificate_is_the_certificate_without_its_scts() {
    for (cert, precert) in [
        (
            &include_bytes!("../testdata/ct/two-operators.der")[..],
            &include_bytes!("../testdata/ct/two-operators.precert")[..],
        ),
        (
            include_bytes!("../testdata/ct/long-three.der"),
            include_bytes!("../testdata/ct/long-three.precert"),
        ),
    ] {
        let (list, made) = split(cert).unwrap();
        assert_eq!(made, precert);
        assert!(!scts(&list).is_empty());
    }
    assert!(split(include_bytes!("../testdata/ct/no-scts.der")).is_none());
}

#[test]
fn reads_the_lifetime() {
    let days = |cert: &[u8]| lifetime(cert).unwrap() / 86_400;
    assert_eq!(days(include_bytes!("../testdata/ct/two-operators.der")), 90);
    assert_eq!(days(include_bytes!("../testdata/ct/long-two.der")), 398);
    assert_eq!(needed(90 * 86_400), 2);
    assert_eq!(needed(180 * 86_400), 2);
    assert_eq!(needed(181 * 86_400), 3);
    assert_eq!(days_since_1970("2000-03-01"), 11_017);
}

fn days_since_1970(date: &str) -> i64 {
    let parts: Vec<i64> = date.split('-').map(|p| p.parse().unwrap()).collect();
    days(parts[0], parts[1], parts[2])
}

#[test]
fn chromes_policy_decides() {
    assert_eq!(
        check(include_bytes!("../testdata/ct/two-operators.der")),
        None
    );
    assert_eq!(check(include_bytes!("../testdata/ct/long-three.der")), None);
    for (name, cert) in [
        ("no SCTs", &include_bytes!("../testdata/ct/no-scts.der")[..]),
        ("one SCT", include_bytes!("../testdata/ct/one-sct.der")),
        (
            "one operator",
            include_bytes!("../testdata/ct/one-operator.der"),
        ),
        (
            "long life, two SCTs",
            include_bytes!("../testdata/ct/long-two.der"),
        ),
        (
            "a bad signature",
            include_bytes!("../testdata/ct/bad-signature.der"),
        ),
        (
            "an SCT after retirement",
            include_bytes!("../testdata/ct/after-retirement.der"),
        ),
    ] {
        assert!(check(cert).is_some(), "{name}");
    }
    // SCTs from the future, or checked against another issuer's key, fail.
    let logs = Logs::from_text(LOGS);
    let cert = include_bytes!("../testdata/ct/two-operators.der");
    assert!(refuse(cert, 90 * 86_400, &root_spki(), &logs, 1_700_000_000).is_some());
    assert!(refuse(cert, 90 * 86_400, b"another key", &logs, NOW).is_some());
}

#[test]
fn a_newer_list_replaces_the_embedded_one_only_when_newer() {
    let older = Logs::from_text(LOGS);
    use_newer(older);
    assert_eq!(current().updated, EMBEDDED.updated);
}

#[test]
fn bad_input_reads_as_nothing() {
    for bytes in [
        &b""[..],
        b"\x30",
        b"\x30\x84\xff\xff\xff\xff",
        b"\x30\x80",
        &[0x30; 64],
    ] {
        assert!(split(bytes).is_none());
        assert!(lifetime(bytes).is_none());
    }
    assert!(scts(b"\x00\x05\x00\x03\x00").is_empty());
    assert!(scts(b"\xff\xff").is_empty());
}
