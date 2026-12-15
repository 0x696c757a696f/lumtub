//! Embeds the block lists under the repository's `lists/` folder, so the
//! library carries the lists it was built with (see src/lists.rs), and the
//! language name tables of `language_names/`, deflated (see
//! src/language_names.rs).

use std::fmt::Write;
use std::io::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lists");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut out = String::from("pub static FILES: &[(&str, &str, &str)] = &[\n");
    let mut folders: Vec<_> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    for folder in folders {
        println!("cargo:rerun-if-changed={}", folder.display());
        let category = folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        for file in files {
            println!("cargo:rerun-if-changed={}", file.display());
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            writeln!(
                out,
                "    ({category:?}, {name:?}, include_str!({:?})),",
                file.display().to_string()
            )
            .unwrap();
        }
    }
    out.push_str("];\n");
    // The lists' version: LUMTUB_LISTS_VERSION when set, else the commit
    // time of the source, which the lists workflow publishes them under.
    println!("cargo:rerun-if-env-changed=LUMTUB_LISTS_VERSION");
    let head = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.git/HEAD");
    println!("cargo:rerun-if-changed={}", head.display());
    let version = std::env::var("LUMTUB_LISTS_VERSION")
        .ok()
        .filter(|v| v.parse::<u64>().is_ok())
        .or_else(|| {
            let out = std::process::Command::new("git")
                .args(["log", "-1", "--format=%ct"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .output()
                .ok()?;
            let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
            text.parse::<u64>().is_ok().then_some(text)
        });
    println!(
        "cargo:rustc-env=LUMTUB_LISTS_VERSION={}",
        version.unwrap_or_else(|| "0".into())
    );
    let target = Path::new(&std::env::var("OUT_DIR").unwrap()).join("lists_files.rs");
    std::fs::write(target, out).unwrap();
    // QuickJS's version names the bytecode js.rs keeps, so bytecode an
    // earlier QuickJS wrote is never read back.
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let quickjs = std::fs::read_to_string(&lock)
        .ok()
        .and_then(|lock| {
            // Line by line: a checkout with CRLF endings has \r\n between.
            let mut lines = lock.lines().map(str::trim);
            lines.find(|line| *line == "name = \"rquickjs-sys\"")?;
            let version = lines.next()?.strip_prefix("version = \"")?;
            Some(version.trim_end_matches('"').to_string())
        })
        .expect("rquickjs-sys's version in Cargo.lock");
    println!("cargo:rustc-env=LUMTUB_QUICKJS={quickjs}");
    language_names();
}

/// Deflates each `language_names/<tag>.tsv` into OUT_DIR and lists them as
/// `TABLES` (tag, bytes) in OUT_DIR/language_names.rs.
fn language_names() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("language_names");
    println!("cargo:rerun-if-changed={}", dir.display());
    let out_dir = Path::new(&std::env::var("OUT_DIR").unwrap()).join("language_names");
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut tables: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "tsv"))
        .collect();
    tables.sort();
    let mut out = String::from("static TABLES: &[(&str, &[u8])] = &[\n");
    for table in tables {
        println!("cargo:rerun-if-changed={}", table.display());
        let tag = table
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap()
            .to_string();
        let text = std::fs::read(&table).unwrap();
        let mut packed =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(&text).unwrap();
        let target = out_dir.join(format!("{tag}.deflate"));
        std::fs::write(&target, packed.finish().unwrap()).unwrap();
        writeln!(
            out,
            "    ({tag:?}, include_bytes!({:?})),",
            target.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("language_names.rs"),
        out,
    )
    .unwrap();
}
