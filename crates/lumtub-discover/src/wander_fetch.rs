//! Fetching a Wander collection someone publishes on their website, when
//! the user asks for it (W-F05, docs/WANDER-DESIGN.md §6).
//!
//! The address is outside data, so the request is held to it: https only,
//! no credentials or query, at most [HOPS] redirects that each keep those
//! rules, and only public addresses. Names are looked up before the
//! request, and every address must be public; on a direct connection the
//! connection is made to exactly those addresses (no second lookup a
//! hostile DNS server could answer differently). Through a proxy the proxy
//! connects, so the same check is made first and the proxy is trusted for
//! the rest. The reply is read up to [crate::wander::MAX_BYTES] after
//! decompression and within [TIMEOUT]. No cookie, sign-in or other header
//! of the app goes with it.

use std::ffi::c_char;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::wander::{self, MAX_BYTES};
use lumtub_ffi::{give_json, text};

/// Redirects followed.
pub const HOPS: usize = 3;
/// The whole request, from the first lookup to the last byte.
pub const TIMEOUT: Duration = Duration::from_secs(20);

/// Whether [ip] is on the public internet: not loopback, private, link
/// local, shared (CGNAT), multicast, documentation, benchmarking, reserved
/// or unspecified, and for IPv6 also not unique local, or an IPv4 address
/// in disguise that is one of those.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || a == 0
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (18..20).contains(&b))
                || a >= 240)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public(IpAddr::V4(v4));
            }
            let segments = v6.segments();
            // NAT64 (64:ff9b::/96) carries an IPv4 address in its last 32 bits.
            if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                let [.., high, low] = segments;
                let v4 = std::net::Ipv4Addr::from((u32::from(high) << 16) | u32::from(low));
                return is_public(IpAddr::V4(v4));
            }
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
                || v6.to_ipv4().is_some())
        }
    }
}

/// Looks [host] up with the app's resolver and keeps the answer only when
/// every address is public.
async fn public_addresses(host: &str) -> Result<Vec<SocketAddr>, String> {
    if let Ok(ip) = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        return if is_public(ip) {
            Ok(vec![SocketAddr::new(ip, 0)])
        } else {
            Err("the address is not public".into())
        };
    }
    use reqwest::dns::Resolve;
    let name: reqwest::dns::Name = host
        .parse()
        .map_err(|_| "the host name does not read".to_string())?;
    let found: Vec<SocketAddr> = lumtub_net::dns::LiveResolver
        .resolve(name)
        .await
        .map_err(|e| format!("the host name was not found: {e}"))?
        .collect();
    if found.is_empty() {
        return Err("the host name was not found".into());
    }
    if found.iter().any(|a| !is_public(a.ip())) {
        return Err("the host name points to this device or a private network".into());
    }
    Ok(found)
}

/// Resolves names only to public addresses, so a direct connection can
/// only go to one.
struct PublicResolver;

impl reqwest::dns::Resolve for PublicResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let found = public_addresses(&host)
                .await
                .map_err(std::io::Error::other)?;
            Ok(Box::new(found.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// What a fetch brought.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum Fetched {
    /// The collection, read by [wander::parse] and handed back as text.
    Ok {
        text: String,
        etag: String,
        last_modified: String,
        final_url: String,
    },
    /// The server says it has not changed since [etag] or [last_modified].
    NotModified,
}

fn client(proxied: bool, builder: reqwest::ClientBuilder) -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > HOPS {
            return attempt.error(lumtub_net::redirect::Refused("too many redirects"));
        }
        match wander::check_url(attempt.url().as_str()) {
            Ok(_) => attempt.follow(),
            Err(_) => attempt.error(lumtub_net::redirect::Refused("a redirect left the rules")),
        }
    });
    let mut builder = builder
        .redirect(policy)
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(10))
        .user_agent(concat!("Lumtub/", env!("CARGO_PKG_VERSION")));
    if !proxied {
        builder = builder.dns_resolver(Arc::new(PublicResolver));
    }
    builder.build().map_err(|e| e.to_string())
}

