// Lists the built-in skins for the designer's "Start from" list: their ids
// and names in the order the app shows them (`skins/order.txt`, colour
// schemes first; the folders by name with Mint first while that file is not
// there). The page reads the skin files themselves when one is chosen.

#[path = "../../../crates/lumtub-settings/src/jsonc.rs"]
mod jsonc;

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

use serde_json::Value;

const SKINS: &str = "../../../skins";

fn ids() -> Vec<String> {
    if let Ok(order) = fs::read_to_string(format!("{SKINS}/order.txt")) {
        return order
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with(['#', '[']))
            .map(str::to_owned)
            .collect();
    }
    let mut ids: Vec<String> = fs::read_dir(SKINS)
        .expect("the skins folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|id| id != "template" && id != "fonts")
        .filter(|id| Path::new(&format!("{SKINS}/{id}/skin.jsonc")).is_file())
        .collect();
    ids.sort_by_key(|id| (id != "mint", id.clone()));
    ids
}

fn main() {
    println!("cargo:rerun-if-changed={SKINS}");
    let mut out = String::from("pub(crate) static BUILT_IN: &[(&str, &str, bool)] = &[\n");
    for id in ids() {
        let path = format!("{SKINS}/{id}/skin.jsonc");
        let text = fs::read_to_string(&path).expect(&path);
        let skin: Value = serde_json::from_str(&jsonc::strip(&text)).expect(&path);
        let name = skin["name"].as_str().unwrap_or(&id);
        // A colour scheme keeps Lumtub's own shapes: it draws no cards.
        let scheme = skin.get("cards").is_none();
        writeln!(out, "    ({id:?}, {name:?}, {scheme}),").unwrap();
    }
    out.push_str("];\n");
    let to = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("built_in.rs");
    fs::write(to, out).expect("built_in.rs");
}
