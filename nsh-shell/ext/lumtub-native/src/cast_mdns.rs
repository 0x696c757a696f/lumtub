//! Minimal multicast DNS for finding Chromecasts and AirPlay receivers
//! (lib/cast/mdns.dart): one
//! PTR question for the service, and the PTR, SRV, TXT, A and AAAA records
//! that come back, read by `lumtub_core::cast_lan`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use lumtub_core::cast_lan::mdns_records;

use crate::cast::{Emit, Found, Protocol};
use crate::cast_chromecast::{self, Chromecast};
use crate::cast_net;
use crate::translate_lang::is_local_host;

const GOOGLE_CAST_SERVICE: &str = "_googlecast._tcp.local";
pub(crate) const AIRPLAY_SERVICE: &str = "_airplay._tcp.local";
pub(crate) const RAOP_SERVICE: &str = "_raop._tcp.local";
/// The most names each kind of record is kept for: a LAN has a few
/// devices, and a flood of answers is not held.
const MAX_NAMES: usize = 256;

/// A DNS query packet asking for the PTR records of [service].
fn query(service: &str) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in service.split('.') {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.extend_from_slice(&[0, 0, 12, 0, 1]);
    out
}

/// A device found by mDNS.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Service {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) host: IpAddr,
    pub(crate) port: u16,
    /// Its TXT record, keys in lower case.
    pub(crate) txt: BTreeMap<String, String>,
}

/// Collects the records of mDNS replies; a service is complete once its
/// PTR, SRV, TXT and address records have all arrived, perhaps in several
/// packets.
struct Collector {
    service: &'static str,
    ptr: Vec<String>,
    srv: HashMap<String, (String, u16)>,
    txt: HashMap<String, std::collections::BTreeMap<String, String>>,
    addresses: HashMap<String, IpAddr>,
    /// The instances whose SRV record names each host.
    by_target: HashMap<String, HashSet<String>>,
}

impl Collector {
    fn new(service: &'static str) -> Collector {
        Collector {
            service,
            ptr: Vec::new(),
            srv: HashMap::new(),
            txt: HashMap::new(),
            addresses: HashMap::new(),
            by_target: HashMap::new(),
        }
    }

    /// Reads one packet; what a malformed one holds before the damage is
    /// kept, the rest ignored. With [from], the packet's sender, only
    /// addresses that are the sender's own or on the local network are
    /// taken, so no host can name another as a receiver. Answers the
    /// services this packet completed or changed.
    fn add(&mut self, packet: &[u8], from: Option<IpAddr>) -> Vec<Service> {
        let records = mdns_records(packet);
        let mut touched: Vec<String> = Vec::new();
        for (owner, target) in records.ptr {
            let known = self.ptr.contains(&target);
            if owner.to_lowercase() == self.service && (self.ptr.len() < MAX_NAMES || known) {
                if !known {
                    self.ptr.push(target.clone());
                }
                touched.push(target);
            }
        }
        for (name, target, port) in records.srv {
            if self.srv.len() < MAX_NAMES || self.srv.contains_key(&name) {
                if let Some((before, _)) = self.srv.get(&name)
                    && let Some(names) = self.by_target.get_mut(before)
                {
                    names.remove(&name);
                }
                self.by_target
                    .entry(target.clone())
                    .or_default()
                    .insert(name.clone());
                self.srv.insert(name.clone(), (target, port));
                touched.push(name);
            }
        }
        for (name, entries) in records.txt {
            if self.txt.len() < MAX_NAMES || self.txt.contains_key(&name) {
                self.txt.insert(name.clone(), entries);
                touched.push(name);
            }
        }
        for (name, text) in records.addresses {
            if self.addresses.len() >= MAX_NAMES && !self.addresses.contains_key(&name) {
                continue;
            }
            let Ok(address) = text.parse::<IpAddr>() else {
                continue;
            };
            // The sender's own address, or (through an mDNS reflector
            // between two networks) another address on the local network;
            // never this PC or one on the internet.
            if from.is_some_and(|from| {
                address != from && (address.is_loopback() || !is_local_host(&address.to_string()))
            }) {
                continue;
            }
            // An IPv4 address wins over an IPv6 one for the same name.
            if address.is_ipv4() {
                self.addresses.insert(name.clone(), address);
            } else {
                self.addresses.entry(name.clone()).or_insert(address);
            }
            touched.extend(self.by_target.get(&name).into_iter().flatten().cloned());
        }
        let mut seen = HashSet::new();
        touched.retain(|name| seen.insert(name.clone()));
        touched.iter().filter_map(|n| self.service(n)).collect()
    }

