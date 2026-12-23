//! HDR video on Linux as HDR: on a Wayland desktop whose screen shows it,
//! libmpv draws into 10-bit textures of its own in PQ BT.2020, and GTK
//! hands them to the compositor as a surface under the window
//! (`GtkGraphicsOffload`), so the controls stay on top and GTK draws the
//! window again only when they change. The Flutter app makes that surface
//! itself (vendor/media_kit_video/linux/direct_video.cc).
//!
//! GTK describes textures and surfaces by colour since 4.18; NSH is built
//! against 4.14, so its two functions are looked up at run time. Older
//! GTK, X11, a driver that cannot share textures and a screen without HDR
//! keep the GL area, where libmpv maps the picture to standard range.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glow::HasContext;
use lumtub_player::dynamic_range;
use nsh_platform_linux::gtk4::{self as gtk, gdk, glib, prelude::*};
use serde_json::json;

use crate::mpv::Mpv;
use crate::player::Emit;
use crate::player_linux::Gl;
use crate::wayland_screen::{self, Light};

/// The first GTK 4 whose Wayland surfaces carry a colour description
/// through the settled protocol.
const FIRST_GTK: u32 = 18;
/// Pictures kept at most: the one shown, the one before that the
/// compositor may still read, the one on its way and the one drawn.
const MOST_PICTURES: usize = 4;
/// How long GTK and the compositor get to let go of the last pictures.
const LET_GO: Duration = Duration::from_secs(1);
/// The EGL extension GTK shares a GL texture with the compositor through.
const SHARES_TEXTURES: &str = "EGL_MESA_image_dma_buf_export";
/// `EGL_EXTENSIONS`.
const EGL_EXTENSIONS: c_int = 0x3055;

/// Whether an HDR surface shows now, for the statistics.
static SHOWN: AtomicBool = AtomicBool::new(false);

pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// The function [name] of what the process has loaded, null without it.
fn symbol(name: &CStr) -> *mut c_void {
    // SAFETY: a NUL-terminated name looked up in what is loaded.
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }
}

/// GTK's `wl_display` of [display] and `wl_surface` of [surface].
fn wayland(display: &gdk::Display, surface: &gdk::Surface) -> Option<(*mut c_void, *mut c_void)> {
    type Getter = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
    if !display.type_().name().contains("Wayland") {
        return None;
    }
    let get = |name: &CStr, object: *mut c_void| {
        let function = symbol(name);
        if function.is_null() {
            return None;
        }
        // SAFETY: both getters take the GDK object and return the native
        // one; the object is live and of the Wayland kind.
        let native = unsafe { std::mem::transmute::<*mut c_void, Getter>(function)(object) };
        (!native.is_null()).then_some(native)
    };
    Some((
        get(
            c"gdk_wayland_display_get_wl_display",
            display.as_ptr().cast(),
        )?,
        get(
            c"gdk_wayland_surface_get_wl_surface",
            surface.as_ptr().cast(),
        )?,
    ))
}

/// The light of the screen [surface] is on; none on X11 or without HDR
/// colours.
fn light(surface: &gdk::Surface) -> Option<Light> {
    if gtk::minor_version() < FIRST_GTK {
        return None;
    }
    let (display, surface) = wayland(&surface.display(), surface)?;
    // SAFETY: GTK's own live objects, on the GTK thread.
    unsafe { wayland_screen::light(display, surface) }
}

/// The light of the screen the app's window is on.
pub(crate) fn window_light() -> Option<Light> {
    gtk::Window::list_toplevels()
        .iter()
        .find_map(|window| window.native()?.surface().filter(gdk::Surface::is_mapped))
        .and_then(|surface| light(&surface))
}

/// GTK's PQ BT.2020 colour state and the call that gives it to a texture.
#[derive(Clone, Copy)]
struct Colors {
    pq: *mut c_void,
    set: unsafe extern "C" fn(*mut c_void, *mut c_void),
}

impl Colors {
    fn new() -> Option<Colors> {
        let state = symbol(c"gdk_color_state_get_rec2100_pq");
        let set = symbol(c"gdk_gl_texture_builder_set_color_state");
        if state.is_null() || set.is_null() {
            return None;
        }
        // SAFETY: GTK's documented signatures (4.16); the state lives as
        // long as GTK.
        unsafe {
            Some(Colors {
                pq: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *mut c_void>(
                    state,
                )(),
                set: std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*mut c_void, *mut c_void),
                >(set),
            })
        }
    }
}

