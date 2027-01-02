//! The output Linux plays on, by the notices of PulseAudio (which PipeWire
//! speaks too). Its library is opened when the first player asks, as libmpv
//! does: a system without it still starts.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::OnceLock;

use lumtub_player::sound_held::SoundOutput;

use super::Wake;

/// `PA_CONTEXT_NOAUTOSPAWN`: a sound server is not started for this.
const NO_AUTOSPAWN: c_int = 1;
const CONTEXT_READY: c_int = 4;
/// From here on the connection is over.
const CONTEXT_FAILED: c_int = 5;
/// `PA_SUBSCRIPTION_MASK_SINK | PA_SUBSCRIPTION_MASK_SERVER`.
const SINKS_AND_SERVER: c_int = 0x81;
/// `PA_OPERATION_RUNNING`.
const RUNNING: c_int = 0;
/// `PA_PORT_AVAILABLE_NO`.
const UNPLUGGED: c_int = 1;

#[repr(C)]
struct SampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

/// `pa_server_info` up to the field read.
#[repr(C)]
struct ServerInfo {
    user_name: *const c_char,
    host_name: *const c_char,
    server_version: *const c_char,
    server_name: *const c_char,
    sample_spec: SampleSpec,
    default_sink_name: *const c_char,
}

/// `pa_channel_map` and `pa_cvolume` have the same shape.
#[repr(C)]
struct PerChannel {
    channels: u8,
    values: [u32; 32],
}

/// `pa_sink_port_info` up to the field read.
#[repr(C)]
struct Port {
    name: *const c_char,
    description: *const c_char,
    priority: u32,
    available: c_int,
}

/// `pa_sink_info` up to the field read.
#[repr(C)]
struct SinkInfo {
    name: *const c_char,
    index: u32,
    description: *const c_char,
    sample_spec: SampleSpec,
    channel_map: PerChannel,
    owner_module: u32,
    volume: PerChannel,
    mute: c_int,
    monitor_source: u32,
    monitor_source_name: *const c_char,
    latency: u64,
    driver: *const c_char,
    flags: c_int,
    proplist: *const c_void,
    configured_latency: u64,
    base_volume: u32,
    state: c_int,
    n_volume_steps: u32,
    card: u32,
    n_ports: u32,
    ports: *const *const Port,
    active_port: *const Port,
}

type StateCallback = unsafe extern "C" fn(*mut c_void, *mut c_void);
type EventCallback = unsafe extern "C" fn(*mut c_void, c_int, u32, *mut c_void);
type ServerCallback = unsafe extern "C" fn(*mut c_void, *const ServerInfo, *mut c_void);
type SinkCallback = unsafe extern "C" fn(*mut c_void, *const SinkInfo, c_int, *mut c_void);

macro_rules! pulse {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// The functions used of libpulse; each is named `pa_` and its
        /// field.
        struct Pulse {
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        impl Pulse {
            fn open() -> Option<Pulse> {
                // SAFETY: a plain load by name; the library stays loaded.
                let library = unsafe {
                    libc::dlopen(c"libpulse.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)
                };
                if library.is_null() {
                    return None;
                }
                Some(Pulse {
                    $($name: {
                        let name = concat!("pa_", stringify!($name), "\0");
                        // SAFETY: a name that ends with a zero byte.
                        let symbol = unsafe { libc::dlsym(library, name.as_ptr().cast()) };
                        if symbol.is_null() {
                            return None;
                        }
                        // SAFETY: the signature in libpulse's headers, kept
                        // since PulseAudio 0.9.
                        unsafe {
                            std::mem::transmute::<
                                *mut c_void,
                                unsafe extern "C" fn($($arg),*) $(-> $ret)?,
                            >(symbol)
                        }
                    },)*
                })
            }
        }
    };
}

pulse! {
    threaded_mainloop_new: fn() -> *mut c_void;
    threaded_mainloop_free: fn(*mut c_void);
    threaded_mainloop_start: fn(*mut c_void) -> c_int;
    threaded_mainloop_stop: fn(*mut c_void);
    threaded_mainloop_lock: fn(*mut c_void);
    threaded_mainloop_unlock: fn(*mut c_void);
    threaded_mainloop_wait: fn(*mut c_void);
    threaded_mainloop_signal: fn(*mut c_void, c_int);
    threaded_mainloop_get_api: fn(*mut c_void) -> *mut c_void;
    context_new: fn(*mut c_void, *const c_char) -> *mut c_void;
    context_unref: fn(*mut c_void);
    context_connect: fn(*mut c_void, *const c_char, c_int, *const c_void) -> c_int;
    context_disconnect: fn(*mut c_void);
    context_get_state: fn(*mut c_void) -> c_int;
    context_set_state_callback: fn(*mut c_void, Option<StateCallback>, *mut c_void);
    context_set_subscribe_callback: fn(*mut c_void, Option<EventCallback>, *mut c_void);
    context_subscribe: fn(*mut c_void, c_int, *const c_void, *mut c_void) -> *mut c_void;
    context_get_server_info: fn(*mut c_void, ServerCallback, *mut c_void) -> *mut c_void;
    context_get_sink_info_by_name:
        fn(*mut c_void, *const c_char, SinkCallback, *mut c_void) -> *mut c_void;
    operation_get_state: fn(*mut c_void) -> c_int;
    operation_unref: fn(*mut c_void);
}

fn pulse() -> Option<&'static Pulse> {
    static PULSE: OnceLock<Option<Pulse>> = OnceLock::new();
    PULSE.get_or_init(Pulse::open).as_ref()
}

