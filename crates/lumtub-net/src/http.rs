//! The app's HTTP client: one pooled connection set for every request the
//! Dart side makes (API calls, thumbnails, translations, updates), with
//! HTTP/2, compressed bodies, the system's TLS (or the certificate list
//! chosen in [crate::roots]) and the app's proxy.
//!
//! Dart hands each request over with an id and the native port of a
//! `ReceivePort`; the answer comes back on that port as messages:
//! `[id, 0, status, headers_json, content_length, final_url]` once the head is in,
//! `[id, 1, bytes]` for each piece of the body, `[id, 2]` at the end and
//! `[id, 3, message]` on failure. A request can be cancelled by id.
//!
//! The body flows only as fast as Dart reads it: Dart reports the bytes its
//! reader has taken with `lumtub_http_take`, and no more than [WINDOW]
//! bytes are ever posted and not yet taken. Until then the network is not
//! read either, so a slow reader slows the download instead of piling it
//! up in memory.

use std::collections::HashMap;
use std::ffi::{CString, c_char};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::Duration;

use serde::Deserialize;
use tokio::runtime::Runtime;
use tokio::sync::Notify;
use tokio::task::AbortHandle;

use lumtub_ffi::text;

// Dart_CObject from dart_native_api.h, only the kinds sent here.
const K_NULL: i32 = 0;
const K_INT64: i32 = 3;
const K_STRING: i32 = 5;
const K_ARRAY: i32 = 6;
const K_TYPED_DATA: i32 = 7;
const K_UINT8: i32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct TypedData {
    kind: i32,
    length: isize,
    values: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Array {
    length: isize,
    values: *mut *mut CObject,
}

#[repr(C)]
union Value {
    as_int64: i64,
    as_string: *const c_char,
    as_array: Array,
    as_typed_data: TypedData,
    // The largest member (external typed data) sets the union's size.
    _size: [u64; 5],
}

#[repr(C)]
pub struct CObject {
    kind: i32,
    value: Value,
}

pub type PostCObject = unsafe extern "C" fn(port: i64, message: *mut CObject) -> bool;

static POST: RwLock<Option<PostCObject>> = RwLock::new(None);

/// A message element; the Dart VM copies it while posting.
pub enum Item {
    Int(i64),
    Text(String),
    Bytes(Vec<u8>),
    Null,
}

pub fn post(port: i64, items: Vec<Item>) -> bool {
    let Some(send) = *POST.read().expect("lock poisoned by a panic") else {
        return false;
    };
    let strings: Vec<Option<CString>> = items
        .iter()
        .map(|i| {
            if let Item::Text(t) = i {
                Some(CString::new(t.replace('\0', "")).unwrap_or_default())
            } else {
                None
            }
        })
        .collect();
    let mut objects: Vec<CObject> = items
        .iter()
        .zip(&strings)
        .map(|(item, string)| match item {
            Item::Int(n) => CObject {
                kind: K_INT64,
                value: Value { as_int64: *n },
            },
            Item::Text(_) => CObject {
                kind: K_STRING,
                value: Value {
                    as_string: string.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                },
            },
            Item::Bytes(b) => CObject {
                kind: K_TYPED_DATA,
                value: Value {
                    as_typed_data: TypedData {
                        kind: K_UINT8,
                        length: b.len() as isize,
                        values: b.as_ptr(),
                    },
                },
            },
            Item::Null => CObject {
                kind: K_NULL,
                value: Value { as_int64: 0 },
            },
        })
        .collect();
    let mut pointers: Vec<*mut CObject> = objects.iter_mut().map(|o| o as *mut CObject).collect();
    let mut message = CObject {
        kind: K_ARRAY,
        value: Value {
            as_array: Array {
                length: pointers.len() as isize,
                values: pointers.as_mut_ptr(),
            },
        },
    };
    // SAFETY: every pointer stays alive until the call returns, and the VM
    // copies the message before it does.
    unsafe { send(port, &mut message) }
}

#[derive(Deserialize, Default, Clone)]
struct Settings {
    /// `http://host:port` or `socks5://…`; none for a direct connection.
    proxy: Option<String>,
    /// With no [proxy], use the system's (Windows settings, macOS settings,
    /// or the `*_PROXY` variables) instead of connecting directly.
    #[serde(default)]
    system: bool,
    /// Encrypted DNS for direct connections.
    #[serde(default)]
    dns: crate::dns::Settings,
    /// The certificate authorities every connection trusts.
    #[serde(default)]
    roots: crate::roots::Roots,
    /// Whether connections offer, avoid or require a post-quantum key
    /// exchange.
    #[serde(default)]
    quantum: crate::tls::Quantum,
    /// Which jurisdictions' certificate authorities are refused.
    #[serde(default)]
    restrict: crate::pins::Restrict,
}

impl Settings {
    fn tls(&self) -> crate::tls::Tls {
        crate::tls::Tls {
            roots: self.roots,
            quantum: self.quantum,
            restrict: self.restrict,
        }
    }
}

fn build(settings: &Settings) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(8)
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(60))
        .http2_adaptive_window(true)
        .redirect(crate::redirect::policy());
    builder = match with_proxy(builder, settings) {
        Some(builder) => builder,
        None => {
            eprintln!("lumtub: the proxy address could not be read; requests will fail");
            return blocked();
        }
    };
    if let Some(doh) = crate::dns::current() {
        builder = builder.dns_resolver(std::sync::Arc::new(crate::dns::Resolver(doh)));
    }
    builder = crate::tls::apply(builder, settings.tls());
    // A client that cannot be built as asked refuses every request rather
    // than going out without the proxy or the TLS rules.
    builder.build().unwrap_or_else(|e| {
        eprintln!("lumtub: the HTTP client could not be built ({e}); requests will fail");
        blocked()
    })
}

