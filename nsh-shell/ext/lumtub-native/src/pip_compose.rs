//! Turns, mirrors and zooms video frames and draws the subtitles into them
//! for picture in picture on iOS,
//! which shows the frames alone, as the Flutter app's `FrameComposer.swift`
//! (vendor/media_kit_video/ios): Core Image without colour management, into
//! buffers of the picture's own pixel format and colour attachments, at
//! most [MAX_HEIGHT] lines tall, from a pool. The eye-care warm light, a
//! layer over the picture in the app, is multiplied into them too.

use std::ffi::c_void;
use std::ptr::null;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{Encode, Encoding, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;

use crate::apple_media::{self, CFRelease};
use crate::player_ios::AffineTransform;
use crate::subtitle_canvas::{overlay_transform, picture_transform, turned_size};
use crate::warm::{CUBE, Hdr, hdr_cube};

/// The tallest frame made: the picture-in-picture window is a few hundred
/// points at its largest, and iOS ends an app in the background that holds
/// a few 4K frames.
const MAX_HEIGHT: usize = 720;

/// A `CVPixelBufferRef`, as messages take it.
#[repr(transparent)]
struct PixelBuffer(*const c_void);

// SAFETY: a pointer to CoreVideo's opaque `struct __CVBuffer`.
unsafe impl Encode for PixelBuffer {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("__CVBuffer", &[]));
}

/// A `CGImageRef`, as messages take it.
#[repr(transparent)]
struct Image(*const c_void);

// SAFETY: a pointer to CoreGraphics' opaque `struct CGImage`.
unsafe impl Encode for Image {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[]));
}

/// A `CGColorSpaceRef`, as messages take it.
#[repr(transparent)]
struct ColorSpace(*const c_void);

// SAFETY: a pointer to CoreGraphics' opaque `struct CGColorSpace`.
unsafe impl Encode for ColorSpace {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGColorSpace", &[]));
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferGetWidth(buffer: *const c_void) -> usize;
    fn CVPixelBufferGetHeight(buffer: *const c_void) -> usize;
    fn CVPixelBufferGetPixelFormatType(buffer: *const c_void) -> u32;
    fn CVPixelBufferPoolCreate(
        allocator: *const c_void,
        pool: *const c_void,
        buffer: *const c_void,
        out: *mut *const c_void,
    ) -> i32;
    fn CVPixelBufferPoolCreatePixelBuffer(
        allocator: *const c_void,
        pool: *const c_void,
        out: *mut *const c_void,
    ) -> i32;
    fn CVBufferCopyAttachment(
        buffer: *const c_void,
        key: *const c_void,
        mode: *mut u32,
    ) -> *const c_void;
    static kCVImageBufferTransferFunctionKey: *const c_void;
    static kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ: *const c_void;
    static kCVImageBufferTransferFunction_ITU_R_2100_HLG: *const c_void;
    fn CVBufferPropagateAttachments(from: *const c_void, to: *const c_void);
    static kCVPixelBufferPixelFormatTypeKey: *const c_void;
    static kCVPixelBufferWidthKey: *const c_void;
    static kCVPixelBufferHeightKey: *const c_void;
    static kCVPixelBufferIOSurfacePropertiesKey: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFEqual(a: *const c_void, b: *const c_void) -> u8;
}

#[link(name = "CoreImage", kind = "framework")]
unsafe extern "C" {
    /// Half floats, so 10-bit pictures keep their steps.
    static kCIFormatRGBAh: i32;
}

/// The HDR transfer function of [picture]; none for standard range.
fn hdr_of(picture: *const c_void) -> Option<Hdr> {
    // SAFETY: a live CVPixelBuffer; the attachment copied is released, the
    // constants are CoreVideo's strings.
    unsafe {
        let value = CVBufferCopyAttachment(
            picture,
            kCVImageBufferTransferFunctionKey,
            std::ptr::null_mut(),
        );
        if value.is_null() {
            return None;
        }
        let hdr = if CFEqual(value, kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ) != 0 {
            Some(Hdr::Pq)
        } else if CFEqual(value, kCVImageBufferTransferFunction_ITU_R_2100_HLG) != 0 {
            Some(Hdr::Hlg)
        } else {
            None
        };
        CFRelease(value);
        hdr
    }
}

