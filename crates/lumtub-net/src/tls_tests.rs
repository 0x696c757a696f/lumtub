use super::*;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ClientConnection, ServerConfig, ServerConnection, StreamOwned};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn offered(quantum: Quantum) -> Vec<NamedGroup> {
    groups(quantum).iter().map(|g| g.name()).collect()
}

#[test]
fn prefer_offers_the_hybrid_first_then_classic_groups() {
    let groups = offered(Quantum::Prefer);
    assert_eq!(
        groups,
        [
            NamedGroup::X25519MLKEM768,
            NamedGroup::secp384r1,
            NamedGroup::X25519,
            NamedGroup::secp256r1,
        ]
    );
    assert_eq!(versions(Quantum::Prefer).len(), 2);
}

#[test]
fn off_offers_no_hybrid_and_256_bit_curves_last() {
    let groups = offered(Quantum::Off);
    assert_eq!(
        groups,
        [
            NamedGroup::secp384r1,
            NamedGroup::X25519,
            NamedGroup::secp256r1
        ]
    );
    assert!(groups.iter().all(|g| !hybrid(*g)));
}

#[test]
fn require_offers_only_hybrids_over_tls_13() {
    let groups = offered(Quantum::Require);
    assert!(!groups.is_empty());
    assert!(groups.iter().all(|g| hybrid(*g)));
    let versions = versions(Quantum::Require);
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].version, rustls::ProtocolVersion::TLSv1_3);
}

#[test]
fn every_setting_builds() {
    for roots in [Roots::System, Roots::Mozilla, Roots::Google] {
        for quantum in [Quantum::Prefer, Quantum::Off, Quantum::Require] {
            let tls = Tls {
                roots,
                quantum,
                restrict: Restrict::OFF,
            };
            config(tls).unwrap();
            apply(reqwest::Client::builder(), tls).build().unwrap();
        }
    }
}

#[test]
fn reads_the_setting() {
    for (json, quantum) in [
        (r#""prefer""#, Quantum::Prefer),
        (r#""off""#, Quantum::Off),
        (r#""require""#, Quantum::Require),
    ] {
        assert_eq!(serde_json::from_str::<Quantum>(json).unwrap(), quantum);
    }
}

#[test]
fn notes_each_host_once_with_its_latest_group() {
    let a = ServerName::try_from("a.example").unwrap();
    let b = ServerName::try_from("b.example").unwrap();
    let store = Noting(ClientSessionMemoryCache::new(4));
    store.set_kx_hint(a.clone(), NamedGroup::X25519);
    store.set_kx_hint(b, NamedGroup::X25519MLKEM768);
    store.set_kx_hint(a, NamedGroup::X25519MLKEM768);
    let seen: Vec<Seen> = seen()
        .into_iter()
        .filter(|s| s.host.ends_with(".example"))
        .collect();
    assert_eq!(seen.len(), 2);
    assert!(
        seen.iter()
            .all(|s| s.group == "X25519MLKEM768" && s.quantum)
    );
}

/// Tests that read what "localhost" agreed on take turns.
static LOCALHOST: Mutex<()> = Mutex::new(());

fn test_roots() -> Arc<rustls::RootCertStore> {
    let mut store = rustls::RootCertStore::empty();
    store.add_parsable_certificates(
        CertificateDer::pem_slice_iter(include_bytes!("../testdata/ca.pem")).flatten(),
    );
    Arc::new(store)
}

/// A local HTTPS server for "localhost" knowing only [groups] and
/// [versions]; answers every request with "ok".
fn server(
    groups: Vec<&'static dyn SupportedKxGroup>,
    versions: &'static [&'static SupportedProtocolVersion],
) -> std::net::SocketAddr {
    let certs: Vec<CertificateDer<'static>> =
        CertificateDer::pem_slice_iter(include_bytes!("../testdata/server.pem"))
            .flatten()
            .collect();
    let key = PrivateKeyDer::from_pem_slice(include_bytes!("../testdata/server.key")).unwrap();
    server_with(certs, key, groups, versions)
}

/// A local HTTPS server sending [certs] (the chain) and signing with [key].
fn server_with(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    groups: Vec<&'static dyn SupportedKxGroup>,
    versions: &'static [&'static SupportedProtocolVersion],
) -> std::net::SocketAddr {
    let provider = CryptoProvider {
        kx_groups: groups,
        ..aws_lc_rs::default_provider()
    };
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .unwrap();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let config = config.clone();
            std::thread::spawn(move || {
                let Ok(connection) = ServerConnection::new(config) else {
                    return;
                };
                let mut stream = StreamOwned::new(connection, socket);
                let mut asked = Vec::new();
                let mut buffer = [0u8; 1024];
                while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => asked.extend_from_slice(&buffer[..n]),
                    }
                }
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok",
                );
                stream.conn.send_close_notify();
                let _ = stream.flush();
            });
        }
    });
    address
}