/// Addresses that never go through a proxy: this PC and the local network,
/// as `isLocalHost` in the app, so a local service such as Ollama or a
/// device on the LAN stays reachable while a proxy like Clash is on.
const NO_PROXY: &str = "localhost,.localhost,.local,127.0.0.0/8,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,100.64.0.0/10,fc00::/7,fe80::/10";

/// [builder] sent through the proxy [settings] ask for; None when its
/// address does not read.
fn with_proxy(
    builder: reqwest::ClientBuilder,
    settings: &Settings,
) -> Option<reqwest::ClientBuilder> {
    match settings.proxy.as_deref().filter(|p| !p.trim().is_empty()) {
        Some(address) => reqwest::Proxy::all(address)
            .ok()
            .map(|p| builder.proxy(p.no_proxy(reqwest::NoProxy::from_string(NO_PROXY)))),
        None if !settings.system => Some(builder.no_proxy()),
        None => Some(builder),
    }
}

/// A client builder on the app's proxy and TLS, for a request whose
/// redirects and name lookups the caller sets itself; None when the proxy
/// cannot be set up, so nothing leaves directly. Whether a proxy is in use
/// comes back with it, since the proxy then looks up names.
pub fn outside_builder() -> Option<(reqwest::ClientBuilder, bool)> {
    let last = LAST.read().expect("lock poisoned by a panic").clone();
    let settings = last.unwrap_or(Settings {
        proxy: None,
        system: true,
        dns: Default::default(),
        roots: Default::default(),
        quantum: Default::default(),
        restrict: Default::default(),
    });
    let proxied = settings
        .proxy
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());
    let builder = with_proxy(reqwest::Client::builder(), &settings)?;
    Some((crate::tls::apply(builder, settings.tls()), proxied))
}

/// Resolves nothing, so a client that must not connect cannot.
struct Refuse;

impl reqwest::dns::Resolve for Refuse {
    fn resolve(&self, _: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async { Err(Box::new(std::io::Error::other("no route is allowed")) as Box<_>) })
    }
}

/// A client whose every request fails: used when the proxy asked for cannot
/// be set up, so traffic never leaves directly.
fn blocked() -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .dns_resolver(Arc::new(Refuse))
        .connect_timeout(Duration::from_secs(1));
    if let Ok(proxy) = reqwest::Proxy::all("http://blocked.invalid:9") {
        builder = builder.proxy(proxy);
    }
    crate::tls::apply(builder, crate::tls::current())
        .build()
        .unwrap_or_default()
}

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("lumtub-http")
        .enable_all()
        .build()
        .expect("HTTP runtime")
});
pub fn runtime() -> &'static Runtime {
    &RUNTIME
}

/// The body of [response], or None when it fails or passes
/// [lumtub_ffi::MAX_BODY].
pub async fn read_capped(response: reqwest::Response) -> Option<Vec<u8>> {
    read_capped_to(response, lumtub_ffi::MAX_BODY).await
}

/// [read_capped] as text.
pub async fn read_text(response: reqwest::Response) -> Option<String> {
    let body = read_capped(response).await?;
    Some(String::from_utf8_lossy(&body).into_owned())
}

