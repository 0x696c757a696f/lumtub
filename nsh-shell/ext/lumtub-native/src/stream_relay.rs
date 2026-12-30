//! The addresses libmpv opens for a resolved video: through the core's
//! loopback relay where lumtub-player's `playback_relay` says so
//! (lib/app/playback_open.dart), one relay for the app's life. The relay
//! serves only the last few registered streams, so nothing grows.

use std::sync::{Arc, LazyLock};
use std::time::{SystemTime, UNIX_EPOCH};

use lumtub_net::roots::Roots;
use lumtub_net::tls::Quantum;
use lumtub_player::playback_relay::{self, Via};
use lumtub_player::relay::{Relay, Web};

use crate::stream::Addresses;

static RELAY: LazyLock<Option<Relay>> = LazyLock::new(|| {
    Relay::start(Arc::new(Web::default()))
        .inspect_err(|e| crate::app_warn!("could not start the local relay: {e}"))
        .ok()
});

/// What `loadfile` takes for one video.
pub(crate) struct Opening {
    pub(crate) video: String,
    pub(crate) audio: Option<String>,
    pub(crate) user_agent: String,
    /// None for a relayed stream: the relay goes through the proxy itself,
    /// and libmpv must reach the loopback address directly.
    pub(crate) proxy: Option<String>,
    pub(crate) relayed: bool,
    pub(crate) split: bool,
}

/// Whether the certificate settings are ones only the relay can follow, so
/// it is not left out after a failure (`_strictTls`).
pub(crate) fn strict_tls() -> bool {
    let tls = lumtub_net::tls::current();
    !matches!(tls.roots, Roots::System)
        || tls.quantum == Quantum::Require
        || tls.restrict != lumtub_net::pins::Restrict::OFF
}

/// What the relay has to say goes to the app's log.
pub(crate) fn drain_log() {
    if let Some(relay) = RELAY.as_ref() {
        for line in relay.take_log() {
            crate::app_info!("relay: {line}");
        }
    }
}

/// The addresses to open for [addresses], with the relay and the live
/// split as far as earlier failures allow them.
pub(crate) fn open(addresses: &Addresses, use_relay: bool, use_split: bool) -> Opening {
    drain_log();
    let relay = RELAY.as_ref().filter(|_| use_relay);
    let proxy = addresses.proxy.as_deref();
    if let Some(live) = &addresses.live {
        let pair = format!(
            "{}-{}",
            addresses.id,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_micros())
        );
        if let Some(found) = playback_relay::open_live(relay, live, proxy, use_split, &pair) {
            return Opening {
                video: found.url,
                audio: found.sound,
                user_agent: found.user_agent,
                proxy: addresses.proxy.clone().filter(|_| !found.relayed),
                relayed: found.relayed,
                split: found.split,
            };
        }
    }
    let via = Via {
        user_agent: addresses.user_agent.clone(),
        proxy: addresses.proxy.clone(),
    };
    // Nothing else can play one, so the relay is not left out of it.
    let ended = addresses.ended.as_ref().zip(RELAY.as_ref());
    if let Some(video) = ended.and_then(|(e, relay)| playback_relay::open_ended(relay, e, &via)) {
        return Opening {
            video,
            audio: None,
            user_agent: addresses.user_agent.clone(),
            proxy: None,
            relayed: true,
            split: false,
        };
    }
    let served = relay.and_then(|relay| {
        playback_relay::files(relay, &addresses.video, addresses.audio.as_deref(), &via)
    });
    let relayed = served.is_some();
    let (video, audio) =
        served.unwrap_or_else(|| (addresses.video.clone(), addresses.audio.clone()));
    Opening {
        video,
        audio,
        user_agent: addresses.user_agent.clone(),
        proxy: addresses.proxy.clone().filter(|_| !relayed),
        relayed,
        split: false,
    }
}
