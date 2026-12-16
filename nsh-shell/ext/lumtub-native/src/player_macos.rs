//! The player's picture on the Mac, as the Flutter app's macOS build shows
//! it (vendor/media_kit_video/macos, PlayerLayer.swift and VideoSink.swift):
//! libmpv's avfoundation video output (lumtub-media-builds' libmpv, the
//! patch iOS has too) hands each picture, a CVPixelBuffer as VideoToolbox
//! decoded it, to the struct whose address it takes as `wid` ([VoHost]);
//! here it goes into an AVSampleBufferDisplayLayer, which Core Animation
//! composites without the app drawing for each frame, and which macOS shows
//! as HDR (EDR) on a screen that can. The subtitles libmpv draws come as a
//! picture of their own (a CGImage), shown in a layer over the video where
//! the picture is fitted. Turns and zoom come with each picture and turn
//! the layer; a mirror is the layer's too (mpv's hflip cannot take
//! VideoToolbox frames). The eye-care warm light is a layer over both that
//! Core Animation multiplies into them (PlayerSurface's `warm`), as mpv's
//! shader does not reach this output. The controls TSX draws lie over the
//! view, which lets the pointer through to them.
//!
//! The Flutter app moves the picture back to mpv's renderer in a texture
//! while picture settings, upscaling or a transform need it; here it stays
//! in the layer, as on iOS, and those settings apply when it plays
//! elsewhere.
//!
//! Now Playing, the media keys and the display kept awake while a video
//! plays (MacShell.swift `setKeepAwake`) are `apple_media.rs`'s and
//! [MacControls]'.
//!
//! The struct libmpv holds and what it calls back are never freed: mpv may
//! hold the address for as long as the process runs. What they point to
//! (the layers, the last picture) is let go when the player goes.

use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use nsh_core::JsonValue;
use nsh_platform_macos::{ComponentContext, Components, NativeComponent};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool, NSObject};
use objc2::{
    ClassType, DefinedClass, Encode, Encoding, MainThreadMarker, MainThreadOnly, define_class,
    msg_send,
};
use objc2_app_kit::{NSResponder, NSView};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSPoint, NSString};

use crate::apple_media::{
    self, CFRelease, CFRetain, CMTime, CMTimebaseGetTime, Clock, MainObject, MediaControls, on_main,
};
use crate::mpv::Mpv;
use crate::player::{self, Controls, Emit, Running, Shown};

/// "LUMTUBV1": the version of [VoHost] the video output takes.
const VO_MAGIC: u64 = 0x4c55_4d54_5542_5631;

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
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
    /// The largest screen's short side in pixels: the tallest subtitles are
    /// drawn (a window may move there).
    max_height: i64,
    /// The view's width over its height (a double's bits), which the
    /// subtitles' canvas takes; 0: the picture's own.
    canvas_aspect: AtomicU64,
}

const _: () = assert!(std::mem::size_of::<VoHost>() == 56);

// SAFETY: the host is read by the video output's thread and written only
// through its atomic; the sink it names is `Sync`.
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
}

/// What the video output's callbacks reach while the player lives.
struct SinkParts {
    layer: DisplayLayer,
    clock: Arc<Clock>,
    view: MainObject,
    look: Arc<Mutex<Look>>,
    last: Option<Retainer>,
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

/// A `CGColorRef`, as messages take it.
#[repr(transparent)]
struct ColorRef(*mut c_void);

// SAFETY: a pointer to CoreGraphics' opaque `struct CGColor`.
unsafe impl Encode for ColorRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

/// CoreGraphics' `CGAffineTransform`.
#[repr(C)]
#[derive(Clone, Copy)]
struct AffineTransform {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

// SAFETY: the layout and encoding of `CGAffineTransform` on 64-bit macOS.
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

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorCreateSRGB(red: f64, green: f64, blue: f64, alpha: f64) -> *mut c_void;
    fn CGColorRelease(color: *mut c_void);
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        kind: *const c_void,
        level: u32,
        name: *const c_void,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// `kCVAttachmentMode_ShouldPropagate`.
const PROPAGATE: u32 = 1;
/// `AVQueuedSampleBufferRenderingStatusFailed`.
const LAYER_FAILED: isize = 2;
/// `kIOPMAssertionLevelOn`.
const ASSERTION_ON: u32 = 255;
/// White: no warm light.
const NO_WARMTH: u32 = 0x00ff_ffff;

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

