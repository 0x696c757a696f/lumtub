//! The player's finer settings, as the Flutter app's
//! (lib/player_settings.dart): picture adjustments and audio delay, a custom
//! audio filter, `--autosync`, direct rendering and the person's own lines
//! in mpv.conf form, which are applied after every other option.

use nsh_core::prelude::*;
use std::sync::{OnceLock, RwLock};

/// The picture properties offered, each with how far it may go either way;
/// brightness stops short of mpv's ±100, which turns the picture all black
/// or all white (`pictureLimit`).
pub(crate) const PICTURE: [(&str, i32); 5] = [
    ("brightness", 50),
    ("contrast", 100),
    ("saturation", 100),
    ("gamma", 100),
    ("hue", 100),
];
/// How far the sound may be moved against the picture, in milliseconds.
const AUDIO_DELAY_MS: std::ops::RangeInclusive<i32> = -5000..=5000;
/// `--autosync`'s range; 0 turns it off.
const AUTOSYNC: std::ops::RangeInclusive<u32> = 0..=100;
/// `--vd-lavc-dr`'s choices.
const DIRECT: [&str; 3] = ["auto", "yes", "no"];
/// The longest custom text kept: the mpv.conf lines and the audio filter.
const CONF_MAX: usize = 200_000;
const FILTER_MAX: usize = 4000;
const VALUE_MAX: usize = 500;

/// Options a custom line may not set: ones that load code or files, write
/// files, or would break how the shell draws and controls playback.
const BLOCKED: &[&str] = &[
    "vo",
    "wid",
    "include",
    "config",
    "config-dir",
    "ytdl",
    "ytdl-path",
    "idle",
    "keep-open",
    "force-window",
    "log-file",
    "o",
    "of",
    "ofopts",
    "ovc",
    "ovcopts",
    "oac",
    "oacopts",
    "stream-record",
    "record-file",
    "input-conf",
    "use-filedir-conf",
    "watch-later-dir",
    "watch-later-directory",
    "screenshot-directory",
    "screenshot-dir",
    "profile",
    "external-file",
    "external-files",
    "stream-lavf-o",
    "demuxer-lavf-o",
    "af",
    "vf",
];

/// Beginnings of names a custom line may not set: scripts, shaders,
/// yt-dlp's raw options (which could hand it `exec=`) and TLS.
const BLOCKED_PREFIXES: &[&str] = &[
    "script",
    "load-",
    "input-ipc",
    "dump-",
    "glsl-shader",
    "lua",
    "ytdl-raw-options",
    "ao-pcm",
    "tls-",
];

/// Audio filters that read files or load code; a custom filter holding
/// one is not used.
const BLOCKED_FILTERS: &[&str] = &[
    "movie",
    "amovie",
    "ladspa",
    "lv2",
    "vapoursynth",
    "sofalizer",
];

/// Why a custom line was left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    Profile,
    Name,
    Blocked,
    Value,
}

impl Problem {
    /// The name the settings page knows it by.
    fn name(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Name => "name",
            Self::Blocked => "blocked",
            Self::Value => "value",
        }
    }
}

/// A custom line that was left out.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Rejected {
    pub line: String,
    /// `profile`, `name`, `blocked` or `value`.
    pub problem: String,
}

/// What came of the custom lines.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConfCheck {
    pub options: u32,
    pub rejected: Vec<Rejected>,
}

/// Why option [key] = [value] may not be set, if it may not.
fn problem(key: &str, value: &str) -> Option<Problem> {
    // No '/': libmpv also takes `options/<name>`, which would get past the
    // names below.
    let mut chars = key.chars();
    let named = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !named {
        return Some(Problem::Name);
    }
    // libmpv reads '_' as '-' and takes list forms such as `<name>-append`.
    let dashed = key.replace('_', "-");
    let name = [
        "-set", "-append", "-add", "-pre", "-clr", "-remove", "-del", "-toggle",
    ]
    .iter()
    .find_map(|suffix| dashed.strip_suffix(suffix))
    .unwrap_or(&dashed);
    if BLOCKED.contains(&name)
        || BLOCKED_PREFIXES
            .iter()
            .any(|p| name.starts_with(p) || dashed.starts_with(p))
    {
        return Some(Problem::Blocked);
    }
    if value.len() > VALUE_MAX || value.contains(['\r', '\n', ';']) {
        return Some(Problem::Value);
    }
    None
}

