//! Embeds the language name tables of `language_names/`, deflated (see
//! src/language_names.rs).

use std::fmt::Write;
use std::io::Write as _;
use std::path::Path;

fn main() {
    language_names();
}

/// Deflates each `language_names/<tag>.tsv` into OUT_DIR and lists them as
/// `TABLES` (tag, bytes) in OUT_DIR/language_names.rs.
fn language_names() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("language_names");
    println!("cargo:rerun-if-changed={}", dir.display());
    let out_dir = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("language_names");
    std::fs::create_dir_all(&out_dir).expect("make the tables' folder");
    let mut tables: Vec<_> = std::fs::read_dir(&dir)
        .expect("language_names/")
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
            .expect("a table is named by its language tag")
            .to_string();
        let text = std::fs::read(&table).expect("read a table");
        let mut packed =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(&text).expect("deflate into memory");
        let target = out_dir.join(format!("{tag}.deflate"));
        std::fs::write(&target, packed.finish().expect("deflate into memory"))
            .expect("write a table");
        writeln!(
            out,
            "    ({tag:?}, include_bytes!({:?})),",
            target.display().to_string()
        )
        .expect("write to a string");
    }
    out.push_str("];\n");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("language_names.rs"),
        out,
    )
    .expect("write language_names.rs");
}
