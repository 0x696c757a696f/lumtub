// Lumtub: shows what libmpv's avfoundation video output hands over
// (media_kit_libs_ios_video/ios/patch/0004-avfoundation-video-output.patch).
// The output is plain C: it gives each picture (a CVPixelBuffer) and a
// picture of the subtitles and OSD (a CGImage) to this class through the
// struct whose address it takes as --wid, and holds no Objective-C or Swift
// object itself. Here they are turned, mirrored and zoomed, put in sample
// buffers for the AVSampleBufferDisplayLayer (which picture in picture
// takes), and the subtitles shown in a layer over the picture, or drawn into
// the frames while picture in picture is open (it shows the frames alone).

import AVFoundation
import CoreImage
import UIKit

/// `struct lumtub_vo_host` in the patch: seven 8-byte slots.
private enum Host {
  static let size = 56
  /// "LUMTUBV1": the output checks it before it calls anything.
  static let magic: UInt64 = 0x4C55_4D54_5542_5631
  static let magicOffset = 0
  static let contextOffset = 8
  static let frameOffset = 16
  static let overlayOffset = 24
  static let clearOffset = 32
  static let maxHeightOffset = 40
  /// The view's shape, which the subtitles' canvas takes (0: the picture's).
  static let canvasAspectOffset = 48
}

private typealias FrameCall = @convention(c) (
  UnsafeMutableRawPointer?, UnsafeMutableRawPointer?, Int64, Double
) -> Bool
private typealias OverlayCall = @convention(c) (
  UnsafeMutableRawPointer?, UnsafeMutableRawPointer?, Double, Double, Double, Double, Double, Double
) -> Void
private typealias ClearCall = @convention(c) (UnsafeMutableRawPointer?, Bool) -> Void

/// The subtitles' picture and where it goes, handed to the main thread.
/// A CGImage never changes once made.
struct Overlay: @unchecked Sendable {
  var image: CGImage?
  /// Where the image goes in the canvas, from its top left.
  var box = CGRect.zero
  /// The canvas: the turned picture's shape, or the view's with the
  /// picture in its middle.
  var canvas = CGSize.zero
}

/// Unchecked: every stored `var` is read and written on `queue` only, and
/// the `let`s are thread-safe or used there only (the display layer's
/// enqueue and flush are made for a queue of their own).
final class VideoSink: @unchecked Sendable {
  /// The address libmpv takes as --wid. Never freed, and the sink it names
  /// is retained by it: mpv may hold the address for as long as the app
  /// runs (each player's layer is kept that long too).
  let host: UnsafeMutableRawPointer
  /// Above the picture; hidden while the frames carry the subtitles.
  let subtitles = SubtitleLayer()

  private let queue = DispatchQueue(
    label: "lumtub.video-sink", qos: .userInteractive, autoreleaseFrequency: .workItem)
  private let displayLayer: AVSampleBufferDisplayLayer
  private let timebase: CMTimebase?
  /// The screen's short side in pixels: no frame made here is taller, and
  /// the subtitles are drawn at that height.
  private let maxHeight: Int

  private var last: CVPixelBuffer?
  private var rotate = 0
  private var zoom = 1.0
  private var mirror = false
  private var compositing = false
  /// The warm light, drawn into the frames while compositing.
  private var warm: Warmth?
  /// The subtitles in the canvas's coordinates (Core Image's, from the
  /// bottom left), made once per change so Core Image keeps its texture.
  private var overlay: CIImage?
  private var canvas = CGSize.zero
  /// Subtitles the app drew, in their canvas's coordinates, used while
  /// compositing in place of libmpv's (which draws none then).
  private var appOverlay: CIImage?
  private var appCanvas = CGSize.zero
  private let composer = FrameComposer()
  private var frames = 0
  /// The subtitle layer's shape, on the main thread.
  private var viewAspect = 0.0

