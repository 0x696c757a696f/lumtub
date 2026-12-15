//! Settings › Network for the Rust side: where traffic goes (`proxy.rs`).

use nsh_core::prelude::*;

use crate::proxy::{self, Choice};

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
}
