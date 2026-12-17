//! 画质增强 (lib/upscale_shaders.dart): mpv user shaders that rebuild
//! detail when a picture is drawn larger than it is. Each one only runs
//! when the player is at least 1.2 to 1.4 times the picture's size, so a
//! 1080p video on a 1080p screen costs nothing extra. libmpv reads shaders
//! from files: the chosen one is written to the data folder first.

use std::path::PathBuf;

/// The tiers (`Upscaling`), off first.
pub(crate) const TIERS: [&str; 4] = ["off", "light", "strong", "anime"];

/// Each tier's shader files, in the order mpv runs them.
fn files(tier: &str) -> &'static [(&'static str, &'static [u8])] {
    match tier {
        "light" => &[(
            "ravu-lite-ar-r3.glsl",
            include_bytes!("../../../../assets/shaders/ravu-lite-ar-r3.glsl"),
        )],
        "strong" => &[(
            "FSRCNNX_x2_8-0-4-1.glsl",
            include_bytes!("../../../../assets/shaders/FSRCNNX_x2_8-0-4-1.glsl"),
        )],
        "anime" => &[(
            "anime4k-a.glsl",
            include_bytes!("../../../../assets/shaders/anime4k-a.glsl"),
        )],
        _ => &[],
    }
}

/// Writes [tier]'s shaders to the data folder unless they are there, and
/// gives mpv's `glsl-shaders` for them: the files joined with the system's
/// list separator; empty for off or when they could not be written.
pub(crate) fn option(tier: &str) -> String {
    let Some(folder) = crate::ytdlp::app_root().map(|root| root.join("data").join("upscale"))
    else {
        return String::new();
    };
    let mut paths = Vec::new();
    for (name, bytes) in files(tier) {
        let path = folder.join(name);
        if !written(&path, bytes) {
            crate::app_warn!(
                "Could not set up the upscaling shaders at {}",
                folder.display()
            );
            return String::new();
        }
        paths.push(path.to_string_lossy().into_owned());
    }
    paths.join(if cfg!(windows) { ";" } else { ":" })
}

/// Whether [path] holds [bytes], written through a `.part` file if not.
fn written(path: &PathBuf, bytes: &[u8]) -> bool {
    if std::fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64) {
        return true;
    }
    let part = path.with_extension("glsl.part");
    path.parent()
        .is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
        && std::fs::write(&part, bytes).is_ok()
        && std::fs::rename(&part, path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_but_off_has_a_shader_mpv_can_name() {
        assert!(files("off").is_empty());
        for tier in &TIERS[1..] {
            let shaders = files(tier);
            assert!(!shaders.is_empty());
            assert!(
                shaders
                    .iter()
                    .all(|(_, bytes)| bytes.windows(8).any(|w| w == b"//!DESC "))
            );
        }
    }
}
