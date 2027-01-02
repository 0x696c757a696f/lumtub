//! The player's picture on Linux: a GTK GL area that libmpv's render API
//! draws into (`vo=libmpv`). The area is a widget of the window like NSH's
//! own views, so what TSX draws after it (the controls, menus, dialogs)
//! lies over the picture. libmpv says when a frame is ready from its own
//! threads; the area redraws on the GTK thread, once per pending frame.
//!
//! The renderer is made when the area gets its GL context and freed before
//! the context goes or the player is destroyed (render.h asks for that
//! order). An HDR video on a screen that shows it goes to a surface of its
//! own instead (`linux_hdr`). libmpv opens its video output when a file starts, which fails
//! without a renderer, so a video set before then waits for it. There are
//! no system media controls (MPRIS) yet.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{AsRawFd, OwnedFd};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use nsh_core::JsonValue;
use nsh_platform_linux::gtk4::{self as gtk, glib, prelude::*};
use nsh_platform_linux::{ComponentContext, Components, NativeComponent};

use crate::linux_hdr::HdrPicture;
use crate::mpris::MediaControls;
use crate::mpv::{self, Mpv, Render};
use crate::player::{self, Controls, Emit, Moment, Running, Shown};

/// `GL_DRAW_FRAMEBUFFER_BINDING`: the framebuffer GTK draws the area into.
const DRAW_FRAMEBUFFER_BINDING: u32 = 0x8ca6;
/// `GL_COLOR_BUFFER_BIT`.
const COLOR_BUFFER_BIT: u32 = 0x4000;

type GetIntegerFn = unsafe extern "C" fn(u32, *mut c_int);
type ClearColorFn = unsafe extern "C" fn(f32, f32, f32, f32);
type ClearFn = unsafe extern "C" fn(u32);
type LoaderFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    crate::screen_hdr::prime();
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

/// Finds the GL functions of the area's context: EGL's loader, or GLX's
/// when GTK uses GLX.
struct Loader(LoaderFn);

