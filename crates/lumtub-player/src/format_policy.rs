//! Which video formats may play and in what order (see lib/format_policy.dart
//! for the side that calls this): first the disabled codecs are removed,
//! then the rest is ordered by the playback strategy. A fallback only ever
//! goes to another allowed codec.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::c_char;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    Av1,
    Vp9,
    H264,
    Vp8,
}

impl Codec {
    /// The order codecs are listed in when nothing else decides.
    pub const ALL: [Codec; 4] = [Codec::Av1, Codec::Vp9, Codec::H264, Codec::Vp8];

    /// The family of a codec name such as `av01.0.08M.08` or `avc1.640028`;
    /// none for audio-only (`none`), missing or unknown codecs.
    pub fn of(name: &str) -> Option<Codec> {
        let name = name.trim().to_lowercase();
        Codec::ALL
            .into_iter()
            .find(|c| c.prefixes().iter().any(|p| name.starts_with(p)))
    }

    /// Its name as shown.
    pub fn label(self) -> &'static str {
        match self {
            Codec::Av1 => "AV1",
            Codec::Vp9 => "VP9",
            Codec::H264 => "H.264",
            Codec::Vp8 => "VP8",
        }
    }

    /// Lower-case name prefixes that mean this codec.
    fn prefixes(self) -> &'static [&'static str] {
        match self {
            Codec::Av1 => &["av01", "av1"],
            Codec::Vp9 => &["vp09", "vp9"],
            Codec::H264 => &["avc1", "avc3", "h264"],
            Codec::Vp8 => &["vp08", "vp8"],
        }
    }

    /// yt-dlp's name for it in `--format-sort`.
    fn sort_name(self) -> &'static str {
        match self {
            Codec::Av1 => "av01",
            Codec::Vp9 => "vp9",
            Codec::H264 => "avc",
            Codec::Vp8 => "vp8",
        }
    }

    /// yt-dlp filters dropping this codec, one per name prefix.
    fn exclude_filter(self) -> String {
        self.prefixes()
            .iter()
            .map(|p| format!("[vcodec!^={p}]"))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Strategy {
    #[default]
    Auto,
    Quality,
    LowResource,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Audio {
    #[default]
    Best,
    Medium,
    Low,
}

/// Which version of a video with high dynamic range plays.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Hdr {
    /// Standard range, except with the quality strategy, or where the
    /// screen shows HDR as HDR ([Settings::native_hdr]).
    #[default]
    Auto,
    Sdr,
    Hdr,
}

#[derive(Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub strategy: Strategy,
    pub disabled: Vec<Codec>,
    /// Codecs whose hardware decoding was verified, with hardware decoding on.
    pub hardware: Vec<Codec>,
    /// The tallest picture each of [Settings::hardware] decodes in
    /// hardware, where the probe measured it (a phone's VP9 decoder may stop
    /// at 1080p while its screen and YouTube go higher).
    pub hardware_heights: HashMap<Codec, u32>,
    /// 0 for no cap.
    pub max_height: u32,
    pub audio: Audio,
    pub hdr: Hdr,
    /// The language of the audio track to play instead of the original,
    /// as YouTube names it (`it`, `es-US`); empty for the original.
    pub audio_language: String,
    /// The tallest display in physical pixels; 0 when unknown. Used when
    /// [Settings::displays] is empty.
    pub display: u32,
    /// Each display's width and height in physical pixels.
    pub displays: Vec<[u32; 2]>,
    /// Whether an HDR picture reaches this screen as HDR (an HDR screen
    /// where the system's own video surface or layer shows it: Android,
    /// iOS, macOS), not mapped down to an 8-bit standard range texture.
    pub native_hdr: bool,
    /// Whether the device runs on battery (or saves power) with a strategy
    /// of its own for battery ([Settings::strategy] is that one then).
    pub battery: bool,
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    /// The allowed codecs, most preferred first.
    pub order: Vec<&'static str>,
    /// The yt-dlp format expression.
    pub expression: String,
    /// yt-dlp's `--format-sort`, or none for its own ranking.
    pub format_sort: Option<String>,
    /// The quality cap for [Settings::display], 0 for none.
    pub display_height: u32,
}

