//! QuickJS's version names the bytecode js.rs keeps on disk, so bytecode an
//! earlier QuickJS wrote is never read back (as lumtub-extractor's build.rs).

use std::path::Path;

fn main() {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native/lumtub_core/Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let lock = std::fs::read_to_string(&lock).expect("Cargo.lock");
    let mut lines = lock.lines().map(str::trim);
    let version = lines
        .find(|line| *line == "name = \"rquickjs-sys\"")
        .and_then(|_| lines.next())
        .and_then(|line| line.strip_prefix("version = \""))
        .expect("rquickjs-sys's version in Cargo.lock");
    println!(
        "cargo:rustc-env=LUMTUB_QUICKJS={}",
        version.trim_end_matches('"')
    );
}
