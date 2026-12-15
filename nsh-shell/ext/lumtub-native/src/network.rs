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

/// 限制 CA 信任范围's levels, in the order offered (lib/ca_restrict.dart
/// `CaRestrict`): the groups follow a threat model (state censorship,
/// arrests over circumvention and known HTTPS interception); they say
/// where an authority is, not that it misbehaved.
const RESTRICT_LEVELS: [&str; 5] = ["off", "core", "extended", "all", "custom"];
const RESTRICT_CORE: [&str; 25] = [
    "CN", "HK", "MO", "KP", "MM", "VN", "AF", "KZ", "TM", "TJ", "UZ", "RU", "BY", "AZ", "IR", "SA",
    "AE", "SY", "EG", "LY", "SD", "ER", "GQ", "CU", "VE",
];
const RESTRICT_EXTENDED: [&str; 38] = [
    "LA", "KH", "TH", "BN", "PK", "KG", "TR", "BH", "QA", "OM", "KW", "IQ", "YE", "DZ", "ET", "RW",
    "DJ", "SO", "SS", "TD", "BI", "CM", "CF", "CG", "CD", "UG", "ZW", "ML", "NE", "BF", "GN", "GA",
    "AO", "SZ", "TZ", "TG", "NI", "HT",
];
/// Reviewed separately: regulation or a state-run public CA, not by
/// themselves a reason to distrust their authorities.
const RESTRICT_REVIEW: [&str; 8] = ["IN", "ID", "SG", "MY", "TN", "HU", "JO", "MA"];

/// The two-letter codes in [text], upper case, each once, in order.
fn countries_in(text: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_ascii_alphabetic()) {
        let code = word.to_ascii_uppercase();
        if code.len() == 2 && !seen.contains(&code) {
            seen.push(code);
        }
    }
    seen
}

/// The countries [level] restricts; `custom` takes them from [custom].
fn restricted(level: &str, custom: &str) -> Option<Vec<String>> {
    let lists: &[&[&str]] = match level {
        "off" => &[],
        "core" => &[&RESTRICT_CORE],
        "extended" => &[&RESTRICT_CORE, &RESTRICT_EXTENDED],
        "all" => &[&RESTRICT_CORE, &RESTRICT_EXTENDED, &RESTRICT_REVIEW],
        "custom" => return Some(countries_in(custom)),
        _ => return None,
    };
    Some(
        lists
            .iter()
            .flat_map(|l| l.iter().map(|c| (*c).to_owned()))
            .collect(),
    )
}

/// The key exchange a site agreed on ([Network::key_exchanges]).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct KeyExchange {
    pub host: String,
    /// `X25519MLKEM768`, `X25519`, or `TLS 1.2`.
    pub group: String,
    pub post_quantum: bool,
}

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

    /// What each site agreed on the last time the app connected to it.
    pub fn key_exchanges() -> Vec<KeyExchange> {
        lumtub_core::tls::seen()
            .into_iter()
            .map(|seen| KeyExchange {
                host: seen.host,
                group: seen.group,
                post_quantum: seen.quantum,
            })
            .collect()
    }

    /// Keeps yt-dlp to IPv4 as [choice] says (`auto`, `ipv4`, `any`) from
    /// the next run on; false for a choice not offered.
    pub fn set_ip_version(choice: String) -> bool {
        crate::ip_family::set(&choice)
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

    /// Refuses, for every connection from now on, any site whose verified
    /// certificate chain holds a certificate authority of the countries
    /// [level] names (`off`, `core`, `extended`, `all`, or `custom` with
    /// the two-letter codes in [custom]); gives those countries, none when
    /// the level is not offered.
    pub fn set_restrict(level: String, custom: String) -> Option<Vec<String>> {
        let countries = restricted(&level, &custom)?;
        proxy::restrict(countries.clone());
        Some(countries)
    }

    /// The levels of 限制 CA 信任范围, in the order offered.
    pub fn restrict_levels() -> Vec<String> {
        RESTRICT_LEVELS.iter().map(|l| (*l).to_owned()).collect()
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
    fn restricted_countries_follow_the_level() {
        assert_eq!(
            restricted("off", "CN").expect("offered"),
            Vec::<String>::new()
        );
        assert_eq!(restricted("core", "").expect("offered").len(), 25);
        let all = restricted("all", "").expect("offered");
        assert_eq!(all.len(), 71);
        assert!(all.contains(&"HU".to_owned()));
        assert_eq!(
            restricted("custom", "cn, ru;cn x usa TR").expect("offered"),
            ["CN", "RU", "TR"]
        );
        assert!(restricted("most", "").is_none());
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
