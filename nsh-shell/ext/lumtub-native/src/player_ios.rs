//! The player's picture on iPhone and iPad, as the Flutter app's
//! media_kit shows it (vendor/media_kit_video/ios, PlayerLayer.swift and
//! VideoSink.swift): libmpv's avfoundation video output
//! (vendor/media_kit_libs_ios_video/ios/patch) hands each picture, a
//! CVPixelBuffer as VideoToolbox decoded it, to the struct whose address
//! it takes as `wid` ([VoHost]); here it goes into an
//! AVSampleBufferDisplayLayer, which Core Animation draws and picture in
//! picture takes. The subtitles libmpv draws come as a picture of their
//! own (a CGImage), shown in a layer over the video where the picture is
//! fitted; while picture in picture shows, they are drawn into the frames
//! (`pip_compose.rs`), as it shows those alone. Turns and zoom come with each picture and turn the layer; a
//! mirror is the layer's too (mpv's hflip cannot take VideoToolbox
//! frames). The controls TSX draws lie over the view.
//!
//! Android's events are iOS's too: `pip` (`{on}`) when picture
//! in picture starts or ends; commands `pip` (`{auto}`: going home while
//! the video plays opens picture in picture) and `enterPip`. Now Playing,
//! the audio session and picture in picture are `apple_media.rs`'s.
//!
//! While the app is in the background without picture in picture, no
//! picture is decoded (`vid=no`), as the Flutter app's
//! `setBackgroundAudioOnly`; it comes back when the app does.
//!
//! The struct libmpv holds and what it calls back are never freed: mpv may
//! hold the address for as long as the process runs. What they point to
//! (the layers, the last picture) is let go when the player goes.

use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use dispatch2::{DispatchQueue, DispatchTime};
use nsh_core::JsonValue;
use nsh_platform_ios::{ComponentContext, Components, NativeComponent};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool, NSObject};
use objc2::{
    ClassType, DefinedClass, Encode, Encoding, MainThreadMarker, MainThreadOnly, define_class,
    msg_send,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use objc2_ui_kit::{UIResponder, UIView};
use serde_json::json;

use crate::apple_media::{
    self, CFRelease, CFRetain, CMTime, CMTimebaseGetTime, Clock, MainObject, MediaControls, Pip,
    PipWindow, on_main,
};
use lumtub_player::pip_return::{self, PipReturn};
use lumtub_player::sound_held::{SoundHeld, SoundNotice};

use crate::mpv::Mpv;
use crate::pip_compose::Composer;
use crate::player::{self, Controls, Emit, Running, Shown};
use crate::subtitle_canvas::canvas;

/// "LUMTUBV1": the version of [VoHost] the video output takes.
const VO_MAGIC: u64 = 0x4c55_4d54_5542_5631;
/// How long after going to the background the picture stops, unless
/// picture in picture opened meanwhile.
const BACKGROUND_WAIT: Duration = Duration::from_millis(600);

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    // What the subtitle fonts have is read ahead, off the UI thread.
    lumtub_net::http::runtime().spawn_blocking(crate::sub_style::fallbacks);
    crate::screen_hdr::prime();
    // Before the first video, which may be a local file that asks nothing of
    // the hardware first.
    lumtub_player::hw_decode::register_supplemental();
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

type FrameFn = unsafe extern "C" fn(*mut c_void, *mut c_void, i64, f64) -> bool;
type OverlayFn = unsafe extern "C" fn(*mut c_void, *mut c_void, f64, f64, f64, f64, f64, f64);
type ClearFn = unsafe extern "C" fn(*mut c_void, bool);

/// `struct lumtub_vo_host` of the video output's patch.
#[repr(C)]
struct VoHost {
    magic: u64,
    ctx: *const Sink,
    frame: FrameFn,
    overlay: OverlayFn,
    clear: ClearFn,
    /// How tall the subtitles' canvas is in pixels, and its width over its
    /// height (a double's bits); 0: the picture's own (`canvas`).
    canvas_height: AtomicI64,
    canvas_aspect: AtomicU64,
}

const _: () = assert!(std::mem::size_of::<VoHost>() == 56);

// SAFETY: the host is read by the video output's thread and written only
// through its atomics; the sink it names is `Sync`.
unsafe impl Sync for VoHost {}

/// A Core Foundation object retained here and released when dropped.
struct Retainer(*const c_void);

impl Retainer {
    /// Retains [object]; none for null.
    fn retain(object: *const c_void) -> Option<Retainer> {
        if object.is_null() {
            return None;
        }
        // SAFETY: a live Core Foundation object the caller lends.
        unsafe { CFRetain(object) };
        Some(Retainer(object))
    }
}

impl Drop for Retainer {
    fn drop(&mut self) {
        // SAFETY: retained in `retain`.
        unsafe { CFRelease(self.0) };
    }
}

// SAFETY: CVPixelBuffers and CGImages are immutable once handed over and
// may be retained and released on any thread.
unsafe impl Send for Retainer {}
// SAFETY: as above.
unsafe impl Sync for Retainer {}

/// The display layer, which takes pictures from any thread: its enqueue
/// and flush are made for a queue of the caller's.
struct DisplayLayer(Retained<AnyObject>);

// SAFETY: only `enqueueSampleBuffer:`, `flush`, `flushAndRemoveImage`,
// `status` and `requiresFlushToResumeDecoding` are sent off the main
// thread, which AVSampleBufferDisplayLayer allows from any queue.
unsafe impl Send for DisplayLayer {}
// SAFETY: as above.
unsafe impl Sync for DisplayLayer {}

/// The subtitles' picture and where it goes: [x, y, width, height] of a
/// canvas [canvas] wide and high, from the top left.
struct Overlay {
    image: Retainer,
    place: [f64; 4],
    canvas: (f64, f64),
}

/// What the view shows besides the picture, shared with the sink.
#[derive(Default)]
struct Look {
    overlay: Option<Overlay>,
    /// Degrees clockwise: 0, 90, 180 or 270.
    rotate: i64,
    zoom: f64,
    mirror: bool,
    /// `contain`, `fill` or `cover`.
    fit: &'static str,
    /// The warm light's colour (0xRRGGBB); white for none.
    warm: u32,
    /// The view's width over its height; 0 until known.
    view_aspect: f64,
    /// The screen's short side in pixels.
    screen: i64,
    /// Whether picture in picture shows.
    pip: Arc<AtomicBool>,
}

impl Look {
    /// Tells the video output the canvas to draw the subtitles on.
    fn store_canvas(&self, host: &VoHost) {
        let pip = self.pip.load(Ordering::SeqCst);
        let (aspect, height) = canvas(self.view_aspect, pip, self.screen);
        host.canvas_height.store(height, Ordering::Relaxed);
        host.canvas_aspect
            .store(aspect.to_bits(), Ordering::Relaxed);
    }
}

/// What the video output's callbacks reach while the player lives.
struct SinkParts {
    layer: DisplayLayer,
    clock: Arc<Clock>,
    view: MainObject,
    look: Arc<Mutex<Look>>,
    last: Option<Retainer>,
    host: &'static VoHost,
    composer: Composer,
}

/// The context the video output calls back with.
struct Sink {
    parts: Mutex<Option<SinkParts>>,
}

/// CoreMedia's `CMSampleTimingInfo`.
#[repr(C)]
struct SampleTiming {
    duration: CMTime,
    presentation: CMTime,
    decode: CMTime,
}

/// A `CMSampleBufferRef`, as messages take it.
#[repr(transparent)]
struct SampleBuffer(*mut c_void);

// SAFETY: a pointer to CoreMedia's opaque `struct opaqueCMSampleBuffer`.
unsafe impl Encode for SampleBuffer {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

/// A `CMTimebaseRef`, as messages take it.
#[repr(transparent)]
struct Timebase(*mut c_void);

// SAFETY: a pointer to CoreMedia's opaque `struct OpaqueCMTimebase`.
unsafe impl Encode for Timebase {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("OpaqueCMTimebase", &[]));
}

/// CoreGraphics' `CGAffineTransform`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct AffineTransform {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
    pub(crate) d: f64,
    pub(crate) tx: f64,
    pub(crate) ty: f64,
}

