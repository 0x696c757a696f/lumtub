//! 音量平衡 (lib/volume_balance.dart): a chain in mpv's audio filters that
//! evens out loudness within a video and between videos, at a strength from
//! 1 to 100.

/// The label of the chain in mpv's audio filters.
pub(crate) const LABEL: &str = "lumtub_balance";

/// What `af add` takes for [strength] (1 to 100). A livestream follows
/// faster, as it has no whole to measure. [limiter] false leaves out the
/// `alimiter` stage, for a libmpv without it.
pub(crate) fn filter(strength: u32, live: bool, limiter: bool) -> String {
    let s = f64::from(strength.clamp(1, 100)) / 100.0;
    // A wider Gaussian window follows more slowly: gentle at low strength.
    let window = (61.0 - 50.0 * s).round() as u32 | 1;
    let max_gain = 1.0 + 9.0 * s;
    let frame = if live { 150 } else { 400 };
    let mut stages = vec![format!(
        "dynaudnorm=f={frame}:g={window}:m={max_gain:.1}:p=0.95:r=0.2"
    )];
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
            filter(50, false, true),
            "@lumtub_balance:lavfi=[dynaudnorm=f=400:g=37:m=5.5:p=0.95:r=0.2,alimiter=limit=0.95:level=0:attack=5:release=60]"
        );
        assert_eq!(
            filter(100, true, false),
            "@lumtub_balance:lavfi=[dynaudnorm=f=150:g=11:m=10.0:p=0.95:r=0.2]"
        );
        assert!(filter(0, false, false).contains("g=61:m=1.1"));
    }
}
