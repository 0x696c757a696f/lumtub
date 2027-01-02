//! Asks YouTube how a video plays while the pointer rests on its card
//! (lib/app/video_details.dart `prefetch`), so that it opens at once: the
//! quick start's one request and never a yt-dlp run. Not on battery, over a
//! metered connection, for a downloaded video, with Piped or Invidious
//! chosen, or for ten minutes after YouTube refused this network.

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use lumtub_extractor::ahead::Ahead;
use lumtub_net::http;
use lumtub_player::format_policy::Settings;
use nsh_core::prelude::*;
use tokio::sync::OnceCell;

use crate::stream::{self, Addresses, Playable};
use crate::youtube::{on_core, quick_start};
use crate::{cooldowns, downloads, power, proxy, relay, search};

/// The pause after a refusal, in ms and by the name the Flutter app keeps
/// it under (`refusalPause`).
const PAUSE_MS: i64 = 10 * 60 * 1000;
const PAUSE: &str = "prefetch";

type Key = (String, Settings);
type Answer = OnceCell<Option<(Playable, Addresses)>>;

static AHEAD: LazyLock<Mutex<Ahead<Key, Answer>>> = LazyLock::new(Mutex::default);

fn ahead() -> MutexGuard<'static, Ahead<Key, Answer>> {
    AHEAD.lock().expect("lock poisoned by a panic")
}

/// YouTube refused this network: nothing is asked for ahead for a while.
pub(crate) fn pause() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    cooldowns::set(PAUSE, Some(now + PAUSE_MS));
}

/// YouTube answered a video again: asking ahead resumes, unless it was the
/// account that got it through and not this network.
pub(crate) fn answers_again() {
    if cooldowns::until(PAUSE).is_some() && !crate::account::recently_blocked() {
        cooldowns::set(PAUSE, None);
        crate::app_info!("YouTube answers this address again; prefetching resumes");
    }
}

async fn answer((id, settings): &Key) -> Option<(Playable, Addresses)> {
    let route = proxy::route().await;
    let (playable, mut addresses) = quick_start(id, settings).await?;
    addresses.proxy = route.mpv;
    Some((playable, addresses))
}

fn start(key: Key) {
    let Some(cell) = ahead().ask(key.clone(), Instant::now()) else {
        return;
    };
    http::runtime().spawn(async move {
        let found = cell.get_or_init(|| answer(&key)).await.is_some();
        let next = ahead().ended(&key, found, Instant::now());
        if let Some(next) = next {
            start(next);
        }
    });
}

/// The answer asked for ahead for video [id] under [settings], waited for
/// while it is on its way; none when there is none or the way to YouTube
/// changed since.
pub(crate) async fn taken(id: &str, settings: &Settings) -> Option<(Playable, Addresses)> {
    let key = (id.to_owned(), settings.clone());
    let cell = ahead().take(&key, Instant::now())?;
    let found = on_core(async move { Ok(cell.get_or_init(|| answer(&key)).await.clone()) })
        .await
        .ok()??;
    (proxy::route().await.mpv == found.1.proxy).then_some(found)
}

/// Asking for a video before it is opened.
#[module]
pub struct Prefetch;

#[module]
impl Prefetch {
    /// The pointer rests on the card of video `id`, and nothing plays, or
    /// `id` is next in line and the video before it plays steadily.
    pub async fn rest(id: String) -> Result<(), String> {
        if !search::is_video_id(&id) {
            return Ok(());
        }
        note_network();
        let displays = crate::displays::sizes();
        let settings = stream::settings(&displays, 0);
        on_core(async move {
            let not_now = power::saving()
                || crate::formats::strategy() == "lowResource"
                || metered()
                || !relay::order(false, false).is_empty()
                || cooldowns::until(PAUSE).is_some()
                || downloads::finished_file(&id).is_some();
            if !not_now {
                start((id, settings));
            }
            Ok(())
        })
        .await
    }

    /// Whether the video just opened starts playing by itself: with
    /// Settings' `autoplay`, and when that is kept off mobile data
    /// (`unmetered_only`) not while its playing costs the user.
    pub fn autoplays(autoplay: bool, unmetered_only: bool) -> bool {
        let costs = OPENED_COSTS.load(std::sync::atomic::Ordering::Relaxed);
        starts_itself(autoplay, unmetered_only, costs)
    }