// SAFETY: the layout and encoding of `CGAffineTransform` on 64-bit iOS.
unsafe impl Encode for AffineTransform {
    const ENCODING: Encoding = Encoding::Struct("CGAffineTransform", &[f64::ENCODING; 6]);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionCreateForImageBuffer(
        allocator: *const c_void,
        image: *const c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn CMSampleBufferCreateReadyWithImageBuffer(
        allocator: *const c_void,
        image: *const c_void,
        format: *mut c_void,
        timing: *const SampleTiming,
        out: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferIsPlanar(buffer: *const c_void) -> u8;
    fn CVPixelBufferGetWidth(buffer: *const c_void) -> usize;
    fn CVPixelBufferGetHeight(buffer: *const c_void) -> usize;
    fn CVBufferCopyAttachment(
        buffer: *const c_void,
        key: *const c_void,
        mode: *mut u32,
    ) -> *const c_void;
    fn CVBufferSetAttachment(
        buffer: *const c_void,
        key: *const c_void,
        value: *const c_void,
        mode: u32,
    );
    static kCVImageBufferYCbCrMatrixKey: *const c_void;
    static kCVImageBufferYCbCrMatrix_ITU_R_709_2: *const c_void;
    static kCVImageBufferYCbCrMatrix_ITU_R_601_4: *const c_void;
    static kCVImageBufferColorPrimariesKey: *const c_void;
    static kCVImageBufferColorPrimaries_ITU_R_709_2: *const c_void;
    static kCVImageBufferColorPrimaries_EBU_3213: *const c_void;
    static kCVImageBufferColorPrimaries_SMPTE_C: *const c_void;
    static kCVImageBufferTransferFunctionKey: *const c_void;
    static kCVImageBufferTransferFunction_ITU_R_709_2: *const c_void;
}

/// `kCVAttachmentMode_ShouldPropagate`.
const PROPAGATE: u32 = 1;
/// `AVQueuedSampleBufferRenderingStatusFailed`.
const LAYER_FAILED: isize = 2;

/// Names the colours of a picture whose decoder named none
/// (VideoSink.swift `tagColours`): BT.709 from 1280 wide or more than 576
/// lines, BT.601 below. Left untagged, an HD picture shown with BT.601
/// comes out too red.
fn tag_colours(buffer: *const c_void) {
    // SAFETY: a live CVPixelBuffer; the attachments read are released, the
    // ones set are CoreVideo's constants.
    unsafe {
        if CVPixelBufferIsPlanar(buffer) == 0 {
            return;
        }
        let has = |key: *const c_void| {
            let value = CVBufferCopyAttachment(buffer, key, std::ptr::null_mut());
            if value.is_null() {
                false
            } else {
                CFRelease(value);
                true
            }
        };
        if has(kCVImageBufferYCbCrMatrixKey) {
            return;
        }
        let width = CVPixelBufferGetWidth(buffer);
        let height = CVPixelBufferGetHeight(buffer);
        let hd = width >= 1280 || height > 576;
        CVBufferSetAttachment(
            buffer,
            kCVImageBufferYCbCrMatrixKey,
            if hd {
                kCVImageBufferYCbCrMatrix_ITU_R_709_2
            } else {
                kCVImageBufferYCbCrMatrix_ITU_R_601_4
            },
            PROPAGATE,
        );
        if !has(kCVImageBufferColorPrimariesKey) {
            let primaries = if hd {
                kCVImageBufferColorPrimaries_ITU_R_709_2
            } else if height == 576 {
                kCVImageBufferColorPrimaries_EBU_3213
            } else {
                kCVImageBufferColorPrimaries_SMPTE_C
            };
            CVBufferSetAttachment(
                buffer,
                kCVImageBufferColorPrimariesKey,
                primaries,
                PROPAGATE,
            );
        }
        if !has(kCVImageBufferTransferFunctionKey) {
            CVBufferSetAttachment(
                buffer,
                kCVImageBufferTransferFunctionKey,
                kCVImageBufferTransferFunction_ITU_R_709_2,
                PROPAGATE,
            );
        }
    }
}

impl SinkParts {
    /// Shows the last picture; while picture in picture shows, which takes
    /// the frames alone, turned, mirrored and zoomed itself with the
    /// subtitles and the warm light drawn into it.
    fn show(&mut self) -> bool {
        let Some(last) = &self.last else {
            return false;
        };
        let made = {
            let look = self.look.lock().expect("lock poisoned by a panic");
            let subtitles = look
                .overlay
                .as_ref()
                .map(|o| (o.image.0, o.place, o.canvas));
            let warm =
                Some(look.warm).filter(|w| w & apple_media::NO_WARMTH != apple_media::NO_WARMTH);
            let moved = (look.rotate, look.mirror, look.zoom);
            let changed = moved != (0, false, 1.0) || subtitles.is_some() || warm.is_some();
            if look.pip.load(Ordering::SeqCst) && changed {
                tag_colours(last.0);
                self.composer
                    .compose(last.0, subtitles, warm, moved)
                    // Retained for this, and released once enqueued.
                    .map(Retainer)
            } else {
                None
            }
        };
        self.enqueue(made.as_ref().map_or(last.0, |buffer| buffer.0))
    }

    /// Shows [buffer] (a CVPixelBuffer) now, on the layer's clock.
    fn enqueue(&self, buffer: *const c_void) -> bool {
        tag_colours(buffer);
        let mut format: *mut c_void = std::ptr::null_mut();
        // SAFETY: a live CVPixelBuffer; the description made is released
        // below.
        if unsafe {
            CMVideoFormatDescriptionCreateForImageBuffer(std::ptr::null(), buffer, &mut format)
        } != 0
            || format.is_null()
        {
            return false;
        }
        let invalid = CMTime::invalid();
        let timing = SampleTiming {
            duration: invalid,
            // SAFETY: the clock's timebase lives as long as the clock.
            presentation: unsafe { CMTimebaseGetTime(self.clock.timebase()) },
            decode: invalid,
        };
        let mut sample: *mut c_void = std::ptr::null_mut();
        // SAFETY: the buffer and its description; the sample made is
        // released after the layer took it.
        let made = unsafe {
            CMSampleBufferCreateReadyWithImageBuffer(
                std::ptr::null(),
                buffer,
                format,
                &timing,
                &mut sample,
            )
        };
        // SAFETY: made above.
        unsafe { CFRelease(format) };
        if made != 0 || sample.is_null() {
            return false;
        }
        self.resume();
        // SAFETY: AVSampleBufferDisplayLayer's documented API, which takes
        // its own reference to the sample.
        let _: () = unsafe { msg_send![&self.layer.0, enqueueSampleBuffer: SampleBuffer(sample)] };
        // SAFETY: made above.
        unsafe { CFRelease(sample) };
        true
    }

    /// A layer iOS interrupted in the background shows nothing more until
    /// it is flushed.
    fn resume(&self) {
        // SAFETY: AVSampleBufferDisplayLayer's documented getters.
        let (status, flush): (isize, Bool) = unsafe {
            (
                msg_send![&self.layer.0, status],
                msg_send![&self.layer.0, requiresFlushToResumeDecoding],
            )
        };
        if status == LAYER_FAILED || flush.as_bool() {
            // SAFETY: as above.
            let _: () = unsafe { msg_send![&self.layer.0, flush] };
        }
    }

    /// Lays the view out again on the main thread, for a new look.
    fn relayout(&self) {
        let view = MainObject(self.view.0.clone());
        on_main(move || {
            let view = view;
            // SAFETY: UIView's documented API, on the main thread.
            let _: () = unsafe { msg_send![&view.0, setNeedsLayout] };
        });
    }
}

impl Sink {
    fn frame(&self, picture: *mut c_void, rotate: i64, zoom: f64) -> bool {
        let mut parts = self.parts.lock().expect("lock poisoned by a panic");
        let Some(parts) = parts.as_mut() else {
            return false;
        };
        if let Some(picture) = Retainer::retain(picture) {
            parts.last = Some(picture);
        }
        let zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        };
        let rotate = rotate.rem_euclid(360) / 90 * 90;
        let turned = {
            let mut look = parts.look.lock().expect("lock poisoned by a panic");
            let turned = look.rotate != rotate || (look.zoom - zoom).abs() > 1e-3;
            look.rotate = rotate;
            look.zoom = zoom;
            turned
        };
        if turned {
            parts.relayout();
        }
        parts.show()
    }

    /// The warm light changed: while picture in picture shows, the frame
    /// shown carries it, also while paused.
    fn relight(&self) {
        let mut parts = self.parts.lock().expect("lock poisoned by a panic");
        let Some(parts) = parts.as_mut() else {
            return;
        };
        let pip = parts
            .look
            .lock()
            .expect("lock poisoned by a panic")
            .pip
            .load(Ordering::SeqCst);
        if pip {
            parts.show();
        }
    }

    /// Picture in picture started or ended: the frame shown and the layer
    /// of subtitles follow, also while paused.
    fn pip_changed(&self) {
        let mut parts = self.parts.lock().expect("lock poisoned by a panic");
        let Some(parts) = parts.as_mut() else {
            return;
        };
        {
            let look = parts.look.lock().expect("lock poisoned by a panic");
            look.store_canvas(parts.host);
            if !look.pip.load(Ordering::SeqCst) {
                parts.composer.flush();
            }
        }
        parts.show();
        parts.relayout();
    }

    fn overlay(&self, image: *mut c_void, place: [f64; 4], canvas: (f64, f64)) {
        let parts = self.parts.lock().expect("lock poisoned by a panic");
        let Some(parts) = parts.as_ref() else {
            return;
        };
        parts.look.lock().expect("lock poisoned by a panic").overlay =
            Retainer::retain(image).map(|image| Overlay {
                image,
                place,
                canvas,
            });
        parts.relayout();
    }

    fn clear(&self, remove: bool) {
        let mut parts = self.parts.lock().expect("lock poisoned by a panic");
        let Some(parts) = parts.as_mut() else {
            return;
        };
        parts.last = None;
        // SAFETY: AVSampleBufferDisplayLayer's documented API.
        unsafe {
            if remove {
                let _: () = msg_send![&parts.layer.0, flushAndRemoveImage];
            } else {
                // A seek or a new file: what waits goes, the picture shown
                // stays until the next one comes.
                let _: () = msg_send![&parts.layer.0, flush];
            }
        }
        parts.look.lock().expect("lock poisoned by a panic").overlay = None;
        parts.relayout();
    }
}

/// The video output's thread hands a picture; null shows the last again.
///
/// # Safety
/// [ctx] is a [Sink] that is never freed; [picture] a CVPixelBuffer or null.
unsafe extern "C" fn vo_frame(
    ctx: *mut c_void,
    picture: *mut c_void,
    rotate: i64,
    zoom: f64,
) -> bool {
    // SAFETY: as above.
    let sink = unsafe { &*ctx.cast::<Sink>() };
    // mpv's thread never drains an autorelease pool of its own.
    autoreleasepool(|_| sink.frame(picture, rotate, zoom))
}

/// The subtitles' picture (a CGImage, null for none) and where it goes.
///
/// # Safety
/// As [vo_frame]; [image] a CGImage or null.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn vo_overlay(
    ctx: *mut c_void,
    image: *mut c_void,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    canvas_width: f64,
    canvas_height: f64,
) {
    // SAFETY: as above.
    let sink = unsafe { &*ctx.cast::<Sink>() };
    autoreleasepool(|_| {
        sink.overlay(image, [x, y, width, height], (canvas_width, canvas_height));
    });
}