async fn once(url: &str, etag: &str, last_modified: &str) -> Result<Fetched, (String, bool)> {
    let parsed = wander::check_url(url).map_err(|e| (e.0, false))?;
    let host = parsed.host_str().unwrap_or_default().to_string();
    // Checked even when a proxy connects, so a name for a private address
    // is refused before anything is sent.
    public_addresses(&host).await.map_err(|e| (e, false))?;
    let (builder, proxied) = lumtub_net::http::outside_builder()
        .ok_or(("the proxy cannot be set up".to_string(), false))?;
    let client = client(proxied, builder).map_err(|e| (e, false))?;
    let mut request = client.get(parsed);
    if !etag.is_empty() {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    if !last_modified.is_empty() {
        request = request.header(reqwest::header::IF_MODIFIED_SINCE, last_modified);
    }
    let mut response = request.send().await.map_err(|e| {
        let again = e.is_timeout() || e.is_connect();
        (format!("the request failed: {e}"), again)
    })?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(Fetched::NotModified);
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(("the server asks to wait (HTTP 429)".into(), false));
    }
    if !status.is_success() {
        let again = status.is_server_error();
        return Err((
            format!("the server answered HTTP {}", status.as_u16()),
            again,
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err(("the collection is larger than 1 MiB".into(), false));
    }
    let header = |name: reqwest::header::HeaderName| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .filter(|v| v.len() <= 256)
            .unwrap_or_default()
            .to_string()
    };
    let etag = header(reqwest::header::ETAG);
    let last_modified = header(reqwest::header::LAST_MODIFIED);
    let final_url = response.url().to_string();
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| (format!("the reply broke off: {e}"), false))?
    {
        if body.len() + chunk.len() > MAX_BYTES {
            return Err(("the collection is larger than 1 MiB".into(), false));
        }
        body.extend_from_slice(&chunk);
    }
    let collection = wander::parse(&body).map_err(|e| (e.0, false))?;
    let text = wander::write(&collection).map_err(|e| (e.0, false))?;
    Ok(Fetched::Ok {
        text,
        etag,
        last_modified,
        final_url,
    })
}

/// Fetches the collection at [url], once more after a dropped connection,
/// a timeout or a server error, never after a refusal (W-N01).
pub async fn fetch(url: &str, etag: &str, last_modified: &str) -> Result<Fetched, String> {
    let first = tokio::time::timeout(TIMEOUT, once(url, etag, last_modified)).await;
    match first {
        Ok(Ok(fetched)) => return Ok(fetched),
        Ok(Err((error, false))) => return Err(error),
        Ok(Err((_, true))) | Err(_) => {}
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    match tokio::time::timeout(TIMEOUT, once(url, etag, last_modified)).await {
        Ok(Ok(fetched)) => Ok(fetched),
        Ok(Err((error, _))) => Err(error),
        Err(_) => Err("the server took longer than 20 seconds".into()),
    }
}

/// Fetches a collection, [json] being `{"url", "etag", "last_modified"}`
/// (the last two empty the first time). Blocks until done, at most about
/// 45 seconds: call it off the UI thread. Answers [Fetched] or `{error}`.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_wander_fetch(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        url: String,
        #[serde(default)]
        etag: String,
        #[serde(default)]
        last_modified: String,
    }
    #[derive(Serialize)]
    struct Failed {
        error: String,
    }
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let asked = match serde_json::from_str::<Ask>(unsafe { text(json, length) }) {
        Ok(a) => a,
        Err(e) => {
            return give_json(&Failed {
                error: e.to_string(),
            });
        }
    };
    let result =
        lumtub_net::http::runtime().block_on(fetch(&asked.url, &asked.etag, &asked.last_modified));
    match result {
        Ok(fetched) => give_json(&fetched),
        Err(error) => give_json(&Failed { error }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn only_public_addresses_pass() {
        for inside in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "198.18.0.1",
            "192.0.2.1",
            "240.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2001:db8::1",
        ] {
            assert!(!is_public(inside.parse().unwrap()), "{inside}");
        }
        for outside in [
            "1.1.1.1",
            "93.184.216.34",
            "2606:4700:4700::1111",
            "64:ff9b::101:101",
        ] {
            assert!(is_public(outside.parse().unwrap()), "{outside}");
        }
        assert!(!is_public(IpAddr::V6(
            Ipv4Addr::new(10, 0, 0, 1).to_ipv6_compatible()
        )));
    }

    #[test]
    fn private_hosts_are_refused_before_any_request() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for url in [
            "https://127.0.0.1/c.json",
            "https://[::1]/c.json",
            "https://10.0.0.8/c.json",
            "https://localhost/c.json",
            "http://example.org/c.json",
            "https://example.org/c.json?x=1",
        ] {
            let result = runtime.block_on(fetch(url, "", ""));
            assert!(result.is_err(), "{url}");
        }
    }
}
