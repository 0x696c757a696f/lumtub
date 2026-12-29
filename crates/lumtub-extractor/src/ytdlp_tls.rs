//! How every yt-dlp run is set apart from the computer's own settings, and
//! what makes its HTTPS follow the app's certificate and post-quantum
//! settings (lib/yt_dlp_tls.dart): Lumtub's plugin (python/lumtub_tls.py),
//! the chosen certificate authorities, the chain checks and an OpenSSL
//! configuration.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use lumtub_net::roots::{self, Roots};
use lumtub_net::tls::{Quantum, Tls};

/// What every yt-dlp run starts with: no configuration file and no plugin
/// folder of the computer's or the user's own. A `--plugin-dirs` of the
/// app's goes after these, as `--no-plugin-dirs` clears the ones before it.
pub const ISOLATION: [&str; 2] = ["--ignore-config", "--no-plugin-dirs"];

const PLUGIN: &str = include_str!("../../../python/lumtub_tls.py");

/// What one run is given.
pub struct Settings {
    /// For `--plugin-dirs`; none when the plugin could not be written.
    pub plugins: Option<PathBuf>,
    /// The plugin's own file, for the Python inside the app (iOS).
    pub plugin: Option<PathBuf>,
    pub environment: Vec<(&'static str, String)>,
}

/// Writes what [tls] asks for under [folder] (only what changed) and gives
/// back what a run is given.
pub fn settings(folder: &Path, tls: Tls) -> Settings {
    let root = folder.join("plugins");
    let file = root.join("lumtub_tls/yt_dlp_plugins/extractor/lumtub_tls.py");
    let written = write(&file, PLUGIN).is_ok();
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let (name, quantum) = (
        match tls.roots {
            Roots::System => "system",
            Roots::Mozilla => "mozilla",
            Roots::Google => "google",
        },
        match tls.quantum {
            Quantum::Prefer => "prefer",
            Quantum::Off => "off",
            Quantum::Require => "require",
        },
    );
    let system = tls.roots == Roots::System;
    let mut environment = Vec::new();
    let list = folder.join(format!("roots-{name}.pem"));
    let listed = roots::pem(tls.roots, tls.restrict).is_some_and(|pem| write(&list, &pem).is_ok());
    // A chosen list that cannot be had names a missing file: nothing is
    // trusted rather than everything yt-dlp would trust.
    if !listed && !system {
        let _ = std::fs::remove_file(&list);
    }
    if listed || !system {
        environment.push(("LUMTUB_CA_FILE", text(&list)));
        environment.push(("LUMTUB_CA_ONLY", if system { "0" } else { "1" }.to_owned()));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let checks = folder.join("checks.json");
    // Named even when it could not be written: the plugin then refuses the
    // connection rather than leaving the checks out.
    let json = lumtub_net::pins::json(now, !system, tls.restrict).to_string();
    let _ = write(&checks, &json);
    environment.push(("LUMTUB_PINS", text(&checks)));
    if !tls.restrict.is_off() {
        environment.push(("LUMTUB_RESTRICT", tls.restrict.countries().join(",")));
    }
    let config = folder.join(format!("openssl-{quantum}.cnf"));
    if write(&config, &openssl_config(tls.quantum)).is_ok() {
        environment.push(("OPENSSL_CONF", text(&config)));
    }
    environment.push(("LUMTUB_PQ", quantum.to_owned()));
    Settings {
        plugins: written.then_some(root),
        plugin: written.then_some(file),
        environment,
    }
}

/// The OpenSSL configuration for [quantum]; a `*` marks a group that gets a
/// key share in the first hello. The same lists are in lumtub_tls.py.
fn openssl_config(quantum: Quantum) -> String {
    let groups = match quantum {
        Quantum::Off => "secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072",
        Quantum::Require => "X25519MLKEM768:SecP256r1MLKEM768",
        Quantum::Prefer => "*X25519MLKEM768:*secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072",
    };
    let least = if quantum == Quantum::Require {
        "MinProtocol = TLSv1.3\n"
    } else {
        ""
    };
    format!(
        "openssl_conf = lumtub_init\n\n[lumtub_init]\nssl_conf = lumtub_ssl\n\n\
         [lumtub_ssl]\nsystem_default = lumtub_tls\n\n[lumtub_tls]\nGroups = {groups}\n{least}"
    )
}

/// Writes [text] to [file] unless it holds it, beside and renamed over, as
/// runs started together write the same files.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if std::fs::read_to_string(file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = file.with_extension(format!(
        "{}-{}.part",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&part, text)?;
    std::fs::rename(&part, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_told_the_chosen_roots_and_groups() {
        let folder = std::env::temp_dir().join(format!("lumtub-tls-{}", std::process::id()));
        let given = settings(
            &folder,
            Tls {
                quantum: Quantum::Require,
                ..Tls::default()
            },
        );
        let env = |name| {
            given
                .environment
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(env("LUMTUB_CA_ONLY").as_deref(), Some("1"));
        let config = std::fs::read_to_string(env("OPENSSL_CONF").unwrap()).unwrap();
        assert!(config.contains("MinProtocol = TLSv1.3"));
        assert!(given.plugin.unwrap().is_file());
        let _ = std::fs::remove_dir_all(folder);
    }
}