/// [image] with the warm light [warm] (0xRRGGBB) multiplied into it: its
/// gamma-encoded values as they are for standard range, as the layer over
/// the video does; an HDR picture's through a table, kept in [kept].
fn warmed(
    image: Retained<AnyObject>,
    warm: u32,
    hdr: Option<Hdr>,
    kept: &mut Option<((u32, Hdr), Retained<AnyObject>)>,
) -> Option<Retained<AnyObject>> {
    let rgb = [16, 8, 0].map(|shift| f64::from((warm >> shift) & 0xff) / 255.0);
    let parameters = dictionary()?;
    let key = |name: &str| NSString::from_str(name);
    let filter = if let Some(hdr) = hdr {
        if kept.as_ref().is_none_or(|(of, _)| *of != (warm, hdr)) {
            let cube = hdr_cube(rgb, hdr);
            let cls = apple_media::class(c"NSData")?;
            // SAFETY: NSData copies the floats, whose size in bytes is given.
            let data: Option<Retained<AnyObject>> = unsafe {
                msg_send![
                    cls,
                    dataWithBytes: cube.as_ptr().cast::<c_void>(),
                    length: std::mem::size_of_val(cube.as_slice())
                ]
            };
            *kept = Some(((warm, hdr), data?));
        }
        put(&parameters, &key("inputCubeDimension"), &*number(CUBE)?);
        put(&parameters, &key("inputCubeData"), &kept.as_ref()?.1);
        "CIColorCube"
    } else {
        let cls = apple_media::class(c"CIVector")?;
        let vector = |x: f64, y: f64, z: f64| -> Option<Retained<AnyObject>> {
            // SAFETY: CIVector's documented constructor.
            unsafe { msg_send![cls, vectorWithX: x, Y: y, Z: z, W: 0.0f64] }
        };
        let [red, green, blue] = rgb;
        put(&parameters, &key("inputRVector"), &*vector(red, 0.0, 0.0)?);
        put(
            &parameters,
            &key("inputGVector"),
            &*vector(0.0, green, 0.0)?,
        );
        put(&parameters, &key("inputBVector"), &*vector(0.0, 0.0, blue)?);
        "CIColorMatrix"
    };
    // SAFETY: CIImage's documented filtering, with the filter's own keys.
    unsafe {
        msg_send![
            &image,
            imageByApplyingFilter: &*key(filter),
            withInputParameters: &*parameters
        ]
    }
}

/// The buffers of one size and format.
struct Pool {
    pool: *const c_void,
    shape: (usize, usize, u32),
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the pool this created.
        unsafe { CFRelease(self.pool) };
    }
}

/// Makes frames with subtitles and the warm light in them.
#[derive(Default)]
pub(crate) struct Composer {
    context: Option<Retained<AnyObject>>,
    pool: Option<Pool>,
    /// The HDR table of the warm light, for its colour and transfer.
    cube: Option<((u32, Hdr), Retained<AnyObject>)>,
}

// SAFETY: a CIContext and a pixel buffer pool may be used from any thread,
// and the composer is only reached under the sink's lock.
unsafe impl Send for Composer {}

/// An empty `NSMutableDictionary`.
fn dictionary() -> Option<Retained<AnyObject>> {
    let cls = apple_media::class(c"NSMutableDictionary")?;
    // SAFETY: NSMutableDictionary's documented initializer.
    Some(unsafe { msg_send![cls, new] })
}

/// `NSNull`, which turns Core Image's colour management off.
fn null_object() -> Option<Retained<AnyObject>> {
    let cls = apple_media::class(c"NSNull")?;
    // SAFETY: NSNull's documented API.
    Some(unsafe { msg_send![cls, null] })
}

fn number(value: usize) -> Option<Retained<AnyObject>> {
    let cls = apple_media::class(c"NSNumber")?;
    // SAFETY: NSNumber's documented API.
    Some(unsafe { msg_send![cls, numberWithUnsignedInteger: value] })
}

/// Sets [key] to [value] in the dictionary [into].
fn put(into: &AnyObject, key: &AnyObject, value: &AnyObject) {
    // SAFETY: NSMutableDictionary's documented API, with a string key.
    let _: () = unsafe { msg_send![into, setObject: value, forKey: key] };
}

/// Options that keep every value as it is (no colour management) under the
/// named constants of Core Image.
fn unmanaged(keys: &[&std::ffi::CStr]) -> Option<Retained<AnyObject>> {
    let options = dictionary()?;
    let null = null_object()?;
    for key in keys {
        put(&options, &*apple_media::constant(key)?, &null);
    }
    Some(options)
}

impl Pool {
    fn new(shape: (usize, usize, u32)) -> Option<Pool> {
        let attributes = dictionary()?;
        let surface = dictionary()?;
        let (width, height, format) = shape;
        // SAFETY: CoreVideo's key constants are strings, toll-free bridged.
        unsafe {
            let key = |k: *const c_void| &*k.cast::<AnyObject>();
            put(
                &attributes,
                key(kCVPixelBufferPixelFormatTypeKey),
                &*number(format as usize)?,
            );
            put(&attributes, key(kCVPixelBufferWidthKey), &*number(width)?);
            put(&attributes, key(kCVPixelBufferHeightKey), &*number(height)?);
            put(
                &attributes,
                key(kCVPixelBufferIOSurfacePropertiesKey),
                &surface,
            );
        }
        let mut pool = null();
        // SAFETY: CoreVideo's documented API; the dictionary lives across it.
        let made = unsafe {
            CVPixelBufferPoolCreate(
                null(),
                null(),
                Retained::as_ptr(&attributes).cast(),
                &mut pool,
            )
        };
        (made == 0 && !pool.is_null()).then_some(Pool { pool, shape })
    }
}

