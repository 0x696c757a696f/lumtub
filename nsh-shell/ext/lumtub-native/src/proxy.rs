//! The proxy the shell's traffic goes through, as Settings › Network
//! chooses it (the Flutter app's `ProxyMode`): the system's, found as the
//! Flutter app's "Follow system" setting finds it (`lib/network_proxy.dart`),
//! none, or one address typed in.
//! The core's HTTP client and yt-dlp take the address as it is; libmpv only
//! speaks HTTP proxies, so a SOCKS one reaches it through the core's local
//! bridge (`lumtub_core::socks`). When a proxy is set and cannot be used,
//! requests fail rather than go out directly.

use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumtub_core::socks;

/// How long a read of the system's setting is used before it is read again.
const FRESH: Duration = Duration::from_secs(30);
/// The most a settings program may take.
#[cfg(target_os = "linux")]
const PROGRAM_TIMEOUT: Duration = Duration::from_secs(3);

/// Where one kind of traffic goes; `None` connects directly.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Route {
    /// For yt-dlp's `--proxy`, which takes HTTP and SOCKS addresses; empty
    /// for none at all, the proxy variables included.
    pub(crate) ytdlp: Option<String>,
    /// For libmpv's `http-proxy`: an HTTP proxy or the SOCKS bridge.
    pub(crate) mpv: Option<String>,
}

/// Where Settings sends traffic.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Choice {
    System,
    Direct,
    /// A normalized address.
    Manual(String),
}

struct State {
    choice: Choice,
    read: Option<Instant>,
    address: Option<String>,
    bridge: Option<(String, socks::Bridge)>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        choice: Choice::System,
        read: None,
        address: None,
        bridge: None,
    })
});

/// Uses [choice] from now on: the core's HTTP client at once (the
/// system's proxy as reqwest finds it until the next [route] reads it), the
/// rest from the next [route].
pub(crate) fn choose(choice: Choice) {
    let mut state = STATE.lock().expect("lock poisoned by a panic");
    if state.choice != choice {
        match &choice {
            Choice::System => configure_http(None, true),
            Choice::Direct => configure_http(None, false),
            Choice::Manual(address) => configure_http(Some(address), false),
        }
        state.choice = choice;
        state.read = None;
    }
}

/// The route now, the system's setting read again when the last read is
/// older than [FRESH]. Reading may start a program or fetch a PAC script,
/// so it runs on a blocking thread, never the caller's.
pub(crate) async fn route() -> Route {
    let (stale, choice) = {
        let state = STATE.lock().expect("lock poisoned by a panic");
        (
            state.read.is_none_or(|read| read.elapsed() >= FRESH),
            state.choice.clone(),
        )
    };
    if stale {
        let address = match &choice {
            Choice::System => tokio::task::spawn_blocking(system).await.ok().flatten(),
            Choice::Direct => None,
            Choice::Manual(address) => Some(address.clone()),
        };
        let mut state = STATE.lock().expect("lock poisoned by a panic");
        // Chosen again while the system's setting was read: this read is
        // dropped and the next route reads the new choice.
        if state.choice == choice && (state.address != address || state.read.is_none()) {
            configure_http(address.as_deref(), choice == Choice::System);
            log::info!(
                "proxy: {}",
                address.as_deref().map_or("none".into(), redacted)
            );
        }
        if state.choice == choice {
            state.address = address;
            state.read = Some(Instant::now());
        }
    }
    let mut state = STATE.lock().expect("lock poisoned by a panic");
    let address = state.address.clone();
    let mpv = match &address {
        Some(http) if http.starts_with("http://") => Some(http.clone()),
        Some(other) => bridged(&mut state, other),
        None => {
            if let Some((_, mut bridge)) = state.bridge.take() {
                bridge.close();
            }
            None
        }
    };
    // yt-dlp also reads the proxy variables: an empty `--proxy` keeps a
    // direct choice direct.
    let direct = state.choice == Choice::Direct;
    Route {
        ytdlp: if direct { Some(String::new()) } else { address },
        mpv,
    }
}