/// A texture libmpv draws into, taken again once GTK let go of it.
struct Picture {
    texture: glow::NativeTexture,
    buffer: glow::NativeFramebuffer,
    size: (c_int, c_int),
    taken: Arc<AtomicBool>,
    drawn: Option<glow::NativeFence>,
}

impl Picture {
    fn new(gl: &glow::Context, size: (c_int, c_int)) -> Option<Picture> {
        // SAFETY: plain GL calls with the area's context current.
        unsafe {
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGB10_A2 as c_int,
                size.0,
                size.1,
                0,
                glow::RGBA,
                glow::UNSIGNED_INT_2_10_10_10_REV,
                glow::PixelUnpackData::Slice(None),
            );
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as c_int);
            }
            let Ok(buffer) = gl.create_framebuffer() else {
                gl.delete_texture(texture);
                return None;
            };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            let picture = Picture {
                texture,
                buffer,
                size,
                taken: Arc::default(),
                drawn: None,
            };
            if whole != glow::FRAMEBUFFER_COMPLETE {
                picture.free(gl);
                return None;
            }
            Some(picture)
        }
    }

    fn is_taken(&self) -> bool {
        self.taken.load(Ordering::Acquire)
    }

    fn free(self, gl: &glow::Context) {
        // SAFETY: this picture's own objects, with their context current.
        unsafe {
            if let Some(drawn) = self.drawn {
                gl.delete_sync(drawn);
            }
            gl.delete_framebuffer(self.buffer);
            gl.delete_texture(self.texture);
        }
    }
}

/// What the event thread and the GTK thread tell each other.
#[derive(Default)]
struct Wanted {
    /// How bright the screen of an HDR video is; none for a standard
    /// range picture or screen.
    peak: Option<f64>,
    /// [peak] as mpv was last told.
    told: Option<f64>,
}

/// The HDR picture over the GL [area] it stands in for, drawn by the same
/// [renderer].
pub(crate) struct HdrPicture {
    area: gtk::GLArea,
    renderer: Rc<RefCell<Option<Gl>>>,
    emit: Emit,
    offload: gtk::GraphicsOffload,
    view: gtk::Picture,
    pictures: RefCell<Vec<Picture>>,
    gl: RefCell<Option<glow::Context>>,
    colors: Cell<Option<Colors>>,
    /// The video playing is HDR.
    hdr: Cell<bool>,
    on: Cell<bool>,
    /// A frame waits for GTK's next one.
    queued: Cell<bool>,
    /// Told when the window moves to another screen.
    moved: RefCell<Option<(gdk::Surface, glib::SignalHandlerId)>>,
    wanted: Arc<Mutex<Wanted>>,
}

impl HdrPicture {
    /// The picture for [area], and the widget that holds both.
    pub(crate) fn new(
        area: &gtk::GLArea,
        renderer: Rc<RefCell<Option<Gl>>>,
        emit: Emit,
    ) -> (Rc<HdrPicture>, gtk::Widget) {
        let view = gtk::Picture::new();
        view.set_content_fit(gtk::ContentFit::Fill);
        view.set_can_shrink(true);
        let offload = gtk::GraphicsOffload::new(Some(&view));
        offload.set_can_target(false);
        offload.set_visible(false);
        let both = gtk::Overlay::new();
        both.set_child(Some(area));
        both.add_overlay(&offload);
        let picture = HdrPicture {
            area: area.clone(),
            renderer,
            emit,
            offload,
            view,
            pictures: RefCell::default(),
            gl: RefCell::default(),
            colors: Cell::new(None),
            hdr: Cell::new(false),
            on: Cell::new(false),
            queued: Cell::new(false),
            moved: RefCell::default(),
            wanted: Arc::default(),
        };
        (Rc::new(picture), both.upcast())
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on.get()
    }