/// The group and version a handshake with [config] agreed on.
fn handshake(
    config: ClientConfig,
    host: &str,
    address: impl std::net::ToSocketAddrs,
) -> Result<(String, rustls::ProtocolVersion), String> {
    let server = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let mut connection =
        ClientConnection::new(Arc::new(config), server).map_err(|e| e.to_string())?;
    let mut socket = TcpStream::connect(address).map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(std::time::Duration::from_secs(15)))
        .map_err(|e| e.to_string())?;
    while connection.is_handshaking() {
        connection
            .complete_io(&mut socket)
            .map_err(|e| e.to_string())?;
    }
    let version = connection.protocol_version().ok_or("no version")?;
    let group = match connection.negotiated_key_exchange_group() {
        Some(group) => name(group.name()),
        None => "none".into(),
    };
    Ok((group, version))
}

fn local(quantum: Quantum) -> ClientConfig {
    config_trusting(quantum, Some(test_roots())).unwrap()
}

#[test]
fn a_server_with_the_hybrid_agrees_on_it() {
    let address = server(aws_lc_rs::DEFAULT_KX_GROUPS.to_vec(), TLS13_AND_12);
    let (group, version) = handshake(local(Quantum::Prefer), "localhost", address).unwrap();
    assert_eq!(group, "X25519MLKEM768");
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
    let (group, _) = handshake(local(Quantum::Require), "localhost", address).unwrap();
    assert_eq!(group, "X25519MLKEM768");
    let (group, _) = handshake(local(Quantum::Off), "localhost", address).unwrap();
    assert_eq!(group, "P-384");
}

#[test]
fn the_hybrid_goes_without_a_spare_x25519_share() {
    let share = groups(Quantum::Prefer)[0].start().unwrap();
    assert_eq!(share.group(), NamedGroup::X25519MLKEM768);
    assert!(share.hybrid_component().is_none());
    let plain = aws_lc_rs::kx_group::X25519MLKEM768.start().unwrap();
    assert_eq!(share.pub_key().len(), plain.pub_key().len());
}

#[test]
fn a_server_without_the_hybrid_gets_p_384_before_256_bit_curves() {
    // No share it can take comes first: it asks for P-384, and gets it.
    let both = server(
        vec![aws_lc_rs::kx_group::SECP384R1, aws_lc_rs::kx_group::X25519],
        TLS13_AND_12,
    );
    let (group, version) = handshake(local(Quantum::Prefer), "localhost", both).unwrap();
    assert_eq!(group, "P-384");
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
    let (group, _) = handshake(local(Quantum::Off), "localhost", both).unwrap();
    assert_eq!(group, "P-384");
}

#[test]
fn a_classic_only_server_is_reached_except_when_the_hybrid_is_required() {
    let address = server(vec![aws_lc_rs::kx_group::X25519], TLS13_AND_12);
    let (group, version) = handshake(local(Quantum::Prefer), "localhost", address).unwrap();
    assert_eq!(group, "X25519");
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
    assert!(handshake(local(Quantum::Require), "localhost", address).is_err());

    let p256 = server(vec![aws_lc_rs::kx_group::SECP256R1], TLS13_AND_12);
    let (group, _) = handshake(local(Quantum::Prefer), "localhost", p256).unwrap();
    assert_eq!(group, "P-256");
}