/// Reads mpv.conf form: `key=value`, `key = value`, `--key=value`, a bare
/// `key` for yes and `no-key` for no, with `#` comments (`parseMpvConf`).
pub(crate) fn parse(text: &str) -> (Vec<(String, String)>, Vec<Rejected>) {
    let mut options: Vec<(String, String)> = Vec::new();
    let mut rejected = Vec::new();
    for raw in text.lines() {
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bytes = line.as_bytes();
        if let Some(at) =
            (1..bytes.len()).find(|&i| bytes[i] == b'#' && bytes[i - 1].is_ascii_whitespace())
        {
            line = line[..at].trim();
        }
        if line.starts_with('[') {
            rejected.push(Rejected {
                line: raw.trim().into(),
                problem: Problem::Profile.name().into(),
            });
            continue;
        }
        let line = line.strip_prefix("--").unwrap_or(line);
        let (mut key, mut value) = match line.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_owned()),
            None => (line.trim().to_ascii_lowercase(), "yes".to_owned()),
        };
        if !line.contains('=')
            && key.len() > 3
            && let Some(name) = key.strip_prefix("no-").map(str::to_owned)
        {
            key = name;
            value = "no".into();
        }
        if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            value = value[1..value.len() - 1].to_owned();
        }
        match problem(&key, &value) {
            None => {
                options.retain(|(k, _)| *k != key);
                options.push((key, value));
            }
            Some(problem) => rejected.push(Rejected {
                line: raw.trim().into(),
                problem: problem.name().into(),
            }),
        }
    }
    (options, rejected)
}

/// Whether [filter] may go into libmpv's audio chain.
/// The options of the mpv.conf lines [conf], and what became of each line.
fn read(conf: &str) -> (Vec<(String, String)>, ConfCheck) {
    let (custom, rejected) = parse(if conf.len() > CONF_MAX { "" } else { conf });
    let options = u32::try_from(custom.len()).unwrap_or(u32::MAX);
    (custom, ConfCheck { options, rejected })
}

fn usable_filter(filter: &str) -> bool {
    filter.len() <= FILTER_MAX
        && !filter.contains(['\r', '\n'])
        && !filter
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|word| BLOCKED_FILTERS.contains(&word.to_ascii_lowercase().as_str()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tuning {
    /// Brightness, contrast, saturation, gamma and hue, as [PICTURE].
    picture: [i32; 5],
    audio_delay_ms: i32,
    audio_filter: String,
    autosync: u32,
    direct: &'static str,
    /// iOS: other apps' sound plays on with the video.
    mix_with_others: bool,
    custom: Vec<(String, String)>,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            picture: [0; 5],
            audio_delay_ms: 0,
            audio_filter: String::new(),
            autosync: 0,
            direct: DIRECT[0],
            mix_with_others: false,
            custom: Vec::new(),
        }
    }
}

impl Tuning {
    /// The options a running player takes at once.
    pub(crate) fn live(&self) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, String)> = PICTURE
            .iter()
            .zip(self.picture)
            .map(|((name, _), value)| (*name, value.to_string()))
            .collect();
        out.push((
            "audio-delay",
            format!("{:.3}", f64::from(self.audio_delay_ms) / 1000.0),
        ));
        out.push(("audio-device", crate::audio_output::device()));
        // 画质增强's shaders, then the warm light's over the result.
        let upscale = if crate::formats::upscaling_allowed() {
            crate::upscale::option(crate::playback::settings().upscaling)
        } else {
            String::new()
        };
        let warm = crate::warm::shader_file(crate::warm::warmth()).unwrap_or_default();
        let shaders: Vec<String> = [upscale, warm]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        out.push((
            "glsl-shaders",
            shaders.join(if cfg!(windows) { ";" } else { ":" }),
        ));
        out
    }

    /// Whether only libmpv's own renderer shows the picture as chosen
    /// (`needsRenderer`).
    #[cfg(target_os = "android")]
    pub(crate) fn needs_drawing(&self) -> bool {
        self.picture.iter().any(|value| *value != 0) || !self.custom.is_empty()
    }

    /// Whether other apps' sound plays along (iOS).
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    pub(crate) fn mixes_with_others(&self) -> bool {
        self.mix_with_others
    }

    /// The names the custom lines set.
    pub(crate) fn custom_names(&self) -> Vec<String> {
        self.custom.iter().map(|(name, _)| name.clone()).collect()
    }

    /// The options a player starts with, the custom lines last; a custom
    /// audio filter replaces the normalization one.
    pub(crate) fn options(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .live()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        if !self.audio_filter.is_empty() {
            out.push(("af".into(), self.audio_filter.clone()));
        }
        out.push(("autosync".into(), self.autosync.to_string()));
        out.push(("vd-lavc-dr".into(), self.direct.into()));
        // mpv's iOS audio output mixes with other apps unless exclusive,
        // and iOS lists only apps that do not mix in Now Playing.
        if cfg!(target_os = "ios") {
            let exclusive = if self.mix_with_others { "no" } else { "yes" };
            out.push(("audio-exclusive".into(), exclusive.into()));
        }
        out.extend(self.custom.iter().cloned());
        out
    }
}

fn kept() -> &'static RwLock<Tuning> {
    static KEPT: OnceLock<RwLock<Tuning>> = OnceLock::new();
    KEPT.get_or_init(|| RwLock::new(Tuning::default()))
}

/// The tuning now.
pub(crate) fn tuning() -> Tuning {
    kept().read().expect("lock poisoned by a panic").clone()
}

