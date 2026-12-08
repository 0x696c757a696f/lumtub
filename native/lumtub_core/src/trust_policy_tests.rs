use super::*;
use std::sync::{Mutex, OnceLock};

/// The policy in force is one for the whole process: these tests take turns.
/// Each signs its policies before its turn (see [presign]).
static TURN: Mutex<()> = Mutex::new(());

const SECRET: crate::signing::Secret = [9; crate::signing::SECRET_LENGTH];
/// Long before any real time, so the tests' policies have expired for every
/// other test (only their distrust, of keys nothing holds, stays).
const NOW: u64 = 1_000;
const KEY_A: &str = "aa00000000000000000000000000000000000000000000000000000000000001";
const KEY_B: &str = "bb00000000000000000000000000000000000000000000000000000000000002";

fn signed(json: &str) -> (Vec<u8>, Vec<u8>) {
    let sha: String = Sha256::digest(json.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (
        json.as_bytes().to_vec(),
        crate::signing::sign(&SECRET, NAME, &sha),
    )
}

/// The tests' public keys, made once: making the SLH-DSA key takes a while.
fn public_keys() -> &'static [u8] {
    static KEYS: OnceLock<Vec<u8>> = OnceLock::new();
    KEYS.get_or_init(|| crate::signing::public_keys(&SECRET))
}

/// Signs [jsons] side by side, before the test's turn: a signature takes
/// seconds, and the tests keep the ones made (signing::sign_v2), so the
/// signing in [take_signed] during the turn is quick.
fn presign(jsons: &[&str]) {
    std::thread::scope(|scope| {
        scope.spawn(public_keys);
        for json in jsons {
            scope.spawn(|| signed(json));
        }
    });
}

fn take_signed(json: &str, now: u64) -> Outcome {
    let (json, signature) = signed(json);
    take_with(public_keys(), &json, &signature, now)
}

fn turn() -> std::sync::MutexGuard<'static, ()> {
    let guard = TURN.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    guard
}

#[test]
fn a_signed_policy_is_taken_and_its_additions_count_until_it_expires() {
    let json = format!(
        r#"{{"version": 10, "expires": 2000, "google_keys": ["{KEY_A}"],
            "pins_until": 5000, "distrust": ["{KEY_B}"]}}"#
    );
    presign(&[&json]);
    let _turn = turn();
    let outcome = take_signed(&json, NOW);
    assert_eq!(
        outcome,
        Outcome {
            ok: true,
            newer: true,
            version: 10,
            error: None
        }
    );
    let a = key(KEY_A).unwrap();
    let b = key(KEY_B).unwrap();
    assert_eq!(google_keys(NOW), vec![a]);
    assert_eq!(pins_until(NOW), Some(5000));
    assert_eq!(distrusted(), vec![b]);
    // Expired: the additions stop, the distrust stays.
    assert!(google_keys(2000).is_empty());
    assert_eq!(pins_until(2000), None);
    assert_eq!(distrusted(), vec![b]);
    forget();
}

#[test]
fn the_policy_adds_to_googles_pins_only() {
    let google = &*crate::pins::GOOGLE;
    let at = google.until - 10;
    let json = format!(
        r#"{{"version": 10, "expires": {}, "google_keys": ["{KEY_A}"],
            "pins_until": {}}}"#,
        at + 5,
        google.until + 100
    );
    presign(&[&json]);
    let _turn = turn();
    take_signed(&json, at);
    let pins = crate::pins::google(at);
    assert!(pins.keys.contains(&key(KEY_A).unwrap()));
    assert_eq!(pins.until, google.until + 100);
    assert!(google.keys.iter().all(|k| pins.keys.contains(k)));
    // Once the policy expired, Google's own pins again.
    assert_eq!(*crate::pins::google(at + 5), *google);
    let other: &'static crate::pins::Pins = Box::leak(Box::new(crate::pins::Pins {
        keys: vec![[1; 32]],
        bad: Vec::new(),
        hosts: vec!["example.com".into()],
        until: 3,
    }));
    assert_eq!(*crate::pins::with_policy(other, at), *other);
    forget();
}

#[test]
fn pins_are_kept_at_most_two_years_ahead() {
    let json = r#"{"version": 10, "expires": 2000, "pins_until": 18446744073709551615}"#;
    presign(&[json]);
    let _turn = turn();
    take_signed(json, NOW);
    assert_eq!(pins_until(NOW), Some(NOW + PINS_AHEAD));
    forget();
}