/// Playback was reset; with [remove] the picture shown goes too.
///
/// # Safety
/// As [vo_frame].
unsafe extern "C" fn vo_clear(ctx: *mut c_void, remove: bool) {
    // SAFETY: as above.
    let sink = unsafe { &*ctx.cast::<Sink>() };
    autoreleasepool(|_| sink.clear(remove));
}

/// What the view lays out.
struct ViewParts {
    display: Retained<AnyObject>,
    subtitles: Retained<AnyObject>,
    /// Multiplied into the picture and the subtitles: the warm light.
    warm: Retained<AnyObject>,
    look: Arc<Mutex<Look>>,
    host: &'static VoHost,
}

define_class!(
    /// The view the picture is in: the display layer, turned and zoomed in
    /// its middle, and the subtitles over it.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumtubPlayerView"]
    #[ivars = ViewParts]
    struct PlayerView;

    impl PlayerView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: calling the superclass implementation.
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            self.lay_out();
        }
    }
);

/// The name of an AVFoundation constant for how a picture fills its layer.
fn gravity(fit: &str) -> &'static std::ffi::CStr {
    match fit {
        "fill" => c"AVLayerVideoGravityResize",
        "cover" => c"AVLayerVideoGravityResizeAspectFill",
        _ => c"AVLayerVideoGravityResizeAspect",
    }
}

