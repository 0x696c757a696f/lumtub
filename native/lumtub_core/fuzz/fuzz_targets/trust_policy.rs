//! A trust policy as it would be read once its signature held.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok((policy, logs)) = lumtub_core::trust_policy::read(data, 1_800_000_000) {
        assert!(
            policy
                .pins_until
                .is_none_or(|until| until <= 1_800_000_000 + 2 * 365 * 86_400)
        );
        let _ = logs.map(|logs| logs.logs.len());
    }
});