/// The SOCKS bridge's address for [address], started or restarted when the
/// proxy changed. A bridge that cannot start yields an address that fails,
/// so libmpv does not connect directly.
fn bridged(state: &mut State, address: &str) -> Option<String> {
    if state.bridge.as_ref().is_none_or(|(on, _)| on != address) {
        if let Some((_, mut old)) = state.bridge.take() {
            old.close();
        }
        let Some(proxy) = socks::Proxy::parse(address) else {
            return Some("http://127.0.0.1:1".into());
        };
        match socks::Bridge::start(proxy) {
            Ok(bridge) => state.bridge = Some((address.to_owned(), bridge)),
            Err(e) => {
                log::warn!("proxy: the SOCKS bridge did not start: {e}");
                return Some("http://127.0.0.1:1".into());
            }
        }
    }
    let (_, bridge) = state.bridge.as_ref()?;
    Some(format!(
        "http://{}:{}@127.0.0.1:{}",
        socks::USER,
        bridge.token(),
        bridge.port()
    ))
}

/// The encrypted DNS server, certificate authorities and post-quantum
/// choice (Settings › Network), as the core's network settings name them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Security {
    /// The DNS-over-HTTPS address and its host's addresses; none for the
    /// system's DNS.
    pub(crate) dns: Option<(String, Vec<String>)>,
    pub(crate) roots: &'static str,
    pub(crate) quantum: &'static str,
}

/// The two-letter countries whose certificate authorities are refused
/// anywhere in a site's chain (限制 CA 信任范围); empty for none.
static RESTRICT: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Refuses the certificate authorities of [countries] for every
/// connection from now on.
pub(crate) fn restrict(countries: Vec<String>) {
    *RESTRICT.lock().expect("lock poisoned by a panic") = countries;
    let (address, system) = {
        let http = HTTP.lock().expect("lock poisoned by a panic");
        (http.1.clone(), http.2)
    };
    configure_http(address.as_deref(), system);
}

/// The security settings, and the proxy the client was last set up with.
static HTTP: LazyLock<Mutex<(Security, Option<String>, bool)>> = LazyLock::new(|| {
    Mutex::new((
        Security {
            dns: None,
            roots: "mozilla",
            quantum: "prefer",
        },
        None,
        true,
    ))
});

/// Uses [security] for every connection from now on.
pub(crate) fn secure(security: Security) {
    let (address, system) = {
        let mut http = HTTP.lock().expect("lock poisoned by a panic");
        http.0 = security;
        (http.1.clone(), http.2)
    };
    configure_http(address.as_deref(), system);
}

/// Sends the core's HTTP client (search, home, quick start) through
/// [address]; when none, through the system's proxy as reqwest finds it
/// if [system], else directly.
fn configure_http(address: Option<&str>, system: bool) {
    let security = {
        let mut http = HTTP.lock().expect("lock poisoned by a panic");
        http.1 = address.map(str::to_owned);
        http.2 = system;
        http.0.clone()
    };
    let dns = security
        .dns
        .map(|(url, bootstrap)| serde_json::json!({ "url": url, "bootstrap": bootstrap }));
    let settings = serde_json::json!({
        "proxy": address,
        "system": system,
        "dns": dns.unwrap_or_else(|| serde_json::json!({})),
        "roots": security.roots,
        "quantum": security.quantum,
        "restrict": *RESTRICT.lock().expect("lock poisoned by a panic"),
    })
    .to_string();
    // SAFETY: `settings` is a live String; its pointer and length describe
    // its UTF-8 bytes for the length of the call, which copies them.
    unsafe { lumtub_core::http::lumtub_http_configure(settings.as_ptr(), settings.len()) };
}

/// The proxy the last [route] found, if any.
pub(crate) fn address() -> Option<String> {
    STATE
        .lock()
        .expect("lock poisoned by a panic")
        .address
        .clone()
}

/// The DNS-over-HTTPS address names are looked up at, if any.
pub(crate) fn dns_url() -> Option<String> {
    let http = HTTP.lock().expect("lock poisoned by a panic");
    http.0.dns.as_ref().map(|(url, _)| url.clone())
}