#[test]
fn a_bad_signature_or_another_files_signature_is_refused() {
    let json = r#"{"version": 10, "expires": 2000}"#;
    let sha: String = Sha256::digest(json.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let other = crate::signing::sign(&SECRET, "Lumtub_0.2.73_linux-x64.AppImage", &sha);
    presign(&[json]);
    let _turn = turn();
    let (bytes, mut signature) = signed(json);
    let keys = public_keys();
    signature[3] ^= 1;
    assert!(!take_with(keys, &bytes, &signature, NOW).ok);
    assert!(!take_with(keys, &bytes, &other, NOW).ok);
    let (_, signature) = signed(json);
    assert!(
        !take_with(
            keys,
            br#"{"version": 11, "expires": 2000}"#,
            &signature,
            NOW
        )
        .ok
    );
    // The app's own keys are not the tests'.
    assert!(!take(&bytes, &signature, NOW).ok);
    assert!(taken().is_none());
}

#[test]
fn an_older_policy_is_refused_and_the_same_one_is_kept() {
    let v10 = r#"{"version": 10, "expires": 2000}"#;
    let v9 = r#"{"version": 9, "expires": 3000}"#;
    let v11 = r#"{"version": 11, "expires": 2000}"#;
    presign(&[v10, v9, v11]);
    let _turn = turn();
    assert!(take_signed(v10, NOW).newer);
    let again = take_signed(v10, NOW);
    assert!(again.ok && !again.newer);
    let older = take_signed(v9, NOW);
    assert!(!older.ok);
    assert_eq!(taken().unwrap().version, 10);
    assert!(take_signed(v11, NOW).newer);
    assert_eq!(taken().unwrap().version, 11);
    forget();
}

#[test]
fn a_policy_that_does_not_read_is_refused_whole() {
    let bad_distrust =
        format!(r#"{{"version": 10, "expires": 2000, "distrust": ["{KEY_A}", "zz"]}}"#);
    let bad_google = format!(r#"{{"version": 10, "expires": 2000, "google_keys": ["{KEY_A}x"]}}"#);
    let unreadable = [
        "not json",
        r#"{"expires": 2000}"#,
        r#"{"version": 10, "expires": 2000, "distrust": ["abc"]}"#,
        &bad_distrust,
        &bad_google,
    ];
    let many: Vec<String> = (0..1001).map(|_| format!("\"{KEY_A}\"")).collect();
    let too_many = format!(
        r#"{{"version": 10, "expires": 2000, "distrust": [{}]}}"#,
        many.join(",")
    );
    let mut all = unreadable.to_vec();
    all.push(&too_many);
    presign(&all);
    let _turn = turn();
    for json in unreadable {
        let outcome = take_signed(json, NOW);
        assert!(!outcome.ok, "{json}");
        assert!(outcome.error.is_some());
    }
    assert!(taken().is_none());
    assert!(!take_signed(&too_many, NOW).ok);
    let big = vec![b' '; MAX_BYTES + 1];
    assert!(!take_with(public_keys(), &big, &[0; 10], NOW).ok);
}

#[test]
fn a_log_list_that_does_not_read_leaves_the_one_in_force() {
    let json = serde_json::json!({
        "version": 10,
        "expires": 2000,
        "ct_logs": "updated 5\n",
    })
    .to_string();
    presign(&[&json]);
    let _turn = turn();
    // A list that does not read is no list: the one in force stays.
    let before = crate::ct::current();
    assert!(take_signed(&json, NOW).ok);
    assert_eq!(crate::ct::current().updated, before.updated);
    forget();
}

#[test]
fn the_ffi_answers_json_and_refuses_nothing_given() {
    let _turn = turn();
    // SAFETY: null pointers with no length are what the check refuses.
    let answer = unsafe { lumtub_trust_policy(std::ptr::null(), 0, std::ptr::null(), 0) };
    let text = taken_back(answer);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["ok"], false);
    let json = br#"{"version": 10, "expires": 2000}"#;
    let signature = [0u8; crate::signing::SIGNATURE_LENGTH];
    // SAFETY: both point to their whole, readable arrays.
    let answer = unsafe {
        lumtub_trust_policy(
            json.as_ptr(),
            json.len(),
            signature.as_ptr(),
            signature.len(),
        )
    };
    let text = taken_back(answer);
    assert!(text.contains("signature"), "{text}");
}

fn taken_back(answer: *mut std::os::raw::c_char) -> String {
    assert!(!answer.is_null());
    // SAFETY: the core gave this string, it is read before it is freed,
    // and freed once.
    unsafe {
        let text = std::ffi::CStr::from_ptr(answer)
            .to_string_lossy()
            .into_owned();
        crate::taste::lumtub_string_free(answer);
        text
    }
}

#[test]
fn the_source_builds_a_policy_the_app_takes() {
    let ct = include_str!("../roots/ct-logs.txt");
    let logs = crate::ct::Logs::from_text(ct);
    let now = logs.updated + 100;
    let source = include_str!("../roots/trust-policy.json");
    let json = build(source, ct, now).unwrap();
    presign(&[&json]);
    let _turn = turn();
    let (policy, read_logs) = read(json.as_bytes(), now).unwrap();
    assert_eq!(policy.version, now);
    assert_eq!(policy.expires, now + 120 * 86_400);
    assert_eq!(read_logs.unwrap().logs.len(), logs.logs.len());
    let outcome = take_signed(&json, now);
    assert!(outcome.ok && outcome.newer, "{outcome:?}");
    forget();
    for bad in [
        r#"{"lifetime_days": 0}"#,
        r#"{"lifetime_days": 30, "trust": ["x"]}"#,
        r#"{"lifetime_days": 30, "distrust": ["x"]}"#,
        r#"{"lifetime_days": 30, "pins_until": 18446744073709551615}"#,
    ] {
        assert!(build(bad, ct, now).is_err(), "{bad}");
    }
    assert!(build(source, "updated 5\n", now).is_err());
    assert!(build(source, ct, logs.updated + 71 * 86_400).is_err());
}
