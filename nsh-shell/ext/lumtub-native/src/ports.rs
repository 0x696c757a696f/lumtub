//! Where the core's answers arrive. The core (`lumtub_net::http::post`) knows
//! one function to hand a message to, for the whole app: it is set here and
//! nowhere else, and hands each message to the port it is for. The cookie
//! sign-in (`web_session.rs`) and, on iOS, the runs of yt-dlp
//! (`ios_python.rs`) both wait on ports.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, Once};

use lumtub_net::http::CObject;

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

/// Takes a port's messages, on whatever thread the core posts from; false
/// when it takes no more, which closes the port.
type Taker = Box<dyn FnMut(Vec<Item>) -> bool + Send>;

static PORTS: LazyLock<Mutex<HashMap<i64, Taker>>> = LazyLock::new(Mutex::default);
static NEXT_PORT: AtomicI64 = AtomicI64::new(1);
static INSTALLED: Once = Once::new();

fn ports() -> MutexGuard<'static, HashMap<i64, Taker>> {
    PORTS.lock().expect("lock poisoned by a panic")
}

/// The core's `postCObject`: hands the message to the port's taker.
///
/// # Safety
/// Called by the core with a `Dart_CObject` array it keeps alive for the call.
unsafe extern "C" fn deliver(port: i64, message: *mut CObject) -> bool {
    // SAFETY: the core's `CObject` is `Dart_CObject`, which `Raw` mirrors.
    let items = unsafe { read(message.cast::<Raw>()) };
    let mut ports = ports();
    let Some(take) = ports.get_mut(&port) else {
        return false;
    };
    if !take(items) {
        ports.remove(&port);
    }
    true
}

/// A port the core posts to; closed when dropped.
pub(crate) struct Port(i64);

impl Port {
    /// A new port whose messages [take] gets.
    pub fn new(take: impl FnMut(Vec<Item>) -> bool + Send + 'static) -> Port {
        INSTALLED.call_once(|| {
            // SAFETY: `deliver` is a `postCObject` of the shape the core expects.
            unsafe { lumtub_net::http::lumtub_http_init(deliver) };
        });
        let id = NEXT_PORT.fetch_add(1, Ordering::Relaxed);
        ports().insert(id, Box::new(take));
        Port(id)
    }

    pub fn id(&self) -> i64 {
        self.0
    }

    /// Takes no more: what the core posts from now on is refused.
    pub fn close(&self) {
        let closed = ports().remove(&self.0);
        // What it holds goes after the lock.
        drop(closed);
    }

    /// Whether messages are still taken.
    #[cfg(any(target_os = "ios", all(test, target_os = "linux")))]
    pub fn open(&self) -> bool {
        ports().contains_key(&self.0)
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    use lumtub_net::http::{self, post};

    #[test]
    fn a_message_posted_through_the_core_reaches_its_port() {
        let (send, got) = channel();
        let port = Port::new(move |items| send.send(items).is_ok());
        let message = || {
            vec![
                http::Item::Int(7),
                http::Item::Text("a".into()),
                http::Item::Bytes(vec![1, 2]),
                http::Item::Null,
            ]
        };
        assert!(post(port.id(), message()));
        assert_eq!(
            got.try_recv().expect("delivered"),
            [
                Item::Int(7),
                Item::Text("a".into()),
                Item::Bytes(vec![1, 2]),
                Item::Null
            ]
        );
        let id = port.id();
        drop(port);
        assert!(!post(id, message()));
    }

    /// What a yt-dlp run on iOS and a signed-in request do at once.
    #[test]
    fn ports_opened_later_leave_the_earlier_ones_their_answers() {
        let (send, first) = channel();
        let early = Port::new(move |items| send.send(items).is_ok());
        let (send, second) = channel();
        let late = Port::new(move |items| {
            let _ = send.send(items);
            false
        });
        assert!(post(late.id(), vec![http::Item::Int(2)]));
        assert!(post(early.id(), vec![http::Item::Int(1)]));
        assert_eq!(first.try_recv().expect("delivered"), [Item::Int(1)]);
        assert_eq!(second.try_recv().expect("delivered"), [Item::Int(2)]);
        // It took one message and closed itself.
        assert!(!post(late.id(), vec![http::Item::Int(3)]));
    }
}