/// Why the codecs turned off may not change from `current` to `next`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecRefusal {
    /// None of H.264, VP9 and AV1 would be left.
    NothingLeft,
    /// Neither VP9 nor AV1 decodes in hardware, so H.264 has to stay.
    H264Needed,
}

/// Whether the codecs in `next` may be turned off after those in `current`,
/// with `hardware` the codecs the GPU decodes (`withCodecDisabled`).
pub fn codec_refusal(
    current: &[Codec],
    next: &[Codec],
    hardware: &[Codec],
) -> Option<CodecRefusal> {
    let main = [Codec::H264, Codec::Vp9, Codec::Av1];
    if main.iter().all(|c| next.contains(c)) {
        return Some(CodecRefusal::NothingLeft);
    }
    let h264_newly = next.contains(&Codec::H264) && !current.contains(&Codec::H264);
    let other = hardware.contains(&Codec::Vp9) || hardware.contains(&Codec::Av1);
    (h264_newly && !other).then_some(CodecRefusal::H264Needed)
}

fn name(codec: Codec) -> &'static str {
    match codec {
        Codec::Av1 => "av1",
        Codec::Vp9 => "vp9",
        Codec::H264 => "h264",
        Codec::Vp8 => "vp8",
    }
}

impl Settings {
    /// Whether the playback rules let [codec] play.
    pub fn allows(&self, codec: Codec) -> bool {
        !self.disabled.contains(&codec)
    }

    fn hardware(&self, codec: Codec) -> bool {
        codec != Codec::Vp8 && self.hardware.contains(&codec)
    }

    /// How tall [codec] decodes in hardware; 0 when unknown.
    fn hardware_height(&self, codec: Codec) -> u32 {
        self.hardware_heights.get(&codec).copied().unwrap_or(0)
    }

    /// The tallest picture VP9 or AV1 decodes in hardware, when every one
    /// of them decoding in hardware has a measured height; else 0.
    fn tallest_hardware(&self) -> u32 {
        let heights: Vec<u32> = [Codec::Vp9, Codec::Av1]
            .into_iter()
            .filter(|&c| self.allows(c) && self.hardware(c))
            .map(|c| self.hardware_height(c))
            .collect();
        if heights.is_empty() || heights.contains(&0) {
            return 0;
        }
        heights.into_iter().max().unwrap_or(0)
    }

    /// AV1 in hardware goes before VP9 in hardware unless its decoder stops
    /// lower than VP9's, as both measured.
    fn av1_first(&self) -> bool {
        let (av1, vp9) = (
            self.hardware_height(Codec::Av1),
            self.hardware_height(Codec::Vp9),
        );
        !(self.hardware(Codec::Vp9) && av1 > 0 && vp9 > av1)
    }