    /// Takes the GL functions of the area's current context through
    /// [find]; HDR stays off where GTK or the driver lacks a part of it.
    pub(crate) fn realized(self: &Rc<Self>, find: impl Fn(&CStr) -> *mut c_void) {
        let colors = (gtk::minor_version() >= FIRST_GTK && shares_textures(&find))
            .then(Colors::new)
            .flatten();
        self.colors.set(colors);
        if colors.is_none() {
            return;
        }
        // SAFETY: the area's context is current, and [find] is its loader.
        let gl =
            unsafe { glow::Context::from_loader_function_cstr(|name| find(name).cast_const()) };
        *self.gl.borrow_mut() = Some(gl);
        if let Some(surface) = self.area.native().and_then(|native| native.surface()) {
            let picture = Rc::downgrade(self);
            let id = surface.connect_enter_monitor(move |_, _| {
                if let Some(picture) = picture.upgrade() {
                    picture.ask();
                }
            });
            *self.moved.borrow_mut() = Some((surface, id));
        }
        self.ask();
    }

    /// Frees the textures; the area's context must be current.
    pub(crate) fn unrealized(&self) {
        if let Some((surface, id)) = self.moved.borrow_mut().take() {
            surface.disconnect(id);
        }
        self.view.set_paintable(gdk::Paintable::NONE);
        if let Some(gl) = self.gl.borrow_mut().take() {
            for picture in self.pictures.borrow_mut().drain(..) {
                picture.free(&gl);
            }
        }
    }

    /// Frees the textures GTK let go of, after the picture went back to
    /// the window.
    fn trim(&self) {
        if self.on.get() {
            return;
        }
        if let Some(gl) = self.gl.borrow().as_ref() {
            self.area.make_current();
            let mut pictures = self.pictures.borrow_mut();
            for picture in pictures.extract_if(.., |p| !p.is_taken()) {
                picture.free(gl);
            }
        }
    }

    /// The video playing [is_hdr], or no longer.
    pub(crate) fn video(&self, is_hdr: bool) {
        self.hdr.set(is_hdr);
        self.ask();
    }

    /// Asks the compositor how bright the screen is while an HDR video
    /// plays, and has the event thread tell mpv when that changed.
    pub(crate) fn ask(&self) {
        let light = (self.hdr.get() && self.colors.get().is_some())
            .then(|| self.area.native()?.surface())
            .flatten()
            .and_then(|surface| light(&surface))
            .filter(|light| dynamic_range::shows_hdr(light.peak / light.white));
        self.wanted.lock().expect("lock poisoned by a panic").peak = light.map(|light| light.peak);
    }

    /// The event thread's side of it.
    pub(crate) fn follower(self: &Rc<Self>) -> Follower {
        Follower {
            picture: Arc::new(glib::thread_guard::ThreadGuard::new(Rc::downgrade(self))),
            wanted: Arc::clone(&self.wanted),
        }
    }

    fn show(self: &Rc<Self>, on: bool) {
        if self.on.replace(on) == on {
            return;
        }
        SHOWN.store(on, Ordering::Relaxed);
        crate::app_info!(
            "player: the picture goes to {}",
            if on { "an HDR surface" } else { "the window" }
        );
        // GTK hands no surface with rounded corners over: the page squares
        // them.
        (self.emit)("square", json!({"on": on}));
        self.offload.set_visible(on);
        if !on {
            self.view.set_paintable(gdk::Paintable::NONE);
            let picture = Rc::downgrade(self);
            glib::timeout_add_local_once(LET_GO, move || {
                if let Some(picture) = picture.upgrade() {
                    picture.trim();
                }
            });
        }
        self.redraw();
    }

    /// Draws the current frame where it shows: in the area, or here with
    /// GTK's next frame, once per pending one and never while hidden.
    pub(crate) fn redraw(self: &Rc<Self>) {
        if !self.on.get() {
            self.area.queue_render();
            return;
        }
        if self.queued.replace(true) {
            return;
        }
        let picture = Rc::downgrade(self);
        self.area.add_tick_callback(move |_, _| {
            if let Some(picture) = picture.upgrade() {
                picture.queued.set(false);
                picture.draw();
            }
            glib::ControlFlow::Break
        });
    }