impl Composer {
    /// [picture] (a CVPixelBuffer) with the subtitles' picture, a CGImage
    /// and where it goes on its canvas, drawn in and the warm light [warm]
    /// (0xRRGGBB) over both: a new buffer, retained for the caller; none
    /// when it cannot be made. The picture is turned [rotate] degrees,
    /// mirrored and zoomed as [picture_transform] says.
    pub(crate) fn compose(
        &mut self,
        picture: *const c_void,
        subtitles: Option<(*const c_void, [f64; 4], (f64, f64))>,
        warm: Option<u32>,
        (rotate, mirror, zoom): (i64, bool, f64),
    ) -> Option<*const c_void> {
        // SAFETY: a live CVPixelBuffer.
        let (width, height, format) = unsafe {
            (
                CVPixelBufferGetWidth(picture),
                CVPixelBufferGetHeight(picture),
                CVPixelBufferGetPixelFormatType(picture),
            )
        };
        if width == 0 || height == 0 {
            return None;
        }
        let (out_width, out_height) = if height > MAX_HEIGHT {
            ((width * MAX_HEIGHT / height).max(2) & !1, MAX_HEIGHT)
        } else {
            (width, height)
        };
        let drawn = (out_width as f64, out_height as f64);
        let size = turned_size(drawn, rotate);
        let shape = (size.0 as usize, size.1 as usize, format);
        if self.pool.as_ref().is_none_or(|p| p.shape != shape) {
            self.pool = Pool::new(shape);
        }
        let pool = self.pool.as_ref()?.pool;
        if self.context.is_none() {
            let cls = apple_media::class(c"CIContext")?;
            let options = unmanaged(&[
                c"kCIContextWorkingColorSpace",
                c"kCIContextOutputColorSpace",
            ])?;
            // SAFETY: CoreImage's constant, a CIFormat.
            let half = number(unsafe { kCIFormatRGBAh } as usize)?;
            put(
                &options,
                &*apple_media::constant(c"kCIContextWorkingFormat")?,
                &half,
            );
            // SAFETY: CIContext's documented API.
            self.context = unsafe { msg_send![cls, contextWithOptions: &*options] };
        }
        let context = self.context.as_ref()?;
        let images = apple_media::class(c"CIImage")?;
        let raw = unmanaged(&[c"kCIImageColorSpace"])?;
        // SAFETY: CIImage's documented constructor, of a live pixel buffer.
        let video: Option<Retained<AnyObject>> = unsafe {
            msg_send![images, imageWithCVPixelBuffer: PixelBuffer(picture), options: &*raw]
        };
        let buffer = (width as f64, height as f64);
        let [a, b, c, d, tx, ty] = picture_transform(buffer, drawn, rotate, mirror, zoom);
        let placed = AffineTransform { a, b, c, d, tx, ty };
        // SAFETY: CIImage's documented transform.
        let mut made: Retained<AnyObject> =
            unsafe { msg_send![&video?, imageByApplyingTransform: placed] };
        if let Some((image, place, canvas)) = subtitles {
            let [a, b, c, d, tx, ty] = overlay_transform(place, canvas, size)?;
            let placed = AffineTransform { a, b, c, d, tx, ty };
            // SAFETY: CIImage's documented constructor and filters, of a
            // live CGImage.
            made = unsafe {
                let subtitles: Option<Retained<AnyObject>> =
                    msg_send![images, imageWithCGImage: Image(image)];
                let subtitles: Retained<AnyObject> =
                    msg_send![&subtitles?, imageByApplyingTransform: placed];
                msg_send![&subtitles, imageByCompositingOverImage: &*made]
            };
        }
        if let Some(warm) = warm {
            made = warmed(made, warm, hdr_of(picture), &mut self.cube)?;
        }
        let mut output = null();
        // SAFETY: CoreVideo's documented API; the buffer made is the
        // caller's to release.
        if unsafe { CVPixelBufferPoolCreatePixelBuffer(null(), pool, &mut output) } != 0
            || output.is_null()
        {
            return None;
        }
        let bounds = CGRect::new(CGPoint::ZERO, CGSize::new(size.0, size.1));
        // SAFETY: both buffers live; CIContext renders into a buffer of
        // these bounds, leaving its colours as they are (no colour space).
        unsafe {
            CVBufferPropagateAttachments(picture, output);
            let _: () = msg_send![
                context,
                render: &*made,
                toCVPixelBuffer: PixelBuffer(output),
                bounds: bounds,
                colorSpace: ColorSpace(null())
            ];
        }
        Some(output)
    }

    /// Lets go of the buffers, once picture in picture ends.
    pub(crate) fn flush(&mut self) {
        self.pool = None;
    }
}