impl PlayerView {
    fn new(mtm: MainThreadMarker, parts: ViewParts) -> Retained<PlayerView> {
        let this = PlayerView::alloc(mtm).set_ivars(parts);
        // SAFETY: UIView's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] }
    }

    /// Places the picture and the subtitles in the view's bounds.
    fn lay_out(&self) {
        let parts = self.ivars();
        let bounds = self.bounds();
        let (width, height) = (bounds.size.width, bounds.size.height);
        let mut look = parts.look.lock().expect("lock poisoned by a panic");
        if width > 0.0 && height > 0.0 {
            look.view_aspect = width / height;
            look.store_canvas(parts.host);
        }
        let Some(transaction) = apple_media::class(c"CATransaction") else {
            return;
        };
        // SAFETY: Core Animation's documented API, on the main thread.
        unsafe {
            let _: () = msg_send![transaction, begin];
            let _: () = msg_send![transaction, setDisableActions: Bool::YES];
        }
        // In picture in picture the frames are turned themselves.
        let (rotate, mirror, zoom) = if look.pip.load(Ordering::SeqCst) {
            (0, false, 1.0)
        } else {
            (look.rotate, look.mirror, look.zoom)
        };
        let sideways = rotate % 180 == 90;
        let size = if sideways {
            CGSize::new(height, width)
        } else {
            CGSize::new(width, height)
        };
        let angle = (rotate as f64).to_radians();
        let zoom = if zoom > 0.0 { zoom } else { 1.0 };
        let across = if mirror { -zoom } else { zoom };
        let (sin, cos) = angle.sin_cos();
        let turn = AffineTransform {
            a: cos * across,
            b: sin * across,
            c: -sin * zoom,
            d: cos * zoom,
            tx: 0.0,
            ty: 0.0,
        };
        let gravity = gravity(look.fit);
        // SAFETY: CALayer's and AVSampleBufferDisplayLayer's documented
        // setters, on the main thread; the gravity is AVFoundation's.
        unsafe {
            let display = &parts.display;
            let _: () = msg_send![display, setAffineTransform: turn];
            let _: () = msg_send![display, setBounds: CGRect::new(CGPoint::ZERO, size)];
            let _: () = msg_send![display, setPosition: CGPoint::new(width / 2.0, height / 2.0)];
            if let Some(gravity) = apple_media::constant(gravity) {
                let _: () = msg_send![display, setVideoGravity: &*gravity];
            }
            let warm = &parts.warm;
            let full = CGRect::new(CGPoint::ZERO, CGSize::new(width, height));
            let _: () = msg_send![warm, setFrame: full];
            let off = look.warm & apple_media::NO_WARMTH == apple_media::NO_WARMTH;
            let _: () = msg_send![warm, setHidden: Bool::new(off)];
        }
        apple_media::set_background(&parts.warm, look.warm);
        // In picture in picture the frames carry them.
        let overlay = look
            .overlay
            .as_ref()
            .filter(|_| !look.pip.load(Ordering::SeqCst));
        self.place_subtitles(overlay, width, height);
        // SAFETY: as above.
        let _: () = unsafe { msg_send![transaction, commit] };
    }