    /// Draws the current frame into a texture of its own and shows it.
    fn draw(self: &Rc<Self>) {
        let (renderer, gl) = (self.renderer.borrow(), self.gl.borrow());
        let (Some(renderer), Some(gl), Some(colors), Some(context)) = (
            renderer.as_ref(),
            gl.as_ref(),
            self.colors.get(),
            self.area.context(),
        ) else {
            return;
        };
        self.area.make_current();
        let scale = self.area.scale_factor().max(1);
        let size = (self.area.width() * scale, self.area.height() * scale);
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        let mut pictures = self.pictures.borrow_mut();
        for old in pictures.extract_if(.., |p| p.size != size && !p.is_taken()) {
            old.free(gl);
        }
        let free = pictures
            .iter()
            .position(|p| p.size == size && !p.is_taken());
        let at = match free {
            Some(at) => at,
            None if pictures.len() < MOST_PICTURES => {
                let Some(picture) = Picture::new(gl, size) else {
                    return;
                };
                pictures.push(picture);
                pictures.len() - 1
            }
            None => {
                // The compositor holds them all: again with its next frame.
                self.redraw();
                return;
            }
        };
        let picture = &mut pictures[at];
        // SAFETY: the area's context is current and owns the renderer, the
        // texture and the fence; GTK takes the texture until it calls the
        // release function.
        let texture = unsafe {
            renderer.render.update();
            renderer.render.draw(
                picture.buffer.0.get() as c_int,
                size,
                glow::RGB10_A2 as c_int,
                false,
            );
            if let Some(before) = picture.drawn.take() {
                gl.delete_sync(before);
            }
            picture.drawn = gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0).ok();
            gl.flush();
            let builder = gdk::GLTextureBuilder::new()
                .set_context(Some(&context))
                .set_id(picture.texture.0.get())
                .set_width(size.0)
                .set_height(size.1)
                .set_format(gdk::MemoryFormat::R16g16b16)
                .set_sync(picture.drawn.map(|fence| fence.0.cast_const().cast()));
            (colors.set)(builder.as_ptr().cast(), colors.pq);
            picture.taken.store(true, Ordering::Release);
            let taken = Arc::clone(&picture.taken);
            builder.build_with_release_func(move || taken.store(false, Ordering::Release))
        };
        self.view.set_paintable(Some(&texture));
    }
}

/// Whether the current EGL display hands its textures out, as GTK needs to
/// give them to the compositor.
fn shares_textures(find: &impl Fn(&CStr) -> *mut c_void) -> bool {
    type Current = unsafe extern "C" fn() -> *mut c_void;
    type Query = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    let (current, query) = (find(c"eglGetCurrentDisplay"), find(c"eglQueryString"));
    if current.is_null() || query.is_null() {
        return false;
    }
    // SAFETY: EGL's documented functions; the string is EGL's own and
    // lives as long as the display.
    unsafe {
        let display = std::mem::transmute::<*mut c_void, Current>(current)();
        let names = std::mem::transmute::<*mut c_void, Query>(query)(display, EGL_EXTENSIONS);
        !names.is_null()
            && CStr::from_ptr(names)
                .to_bytes()
                .split(|byte| *byte == b' ')
                .any(|name| name == SHARES_TEXTURES.as_bytes())
    }
}

/// The event thread's side of an [HdrPicture].
pub(crate) struct Follower {
    picture: Arc<glib::thread_guard::ThreadGuard<std::rc::Weak<HdrPicture>>>,
    wanted: Arc<Mutex<Wanted>>,
}

impl Follower {
    /// Runs [act] on the picture, on the GTK thread.
    fn on_picture(&self, act: impl FnOnce(&Rc<HdrPicture>) + Send + 'static) {
        let picture = Arc::clone(&self.picture);
        glib::idle_add_once(move || {
            if let Some(picture) = picture.get_ref().upgrade() {
                act(&picture);
            }
        });
    }

    /// mpv set its video output up for a new picture.
    pub(crate) fn reconfigured(&self, mpv: &Mpv) {
        let transfer = mpv.string("video-params/gamma", 32).unwrap_or_default();
        let is_hdr = dynamic_range::is_hdr_transfer(&transfer);
        self.on_picture(move |picture| {
            if picture.hdr.get() != is_hdr {
                picture.video(is_hdr);
            }
        });
    }

    /// Has mpv draw for the screen asked about last, before the picture
    /// changes places. Never on the GTK thread: mpv may wait for it.
    pub(crate) fn follow(&self, mpv: &Mpv) {
        let peak = {
            let mut wanted = self.wanted.lock().expect("lock poisoned by a panic");
            if wanted.peak == wanted.told {
                return;
            }
            wanted.told = wanted.peak;
            wanted.peak
        };
        for (name, value) in dynamic_range::surface_target(peak) {
            mpv.set_property(name, &value);
        }
        self.on_picture(move |picture| picture.show(peak.is_some()));
    }
}
