//! Embeds every skin of the repository (`skins/<id>/skin.jsonc`) so the
//! shell can turn any of them into its theme at run time (`skins.rs`),
//! with the pictures they lay under the window. `skins/template` is the
//! starting point for skin authors, not a skin.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skins");
    println!("cargo::rerun-if-changed={}", root.display());
    let mut ids: Vec<String> = std::fs::read_dir(&root)
        .expect("the repository's skins folder")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("skin.jsonc").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|id| id != "template")
        .filter(|id| {
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        .collect();
    ids.sort();
    let mut out = String::from("pub(crate) static SKINS: &[(&str, &str)] = &[\n");
    for id in &ids {
        let file = root.join(id).join("skin.jsonc");
        println!("cargo::rerun-if-changed={}", file.display());
        let path = file.canonicalize().expect("skin path");
        writeln!(
            out,
            "    ({id:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .expect("write");
    }
    out.push_str("];\n");
    // The pictures skins lay under the window (`"image"` layers), by
    // `<id>/<file>`.
    out.push_str("pub(crate) static SKIN_PICTURES: &[(&str, &[u8])] = &[\n");
    for id in &ids {
        let mut files: Vec<_> = std::fs::read_dir(root.join(id))
            .expect("skin folder")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext == "jpg" || ext == "jpeg" || ext == "png")
            })
            .collect();
        files.sort();
        for file in files {
            println!("cargo::rerun-if-changed={}", file.display());
            let name = file.file_name().and_then(|n| n.to_str()).expect("name");
            let path = file.canonicalize().expect("picture path");
            writeln!(
                out,
                "    ({:?}, include_bytes!({:?})),",
                format!("{id}/{name}"),
                path.display().to_string()
            )
            .expect("write");
        }
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("skins.rs");
    std::fs::write(dest, out).expect("write skins.rs");
}