#[test]
fn a_tls_12_server_is_reached_except_when_the_hybrid_is_required() {
    static TLS12_ONLY: &[&SupportedProtocolVersion] = &[&rustls::version::TLS12];
    let address = server(aws_lc_rs::DEFAULT_KX_GROUPS.to_vec(), TLS12_ONLY);
    let (_, version) = handshake(local(Quantum::Prefer), "localhost", address).unwrap();
    assert_eq!(version, rustls::ProtocolVersion::TLSv1_2);
    assert!(handshake(local(Quantum::Require), "localhost", address).is_err());
}

#[test]
fn an_unknown_authority_is_refused_in_every_setting() {
    let address = server(aws_lc_rs::DEFAULT_KX_GROUPS.to_vec(), TLS13_AND_12);
    for roots in [Roots::Mozilla, Roots::Google] {
        for quantum in [Quantum::Prefer, Quantum::Off, Quantum::Require] {
            let config = config(Tls {
                roots,
                quantum,
                restrict: Restrict::OFF,
            })
            .unwrap();
            assert!(handshake(config, "localhost", address).is_err());
        }
    }
}

/// A local HTTP proxy answering CONNECT, or a SOCKS5 one; returns its
/// address.
fn proxy(socks: bool) -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for mut client in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let target = if socks {
                    let mut hello = [0u8; 3];
                    client.read_exact(&mut hello).ok()?;
                    client.write_all(&[5, 0]).ok()?;
                    let mut head = [0u8; 4];
                    client.read_exact(&mut head).ok()?;
                    let host = match head[3] {
                        1 => {
                            let mut ip = [0u8; 4];
                            client.read_exact(&mut ip).ok()?;
                            std::net::Ipv4Addr::from(ip).to_string()
                        }
                        3 => {
                            let mut length = [0u8; 1];
                            client.read_exact(&mut length).ok()?;
                            let mut name = vec![0u8; length[0] as usize];
                            client.read_exact(&mut name).ok()?;
                            String::from_utf8(name).ok()?
                        }
                        _ => return None,
                    };
                    let mut port = [0u8; 2];
                    client.read_exact(&mut port).ok()?;
                    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).ok()?;
                    format!("{host}:{}", u16::from_be_bytes(port))
                } else {
                    let mut asked = Vec::new();
                    let mut byte = [0u8; 1];
                    while !asked.ends_with(b"\r\n\r\n") {
                        client.read_exact(&mut byte).ok()?;
                        asked.push(byte[0]);
                    }
                    let line = String::from_utf8(asked).ok()?;
                    let target = line.split_whitespace().nth(1)?.to_string();
                    client
                        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                        .ok()?;
                    target
                };
                let target = target.replace("localhost", "127.0.0.1");
                let server = TcpStream::connect(target).ok()?;
                let (mut a, mut b) = (client.try_clone().ok()?, server.try_clone().ok()?);
                let up = std::thread::spawn(move || std::io::copy(&mut a, &mut b));
                let mut server = server;
                let _ = std::io::copy(&mut server, &mut client);
                let _ = up.join();
                Some(())
            });
        }
    });
    address
}

async fn fetch(client: reqwest::Client, url: &str) -> Result<String, String> {
    let answer = client.get(url).send().await.map_err(|e| e.to_string())?;
    answer.text().await.map_err(|e| e.to_string())
}

fn client(proxy: Option<String>) -> reqwest::Client {
    let builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20));
    let builder = match proxy {
        Some(p) => builder.proxy(reqwest::Proxy::all(p).unwrap()),
        None => builder.no_proxy(),
    };
    builder
        .tls_backend_preconfigured(local(Quantum::Prefer))
        .build()
        .unwrap()
}

