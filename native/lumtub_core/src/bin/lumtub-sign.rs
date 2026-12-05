//! Signs Lumtub's update packages for the release workflows.
//!
//! `lumtub-sign FILE...` writes FILE.sig3 (Ed448, ML-DSA-65 and
//! SLH-DSA-SHAKE-256s) next to each file, and for older versions FILE.sig2
//! (Ed25519, ML-DSA-65 and SLH-DSA-SHAKE-256s) and FILE.sig (Ed25519 and
//! ML-DSA-65). The keys are in LUMTUB_UPDATE_KEY (128 hex digits: the
//! Ed25519 seed, then the ML-DSA-65 seed) and LUMTUB_UPDATE_SLH_KEY (192 hex
//! digits: the SLH-DSA seeds SK.seed, SK.prf and PK.seed); the Ed448 key is
//! derived from the SLH-DSA seeds.
//! `lumtub-sign --sig3-only FILE...` writes only FILE.sig3: app packages from
//! 0.2.80 on, which versions before 0.2.79 can no longer install by themselves.
//! `lumtub-sign --public OUT` writes those keys' public keys to OUT.

use lumtub_core::hashes::file_sha256;
use lumtub_core::signing::{self, SECRET_LENGTH, Secret};
use std::path::Path;
use std::process::ExitCode;

fn hex_bytes(variable: &str, out: &mut [u8]) -> Result<(), String> {
    let hex = std::env::var(variable).map_err(|_| format!("{variable} is not set"))?;
    let hex = hex.trim();
    if hex.len() != out.len() * 2 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{variable} must be {} hex digits", out.len() * 2));
    }
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    Ok(())
}

fn secret() -> Result<Secret, String> {
    let mut secret = [0; SECRET_LENGTH];
    let (classic, slh) = secret.split_at_mut(64);
    hex_bytes("LUMTUB_UPDATE_KEY", classic)?;
    hex_bytes("LUMTUB_UPDATE_SLH_KEY", slh)?;
    Ok(secret)
}

fn run() -> Result<(), String> {
    let secret = secret()?;
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let sig3_only = args.first().is_some_and(|flag| flag == "--sig3-only");
    if sig3_only {
        args.remove(0);
    }
    if let [flag, out] = args.as_slice()
        && flag == "--public"
    {
        return std::fs::write(out, signing::public_keys(&secret))
            .map_err(|e| format!("{out}: {e}"));
    }
    if args.is_empty() {
        return Err("usage: lumtub-sign [--sig3-only] FILE... | --public OUT".into());
    }
    let keys = signing::public_keys(&secret);
    if keys != signing::PUBLIC_KEYS {
        return Err(
            "LUMTUB_UPDATE_KEY and LUMTUB_UPDATE_SLH_KEY do not match the public keys in keys/update.pub"
                .into(),
        );
    }
    for file in &args {
        let name = Path::new(file)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{file}: no file name"))?;
        let sha256 = file_sha256(file).map_err(|e| format!("{file}: {e}"))?;
        let signature = signing::sign(&secret, name, &sha256);
        if !signing::verify_with(signing::PUBLIC_KEYS, name, &sha256, &signature) {
            return Err(format!("{file}: the new signature does not verify"));
        }
        std::fs::write(format!("{file}.sig3"), signature)
            .map_err(|e| format!("{file}.sig3: {e}"))?;
        if sig3_only {
            println!("Signed {name}");
            continue;
        }
        let v2 = signing::sign_v2(&secret, name, &sha256);
        if !signing::verify_v2(signing::PUBLIC_KEYS, name, &sha256, &v2) {
            return Err(format!("{file}: the new .sig2 does not verify"));
        }
        let v1 = signing::sign_v1(&secret, name, &sha256);
        if !signing::verify_v1(signing::PUBLIC_KEYS, name, &sha256, &v1) {
            return Err(format!("{file}: the new .sig does not verify"));
        }
        std::fs::write(format!("{file}.sig2"), v2).map_err(|e| format!("{file}.sig2: {e}"))?;
        std::fs::write(format!("{file}.sig"), v1).map_err(|e| format!("{file}.sig: {e}"))?;
        println!("Signed {name}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumtub-sign: {e}");
            ExitCode::FAILURE
        }
    }
}