  init(displayLayer: AVSampleBufferDisplayLayer, timebase: CMTimebase?) {
    self.displayLayer = displayLayer
    self.timebase = timebase
    let screen = UIScreen.main.nativeBounds
    maxHeight = Int(min(screen.width, screen.height))
    host = UnsafeMutableRawPointer.allocate(byteCount: Host.size, alignment: 8)
    host.initializeMemory(as: UInt8.self, repeating: 0, count: Host.size)

    let frame: FrameCall = { context, picture, rotate, zoom in
      guard let context else { return false }
      let sink = Unmanaged<VideoSink>.fromOpaque(context).takeUnretainedValue()
      let buffer = picture.map { Unmanaged<CVPixelBuffer>.fromOpaque($0).takeUnretainedValue() }
      // mpv's thread never drains an autorelease pool of its own: without
      // this, what Core Image and Core Media leave autoreleased for each
      // frame is kept until iOS ends the app for its memory.
      return autoreleasepool { sink.frame(buffer, rotate: Int(rotate), zoom: zoom) }
    }
    let overlay: OverlayCall = { context, image, x, y, width, height, canvasWidth, canvasHeight in
      guard let context else { return }
      let sink = Unmanaged<VideoSink>.fromOpaque(context).takeUnretainedValue()
      autoreleasepool {
        sink.setOverlay(Overlay(
          image: image.map { Unmanaged<CGImage>.fromOpaque($0).takeUnretainedValue() },
          box: CGRect(x: x, y: y, width: width, height: height),
          canvas: CGSize(width: canvasWidth, height: canvasHeight)
        ))
      }
    }
    let clear: ClearCall = { context, remove in
      guard let context else { return }
      let sink = Unmanaged<VideoSink>.fromOpaque(context).takeUnretainedValue()
      autoreleasepool { sink.clear(remove: remove) }
    }

    host.storeBytes(of: Host.magic, toByteOffset: Host.magicOffset, as: UInt64.self)
    host.storeBytes(
      of: UInt(bitPattern: Unmanaged.passRetained(self).toOpaque()),
      toByteOffset: Host.contextOffset, as: UInt.self)
    host.storeBytes(of: unsafeBitCast(frame, to: UInt.self), toByteOffset: Host.frameOffset, as: UInt.self)
    host.storeBytes(of: unsafeBitCast(overlay, to: UInt.self), toByteOffset: Host.overlayOffset, as: UInt.self)
    host.storeBytes(of: unsafeBitCast(clear, to: UInt.self), toByteOffset: Host.clearOffset, as: UInt.self)
    host.storeBytes(of: Int64(maxHeight), toByteOffset: Host.maxHeightOffset, as: Int64.self)
    host.storeBytes(of: 0.0, toByteOffset: Host.canvasAspectOffset, as: Double.self)
    subtitles.resized = { [weak self] size in
      self?.viewAspect = size.width > 0 && size.height > 0 ? Double(size.width / size.height) : 0
      self?.storeCanvas()
    }
  }

  /// The subtitles are drawn on a canvas the shape of the view the picture
  /// is fitted into, so they can use the bars beside a portrait picture.
  /// While picture in picture is open the frames carry them, and the canvas
  /// is the picture's own shape. Main thread only; the output reads it at
  /// its next picture.
  private func storeCanvas() {
    host.storeBytes(of: compositingShown ? 0 : viewAspect, toByteOffset: Host.canvasAspectOffset, as: Double.self)
  }

  /// [compositing] as last set from the main thread.
  private var compositingShown = false

  // MARK: From libmpv's video output thread

  private func frame(_ picture: CVPixelBuffer?, rotate: Int, zoom: Double) -> Bool {
    queue.sync {
      if let picture { last = picture }
      self.rotate = rotate
      self.zoom = zoom.isFinite && zoom > 0 ? zoom : 1
      frames += 1
      if frames >= 60 {
        // Buffers the pool no longer needs go now and then, not every frame.
        frames = 0
        composer.flush()
      }
      return show()
    }
  }

  private func setOverlay(_ content: Overlay) {
    queue.sync {
      canvas = content.canvas
      overlay = content.image.map {
        CIImage(cgImage: $0).transformed(by: CGAffineTransform(
          translationX: content.box.minX, y: content.canvas.height - content.box.maxY))
      }
    }
    let subtitles = self.subtitles
    DispatchQueue.main.async { subtitles.show(content) }
  }

  private func clear(remove: Bool) {
    queue.sync {
      last = nil
      overlay = nil
      if remove {
        displayLayer.flushAndRemoveImage()
        composer.flush()
      } else {
        // A seek or a new file: what waits goes, the picture shown stays
        // until the next one comes.
        displayLayer.flush()
      }
    }
    let subtitles = self.subtitles
    DispatchQueue.main.async { subtitles.show(Overlay()) }
  }

