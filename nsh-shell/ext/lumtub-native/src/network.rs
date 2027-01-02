//! Settings › Network for the Rust side: where traffic goes (`proxy.rs`).

use nsh_core::prelude::*;

use lumtub_net::dns;

use crate::proxy::{self, Choice, Security};
use crate::translate_store::{self, data_file, read_sealed};
use crate::youtube::on_core;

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

/// An `https://` DNS-over-HTTPS address from what was typed: `https://`
/// added when missing and `/dns-query` when there is no path; none when it
/// is not one (`DnsServer.normalize`).
fn dns_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut url = if text.contains("://") {
        reqwest::Url::parse(text)
    } else {
        reqwest::Url::parse(&format!("https://{text}"))
    }
    .ok()?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return None;
    }
    if url.path() == "/" {
        url.set_path("/dns-query");
    }
    Some(url.into())
}

/// The DoH address and its host's addresses of setting [id] (`DnsServer.of`):
/// none inside for the system's DNS; none outside when it is not offered.
fn dns_server(id: &str, custom: &str) -> Option<Option<(String, Vec<String>)>> {
    match id {
        "" => Some(None),
        "custom" => Some(Some((dns_address(custom)?, Vec::new()))),
        id => {
            let (_, url, bootstrap) = DNS_SERVERS.iter().find(|(name, ..)| *name == id)?;
            Some(Some((
                (*url).to_owned(),
                bootstrap.iter().map(|a| (*a).to_owned()).collect(),
            )))
        }
    }
}

/// How a lookup over a DNS-over-HTTPS server went.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DnsTest {
    /// The first addresses found.
    pub addresses: Vec<String>,
    pub ms: f64,
}

/// The levels of the CA trust limit, in the order offered (lib/ca_restrict.dart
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

/// Waits before a failed list is read again by itself, in milliseconds,
/// longer each time.
const RETRY_MS: [f64; 4] = [5_000.0, 15_000.0, 45_000.0, 120_000.0];

/// What a retry would only make worse, or cannot fix, as errors say it.
const NO_RETRY: [&str; 7] = [
    "429",
    "too many requests",
    "sign in to confirm",
    "not a bot",
    "private video",
    "unavailable",
    "isn't available",
];

/// Network settings.
#[module]
pub struct Network;

#[module]
impl Network {
    /// How long to wait before a list that failed with `error`, retried
    /// `tried` times so far, is read again by itself; none when only the
    /// Retry button should.
    pub fn retry_after(error: String, tried: f64) -> Option<f64> {
        let error = error.to_lowercase();
        if NO_RETRY.iter().any(|words| error.contains(words)) {
            return None;
        }
        RETRY_MS.get(tried as usize).copied()
    }

