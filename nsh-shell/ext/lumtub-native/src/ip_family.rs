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
    }
}