    /// The subtitles' picture where its canvas, fitted into the view in
    /// its middle, has it.
    fn place_subtitles(&self, overlay: Option<&Overlay>, width: f64, height: f64) {
        let layer = &self.ivars().subtitles;
        let fitted =
            overlay.filter(|o| o.canvas.0 > 0.0 && o.canvas.1 > 0.0 && width > 0.0 && height > 0.0);
        let Some(overlay) = fitted else {
            // SAFETY: CALayer's documented setters, on the main thread.
            unsafe {
                let _: () = msg_send![layer, setHidden: Bool::YES];
                let _: () = msg_send![layer, setContents: std::ptr::null::<AnyObject>()];
            }
            return;
        };
        let (canvas_width, canvas_height) = overlay.canvas;
        let scale = (width / canvas_width).min(height / canvas_height);
        let left = (width - canvas_width * scale) / 2.0;
        let top = (height - canvas_height * scale) / 2.0;
        let [x, y, w, h] = overlay.place;
        let frame = CGRect::new(
            CGPoint::new(left + x * scale, top + y * scale),
            CGSize::new(w * scale, h * scale),
        );
        // SAFETY: as above; a layer's contents may be a CGImage, which it
        // retains.
        unsafe {
            let _: () =
                msg_send![layer, setContents: overlay.image.0.cast::<AnyObject>().cast_mut()];
            let _: () = msg_send![layer, setFrame: frame];
            let _: () = msg_send![layer, setHidden: Bool::NO];
        }
    }
}

/// Whether the picture is off because the app is in the background, and
/// whether the page asked for the sound alone itself.
#[derive(Default)]
struct Away {
    off: AtomicBool,
    audio_only: AtomicBool,
}

struct Player {
    view: Retained<PlayerView>,
    emit: Emit,
    running: Option<Running>,
    sink: &'static Sink,
    controls: Option<Arc<MediaControls>>,
    pip: Option<Pip>,
    shown: Shown,
    look: Arc<Mutex<Look>>,
    away: Arc<Away>,
    observers: Vec<Retained<AnyObject>>,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let mtm = MainThreadMarker::new().expect("native components are made on the main thread");
        let emit: Emit = Arc::new(move |name: &str, data: JsonValue| context.emit(name, data));
        if !apple_media::frameworks() {
            crate::app_warn!("player: AVFoundation, AVKit or MediaPlayer is missing");
        }
        apple_media::audio_session();
        let look = Arc::new(Mutex::new(Look {
            zoom: 1.0,
            fit: "contain",
            warm: apple_media::warm_now(),
            screen: screen_short_side(),
            ..Look::default()
        }));
        let display: Option<Retained<AnyObject>> =
            apple_media::class(c"AVSampleBufferDisplayLayer")
                // SAFETY: AVSampleBufferDisplayLayer's documented initializer.
                .map(|cls| unsafe { msg_send![cls, new] });
        let layer = || -> Option<Retained<AnyObject>> {
            let cls = apple_media::class(c"CALayer")?;
            // SAFETY: CALayer's documented initializer.
            Some(unsafe { msg_send![cls, new] })
        };
        let (subtitles, warm) = (layer(), layer());
        let clock = Clock::new().map(Arc::new);
        // The struct mpv takes as `wid` and its context, for good.
        let sink: &'static Sink = Box::leak(Box::new(Sink {
            parts: Mutex::new(None),
        }));
        let host: &'static VoHost = Box::leak(Box::new(VoHost {
            magic: VO_MAGIC,
            ctx: sink,
            frame: vo_frame,
            overlay: vo_overlay,
            clear: vo_clear,
            canvas_height: AtomicI64::new(0),
            canvas_aspect: AtomicU64::new(0),
        }));
        let (Some(display), Some(subtitles), Some(warm), Some(clock)) =
            (display, subtitles, warm, clock)
        else {
            crate::app_warn!("player: no layer for the picture");
            let view = PlayerView::new(
                mtm,
                ViewParts {
                    // SAFETY: NSObject's documented initializer, as a stand-in.
                    display: unsafe { msg_send![NSObject::class(), new] },
                    // SAFETY: as above.
                    subtitles: unsafe { msg_send![NSObject::class(), new] },
                    // SAFETY: as above.
                    warm: unsafe { msg_send![NSObject::class(), new] },
                    look: Arc::clone(&look),
                    host,
                },
            );
            return Player {
                view,
                emit,
                running: None,
                sink,
                controls: None,
                pip: None,
                shown: Shown::default(),
                look,
                away: Arc::default(),
                observers: Vec::new(),
            };
        };
        // SAFETY: the layers' documented setters; the timebase is the
        // clock's, which the layer retains. Multiply: black stays black and
        // white takes the warm light's colour (PlayerSurface's `warm`).
        unsafe {
            let _: () = msg_send![&display, setControlTimebase: Timebase(clock.timebase())];
            let _: () = msg_send![&subtitles, setHidden: Bool::YES];
            let multiply = NSString::from_str("multiplyBlendMode");
            let _: () = msg_send![&warm, setCompositingFilter: &*multiply];
            let _: () = msg_send![&warm, setHidden: Bool::YES];
        }
        let view = PlayerView::new(
            mtm,
            ViewParts {
                display: display.clone(),
                subtitles: subtitles.clone(),
                warm: warm.clone(),
                look: Arc::clone(&look),
                host,
            },
        );
        view.setUserInteractionEnabled(false);
        view.setClipsToBounds(true);
        // SAFETY: UIView's and CALayer's documented API, on the main thread.
        unsafe {
            if let Some(black) = apple_media::class(c"UIColor") {
                let black: Retained<AnyObject> = msg_send![black, blackColor];
                let _: () = msg_send![&*view, setBackgroundColor: &*black];
            }
            let layer: Retained<AnyObject> = msg_send![&*view, layer];
            let _: () = msg_send![&layer, addSublayer: &*display];
            let _: () = msg_send![&layer, addSublayer: &*subtitles];
            let _: () = msg_send![&layer, addSublayer: &*warm];
        }
        *sink.parts.lock().expect("lock poisoned by a panic") = Some(SinkParts {
            layer: DisplayLayer(display.clone()),
            clock: Arc::clone(&clock),
            view: MainObject(view.clone().into()),
            look: Arc::clone(&look),
            last: None,
            host,
            composer: Composer::default(),
        });
        let address = std::ptr::from_ref(host) as usize;
        let running = player::start(
            &video_options(address),
            Arc::clone(&emit),
            Box::new(|_: &Mpv, _| {}),
        );
        let mut controls = None;
        let mut pip = None;
        if let Some(running) = &running {
            let made = Arc::new(MediaControls::new(
                Arc::clone(&running.mpv),
                Arc::clone(&emit),
                Arc::clone(&clock),
            ));
            *running.media.lock().expect("lock poisoned by a panic") =
                Some(Arc::clone(&made) as Arc<dyn Controls>);
            controls = Some(made);
            let active = Arc::clone(&look.lock().expect("lock poisoned by a panic").pip);
            pip = Pip::new(
                &display,
                Arc::clone(&running.mpv),
                Arc::clone(&emit),
                clock,
                active,
                Box::new(move || sink.pip_changed()),
            );
        }
        let away = Arc::<Away>::default();
        let observers = match (&running, &pip) {
            (Some(running), pip) => observe(
                Arc::downgrade(&running.mpv),
                Arc::clone(&away),
                pip.as_ref().map(Pip::window),
            ),
            _ => Vec::new(),
        };
        Player {
            view,
            emit,
            running,
            sink,
            controls,
            pip,
            shown: Shown::default(),
            look,
            away,
            observers,
        }
    }
}