    /// A layer the system interrupted (the display slept, the GPU changed)
    /// shows nothing more until it is flushed.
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
            // SAFETY: NSView's documented API, on the main thread.
            let _: () = unsafe { msg_send![&view.0, setNeedsLayout: Bool::YES] };
        });
    }
}

impl Sink {
    fn frame(&self, picture: *mut c_void, rotate: i64, zoom: f64) -> bool {
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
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
            let mut look = parts.look.lock().unwrap_or_else(|e| e.into_inner());
            let turned = look.rotate != rotate || (look.zoom - zoom).abs() > 1e-3;
            look.rotate = rotate;
            look.zoom = zoom;
            turned
        };
        if turned {
            parts.relayout();
        }
        let Some(last) = &parts.last else {
            return false;
        };
        parts.enqueue(last.0)
    }

    fn overlay(&self, image: *mut c_void, place: [f64; 4], canvas: (f64, f64)) {
        let parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        let Some(parts) = parts.as_ref() else {
            return;
        };
        parts.look.lock().unwrap_or_else(|e| e.into_inner()).overlay =
            Retainer::retain(image).map(|image| Overlay {
                image,
                place,
                canvas,
            });
        parts.relayout();
    }

    fn clear(&self, remove: bool) {
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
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
        parts.look.lock().unwrap_or_else(|e| e.into_inner()).overlay = None;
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
    /// its middle, the subtitles over it and the warm light over both.
    /// Layer-backed and not flipped: its layers' origin is the bottom left.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumtubMacPlayerView"]
    #[ivars = ViewParts]
    struct PlayerView;

    impl PlayerView {
        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: calling the superclass implementation.
            let _: () = unsafe { msg_send![super(self), layout] };
            self.lay_out();
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: CGSize) {
            // SAFETY: calling the superclass implementation.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.lay_out();
        }

        /// Presses, the wheel and the pointer go to the node's view and
        /// the controls over the picture.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _point: NSPoint) -> *mut NSView {
            std::ptr::null_mut()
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

/// Sets [layer]'s background to the sRGB colour [rgb] (0xRRGGBB).
fn set_background(layer: &AnyObject, rgb: u32) {
    let channel = |shift: u32| f64::from((rgb >> shift) & 0xff) / 255.0;
    // SAFETY: CoreGraphics makes a colour the layer retains; this reference
    // is released once it is set.
    unsafe {
        let color = CGColorCreateSRGB(channel(16), channel(8), channel(0), 1.0);
        if color.is_null() {
            return;
        }
        let _: () = msg_send![layer, setBackgroundColor: ColorRef(color)];
        CGColorRelease(color);
    }
}

impl PlayerView {
    fn new(mtm: MainThreadMarker, parts: ViewParts) -> Retained<PlayerView> {
        let this = PlayerView::alloc(mtm).set_ivars(parts);
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] }
    }

    /// Places the picture, the subtitles and the warm light in the view's
    /// bounds.
    fn lay_out(&self) {
        let parts = self.ivars();
        let bounds = self.bounds();
        let (width, height) = (bounds.size.width, bounds.size.height);
        if width > 0.0 && height > 0.0 {
            parts
                .host
                .canvas_aspect
                .store((width / height).to_bits(), Ordering::Relaxed);
        }
        let look = parts.look.lock().unwrap_or_else(|e| e.into_inner());
        let Some(transaction) = apple_media::class(c"CATransaction") else {
            return;
        };
        // SAFETY: Core Animation's documented API, on the main thread.
        unsafe {
            let _: () = msg_send![transaction, begin];
            let _: () = msg_send![transaction, setDisableActions: Bool::YES];
        }
        let sideways = look.rotate % 180 == 90;
        let size = if sideways {
            CGSize::new(height, width)
        } else {
            CGSize::new(width, height)
        };
        // Clockwise on screen: the layers' y goes up, so the angle is
        // turned the other way.
        let angle = -(look.rotate as f64).to_radians();
        let zoom = if look.zoom > 0.0 { look.zoom } else { 1.0 };
        let across = if look.mirror { -zoom } else { zoom };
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
        let full = CGRect::new(CGPoint::ZERO, CGSize::new(width, height));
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
            let _: () = msg_send![warm, setFrame: full];
            let _: () = msg_send![warm, setHidden: Bool::new(look.warm & NO_WARMTH == NO_WARMTH)];
        }
        set_background(&parts.warm, look.warm);
        self.place_subtitles(look.overlay.as_ref(), width, height);
        // SAFETY: as above.
        let _: () = unsafe { msg_send![transaction, commit] };
    }

    /// The subtitles' picture where its canvas, fitted into the view in
    /// its middle, has it; the canvas counts from its top left, the layers
    /// from the view's bottom left.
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
            CGPoint::new(left + x * scale, height - (top + (y + h) * scale)),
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

