//! libmpv, loaded at run time from the app's own folder (`libmpv-2.dll`
//! beside the executable, the LGPL build Lumtub ships), with the few
//! client API calls the player uses. Every call goes through [Mpv], which
//! owns the handle: it is destroyed once, after the event thread that
//! reads it has stopped (see `player.rs`).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    LoadLibraryExW,
};

/// `mpv_format` values used here.
pub(crate) const FORMAT_FLAG: c_int = 3;
pub(crate) const FORMAT_DOUBLE: c_int = 5;

/// `mpv_event_id` values used here.
pub(crate) const EVENT_SHUTDOWN: c_int = 1;
pub(crate) const EVENT_END_FILE: c_int = 7;
pub(crate) const EVENT_FILE_LOADED: c_int = 8;
pub(crate) const EVENT_PROPERTY_CHANGE: c_int = 22;

/// `mpv_end_file_reason` of a file that failed.
pub(crate) const END_FILE_ERROR: c_int = 4;

/// `mpv_event`.
#[repr(C)]
pub(crate) struct Event {
    pub(crate) event_id: c_int,
    pub(crate) error: c_int,
    pub(crate) reply_userdata: u64,
    pub(crate) data: *mut c_void,
}

/// `mpv_event_property`.
#[repr(C)]
pub(crate) struct EventProperty {
    pub(crate) name: *const c_char,
    pub(crate) format: c_int,
    pub(crate) data: *mut c_void,
}

/// `mpv_event_end_file`.
#[repr(C)]
pub(crate) struct EventEndFile {
    pub(crate) reason: c_int,
    pub(crate) error: c_int,
    pub(crate) playlist_entry_id: i64,
}

#[allow(non_camel_case_types)]
type mpv_handle = c_void;

struct Api {
    create: unsafe extern "C" fn() -> *mut mpv_handle,
    initialize: unsafe extern "C" fn(*mut mpv_handle) -> c_int,
    set_option_string: unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(*mut mpv_handle, *mut *const c_char) -> c_int,
    observe_property: unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int,
    wait_event: unsafe extern "C" fn(*mut mpv_handle, f64) -> *mut Event,
    wakeup: unsafe extern "C" fn(*mut mpv_handle),
    terminate_destroy: unsafe extern "C" fn(*mut mpv_handle),
}

// SAFETY: plain function pointers into a library that stays loaded for the
// life of the process (it is never freed).
unsafe impl Send for Api {}
// SAFETY: as above; libmpv's client API is thread-safe.
unsafe impl Sync for Api {}

static API: OnceLock<Option<Api>> = OnceLock::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load() -> Option<Api> {
    let name = wide("libmpv-2.dll");
    // SAFETY: a NUL-terminated wide string; the search is limited to the
    // app's folder and System32, never the current folder.
    let module = unsafe {
        LoadLibraryExW(
            name.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if module.is_null() {
        log::warn!("player: libmpv-2.dll is not beside the app");
        return None;
    }
    macro_rules! symbol {
        ($name:literal) => {{
            // SAFETY: a NUL-terminated name of a function libmpv exports
            // with the signature it is cast to (libmpv's client.h, API 2.x).
            let address = unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) }?;
            // SAFETY: as above.
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(address) }
        }};
    }
    Some(Api {
        create: symbol!("mpv_create"),
        initialize: symbol!("mpv_initialize"),
        set_option_string: symbol!("mpv_set_option_string"),
        command: symbol!("mpv_command"),
        observe_property: symbol!("mpv_observe_property"),
        wait_event: symbol!("mpv_wait_event"),
        wakeup: symbol!("mpv_wakeup"),
        terminate_destroy: symbol!("mpv_terminate_destroy"),
    })
}

fn api() -> Option<&'static Api> {
    API.get_or_init(load).as_ref()
}

/// One libmpv player. The handle is used from the UI thread (options,
/// commands) and from one event thread ([Mpv::wait]); libmpv allows that.
/// [Mpv::destroy] must only run once the event thread has returned.
pub(crate) struct Mpv {
    api: &'static Api,
    handle: *mut mpv_handle,
}