/// [read_capped] with a limit of its own, for an answer known to be small.
pub async fn read_capped_to(mut response: reqwest::Response, most: usize) -> Option<Vec<u8>> {
    if response.content_length().is_some_and(|n| n > most as u64) {
        return None;
    }
    let mut body = Vec::new();
    while let Some(piece) = response.chunk().await.ok()? {
        if piece.len() > most - body.len() {
            return None;
        }
        body.extend_from_slice(&piece);
    }
    Some(body)
}

/// The client every request goes through, on the app's proxy and DNS.
/// Public for Rust hosts that link the core directly (the NSH shell in
/// `nsh-shell/ext`), so their requests keep the same TLS, proxy and DNS
/// rules as the app's.
pub fn client() -> reqwest::Client {
    CLIENT.read().expect("lock poisoned by a panic").clone()
}

static CLIENT: LazyLock<RwLock<reqwest::Client>> = LazyLock::new(|| {
    RwLock::new(build(&Settings {
        proxy: None,
        system: true,
        dns: Default::default(),
        roots: Default::default(),
        quantum: Default::default(),
        restrict: Default::default(),
    }))
});
static RUNNING: LazyLock<Mutex<HashMap<i64, AbortHandle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// How much of a body may be posted to Dart and not yet taken by its reader.
pub(crate) const WINDOW: u64 = 1024 * 1024;

/// How long a body may wait for its reader before the request is dropped.
const UNREAD: Duration = Duration::from_secs(300);

/// How far Dart's reader has got with one body.
#[derive(Default)]
struct Flow {
    taken: AtomicU64,
    moved: Notify,
}

impl Flow {
    /// Waits until no more than [WINDOW] of [posted] bytes are untaken.
    async fn room(&self, posted: u64) {
        loop {
            let moved = self.moved.notified();
            tokio::pin!(moved);
            moved.as_mut().enable();
            if posted.saturating_sub(self.taken.load(Ordering::Acquire)) <= WINDOW {
                return;
            }
            moved.await;
        }
    }
}

static FLOWS: LazyLock<Mutex<HashMap<i64, Arc<Flow>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Deserialize)]
struct Request {
    method: String,
    url: String,
    #[serde(default)]
    headers: Vec<(String, String)>,
}

/// Reads already waiting are joined into pieces of up to this size, so a
/// big download is not one message per network read.
const PIECE: usize = 64 * 1024;

async fn run(id: i64, port: i64, request: Request, body: Vec<u8>, flow: Arc<Flow>) {
    let client = CLIENT.read().expect("lock poisoned by a panic").clone();
    let method =
        reqwest::Method::from_bytes(request.method.as_bytes()).unwrap_or(reqwest::Method::GET);
    let mut builder = client.request(method, &request.url);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    if !body.is_empty() {
        builder = builder.body(body);
    }
    let mut response = match builder.send().await {
        Ok(r) => r,
        Err(e) => {
            post(
                port,
                vec![Item::Int(id), Item::Int(3), Item::Text(describe(&e))],
            );
            return;
        }
    };
    let headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect();
    let length = response
        .content_length()
        .map_or(Item::Null, |n| Item::Int(n as i64));
    let head = vec![
        Item::Int(id),
        Item::Int(0),
        Item::Int(response.status().as_u16() as i64),
        Item::Text(serde_json::to_string(&headers).unwrap_or_default()),
        length,
        Item::Text(response.url().to_string()),
    ];
    if !post(port, head) {
        return;
    }
    // What has arrived goes on at once, so a slow stream is not held back;
    // reads already waiting are joined first, up to [PIECE].
    let mut ended = false;
    let mut posted = 0u64;
    while !ended {
        // A body nobody reads any more is let go after a while, so its
        // connection does not stay held.
        if tokio::time::timeout(UNREAD, flow.room(posted))
            .await
            .is_err()
        {
            post(
                port,
                vec![
                    Item::Int(id),
                    Item::Int(3),
                    Item::Text("the body was not read for 5 minutes".into()),
                ],
            );
            return;
        }
        let mut piece = match response.chunk().await {
            Ok(Some(bytes)) => bytes.to_vec(),
            Ok(None) => break,
            Err(e) => {
                post(
                    port,
                    vec![Item::Int(id), Item::Int(3), Item::Text(describe(&e))],
                );
                return;
            }
        };
        while piece.len() < PIECE {
            match tokio::time::timeout(Duration::ZERO, response.chunk()).await {
                Ok(Ok(Some(bytes))) => piece.extend_from_slice(&bytes),
                Ok(Ok(None)) => {
                    ended = true;
                    break;
                }
                Ok(Err(e)) => {
                    post(
                        port,
                        vec![Item::Int(id), Item::Int(3), Item::Text(describe(&e))],
                    );
                    return;
                }
                Err(_) => break,
            }
        }
        posted += piece.len() as u64;
        if !post(port, vec![Item::Int(id), Item::Int(1), Item::Bytes(piece)]) {
            return;
        }
    }
    post(port, vec![Item::Int(id), Item::Int(2)]);
}

