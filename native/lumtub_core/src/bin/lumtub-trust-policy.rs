//! Builds the trust policy for the trust-policy workflow.
//!
//! `lumtub-trust-policy SOURCE CT_LOGS OUT` writes OUT (to be signed with
//! lumtub-sign under its name, lumtub-trust-policy.json) from SOURCE
//! (roots/trust-policy.json) and CT_LOGS (ct-logs.txt), made now.

use lumtub_core::trust_policy;
use std::process::ExitCode;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, ct_logs, out] = args.as_slice() else {
        return Err("usage: lumtub-trust-policy SOURCE CT_LOGS OUT".into());
    };
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let json = trust_policy::build(&read(source)?, &read(ct_logs)?, now)?;
    std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))?;
    println!("Built trust policy version {now}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumtub-trust-policy: {e}");
            ExitCode::FAILURE
        }
    }
}
