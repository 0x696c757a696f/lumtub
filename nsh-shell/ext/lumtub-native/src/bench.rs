//! The measured run on a build machine: with `LUMTUB_NSH_BENCH_VIDEO`
//! naming a local video file, the shell opens it in the player at start,
//! so its memory while playing can be compared with the Flutter app's
//! smoke check playing the same file (`.github/workflows/nsh-shell.yml`).

use nsh_core::prelude::*;

use crate::stream::{self, Addresses, Playable};

/// The longest path taken from the environment.
const MAX_PATH: usize = 1024;

/// The measured run.
#[module]
pub struct Bench;

#[module]
impl Bench {
    /// The local video to play at start, when the build machine asked for
    /// one; none in normal use.
    pub fn video() -> Option<Playable> {
        let path = std::env::var("LUMTUB_NSH_BENCH_VIDEO").ok()?;
        if path.is_empty() || path.len() > MAX_PATH || !std::path::Path::new(&path).is_file() {
            return None;
        }
        let source = stream::keep(Addresses {
            video: path,
            audio: None,
            user_agent: String::new(),
            proxy: None,
        });
        Some(Playable {
            source: source as f64,
            title: "Test video".to_owned(),
            height: 0.0,
            codec: String::new(),
            seconds: None,
            qualities: Vec::new(),
        })
    }
}
