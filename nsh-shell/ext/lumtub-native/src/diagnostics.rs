//! The network check (lib/app/diagnostics.dart `runNetworkCheck`): each kind of
//! request tried on its own, with the way it went and where it came out;
//! and the playback test (playback_test.rs).
//! Names, routes and details are messages for the TSX side's `trMessage`.

use std::time::{Duration, Instant};

use lumtub_extractor::quick;
use lumtub_net::{dns, http};
use nsh_core::prelude::*;

use crate::playback_test::{PlaybackStart, PlaybackStep};
use crate::youtube::{message, on_core};
use crate::{proxy, stream, ytdlp};

/// "Me at the zoo": short, public, with subtitles.
const TEST_VIDEO: &str = "jNQXAC9IVRw";
const TIMEOUT: Duration = Duration::from_secs(10);

/// One request tried.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NetworkCheck {
    pub name: String,
    pub ok: bool,
    /// Not tried, as it does not apply.
    pub skipped: bool,
    pub ms: Option<f64>,
    /// The way it went, such as directly or through a proxy.
    pub route: String,
    pub detail: String,
}

fn check(name: &str, ok: bool, ms: Option<u128>, route: &str, detail: String) -> NetworkCheck {
    NetworkCheck {
        name: message(name, &[]),
        ok,
        skipped: false,
        ms: ms.map(|ms| ms as f64),
        route: route.to_owned(),
        detail,
    }
}