    /// - auto: AV1 hardware decoding, then VP9 hardware decoding, then H.264;
    ///   without verified hardware decoding H.264 first, then VP9 and AV1.
    /// - lowResource: H.264, then codecs with verified hardware decoding,
    ///   then the rest. Above 1080p the verified ones go first, as H.264
    ///   cannot reach that height.
    /// - quality: no preference (VP9, AV1, H.264, VP8 as a tie-break),
    ///   except that without AV1 hardware decoding VP9 comes first: at the
    ///   same size and frame rate it looks as good and costs the CPU less.
    pub fn codec_order(&self) -> Vec<Codec> {
        let all: Vec<Codec> = Codec::ALL.into_iter().filter(|&c| self.allows(c)).collect();
        let verified: Vec<Codec> = all
            .iter()
            .copied()
            .filter(|&c| matches!(c, Codec::Vp9 | Codec::Av1) && self.hardware(c))
            .collect();
        let h264: Vec<Codec> = all.iter().copied().filter(|&c| c == Codec::H264).collect();
        let front: Vec<Codec> = match self.strategy {
            Strategy::Quality if self.hardware(Codec::Av1) => vec![],
            Strategy::Quality => vec![Codec::Vp9],
            Strategy::Auto if self.hardware(Codec::Av1) && self.av1_first() => {
                [vec![Codec::Av1, Codec::Vp9], h264].concat()
            }
            Strategy::Auto if self.hardware(Codec::Av1) => {
                [vec![Codec::Vp9, Codec::Av1], h264].concat()
            }
            Strategy::Auto if self.hardware(Codec::Vp9) => {
                [vec![Codec::Vp9], h264, vec![Codec::Av1]].concat()
            }
            Strategy::Auto => [h264, vec![Codec::Vp9, Codec::Av1]].concat(),
            Strategy::LowResource => {
                let tall = self.max_height > 1080;
                [if tall { verified.clone() } else { vec![] }, h264, verified].concat()
            }
        };
        let mut order: Vec<Codec> = Vec::new();
        for codec in front.into_iter().chain(all.iter().copied()) {
            if all.contains(&codec) && !order.contains(&codec) {
                order.push(codec);
            }
        }
        order
    }

    /// The automatic quality cap: the tallest 16:9 picture a display shows
    /// ([Self::picture_height]), and 1080p until VP9
    /// or AV1 has been verified in hardware. A chosen cap, a codec
    /// restriction or the quality strategy is left alone (0).
    ///
    /// On battery with the low resource strategy a chosen cap still gives
    /// way to the automatic one where that is lower: a quality picked from
    /// the player's menu is saved for every video, and on mains power, so
    /// 2160p on a 1440p screen would otherwise keep decoding four times the
    /// pixels on battery.
    pub fn display_height(&self) -> u32 {
        if self.strategy == Strategy::Quality || !self.disabled.is_empty() {
            return 0;
        }
        if self.max_height == 0 {
            return self.automatic_height();
        }
        if !self.battery || self.strategy != Strategy::LowResource {
            return 0;
        }
        match self.automatic_height() {
            cap if cap > 0 && cap < self.max_height => cap,
            _ => 0,
        }
    }

    /// [Self::display_height] as if no cap were chosen.
    fn automatic_height(&self) -> u32 {
        const LADDER: [u32; 5] = [720, 1080, 1440, 2160, 4320];
        let modern = self.hardware(Codec::Vp9) || self.hardware(Codec::Av1);
        // Without VP9 or AV1 in hardware, 1080p (H.264); with them, as tall
        // as their hardware decoders go, so a taller picture never falls
        // to the CPU. The low resource strategy too: above 1080p only VP9
        // or AV1 is left, which would decode on the CPU.
        let decoder = if !modern {
            1080
        } else {
            self.tallest_hardware()
        };
        let display = match self.picture_height() {
            0 => 0,
            tallest => LADDER
                .into_iter()
                .find(|&h| h as f64 >= tallest as f64 * 0.95)
                .unwrap_or(0),
        };
        [decoder, display]
            .into_iter()
            .filter(|&h| h > 0)
            .min()
            .unwrap_or(0)
    }

    /// The tallest 16:9 picture a display shows, in physical pixels: on a
    /// 2560x1600 screen a full-screen video is 2560x1440, so a 1440p stream
    /// fills it pixel for pixel and 4K would only be scaled down. Taken
    /// over the screen's long side, as phones and tablets turn sideways to
    /// play full screen. 0 when unknown.
    fn picture_height(&self) -> u32 {
        if self.displays.is_empty() {
            return self.display;
        }
        self.displays
            .iter()
            .map(|&[width, height]| {
                let (long, short) = (width.max(height), width.min(height));
                short.min((u64::from(long) * 9 / 16) as u32)
            })
            .max()
            .unwrap_or(0)
    }