fn describe(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else if error.is_redirect() {
        "redirect stopped"
    } else {
        "request failed"
    };
    let mut detail = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        detail = format!("{detail}: {inner}");
        source = inner.source();
    }
    format!("{kind} ({detail})")
}

/// Takes Dart's `NativeApi.postCObject`, which every answer goes through.
///
/// # Safety
/// [post] must be the VM's `Dart_PostCObject`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_http_init(post: PostCObject) {
    *POST.write().expect("lock poisoned by a panic") = Some(post);
}

/// Sets the proxy and encrypted DNS from JSON `{"proxy": "socks5://…" | null,
/// "system": bool, "dns": {"url", "bootstrap"}, "roots": "system" |
/// "mozilla" | "google", "quantum": "prefer" | "off" | "require",
/// "restrict": "off" | "core" | "extended"}`;
/// connections already open finish on the old route.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_http_configure(json: *const u8, length: usize) {
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    let Ok(settings) = serde_json::from_str::<Settings>(unsafe { text(json, length) }) else {
        eprintln!("lumtub: the network settings could not be read; requests will fail");
        *CLIENT.write().expect("lock poisoned by a panic") = blocked();
        return;
    };
    crate::tls::set(settings.tls());
    crate::dns::set(settings.dns.clone());
    *CLIENT.write().expect("lock poisoned by a panic") = build(&settings);
    *LAST.write().expect("lock poisoned by a panic") = Some(settings);
    // Started with the first settings, so it watches from app start.
    crate::netwatch::generation();
}

/// The proxy the app's settings send traffic through, when one is set.
pub fn proxy_address() -> Option<String> {
    LAST.read()
        .expect("lock poisoned by a panic")
        .as_ref()
        .and_then(|settings| settings.proxy.clone())
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
}

/// The settings [CLIENT] was last built from.
static LAST: LazyLock<RwLock<Option<Settings>>> = LazyLock::new(|| RwLock::new(None));

/// Called by [crate::netwatch] on a new network: [CLIENT] is built again,
/// so its pool keeps no connection from the old route and a system proxy
/// the new network brought is read.
pub(crate) fn network_changed() {
    let last = LAST.read().expect("lock poisoned by a panic").clone();
    if let Some(settings) = last {
        *CLIENT.write().expect("lock poisoned by a panic") = build(&settings);
    }
}

/// Starts request [id], described by JSON `{"method", "url", "headers": [[name, value], …]}`
/// with [body], answering on [port]. Returns false when it cannot start.
///
/// # Safety
/// [json] and [body] must point to their lengths of bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_http_send(
    id: i64,
    port: i64,
    json: *const u8,
    length: usize,
    body: *const u8,
    body_length: usize,
) -> bool {
    let body = if body.is_null() || body_length == 0 {
        Vec::new()
    } else {
        // SAFETY: `body` is non-null and the caller passes it pointing at `body_length` readable
        // bytes, per this function's `# Safety`.
        unsafe { std::slice::from_raw_parts(body, body_length) }.to_vec()
    };
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    start(id, port, unsafe { text(json, length) }, body)
}

/// A body buffer of [length] bytes for [lumtub_http_send_owned], so a large
/// request body is written once, straight into the core's memory.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_http_body(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()) as *mut u8
}

/// Frees a buffer from [lumtub_http_body] that was never sent.
///
/// # Safety
/// [body] and [length] must be what [lumtub_http_body] gave and took.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_http_body_free(body: *mut u8, length: usize) {
    if !body.is_null() {
        // SAFETY: `body` is non-null and, with `length`, is the allocation `lumtub_http_body` gave;
        // the caller frees it only once.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(body, length)) });
    }
}

/// As [lumtub_http_send], with a [body] from [lumtub_http_body] that the
/// core now owns, whether or not the request starts.
///
/// # Safety
/// [json] must point to [length] bytes; [body] and [body_length] must be
/// what [lumtub_http_body] gave and took, and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_http_send_owned(
    id: i64,
    port: i64,
    json: *const u8,
    length: usize,
    body: *mut u8,
    body_length: usize,
) -> bool {
    let body = if body.is_null() {
        Vec::new()
    } else {
        // SAFETY: `body` is non-null and, with `body_length`, is the allocation `lumtub_http_body`
        // gave; the caller does not use it again.
        unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(body, body_length)) }.into_vec()
    };
    // SAFETY: The caller passes `json` pointing at `length` readable bytes, per this function's `#
    // Safety`.
    start(id, port, unsafe { text(json, length) }, body)
}