/// Now Playing and the media keys ([MediaControls]), and the display kept
/// awake while a video plays, as MacShell.swift's `setKeepAwake` keeps it:
/// let go at once on a pause, at the end and while only the sound plays.
struct MacControls {
    media: MediaControls,
    /// The power assertion held while playing; 0 for none.
    awake: Mutex<u32>,
    playing: AtomicBool,
    audio_only: AtomicBool,
}

impl MacControls {
    /// Holds the display awake while a picture plays, else lets it sleep.
    fn follow(&self) {
        self.keep_awake(
            self.playing.load(Ordering::SeqCst) && !self.audio_only.load(Ordering::SeqCst),
        );
    }

    /// Holds the display awake ([on]) or lets it sleep again.
    fn keep_awake(&self, on: bool) {
        let mut awake = self.awake.lock().unwrap_or_else(|e| e.into_inner());
        if on && *awake == 0 {
            let kind = NSString::from_str("NoDisplaySleepAssertion");
            let name = NSString::from_str("Lumtub is playing a video");
            let mut id = 0u32;
            // SAFETY: IOKit's documented call; NSStrings are CFStrings, which
            // it reads during the call; the assertion made is released below.
            let made = unsafe {
                IOPMAssertionCreateWithName(
                    Retained::as_ptr(&kind).cast(),
                    ASSERTION_ON,
                    Retained::as_ptr(&name).cast(),
                    &mut id,
                )
            };
            if made == 0 {
                *awake = id;
            }
        } else if !on && *awake != 0 {
            // SAFETY: an assertion made above and not yet released.
            unsafe { IOPMAssertionRelease(*awake) };
            *awake = 0;
        }
    }
}

impl Controls for MacControls {
    fn show(&self, shown: &Shown) {
        self.media.show(shown);
    }

    fn state(&self, state: &str) {
        self.playing.store(state == "playing", Ordering::SeqCst);
        self.follow();
        self.media.state(state);
    }

    fn timeline(&self, position: f64, duration: f64) {
        self.media.timeline(position, duration);
    }
}

impl Drop for MacControls {
    fn drop(&mut self) {
        self.keep_awake(false);
    }
}

