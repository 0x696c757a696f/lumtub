//! Transport: TLS with its roots, pins and Certificate Transparency, DNS, HTTP,
//! redirects, proxies over SOCKS, signed updates and hashes.

pub mod ct;
pub mod dns;
pub mod encoding;
pub mod hashes;
pub mod http;
pub mod loopback;
pub mod netwatch;
pub mod oauth;
pub mod pins;
pub mod redirect;
pub mod roots;
pub mod signing;
pub mod socks;
pub mod tls;
pub mod trust_policy;
pub mod update;