/// [address] without its password, for the log.
pub(crate) fn redacted(address: &str) -> String {
    match (address.find("://"), address.rfind('@')) {
        (Some(scheme), Some(at)) if at > scheme => {
            format!("{}{}", &address[..scheme + 3], &address[at + 1..])
        }
        _ => address.to_owned(),
    }
}

/// yt-dlp's arguments and environment for [proxy]: an address with a
/// login goes in the proxy variables, not on the command line, where
/// other programs can read it.
pub(crate) fn for_ytdlp(proxy: Option<&str>) -> (Vec<String>, Vec<(&'static str, String)>) {
    let Some(proxy) = proxy else {
        return (Vec::new(), Vec::new());
    };
    if redacted(proxy) == proxy {
        return (vec!["--proxy".into(), proxy.into()], Vec::new());
    }
    let names = [
        "ALL_PROXY",
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "all_proxy",
        "https_proxy",
        "http_proxy",
    ];
    (
        Vec::new(),
        names.map(|name| (name, proxy.to_owned())).into(),
    )
}

/// What a person or a setting wrote, such as `127.0.0.1:7890` or
/// `socks5://127.0.0.1:7891`, as `scheme://[login@]host:port`; None when it
/// is not a proxy address.
pub(crate) fn normalize(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('/');
    if text.is_empty() {
        return None;
    }
    let (scheme, rest) = text.split_once("://").unwrap_or(("http", text));
    let scheme = scheme.to_ascii_lowercase();
    if !["http", "socks5", "socks5h", "socks4", "socks4a"].contains(&scheme.as_str()) {
        return None;
    }
    let (login, address) = rest.rsplit_once('@').map_or(("", rest), |(l, a)| (l, a));
    let (host, port) = address.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if bare.is_empty()
        || !bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return None;
    }
    let host = if bare.contains(':') {
        format!("[{bare}]")
    } else {
        bare.to_owned()
    };
    let login = if login.is_empty() {
        String::new()
    } else {
        format!("{login}@")
    };
    Some(format!("{scheme}://{login}{host}:{port}"))
}

/// The proxy in Windows' `ProxyServer` value: one address for every
/// protocol, or `http=…;https=…;socks=…`.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_windows(server: &str) -> Option<String> {
    let parts: Vec<&str> = server
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if !parts.iter().any(|p| p.contains('=')) {
        return normalize(parts.first()?);
    }
    let by = |scheme: &str| {
        parts.iter().find_map(|part| {
            let (name, value) = part.split_once('=')?;
            name.eq_ignore_ascii_case(scheme).then_some(value)
        })
    };
    if let Some(http) = by("https").or_else(|| by("http")) {
        return normalize(http);
    }
    let socks = by("socks")?;
    normalize(&if socks.contains("://") {
        socks.to_owned()
    } else {
        format!("socks5://{socks}")
    })
}

/// The proxy that the PAC script at [url] names, as proxy tools serve one
/// in their PAC mode; None when it names none or cannot be read.
fn pac(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let script = lumtub_core::pac::fetch(url)
        .inspect_err(|e| log::warn!("proxy: the PAC script could not be read: {e}"))
        .ok()?;
    normalize(&lumtub_core::pac::proxy_in(&script)?)
}

#[cfg(windows)]
fn system() -> Option<String> {
    let setting = lumtub_core::system_proxy::read()?;
    if setting.enabled && !setting.server.is_empty() {
        return parse_windows(&setting.server);
    }
    pac(&setting.pac)
}

