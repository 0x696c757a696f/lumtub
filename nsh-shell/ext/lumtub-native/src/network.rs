//! Settings › Network for the Rust side: where traffic goes (`proxy.rs`).

use nsh_core::prelude::*;

use crate::proxy::{self, Choice, Security};

/// The DNS-over-HTTPS servers offered (lib/encrypted_dns.dart
/// `DnsServer.presets`): the id, the address and its host's addresses.
const DNS_SERVERS: [(&str, &str, [&str; 3]); 3] = [
    (
        "cloudflare",
        "https://cloudflare-dns.com/dns-query",
        ["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"],
    ),
    (
        "google",
        "https://dns.google/dns-query",
        ["8.8.8.8", "8.8.4.4", "2001:4860:4860::8888"],
    ),
    (
        "quad9",
        "https://dns.quad9.net/dns-query",
        ["9.9.9.9", "149.112.112.112", "2620:fe::fe"],
    ),
];
const ROOTS: [&str; 3] = ["mozilla", "google", "system"];
const QUANTUM: [&str; 3] = ["prefer", "off", "require"];

/// Network settings.
#[module]
pub struct Network;

#[module]
impl Network {
    /// `address` as the proxy address it is read as
    /// (`http://127.0.0.1:7890` for `127.0.0.1:7890`); none when it is not
    /// one.
    pub fn proxy_address(address: String) -> Option<String> {
        proxy::normalize(&address)
    }

    /// Sends traffic as `mode` says: `"system"` (the system's proxy),
    /// `"none"` (directly) or `"manual"` (through `address`, such as
    /// `127.0.0.1:7890` or `socks5://127.0.0.1:7891`). False, and nothing
    /// changed, for a manual address that is not a proxy address or an
    /// unknown mode.
    pub fn set_proxy(mode: String, address: String) -> bool {
        let choice = match mode.as_str() {
            "system" => Choice::System,
            "none" => Choice::Direct,
            "manual" => match proxy::normalize(&address) {
                Some(address) => Choice::Manual(address),
                None => return false,
            },
            _ => return false,
        };
        proxy::choose(choice);
        true
    }

    /// Looks names up over the DNS-over-HTTPS server [dns] (empty for the
    /// system's DNS), trusts the certificate authorities of [roots] and
    /// offers, avoids or requires a post-quantum key exchange by
    /// [quantum], for every connection from now on. False, and nothing
    /// changed, when one is not offered.
    pub fn set_security(dns: String, roots: String, quantum: String) -> bool {
        let dns = match dns.as_str() {
            "" => None,
            id => match DNS_SERVERS.iter().find(|(name, ..)| *name == id) {
                Some((_, url, bootstrap)) => Some((
                    (*url).to_owned(),
                    bootstrap.iter().map(|a| (*a).to_owned()).collect(),
                )),
                None => return false,
            },
        };
        let (Some(roots), Some(quantum)) = (
            ROOTS.into_iter().find(|r| *r == roots),
            QUANTUM.into_iter().find(|q| *q == quantum),
        ) else {
            return false;
        };
        proxy::secure(Security {
            dns,
            roots,
            quantum,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_proxy_addresses_are_taken() {
        assert!(!Network::set_proxy("manual".into(), "ftp://x:1".into()));
        assert!(!Network::set_proxy("sometimes".into(), String::new()));
        assert!(Network::set_proxy("system".into(), String::new()));
        assert_eq!(
            Network::proxy_address("127.0.0.1:7890".into()).as_deref(),
            Some("http://127.0.0.1:7890")
        );
    }

    #[test]
    fn only_offered_security_is_taken() {
        assert!(!Network::set_security(
            "opendns".into(),
            "mozilla".into(),
            "prefer".into()
        ));
        assert!(!Network::set_security(
            "".into(),
            "everyone".into(),
            "prefer".into()
        ));
        assert!(!Network::set_security(
            "".into(),
            "mozilla".into(),
            "always".into()
        ));
        assert!(Network::set_security(
            "quad9".into(),
            "google".into(),
            "off".into()
        ));
        assert!(Network::set_security(
            "".into(),
            "mozilla".into(),
            "prefer".into()
        ));
    }
}