  // MARK: From the main thread

  /// Mirrors the picture (mpv's hflip filter can't take VideoToolbox
  /// frames).
  func setMirror(_ on: Bool) {
    queue.async { [self] in
      guard mirror != on else { return }
      mirror = on
      show()
    }
  }

  /// Subtitles the app drew (Flutter's, where libmpv has no font for a
  /// line), for picture in picture; nil takes them away.
  func setAppOverlay(_ image: CGImage?, box: CGRect, canvas: CGSize) {
    let content = image.map {
      CIImage(cgImage: $0).transformed(by: CGAffineTransform(
        translationX: box.minX, y: canvas.height - box.maxY))
    }
    queue.async { [self] in
      appOverlay = content
      appCanvas = canvas
      // Shown at once, also while paused.
      if compositing { _ = show() }
    }
  }

  /// The eye-care warm light (opaque white: none). In the app a layer
  /// over the picture multiplies it; picture in picture shows the frames
  /// alone, so there it goes into them.
  func setWarmth(argb: UInt32) {
    let warmth = Warmth(argb: argb)
    queue.async { [self] in
      guard warm != warmth else { return }
      warm = warmth
      if compositing { show() }
    }
  }

  /// While picture in picture is open the frames carry the subtitles and
  /// the warm light.
  func setCompositing(_ on: Bool) {
    queue.async { [self] in
      guard compositing != on else { return }
      compositing = on
      if !on { composer.flush() }
      show()
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    subtitles.isHidden = on
    CATransaction.commit()
    compositingShown = on
    storeCanvas()
  }

  /// The app came back: iOS may have interrupted the layer.
  func resume() {
    queue.async { [self] in resumeIfInterrupted() }
  }

  // MARK: On the queue

  @discardableResult
  private func show() -> Bool {
    guard let picture = last else { return false }
    return enqueue(compose(picture) ?? picture)
  }

  /// The picture turned, mirrored, zoomed and with the subtitles and the
  /// warm light, made anew; nil when it is shown as it is.
  private func compose(_ picture: CVPixelBuffer) -> CVPixelBuffer? {
    let useApp = compositing && appOverlay != nil && appCanvas.width > 0 && appCanvas.height > 0
    let subsCanvas = useApp ? appCanvas : canvas
    let subs = useApp ? appOverlay : compositing && canvas.width > 0 && canvas.height > 0 ? overlay : nil
    let zoomed = abs(zoom - 1) > 1e-3
    let light = compositing ? warm : nil
    guard subs != nil || light != nil || rotate != 0 || mirror || zoomed else { return nil }

    let videoWidth = CVPixelBufferGetWidth(picture)
    let videoHeight = CVPixelBufferGetHeight(picture)
    guard videoWidth > 0, videoHeight > 0 else { return nil }

    // At most the screen's height (a 4K frame made anew for each frame is
    // 33-66 MB, and iOS ends an app in the background, as in picture in
    // picture, that holds a few), and up to it for crisp subtitles.
    // The picture in picture window is a few hundred points tall at its
    // largest: 720 lines are crisp there at less than half the memory,
    // which keeps older iPhones with 2 or 3 GB from being ended for it.
    let limit = compositing ? min(maxHeight, 720) : maxHeight
    var width = videoWidth
    var height = videoHeight
    if limit > 0, videoHeight > limit || (subs != nil && videoHeight < limit) {
      width = max(2, (videoWidth * limit / videoHeight) & ~1)
      height = limit
    }
    return composer.compose(FrameRequest(
      picture: picture, width: width, height: height, rotate: rotate, mirror: mirror,
      zoom: zoom, subtitles: subs, canvas: subsCanvas, warm: light))
  }

  /// Names the colours of a picture whose decoder named none, as Android's
  /// decoder is told (lumtub-media-builds): BT.709 from 1280 wide or more
  /// than 576 lines, BT.601 below, standard range. Left untagged, the
  /// system layer guesses, and an HD picture shown with BT.601 comes out
  /// warm and too red. Pictures that carry their own are left as they are.
  private static func tagColours(_ buffer: CVPixelBuffer) {
    guard CVPixelBufferIsPlanar(buffer),
      CVBufferCopyAttachment(buffer, kCVImageBufferYCbCrMatrixKey, nil) == nil
    else { return }
    let width = CVPixelBufferGetWidth(buffer)
    let height = CVPixelBufferGetHeight(buffer)
    let hd = width >= 1280 || height > 576
    CVBufferSetAttachment(
      buffer, kCVImageBufferYCbCrMatrixKey,
      hd ? kCVImageBufferYCbCrMatrix_ITU_R_709_2 : kCVImageBufferYCbCrMatrix_ITU_R_601_4,
      .shouldPropagate)
    if CVBufferCopyAttachment(buffer, kCVImageBufferColorPrimariesKey, nil) == nil {
      CVBufferSetAttachment(
        buffer, kCVImageBufferColorPrimariesKey,
        hd
          ? kCVImageBufferColorPrimaries_ITU_R_709_2
          : height == 576 ? kCVImageBufferColorPrimaries_EBU_3213 : kCVImageBufferColorPrimaries_SMPTE_C,
        .shouldPropagate)
    }
    if CVBufferCopyAttachment(buffer, kCVImageBufferTransferFunctionKey, nil) == nil {
      CVBufferSetAttachment(
        buffer, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2,
        .shouldPropagate)
    }
  }

  private func enqueue(_ buffer: CVPixelBuffer) -> Bool {
    Self.tagColours(buffer)
    var format: CMVideoFormatDescription?
    guard CMVideoFormatDescriptionCreateForImageBuffer(
      allocator: kCFAllocatorDefault, imageBuffer: buffer, formatDescriptionOut: &format) == noErr,
      let format
    else { return false }
    var timing = CMSampleTimingInfo(
      duration: .invalid,
      presentationTimeStamp: timebase.map { CMTimebaseGetTime($0) } ?? .invalid,
      decodeTimeStamp: .invalid)
    var sample: CMSampleBuffer?
    guard CMSampleBufferCreateReadyWithImageBuffer(
      allocator: kCFAllocatorDefault, imageBuffer: buffer, formatDescription: format,
      sampleTiming: &timing, sampleBufferOut: &sample) == noErr,
      let sample
    else { return false }
    if timebase == nil,
       let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true) as NSArray?,
       let first = attachments.firstObject as? NSMutableDictionary {
      first.setObject(true, forKey: kCMSampleAttachmentKey_DisplayImmediately as NSString)
    }
    resumeIfInterrupted()
    displayLayer.enqueue(sample)
    return true
  }