impl Loader {
    fn new(glx: bool) -> Option<Loader> {
        let (library, symbol) = if glx {
            (c"libGL.so.1", c"glXGetProcAddressARB")
        } else {
            (c"libEGL.so.1", c"eglGetProcAddress")
        };
        // SAFETY: a NUL-terminated name; GTK has the library loaded
        // already, so this only takes a reference that is never dropped.
        let module = unsafe { libc::dlopen(library.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if module.is_null() {
            return None;
        }
        // SAFETY: a NUL-terminated name in a library that stays loaded.
        let address = unsafe { libc::dlsym(module, symbol.as_ptr()) };
        // SAFETY: both loaders take a C string and return a function
        // pointer (or null).
        (!address.is_null())
            .then(|| Loader(unsafe { std::mem::transmute::<*mut c_void, LoaderFn>(address) }))
    }

    fn find(&self, name: &CStr) -> *mut c_void {
        // SAFETY: a NUL-terminated name; the loader only reads it.
        unsafe { (self.0)(name.as_ptr()) }
    }
}

/// libmpv's way into [Loader].
unsafe extern "C" fn proc_address(data: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `data` is the `Loader` the `Gl` keeps until the renderer is
    // freed; `name` is libmpv's NUL-terminated function name.
    unsafe { (*(data as *const Loader)).0(name) }
}

/// Redraws the picture when libmpv has a frame, from libmpv's threads.
struct Waker {
    picture: Arc<glib::thread_guard::ThreadGuard<Weak<HdrPicture>>>,
    pending: Arc<AtomicBool>,
}

/// libmpv's update callback: one redraw on the GTK thread per batch of
/// frames, never a libmpv call.
unsafe extern "C" fn wake(data: *mut c_void) {
    // SAFETY: `data` is the `Waker` the `Gl` keeps until the renderer (and
    // with it this callback) is freed.
    let waker = unsafe { &*(data as *const Waker) };
    if waker.pending.swap(true, Ordering::AcqRel) {
        return;
    }
    let (picture, pending) = (Arc::clone(&waker.picture), Arc::clone(&waker.pending));
    glib::idle_add_once(move || {
        pending.store(false, Ordering::Release);
        if let Some(picture) = picture.get_ref().upgrade() {
            picture.redraw();
        }
    });
}

/// The renderer and what its callbacks point at.
pub(crate) struct Gl {
    pub(crate) render: Render,
    get_integer: GetIntegerFn,
    loader: Box<Loader>,
    _waker: Box<Waker>,
    /// What libmpv keeps a pointer to, and the open file it names.
    _node: Option<(Box<mpv::DrmParams>, OwnedFd)>,
}

impl Gl {
    /// Makes the renderer for [mpv] in [area]'s current context, whose
    /// frames [picture] shows.
    fn new(mpv: &Mpv, area: &gtk::GLArea, picture: &Rc<HdrPicture>) -> Option<Gl> {
        let glx = area
            .context()
            .is_some_and(|context| context.type_().name().contains("GLX"));
        let loader = Box::new(Loader::new(glx)?);
        let get_integer = loader.find(c"glGetIntegerv");
        if get_integer.is_null() {
            return None;
        }
        // SAFETY: GL's glGetIntegerv, as the context's loader returned it.
        let get_integer = unsafe { std::mem::transmute::<*mut c_void, GetIntegerFn>(get_integer) };
        let display = native_display(area);
        // The libmpv shipped has no X11 code (that is GPL), so there VA-API
        // finds the GPU by its render node.
        let node = display
            .is_some_and(|(kind, _)| kind == mpv::RENDER_PARAM_X11_DISPLAY)
            .then(|| render_node((!glx).then_some(&*loader)))
            .flatten()
            .map(|file| (Box::new(mpv::DrmParams::new(file.as_raw_fd())), file));
        // SAFETY: the area's context is current (realize made it so) and
        // the loader is that context's; the Box keeps it at one address.
        let render = unsafe {
            mpv.opengl(
                proc_address,
                (&*loader as *const Loader).cast_mut().cast(),
                display,
                node.as_ref().map(|(drm, _)| &**drm),
            )
        }?;
        let waker = Box::new(Waker {
            picture: Arc::new(glib::thread_guard::ThreadGuard::new(Rc::downgrade(picture))),
            pending: Arc::new(AtomicBool::new(false)),
        });
        // SAFETY: the Box keeps the waker at one address until `free`
        // clears the callback; `wake` calls no libmpv function.
        unsafe { render.on_update(Some(wake), (&*waker as *const Waker).cast_mut().cast()) };
        Some(Gl {
            render,
            get_integer,
            loader,
            _waker: waker,
            _node: node,
        })
    }

    /// Frees the renderer; the area's context must be current.
    fn free(self) {
        // SAFETY: the caller made the renderer's context current.
        unsafe { self.render.free() };
    }
}

/// The render node of the GPU behind the current EGL display where EGL names
/// it ([egl] finds its functions; none under GLX), else the first that opens.
fn render_node(egl: Option<&Loader>) -> Option<OwnedFd> {
    type Current = unsafe extern "C" fn() -> *mut c_void;
    type QueryDisplay = unsafe extern "C" fn(*mut c_void, c_int, *mut isize) -> u32;
    type QueryDevice = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    const DEVICE: c_int = 0x322c;
    const RENDER_NODE_FILE: c_int = 0x3377;

    let open = |path: &std::path::Path| {
        std::fs::File::options()
            .read(true)
            .write(true)
            .open(path)
            .ok()
            .map(OwnedFd::from)
    };
    let functions = egl.map(|egl| {
        [
            egl.find(c"eglGetCurrentDisplay"),
            egl.find(c"eglQueryDisplayAttribEXT"),
            egl.find(c"eglQueryDeviceStringEXT"),
        ]
    });
    let functions = functions.filter(|all| all.iter().all(|f| !f.is_null()));
    let named = functions.and_then(|functions| {
        // SAFETY: EGL's functions of these names, which have these types.
        let (current, display, device) = unsafe {
            (
                std::mem::transmute::<*mut c_void, Current>(functions[0]),
                std::mem::transmute::<*mut c_void, QueryDisplay>(functions[1]),
                std::mem::transmute::<*mut c_void, QueryDevice>(functions[2]),
            )
        };
        let mut gpu = 0isize;
        // SAFETY: the display current on this thread, a local to write to,
        // and a string EGL owns, copied at once.
        unsafe {
            let shown = current();
            if shown.is_null() || display(shown, DEVICE, &mut gpu) == 0 || gpu == 0 {
                return None;
            }
            let name = device(gpu as *mut c_void, RENDER_NODE_FILE);
            (!name.is_null()).then(|| CStr::from_ptr(name).to_string_lossy().into_owned())
        }
    });
    named
        .and_then(|path| open(path.as_ref()))
        .or_else(|| (128..136).find_map(|n| open(format!("/dev/dri/renderD{n}").as_ref())))
}

/// The window system's display for libmpv's hardware decoding interop:
/// GTK's X11 or Wayland display, looked up in the GTK already loaded.
fn native_display(area: &gtk::GLArea) -> Option<(c_int, *mut c_void)> {
    let display = WidgetExt::display(area);
    let kind = display.type_().name();
    let (param, symbol) = if kind.contains("Wayland") {
        (
            mpv::RENDER_PARAM_WL_DISPLAY,
            c"gdk_wayland_display_get_wl_display",
        )
    } else if kind.contains("X11") {
        (
            mpv::RENDER_PARAM_X11_DISPLAY,
            c"gdk_x11_display_get_xdisplay",
        )
    } else {
        return None;
    };
    // SAFETY: a NUL-terminated name looked up in what the process loaded.
    let function = unsafe { libc::dlsym(libc::RTLD_DEFAULT, symbol.as_ptr()) };
    if function.is_null() {
        return None;
    }
    // SAFETY: both getters take the GdkDisplay and return the native one.
    let get = unsafe {
        std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> *mut c_void>(
            function,
        )
    };
    let raw: *mut gtk::gdk::ffi::GdkDisplay = display.as_ptr();
    // SAFETY: a live display of the kind the getter is for.
    let native = unsafe { get(raw.cast()) };
    (!native.is_null()).then_some((param, native))
}

struct Player {
    emit: Emit,
    running: Option<Rc<Running>>,
    area: gtk::GLArea,
    /// The area with the HDR picture over it.
    widget: gtk::Widget,
    gl: Rc<RefCell<Option<Gl>>>,
    /// The video set before the renderer existed, played once it does.
    waiting: Rc<Cell<Option<Option<u64>>>>,
    shown: Shown,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let emit: Emit = Arc::new(move |name: &str, data: JsonValue| context.emit(name, data));
        let mut video = vec![("vo", "libmpv".to_owned())];
        if let Some(fonts) = crate::font_packs::subtitle_folder() {
            video.push(("sub-fonts-dir", fonts.to_string_lossy().into_owned()));
            // The bullet chat's overlay draws with the OSD's fonts.
            video.push(("osd-fonts-dir", fonts.to_string_lossy().into_owned()));
        }
        let area = gtk::GLArea::new();
        area.set_has_depth_buffer(false);
        area.set_has_stencil_buffer(false);
        area.set_hexpand(true);
        area.set_vexpand(true);
        let gl: Rc<RefCell<Option<Gl>>> = Rc::default();
        let (hdr, widget) = HdrPicture::new(&area, Rc::clone(&gl), Arc::clone(&emit));
        let follower = hdr.follower();
        let told = move |mpv: &Mpv, moment| match moment {
            Moment::Reconfigured => follower.reconfigured(mpv),
            Moment::Passing { .. } => follower.follow(mpv),
        };
        let running = player::start(&video, Arc::clone(&emit), Box::new(told)).map(Rc::new);
        let waiting: Rc<Cell<Option<Option<u64>>>> = Rc::default();
        if let Some(running) = &running {
            let controls = MediaControls::new(Arc::clone(&running.mpv), Arc::clone(&emit));
            *running.media.lock().expect("lock poisoned by a panic") =
                Some(Arc::new(controls) as Arc<dyn Controls>);
            let (mpv, cell) = (Arc::clone(&running.mpv), Rc::clone(&gl));
            let (weak, queued): (Weak<Running>, _) = (Rc::downgrade(running), Rc::clone(&waiting));
            let drew_before = Cell::new(false);
            let picture = Rc::clone(&hdr);
            area.connect_realize(move |area| {
                area.make_current();
                if let Some(error) = area.error() {
                    crate::app_warn!("player: no GL context: {error}");
                    return;
                }
                let made = Gl::new(&mpv, area, &picture);
                if made.is_none() {
                    crate::app_warn!("player: libmpv could not draw with this GL context");
                }
                let drawn = made.is_some();
                if let Some(gl) = &made {
                    picture.realized(|name| gl.loader.find(name));
                }
                *cell.borrow_mut() = made;
                // Moved in the window, GTK made the area again: libmpv let
                // go of the video when its renderer went, and takes it up
                // again only when the track is chosen anew.
                if drawn && drew_before.replace(true) {
                    mpv.set_property("vid", "no");
                    mpv.set_property("vid", "auto");
                }
                if drawn
                    && let Some(source) = queued.take()
                    && let Some(running) = weak.upgrade()
                {
                    running.play(source);
                }
            });
            let (cell, picture) = (Rc::clone(&gl), Rc::clone(&hdr));
            area.connect_unrealize(move |area| {
                if let Some(gl) = cell.borrow_mut().take() {
                    area.make_current();
                    picture.unrealized();
                    gl.free();
                }
            });
        }
        let picture = Rc::clone(&hdr);
        area.connect_resize(move |_, _, _| {
            if picture.is_on() {
                picture.redraw();
            }
        });
        let cell = Rc::clone(&gl);
        area.connect_render(move |area, _| {
            // The HDR picture covers the area and draws itself.
            if !hdr.is_on() {
                draw(area, cell.borrow().as_ref());
            }
            glib::Propagation::Stop
        });
        Player {
            emit,
            running,
            area,
            widget,
            gl,
            waiting,
            shown: Shown::default(),
        }
    }
}

/// Draws the current frame, or black before libmpv can.
fn draw(area: &gtk::GLArea, gl: Option<&Gl>) {
    let scale = area.scale_factor().max(1);
    let (width, height) = (area.width() * scale, area.height() * scale);
    if let Some(gl) = gl {
        let mut fbo: c_int = 0;
        // SAFETY: GTK made the area's context current for `render`, with
        // the framebuffer it draws the area into bound.
        unsafe {
            (gl.get_integer)(DRAW_FRAMEBUFFER_BINDING, &mut fbo);
            gl.render.update();
            gl.render.draw(fbo, (width, height), 0, true);
        }
        return;
    }
    if let Some(loader) = Loader::new(false) {
        let (color, clear) = (loader.find(c"glClearColor"), loader.find(c"glClear"));
        if !color.is_null() && !clear.is_null() {
            // SAFETY: GL's glClearColor and glClear, on the context GTK
            // made current for `render`.
            unsafe {
                std::mem::transmute::<*mut c_void, ClearColorFn>(color)(0.0, 0.0, 0.0, 1.0);
                std::mem::transmute::<*mut c_void, ClearFn>(clear)(COLOR_BUFFER_BIT);
            }
        }
    }
}

impl NativeComponent for Player {
    fn widget(&self) -> gtk::Widget {
        self.widget.clone()
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        if self.shown.set(name, value) {
            if let Some(running) = &self.running
                && let Some(controls) = running
                    .media
                    .lock()
                    .expect("lock poisoned by a panic")
                    .as_ref()
            {
                controls.show(&self.shown);
            }
            return;
        }
        if name != "source" {
            return;
        }
        let source = value
            .and_then(JsonValue::as_f64)
            .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
            .map(|n| n as u64);
        match &self.running {
            Some(running) if self.gl.borrow().is_some() => running.play(source),
            Some(_) => self.waiting.set(Some(source)),
            None => player::missing(&self.emit),
        }
    }

    fn command(&mut self, name: &str, args: &JsonValue) {
        if let Some(running) = &self.running {
            running.command(name, args);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(gl) = self.gl.borrow_mut().take() {
            self.area.make_current();
            gl.free();
        }
        if let Some(running) = self.running.take() {
            match Rc::try_unwrap(running) {
                Ok(running) => {
                    running.stop();
                    std::thread::spawn(crate::memory_trim::release_freed_memory);
                }
                Err(_) => crate::app_warn!("player: still in use; libmpv left running"),
            }
        }
    }
}
