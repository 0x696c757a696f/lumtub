//! The libmpv options that follow from the device and the playback
//! strategy, as lumtub-player's `engine` decides them
//! (lib/player_option_applicator.dart).

use lumtub_player::engine;

use crate::mpv::Mpv;
use crate::playback::Settings;

/// The options a player starts with beyond [Settings::options]; the
/// person's own mpv lines come after them.
pub(crate) fn options(chosen: &Settings) -> Vec<(String, String)> {
    let strategy = crate::formats::strategy();
    let light = strategy == "lowResource";
    let mut out: Vec<(&str, String)> = cache(chosen, light, false).into();
    out.push(("curl-max-request-size", engine::CURL_REQUEST_SIZE.into()));
    out.extend(engine::text_cache_options(
        light || lumtub_platform::memory::low(),
    ));
    let phone = cfg!(any(target_os = "android", target_os = "ios"));
    let grain = engine::film_grain(strategy == "quality", light, phone);
    out.push(("vd-lavc-film-grain", grain.into()));
    // Android's player names its own decoders.
    if !cfg!(target_os = "android") {
        let software = crate::formats::software_codecs();
        out.push(("hwdec-codecs", engine::hwdec_codecs(&software)));
    }
    let apart = cfg!(any(windows, target_os = "macos", target_os = "ios"));
    if let Some(threads) = engine::hwdec_threads(chosen.hwdec, apart) {
        out.push(("hwdec-threads", threads.into()));
    }
    #[cfg(target_os = "linux")]
    if let Some(outputs) = audio_outputs() {
        out.push(("ao", outputs.into()));
    }
    if light {
        out.extend(crate::rendering::FAST.map(|(name, value)| (name, value.to_owned())));
    }
    // With `config=no` libmpv keeps no shader cache unless given a folder.
    if let Some(folder) = crate::ytdlp::app_root().map(|r| r.join("cache").join("shaders"))
        && std::fs::create_dir_all(&folder).is_ok()
        && let Some(folder) = folder.to_str()
    {
        out.push(("gpu-shader-cache-dir", folder.to_owned()));
    }
    out.into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// The audio outputs libmpv may open, none for any: without a PipeWire
/// server its PipeWire output can crash, also when it only lists devices.
#[cfg(target_os = "linux")]
pub(crate) fn audio_outputs() -> Option<&'static str> {
    let var = |name: &str| std::env::var(name).ok();
    let served = engine::pipewire_socket(var).is_some_and(|s| std::path::Path::new(&s).exists());
    (!served).then_some(engine::AO_WITHOUT_PIPEWIRE)
}

/// lumtub-player's cache sizes; a device with little memory keeps only a
/// quarter of its smaller cache of what was played.
fn cache(chosen: &Settings, light: bool, away: bool) -> [(&'static str, String); 5] {
    let mut out = engine::cache_options(chosen.cache_seconds, chosen.cache_mib, light, away);
    if lumtub_platform::memory::low() && !light && !away {
        let back = (chosen.cache_mib / 4).clamp(8, 50);
        out[2] = ("demuxer-max-back-bytes", format!("{back}MiB"));
    }
    out
}

/// The smaller cache while a phone's app is away (`_backgroundCache`) or a
/// paused video is long out of sight on a computer (crate::parking), and
/// the full one again after it. A TV keeps the full one.
pub(crate) fn background(mpv: &Mpv, away: bool) {
    if away && crate::tv::is_tv() {
        return;
    }
    let chosen = crate::playback::settings();
    let light = crate::formats::strategy() == "lowResource";
    for (name, value) in cache(&chosen, light, away) {
        mpv.set_property(name, &value);
    }
}