/// The options media_kit sets on iOS (NativeVideoController): the
/// avfoundation output, drawing through the struct at [address]; the
/// audio session not shared with other apps' sound, so Now Playing shows
/// this one (the Flutter app's default, 混音 off); and the subtitle fonts
/// the app carries.
fn video_options(address: usize) -> Vec<(&'static str, String)> {
    let mut options = vec![
        ("vo", "avfoundation".to_owned()),
        ("wid", address.to_string()),
        ("vid", "auto".to_owned()),
        ("audio-exclusive", "yes".to_owned()),
    ];
    // Those only: looking through Core Text ran for seconds on mpv's video
    // thread, which stalled playback.
    if let Some(fonts) = crate::font_packs::subtitle_folder() {
        let fonts = fonts.to_string_lossy().into_owned();
        options.extend([
            ("sub-font-provider", "none".to_owned()),
            ("sub-fonts-dir", fonts.clone()),
            // The bullet chat is drawn as OSD.
            ("osd-font-provider", "none".to_owned()),
            ("osd-fonts-dir", fonts),
        ]);
    }
    options
}

/// The screen's short side in pixels.
fn screen_short_side() -> i64 {
    let Some(screen) = apple_media::class(c"UIScreen") else {
        return 0;
    };
    // SAFETY: UIScreen's documented API, on the main thread.
    let bounds: CGRect = unsafe {
        let screen: Retained<AnyObject> = msg_send![screen, mainScreen];
        msg_send![&screen, nativeBounds]
    };
    bounds.size.width.min(bounds.size.height).max(0.0) as i64
}

/// Whether the app is in the background now. Main thread.
fn in_background() -> bool {
    app_state() == 2
}

/// The app's state (`UIApplicationState`): 0 active, 1 inactive, 2 in the
/// background; active where there is no application to ask. Main thread.
fn app_state() -> isize {
    let Some(application) = apple_media::class(c"UIApplication") else {
        return 0;
    };
    // SAFETY: UIApplication's documented API, on the main thread.
    unsafe {
        let application: Retained<AnyObject> = msg_send![application, sharedApplication];
        msg_send![&application, applicationState]
    }
}