    /// [Settings::audio_language] as a filter on yt-dlp's `language` of an
    /// audio format, none for the original audio. Descriptive tracks
    /// (`en-desc`, with audio description for blind viewers) are played
    /// only when asked for by that code, never in place of a dub.
    fn language_filter(&self) -> String {
        let code = self.audio_language.trim();
        let plain = code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if code.is_empty() || !plain {
            return String::new();
        }
        // yt-dlp marks described sound in the language: `en-desc`.
        // `desc` alone is any the video has, as the setting asks for.
        if code == "desc" {
            return "[language*=desc]".to_owned();
        }
        if let Some(base) = code.strip_suffix("-desc") {
            return format!("[language^={base}][language*=desc]");
        }
        format!("[language^={code}][language!*=desc]")
    }

    /// Every alternative, the last `best` included, carries the exclude
    /// filters of the disabled codecs. The quality strategy is yt-dlp's own
    /// `bestvideo`, written `ytdl` when nothing restricts it.
    pub fn expression(&self) -> String {
        let height = if self.max_height > 0 {
            format!("[height<=?{}]", self.max_height)
        } else {
            String::new()
        };
        let exclude: String = Codec::ALL
            .into_iter()
            .filter(|&c| !self.allows(c))
            .map(Codec::exclude_filter)
            .collect();
        let audio = match self.audio {
            Audio::Best => "bestaudio",
            Audio::Medium => "bestaudio[abr<=?128]",
            Audio::Low => "bestaudio[abr<=?64]",
        };
        let language = self.language_filter();
        let limit = audio
            .strip_prefix("bestaudio")
            .unwrap_or_default()
            .to_owned();
        // The sound a video's own track says is the original comes before
        // whatever yt-dlp ranks first: YouTube can flag an automatic dub as
        // the default, and an old yt-dlp ranks by that.
        let originals = |exclude: &str, height: &str, limit: &str| {
            let mut out = vec![format!(
                "bestvideo{exclude}{height}+bestaudio[format_note*=original]{limit}"
            )];
            if !limit.is_empty() {
                out.push(format!(
                    "bestvideo{exclude}{height}+bestaudio[format_note*=original]"
                ));
            }
            out
        };
        // A dub in the language asked for comes first, then the original.
        let mut dubs: Vec<String> = Vec::new();
        if !language.is_empty() {
            dubs.push(format!(
                "bestvideo{exclude}{height}+bestaudio{language}{limit}"
            ));
            if !limit.is_empty() {
                dubs.push(format!("bestvideo{exclude}{height}+bestaudio{language}"));
            }
        }
        if self.strategy == Strategy::Quality {
            if height.is_empty()
                && exclude.is_empty()
                && self.audio == Audio::Best
                && dubs.is_empty()
            {
                return "ytdl".into();
            }
            dubs.extend(originals(&exclude, &height, &limit));
            dubs.push(format!("bestvideo{exclude}{height}+{audio}"));
            dubs.push(format!("best{exclude}{height}"));
            dubs.push(format!("best{exclude}"));
            return dubs.join("/");
        }
        let mut parts = dubs;
        parts.extend(originals(&exclude, &height, &limit));
        parts.push(format!("bestvideo{exclude}{height}+{audio}"));
        if audio != "bestaudio" {
            parts.push(format!("bestvideo{exclude}{height}+bestaudio"));
        }
        parts.push(format!("best{exclude}{height}"));
        parts.push(format!("best{exclude}"));
        parts.join("/")
    }

    /// Whether HDR pictures rank above standard range ones of the same size
    /// and frame rate: when asked for, or automatically with the quality
    /// strategy. Automatically too where the screen shows HDR as HDR and a
    /// codec HDR comes in (VP9 profile 2, AV1) decodes in hardware: the
    /// frames go to the screen without a GPU pass then. Not with the low
    /// resource strategy, as a 10-bit stream is the larger download.
    pub fn prefers_hdr(&self) -> bool {
        match self.hdr {
            Hdr::Auto => {
                self.strategy == Strategy::Quality
                    || (self.native_hdr
                        && self.strategy != Strategy::LowResource
                        && (self.hardware(Codec::Vp9) || self.hardware(Codec::Av1)))
            }
            Hdr::Sdr => false,
            Hdr::Hdr => true,
        }
    }

