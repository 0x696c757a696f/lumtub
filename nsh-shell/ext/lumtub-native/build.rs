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
    // The order Settings shows the skins in, and which are colour schemes
    // (lib/skins/skin_ids.dart, the Flutter app's lists).
    let ids_file = root.join("../lib/skins/skin_ids.dart");
    println!("cargo::rerun-if-changed={}", ids_file.display());
    let dart = std::fs::read_to_string(&ids_file).unwrap_or_default();
    // `builtInSkinIds` starts with the colour schemes (`...colorSchemeSkinIds`)
    // and lists the other skins after them.
    for (name, list) in [
        ("COLOR_SCHEME_IDS", "colorSchemeSkinIds"),
        ("OTHER_SKIN_IDS", "builtInSkinIds"),
    ] {
        let body = dart
            .split_once(&format!("const {list} = ["))
            .and_then(|(_, rest)| rest.split_once("];"))
            .map_or("", |(body, _)| body);
        let mut ids: Vec<&str> = Vec::new();
        for part in body.split('\'').skip(1).step_by(2) {
            ids.push(part);
        }
        out.push_str(&format!("pub(crate) static {name}: &[&str] = &[\n"));
        for id in ids {
            writeln!(out, "    {id:?},").expect("write");
        }
        out.push_str("];\n");
    }
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("skins.rs");
    std::fs::write(dest, out).expect("write skins.rs");
    sun_zones(&root.join("../lib/sun_zones.dart"));
}

/// Each time zone's main city and the IANA zone each Windows zone stands
/// for (lib/sun_zones.dart, the Flutter app's tables), for `sun.rs`.
fn sun_zones(file: &Path) {
    println!("cargo::rerun-if-changed={}", file.display());
    let dart = std::fs::read_to_string(file).unwrap_or_default();
    let body = |name: &str| {
        dart.split_once(&format!("const {name} = "))
            .and_then(|(_, rest)| rest.split_once("};"))
            .map_or("", |(body, _)| body)
    };
    let mut out = String::from(
        "#[cfg_attr(not(any(windows, test)), allow(dead_code))]\npub(crate) static WINDOWS_ZONES: &[(&str, &str)] = &[\n",
    );
    for line in body("windowsZones").lines() {
        let quoted: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        if let [windows, iana] = quoted[..] {
            writeln!(out, "    ({windows:?}, {iana:?}),").expect("write");
        }
    }
    out.push_str("];\npub(crate) static ZONES: &[(&str, f64, f64)] = &[\n");
    for line in body("zoneCoordinates").lines() {
        let Some((name, place)) = line.trim().split_once("': (") else {
            continue;
        };
        let Some((lat, lon)) = place.trim_end_matches("),").split_once(", ") else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.parse::<f64>(), lon.parse::<f64>()) else {
            continue;
        };
        writeln!(
            out,
            "    ({:?}, {lat:?}, {lon:?}),",
            name.trim_start_matches('\'')
        )
        .expect("write");
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("sun_zones.rs");
    std::fs::write(dest, out).expect("write sun_zones.rs");
}
