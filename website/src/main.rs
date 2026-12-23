//! The Lumtub website: one page, drawn in the visitor's language.

mod app;
mod icons;
mod jsonc;
mod links;
mod motion;
mod release;
mod sections;
mod skins;
mod text;
mod ui;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
}

fn main() {
    std::panic::set_hook(Box::new(|info| console_error(&info.to_string())));
    leptos::mount::mount_to_body(app::App);
}
