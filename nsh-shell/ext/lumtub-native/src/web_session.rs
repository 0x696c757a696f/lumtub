//! The cookie sign-in (lib/youtube_web_sign_in.dart): the core's
//! `lumtub_web_*` functions (native/lumtub_core/src/web_account.rs), called
//! as the Flutter app calls them. They keep the cookies sealed in
//! `<data>/youtube-cookies.bin`, open them when a request needs them and
//! answer on a Dart port; here each port is a channel, and the VM's
//! `postCObject` that the core posts through is a function that hands the
//! message to the call waiting for it. Nothing here sees a cookie.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, Once};

use lumtub_core::http::CObject;
use lumtub_core::web_account as core;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// One element of a message the core posts.
#[derive(Debug, PartialEq)]
pub(crate) enum Item {
    Int(i64),
    Text(String),
    Bytes(Vec<u8>),
    Null,
}

// `Dart_CObject` of dart_native_api.h, as the core builds it.
const K_INT64: i32 = 3;
const K_STRING: i32 = 5;
const K_ARRAY: i32 = 6;
const K_TYPED_DATA: i32 = 7;
const K_UINT8: i32 = 2;
/// The most elements one message is read to have.
const MAX_ITEMS: isize = 16;

#[repr(C)]
struct Raw {
    kind: i32,
    value: RawValue,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawArray {
    length: isize,
    values: *mut *mut Raw,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawBytes {
    kind: i32,
    length: isize,
    values: *const u8,
}

#[repr(C)]
union RawValue {
    as_int64: i64,
    as_string: *const c_char,
    as_array: RawArray,
    as_typed_data: RawBytes,
    _size: [u64; 5],
}

/// The elements of the array message [message].
///
/// # Safety
/// [message] must be a `Dart_CObject` the core built: an array whose
/// elements are integers, strings, uint8 data or null, alive for the call.
unsafe fn read(message: *mut Raw) -> Vec<Item> {
    // SAFETY: `message` is a live array object, per this function's `# Safety`.
    let (kind, array) = unsafe { ((*message).kind, (*message).value.as_array) };
    if kind != K_ARRAY || array.length > MAX_ITEMS || array.length < 0 {
        return Vec::new();
    }
    (0..array.length as usize)
        .map(|i| {
            // SAFETY: the array holds `length` pointers to live elements.
            let element = unsafe { &**array.values.add(i) };
            // SAFETY: each arm reads the union member its `kind` names.
            unsafe {
                match element.kind {
                    K_INT64 => Item::Int(element.value.as_int64),
                    K_STRING if !element.value.as_string.is_null() => Item::Text(
                        CStr::from_ptr(element.value.as_string)
                            .to_string_lossy()
                            .into_owned(),
                    ),
                    K_TYPED_DATA if element.value.as_typed_data.kind == K_UINT8 => {
                        let data = element.value.as_typed_data;
                        Item::Bytes(if data.values.is_null() || data.length <= 0 {
                            Vec::new()
                        } else {
                            std::slice::from_raw_parts(data.values, data.length as usize).to_vec()
                        })
                    }
                    _ => Item::Null,
                }
            }
        })
        .collect()
}

type Ports = HashMap<i64, UnboundedSender<Vec<Item>>>;

static PORTS: LazyLock<Mutex<Ports>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_PORT: AtomicI64 = AtomicI64::new(1);
static INSTALLED: Once = Once::new();

/// The core's `postCObject`: hands the message to the port's channel.
///
/// # Safety
/// Called by the core with a `Dart_CObject` array it keeps alive for the call.
unsafe extern "C" fn deliver(port: i64, message: *mut CObject) -> bool {
    // SAFETY: the core's `CObject` is `Dart_CObject`, which `Raw` mirrors.
    let items = unsafe { read(message.cast::<Raw>()) };
    PORTS
        .lock()
        .expect("lock poisoned by a panic")
        .get(&port)
        .is_some_and(|channel| channel.send(items).is_ok())
}

/// A port answers wait on; closed when dropped.
pub(crate) struct Port {
    id: i64,
    answers: UnboundedReceiver<Vec<Item>>,
}

impl Port {
    fn new() -> Port {
        INSTALLED.call_once(|| {
            // SAFETY: `deliver` is a `postCObject` of the shape the core expects.
            unsafe { lumtub_core::http::lumtub_http_init(deliver) };
        });
        let id = NEXT_PORT.fetch_add(1, Ordering::Relaxed);
        let (sender, answers) = unbounded_channel();
        PORTS
            .lock()
            .expect("lock poisoned by a panic")
            .insert(id, sender);
        Port { id, answers }
    }

    /// The next message; none once the call is over.
    pub async fn next(&mut self) -> Option<Vec<Item>> {
        self.answers.recv().await
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        PORTS
            .lock()
            .expect("lock poisoned by a panic")
            .remove(&self.id);
    }
}

/// A core function that answers on a port.
type Call = unsafe extern "C" fn(i64, *const u8, usize) -> bool;

/// Starts [call] with [request]; none when the core did not take it.
fn start(call: Call, request: &Value) -> Option<Port> {
    let port = Port::new();
    let text = request.to_string();
    // SAFETY: the pointer and length are those of `text`, which lives through the call.
    unsafe { call(port.id, text.as_ptr(), text.len()) }.then_some(port)
}

/// The JSON text a core function returned, which it hands over to free.
pub(crate) fn taken(text: *mut c_char) -> Value {
    if text.is_null() {
        return Value::Null;
    }
    // SAFETY: the core returns a NUL-terminated string it allocated for us to free.
    let value = serde_json::from_str(&unsafe { CStr::from_ptr(text) }.to_string_lossy());
    // SAFETY: `text` came from the core and is freed once.
    unsafe { lumtub_core::taste::lumtub_string_free(text) };
    value.unwrap_or_default()
}

/// What the sign-in keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Status {
    pub signed_in: bool,
    /// What keeps the cookies shut: `presence`, `hardware`, `keyring`,
    /// `account` or `file`; empty when signed out.
    pub guard: String,
    /// Opened since the app started: the system no longer asks.
    pub unlocked: bool,
    /// The brand channel requests act as; none for the Google account's own.
    pub page_id: Option<String>,
}

impl Status {
    fn of(value: &Value) -> Status {
        Status {
            signed_in: value["signedIn"].as_bool() == Some(true),
            guard: value["guard"].as_str().unwrap_or_default().to_owned(),
            unlocked: value["unlocked"].as_bool() == Some(true),
            page_id: value["pageId"].as_str().map(str::to_owned),
        }
    }
}

/// Opens the sign-in kept in [folder] without asking anything; [reason] is
/// what the Windows Hello prompt says.
pub(crate) fn open(folder: &Path, reason: &str) -> Status {
    let request = json!({"folder": folder.to_string_lossy(), "reason": reason}).to_string();
    // SAFETY: the pointer and length are those of `request`.
    Status::of(&taken(unsafe {
        core::lumtub_web_open(request.as_ptr(), request.len())
    }))
}

pub(crate) fn status() -> Status {
    Status::of(&taken(core::lumtub_web_status()))
}

/// Forgets the cookies and deletes their file.
pub(crate) fn sign_out() {
    core::lumtub_web_sign_out();
}

/// Closes the browser window of a sign-in that is waiting.
pub(crate) fn cancel() {
    core::lumtub_web_browser_cancel();
}

/// Acts as the brand channel [page_id], or as the account's own when none.
pub(crate) fn set_channel(page_id: Option<&str>) -> Status {
    let request = json!({"pageId": page_id}).to_string();
    // SAFETY: the pointer and length are those of `request`.
    Status::of(&taken(unsafe {
        core::lumtub_web_set_channel(request.as_ptr(), request.len())
    }))
}

/// How a sign-in call goes on.
#[derive(Debug, PartialEq)]
pub(crate) enum Event {
    /// The browser window is up: its name.
    Browser(String),
    /// The window was closed and the cookies are being read.
    Reading,
    Done,
    /// The user closed the browser window, or the system's prompt.
    Closed,
    /// Why it failed: the core's code.
    Failed(String),
}

/// What a message of a sign-in call says.
fn event(items: &[Item]) -> Option<Event> {
    Some(match items.first()? {
        Item::Int(1) => Event::Browser(match items.get(1) {
            Some(Item::Text(name)) => name.clone(),
            _ => String::new(),
        }),
        Item::Int(2) => Event::Reading,
        Item::Int(0) => Event::Done,
        Item::Int(-4) => Event::Closed,
        Item::Int(-1) => Event::Failed("not signed in".to_owned()),
        Item::Int(-2) => Event::Failed(match items.get(1) {
            Some(Item::Text(why)) => why.clone(),
            _ => String::new(),
        }),
        _ => return None,
    })
}

/// Runs a sign-in [call] (`lumtub_web_browser_sign_in`, `_import`, `_reseal`)
/// with [request], telling [on] each step until it ends.
async fn sign_in(call: Call, request: Value, mut on: impl FnMut(Event)) {
    let Some(mut port) = start(call, &request) else {
        return on(Event::Failed("did not start".to_owned()));
    };
    while let Some(items) = port.next().await {
        let Some(step) = event(&items) else { continue };
        let over = !matches!(step, Event::Browser(_) | Event::Reading);
        on(step);
        if over {
            return;
        }
    }
}

/// Signs in with a browser window of its own; [hello] keeps the cookies behind Windows Hello.
pub(crate) async fn browser_sign_in(hello: bool, on: impl FnMut(Event)) {
    sign_in(
        core::lumtub_web_browser_sign_in,
        json!({"hello": hello}),
        on,
    )
    .await;
}

/// Keeps the cookies of the cookies.txt at [path]; wipes and deletes the file after when [delete].
pub(crate) async fn import(path: &str, hello: bool, delete: bool, on: impl FnMut(Event)) {
    let request = json!({"path": path, "hello": hello, "delete": delete});
    sign_in(core::lumtub_web_import, request, on).await;
}

/// Seals the kept sign-in again behind Windows Hello, or without it.
pub(crate) async fn reseal(hello: bool, on: impl FnMut(Event)) {
    sign_in(core::lumtub_web_reseal, json!({"hello": hello}), on).await;
}

/// YouTube's answer to a signed-in request.
pub(crate) struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
}