#[test]
fn direct_http_and_socks5_connections_agree_on_the_hybrid() {
    let _turn = LOCALHOST.lock().expect("lock poisoned by a panic");
    let server = server(aws_lc_rs::DEFAULT_KX_GROUPS.to_vec(), TLS13_AND_12);
    let url = format!("https://localhost:{}/", server.port());
    let routes = [
        None,
        Some(format!("http://{}", proxy(false))),
        Some(format!("socks5h://{}", proxy(true))),
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for route in routes {
        SEEN.lock().unwrap().remove("localhost");
        let body = runtime
            .block_on(fetch(client(route.clone()), &url))
            .unwrap_or_else(|e| panic!("{route:?}: {e}"));
        assert_eq!(body, "ok", "{route:?}");
        let seen = seen().into_iter().find(|s| s.host == "localhost");
        assert_eq!(
            seen.map(|s| s.group).as_deref(),
            Some("X25519MLKEM768"),
            "{route:?}"
        );
    }
}

/// Live checks against real servers, run by CI (`--ignored`): Cloudflare
/// must agree on the hybrid in every certificate setting; YouTube's hosts
/// are only reported.
#[test]
#[ignore]
fn live_cloudflare_agrees_on_the_hybrid() {
    for roots in [Roots::System, Roots::Mozilla, Roots::Google] {
        for quantum in [Quantum::Prefer, Quantum::Require] {
            let config = config(Tls {
                roots,
                quantum,
                restrict: Restrict::OFF,
            })
            .unwrap();
            let (group, version) = handshake(config, "cloudflare.com", "cloudflare.com:443")
                .unwrap_or_else(|e| panic!("{roots:?} {quantum:?}: {e}"));
            println!("cloudflare.com {roots:?} {quantum:?}: {group} {version:?}");
            assert_eq!(group, "X25519MLKEM768", "{roots:?} {quantum:?}");
            assert_eq!(version, rustls::ProtocolVersion::TLSv1_3);
        }
    }
    let config = config(Tls {
        roots: Roots::System,
        quantum: Quantum::Off,
        restrict: Restrict::OFF,
    })
    .unwrap();
    // P-384 is offered first, but a TLS 1.3 server picks by its own order;
    // Cloudflare asks for X25519.
    let (group, _) = handshake(config, "cloudflare.com", "cloudflare.com:443").unwrap();
    println!("cloudflare.com System Off: {group}");
    assert!(
        ["P-384", "X25519", "P-256"].contains(&group.as_str()),
        "{group}"
    );
}

#[test]
#[ignore]
fn live_requests_note_what_each_host_agreed_on() {
    let tls = Tls {
        roots: Roots::System,
        quantum: Quantum::Prefer,
        restrict: Restrict::OFF,
    };
    let client = apply(
        reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)),
        tls,
    )
    .build()
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let trace = runtime
        .block_on(fetch(
            client.clone(),
            "https://cloudflare.com/cdn-cgi/trace",
        ))
        .unwrap();
    println!("{trace}");
    let cloudflare = seen().into_iter().find(|s| s.host == "cloudflare.com");
    assert_eq!(
        cloudflare.map(|s| s.group).as_deref(),
        Some("X25519MLKEM768")
    );
    for url in [
        "https://www.youtube.com/generate_204",
        "https://youtubei.googleapis.com/generate_204",
        "https://redirector.googlevideo.com/generate_204",
        "https://i.ytimg.com/generate_204",
        "https://api.github.com/zen",
    ] {
        let answer = runtime.block_on(fetch(client.clone(), url));
        println!(
            "{url}: {}",
            answer.map_or_else(|e| e, |_| "answered".into())
        );
    }
    for host in seen() {
        println!("{} agreed on {}", host.host, host.group);
    }
    for host in [
        "www.youtube.com",
        "youtubei.googleapis.com",
        "redirector.googlevideo.com",
    ] {
        let off = config(Tls {
            roots: Roots::System,
            quantum: Quantum::Off,
            restrict: Restrict::OFF,
        })
        .unwrap();
        println!(
            "{host} with no hybrid: {:?}",
            handshake(off, host, (host, 443))
        );
        let required = config(Tls {
            roots: Roots::System,
            quantum: Quantum::Require,
            restrict: Restrict::OFF,
        })
        .unwrap();
        println!(
            "{host} with the hybrid required: {:?}",
            handshake(required, host, (host, 443))
        );
    }
}

fn pem_certs(bytes: &[u8]) -> Vec<CertificateDer<'static>> {
    CertificateDer::pem_slice_iter(bytes).flatten().collect()
}