    /// Picture quality first, then standard range before HDR, then the
    /// preferred codec as a tie-break. The picture reaches the screen
    /// through an 8-bit standard range texture, so HDR only costs: a
    /// 10-bit decode (VP9 profile 2, which some hardware decoders lack,
    /// sending it to the CPU) and tone mapping on the GPU every frame.
    /// YouTube has every HDR video in standard range too.
    /// The quality strategy keeps yt-dlp's own ranking, but without AV1
    /// hardware decoding VP9 (HDR VP9 too) ranks above AV1 of the same
    /// size and frame rate; a size only AV1 has still wins.
    /// The HDR choice ([Settings::hdr]) turns the range rule around.
    pub fn format_sort(&self) -> Option<String> {
        let range = if self.prefers_hdr() {
            "hdr:12"
        } else {
            "hdr:sdr"
        };
        if self.strategy == Strategy::Quality {
            let av1 = self.hardware(Codec::Av1) || !self.allows(Codec::Vp9);
            return match (av1, self.prefers_hdr()) {
                (true, true) => None,
                (true, false) => Some(format!("res,fps,{range}")),
                (false, _) => Some(format!("res,fps,{range},vcodec:vp9.2")),
            };
        }
        self.codec_order()
            .first()
            .map(|c| format!("res,fps,{range},vcodec:{}", c.sort_name()))
    }

    pub fn policy(&self) -> Policy {
        Policy {
            order: self.codec_order().into_iter().map(name).collect(),
            expression: self.expression(),
            format_sort: self.format_sort(),
            display_height: self.display_height(),
        }
    }
}