    /// The height a video opens at, 0 for Auto: Settings' [quality], on a
    /// connection that costs the user no more than [on_metered] (0: the
    /// same). `costs` is what the page knows of the connection: a call made
    /// while a page is built cannot read it itself.
    pub fn opening_height(quality: f64, on_metered: f64, costs: bool) -> f64 {
        opening_height(quality, on_metered, costs || metered())
    }
}

/// Whether the video opened last plays over a connection that costs the
/// user. Kept as the video is asked for: the page asks whether it starts
/// by itself in a call that runs outside the core, where what NSH knows of
/// the connection cannot be read.
static OPENED_COSTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A video is opened, `from_file` or over the connection, which
/// [`note_network`] has just looked at.
pub(crate) fn note_opening(from_file: bool) {
    OPENED_COSTS.store(
        !from_file && metered(),
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn opening_height(quality: f64, on_metered: f64, metered: bool) -> f64 {
    match (metered && on_metered > 0.0, quality > 0.0) {
        (true, true) => quality.min(on_metered),
        (true, false) => on_metered,
        (false, _) => quality,
    }
}

fn starts_itself(autoplay: bool, unmetered_only: bool, metered: bool) -> bool {
    autoplay && !(unmetered_only && metered)
}

/// What NSH last said of the connection: it costs the user, or the user
/// asked to save data on it.
#[cfg(not(target_os = "android"))]
static METERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keeps what NSH knows of the connection (the system's path monitor on iOS
/// and macOS, the connection's cost on Windows) for the threads that cannot
/// ask. On the interface's thread only.
pub(crate) fn note_network() {
    #[cfg(not(target_os = "android"))]
    {
        let network = nsh_core::element::untracked(nsh_core::element::network);
        METERED.store(costs(network), std::sync::atomic::Ordering::Relaxed);
    }
}

/// A connection that costs the user (mobile data, a phone's hotspot, one
/// set as metered) or one the user asked to save data on.
#[cfg(not(target_os = "android"))]
fn costs(network: nsh_core::platform::Network) -> bool {
    network.expensive || network.constrained
}

/// Whether the connection is metered, where the system says so: Android's
/// own answer, elsewhere what [`note_network`] kept.
pub(crate) fn metered() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android_phone::metered()
    }
    #[cfg(not(target_os = "android"))]
    {
        METERED.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use nsh_core::platform::{Network, NetworkKind};

    use std::sync::atomic::Ordering::Relaxed;

    use super::{METERED, OPENED_COSTS, costs, note_opening, opening_height, starts_itself};

    #[test]
    fn a_video_from_a_file_costs_nothing_on_any_connection() {
        METERED.store(true, Relaxed);
        note_opening(false);
        assert!(OPENED_COSTS.load(Relaxed));
        note_opening(true);
        assert!(!OPENED_COSTS.load(Relaxed));
        METERED.store(false, Relaxed);
        note_opening(false);
        assert!(!OPENED_COSTS.load(Relaxed));
    }

    #[test]
    fn mobile_data_opens_a_video_smaller_never_larger() {
        assert_eq!(opening_height(1080.0, 480.0, true), 480.0);
        assert_eq!(opening_height(1080.0, 480.0, false), 1080.0);
        assert_eq!(opening_height(0.0, 480.0, true), 480.0);
        assert_eq!(opening_height(360.0, 720.0, true), 360.0);
        assert_eq!(opening_height(720.0, 0.0, true), 720.0);
    }

    #[test]
    fn a_video_kept_off_mobile_data_opens_paused_only_there() {
        assert!(starts_itself(true, false, true));
        assert!(starts_itself(true, true, false));
        assert!(!starts_itself(true, true, true));
        assert!(!starts_itself(false, false, false));
        assert!(!starts_itself(false, true, false));
    }

    #[test]
    fn mobile_data_and_data_saving_are_metered_and_plain_wifi_is_not() {
        let wifi = Network::new(NetworkKind::Wifi);
        assert!(!costs(wifi));
        assert!(!costs(Network::default()));
        assert!(costs(wifi.expensive(true)));
        assert!(costs(wifi.constrained(true)));
    }
}