    fn service(&self, instance: &str) -> Option<Service> {
        if !self.ptr.iter().any(|p| p == instance) {
            return None;
        }
        let (target, port) = self.srv.get(instance)?;
        let host = *self.addresses.get(target)?;
        let txt = self.txt.get(instance);
        let entry = |key: &str| txt.and_then(|t| t.get(key)).cloned();
        Some(Service {
            id: entry("id").unwrap_or_else(|| instance.to_owned()),
            name: entry("fn")
                .unwrap_or_else(|| instance.split('.').next().unwrap_or_default().to_owned()),
            host,
            port: *port,
            txt: txt.cloned().unwrap_or_default(),
        })
    }
}

/// Asks the LAN for [service] until [closed] is set, handing each device
/// to [each] once.
pub(crate) fn search(
    service: &'static str,
    timeout: Duration,
    closed: &Arc<AtomicBool>,
    mut each: impl FnMut(Service),
) {
    let mut collector = Collector::new(service);
    let mut seen = HashSet::new();
    let target = SocketAddr::from((Ipv4Addr::new(224, 0, 0, 251), 5353));
    cast_net::search(&query(service), target, timeout, closed, |packet, from| {
        for found in collector.add(packet, Some(from.ip())) {
            if seen.insert(found.id.clone()) {
                each(found);
            }
        }
    });
}

