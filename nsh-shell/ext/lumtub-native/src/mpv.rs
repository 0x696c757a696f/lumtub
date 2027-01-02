//! libmpv, loaded at run time, with the few client and render API calls the
//! player uses. On Windows it is `libmpv-2.dll` beside the executable (the
//! LGPL build Lumtub ships) or a newer one downloaded since
//! (`libmpv_copies.rs`); on Linux `libmpv.so.2` from the package's own
//! libraries or the system; on Android `libmpv.so` from the APK (the
//! lumtub-media-builds library the Flutter app ships, which holds FFmpeg),
//! told the Java VM first for MediaCodec and AudioTrack; on iOS
//! `Frameworks/Mpv.framework` in the app, the Flutter app's libmpv with
//! the avfoundation video output, linked with FFmpeg and the rest by
//! vendor/media_kit_libs_ios_video; on macOS `Contents/Frameworks/Mpv.framework`
//! in the app, the Flutter app's macOS libmpv (lumtub-media-builds' mpv with
//! the avfoundation video output, linked with MPVKit's libraries by
//! vendor/media_kit_libs_macos_video). Every call goes through [Mpv], which owns the
//! handle: it is destroyed once, after the event thread that reads it has
//! stopped (see `player.rs`).

use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

/// The library's file name, as the player's error names it.
#[cfg(windows)]
pub(crate) const LIBRARY: &str = "libmpv-2.dll";
#[cfg(target_os = "android")]
pub(crate) const LIBRARY: &str = "libmpv.so";
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(crate) const LIBRARY: &str = "Mpv.framework";
#[cfg(not(any(windows, target_os = "android", target_os = "ios", target_os = "macos")))]
pub(crate) const LIBRARY: &str = "libmpv.so.2";

/// `mpv_format` values used here.
pub(crate) const FORMAT_NONE: c_int = 0;
pub(crate) const FORMAT_STRING: c_int = 1;
pub(crate) const FORMAT_FLAG: c_int = 3;
pub(crate) const FORMAT_INT64: c_int = 4;
pub(crate) const FORMAT_DOUBLE: c_int = 5;

/// `mpv_event_id` values used here.
pub(crate) const EVENT_SHUTDOWN: c_int = 1;
pub(crate) const EVENT_LOG_MESSAGE: c_int = 2;
pub(crate) const EVENT_END_FILE: c_int = 7;
pub(crate) const EVENT_FILE_LOADED: c_int = 8;
pub(crate) const EVENT_VIDEO_RECONFIG: c_int = 17;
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

/// `mpv_event_log_message`.
#[repr(C)]
struct EventLogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
}

