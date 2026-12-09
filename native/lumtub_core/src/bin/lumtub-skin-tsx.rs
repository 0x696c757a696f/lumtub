//! Turns a Lumtub skin into a TypeScript (TSX) module (src/skin_tsx.rs):
//!
//! `lumtub-skin-tsx path/to/skin-folder [-o skin.tsx] [--react]`
//!
//! The path may also be the skin.jsonc file. Without -o the module goes to
//! standard output. --react adds SkinProvider and useSkin().

use std::path::PathBuf;
use std::process::ExitCode;

use lumtub_core::skin_tsx::{Options, convert, read};

const USAGE: &str = "usage: lumtub-skin-tsx <skin folder or skin.jsonc> [-o out.tsx] [--react]";

fn main() -> ExitCode {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut options = Options::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-o" | "--out") => output = args.next().map(PathBuf::from),
            Some("--react") => options.react = true,
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ if input.is_none() => input = Some(PathBuf::from(arg)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(mut input) = input else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if input.is_dir() {
        input.push("skin.jsonc");
    }
    let source = match std::fs::read_to_string(&input) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("{}: {e}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let json = match read(&source) {
        Ok(json) => json,
        Err(e) => {
            eprintln!("{}: {e}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let module = convert(&json, options);
    match output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, module) {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        None => print!("{module}"),
    }
    ExitCode::SUCCESS
}