/// Why a signed request was not answered.
#[derive(Debug, PartialEq)]
pub(crate) enum Unsent {
    /// No sign-in.
    SignedOut,
    /// The user closed the system's prompt to open the cookies.
    Declined,
    /// The request failed; the reason, without addresses or cookies.
    Broken(String),
}

/// [body] posted to `youtubei/v1/[endpoint]` as the signed-in website.
/// [hl] is the language the answer is written in. [ask] is for something
/// the user did: the system's prompt to open the cookies comes up again
/// even after it was closed. The core allows only the endpoints the
/// Flutter app uses.
pub(crate) async fn post(
    endpoint: &str,
    body: Value,
    hl: &str,
    ask: bool,
) -> Result<Answer, Unsent> {
    let request = json!({
        "endpoint": endpoint,
        "body": body,
        "hl": hl,
        "language": "en",
        "clientVersion": crate::search::CLIENT_VERSION,
        "ask": ask,
    });
    let mut port = start(core::lumtub_web_innertube, &request)
        .ok_or_else(|| Unsent::Broken("the request was not taken".to_owned()))?;
    let items = port.next().await.unwrap_or_default();
    match items.as_slice() {
        [Item::Int(-1), ..] => Err(Unsent::SignedOut),
        [Item::Int(-4), ..] => Err(Unsent::Declined),
        [Item::Int(-3), Item::Text(why), ..] => Err(Unsent::Broken(why.clone())),
        [Item::Int(status), Item::Bytes(body)] => Ok(Answer {
            status: u16::try_from(*status).unwrap_or(0),
            body: body.clone(),
        }),
        _ => Err(Unsent::Broken("no answer".to_owned())),
    }
}