/// The policy for the settings in [json], as JSON; null when it does not
/// parse. Free it with `lumtub_string_free`.
///
/// # Safety
/// [json] must be null or point to [len] readable bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_format_policy(json: *const u8, len: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, per this function's `#
    // Safety`.
    match serde_json::from_str::<Settings>(unsafe { lumtub_ffi::text(json, len) }) {
        Ok(settings) => lumtub_ffi::give_json(&settings.policy()),
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(json: &str) -> Settings {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn auto_uses_h264_until_hardware_is_verified() {
        let s = settings("{}");
        assert_eq!(s.policy().order, ["h264", "vp9", "av1", "vp8"]);
        assert!(
            s.expression()
                .starts_with("bestvideo+bestaudio[format_note*=original]/bestvideo+bestaudio/")
        );
        assert_eq!(
            settings(r#"{"hardware":["av1","vp9"]}"#).policy().order[..3],
            ["av1", "vp9", "h264"]
        );
        assert_eq!(
            settings(r#"{"hardware":["vp9"]}"#).policy().order[..3],
            ["vp9", "h264", "av1"]
        );
        assert_eq!(
            settings(r#"{"hardware":["av1"],"maxHeight":720}"#)
                .format_sort()
                .unwrap(),
            "res,fps,hdr:sdr,vcodec:av01"
        );
    }

    #[test]
    fn the_last_usable_codec_stays_on() {
        use CodecRefusal::{H264Needed, NothingLeft};
        let all = [Codec::H264, Codec::Vp9, Codec::Av1];
        assert_eq!(codec_refusal(&[], &all, &all), Some(NothingLeft));
        assert_eq!(codec_refusal(&[], &[Codec::H264], &[]), Some(H264Needed));
        assert_eq!(codec_refusal(&[], &[Codec::H264], &[Codec::Vp9]), None);
        assert_eq!(codec_refusal(&[Codec::H264], &[Codec::H264], &[]), None);
        assert_eq!(codec_refusal(&[], &[Codec::Av1, Codec::Vp9], &[]), None);
    }

    #[test]
    fn disabled_codecs_are_never_picked() {
        let s = settings(r#"{"disabled":["av1"],"hardware":["av1"]}"#);
        assert_eq!(s.policy().order, ["vp9", "h264", "vp8"]);
        assert_eq!(
            s.expression(),
            "bestvideo[vcodec!^=av01][vcodec!^=av1]+bestaudio[format_note*=original]/bestvideo[vcodec!^=av01][vcodec!^=av1]+bestaudio/best[vcodec!^=av01][vcodec!^=av1]/best[vcodec!^=av01][vcodec!^=av1]"
        );
    }

    #[test]
    fn low_resource_and_quality() {
        let s = settings(r#"{"strategy":"lowResource","hardware":["av1"]}"#);
        assert_eq!(s.policy().order, ["h264", "av1", "vp9", "vp8"]);
        let tall = settings(r#"{"strategy":"lowResource","maxHeight":2160,"hardware":["vp9"]}"#);
        assert_eq!(tall.policy().order[..2], ["vp9", "h264"]);
        assert_eq!(settings(r#"{"strategy":"quality"}"#).expression(), "ytdl");
        assert_eq!(
            settings(r#"{"strategy":"quality","maxHeight":480}"#).expression(),
            "bestvideo[height<=?480]+bestaudio[format_note*=original]/bestvideo[height<=?480]+bestaudio/best[height<=?480]/best"
        );
        assert_eq!(
            settings(r#"{"strategy":"quality"}"#).format_sort().unwrap(),
            "res,fps,hdr:12,vcodec:vp9.2"
        );
        assert_eq!(
            settings(r#"{"strategy":"quality"}"#).policy().order[0],
            "vp9"
        );
        assert_eq!(
            settings(r#"{"strategy":"quality","hardware":["av1"]}"#).format_sort(),
            None
        );
        assert_eq!(
            settings(r#"{"strategy":"quality","hardware":["av1"]}"#)
                .policy()
                .order,
            ["av1", "vp9", "h264", "vp8"]
        );
        assert_eq!(
            settings(r#"{"strategy":"quality","disabled":["vp9"]}"#).format_sort(),
            None
        );
        assert_eq!(
            settings(r#"{"audio":"low"}"#).expression(),
            "bestvideo+bestaudio[format_note*=original][abr<=?64]/bestvideo+bestaudio[format_note*=original]/bestvideo+bestaudio[abr<=?64]/bestvideo+bestaudio/best/best"
        );
    }

    #[test]
    fn a_dub_language_comes_before_the_original() {
        let original = settings("{}").expression();
        assert_eq!(settings(r#"{"audioLanguage":""}"#).expression(), original);
        assert_eq!(
            settings(r#"{"audioLanguage":"it"}"#).expression(),
            "bestvideo+bestaudio[language^=it][language!*=desc]/bestvideo+bestaudio[format_note*=original]/bestvideo+bestaudio/best/best"
        );
        assert_eq!(
            settings(r#"{"audioLanguage":"es-US","audio":"low","maxHeight":720}"#).expression(),
            "bestvideo[height<=?720]+bestaudio[language^=es-US][language!*=desc][abr<=?64]/bestvideo[height<=?720]+bestaudio[language^=es-US][language!*=desc]/bestvideo[height<=?720]+bestaudio[format_note*=original][abr<=?64]/bestvideo[height<=?720]+bestaudio[format_note*=original]/bestvideo[height<=?720]+bestaudio[abr<=?64]/bestvideo[height<=?720]+bestaudio/best[height<=?720]/best"
        );
        assert_eq!(
            settings(r#"{"audioLanguage":"it","strategy":"quality","disabled":["av1"]}"#)
                .expression(),
            "bestvideo[vcodec!^=av01][vcodec!^=av1]+bestaudio[language^=it][language!*=desc]/bestvideo[vcodec!^=av01][vcodec!^=av1]+bestaudio[format_note*=original]/bestvideo[vcodec!^=av01][vcodec!^=av1]+bestaudio/best[vcodec!^=av01][vcodec!^=av1]/best[vcodec!^=av01][vcodec!^=av1]"
        );
        assert_eq!(
            settings(r#"{"audioLanguage":"it]x"}"#).expression(),
            original
        );
        assert_eq!(
            settings(r#"{"audioLanguage":"en-desc"}"#).expression(),
            "bestvideo+bestaudio[language^=en][language*=desc]/bestvideo+bestaudio[format_note*=original]/bestvideo+bestaudio/best/best"
        );
        assert_eq!(
            settings(r#"{"audioLanguage":"desc"}"#).expression(),
            "bestvideo+bestaudio[language*=desc]/bestvideo+bestaudio[format_note*=original]/bestvideo+bestaudio/best/best"
        );
    }

    #[test]
    fn auto_prefers_hdr_on_an_hdr_screen() {
        assert!(settings(r#"{"nativeHdr":true,"hardware":["vp9"]}"#).prefers_hdr());
        assert!(settings(r#"{"nativeHdr":true,"hardware":["av1"]}"#).prefers_hdr());
        // No hardware decoder for an HDR codec: a 10-bit decode on the CPU.
        assert!(!settings(r#"{"nativeHdr":true,"hardware":["h264"]}"#).prefers_hdr());
        assert!(
            !settings(r#"{"nativeHdr":true,"strategy":"lowResource","hardware":["vp9"]}"#)
                .prefers_hdr()
        );
        assert!(!settings(r#"{"nativeHdr":true,"hdr":"sdr","hardware":["vp9"]}"#).prefers_hdr());
        assert!(!settings(r#"{"hardware":["vp9"]}"#).prefers_hdr());
        assert_eq!(
            settings(r#"{"nativeHdr":true,"hardware":["vp9"]}"#)
                .format_sort()
                .unwrap(),
            "res,fps,hdr:12,vcodec:vp9"
        );
    }

    #[test]
    fn hdr_choice() {
        assert_eq!(
            settings(r#"{"hdr":"hdr","hardware":["av1"]}"#)
                .format_sort()
                .unwrap(),
            "res,fps,hdr:12,vcodec:av01"
        );
        assert!(settings(r#"{"hdr":"hdr"}"#).prefers_hdr());
        assert!(!settings(r#"{"hdr":"sdr","strategy":"quality"}"#).prefers_hdr());
        assert_eq!(
            settings(r#"{"hdr":"sdr","strategy":"quality"}"#)
                .format_sort()
                .unwrap(),
            "res,fps,hdr:sdr,vcodec:vp9.2"
        );
        assert_eq!(
            settings(r#"{"hdr":"sdr","strategy":"quality","hardware":["av1"]}"#)
                .format_sort()
                .unwrap(),
            "res,fps,hdr:sdr"
        );
        assert_eq!(
            settings(r#"{"hdr":"hdr","strategy":"quality","hardware":["av1"]}"#).format_sort(),
            None
        );
        assert_eq!(
            settings(r#"{"hdr":"auto"}"#).format_sort().unwrap(),
            "res,fps,hdr:sdr,vcodec:avc"
        );
    }

    #[test]
    fn hardware_heights_cap_and_order() {
        let phone = settings(
            r#"{"display":2160,"hardware":["vp9","av1"],"hardwareHeights":{"vp9":2160,"av1":1080}}"#,
        );
        assert_eq!(phone.display_height(), 2160);
        assert_eq!(phone.policy().order[..3], ["vp9", "av1", "h264"]);
        let small =
            settings(r#"{"display":2160,"hardware":["vp9"],"hardwareHeights":{"vp9":1440}}"#);
        assert_eq!(small.display_height(), 1440);
        let low = settings(
            r#"{"strategy":"lowResource","hardware":["vp9"],"hardwareHeights":{"vp9":1440}}"#,
        );
        assert_eq!(low.display_height(), 1440);
        // A height not measured leaves the cap to the display.
        let unknown =
            settings(r#"{"display":2160,"hardware":["vp9","av1"],"hardwareHeights":{"vp9":1440}}"#);
        assert_eq!(unknown.display_height(), 2160);
        assert_eq!(unknown.policy().order[0], "av1");
        let chosen =
            settings(r#"{"maxHeight":2160,"hardware":["vp9"],"hardwareHeights":{"vp9":1440}}"#);
        assert_eq!(chosen.display_height(), 0);
    }

    #[test]
    fn battery_low_resource_lowers_a_chosen_cap() {
        let cap = |json: &str| settings(json).display_height();
        let base = r#""hardware":["vp9"],"displays":[[2560,1600]]"#;
        // The user's laptop: 2160p picked in the player, 1440p screen.
        assert_eq!(
            cap(&format!(
                r#"{{{base},"maxHeight":2160,"strategy":"lowResource","battery":true}}"#
            )),
            1440
        );
        // Plugged in, or another battery strategy: the chosen cap stays.
        assert_eq!(
            cap(&format!(
                r#"{{{base},"maxHeight":2160,"strategy":"lowResource"}}"#
            )),
            0
        );
        assert_eq!(
            cap(&format!(
                r#"{{{base},"maxHeight":2160,"strategy":"auto","battery":true}}"#
            )),
            0
        );
        // A chosen cap below the screen's stays.
        assert_eq!(
            cap(&format!(
                r#"{{{base},"maxHeight":720,"strategy":"lowResource","battery":true}}"#
            )),
            0
        );
        // Without VP9 or AV1 in hardware: 1080p, where H.264 goes.
        assert_eq!(
            cap(
                r#"{"displays":[[2560,1600]],"maxHeight":2160,"strategy":"lowResource","battery":true}"#
            ),
            1080
        );
    }

    #[test]
    fn display_cap() {
        assert_eq!(settings(r#"{"display":2160}"#).display_height(), 1080);
        assert_eq!(
            settings(r#"{"display":2160,"hardware":["vp9"]}"#).display_height(),
            2160
        );
        assert_eq!(
            settings(r#"{"display":1440,"hardware":["vp9"]}"#).display_height(),
            1440
        );
        assert_eq!(
            settings(r#"{"display":0,"hardware":["vp9"]}"#).display_height(),
            0
        );
        assert_eq!(
            settings(r#"{"display":2160,"maxHeight":720}"#).display_height(),
            0
        );
    }

    #[test]
    fn display_cap_fits_a_wide_picture() {
        let cap = |displays: &str| {
            settings(&format!(r#"{{"hardware":["vp9"],"displays":{displays}}}"#)).display_height()
        };
        // 16:10 screens: the full-screen picture is 16:9 and shorter.
        assert_eq!(cap("[[2560,1600]]"), 1440);
        assert_eq!(cap("[[1920,1200]]"), 1080);
        assert_eq!(cap("[[2880,1800]]"), 2160);
        // 16:9 and ultrawide screens keep their height.
        assert_eq!(cap("[[3840,2160]]"), 2160);
        assert_eq!(cap("[[2560,1440]]"), 1440);
        assert_eq!(cap("[[3440,1440]]"), 1440);
        assert_eq!(cap("[[1366,768]]"), 1080);
        // A phone held upright plays full screen sideways.
        assert_eq!(cap("[[1080,2400]]"), 1080);
        assert_eq!(cap("[[1440,3200]]"), 1440);
        // The best of several screens.
        assert_eq!(cap("[[1920,1080],[3840,2160]]"), 2160);
        assert_eq!(cap("[]"), 0);
        assert_eq!(
            settings(r#"{"hardware":["vp9"],"display":1600,"displays":[[2560,1600]]}"#)
                .display_height(),
            1440
        );
    }
}
