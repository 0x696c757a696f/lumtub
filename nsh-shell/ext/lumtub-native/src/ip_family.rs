//! IPv4 only (lib/ipv6_probe.dart, `ipVersion`): whether yt-dlp keeps to
//! IPv4. yt-dlp tries a host's addresses one after another, so where the
//! computer has an IPv6 address that goes nowhere every run first waits for
//! a time-out; automatic checks whether IPv6 reaches YouTube.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

/// The choices: automatic, always IPv4, IPv4 and IPv6.
pub(crate) const CHOICES: [&str; 3] = ["auto", "ipv4", "any"];
/// How long a check's answer stands.
const FRESH: Duration = Duration::from_secs(600);
const TIMEOUT: Duration = Duration::from_secs(2);

static CHOSEN: RwLock<&str> = RwLock::new(CHOICES[0]);
/// When IPv6 was last checked and whether it reached YouTube.
static CHECKED: Mutex<Option<(Instant, Option<bool>)>> = Mutex::new(None);

/// Uses [choice] from the next run on; false when it is not offered.
pub(crate) fn set(choice: &str) -> bool {
    let Some(choice) = CHOICES.iter().copied().find(|c| *c == choice) else {
        return false;
    };
    *CHOSEN.write().expect("lock poisoned by a panic") = choice;
    true
}

/// How long the family a bot check switched to holds.
const SWITCHED_FOR: Duration = Duration::from_secs(1800);
/// The argument of the family switched to and when.
static SWITCHED: Mutex<Option<(&str, Instant)>> = Mutex::new(None);

/// What a yt-dlp run is told about the address family now.
pub(crate) fn argument(proxied: bool) -> Option<&'static str> {
    let switched = *SWITCHED.lock().expect("lock poisoned by a panic");
    match switched {
        Some((family, at)) if at.elapsed() < SWITCHED_FOR => Some(family),
        _ => force_ipv4(proxied).then_some("--force-ipv4"),
    }
}

/// Keeps yt-dlp to the other family for 30 minutes (`switchFamily`).
pub(crate) fn switch(proxied: bool) {
    let other = if argument(proxied) == Some("--force-ipv4") {
        "--force-ipv6"
    } else {
        "--force-ipv4"
    };
    *SWITCHED.lock().expect("lock poisoned by a panic") = Some((other, Instant::now()));
}

pub(crate) fn switch_back() {
    *SWITCHED.lock().expect("lock poisoned by a panic") = None;
}

/// Whether both families reach YouTube with no proxy and no switch yet.
pub(crate) fn both_families(proxied: bool) -> bool {
    let switched = SWITCHED
        .lock()
        .expect("lock poisoned by a panic")
        .is_some_and(|(_, at)| at.elapsed() < SWITCHED_FOR);
    !proxied
        && !switched
        && *CHOSEN.read().expect("lock poisoned by a panic") != "ipv4"
        && CHECKED
            .lock()
            .expect("lock poisoned by a panic")
            .and_then(|(_, works)| works)
            == Some(true)
}

/// True when a connection to YouTube over IPv6 opens in time, false when
/// it does not or there is no IPv6 address, none when the name was not
/// found (offline).
fn ipv6_works() -> Option<bool> {
    let addresses: Vec<_> = ("www.youtube.com", 443)
        .to_socket_addrs()
        .ok()?
        .filter(|a| a.is_ipv6())
        .collect();
    Some(
        addresses
            .first()
            .is_some_and(|a| TcpStream::connect_timeout(a, TIMEOUT).is_ok()),
    )
}

/// Whether yt-dlp is told `--force-ipv4` now: always IPv4, or automatic
/// without a proxy where IPv6 was found not to reach YouTube. Checks again
/// in the background every 10 minutes.
pub(crate) fn force_ipv4(proxied: bool) -> bool {
    match *CHOSEN.read().expect("lock poisoned by a panic") {
        "ipv4" => return true,
        "any" => return false,
        _ if proxied => return false,
        _ => {}
    }
    let mut checked = CHECKED.lock().expect("lock poisoned by a panic");
    let works = checked.and_then(|(_, works)| works);
    if checked.is_none_or(|(at, _)| at.elapsed() >= FRESH) {
        *checked = Some((Instant::now(), works));
        std::thread::spawn(|| {
            let found = ipv6_works();
            if let Some(works) = found {
                crate::app_info!(
                    "Network: IPv6 {}",
                    if works {
                        "reaches YouTube"
                    } else {
                        "does not reach YouTube; yt-dlp keeps to IPv4"
                    }
                );
            }
            let mut checked = CHECKED.lock().expect("lock poisoned by a panic");
            *checked = Some((Instant::now(), found.or(checked.and_then(|(_, w)| w))));
        });
    }
    works == Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_decides_before_the_check() {
        assert!(!set("ipv6"));
        assert!(set("ipv4"));
        assert!(force_ipv4(true));
        assert!(set("any"));
        assert!(!force_ipv4(false));
        assert!(set("auto"));
        assert!(!force_ipv4(true));
        switch(true);
        assert_eq!(argument(true), Some("--force-ipv4"));
        assert!(!both_families(false));
        switch_back();
        assert_eq!(argument(true), None);
    }
}