/// A server for www.youtube.com and localhost sending [chain].
fn pin_server(chain: &[&[u8]], key: &[u8]) -> std::net::SocketAddr {
    let certs = chain.iter().flat_map(|c| pem_certs(c)).collect();
    let key = PrivateKeyDer::from_pem_slice(key).unwrap();
    server_with(
        certs,
        key,
        aws_lc_rs::DEFAULT_KX_GROUPS.to_vec(),
        TLS13_AND_12,
    )
}

const PINNED_ROOT: &[u8] = include_bytes!("../testdata/pins/pinned-root.pem");
const OTHER_ROOT: &[u8] = include_bytes!("../testdata/pins/other-root.pem");
const RESTRICTED_CA: &[u8] = include_bytes!("../testdata/pins/restricted-ca.pem");

fn pin_roots() -> Arc<rustls::RootCertStore> {
    let mut store = rustls::RootCertStore::empty();
    store.add_parsable_certificates([PINNED_ROOT, OTHER_ROOT].iter().flat_map(|c| pem_certs(c)));
    Arc::new(store)
}

/// Pins for youtube.com on the pinned test root's key, enforced until [until].
fn test_pins(until: u64) -> &'static Pins {
    let root = pem_certs(PINNED_ROOT).remove(0);
    let anchor = webpki::anchor_from_trusted_cert(&root).unwrap();
    Box::leak(Box::new(Pins {
        keys: vec![crate::pins::anchor_key(&anchor)],
        bad: Vec::new(),
        hosts: vec!["youtube.com".into()],
        until,
    }))
}

fn guarded(pins: Option<&'static Pins>, restrict: Restrict) -> ClientConfig {
    config_guarded(
        Quantum::Prefer,
        Some(pin_roots()),
        pins,
        restrict,
        Transparency::Off,
    )
    .unwrap()
}

#[test]
fn a_pinned_host_is_reached_only_through_its_pinned_key() {
    let pins = test_pins(u64::MAX);
    let pinned = pin_server(
        &[include_bytes!("../testdata/pins/pinned-leaf.pem")],
        include_bytes!("../testdata/pins/pinned-leaf.key"),
    );
    let other = pin_server(
        &[include_bytes!("../testdata/pins/other-leaf.pem")],
        include_bytes!("../testdata/pins/other-leaf.key"),
    );
    // A pinned root sent along that is not part of the chain counts for nothing.
    let decoy = pin_server(
        &[
            include_bytes!("../testdata/pins/other-leaf.pem"),
            PINNED_ROOT,
        ],
        include_bytes!("../testdata/pins/other-leaf.key"),
    );
    let config = || guarded(Some(pins), Restrict::OFF);
    handshake(config(), "www.youtube.com", pinned).unwrap();
    let refused = handshake(config(), "www.youtube.com", other).unwrap_err();
    assert!(refused.contains("NotPinned"), "{refused}");
    assert!(handshake(config(), "www.youtube.com", decoy).is_err());
    // Hosts the pins do not cover only need a trusted chain.
    handshake(config(), "localhost", other).unwrap();
    // Without pins, or once they have expired, the trusted chain is enough.
    handshake(guarded(None, Restrict::OFF), "www.youtube.com", other).unwrap();
    handshake(
        guarded(Some(test_pins(1)), Restrict::OFF),
        "www.youtube.com",
        other,
    )
    .unwrap();
}

#[test]
fn a_distrusted_key_anywhere_in_the_chain_is_refused_on_every_list() {
    let root = pem_certs(PINNED_ROOT).remove(0);
    let root_key = crate::pins::anchor_key(&webpki::anchor_from_trusted_cert(&root).unwrap());
    let leaf = pem_certs(include_bytes!("../testdata/pins/other-leaf.pem")).remove(0);
    let leaf_key = Sha256::digest(
        webpki::EndEntityCert::try_from(&leaf)
            .unwrap()
            .subject_public_key_info()
            .as_ref(),
    )
    .into();
    let config = |keys: Vec<[u8; 32]>| {
        config_with(
            Quantum::Prefer,
            Some(pin_roots()),
            None,
            Restrict::OFF,
            Transparency::Off,
            Distrust::Fixed(keys),
        )
        .unwrap()
    };
    let pinned = || {
        pin_server(
            &[include_bytes!("../testdata/pins/pinned-leaf.pem")],
            include_bytes!("../testdata/pins/pinned-leaf.key"),
        )
    };
    let other = || {
        pin_server(
            &[include_bytes!("../testdata/pins/other-leaf.pem")],
            include_bytes!("../testdata/pins/other-leaf.key"),
        )
    };
    let refused = handshake(config(vec![root_key]), "localhost", pinned()).unwrap_err();
    assert!(refused.contains("Distrusted"), "{refused}");
    handshake(config(vec![root_key]), "localhost", other()).unwrap();
    let refused = handshake(config(vec![leaf_key]), "localhost", other()).unwrap_err();
    assert!(refused.contains("Distrusted"), "{refused}");
    handshake(config(Vec::new()), "localhost", pinned()).unwrap();
}