/// The module, level and text of a log message [event].
pub(crate) fn log_message(event: &Event) -> Option<(String, String, String)> {
    if event.event_id != EVENT_LOG_MESSAGE {
        return None;
    }
    // SAFETY: a LOG_MESSAGE event carries an mpv_event_log_message, valid
    // until the next wait, and the event is borrowed no longer than that.
    let message = unsafe { (event.data as *const EventLogMessage).as_ref() }?;
    let read = |text: *const c_char| {
        (!text.is_null()).then(|| {
            // SAFETY: libmpv's NUL-terminated strings, valid as the message is.
            unsafe { std::ffi::CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned()
        })
    };
    Some((
        read(message.prefix)?,
        read(message.level)?,
        read(message.text)?,
    ))
}

/// `mpv_event_end_file`.
#[repr(C)]
pub(crate) struct EventEndFile {
    pub(crate) reason: c_int,
    pub(crate) error: c_int,
    pub(crate) playlist_entry_id: i64,
}

#[cfg(target_os = "linux")]
/// `mpv_render_param`: a parameter of the render API.
#[repr(C)]
pub(crate) struct RenderParam {
    pub(crate) kind: c_int,
    pub(crate) data: *mut c_void,
}

/// `mpv_render_param_type` values used here.
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_INVALID: c_int = 0;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_API_TYPE: c_int = 1;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_OPENGL_FBO: c_int = 3;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_FLIP_Y: c_int = 4;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_X11_DISPLAY: c_int = 8;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_WL_DISPLAY: c_int = 9;
#[cfg(target_os = "linux")]
pub(crate) const RENDER_PARAM_DRM_DISPLAY_V2: c_int = 16;

/// `mpv_opengl_drm_params_v2` of render_gl.h: only the render node is given.
#[cfg(target_os = "linux")]
#[repr(C)]
pub(crate) struct DrmParams {
    fd: c_int,
    crtc_id: c_int,
    connector_id: c_int,
    atomic_request: *mut c_void,
    render_fd: c_int,
}

#[cfg(target_os = "linux")]
impl DrmParams {
    /// For the GPU's render node open at [render_fd].
    pub(crate) fn new(render_fd: c_int) -> Self {
        Self {
            fd: -1,
            crtc_id: 0,
            connector_id: 0,
            atomic_request: std::ptr::null_mut(),
            render_fd,
        }
    }
}

#[cfg(target_os = "linux")]
/// The address of OpenGL function `name` for libmpv's render API.
pub(crate) type GlProcAddress = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

#[cfg(target_os = "linux")]
/// `mpv_opengl_init_params`.
#[repr(C)]
pub(crate) struct OpenGlInit {
    pub(crate) get_proc_address: Option<GlProcAddress>,
    pub(crate) get_proc_address_ctx: *mut c_void,
}

#[cfg(target_os = "linux")]
/// `mpv_opengl_fbo`.
#[repr(C)]
pub(crate) struct OpenGlFbo {
    pub(crate) fbo: c_int,
    pub(crate) w: c_int,
    pub(crate) h: c_int,
    pub(crate) internal_format: c_int,
}

#[allow(non_camel_case_types)]
type mpv_handle = c_void;

type CreateFn = unsafe extern "C" fn() -> *mut mpv_handle;
type InitializeFn = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type SetOptionStringFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type SetPropertyStringFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type GetPropertyFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type CommandFn = unsafe extern "C" fn(*mut mpv_handle, *mut *const c_char) -> c_int;
type CommandAsyncFn = unsafe extern "C" fn(*mut mpv_handle, u64, *mut *const c_char) -> c_int;
type ObservePropertyFn = unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int;
type RequestLogFn = unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int;
type WaitEventFn = unsafe extern "C" fn(*mut mpv_handle, f64) -> *mut Event;
type FreeFn = unsafe extern "C" fn(*mut c_void);
type WakeupFn = unsafe extern "C" fn(*mut mpv_handle);
type TerminateDestroyFn = unsafe extern "C" fn(*mut mpv_handle);
#[cfg(target_os = "linux")]
type RenderCreateFn =
    unsafe extern "C" fn(*mut *mut c_void, *mut mpv_handle, *mut RenderParam) -> c_int;
#[cfg(target_os = "linux")]
type RenderSetUpdateCallbackFn =
    unsafe extern "C" fn(*mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
#[cfg(target_os = "linux")]
type RenderRenderFn = unsafe extern "C" fn(*mut c_void, *mut RenderParam) -> c_int;
#[cfg(target_os = "linux")]
type RenderUpdateFn = unsafe extern "C" fn(*mut c_void) -> u64;
#[cfg(target_os = "linux")]
type RenderFreeFn = unsafe extern "C" fn(*mut c_void);

struct Api {
    create: CreateFn,
    initialize: InitializeFn,
    set_option_string: SetOptionStringFn,
    set_property_string: SetPropertyStringFn,
    get_property: GetPropertyFn,
    free: FreeFn,
    command: CommandFn,
    command_async: CommandAsyncFn,
    observe_property: ObservePropertyFn,
    wait_event: WaitEventFn,
    request_log_messages: RequestLogFn,
    wakeup: WakeupFn,
    terminate_destroy: TerminateDestroyFn,
    #[cfg(target_os = "linux")]
    render_create: RenderCreateFn,
    #[cfg(target_os = "linux")]
    render_set_update_callback: RenderSetUpdateCallbackFn,
    #[cfg(target_os = "linux")]
    render_render: RenderRenderFn,
    #[cfg(target_os = "linux")]
    render_update: RenderUpdateFn,
    #[cfg(target_os = "linux")]
    render_free: RenderFreeFn,
}

// SAFETY: plain function pointers into a library that stays loaded for the
// life of the process (it is never freed).
unsafe impl Send for Api {}
// SAFETY: as above; libmpv's client API is thread-safe.
unsafe impl Sync for Api {}

static API: OnceLock<Option<Api>> = OnceLock::new();

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The address of exported function [name] (NUL-terminated) of libmpv.
#[cfg(windows)]
fn library() -> Option<impl Fn(&[u8]) -> Option<*const c_void>> {
    let load = |name: &str, from: u32| {
        let name = wide(name);
        // SAFETY: a NUL-terminated wide string; the search is limited to
        // the app's folder, System32 and, for a full path, its own folder,
        // never the current one.
        let module = unsafe {
            LoadLibraryExW(
                name.as_ptr(),
                std::ptr::null_mut(),
                from | LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        (!module.is_null()).then_some(module)
    };
    let copy = crate::libmpv_copies::load_chosen(|path| {
        load(path.to_str()?, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR)
    });
    let Some(module) = copy.or_else(|| load(LIBRARY, 0)) else {
        crate::app_warn!("player: {LIBRARY} is not beside the app");
        return None;
    };
    Some(move |name: &[u8]| {
        // SAFETY: a NUL-terminated name; the module stays loaded.
        unsafe { GetProcAddress(module, name.as_ptr()) }.map(|f| f as *const c_void)
    })
}

/// The address of exported function [name] (NUL-terminated) of libmpv.
#[cfg(not(windows))]
fn library() -> Option<impl Fn(&[u8]) -> Option<*const c_void>> {
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    let name = CString::new(LIBRARY).ok()?;
    // The framework in the app, by its full path: an iOS app loads code
    // from its own bundle only, and a Mac app signed as one is sealed with
    // what its Frameworks folder holds.
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    let name = {
        let exe = std::env::current_exe().ok()?;
        #[cfg(target_os = "ios")]
        let file = exe.parent()?.join("Frameworks/Mpv.framework/Mpv");
        // `<App>.app/Contents/MacOS/<exe>` -> `Contents/Frameworks`.
        #[cfg(target_os = "macos")]
        let file = exe
            .canonicalize()
            .ok()?
            .parent()?
            .parent()?
            .join("Frameworks/Mpv.framework/Mpv");
        CString::new(file.to_string_lossy().into_owned()).ok()?
    };
    // libmpv built from mpv master (lumtub-media-builds) holds libplacebo's
    // C++ parts, which use the C++ library without naming it; the gpu-next
    // renderer needs them, so the C++ library is loaded for every library
    // first. A libmpv that names it, or has none, is not affected.
    // SAFETY: NUL-terminated file names; neither library is ever closed.
    // A bare name searches the package's run path and the system's
    // libraries, never the current folder. Android's libmpv carries its
    // own C++ library, and Apple's link the system's.
    #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
    unsafe {
        libc::dlopen(
            c"libstdc++.so.6".as_ptr(),
            libc::RTLD_NOW | libc::RTLD_GLOBAL,
        )
    };
    // SAFETY: as above.
    let module = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if module.is_null() {
        // SAFETY: dlerror gives a NUL-terminated message, or null, owned
        // by the C library and read before the next dl call.
        let why = unsafe { libc::dlerror() };
        let why = if why.is_null() {
            String::new()
        } else {
            // SAFETY: non-null and NUL-terminated, as above.
            unsafe { std::ffi::CStr::from_ptr(why) }
                .to_string_lossy()
                .into_owned()
        };
        crate::app_warn!("player: {LIBRARY} could not be loaded: {why}");
        return None;
    }
    #[cfg(target_os = "android")]
    java_vm(module);
    let module = module as usize;
    Some(move |name: &[u8]| {
        // SAFETY: a NUL-terminated name in a library that stays loaded.
        let address = unsafe { libc::dlsym(module as *mut c_void, name.as_ptr().cast()) };
        (!address.is_null()).then_some(address as *const c_void)
    })
}

/// Hands FFmpeg inside [module] (libmpv) the process's Java VM, which its
/// MediaCodec decoders and mpv's AudioTrack output call into; without it
/// they fail and mpv falls back to software decoding and OpenSL ES.
#[cfg(target_os = "android")]
fn java_vm(module: *mut c_void) {
    type SetJavaVm = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    // SAFETY: a NUL-terminated name in a library that stays loaded.
    let address = unsafe { libc::dlsym(module, c"av_jni_set_java_vm".as_ptr()) };
    if address.is_null() {
        crate::app_warn!("player: {LIBRARY} has no av_jni_set_java_vm");
        return;
    }
    // NSH sets the context before an app's or an extension's code runs.
    let vm = ndk_context::android_context().vm();
    if vm.is_null() {
        crate::app_warn!("player: no Java VM for {LIBRARY}");
        return;
    }
    // SAFETY: FFmpeg's `int av_jni_set_java_vm(void *vm, void *log_ctx)`,
    // given the process's VM, which lives as long as the process.
    let set: SetJavaVm = unsafe { std::mem::transmute::<*mut c_void, SetJavaVm>(address) };
    // SAFETY: as above; a null log context is allowed.
    if unsafe { set(vm, std::ptr::null_mut()) } < 0 {
        crate::app_warn!("player: {LIBRARY} refused the Java VM");
    }
}

fn load() -> Option<Api> {
    let find = library()?;
    macro_rules! symbol {
        ($name:literal, $ty:ty) => {{
            let address = find(concat!($name, "\0").as_bytes())?;
            // SAFETY: a function libmpv exports with the signature it is
            // cast to (libmpv's client.h and render.h, API 2.x).
            unsafe { std::mem::transmute::<*const c_void, $ty>(address) }
        }};
    }
    Some(Api {
        create: symbol!("mpv_create", CreateFn),
        initialize: symbol!("mpv_initialize", InitializeFn),
        set_option_string: symbol!("mpv_set_option_string", SetOptionStringFn),
        set_property_string: symbol!("mpv_set_property_string", SetPropertyStringFn),
        get_property: symbol!("mpv_get_property", GetPropertyFn),
        free: symbol!("mpv_free", FreeFn),
        command: symbol!("mpv_command", CommandFn),
        command_async: symbol!("mpv_command_async", CommandAsyncFn),
        observe_property: symbol!("mpv_observe_property", ObservePropertyFn),
        wait_event: symbol!("mpv_wait_event", WaitEventFn),
        request_log_messages: symbol!("mpv_request_log_messages", RequestLogFn),
        wakeup: symbol!("mpv_wakeup", WakeupFn),
        terminate_destroy: symbol!("mpv_terminate_destroy", TerminateDestroyFn),
        #[cfg(target_os = "linux")]
        render_create: symbol!("mpv_render_context_create", RenderCreateFn),
        #[cfg(target_os = "linux")]
        render_set_update_callback: symbol!(
            "mpv_render_context_set_update_callback",
            RenderSetUpdateCallbackFn
        ),
        #[cfg(target_os = "linux")]
        render_render: symbol!("mpv_render_context_render", RenderRenderFn),
        #[cfg(target_os = "linux")]
        render_update: symbol!("mpv_render_context_update", RenderUpdateFn),
        #[cfg(target_os = "linux")]
        render_free: symbol!("mpv_render_context_free", RenderFreeFn),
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
    /// Silenced as it is being closed ([Mpv::hush]): nothing resumes it.
    hushed: AtomicBool,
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
        (!handle.is_null()).then_some(Mpv {
            api,
            handle,
            hushed: AtomicBool::new(false),
        })
    }

    /// Sets option [name] before [Mpv::initialize]; false when refused.
    pub(crate) fn option(&self, name: &str, value: &str) -> bool {
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else {
            return false;
        };
        // SAFETY: a live handle and two NUL-terminated strings libmpv copies.
        unsafe { (self.api.set_option_string)(self.handle, name.as_ptr(), value.as_ptr()) >= 0 }
    }

    /// Sets property [name] while playing; false when refused.
    pub(crate) fn set_property(&self, name: &str, value: &str) -> bool {
        if name == "pause" && value == "no" && self.resumes_hushed("pause=no") {
            return false;
        }
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else {
            return false;
        };
        // SAFETY: a live handle and two NUL-terminated strings libmpv copies.
        unsafe { (self.api.set_property_string)(self.handle, name.as_ptr(), value.as_ptr()) >= 0 }
    }

    /// Property [name] as a 64-bit integer; none when it has no value.
    pub(crate) fn int64(&self, name: &str) -> Option<i64> {
        let name = CString::new(name).ok()?;
        let mut value: i64 = 0;
        // SAFETY: a live handle, a NUL-terminated name and an i64 to write,
        // as MPV_FORMAT_INT64 asks.
        let status = unsafe {
            (self.api.get_property)(
                self.handle,
                name.as_ptr(),
                FORMAT_INT64,
                (&mut value as *mut i64).cast(),
            )
        };
        (status >= 0).then_some(value)
    }

    /// Property [name] as a number; none when it has no value.
    pub(crate) fn double(&self, name: &str) -> Option<f64> {
        let name = CString::new(name).ok()?;
        let mut value: f64 = 0.0;
        // SAFETY: a live handle, a NUL-terminated name and an f64 to write,
        // as MPV_FORMAT_DOUBLE asks.
        let status = unsafe {
            (self.api.get_property)(
                self.handle,
                name.as_ptr(),
                FORMAT_DOUBLE,
                (&mut value as *mut f64).cast(),
            )
        };
        (status >= 0).then_some(value)
    }

    /// Property [name] as text (a map or list as JSON), at most [limit]
    /// bytes of it; none when it has no value.
    pub(crate) fn string(&self, name: &str, limit: usize) -> Option<String> {
        let name = CString::new(name).ok()?;
        let mut value: *mut c_char = std::ptr::null_mut();
        // SAFETY: a live handle, a NUL-terminated name and a char pointer
        // to write, as MPV_FORMAT_STRING asks.
        let status = unsafe {
            (self.api.get_property)(
                self.handle,
                name.as_ptr(),
                FORMAT_STRING,
                (&mut value as *mut *mut c_char).cast(),
            )
        };
        if status < 0 || value.is_null() {
            return None;
        }
        // SAFETY: libmpv wrote a NUL-terminated string it allocated, read
        // once here and then given back with mpv_free.
        unsafe {
            let bytes = std::ffi::CStr::from_ptr(value).to_bytes();
            let text = (bytes.len() <= limit).then(|| String::from_utf8_lossy(bytes).into_owned());
            (self.api.free)(value.cast());
            text
        }
    }

    pub(crate) fn initialize(&self) -> bool {
        // SAFETY: a live handle, initialised once.
        unsafe { (self.api.initialize)(self.handle) >= 0 }
    }

    /// Runs command [args]; false when refused.
    pub(crate) fn command(&self, args: &[&str]) -> bool {
        if args == ["cycle", "pause"] && self.resumes_hushed("cycle pause") {
            return false;
        }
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

    /// Whether [what], which would play on, comes to a player silenced as
    /// it closes: the press that closed it, a page's last effects or the
    /// system's media keys must not give it its sound back.
    fn resumes_hushed(&self, what: &str) -> bool {
        let hushed = self.hushed.load(Ordering::SeqCst);
        if hushed {
            crate::app_info!("player: {what} left out, it was silenced to close");
        }
        hushed
    }

    /// Takes a player silenced by [Mpv::hush] back into use, for a video
    /// the app starts in it; whether it was silenced.
    pub(crate) fn unhush(&self) -> bool {
        self.hushed.swap(false, Ordering::SeqCst)
    }

    /// Pauses without waiting for libmpv, which may be busy opening or
    /// reading a stream: the sound of a player being closed ends at once,
    /// and nothing but a new video ([Mpv::unhush]) plays it on.
    pub(crate) fn hush(&self) {
        self.hushed.store(true, Ordering::SeqCst);
        let mut pointers = [
            c"set".as_ptr(),
            c"pause".as_ptr(),
            c"yes".as_ptr(),
            std::ptr::null(),
        ];
        // SAFETY: a live handle and a NULL-terminated array of strings,
        // which libmpv copies before it returns.
        unsafe { (self.api.command_async)(self.handle, 0, pointers.as_mut_ptr()) };
    }

    /// Reports changes of property [name] in [format] as events tagged
    /// [tag].
    pub(crate) fn observe(&self, tag: u64, name: &str, format: c_int) {
        let Ok(name) = CString::new(name) else { return };
        // SAFETY: a live handle and a NUL-terminated name libmpv copies.
        unsafe { (self.api.observe_property)(self.handle, tag, name.as_ptr(), format) };
    }

    /// Reports mpv's log lines of [level] and worse as events.
    pub(crate) fn log_messages(&self, level: &str) {
        let Ok(level) = CString::new(level) else {
            return;
        };
        // SAFETY: a live handle and a NUL-terminated level libmpv reads.
        unsafe { (self.api.request_log_messages)(self.handle, level.as_ptr()) };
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

#[cfg(target_os = "linux")]
impl Mpv {
    /// libmpv's OpenGL renderer for this player, drawing with the GL
    /// context current on this thread; none when libmpv refuses.
    ///
    /// # Safety
    ///
    /// A GL context must be current, and stay the one the renderer is used
    /// and freed with; [get] must return that context's functions.
    /// [display] is the window system's display (`RENDER_PARAM_X11_DISPLAY`
    /// or `RENDER_PARAM_WL_DISPLAY` and its pointer) and [drm] the GPU's
    /// render node, for hardware decoding straight into GL textures; both
    /// must outlive the renderer, which keeps the pointers.
    pub(crate) unsafe fn opengl(
        &self,
        get: GlProcAddress,
        data: *mut c_void,
        display: Option<(c_int, *mut c_void)>,
        drm: Option<&DrmParams>,
    ) -> Option<Render> {
        let mut init = OpenGlInit {
            get_proc_address: Some(get),
            get_proc_address_ctx: data,
        };
        let drm = drm.map(|drm| {
            let drm = std::ptr::from_ref(drm).cast_mut().cast();
            (RENDER_PARAM_DRM_DISPLAY_V2, drm)
        });
        let own = [
            (RENDER_PARAM_API_TYPE, c"opengl".as_ptr().cast_mut().cast()),
            (
                RENDER_PARAM_OPENGL_INIT_PARAMS,
                (&mut init as *mut OpenGlInit).cast(),
            ),
        ];
        let end = (RENDER_PARAM_INVALID, std::ptr::null_mut());
        let mut params: Vec<RenderParam> = own
            .into_iter()
            .chain(display)
            .chain(drm)
            .chain([end])
            .map(|(kind, data)| RenderParam { kind, data })
            .collect();
        let mut context = std::ptr::null_mut();
        // SAFETY: a live handle and a parameter list ended by INVALID whose
        // data outlives the call (libmpv copies it); a GL context is
        // current, as the caller promised.
        let status =
            unsafe { (self.api.render_create)(&mut context, self.handle, params.as_mut_ptr()) };
        (status >= 0 && !context.is_null()).then_some(Render {
            api: self.api,
            context,
        })
    }
}

#[cfg(target_os = "linux")]
/// libmpv's OpenGL renderer of one player. Used on the thread that made
/// it, with its GL context current; freed before the player is destroyed.
pub(crate) struct Render {
    api: &'static Api,
    context: *mut c_void,
}

#[cfg(target_os = "linux")]
impl Render {
    /// Calls [callback] with [data], from any of libmpv's threads, when a
    /// new frame is ready to draw (None: never).
    ///
    /// # Safety
    ///
    /// [data] must stay valid for [callback] until [Render::free] returns
    /// or another callback replaces it; [callback] must not call libmpv.
    pub(crate) unsafe fn on_update(
        &self,
        callback: Option<unsafe extern "C" fn(*mut c_void)>,
        data: *mut c_void,
    ) {
        // SAFETY: a live renderer; the caller keeps [data] valid.
        unsafe { (self.api.render_set_update_callback)(self.context, callback, data) };
    }

    /// Runs the work libmpv's video thread left for the render thread
    /// (it waits for it), as render.h asks after every update callback.
    ///
    /// # Safety
    ///
    /// The renderer's GL context must be current.
    pub(crate) unsafe fn update(&self) {
        // SAFETY: a live renderer with its context current.
        unsafe { (self.api.render_update)(self.context) };
    }

    /// Draws the current frame into framebuffer [fbo] of [width] by
    /// [height] pixels of GL's [format] (0: 8 bits a colour), upside down
    /// for GL's bottom-up framebuffers when [flip_y].
    ///
    /// # Safety
    ///
    /// The renderer's GL context must be current, with [fbo] in it.
    pub(crate) unsafe fn draw(
        &self,
        fbo: c_int,
        (width, height): (c_int, c_int),
        format: c_int,
        flip_y: bool,
    ) {
        let mut target = OpenGlFbo {
            fbo,
            w: width,
            h: height,
            internal_format: format,
        };
        let mut flip: c_int = flip_y.into();
        let mut params = [
            RenderParam {
                kind: RENDER_PARAM_OPENGL_FBO,
                data: (&mut target as *mut OpenGlFbo).cast(),
            },
            RenderParam {
                kind: RENDER_PARAM_FLIP_Y,
                data: (&mut flip as *mut c_int).cast(),
            },
            RenderParam {
                kind: RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: a live renderer, its context current (the caller's
        // promise), and parameters that outlive the call.
        unsafe { (self.api.render_render)(self.context, params.as_mut_ptr()) };
    }

    /// Frees the renderer and its GL objects.
    ///
    /// # Safety
    ///
    /// The renderer's GL context must be current.
    pub(crate) unsafe fn free(self) {
        // SAFETY: a live renderer, consumed so it is freed once; the
        // update callback is cleared first so it never runs afterwards.
        unsafe {
            (self.api.render_set_update_callback)(self.context, None, std::ptr::null_mut());
            (self.api.render_free)(self.context);
        }
    }
}

/// The value of property event [property] read as a flag.
pub(crate) fn property_flag(property: &EventProperty) -> Option<bool> {
    (property.format == FORMAT_FLAG && !property.data.is_null()).then(|| {
        // SAFETY: an MPV_FORMAT_FLAG value points at a C int.
        unsafe { *(property.data as *const c_int) != 0 }
    })
}

/// The value of property event [property] read as text, at most [limit]
/// bytes of it; none when the property has no value or more than that.
pub(crate) fn property_string(property: &EventProperty, limit: usize) -> Option<String> {
    if property.format != FORMAT_STRING || property.data.is_null() {
        return None;
    }
    // SAFETY: an MPV_FORMAT_STRING value points at a pointer to a
    // NUL-terminated string that lives until the next mpv_wait_event.
    let bytes = unsafe {
        let text = *(property.data as *const *const c_char);
        if text.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr(text).to_bytes()
    };
    (bytes.len() <= limit).then(|| String::from_utf8_lossy(bytes).into_owned())
}

/// The value of property event [property] read as a number.
pub(crate) fn property_double(property: &EventProperty) -> Option<f64> {
    (property.format == FORMAT_DOUBLE && !property.data.is_null()).then(|| {
        // SAFETY: an MPV_FORMAT_DOUBLE value points at a C double.
        unsafe { *(property.data as *const f64) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_property_event_is_read_up_to_the_limit() {
        let pointer = c"One line".as_ptr();
        let event = |format, data| EventProperty {
            name: c"sub-text".as_ptr(),
            format,
            data,
        };
        let data: *mut c_void = (&pointer as *const *const c_char).cast_mut().cast();
        let read = |limit| property_string(&event(FORMAT_STRING, data), limit);
        assert_eq!(read(64).as_deref(), Some("One line"));
        assert_eq!(read(4), None);
        let none = event(FORMAT_NONE, std::ptr::null_mut());
        assert_eq!(property_string(&none, 64), None);
    }
}