  /// A layer iOS interrupted in the background shows nothing more until it
  /// is flushed.
  private func resumeIfInterrupted() {
    if displayLayer.status == .failed || displayLayer.requiresFlushToResumeDecoding {
      displayLayer.flush()
    }
  }
}

/// The subtitles and OSD over the picture: a layer the size of the view,
/// with the subtitles' picture placed where the video shows (aspect fit, as
/// the display layer shows it). Used on the main thread only.
final class SubtitleLayer: CALayer, @unchecked Sendable {
  private let content = CALayer()
  private var overlay = Overlay()
  /// Called with the layer's size whenever it is laid out at another.
  var resized: ((CGSize) -> Void)?
  private var laidOut = CGSize.zero

  override init() {
    super.init()
    isOpaque = false
    content.contentsGravity = .resize
    content.isHidden = true
    addSublayer(content)
  }

  // Core Animation's copies for presentation.
  override init(layer: Any) {
    super.init(layer: layer)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  func show(_ overlay: Overlay) {
    self.overlay = overlay
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    content.contents = overlay.image
    place()
    CATransaction.commit()
  }

  override func layoutSublayers() {
    super.layoutSublayers()
    if bounds.size != laidOut {
      laidOut = bounds.size
      resized?(bounds.size)
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    place()
    CATransaction.commit()
  }

  private func place() {
    let canvas = overlay.canvas
    guard overlay.image != nil, canvas.width > 0, canvas.height > 0,
          bounds.width > 0, bounds.height > 0
    else {
      content.isHidden = true
      return
    }
    let scale = min(bounds.width / canvas.width, bounds.height / canvas.height)
    let x = bounds.midX - canvas.width * scale / 2
    let y = bounds.midY - canvas.height * scale / 2
    let box = overlay.box
    content.frame = CGRect(
      x: x + box.minX * scale, y: y + box.minY * scale,
      width: box.width * scale, height: box.height * scale)
    content.isHidden = false
  }
}