/// Stops decoding pictures a moment after the app goes to the background,
/// unless picture in picture shows them, and starts again when it comes
/// back; the observers, to remove. They hold libmpv weakly: the system
/// can keep their blocks a while after they are removed.
fn observe(mpv: Weak<Mpv>, away: Arc<Away>, window: Option<PipWindow>) -> Vec<Retained<AnyObject>> {
    let pip = window.as_ref().map(|window| Arc::clone(&window.active));
    let Some(center) = apple_media::class(c"NSNotificationCenter") else {
        return Vec::new();
    };
    // SAFETY: NSNotificationCenter's documented API.
    let center: Retained<AnyObject> = unsafe { msg_send![center, defaultCenter] };
    let main: Option<Retained<AnyObject>> = apple_media::class(c"NSOperationQueue")
        // SAFETY: NSOperationQueue's documented API.
        .map(|cls| unsafe { msg_send![cls, mainQueue] });
    let mut observers = Vec::new();
    for (name, background) in [
        (c"UIApplicationDidEnterBackgroundNotification", true),
        (c"UIApplicationWillEnterForegroundNotification", false),
    ] {
        let Some(name) = apple_media::constant(name) else {
            continue;
        };
        let (mpv, away, pip) = (Weak::clone(&mpv), Arc::clone(&away), pip.clone());
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<AnyObject>| {
            if !background {
                if away.off.swap(false, Ordering::SeqCst)
                    && !away.audio_only.load(Ordering::SeqCst)
                    && let Some(mpv) = mpv.upgrade()
                {
                    mpv.set_property("vid", "auto");
                }
                if let Some(mpv) = mpv.upgrade() {
                    crate::engine_options::background(&mpv, false);
                }
                return;
            }
            let (mpv, away, pip) = (Weak::clone(&mpv), Arc::clone(&away), pip.clone());
            let later = move || {
                let showing = pip.as_ref().is_some_and(|p| p.load(Ordering::SeqCst));
                if in_background()
                    && !showing
                    && let Some(mpv) = mpv.upgrade()
                {
                    crate::engine_options::background(&mpv, true);
                }
                if in_background()
                    && !showing
                    && !away.off.swap(true, Ordering::SeqCst)
                    && let Some(mpv) = mpv.upgrade()
                {
                    mpv.set_property("vid", "no");
                }
            };
            match DispatchTime::try_from(BACKGROUND_WAIT) {
                Ok(when) => {
                    let _ = DispatchQueue::main().after(when, later);
                }
                Err(()) => later(),
            }
        });
        // SAFETY: NSNotificationCenter's documented API; the observer it
        // gives back is removed when the player goes.
        let observer: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                &center,
                addObserverForName: &*name,
                object: std::ptr::null::<AnyObject>(),
                queue: main.as_deref(),
                usingBlock: &*block
            ]
        };
        observers.extend(observer);
    }
    let sound = Weak::clone(&mpv);
    // Short of memory: the smaller cache at once (`onMemoryPressure`).
    if let Some(name) = apple_media::constant(c"UIApplicationDidReceiveMemoryWarningNotification") {
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<AnyObject>| {
            if let Some(mpv) = mpv.upgrade() {
                crate::app_info!("player: the system is short of memory");
                crate::engine_options::background(&mpv, true);
            }
        });
        // SAFETY: NSNotificationCenter's documented API; the observer it
        // gives back is removed when the player goes.
        let observer: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                &center,
                addObserverForName: &*name,
                object: std::ptr::null::<AnyObject>(),
                queue: main.as_deref(),
                usingBlock: &*block
            ]
        };
        observers.extend(observer);
    }
    observers.extend(hear_sound(&center, main.as_deref(), sound));
    // Back from the background the video belongs in the app again: the
    // floating window closes (`lumtub_player::pip_return`). The app's own
    // notices and its scene's, since their order differs between systems.
    if let Some(window) = window {
        let returning = Arc::new(Mutex::new(PipReturn::default()));
        for (name, notice) in [
            (c"UIApplicationDidEnterBackgroundNotification", Notice::Left),
            (c"UISceneDidEnterBackgroundNotification", Notice::Left),
            (
                c"UIApplicationWillEnterForegroundNotification",
                Notice::Entering,
            ),
            (c"UISceneWillEnterForegroundNotification", Notice::Entering),
            (c"UIApplicationDidBecomeActiveNotification", Notice::Active),
            (c"UISceneDidActivateNotification", Notice::Active),
        ] {
            let Some(name) = apple_media::constant(name) else {
                continue;
            };
            let (window, returning) = (window.clone(), Arc::clone(&returning));
            let block = block2::RcBlock::new(move |_: std::ptr::NonNull<AnyObject>| {
                let close = {
                    let mut returning = returning.lock().expect("lock poisoned by a panic");
                    match notice {
                        Notice::Left => {
                            returning.left_app();
                            false
                        }
                        // In a scene, the app can be active by now.
                        Notice::Entering => returning.entering_foreground(app_state() == 0),
                        Notice::Active => returning.became_active(true),
                    }
                };
                if close && window.active.load(Ordering::SeqCst) {
                    crate::app_info!("player: back in the app, picture in picture closes");
                    close_again(window.clone(), window.ask(), pip_return::CLOSE_TRIES);
                }
            });
            // SAFETY: NSNotificationCenter's documented API; the observer it
            // gives back is removed when the player goes.
            let observer: Option<Retained<AnyObject>> = unsafe {
                msg_send![
                    &center,
                    addObserverForName: &*name,
                    object: std::ptr::null::<AnyObject>(),
                    queue: main.as_deref(),
                    usingBlock: &*block
                ]
            };
            observers.extend(observer);
        }
    }
    observers
}

/// Pauses the video while a call has the sound and when the headphones are
/// pulled out (`sound_notice`); the observers, to remove.
fn hear_sound(
    center: &AnyObject,
    main: Option<&AnyObject>,
    mpv: Weak<Mpv>,
) -> Vec<Retained<AnyObject>> {
    let held = Arc::<Mutex<SoundHeld>>::default();
    let mut observers = Vec::new();
    for (name, read) in [
        (
            c"AVAudioSessionInterruptionNotification",
            interruption as fn(&AnyObject) -> Option<SoundNotice>,
        ),
        (c"AVAudioSessionRouteChangeNotification", unplugged),
    ] {
        let Some(name) = apple_media::constant(name) else {
            continue;
        };
        let (mpv, held) = (Weak::clone(&mpv), Arc::clone(&held));
        let block = block2::RcBlock::new(move |told: std::ptr::NonNull<AnyObject>| {
            // SAFETY: the centre hands over a live notification.
            if let Some(notice) = read(unsafe { told.as_ref() })
                && let Some(mpv) = mpv.upgrade()
            {
                if matches!(notice, SoundNotice::Over { .. }) {
                    apple_media::take_sound();
                }
                crate::sound_notice::hear(&mpv, &held, notice);
            }
        });
        // SAFETY: NSNotificationCenter's documented API; the observer it
        // gives back is removed when the player goes.
        let observer: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                center,
                addObserverForName: &*name,
                object: std::ptr::null::<AnyObject>(),
                queue: main,
                usingBlock: &*block
            ]
        };
        observers.extend(observer);
    }
    observers
}