    /// Forgets the pairings with AirPlay receivers and deletes the TV-code
    /// sign-in an earlier version kept.
    pub fn forget_pairings() {
        let Some(file) = data_file("airplay-pairings.bin") else {
            return;
        };
        for id in read_sealed(&file).into_iter().flatten().map(|(id, _)| id) {
            if let Err(e) = crate::cast_airplay::keep(&id, None) {
                crate::app_error!("Could not forget an AirPlay pairing: {e}");
            }
        }
        let _ = std::fs::remove_file(file);
        if let Some(file) = data_file("youtube-tv.bin") {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Deletes the API keys of the translation and speech services.
    pub fn forget_translation_keys() -> Result<(), String> {
        translate_store::save_keys(Default::default())
    }

    /// `address` as the proxy address it is read as
    /// (`http://127.0.0.1:7890` for `127.0.0.1:7890`); none when it is not
    /// one.
    pub fn proxy_address(address: String) -> Option<String> {
        proxy::normalize(&address)
    }

    /// The proxy traffic goes through now, its password hidden; empty when
    /// it connects directly. Reading the system's setting runs off the
    /// caller's thread.
    pub async fn proxy_in_use() -> String {
        let route = lumtub_net::http::runtime().spawn(proxy::route()).await;
        route
            .ok()
            .and_then(|r| r.ytdlp)
            .filter(|a| !a.is_empty())
            .map_or_else(String::new, |a| proxy::redacted(&a))
    }

    /// What each site agreed on the last time the app connected to it.
    pub fn key_exchanges() -> Vec<KeyExchange> {
        lumtub_net::tls::seen()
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
        let set = crate::ip_family::set(&choice);
        if proxy::address().is_none() {
            crate::ip_family::force_ipv4(false);
        }
        set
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
        proxy::carry_pictures();
        #[cfg(any(windows, target_os = "linux"))]
        crate::memory_pressure::watch();
        proxy::choose(choice);
        true
    }

    /// Looks names up over the DNS-over-HTTPS server [dns] (empty for the
    /// system's DNS, `custom` for the address [custom]), trusts the certificate authorities of [roots] and
    /// offers, avoids or requires a post-quantum key exchange by
    /// [quantum], for every connection from now on. False, and nothing
    /// changed, when one is not offered.
    pub fn set_security(dns: String, custom: String, roots: String, quantum: String) -> bool {
        let Some(dns) = dns_server(&dns, &custom) else {
            return false;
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

    /// The address a DNS-over-HTTPS server typed as [text] is (`https://`
    /// and `/dns-query` added when missing); none when it is not one. An
    /// offered server's id gives its address.
    pub fn dns_address(text: String) -> Option<String> {
        match DNS_SERVERS.iter().find(|(id, ..)| *id == text) {
            Some((_, url, _)) => Some((*url).to_owned()),
            None => dns_address(&text),
        }
    }

    /// Looks www.youtube.com up over the server [dns] (or the address
    /// [custom]) alone, without the system's DNS (`testDnsServer`).
    pub async fn test_dns(dns: String, custom: String) -> Result<DnsTest, String> {
        let Some(Some((url, bootstrap))) = dns_server(&dns, &custom) else {
            return Err("not an https:// address".to_owned());
        };
        on_core(async move {
            let doh = dns::Doh::new(&dns::Settings {
                url: Some(url),
                bootstrap,
            })
            .ok_or("not an https:// address")?;
            let start = std::time::Instant::now();
            match doh.lookup("www.youtube.com").await {
                Ok(found) => Ok(DnsTest {
                    addresses: found.iter().take(2).map(ToString::to_string).collect(),
                    ms: start.elapsed().as_millis() as f64,
                }),
                Err(dns::Failure::NoSuchName) => Err("www.youtube.com does not exist".to_owned()),
                Err(dns::Failure::Server(e)) => Err(e),
            }
        })
        .await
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

    /// The levels of the CA trust limit, in the order offered.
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
        let set = |dns: &str, custom: &str, roots: &str, quantum: &str| {
            Network::set_security(dns.into(), custom.into(), roots.into(), quantum.into())
        };
        assert!(!set("opendns", "", "mozilla", "prefer"));
        assert!(!set("", "", "everyone", "prefer"));
        assert!(!set("", "", "mozilla", "always"));
        assert!(!set("custom", "ftp://x", "mozilla", "prefer"));
        assert!(set("quad9", "", "google", "off"));
        assert!(set("custom", "dns.example.com", "mozilla", "prefer"));
        assert!(set("", "", "mozilla", "prefer"));
    }

    #[test]
    fn a_dns_address_gets_its_scheme_and_path() {
        let address = |text: &str| Network::dns_address(text.into());
        assert_eq!(
            address(" dns.example.com ").as_deref(),
            Some("https://dns.example.com/dns-query")
        );
        assert_eq!(
            address("https://dns.example.com/other").as_deref(),
            Some("https://dns.example.com/other")
        );
        assert_eq!(address("http://dns.example.com"), None);
        assert_eq!(address("  "), None);
    }

    #[test]
    fn a_failed_list_waits_longer_each_time_and_a_refusal_is_left() {
        let after = |error: &str, tried| Network::retry_after(error.into(), tried);
        assert_eq!(after("Couldn't connect.", 0.0), Some(5_000.0));
        assert_eq!(after("Couldn't connect.", 3.0), Some(120_000.0));
        assert_eq!(after("Couldn't connect.", 4.0), None);
        assert_eq!(after("Too many requests; try again later", 0.0), None);
    }
}
