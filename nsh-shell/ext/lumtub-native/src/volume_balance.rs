//! 音量平衡 (lib/volume_balance.dart): a chain in mpv's audio filters that
//! evens out loudness within a video and between videos, at a strength from
//! 1 to 100.

/// The label of the chain in mpv's audio filters.
pub(crate) const LABEL: &str = "lumtub_balance";

/// The most a video is raised or lowered to meet the others, in dB.
const MAX_BOOST: f64 = 9.0;
const MAX_CUT: f64 = 12.0;

/// The gain in dB that brings a video YouTube measured at [loudness_db]
/// (`playerConfig.audioConfig.loudnessDb`, how far it is above YouTube's
/// reference level) to the reference level.
pub(crate) fn gain_for(loudness_db: f64) -> f64 {
    (-loudness_db).clamp(-MAX_CUT, MAX_BOOST)
}

/// YouTube's measured loudness in its `/player` answer [player].
pub(crate) fn loudness_in(player: &serde_json::Value) -> Option<f64> {
    player
        .pointer("/playerConfig/audioConfig/loudnessDb")?
        .as_f64()
        .filter(|db| db.is_finite())
}

/// What `af add` takes for [strength] (1 to 100), with YouTube's
/// [loudness_db] for the video when known: a quiet video is raised, a
/// loud one lowered, before anything else. A livestream follows faster,
/// as it has no whole to measure. [limiter] false leaves out the
/// `alimiter` stages, for a libmpv without them.
pub(crate) fn filter(strength: u32, loudness_db: Option<f64>, live: bool, limiter: bool) -> String {
    let s = f64::from(strength.clamp(1, 100)) / 100.0;
    // A wider Gaussian window follows more slowly: gentle at low strength.
    let window = (61.0 - 50.0 * s).round() as u32 | 1;
    let max_gain = 1.0 + 9.0 * s;
    let frame = if live { 150 } else { 400 };
    let mut stages = Vec::new();
    if let Some(gain) = loudness_db
        .map(gain_for)
        .filter(|g| limiter && g.abs() >= 0.5)
    {
        let linear = 10f64.powf(gain / 20.0).clamp(0.016, 64.0);
        stages.push(format!("alimiter=level_in={linear:.3}:limit=1:level=0"));
    }
    stages.push(format!(
        "dynaudnorm=f={frame}:g={window}:m={max_gain:.1}:p=0.95:r=0.2"
    ));
    if limiter {
        stages.push("alimiter=limit=0.95:level=0:attack=5:release=60".into());
    }
    format!("@{LABEL}:lavfi=[{}]", stages.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chain_is_the_flutter_apps() {
        assert_eq!(
            filter(50, None, false, true),
            "@lumtub_balance:lavfi=[dynaudnorm=f=400:g=37:m=5.5:p=0.95:r=0.2,alimiter=limit=0.95:level=0:attack=5:release=60]"
        );
        assert_eq!(
            filter(100, Some(-6.0), true, false),
            "@lumtub_balance:lavfi=[dynaudnorm=f=150:g=11:m=10.0:p=0.95:r=0.2]"
        );
        assert!(filter(0, None, false, false).contains("g=61:m=1.1"));
    }

    #[test]
    fn youtubes_loudness_raises_or_lowers_the_video_first() {
        assert!(filter(50, Some(-6.0), false, true).starts_with(
            "@lumtub_balance:lavfi=[alimiter=level_in=1.995:limit=1:level=0,dynaudnorm"
        ));
        assert!(filter(50, Some(20.0), false, true).contains("level_in=0.251:"));
        assert!(!filter(50, Some(0.3), false, true).contains("level_in"));
        assert_eq!(gain_for(-30.0), 9.0);
        assert_eq!(
            loudness_in(
                &serde_json::json!({"playerConfig": {"audioConfig": {"loudnessDb": -3.5}}})
            ),
            Some(-3.5)
        );
        assert_eq!(loudness_in(&serde_json::json!({})), None);
    }
}
