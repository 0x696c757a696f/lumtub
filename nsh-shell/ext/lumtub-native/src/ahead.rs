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
    /// The pointer rests on the card of video `id`, and nothing plays.
    pub async fn rest(id: String) -> Result<(), String> {
        if !search::is_video_id(&id) {
            return Ok(());
        }
        let (width, height) = stream::screen();
        let settings = stream::settings(width, height, 0);
        on_core(async move {
            let not_now = power::saving()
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
}

/// Whether the connection is metered, where the system says so.
pub(crate) fn metered() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android_phone::metered()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}