/// A whole number in [range], if [n] is one.
fn whole<T: TryFrom<i64> + PartialOrd>(n: f64, range: &std::ops::RangeInclusive<T>) -> Option<T> {
    if n.fract() != 0.0 || !n.is_finite() || n.abs() > 1e9 {
        return None;
    }
    T::try_from(n as i64).ok().filter(|v| range.contains(v))
}

/// The player's finer settings, handed over from the settings page.
#[module]
pub struct PlayerTuning;

#[module]
impl PlayerTuning {
    /// Uses [picture] (brightness, contrast, saturation, gamma, hue) and
    /// the audio delay [audio_delay_ms]; a playing video takes them at once
    /// through the player's `tune` command. False, and nothing changed,
    /// when one is out of range.
    pub fn adjust(picture: Vec<f64>, audio_delay_ms: f64) -> bool {
        if picture.len() != PICTURE.len() {
            return false;
        }
        let mut values = [0; 5];
        for ((value, (_, limit)), out) in picture.iter().zip(PICTURE).zip(values.iter_mut()) {
            let Some(v) = whole(*value, &(-limit..=limit)) else {
                return false;
            };
            *out = v;
        }
        let Some(delay) = whole(audio_delay_ms, &AUDIO_DELAY_MS) else {
            return false;
        };
        let mut kept = kept().write().expect("lock poisoned by a panic");
        kept.picture = values;
        kept.audio_delay_ms = delay;
        true
    }

    /// Uses the custom [audio_filter] (empty for none), [autosync], direct
    /// rendering [direct] (`auto`, `yes`, `no`), [mix_with_others] (iOS) and
    /// the mpv.conf lines [conf] from the next video on; says how many lines were taken and
    /// which were not. A filter or choice that cannot be used is left as
    /// it was.
    pub fn set(
        conf: String,
        audio_filter: String,
        autosync: f64,
        direct: String,
        mix_with_others: bool,
    ) -> ConfCheck {
        let (custom, check) = read(&conf);
        let mut kept = kept().write().expect("lock poisoned by a panic");
        if usable_filter(audio_filter.trim()) {
            kept.audio_filter = audio_filter.trim().to_owned();
        }
        if let Some(sync) = whole(autosync, &AUTOSYNC) {
            kept.autosync = sync;
        }
        if let Some(d) = DIRECT.into_iter().find(|d| *d == direct) {
            kept.direct = d;
        }
        kept.mix_with_others = mix_with_others;
        kept.custom = custom;
        check
    }

    /// How many of the mpv.conf lines [conf] could be used, and which not.
    pub fn check_conf(conf: String) -> ConfCheck {
        read(&conf).1
    }

    /// Whether [filter] could be used as the custom audio filter.
    pub fn filter_usable(filter: String) -> bool {
        usable_filter(filter.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conf_lines_are_read_like_mpv() {
        let (options, rejected) = parse(
            "# comment\n--demuxer-readahead-secs=20\nvolume = 80 # loud\nno-osc\n\
             sub-ass\nalang=\"en,ja\"\n[profile]\nscript=evil.lua\nscript_opts-append=x\n\
             options/vo=null\nvf=lavfi=[movie=/etc/passwd]\nload-scripts=yes\n\
             title=a;b\nvolume=90",
        );
        assert_eq!(
            options,
            [
                ("demuxer-readahead-secs", "20"),
                ("osc", "no"),
                ("sub-ass", "yes"),
                ("alang", "en,ja"),
                ("volume", "90"),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
        );
        let problems: Vec<&str> = rejected.iter().map(|r| r.problem.as_str()).collect();
        assert_eq!(
            problems,
            [
                "profile", "blocked", "blocked", "name", "blocked", "blocked", "value"
            ]
        );
    }

    #[test]
    fn filters_that_read_files_are_refused() {
        assert!(usable_filter("loudnorm=I=-14:LRA=7:TP=-2"));
        assert!(usable_filter(""));
        assert!(!usable_filter("lavfi=[amovie=/etc/passwd]"));
        assert!(!usable_filter("lavfi=[ladspa=file=x]"));
        assert!(!usable_filter("loudnorm\nI=-1"));
    }

    #[test]
    fn adjustments_stay_in_range() {
        assert!(PlayerTuning::adjust(
            vec![10.0, 0.0, -20.0, 0.0, 5.0],
            120.0
        ));
        let live = tuning().live();
        assert!(live.contains(&("brightness", "10".into())));
        assert!(live.contains(&("audio-delay", "0.120".into())));
        assert!(!PlayerTuning::adjust(vec![60.0, 0.0, 0.0, 0.0, 0.0], 0.0));
        assert!(!PlayerTuning::adjust(vec![0.0; 4], 0.0));
        assert!(!PlayerTuning::adjust(vec![0.0; 5], 6000.0));
        assert!(PlayerTuning::adjust(vec![0.0; 5], 0.0));
    }
}