/// The environment's `https_proxy`, `http_proxy` or `all_proxy`, else
/// GNOME's proxy setting, which other desktops often share.
#[cfg(target_os = "linux")]
fn system() -> Option<String> {
    let names = [
        "https_proxy",
        "HTTPS_PROXY",
        "http_proxy",
        "HTTP_PROXY",
        "all_proxy",
        "ALL_PROXY",
    ];
    for name in names {
        if let Ok(value) = std::env::var(name)
            && !value.trim().is_empty()
        {
            return normalize(&value);
        }
    }
    from_gnome(gsettings)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn from_gnome(read: impl Fn(&str, &str) -> Option<String>) -> Option<String> {
    match read("org.gnome.system.proxy", "mode")?.as_str() {
        "auto" => pac(&read("org.gnome.system.proxy", "autoconfig-url")?),
        "manual" => [("https", "http"), ("http", "http"), ("socks", "socks5")]
            .into_iter()
            .find_map(|(kind, scheme)| {
                let schema = format!("org.gnome.system.proxy.{kind}");
                let host = read(&schema, "host")?;
                let port = read(&schema, "port")?;
                (!host.is_empty() && port != "0")
                    .then(|| normalize(&format!("{scheme}://{host}:{port}")))
                    .flatten()
            }),
        _ => None,
    }
}

/// One GNOME setting's value, its quotes removed.
#[cfg(target_os = "linux")]
fn gsettings(schema: &str, key: &str) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new("gsettings")
        .args(["get", schema, key])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < PROGRAM_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut text = String::new();
    child
        .stdout
        .take()?
        .take(4096)
        .read_to_string(&mut text)
        .ok()?;
    let text = text.trim();
    Some(
        text.strip_prefix('\'')
            .and_then(|t| t.strip_suffix('\''))
            .unwrap_or(text)
            .to_owned(),
    )
}

#[cfg(not(any(windows, target_os = "linux")))]
fn system() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_normalized() {
        assert_eq!(
            normalize("127.0.0.1:7890").as_deref(),
            Some("http://127.0.0.1:7890")
        );
        assert_eq!(
            normalize("SOCKS5://u:p@proxy.lan:1080/").as_deref(),
            Some("socks5://u:p@proxy.lan:1080")
        );
        assert_eq!(
            normalize("[::1]:8080").as_deref(),
            Some("http://[::1]:8080")
        );
        assert_eq!(normalize("ftp://a:1"), None);
        assert_eq!(normalize("host"), None);
        assert_eq!(normalize("host:0"), None);
        assert_eq!(normalize("a b:80"), None);
    }

    #[test]
    fn windows_values_prefer_https_then_socks() {
        assert_eq!(
            parse_windows("127.0.0.1:7890").as_deref(),
            Some("http://127.0.0.1:7890")
        );
        assert_eq!(
            parse_windows("http=a:1;https=b:2;socks=c:3").as_deref(),
            Some("http://b:2")
        );
        assert_eq!(parse_windows("socks=c:3").as_deref(), Some("socks5://c:3"));
        assert_eq!(parse_windows(" ; "), None);
    }

    #[test]
    fn gnome_manual_and_none() {
        let manual = |schema: &str, key: &str| {
            Some(
                match (schema, key) {
                    ("org.gnome.system.proxy", "mode") => "manual",
                    ("org.gnome.system.proxy.https", "host") => "",
                    ("org.gnome.system.proxy.http", "host") => "10.0.0.2",
                    ("org.gnome.system.proxy.http", "port") => "3128",
                    _ => "0",
                }
                .to_owned(),
            )
        };
        assert_eq!(from_gnome(manual).as_deref(), Some("http://10.0.0.2:3128"));
        assert_eq!(from_gnome(|_: &str, _: &str| Some("none".into())), None);
    }

    #[test]
    fn a_login_stays_off_the_command_line() {
        let (args, env) = for_ytdlp(Some("http://a:1"));
        assert_eq!(args, ["--proxy", "http://a:1"]);
        assert!(env.is_empty());
        let (args, env) = for_ytdlp(Some("socks5://u:secret@a:1"));
        assert!(args.is_empty());
        assert!(env.iter().all(|(_, v)| v == "socks5://u:secret@a:1"));
        assert_eq!(redacted("socks5://u:secret@a:1"), "socks5://a:1");
        assert_eq!(for_ytdlp(None), (Vec::new(), Vec::new()));
    }
}