// SAFETY: libmpv's client API may be called from any thread.
unsafe impl Send for Mpv {}
// SAFETY: as above.
unsafe impl Sync for Mpv {}

impl Mpv {
    /// A player not yet initialised; none when libmpv is missing.
    pub(crate) fn new() -> Option<Mpv> {
        let api = api()?;
        // SAFETY: a plain call; null on failure.
        let handle = unsafe { (api.create)() };
        (!handle.is_null()).then_some(Mpv { api, handle })
    }

    /// Sets option [name] before [Mpv::initialize]; false when refused.
    pub(crate) fn option(&self, name: &str, value: &str) -> bool {
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else {
            return false;
        };
        // SAFETY: a live handle and two NUL-terminated strings libmpv copies.
        unsafe { (self.api.set_option_string)(self.handle, name.as_ptr(), value.as_ptr()) >= 0 }
    }

    pub(crate) fn initialize(&self) -> bool {
        // SAFETY: a live handle, initialised once.
        unsafe { (self.api.initialize)(self.handle) >= 0 }
    }

    /// Runs command [args]; false when refused.
    pub(crate) fn command(&self, args: &[&str]) -> bool {
        let Ok(owned) = args
            .iter()
            .map(|a| CString::new(*a))
            .collect::<Result<Vec<_>, _>>()
        else {
            return false;
        };
        let mut pointers: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: a live handle and a NULL-terminated array of strings that
        // outlive the call; libmpv copies what it keeps.
        unsafe { (self.api.command)(self.handle, pointers.as_mut_ptr()) >= 0 }
    }

    /// Reports changes of property [name] in [format] as events tagged
    /// [tag].
    pub(crate) fn observe(&self, tag: u64, name: &str, format: c_int) {
        let Ok(name) = CString::new(name) else { return };
        // SAFETY: a live handle and a NUL-terminated name libmpv copies.
        unsafe { (self.api.observe_property)(self.handle, tag, name.as_ptr(), format) };
    }

    /// The next event, waiting at most [timeout] seconds. The event lives
    /// until the next call on this thread.
    pub(crate) fn wait(&self, timeout: f64) -> Option<&Event> {
        // SAFETY: a live handle; called from the event thread alone. The
        // event is owned by libmpv and valid until the next wait.
        let event = unsafe { (self.api.wait_event)(self.handle, timeout) };
        // SAFETY: libmpv returns a valid event, never null.
        unsafe { event.as_ref() }
    }

    /// Ends a [Mpv::wait] early.
    pub(crate) fn wakeup(&self) {
        // SAFETY: a live handle; allowed from any thread.
        unsafe { (self.api.wakeup)(self.handle) };
    }

    /// Stops playback, frees the player and its video output. Only after
    /// the event thread has returned.
    pub(crate) fn destroy(self) {
        // SAFETY: a live handle no other thread uses any more; it is
        // consumed, so it cannot be used or destroyed again.
        unsafe { (self.api.terminate_destroy)(self.handle) };
    }
}

/// The name of property event [property], when it is UTF-8.
pub(crate) fn property_name(property: &EventProperty) -> Option<&str> {
    if property.name.is_null() {
        return None;
    }
    // SAFETY: libmpv's NUL-terminated name, valid while the event is.
    unsafe { CStr::from_ptr(property.name) }.to_str().ok()
}

/// The value of property event [property] read as a flag.
pub(crate) fn property_flag(property: &EventProperty) -> Option<bool> {
    (property.format == FORMAT_FLAG && !property.data.is_null()).then(|| {
        // SAFETY: an MPV_FORMAT_FLAG value points at a C int.
        unsafe { *(property.data as *const c_int) != 0 }
    })
}

/// The value of property event [property] read as a number.
pub(crate) fn property_double(property: &EventProperty) -> Option<f64> {
    (property.format == FORMAT_DOUBLE && !property.data.is_null()).then(|| {
        // SAFETY: an MPV_FORMAT_DOUBLE value points at a C double.
        unsafe { *(property.data as *const f64) }
    })
}
