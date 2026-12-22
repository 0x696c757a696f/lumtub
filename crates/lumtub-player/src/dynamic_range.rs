//! How a picture's dynamic range reaches the screen (lib/dynamic_range.dart
//! and lib/app/picture_health.dart): whether the screen can show HDR, and
//! what is seen of the video playing. "Shown as HDR" is said only when the
//! system confirms it, never from the video or the screen alone.

/// The headroom above which a screen shows HDR: how much brighter than
/// standard white it can show (EDR on Apple, peak over SDR white on
/// Windows).
const MIN_HEADROOM: f64 = 1.01;

/// The mpv options that map an HDR picture to a standard range output
/// (lib/player_option_applicator.dart): BT.2390's curve keeps highlights
/// apart without darkening the rest, and each frame's brightest spot is
/// measured, as the file's mastering peak leaves faces dark. Only for
/// outputs mpv renders: a system video layer ignores them.
pub const TONE_MAPPING: [(&str, &str); 2] =
    [("tone-mapping", "bt.2390"), ("hdr-compute-peak", "auto")];

/// Whether a screen with this [headroom] shows HDR as HDR.
pub fn shows_hdr(headroom: f64) -> bool {
    headroom > MIN_HEADROOM
}

/// Whether mpv's transfer name (`video-params/gamma`) is an HDR one.
pub fn is_hdr_transfer(transfer: &str) -> bool {
    matches!(transfer, "pq" | "hlg")
}

/// The way the picture takes to the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way<'a> {
    /// iPhone and iPad's system video layer: the screen's headroom at most
    /// and now (none before iOS 16, which does not say).
    PhoneLayer { headroom: f64, now: Option<f64> },
    /// The Mac's system video layer, likewise.
    MacLayer { headroom: f64, now: Option<f64> },
    /// mpv draws into a swap chain that may be HDR (Windows): what it draws
    /// for (`video-target-params/gamma`, none before it says).
    Swapchain {
        headroom: f64,
        target: Option<&'a str>,
    },
    /// mpv draws into a standard range surface (Android, Linux).
    ToneMapped,
}

/// What is seen of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Standard range.
    Sdr,
    /// HDR shown as HDR.
    Hdr,
    /// HDR mapped to standard range.
    Mapped,
    /// The system does not say.
    Unknown,
}

impl Output {
    /// The name the page takes.
    pub fn name(self) -> &'static str {
        match self {
            Output::Sdr => "sdr",
            Output::Hdr => "hdr",
            Output::Mapped => "mapped",
            Output::Unknown => "unknown",
        }
    }
}

/// The way a picture with [transfer] takes, as the page names it:
/// "standard" (a standard range picture), "layer" (the system's video
/// layer), "swapchain" (an HDR10 swap chain) or "mapped" (mpv maps it).
pub fn path(transfer: &str, way: Way) -> &'static str {
    if !is_hdr_transfer(transfer) {
        return "standard";
    }
    match way {
        Way::PhoneLayer { .. } | Way::MacLayer { .. } => "layer",
        Way::Swapchain { .. } if output(transfer, way) == Output::Hdr => "swapchain",
        Way::Swapchain { .. } | Way::ToneMapped => "mapped",
    }
}

/// Whether the screen shows HDR, where the system says (Flutter: iPhone and
/// iPad); none elsewhere.
pub fn screen_shows_hdr(way: Way) -> Option<bool> {
    match way {
        Way::PhoneLayer { headroom, .. } => Some(shows_hdr(headroom)),
        _ => None,
    }
}

/// What is seen of a picture with [transfer] on its [way] to the screen.
pub fn output(transfer: &str, way: Way) -> Output {
    if !is_hdr_transfer(transfer) {
        return Output::Sdr;
    }
    match way {
        Way::ToneMapped => Output::Mapped,
        // iOS maps the picture to standard range itself where the screen
        // cannot show it, or for now (Low Power Mode, heat).
        Way::PhoneLayer { headroom, now } => match now {
            _ if !shows_hdr(headroom) => Output::Mapped,
            None => Output::Unknown,
            Some(now) if shows_hdr(now) => Output::Hdr,
            Some(_) => Output::Mapped,
        },
        Way::MacLayer { headroom, now } => match now {
            _ if !shows_hdr(headroom) => Output::Mapped,
            None => Output::Unknown,
            Some(now) if shows_hdr(now) => Output::Hdr,
            Some(_) => Output::Sdr,
        },
        Way::Swapchain { headroom, target } => match target {
            None => Output::Unknown,
            Some(target) if is_hdr_transfer(target) && shows_hdr(headroom) => Output::Hdr,
            Some(_) => Output::Mapped,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_shows_hdr_above_standard_white() {
        assert!(!shows_hdr(1.0));
        assert!(!shows_hdr(1.01));
        assert!(shows_hdr(2.0));
        assert!(!shows_hdr(f64::NAN));
    }

    #[test]
    fn standard_range_video_stays_standard() {
        let way = Way::PhoneLayer {
            headroom: 4.0,
            now: Some(3.0),
        };
        assert_eq!(output("bt.1886", way), Output::Sdr);
    }

    #[test]
    fn a_phone_says_hdr_only_while_the_screen_is_brighter() {
        let way = |headroom, now| Way::PhoneLayer { headroom, now };
        assert_eq!(output("hlg", way(8.0, Some(3.0))), Output::Hdr);
        assert_eq!(output("pq", way(8.0, Some(1.0))), Output::Mapped);
        assert_eq!(output("pq", way(1.0, Some(1.0))), Output::Mapped);
        assert_eq!(output("pq", way(1.0, None)), Output::Mapped);
        assert_eq!(output("pq", way(2.0, None)), Output::Unknown);
    }

    #[test]
    fn a_mac_without_headroom_maps() {
        let way = |headroom, now| Way::MacLayer { headroom, now };
        assert_eq!(output("pq", way(1.0, Some(1.0))), Output::Mapped);
        assert_eq!(output("pq", way(16.0, Some(2.0))), Output::Hdr);
        assert_eq!(output("pq", way(16.0, Some(1.0))), Output::Sdr);
    }

    #[test]
    fn a_swap_chain_follows_what_mpv_draws_for() {
        let way = |headroom, target| Way::Swapchain { headroom, target };
        assert_eq!(output("pq", way(4.0, Some("pq"))), Output::Hdr);
        assert_eq!(output("pq", way(4.0, Some("bt.1886"))), Output::Mapped);
        assert_eq!(output("pq", way(1.0, Some("pq"))), Output::Mapped);
        assert_eq!(output("pq", way(4.0, None)), Output::Unknown);
        assert_eq!(output("hlg", Way::ToneMapped), Output::Mapped);
        assert_eq!(path("pq", way(4.0, Some("pq"))), "swapchain");
        assert_eq!(path("pq", way(1.0, Some("pq"))), "mapped");
        assert_eq!(path("bt.1886", Way::ToneMapped), "standard");
        assert_eq!(screen_shows_hdr(Way::ToneMapped), None);
    }
}