struct Player {
    view: Retained<PlayerView>,
    emit: Emit,
    running: Option<Running>,
    sink: &'static Sink,
    controls: Option<Arc<MacControls>>,
    shown: Shown,
    look: Arc<Mutex<Look>>,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let mtm = MainThreadMarker::new().expect("native components are made on the main thread");
        let emit: Emit = {
            let context = context.clone();
            Arc::new(move |name: &str, data: JsonValue| context.emit(name, data))
        };
        if !apple_media::frameworks() {
            log::warn!("player: AVFoundation or MediaPlayer is missing");
        }
        let look = Arc::new(Mutex::new(Look {
            zoom: 1.0,
            fit: "contain",
            warm: warm_now(),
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
            max_height: screen_short_side(),
            canvas_aspect: AtomicU64::new(0),
        }));
        let (Some(display), Some(subtitles), Some(warm), Some(clock)) =
            (display, subtitles, warm, clock)
        else {
            log::warn!("player: no layer for the picture");
            // SAFETY: NSObject's documented initializer, as a stand-in.
            let stand_in =
                || -> Retained<AnyObject> { unsafe { msg_send![NSObject::class(), new] } };
            let view = PlayerView::new(
                mtm,
                ViewParts {
                    display: stand_in(),
                    subtitles: stand_in(),
                    warm: stand_in(),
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
                shown: Shown::default(),
                look,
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
        set_background(&display, 0);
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
        view.setWantsLayer(true);
        // SAFETY: NSView's and CALayer's documented API, on the main thread;
        // the view made its backing layer above.
        unsafe {
            let layer: Option<Retained<AnyObject>> = msg_send![&*view, layer];
            if let Some(layer) = layer {
                set_background(&layer, 0);
                let _: () = msg_send![&layer, setMasksToBounds: Bool::YES];
                let _: () = msg_send![&layer, addSublayer: &*display];
                let _: () = msg_send![&layer, addSublayer: &*subtitles];
                let _: () = msg_send![&layer, addSublayer: &*warm];
            }
        }
        *sink.parts.lock().unwrap_or_else(|e| e.into_inner()) = Some(SinkParts {
            layer: DisplayLayer(display.clone()),
            clock: Arc::clone(&clock),
            view: MainObject(view.clone().into()),
            look: Arc::clone(&look),
            last: None,
        });
        let address = std::ptr::from_ref(host) as usize;
        let running = player::start(
            &video_options(address),
            Arc::clone(&emit),
            Box::new(|_: &Mpv| {}),
        );
        let mut controls = None;
        if let Some(running) = &running {
            let made = Arc::new(MacControls {
                media: MediaControls::new(
                    Arc::clone(&running.mpv),
                    Arc::clone(&emit),
                    Arc::clone(&clock),
                ),
                awake: Mutex::new(0),
                playing: AtomicBool::new(false),
                audio_only: AtomicBool::new(false),
            });
            *running.media.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Arc::clone(&made) as Arc<dyn Controls>);
            controls = Some(made);
        }
        Player {
            view,
            emit,
            running,
            sink,
            controls,
            shown: Shown::default(),
            look,
        }
    }

    /// Lays the view out again on its next pass.
    fn relayout(&self) {
        self.view.setNeedsLayout(true);
    }
}

/// The warm light's colour now (0xRRGGBB): white when it is off.
fn warm_now() -> u32 {
    let warmth = crate::warm::warmth();
    if warmth <= 0.001 {
        return NO_WARMTH;
    }
    let lamp = crate::warm::tint(warmth);
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    channel(lamp.r) << 16 | channel(lamp.g) << 8 | channel(lamp.b)
}

/// The options media_kit sets on macOS for its video layer
/// (NativeVideoController `showLayer`): the avfoundation output, drawing
/// through the struct at [address].
fn video_options(address: usize) -> Vec<(&'static str, String)> {
    vec![
        ("vo", "avfoundation".to_owned()),
        ("wid", address.to_string()),
        ("vid", "auto".to_owned()),
    ]
}

/// The largest screen's short side in pixels (VideoSink.swift `maxHeight`):
/// a window may move there.
fn screen_short_side() -> i64 {
    let Some(screen) = apple_media::class(c"NSScreen") else {
        return 0;
    };
    // SAFETY: NSScreen's documented API, on the main thread.
    let screens: Retained<AnyObject> = unsafe { msg_send![screen, screens] };
    // SAFETY: as above; `screens` is an NSArray of NSScreen.
    let count: usize = unsafe { msg_send![&screens, count] };
    let mut most = 0.0f64;
    for at in 0..count {
        // SAFETY: as above, with an index below the count.
        let (frame, scale): (CGRect, f64) = unsafe {
            let screen: Retained<AnyObject> = msg_send![&screens, objectAtIndex: at];
            (
                msg_send![&screen, frame],
                msg_send![&screen, backingScaleFactor],
            )
        };
        most = most.max(frame.size.width.min(frame.size.height) * scale);
    }
    if most > 0.0 { most as i64 } else { 2160 }
}

impl NativeComponent for Player {
    fn view(&self) -> Retained<NSView> {
        Retained::into_super(self.view.clone())
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        if self.shown.set(name, value) {
            if let Some(controls) = &self.controls {
                controls.show(&self.shown);
            }
            return;
        }
        if name == "hasNext" {
            if let Some(controls) = &self.controls {
                controls
                    .media
                    .buttons(value.and_then(JsonValue::as_bool).unwrap_or(false));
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
            "picture" => {
                // The mirror is the layer's; turns and zoom come with each
                // picture from mpv.
                let mirror = args.get("mirror").and_then(JsonValue::as_bool) == Some(true);
                self.look.lock().unwrap_or_else(|e| e.into_inner()).mirror = mirror;
                self.relayout();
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
                self.look.lock().unwrap_or_else(|e| e.into_inner()).fit = fit;
                self.relayout();
                if let Some(running) = &self.running {
                    running.command(name, args);
                }
            }
            _ => {
                if name == "audioOnly"
                    && let Some(controls) = &self.controls
                {
                    let on = args.get("on").and_then(JsonValue::as_bool) == Some(true);
                    controls.audio_only.store(on, Ordering::SeqCst);
                    controls.follow();
                }
                if name == "tune" {
                    // The warm light may have changed with the settings.
                    self.look.lock().unwrap_or_else(|e| e.into_inner()).warm = warm_now();
                    self.relayout();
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
        self.controls = None;
        let Some(running) = self.running.take() else {
            return;
        };
        // The output closes before its layers go.
        running.mpv.set_property("vo", "null");
        running.stop();
        *self.sink.parts.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.release();
    }
}