/// The number [key] of notification [told], if it has one.
fn told_number(told: &AnyObject, key: &std::ffi::CStr) -> Option<usize> {
    let key = apple_media::constant(key)?;
    // SAFETY: NSNotification's and NSDictionary's documented API.
    let info: Option<Retained<AnyObject>> = unsafe { msg_send![told, userInfo] };
    // SAFETY: as above; the audio session's values are NSNumbers.
    let number: Option<Retained<AnyObject>> = unsafe { msg_send![&*info?, objectForKey: &*key] };
    // SAFETY: NSNumber's documented API.
    Some(unsafe { msg_send![&*number?, unsignedIntegerValue] })
}

/// A call or the like begins (1) or ends (0); `resume` is the option
/// `shouldResume` (1).
fn interruption(told: &AnyObject) -> Option<SoundNotice> {
    Some(
        match told_number(told, c"AVAudioSessionInterruptionTypeKey")? {
            1 => SoundNotice::Interrupted,
            _ => SoundNotice::Over {
                resume: told_number(told, c"AVAudioSessionInterruptionOptionKey")
                    .is_some_and(|options| options & 1 != 0),
            },
        },
    )
}

/// The device that played is gone: the reason `oldDeviceUnavailable` (2).
fn unplugged(told: &AnyObject) -> Option<SoundNotice> {
    (told_number(told, c"AVAudioSessionRouteChangeReasonKey")? == 2)
        .then_some(SoundNotice::Unplugged)
}

/// What the system says of the app's way to the background and back.
#[derive(Clone, Copy)]
enum Notice {
    Left,
    Entering,
    Active,
}

/// Closes the floating [window], and asks again [left] more times while it
/// still shows: the system ignores a closing asked for while the app is on
/// its way back. Ends when the window was asked for anew ([asking] is no
/// longer the newest) or the app left again. Main thread.
fn close_again(window: PipWindow, asking: u64, left: u32) {
    if !window.newest(asking) || !window.active.load(Ordering::SeqCst) || in_background() {
        return;
    }
    window.stop();
    if left == 0 {
        return;
    }
    if let Ok(when) = DispatchTime::try_from(pip_return::CLOSE_AGAIN) {
        let _ = DispatchQueue::main().after(when, move || close_again(window, asking, left - 1));
    }
}

impl NativeComponent for Player {
    fn view(&self) -> &UIView {
        &self.view
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        if self.shown.set(name, value) {
            if let Some(controls) = &self.controls {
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
            Some(running) => running.play(source),
            None => player::missing(&self.emit),
        }
    }

    fn command(&mut self, name: &str, args: &JsonValue) {
        match name {
            "pip" => {
                let auto = args.get("auto").and_then(JsonValue::as_bool) == Some(true);
                if let Some(pip) = &self.pip {
                    pip.auto(auto);
                }
            }
            "enterPip" => {
                let started = self.pip.as_ref().is_some_and(Pip::start);
                if !started {
                    crate::app_info!("player: picture in picture cannot start now");
                    (self.emit)(
                        "notice",
                        json!({"text": "Could not open picture in picture"}),
                    );
                }
            }
            "picture" => {
                // The mirror is the layer's; turns and zoom come with each
                // picture from mpv.
                let mirror = args.get("mirror").and_then(JsonValue::as_bool) == Some(true);
                self.look.lock().expect("lock poisoned by a panic").mirror = mirror;
                self.view.setNeedsLayout();
                let mut args = args.clone();
                if let Some(args) = args.as_object_mut() {
                    args.insert("mirror".to_owned(), false.into());
                }
                if let Some(running) = &self.running {
                    running.command(name, &args);
                }
            }
            "fit" => {
                let fit = match args.get("fit").and_then(JsonValue::as_str) {
                    Some("fill") => "fill",
                    Some("cover") => "cover",
                    _ => "contain",
                };
                self.look.lock().expect("lock poisoned by a panic").fit = fit;
                self.view.setNeedsLayout();
                if let Some(running) = &self.running {
                    running.command(name, args);
                }
            }
            _ => {
                if name == "audioOnly" {
                    let on = args.get("on").and_then(JsonValue::as_bool) == Some(true);
                    self.away.audio_only.store(on, Ordering::SeqCst);
                }
                if name == "tune" {
                    // The warm light may have changed with the settings.
                    self.look.lock().expect("lock poisoned by a panic").warm =
                        apple_media::warm_now();
                    self.view.setNeedsLayout();
                    self.sink.relight();
                }
                if let Some(running) = &self.running {
                    running.command(name, args);
                }
            }
        }
    }
}

impl Player {
    /// Lets the system's parts go, then the picture's, then libmpv.
    fn release(&mut self) {
        if let Some(center) = apple_media::class(c"NSNotificationCenter") {
            // SAFETY: NSNotificationCenter's documented API, with the
            // observers it gave.
            unsafe {
                let center: Retained<AnyObject> = msg_send![center, defaultCenter];
                for observer in self.observers.drain(..) {
                    let _: () = msg_send![&center, removeObserver: &*observer];
                }
            }
        }
        if let Some(pip) = self.pip.take() {
            pip.auto(false);
            pip.stop();
        }
        self.controls = None;
        let Some(running) = self.running.take() else {
            return;
        };
        // The output closes before its layers go.
        running.mpv.set_property("vo", "null");
        running.stop();
        *self.sink.parts.lock().expect("lock poisoned by a panic") = None;
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.release();
    }
}