/// An error without addresses and runs of spaces (`diagnosticText`).
fn plain_error(error: &str) -> String {
    error
        .split_whitespace()
        .map(|w| match w.split_once("://") {
            Some((_, rest)) => rest.split(['/', ':']).next().unwrap_or(""),
            None => w,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The address and country in Cloudflare's trace answer.
fn trace(body: &str) -> Option<(String, String)> {
    let field = |name: &str| {
        body.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
            .map(|v| v.trim().to_owned())
    };
    Some((field("ip")?, field("loc").unwrap_or_default()))
}

/// GETs [url] with [headers] within [TIMEOUT]: the status and the body.
async fn get(url: &str, headers: &[(&str, &str)]) -> Result<(u16, Vec<u8>), String> {
    get_with(&http::client(), url, headers).await
}

/// [get] through `client`.
async fn get_with(
    client: &reqwest::Client,
    url: &str,
    headers: &[(&str, &str)],
) -> Result<(u16, Vec<u8>), String> {
    let mut request = client.get(url);
    for (key, value) in headers {
        request = request.header(*key, *value);
    }
    tokio::time::timeout(TIMEOUT, async {
        let response = request.send().await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let body = http::read_capped(response)
            .await
            .ok_or("the answer was cut off")?;
        Ok((status, body))
    })
    .await
    .map_err(|_| "timed out".to_owned())?
}

/// A client that goes the way libmpv and the pictures do: through
/// `proxy`, its `http-proxy`. None when the address does not read.
fn player_client(proxy: Option<&str>) -> Option<reqwest::Client> {
    let builder = reqwest::Client::builder().connect_timeout(Duration::from_secs(8));
    let builder = match proxy {
        Some(address) if !address.is_empty() => builder.proxy(reqwest::Proxy::all(address).ok()?),
        // None is direct as well: a client left alone would take the
        // system's proxy or the variables'.
        _ => builder.no_proxy(),
    };
    lumtub_net::tls::apply(builder, lumtub_net::tls::current())
        .build()
        .ok()
}

/// How the player's way is shown: direct, the proxy, or the SOCKS bridge.
fn player_route(endpoint: Option<&str>, proxy: Option<&str>) -> String {
    let Some(endpoint) = endpoint.filter(|e| !e.is_empty()) else {
        return message("Direct", &[]);
    };
    let endpoint = endpoint.rsplit('@').next().unwrap_or(endpoint);
    let shown = proxy.map(proxy::redacted).unwrap_or_default();
    if proxy.is_some_and(|p| p.starts_with("socks")) {
        message("Local bridge {0} to {1}", &[endpoint, &shown])
    } else {
        message("Proxy {0}", &[&shown])
    }
}

/// The exit address in a trace request's outcome, as a check.
fn exit_check(
    name: &str,
    answer: Result<(u16, Vec<u8>), String>,
    ms: u128,
    route: &str,
) -> (NetworkCheck, Option<String>) {
    let (ok, detail, ip) = match answer {
        Ok((_, body)) => match trace(&String::from_utf8_lossy(&body)) {
            Some((ip, country)) => {
                let detail = if country.is_empty() {
                    ip.clone()
                } else {
                    format!("{ip} · {country}")
                };
                (true, detail, Some(ip))
            }
            None => (false, message("No address in the answer", &[]), None),
        },
        Err(e) => (false, plain_error(&e), None),
    };
    (check(name, ok, Some(ms), route, detail), ip)
}

/// What the running check has found so far, shown while the rest go on.
static SOFAR: std::sync::Mutex<Vec<NetworkCheck>> = std::sync::Mutex::new(Vec::new());

#[derive(Default)]
struct Checks(Vec<NetworkCheck>);

impl Checks {
    fn push(&mut self, check: NetworkCheck) {
        self.0.push(check);
        SOFAR
            .lock()
            .expect("lock poisoned by a panic")
            .clone_from(&self.0);
    }
}

/// The checks, one after another.
async fn run() -> Vec<NetworkCheck> {
    let route = proxy::route().await;
    let address = proxy::address();
    let dns = proxy::dns_url();
    let app_route = match (&address, &dns) {
        (Some(a), _) => message("Proxy {0}", &[&proxy::redacted(a)]),
        (None, Some(dns)) => message(
            "Direct, names looked up by {0}",
            &[dns.split('/').nth(2).unwrap_or("")],
        ),
        (None, None) => message("Direct", &[]),
    };
    let ytdlp_route = match route.ytdlp.as_deref() {
        Some("") => message("Direct", &[]),
        Some(a) => message("Proxy {0}", &[&proxy::redacted(a)]),
        None => message("System proxy as yt-dlp finds it", &[]),
    };
    SOFAR.lock().expect("lock poisoned by a panic").clear();
    let mut checks = Checks::default();

    // The proxy first: when it is down, everything after fails through it.
    if let Some(address) = &address {
        let shown = proxy::redacted(address);
        let at = address.rsplit('@').next().unwrap_or(address);
        let at = at.split("://").last().unwrap_or(at).trim_end_matches('/');
        let start = Instant::now();
        let reached = tokio::time::timeout(
            Duration::from_secs(4),
            tokio::net::TcpStream::connect(at.to_owned()),
        )
        .await;
        let ms = Some(start.elapsed().as_millis());
        checks.push(match reached {
            Ok(Ok(_)) => check("Proxy", true, ms, &shown, String::new()),
            Ok(Err(e)) => check(
                "Proxy",
                false,
                ms,
                &shown,
                message(
                    "The proxy cannot be reached; nothing goes direct instead. {0}",
                    &[&e.to_string()],
                ),
            ),
            Err(_) => check(
                "Proxy",
                false,
                ms,
                &shown,
                message(
                    "The proxy cannot be reached; nothing goes direct instead. {0}",
                    &["timed out"],
                ),
            ),
        });
        if !address.starts_with("http://") {
            let bridged = route
                .mpv
                .as_deref()
                .is_some_and(|m| !m.ends_with("127.0.0.1:1"));
            let endpoint = route
                .mpv
                .as_deref()
                .and_then(|m| m.rsplit('@').next())
                .unwrap_or("");
            checks.push(check(
                "Local SOCKS bridge",
                bridged,
                None,
                endpoint,
                message(
                    if bridged {
                        "libmpv and pictures reach the SOCKS proxy through it"
                    } else {
                        "The bridge did not start, so libmpv and pictures cannot connect"
                    },
                    &[],
                ),
            ));
        }
    }

    let player = player_client(route.mpv.as_deref());
    let player_way = player_route(route.mpv.as_deref(), address.as_deref());
    let trace_url = "https://www.cloudflare.com/cdn-cgi/trace";
    let start = Instant::now();
    let answer = get(trace_url, &[]).await;
    let (app_exit, app_ip) = exit_check(
        "Exit address of app requests",
        answer,
        start.elapsed().as_millis(),
        &app_route,
    );
    checks.push(app_exit);
    if let Some(player) = &player {
        let start = Instant::now();
        let answer = get_with(player, trace_url, &[]).await;
        let (check_, ip) = exit_check(
            "Exit address of the player and pictures",
            answer,
            start.elapsed().as_millis(),
            &player_way,
        );
        checks.push(check_);
        if let (Some(a), Some(b)) = (&app_ip, &ip)
            && a != b
        {
            checks.push(check(
                "Exit addresses",
                false,
                None,
                "",
                message(
                    "App requests and the player come out at different addresses, so YouTube may see two users",
                    &[],
                ),
            ));
        }
    }

    if let Some(url) = &dns {
        let host = url.split('/').nth(2).unwrap_or("").to_owned();
        if address.is_some() {
            let mut skipped = check(
                "Encrypted DNS",
                true,
                None,
                &host,
                message(
                    "Not used: with a proxy, names are looked up by the proxy",
                    &[],
                ),
            );
            skipped.skipped = true;
            checks.push(skipped);
        } else if let Some(doh) = dns::current() {
            let start = Instant::now();
            let found = tokio::time::timeout(TIMEOUT, doh.lookup("www.youtube.com")).await;
            let ms = Some(start.elapsed().as_millis());
            checks.push(match found {
                Ok(Ok(addresses)) => check(
                    "Encrypted DNS",
                    true,
                    ms,
                    &host,
                    addresses
                        .iter()
                        .take(2)
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                Ok(Err(e)) => check("Encrypted DNS", false, ms, &host, format!("{e:?}")),
                Err(_) => check("Encrypted DNS", false, ms, &host, "timed out".into()),
            });
        }
    }

    // YouTube's API, and the quick start built on it.
    let headers: Vec<(String, String)> = quick::headers()
        .as_object()
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    let displays = crate::displays::sizes();
    let settings = stream::settings(&displays, 0);
    let start = Instant::now();
    let answer = crate::youtube::innertube("player", &headers, &quick::request(TEST_VIDEO)).await;
    let ms = Some(start.elapsed().as_millis());
    match answer {
        Ok(answer) => {
            checks.push(check(
                "YouTube API",
                true,
                ms,
                &app_route,
                "HTTP 200".into(),
            ));
            let quick = stream::from_player(&answer, &settings).is_some();
            checks.push(check(
                "Quick start",
                quick,
                None,
                &app_route,
                message(
                    if quick {
                        "Streams found without yt-dlp"
                    } else {
                        "Left to yt-dlp, as YouTube gave no plain streams"
                    },
                    &[],
                ),
            ));
        }
        Err(e) => checks.push(check("YouTube API", false, ms, &app_route, e)),
    }

    // yt-dlp, then the servers its answer points at.
    let start = Instant::now();
    let info = ytdlp::info(TEST_VIDEO, &settings, route.ytdlp.as_deref()).await;
    let ms = Some(start.elapsed().as_millis());
    let info = match info {
        Ok(info) => {
            checks.push(check(
                "Stream extraction (yt-dlp)",
                true,
                ms,
                &ytdlp_route,
                String::new(),
            ));
            Some(info)
        }
        Err(e) => {
            checks.push(check(
                "Stream extraction (yt-dlp)",
                false,
                ms,
                &ytdlp_route,
                e,
            ));
            None
        }
    };
    let needs = || message("Needs stream extraction", &[]);
    let stream = info.as_ref().and_then(|info| {
        info["formats"].as_array()?.iter().rev().find(|f| {
            f["protocol"] == "https"
                && f["url"]
                    .as_str()
                    .is_some_and(|u| u.contains("googlevideo.com"))
        })?["url"]
            .as_str()
            .map(str::to_owned)
    });
    match stream {
        None => {
            let mut missing = check(
                "Video servers",
                false,
                None,
                "",
                if info.is_none() {
                    needs()
                } else {
                    message("The answer had no stream address", &[])
                },
            );
            missing.skipped = info.is_none();
            checks.push(missing);
        }
        Some(url) => {
            let host = url.split('/').nth(2).unwrap_or("").to_owned();
            let agent = info
                .as_ref()
                .and_then(|i| i["http_headers"]["User-Agent"].as_str())
                .unwrap_or("")
                .to_owned();
            let headers = [("Range", "bytes=0-1048575"), ("User-Agent", agent.as_str())];
            let ways = [
                ("Video servers (relay)", Some(http::client()), &app_route),
                ("Video servers (player)", player.clone(), &player_way),
            ];
            for (name, client, way) in ways {
                let Some(client) = client else { continue };
                let start = Instant::now();
                let got = get_with(&client, &url, &headers).await;
                let ms = start.elapsed().as_millis();
                checks.push(match got {
                    Ok((status, body)) => check(
                        name,
                        status == 200 || status == 206,
                        Some(ms),
                        way,
                        format!(
                            "HTTP {status} · {host} · {:.1} MB/s",
                            body.len() as f64 / 1_048_576.0 / (ms.max(1) as f64 / 1000.0)
                        ),
                    ),
                    Err(e) => check(name, false, Some(ms), way, plain_error(&e)),
                });
            }
        }
    }

    // Subtitles, from the same answer.
    let captions = info.as_ref().and_then(|info| {
        ["subtitles", "automatic_captions"].iter().find_map(|key| {
            info[*key].as_object()?.values().find_map(|list| {
                list.as_array()?
                    .iter()
                    .find(|t| t["ext"] == "vtt" || t["ext"] == "json3")?["url"]
                    .as_str()
                    .map(str::to_owned)
            })
        })
    });
    match captions {
        None => {
            let mut missing = check(
                "Subtitles",
                false,
                None,
                "",
                if info.is_none() {
                    needs()
                } else {
                    message("The test video has no subtitles", &[])
                },
            );
            missing.skipped = true;
            checks.push(missing);
        }
        Some(url) => {
            let start = Instant::now();
            let got = get(&url, &[]).await;
            let ms = Some(start.elapsed().as_millis());
            checks.push(match got {
                Ok((status, _)) => check(
                    "Subtitles",
                    status == 200,
                    ms,
                    &app_route,
                    format!("HTTP {status}"),
                ),
                Err(e) => check("Subtitles", false, ms, &app_route, plain_error(&e)),
            });
        }
    }

    let start = Instant::now();
    let picture = get_with(
        &player.unwrap_or_else(http::client),
        &format!("https://i.ytimg.com/vi/{TEST_VIDEO}/mqdefault.jpg"),
        &[],
    )
    .await;
    let ms = Some(start.elapsed().as_millis());
    checks.push(match picture {
        Ok((status, body)) => check(
            "Thumbnails",
            status == 200 && !body.is_empty(),
            ms,
            &player_way,
            format!("{} KB", body.len() >> 10),
        ),
        Err(e) => check("Thumbnails", false, ms, &player_way, plain_error(&e)),
    });
    crate::app_info!(
        "network check: {} of {} passed",
        checks.0.iter().filter(|c| c.ok || c.skipped).count(),
        checks.0.len()
    );
    checks.0
}

/// The network check.
#[module]
pub struct Diagnostics;

#[module]
impl Diagnostics {
    /// Tries each kind of request in turn.
    pub async fn network() -> Result<Vec<NetworkCheck>, String> {
        on_core(async { Ok(run().await) }).await
    }

    /// What [network](Self::network) has found so far.
    pub fn network_so_far() -> Vec<NetworkCheck> {
        SOFAR.lock().expect("lock poisoned by a panic").clone()
    }

    /// Begins the playback test; `None` while one is running.
    pub fn start_playback() -> Option<PlaybackStart> {
        crate::playback_test::start()
    }

    /// Plays the test video as the codec the run [id] is at, for [seconds],
    /// muted and unseen, and measures the processor, memory and dropped
    /// frames.
    pub async fn playback_step(id: f64, seconds: f64) -> PlaybackStep {
        crate::playback_test::step(id, seconds.clamp(1.0, 60.0) as u64).await
    }

    /// Stops the run [id].
    pub fn cancel_playback(id: f64) {
        crate::playback_test::cancel(id);
    }

    /// The scale the player's statistics are drawn at to fit their room,
    /// from the card's size at the scale [drawn].
    pub fn stats_scale(
        room_width: f64,
        room_height: f64,
        card_width: f64,
        card_height: f64,
        drawn: f64,
    ) -> f64 {
        lumtub_player::stats_fit::scale((room_width, room_height), (card_width, card_height), drawn)
    }

    /// Hands the memory Lumtub has freed back to the system
    /// (`releaseMemory`), off the UI thread; nothing on a phone.
    pub async fn release_memory() {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let _ = lumtub_net::http::runtime()
            .spawn_blocking(crate::memory_trim::release_freed_memory)
            .await;
    }

    /// The memory Lumtub holds now, in megabytes; 0 where it cannot be
    /// read.
    pub fn memory_mb() -> f64 {
        crate::playback_test::resident_mb() as f64
    }

    /// The processor's cores, for a copied report.
    pub fn cpu_cores() -> f64 {
        std::thread::available_parallelism().map_or(0.0, |n| n.get() as f64)
    }

    /// [text] as it may be copied and sent to someone else.
    pub fn shareable(text: String) -> String {
        lumtub_platform::redact::redact_for_sharing(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trace_gives_the_address_and_country() {
        let body = "fl=1\nh=www.cloudflare.com\nip=203.0.113.7\nloc=DE\n";
        assert_eq!(trace(body), Some(("203.0.113.7".into(), "DE".into())));
        assert_eq!(trace("nothing"), None);
    }

    #[test]
    fn the_player_way_is_named_without_the_password() {
        assert_eq!(player_route(None, None), "Direct");
        let way = crate::youtube::plain(&player_route(
            Some("http://127.0.0.1:5"),
            Some("socks5://u:secret@h:1"),
        ));
        assert!(!way.contains("secret"));
    }

    #[test]
    fn errors_lose_their_addresses() {
        assert_eq!(
            plain_error(
                "error sending request for url (https://rr1.googlevideo.com/videoplayback?x=1)"
            ),
            "error sending request for url rr1.googlevideo.com"
        );
    }
}