#[test]
fn a_restricted_authority_anywhere_in_the_chain_is_refused() {
    let cross = pin_server(
        &[
            include_bytes!("../testdata/pins/restricted-leaf.pem"),
            RESTRICTED_CA,
        ],
        include_bytes!("../testdata/pins/restricted-leaf.key"),
    );
    // Trusted through another country's root, as a cross-signed CA is.
    handshake(guarded(None, Restrict::OFF), "localhost", cross).unwrap();
    let china = Restrict::new(&["CN", "HK", "MO"]);
    let refused = handshake(guarded(None, china), "localhost", cross).unwrap_err();
    assert!(refused.contains("Country(\"CN\")"), "{refused}");
    handshake(guarded(None, Restrict::new(&["RU"])), "localhost", cross).unwrap();
    // Other chains are untouched.
    let other = pin_server(
        &[include_bytes!("../testdata/pins/other-leaf.pem")],
        include_bytes!("../testdata/pins/other-leaf.key"),
    );
    handshake(guarded(None, china), "localhost", other).unwrap();
}

#[test]
fn every_list_but_the_systems_pins_googles_hosts() {
    for (roots, pinned) in [
        (Roots::Mozilla, true),
        (Roots::Google, true),
        (Roots::System, false),
    ] {
        let config = config(Tls {
            roots,
            quantum: Quantum::Prefer,
            restrict: Restrict::OFF,
        })
        .unwrap();
        let debug = format!("{config:?}");
        assert_eq!(
            debug.contains("hosts: [\"youtube.com\""),
            pinned,
            "{roots:?}"
        );
    }
}

#[test]
#[ignore]
fn live_youtube_passes_its_pins_and_restrictions() {
    let strictest = Restrict::new(&["CN", "HK", "MO", "RU", "TR"]);
    for roots in [Roots::Mozilla, Roots::Google, Roots::System] {
        for host in [
            "www.youtube.com",
            "i.ytimg.com",
            "youtubei.googleapis.com",
            "redirector.googlevideo.com",
            "yt3.ggpht.com",
        ] {
            let config = config(Tls {
                roots,
                quantum: Quantum::Prefer,
                restrict: strictest,
            })
            .unwrap();
            handshake(config, host, format!("{host}:443")).unwrap();
        }
    }
}

#[test]
fn a_certificate_without_transparency_is_refused_when_it_is_checked() {
    let address = pin_server(
        &[include_bytes!("../testdata/pins/other-leaf.pem")],
        include_bytes!("../testdata/pins/other-leaf.key"),
    );
    let logs = Arc::new(crate::ct::Logs::from_text(include_str!(
        "../testdata/ct/logs.txt"
    )));
    let checked = |logs: crate::ct::Logs| {
        config_guarded(
            Quantum::Prefer,
            Some(pin_roots()),
            None,
            Restrict::OFF,
            Transparency::Fixed(Arc::new(logs)),
        )
        .unwrap()
    };
    let live = crate::ct::Logs {
        updated: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        ..(*logs).clone()
    };
    let refused = handshake(checked(live), "localhost", address).unwrap_err();
    assert!(refused.contains("Transparency"), "{refused}");
    // A list past its lifetime is not enforced.
    let expired = crate::ct::Logs {
        updated: 0,
        ..(*logs).clone()
    };
    handshake(checked(expired), "localhost", address).unwrap();
}
