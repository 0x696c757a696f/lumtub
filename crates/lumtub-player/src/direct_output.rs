//! Which way Android's picture takes to the screen
//! (lib/app/picture_health.dart, `_chooseAndroidOutput`): straight, as
//! MediaCodec decodes it into the screen's surface with no GPU pass and an
//! HDR picture shown as HDR, or drawn by mpv.

use std::time::{Duration, Instant};

use crate::dynamic_range::is_hdr_transfer;

/// The Android the first [Picture] goes straight on: 10, and 9 on a TV for
/// HDR ones. Before it HDR metadata reaches the screen only with tunnelled
/// decoding.
const STRAIGHT_SDK: i32 = 29;
const STRAIGHT_HDR_TV_SDK: i32 = 28;

/// When MediaCodec is first looked for after the output changed, and how
/// far apart after that.
const FIRST_LOOK: Duration = Duration::from_secs(2);
const LOOK_EVERY: Duration = Duration::from_millis(1500);
/// How many times in a row no decoder may be found: a 4K one takes seconds
/// to open on some phones.
const MOST_MISSES: u8 = 3;

/// The kinds of HDR a screen shows as HDR now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HdrKinds {
    /// HDR10 and HDR10+.
    pub pq: bool,
    pub hlg: bool,
}

impl HdrKinds {
    /// Whether it shows any.
    pub fn any(self) -> bool {
        self.pq || self.hlg
    }

    /// Whether it shows mpv's [transfer] (`video-params/gamma`).
    pub fn shows(self, transfer: &str) -> bool {
        match transfer {
            "pq" => self.pq,
            "hlg" => self.hlg,
            _ => false,
        }
    }
}

/// The device a picture shows on.
#[derive(Clone, Copy, Debug)]
pub struct Device {
    /// Android's API level.
    pub sdk: i32,
    pub tv: bool,
}

impl Device {
    /// Whether this Android shows HDR as HDR without tunnelled decoding.
    pub fn shows_hdr(self) -> bool {
        self.sdk
            >= if self.tv {
                STRAIGHT_HDR_TV_SDK
            } else {
                STRAIGHT_SDK
            }
    }
}

/// What a picture asks for.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    /// mpv's `video-params/gamma`.
    pub transfer: &'a str,
    /// Something only mpv can do is on: mirroring, turning, zooming, the
    /// chat over the picture or software decoding.
    pub drawn: bool,
    /// A picture setting or the warm light is on. An HDR picture goes
    /// without them: HDR first.
    pub adjusted: bool,
}

/// Whether [picture] goes straight to the screen, which shows [kinds].
pub fn goes_straight(picture: Picture, device: Device, kinds: HdrKinds) -> bool {
    if picture.drawn {
        false
    } else if is_hdr_transfer(picture.transfer) {
        device.shows_hdr() && kinds.shows(picture.transfer)
    } else {
        !picture.adjusted && device.sdk >= STRAIGHT_SDK
    }
}

/// Watches that MediaCodec decodes into the screen's surface: where it does
/// not open, the picture would stay black.
#[derive(Debug)]
pub struct DecoderWatch {
    next: Instant,
    misses: u8,
}

impl DecoderWatch {
    /// From [now], when the output changed or a new video began to play.
    pub fn new(now: Instant) -> Self {
        Self {
            next: now + FIRST_LOOK,
            misses: 0,
        }
    }

    /// Whether the picture must go back to mpv at [now], given the
    /// [decoder] in use (`hwdec-current`, empty for none yet), which is read
    /// only when it is time to look.
    pub fn failed(&mut self, now: Instant, decoder: impl FnOnce() -> String) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + LOOK_EVERY;
        match decoder().as_str() {
            "mediacodec" => self.misses = 0,
            "" => self.misses += 1,
            _ => self.misses = MOST_MISSES,
        }
        self.misses >= MOST_MISSES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Device = Device { sdk: 34, tv: false };
    const HDR10: HdrKinds = HdrKinds {
        pq: true,
        hlg: false,
    };

    fn plain(transfer: &str) -> Picture<'_> {
        Picture {
            transfer,
            drawn: false,
            adjusted: false,
        }
    }

    #[test]
    fn hdr_goes_straight_only_where_the_screen_shows_its_kind() {
        assert!(goes_straight(plain("pq"), PHONE, HDR10));
        assert!(!goes_straight(plain("hlg"), PHONE, HDR10));
        assert!(!goes_straight(plain("pq"), PHONE, HdrKinds::default()));
        let old = |tv| Device { sdk: 28, tv };
        assert!(!goes_straight(plain("pq"), old(false), HDR10));
        assert!(goes_straight(plain("pq"), old(true), HDR10));
    }

    #[test]
    fn picture_settings_keep_standard_range_with_mpv_but_not_hdr() {
        let adjusted = |transfer| Picture {
            adjusted: true,
            ..plain(transfer)
        };
        assert!(goes_straight(plain("bt.1886"), PHONE, HDR10));
        assert!(!goes_straight(adjusted("bt.1886"), PHONE, HDR10));
        assert!(goes_straight(adjusted("pq"), PHONE, HDR10));
        let older = Device { sdk: 28, tv: true };
        assert!(!goes_straight(plain("bt.1886"), older, HDR10));
    }

    #[test]
    fn what_only_mpv_can_do_keeps_every_picture_with_mpv() {
        for transfer in ["pq", "bt.1886"] {
            let picture = Picture {
                drawn: true,
                ..plain(transfer)
            };
            assert!(!goes_straight(picture, PHONE, HDR10));
        }
    }

    #[test]
    fn a_decoder_that_never_opens_is_given_up() {
        let start = Instant::now();
        let mut watch = DecoderWatch::new(start);
        let none = String::new;
        assert!(!watch.failed(start + Duration::from_secs(1), || unreachable!()));
        assert!(!watch.failed(start + Duration::from_secs(2), none));
        assert!(!watch.failed(start + Duration::from_secs(4), none));
        assert!(watch.failed(start + Duration::from_secs(6), none));
    }

    #[test]
    fn mediacodec_clears_the_misses_and_software_ends_it_at_once() {
        let start = Instant::now();
        let mut watch = DecoderWatch::new(start);
        let at = |seconds| start + Duration::from_secs(seconds);
        assert!(!watch.failed(at(2), String::new));
        assert!(!watch.failed(at(4), String::new));
        assert!(!watch.failed(at(6), || "mediacodec".into()));
        assert!(!watch.failed(at(8), String::new));
        assert!(watch.failed(at(10), || "no".into()));
    }
}
