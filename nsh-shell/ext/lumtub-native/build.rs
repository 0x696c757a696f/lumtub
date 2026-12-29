//! Embeds every skin of the repository (`skins/<id>/skin.jsonc`) so the
//! shell can turn any of them into its theme at run time (`skins.rs`),
//! with the pictures they lay under the window. `skins/template` is the
//! starting point for skin authors, not a skin.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The crate's own folder. NSH builds the crate from a manifest it writes
/// elsewhere when a module the app uses asks for another NSH version, and
/// names the crate's folder in `nsh-source-dir` beside that manifest.
fn crate_dir() -> PathBuf {
    let manifest = env!("CARGO_MANIFEST_DIR");
    match std::fs::read_to_string(format!("{manifest}/nsh-source-dir")) {
        Ok(dir) => {
            println!("cargo::rerun-if-changed={manifest}/nsh-source-dir");
            PathBuf::from(dir.trim())
        }
        Err(_) => PathBuf::from(manifest),
    }
}

fn main() {
    let root = crate_dir().join("../../../skins");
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
    // The order Settings shows the skins in, and which are colour schemes.
    let order = root.join("order.txt");
    println!("cargo::rerun-if-changed={}", order.display());
    let order = std::fs::read_to_string(&order).expect("skins/order.txt");
    for (name, title) in [
        ("COLOR_SCHEME_IDS", "[colour schemes]"),
        ("OTHER_SKIN_IDS", "[skins]"),
    ] {
        out.push_str(&format!("pub(crate) static {name}: &[&str] = &[\n"));
        let lines = order.lines().map(str::trim);
        for id in lines
            .skip_while(|line| *line != title)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter(|line| !line.is_empty())
        {
            writeln!(out, "    {id:?},").expect("write");
        }
        out.push_str("];\n");
    }
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("skins.rs");
    std::fs::write(dest, out).expect("write skins.rs");
}