/// What the callbacks, which run on the library's thread, read.
struct Heard {
    pulse: &'static Pulse,
    mainloop: *mut c_void,
    wake: Wake,
}

/// An answer being waited for.
struct Asked<T> {
    heard: *const Heard,
    answer: Option<T>,
}

pub(super) struct System {
    heard: Box<Heard>,
    context: *mut c_void,
}

impl System {
    pub(super) fn new(wake: Wake) -> Option<System> {
        let pulse = pulse()?;
        // SAFETY: libpulse's documented start: a loop, a context on it, and
        // the loop's thread. `System` takes them down in the same order.
        unsafe {
            let mainloop = (pulse.threaded_mainloop_new)();
            if mainloop.is_null() {
                return None;
            }
            let api = (pulse.threaded_mainloop_get_api)(mainloop);
            let context = (pulse.context_new)(api, c"Lumtub".as_ptr());
            if context.is_null() {
                (pulse.threaded_mainloop_free)(mainloop);
                return None;
            }
            let system = System {
                heard: Box::new(Heard {
                    pulse,
                    mainloop,
                    wake,
                }),
                context,
            };
            let data = system.data();
            (pulse.context_set_state_callback)(context, Some(state_changed), data);
            (pulse.context_set_subscribe_callback)(context, Some(told), data);
            if (pulse.context_connect)(context, std::ptr::null(), NO_AUTOSPAWN, std::ptr::null())
                < 0
                || (pulse.threaded_mainloop_start)(mainloop) < 0
            {
                return None;
            }
            let lock = system.lock();
            loop {
                match (pulse.context_get_state)(context) {
                    CONTEXT_READY => break,
                    state if state >= CONTEXT_FAILED => return None,
                    _ => (pulse.threaded_mainloop_wait)(mainloop),
                }
            }
            let asked = (pulse.context_subscribe)(
                context,
                SINKS_AND_SERVER,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if asked.is_null() {
                return None;
            }
            (pulse.operation_unref)(asked);
            drop(lock);
            Some(system)
        }
    }

    fn data(&self) -> *mut c_void {
        std::ptr::from_ref::<Heard>(&self.heard).cast_mut().cast()
    }

    fn lock(&self) -> Lock {
        // SAFETY: the loop lives as long as the system; the lock is let go
        // as it is dropped.
        unsafe { (self.heard.pulse.threaded_mainloop_lock)(self.heard.mainloop) };
        Lock {
            pulse: self.heard.pulse,
            mainloop: self.heard.mainloop,
        }
    }

    /// Asks the server by [ask], given the data of its callback, and waits
    /// for the answer: it is on this computer, and a broken connection ends
    /// the wait.
    fn ask<T>(&self, ask: impl FnOnce(*mut c_void) -> *mut c_void) -> Option<T> {
        let pulse = self.heard.pulse;
        let asked = Box::into_raw(Box::new(Asked {
            heard: &raw const *self.heard,
            answer: None,
        }));
        let _lock = self.lock();
        let operation = ask(asked.cast());
        // SAFETY: the loop is locked, and the operation is this one's until
        // it is given back; a broken connection cancels it. After that the
        // callback, the only other user of `asked`, runs no more.
        unsafe {
            if !operation.is_null() {
                while (pulse.operation_get_state)(operation) == RUNNING {
                    (pulse.threaded_mainloop_wait)(self.heard.mainloop);
                }
                (pulse.operation_unref)(operation);
            }
            Box::from_raw(asked).answer
        }
    }

    fn sink(&self, name: &CStr) -> Option<Sink> {
        let pulse = self.heard.pulse;
        self.ask(|data| {
            // SAFETY: the name outlives the call, which copies it.
            unsafe {
                (pulse.context_get_sink_info_by_name)(
                    self.context,
                    name.as_ptr(),
                    sink_answered,
                    data,
                )
            }
        })
    }

    /// The output new sound goes to.
    pub(super) fn output(&mut self) -> Option<SoundOutput> {
        let pulse = self.heard.pulse;
        // SAFETY: the context is connected.
        let name: CString = self.ask(|data| unsafe {
            (pulse.context_get_server_info)(self.context, server_answered, data)
        })?;
        let sink = self.sink(&name)?;
        Some(SoundOutput {
            id: name.into_string().ok()?,
            headphones: sink.headphones,
        })
    }

    /// Whether output [id] can still play.
    pub(super) fn there(&mut self, id: &str) -> bool {
        CString::new(id)
            .ok()
            .and_then(|name| self.sink(&name))
            .is_some_and(|sink| sink.plugged)
    }
}

impl Drop for System {
    fn drop(&mut self) {
        let pulse = self.heard.pulse;
        // SAFETY: libpulse's documented end: once the thread has stopped,
        // no callback reads `heard` any more.
        unsafe {
            {
                let _lock = self.lock();
                (pulse.context_set_state_callback)(self.context, None, std::ptr::null_mut());
                (pulse.context_set_subscribe_callback)(self.context, None, std::ptr::null_mut());
                (pulse.context_disconnect)(self.context);
                (pulse.context_unref)(self.context);
            }
            (pulse.threaded_mainloop_stop)(self.heard.mainloop);
            (pulse.threaded_mainloop_free)(self.heard.mainloop);
        }
    }
}

/// The loop's lock, held until it is dropped.
struct Lock {
    pulse: &'static Pulse,
    mainloop: *mut c_void,
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: taken on this thread by `System::lock`.
        unsafe { (self.pulse.threaded_mainloop_unlock)(self.mainloop) };
    }
}