/// Writes the signed-in cookies to [path] for one yt-dlp run; false when
/// signed out or the user closed the system's prompt. [wipe] it after.
pub(crate) async fn write_cookies(path: &Path) -> bool {
    let request = json!({"path": path.to_string_lossy(), "ask": true});
    let Some(mut port) = start(core::lumtub_web_cookies_file, &request) else {
        return false;
    };
    matches!(port.next().await.as_deref(), Some([Item::Int(0), ..]))
}

/// Wipes and deletes a file [write_cookies] wrote.
pub(crate) fn wipe_cookies(path: &Path) {
    let text = path.to_string_lossy();
    // SAFETY: the pointer and length are those of `text`.
    unsafe { core::lumtub_web_wipe_cookies(text.as_ptr(), text.len()) };
}

/// The channels of the account in an `account/accounts_list` answer.
pub(crate) fn channels(answer: &Value) -> Vec<core::Channel> {
    core::channels(answer, status().page_id.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_is_read_from_the_cores_json() {
        let value =
            json!({"signedIn": true, "guard": "keyring", "unlocked": false, "pageId": "p1"});
        assert_eq!(
            Status::of(&value),
            Status {
                signed_in: true,
                guard: "keyring".into(),
                unlocked: false,
                page_id: Some("p1".into())
            }
        );
        assert_eq!(Status::of(&Value::Null), Status::default());
    }

    #[test]
    fn the_steps_of_a_sign_in_are_read() {
        assert_eq!(
            event(&[Item::Int(1), Item::Text("Edge".into())]),
            Some(Event::Browser("Edge".into()))
        );
        assert_eq!(event(&[Item::Int(2)]), Some(Event::Reading));
        assert_eq!(
            event(&[Item::Int(0), Item::Int(9), Item::Text("keyring".into())]),
            Some(Event::Done)
        );
        assert_eq!(event(&[Item::Int(-4)]), Some(Event::Closed));
        assert_eq!(
            event(&[Item::Int(-2), Item::Text("no browser".into())]),
            Some(Event::Failed("no browser".into()))
        );
        assert_eq!(event(&[]), None);
    }

    #[test]
    fn a_message_posted_through_the_core_reaches_its_port() {
        let mut port = Port::new();
        let id = port.id;
        let mut texts = [b"a\0".to_vec()];
        let mut first = Raw {
            kind: K_INT64,
            value: RawValue { as_int64: 7 },
        };
        let mut second = Raw {
            kind: K_STRING,
            value: RawValue {
                as_string: texts[0].as_mut_ptr().cast(),
            },
        };
        let mut bytes = Raw {
            kind: K_TYPED_DATA,
            value: RawValue {
                as_typed_data: RawBytes {
                    kind: K_UINT8,
                    length: 2,
                    values: [1u8, 2].as_ptr(),
                },
            },
        };
        let mut elements = [&mut first as *mut Raw, &mut second, &mut bytes];
        let mut message = Raw {
            kind: K_ARRAY,
            value: RawValue {
                as_array: RawArray {
                    length: 3,
                    values: elements.as_mut_ptr(),
                },
            },
        };
        // SAFETY: the message and what it points to live through the call.
        assert!(unsafe { deliver(id, (&mut message as *mut Raw).cast()) });
        let items = port.answers.try_recv().expect("delivered");
        assert_eq!(
            items,
            [
                Item::Int(7),
                Item::Text("a".into()),
                Item::Bytes(vec![1, 2])
            ]
        );
        drop(port);
        // SAFETY: as above; no port is waiting any more.
        assert!(!unsafe { deliver(id, (&mut message as *mut Raw).cast()) });
    }
}
