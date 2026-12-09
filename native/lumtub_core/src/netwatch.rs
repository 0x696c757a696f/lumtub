//! Notices when the network under the app changes: Wi-Fi to cable or
//! mobile data, a VPN coming up or going down. A connection opened on the
//! old route can hang until its read timeout (two minutes) while the new
//! route works, so on a change the connection pools are dropped and reads
//! still waiting on the old route give up at once; the relay then goes on
//! from the byte it had reached.
//!
//! Waking from sleep counts as a change too: the route is often the same
//! afterwards, yet connections opened before it are dead and would hang the
//! same way. A wake shows as wall-clock time that jumped well past the wait.
//!
//! The route is read the way the system picks it: a UDP socket "connected"
//! to a public address sends nothing, yet takes the source address of the
//! default route. No permission, no platform API, the same on every system.

use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, Once};
use std::time::{Duration, SystemTime};

/// How often the route is read: two small sockets each time, so not so
/// often that it keeps a phone awake.
const EVERY: Duration = Duration::from_secs(10);
/// Wall-clock time over one wait that means the computer slept.
const SLEPT: Duration = Duration::from_secs(60);

static GENERATION: AtomicU64 = AtomicU64::new(0);
static LOG: LazyLock<Mutex<VecDeque<String>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));
static START: Once = Once::new();

/// Bumped on every change of route; equal readings mean the same network.
pub fn generation() -> u64 {
    START.call_once(start);
    GENERATION.load(Ordering::Acquire)
}

/// The log lines since the last call.
pub fn take_log() -> Vec<String> {
    LOG.lock()
        .expect("lock poisoned by a panic")
        .drain(..)
        .collect()
}

/// The source addresses of the default IPv4 and IPv6 routes, or none
/// where that family has no route.
pub(crate) fn route() -> (Option<SocketAddr>, Option<SocketAddr>) {
    fn source(bind: &str, to: &str) -> Option<SocketAddr> {
        let socket = UdpSocket::bind(bind).ok()?;
        socket.connect(to).ok()?;
        socket.local_addr().ok().map(|mut a| {
            // The port is new for every socket; only the address names the route.
            a.set_port(0);
            a
        })
    }
    (
        source("0.0.0.0:0", "8.8.8.8:53"),
        source("[::]:0", "[2001:4860:4860::8888]:53"),
    )
}

fn describe(route: &(Option<SocketAddr>, Option<SocketAddr>)) -> String {
    match route {
        (None, None) => "no route".into(),
        (Some(_), None) => "IPv4".into(),
        (None, Some(_)) => "IPv6".into(),
        (Some(_), Some(_)) => "IPv4 and IPv6".into(),
    }
}

/// Whether two readings name different networks. An IPv6 address counts
/// by its network (the first 64 bits): the system replaces its temporary
/// addresses every few hours on the same network.
pub(crate) fn changed(
    before: &(Option<SocketAddr>, Option<SocketAddr>),
    now: &(Option<SocketAddr>, Option<SocketAddr>),
) -> bool {
    fn network(address: &Option<SocketAddr>) -> Option<[u16; 4]> {
        match (*address)?.ip() {
            std::net::IpAddr::V6(v6) => {
                let s = v6.segments();
                Some([s[0], s[1], s[2], s[3]])
            }
            std::net::IpAddr::V4(_) => None,
        }
    }
    before.0 != now.0
        || before.1.is_some() != now.1.is_some()
        || network(&before.1) != network(&now.1)
}

/// Whether wall-clock time from [before] to [now], over one wait of
/// [EVERY], says the computer slept in between.
fn slept(before: SystemTime, now: SystemTime) -> bool {
    now.duration_since(before)
        .is_ok_and(|passed| passed >= SLEPT)
}

fn start() {
    let spawned = std::thread::Builder::new()
        .name("lumtub-netwatch".into())
        .spawn(|| {
            let mut last = route();
            let mut clock = SystemTime::now();
            loop {
                std::thread::sleep(EVERY);
                let now = route();
                let woke = slept(clock, SystemTime::now());
                clock = SystemTime::now();
                if !woke && !changed(&last, &now) {
                    continue;
                }
                // Losing the route for a moment is common while switching;
                // the change is counted once the new route is there.
                if now == (None, None) {
                    last = now;
                    continue;
                }
                GENERATION.fetch_add(1, Ordering::AcqRel);
                crate::http::network_changed();
                let mut log = LOG.lock().expect("lock poisoned by a panic");
                if log.len() >= 20 {
                    log.pop_front();
                }
                // Addresses are not written: they can identify the user.
                log.push_back(if woke {
                    "The computer woke from sleep; open connections are dropped and reads start again".into()
                } else {
                    format!(
                        "The network changed (now {}); open connections are dropped and reads go on over the new route",
                        describe(&now)
                    )
                });
                last = now;
            }
        });
    if spawned.is_err() {
        eprintln!("lumtub: could not watch the network for changes");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_jump_of_the_clock_is_a_wake_from_sleep() {
        let now = SystemTime::now();
        assert!(!slept(now, now + EVERY));
        assert!(slept(now, now + Duration::from_secs(600)));
        assert!(!slept(now + Duration::from_secs(600), now));
    }

    #[test]
    fn reading_the_route_sends_nothing_and_does_not_fail() {
        let (v4, v6) = route();
        for addr in [v4, v6].into_iter().flatten() {
            assert_eq!(addr.port(), 0);
        }
        assert_eq!(route(), route());
    }

    #[test]
    fn a_new_source_address_is_a_change() {
        let a: SocketAddr = "192.168.1.5:0".parse().unwrap();
        let b: SocketAddr = "10.8.0.2:0".parse().unwrap();
        assert!(!changed(&(Some(a), None), &(Some(a), None)));
        assert!(changed(&(Some(a), None), &(Some(b), None)));
        assert!(changed(
            &(Some(a), None),
            &(Some(a), Some("[fe80::1]:0".parse().unwrap()))
        ));
        let temporary = |text: &str| (Some(a), Some(text.parse().unwrap()));
        assert!(!changed(
            &temporary("[2001:db8:1:2:aaaa::1]:0"),
            &temporary("[2001:db8:1:2:bbbb::7]:0")
        ));
        assert!(changed(
            &temporary("[2001:db8:1:2::1]:0"),
            &temporary("[2001:db8:9:9::1]:0")
        ));
    }
}