fn start(id: i64, port: i64, json: &str, body: Vec<u8>) -> bool {
    if POST.read().map(|p| p.is_none()).unwrap_or(true) {
        return false;
    }
    let Ok(request) = serde_json::from_str::<Request>(json) else {
        return false;
    };
    let flow = Arc::new(Flow::default());
    FLOWS
        .lock()
        .expect("lock poisoned by a panic")
        .insert(id, flow.clone());
    let task = RUNTIME.spawn(async move {
        run(id, port, request, body, flow).await;
        RUNNING
            .lock()
            .expect("lock poisoned by a panic")
            .remove(&id);
        FLOWS.lock().expect("lock poisoned by a panic").remove(&id);
    });
    let mut running = RUNNING.lock().expect("lock poisoned by a panic");
    if !task.is_finished() {
        running.insert(id, task.abort_handle());
    }
    true
}

/// Stops request [id], such as when Dart stops reading its body.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_http_cancel(id: i64) {
    if let Some(task) = RUNNING
        .lock()
        .expect("lock poisoned by a panic")
        .remove(&id)
    {
        task.abort();
    }
    FLOWS.lock().expect("lock poisoned by a panic").remove(&id);
}

/// Dart's reader has taken [bytes] more of request [id]'s body.
#[unsafe(no_mangle)]
pub extern "C" fn lumtub_http_take(id: i64, bytes: i64) {
    let flow = FLOWS
        .lock()
        .expect("lock poisoned by a panic")
        .get(&id)
        .cloned();
    if let Some(flow) = flow {
        flow.taken.fetch_add(bytes.max(0) as u64, Ordering::Release);
        flow.moved.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_waits_for_its_reader() {
        runtime().block_on(async {
            let flow = Arc::new(Flow::default());
            // Within the window there is room at once.
            tokio::time::timeout(Duration::from_millis(50), flow.room(WINDOW))
                .await
                .unwrap();
            // Beyond it, only once the reader has taken enough.
            let waiting = tokio::spawn({
                let flow = flow.clone();
                async move { flow.room(WINDOW + 10).await }
            });
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert!(!waiting.is_finished());
            flow.taken.fetch_add(5, Ordering::Release);
            flow.moved.notify_waiters();
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert!(
                !waiting.is_finished(),
                "5 of the 10 bytes over are not enough"
            );
            flow.taken.fetch_add(5, Ordering::Release);
            flow.moved.notify_waiters();
            tokio::time::timeout(Duration::from_secs(1), waiting)
                .await
                .unwrap()
                .unwrap();
        });
    }

    #[test]
    fn cobject_layout_matches_dart() {
        // type (4) + padding (4) + the 40-byte union, as on every 64-bit target.
        assert_eq!(std::mem::size_of::<CObject>(), 48);
        assert_eq!(std::mem::align_of::<CObject>(), 8);
    }

    #[test]
    fn settings_read_proxy_and_system() {
        let s: Settings =
            serde_json::from_str(r#"{"proxy":"socks5://127.0.0.1:1080","system":false}"#).unwrap();
        assert_eq!(s.proxy.as_deref(), Some("socks5://127.0.0.1:1080"));
        let _ = build(&s);
        for proxy in [
            "socks5h://u:p@127.0.0.1:1080",
            "socks4a://127.0.0.1:1080",
            "http://127.0.0.1:8080",
        ] {
            assert!(reqwest::Proxy::all(proxy).is_ok(), "{proxy}");
        }
        let d: Settings = serde_json::from_str("{}").unwrap();
        assert!(d.proxy.is_none() && !d.system);
    }

    #[test]
    fn a_bad_proxy_fails_closed() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let bad = Settings {
            proxy: Some("not a proxy address".into()),
            ..Default::default()
        };
        let client = build(&bad);
        let result = runtime().block_on(client.get(&url).send());
        assert!(result.is_err());
        assert!(listener.accept().is_err(), "the request went direct");
    }

    #[test]
    fn a_blocked_client_never_connects() {
        assert!(serde_json::from_str::<Settings>("{not json").is_err());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let result = runtime().block_on(blocked().get(&url).send());
        assert!(result.is_err());
        assert!(listener.accept().is_err(), "the request went direct");
    }
}