/// What is read of a sink.
struct Sink {
    /// It plays through a plug for headphones.
    headphones: bool,
    /// What it plays through is there.
    plugged: bool,
}

/// Whether a port is one for the ears, by PulseAudio's names of them
/// (`analog-output-headphones`, `[Out] Headphones`, `headset-output`).
fn for_ears(port: &str) -> bool {
    let port = port.to_ascii_lowercase();
    port.contains("headphone") || port.contains("headset")
}

/// # Safety
/// [data] is the `Heard` of a living [System].
unsafe extern "C" fn state_changed(_: *mut c_void, data: *mut c_void) {
    // SAFETY: as the caller says; the loop is locked in a callback.
    unsafe {
        let heard = &*data.cast::<Heard>();
        (heard.pulse.threaded_mainloop_signal)(heard.mainloop, 0);
    }
}

/// # Safety
/// As [state_changed].
unsafe extern "C" fn told(_: *mut c_void, _: c_int, _: u32, data: *mut c_void) {
    // SAFETY: as the caller says.
    unsafe { &*data.cast::<Heard>() }.wake.changed();
}

/// # Safety
/// [data] is the `Asked<CString>` of a waiting [System::ask].
unsafe extern "C" fn server_answered(_: *mut c_void, info: *const ServerInfo, data: *mut c_void) {
    // SAFETY: as the caller says; the server's answer lives for the call.
    unsafe {
        let asked = &mut *data.cast::<Asked<CString>>();
        if let Some(info) = info.as_ref()
            && !info.default_sink_name.is_null()
        {
            asked.answer = Some(CStr::from_ptr(info.default_sink_name).to_owned());
        }
        let heard = &*asked.heard;
        (heard.pulse.threaded_mainloop_signal)(heard.mainloop, 0);
    }
}

/// # Safety
/// [data] is the `Asked<Sink>` of a waiting [System::ask].
unsafe extern "C" fn sink_answered(
    _: *mut c_void,
    info: *const SinkInfo,
    _: c_int,
    data: *mut c_void,
) {
    // SAFETY: as the caller says; the server's answer lives for the call.
    unsafe {
        let asked = &mut *data.cast::<Asked<Sink>>();
        if let Some(info) = info.as_ref() {
            let port = info.active_port.as_ref();
            asked.answer = Some(Sink {
                headphones: port.is_some_and(|port| {
                    !port.name.is_null() && for_ears(&CStr::from_ptr(port.name).to_string_lossy())
                }),
                plugged: port.is_none_or(|port| port.available != UNPLUGGED),
            });
        }
        let heard = &*asked.heard;
        (heard.pulse.threaded_mainloop_signal)(heard.mainloop, 0);
    }
}