/// Asks the LAN for Chromecasts until [closed] is set, handing each to
/// [emit] once.
pub(crate) fn discover(timeout: Duration, closed: &Arc<AtomicBool>, emit: &Emit) {
    search(GOOGLE_CAST_SERVICE, timeout, closed, |found| {
        emit(Found {
            id: found.id,
            name: found.name,
            protocol: Protocol::Chromecast,
            apple: false,
            audio_only: cast_chromecast::audio_only(&found.txt),
            host: found.host.to_string(),
            port: found.port,
            device: Arc::new(Chromecast::new(found.host, found.port)),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(out: &mut Vec<u8>, text: &str) {
        for label in text.split('.') {
            out.push(label.len() as u8);
            out.extend_from_slice(label.as_bytes());
        }
        out.push(0);
    }

    /// A reply with a record per entry: (owner, type, data).
    fn reply(records: &[(&str, u16, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 0, 0x84, 0, 0, 0, 0, records.len() as u8, 0, 0, 0, 0];
        for (owner, kind, data) in records {
            name(&mut out, owner);
            out.extend_from_slice(&kind.to_be_bytes());
            out.extend_from_slice(&[0x80, 1, 0, 0, 0, 120]);
            out.extend_from_slice(&(data.len() as u16).to_be_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    fn data(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let mut out = Vec::new();
        f(&mut out);
        out
    }

    const INSTANCE: &str = "Chromecast-abc._googlecast._tcp.local";

    fn records(ip: [u8; 4]) -> Vec<u8> {
        reply(&[
            (GOOGLE_CAST_SERVICE, 12, data(|o| name(o, INSTANCE))),
            (
                INSTANCE,
                33,
                data(|o| {
                    o.extend_from_slice(&[0, 0, 0, 0, 0x1f, 0x49]);
                    name(o, "abc.local");
                }),
            ),
            (INSTANCE, 16, b"\x0bid=deadbeef\x0efn=Living Room".to_vec()),
            ("abc.local", 1, ip.to_vec()),
        ])
    }

    #[test]
    fn the_query_asks_for_the_cast_service() {
        let q = query(GOOGLE_CAST_SERVICE);
        assert_eq!(&q[..12], &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert!(q.windows(11).any(|w| w == b"_googlecast"));
        assert_eq!(&q[q.len() - 5..], &[0, 0, 12, 0, 1]);
    }

    #[test]
    fn a_service_is_whole_once_all_its_records_came() {
        let packet = records([192, 168, 1, 20]);
        let from: IpAddr = "192.168.1.20".parse().unwrap();
        let found = Collector::new(GOOGLE_CAST_SERVICE).add(&packet, Some(from));
        assert_eq!(
            found,
            [Service {
                id: "deadbeef".into(),
                name: "Living Room".into(),
                host: from,
                port: 8009,
                txt: BTreeMap::from([
                    ("id".into(), "deadbeef".into()),
                    ("fn".into(), "Living Room".into())
                ]),
            }]
        );
    }

    #[test]
    fn records_in_several_packets_complete_the_service() {
        let mut collector = Collector::new(GOOGLE_CAST_SERVICE);
        let from: IpAddr = "192.168.1.20".parse().unwrap();
        let first = reply(&[(GOOGLE_CAST_SERVICE, 12, data(|o| name(o, INSTANCE)))]);
        assert!(collector.add(&first, Some(from)).is_empty());
        let rest = reply(&[(
            INSTANCE,
            33,
            data(|o| {
                o.extend_from_slice(&[0, 0, 0, 0, 0x1f, 0x49]);
                name(o, "abc.local");
            }),
        )]);
        assert!(collector.add(&rest, Some(from)).is_empty());
        let address = reply(&[("abc.local", 1, vec![192, 168, 1, 20])]);
        let found = collector.add(&address, Some(from));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Chromecast-abc");
        assert_eq!(found[0].id, INSTANCE);
    }

    #[test]
    fn a_host_cannot_name_an_address_outside_the_local_network() {
        let sender: IpAddr = "192.168.1.20".parse().unwrap();
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(&records([8, 8, 8, 8]), Some(sender))
                .is_empty()
        );
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(&records([127, 0, 0, 1]), Some(sender))
                .is_empty()
        );
        // Another address on the LAN, as a reflector gives.
        let found =
            Collector::new(GOOGLE_CAST_SERVICE).add(&records([192, 168, 2, 9]), Some(sender));
        assert_eq!(found[0].host, "192.168.2.9".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn a_truncated_or_unrelated_packet_gives_nothing() {
        let packet = records([192, 168, 1, 20]);
        let from: IpAddr = "192.168.1.20".parse().unwrap();
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(&packet[..packet.len() / 2], Some(from))
                .is_empty()
        );
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(b"junk", Some(from))
                .is_empty()
        );
        let other = reply(&[(
            "_airplay._tcp.local",
            12,
            data(|o| name(o, "x._airplay._tcp.local")),
        )]);
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(&other, Some(from))
                .is_empty()
        );
    }

    #[test]
    fn an_airplay_receiver_keeps_its_txt_record() {
        let instance = "Living._airplay._tcp.local";
        let from: IpAddr = "192.168.1.30".parse().unwrap();
        let packet = reply(&[
            (AIRPLAY_SERVICE, 12, data(|o| name(o, instance))),
            (
                instance,
                33,
                data(|o| {
                    o.extend_from_slice(&[0, 0, 0, 0, 0x1b, 0x58]);
                    name(o, "tv.local");
                }),
            ),
            (instance, 16, b"\x0cfeatures=0x1\x09model=TV1".to_vec()),
            ("tv.local", 1, vec![192, 168, 1, 30]),
        ]);
        let found = Collector::new(AIRPLAY_SERVICE).add(&packet, Some(from));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].port), ("Living", 7000));
        assert_eq!(found[0].txt["features"], "0x1");
        assert_eq!(found[0].txt["model"], "TV1");
        // A Chromecast search does not take it.
        assert!(
            Collector::new(GOOGLE_CAST_SERVICE)
                .add(&packet, Some(from))
                .is_empty()
        );
    }
}
