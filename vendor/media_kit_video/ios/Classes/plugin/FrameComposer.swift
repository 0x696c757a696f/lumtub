// Lumtub: makes a video frame anew (turned, mirrored, zoomed, sized, with
// the subtitles drawn in) for VideoSink. Uses Core Image and Core Video only,
// so ios/packaging/frame-check.swift can test it on a Mac.

import CoreImage
import CoreVideo
import Metal

/// One frame to make: the picture, how it is turned, and the subtitles.
struct FrameRequest {
  var picture: CVPixelBuffer
  /// The frame's size before turning.
  var width: Int
  var height: Int
  /// Clockwise, as video-rotate.
  var rotate = 0
  var mirror = false
  var zoom = 1.0
  /// The subtitles in their canvas's coordinates, from the bottom left.
  var subtitles: CIImage?
  var canvas = CGSize.zero
  /// The eye-care warm light: what white becomes (each 0 to 1), multiplied
  /// into the picture and the subtitles; nil for none.
  var warm: Warmth?
}

/// The warm light's colour: what white becomes.
struct Warmth: Equatable {
  var red: Double
  var green: Double
  var blue: Double

  /// Nil for white (no warm light).
  init?(argb: UInt32) {
    if argb & 0x00FF_FFFF == 0x00FF_FFFF { return nil }
    red = Double((argb >> 16) & 0xFF) / 255
    green = Double((argb >> 8) & 0xFF) / 255
    blue = Double(argb & 0xFF) / 255
  }
}

/// Not thread-safe: VideoSink calls it on its queue only.
final class FrameComposer {
  /// The YCbCr formats a frame is made in as it came: same pixel format,
  /// same colour attachments, values copied without colour management.
  /// AVSampleBufferDisplayLayer then shows a made frame exactly as it shows
  /// the decoder's, so the picture does not turn lighter or darker when
  /// subtitles come and go in picture in picture.
  static let sameFormats: Set<OSType> = [
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
    kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
    kCVPixelFormatType_420YpCbCr10BiPlanarFullRange,
  ]

  private var plainContext: CIContext?
  private var managedContext: CIContext?
  private var pool: CVPixelBufferPool?
  private var poolWidth = 0
  private var poolHeight = 0
  private var poolFormat: OSType = 0
  private var cube: Data?
  private var cubeWarmth: Warmth?
  private var cubeTransfer = Transfer.standard

  /// Lets go of the buffers the pool no longer needs.
  func flush() {
    if let pool { CVPixelBufferPoolFlush(pool, .excessBuffers) }
  }

  func compose(_ request: FrameRequest) -> CVPixelBuffer? {
    let picture = request.picture
    let videoWidth = CVPixelBufferGetWidth(picture)
    let videoHeight = CVPixelBufferGetHeight(picture)
    guard videoWidth > 0, videoHeight > 0, request.width > 0, request.height > 0 else {
      return nil
    }
    let width = request.width
    let height = request.height
    let sideways = request.rotate == 90 || request.rotate == 270
    let frameWidth = sideways ? height : width
    let frameHeight = sideways ? width : height
    let bounds = CGRect(x: 0, y: 0, width: frameWidth, height: frameHeight)

    let source = CVPixelBufferGetPixelFormatType(picture)
    let plain = Self.sameFormats.contains(source)
    let transfer = Self.transfer(of: picture)
    // Other formats (none from mpv's output today): RGB, half floats for
    // HDR, colour managed into the picture's colour space.
    let format = plain
      ? source : transfer != .standard ? kCVPixelFormatType_64RGBAHalf : kCVPixelFormatType_32BGRA
    guard let output = makeBuffer(width: frameWidth, height: frameHeight, format: format) else {
      return nil
    }
    copyColorAttachments(from: picture, to: output)

    // Without colour management the values stay in the picture's own
    // encoding, and the subtitles (an sRGB picture) are blended in that
    // gamma-encoded space, as libass and the subtitle layer blend them.
    var image = plain
      ? CIImage(cvPixelBuffer: picture, options: [.colorSpace: NSNull()])
      : CIImage(cvPixelBuffer: picture)
    if width != videoWidth || height != videoHeight {
      image = image.transformed(by: CGAffineTransform(
        scaleX: CGFloat(width) / CGFloat(videoWidth),
        y: CGFloat(height) / CGFloat(videoHeight)))
    }
    if request.rotate != 0 {
      let turn: CGImagePropertyOrientation =
        request.rotate == 90 ? .right : request.rotate == 180 ? .down : .left
      image = image.oriented(turn)
      image = image.transformed(by: CGAffineTransform(
        translationX: -image.extent.origin.x, y: -image.extent.origin.y))
    }
    if request.mirror {
      image = image.transformed(by: CGAffineTransform(
        a: -1, b: 0, c: 0, d: 1, tx: CGFloat(frameWidth), ty: 0))
    }
    if abs(request.zoom - 1) > 1e-3 {
      let x = CGFloat(frameWidth) / 2
      let y = CGFloat(frameHeight) / 2
      image = image.transformed(by: CGAffineTransform(translationX: x, y: y)
        .scaledBy(x: CGFloat(request.zoom), y: CGFloat(request.zoom))
        .translatedBy(x: -x, y: -y))
    }
    // Black where a zoomed-out picture leaves room.
    image = image.cropped(to: bounds).composited(over: CIImage(color: .black).cropped(to: bounds))
    if let subs = request.subtitles, request.canvas.width > 0, request.canvas.height > 0 {
      image = subs.transformed(by: CGAffineTransform(
        scaleX: CGFloat(frameWidth) / request.canvas.width,
        y: CGFloat(frameHeight) / request.canvas.height)).composited(over: image)
    }
    if let warm = request.warm {
      image = warmed(image, by: warm, transfer: transfer, plain: plain)
    }
    if plain {
      plainImageContext().render(image, to: output, bounds: bounds, colorSpace: nil)
    } else {
      managedImageContext().render(image, to: output, bounds: bounds, colorSpace: colorSpace(of: picture))
    }
    return output
  }

  // MARK: Helpers

  enum Transfer {
    case standard
    case pq
    case hlg
  }

  static func transfer(of picture: CVPixelBuffer) -> Transfer {
    guard let transfer = CVBufferCopyAttachment(picture, kCVImageBufferTransferFunctionKey, nil)
      as? String
    else { return .standard }
    if transfer == kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ as String { return .pq }
    if transfer == kCVImageBufferTransferFunction_ITU_R_2100_HLG as String { return .hlg }
    return .standard
  }

  /// The warm light multiplied into the picture, as Core Animation
  /// multiplies it over the layer in the app: on the gamma-encoded values
  /// of a standard range picture as they are. An HDR picture's values are
  /// PQ or HLG encoded, where a multiply would darken far more, so each is
  /// looked up in a table instead (only where the values are the
  /// picture's own; other formats stay as they are).
  private func warmed(_ image: CIImage, by warm: Warmth, transfer: Transfer, plain: Bool) -> CIImage {
    if transfer == .standard {
      return image.applyingFilter("CIColorMatrix", parameters: [
        "inputRVector": CIVector(x: CGFloat(warm.red), y: 0, z: 0, w: 0),
        "inputGVector": CIVector(x: 0, y: CGFloat(warm.green), z: 0, w: 0),
        "inputBVector": CIVector(x: 0, y: 0, z: CGFloat(warm.blue), w: 0),
      ])
    }
    guard plain else { return image }
    if cube == nil || cubeWarmth != warm || cubeTransfer != transfer {
      cube = Self.warmCube(warm, transfer: transfer)
      cubeWarmth = warm
      cubeTransfer = transfer
    }
    guard let cube else { return image }
    return image.applyingFilter("CIColorCube", parameters: [
      "inputCubeDimension": Self.cubeSize,
      "inputCubeData": cube,
    ])
  }

  /// 32 steps: within half a 10-bit step of the curve itself.
  private static let cubeSize = 32

  /// The table for an HDR picture: each encoded value becomes the value of
  /// the same light multiplied as a 2.2 gamma screen would show the
  /// multiplied standard range value (HLG's light on the screen is its
  /// scene light to the power 1.2).
  private static func warmCube(_ warm: Warmth, transfer: Transfer) -> Data {
    let size = cubeSize
    func curve(_ tint: Double) -> [Float] {
      let light = pow(tint, 2.2)
      return (0..<size).map { step in
        let value = Double(step) / Double(size - 1)
        let made = transfer == .pq
          ? pqEncoded(light * pqLight(value))
          : hlgEncoded(pow(light, 1 / 1.2) * hlgLight(value))
        return Float(min(1, max(0, made)))
      }
    }
    let red = curve(warm.red)
    let green = curve(warm.green)
    let blue = curve(warm.blue)
    var values = [Float](repeating: 1, count: size * size * size * 4)
    var index = 0
    for b in 0..<size {
      for g in 0..<size {
        for r in 0..<size {
          values[index] = red[r]
          values[index + 1] = green[g]
          values[index + 2] = blue[b]
          index += 4
        }
      }
    }
    return values.withUnsafeBufferPointer { Data(buffer: $0) }
  }

  // SMPTE ST 2084.
  private static let pqM1 = 0.1593017578125
  private static let pqM2 = 78.84375
  private static let pqC1 = 0.8359375
  private static let pqC2 = 18.8515625
  private static let pqC3 = 18.6875

  private static func pqLight(_ value: Double) -> Double {
    let p = pow(max(0, value), 1 / pqM2)
    return pow(max(p - pqC1, 0) / (pqC2 - pqC3 * p), 1 / pqM1)
  }

  private static func pqEncoded(_ light: Double) -> Double {
    let y = pow(max(0, light), pqM1)
    return pow((pqC1 + pqC2 * y) / (1 + pqC3 * y), pqM2)
  }

  // ITU-R BT.2100 HLG.
  private static let hlgA = 0.17883277
  private static let hlgB = 0.28466892
  private static let hlgC = 0.55991073

  private static func hlgLight(_ value: Double) -> Double {
    value <= 0.5 ? value * value / 3 : (exp((value - hlgC) / hlgA) + hlgB) / 12
  }

  private static func hlgEncoded(_ light: Double) -> Double {
    light <= 1.0 / 12 ? (3 * max(0, light)).squareRoot() : hlgA * log(12 * light - hlgB) + hlgC
  }

  /// The colour space a managed frame is drawn in, by the picture's
  /// transfer function and primaries (BT.709 when it has none).
  private func colorSpace(of picture: CVPixelBuffer) -> CGColorSpace? {
    let transfer = CVBufferCopyAttachment(picture, kCVImageBufferTransferFunctionKey, nil) as? String
    let primaries = CVBufferCopyAttachment(picture, kCVImageBufferColorPrimariesKey, nil) as? String
    let name: CFString
    if transfer == kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ as String {
      name = CGColorSpace.itur_2100_PQ
    } else if transfer == kCVImageBufferTransferFunction_ITU_R_2100_HLG as String {
      name = CGColorSpace.itur_2100_HLG
    } else if primaries == kCVImageBufferColorPrimaries_ITU_R_2020 as String {
      name = CGColorSpace.itur_2020
    } else if primaries == kCVImageBufferColorPrimaries_P3_D65 as String {
      name = CGColorSpace.displayP3
    } else {
      name = CGColorSpace.itur_709
    }
    return CGColorSpace(name: name)
  }

  private func copyColorAttachments(from picture: CVPixelBuffer, to output: CVPixelBuffer) {
    let keys = [
      kCVImageBufferTransferFunctionKey,
      kCVImageBufferColorPrimariesKey,
      kCVImageBufferYCbCrMatrixKey,
      kCVImageBufferMasteringDisplayColorVolumeKey,
      kCVImageBufferContentLightLevelInfoKey,
      kCVImageBufferChromaLocationTopFieldKey,
      kCVImageBufferChromaLocationBottomFieldKey,
    ]
    for key in keys {
      if let value = CVBufferCopyAttachment(picture, key, nil) {
        CVBufferSetAttachment(output, key, value, .shouldPropagate)
      } else {
        // A pooled buffer may still carry the last picture's.
        CVBufferRemoveAttachment(output, key)
      }
    }
  }

  private func makeBuffer(width: Int, height: Int, format: OSType) -> CVPixelBuffer? {
    if pool == nil || poolWidth != width || poolHeight != height || poolFormat != format {
      flush()
      pool = nil
      let poolAttributes: [String: Any] = [
        kCVPixelBufferPoolMinimumBufferCountKey as String: 3,
        kCVPixelBufferPoolMaximumBufferAgeKey as String: 1.0,
      ]
      let bufferAttributes: [String: Any] = [
        kCVPixelBufferPixelFormatTypeKey as String: format,
        kCVPixelBufferWidthKey as String: width,
        kCVPixelBufferHeightKey as String: height,
        kCVPixelBufferMetalCompatibilityKey as String: true,
        kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
      ]
      var made: CVPixelBufferPool?
      guard CVPixelBufferPoolCreate(
        kCFAllocatorDefault, poolAttributes as CFDictionary, bufferAttributes as CFDictionary, &made)
        == kCVReturnSuccess,
        let made
      else { return nil }
      pool = made
      poolWidth = width
      poolHeight = height
      poolFormat = format
    }
    guard let pool else { return nil }
    var buffer: CVPixelBuffer?
    guard CVPixelBufferPoolCreatePixelBuffer(kCFAllocatorDefault, pool, &buffer) == kCVReturnSuccess
    else { return nil }
    return buffer
  }

  private static func makeContext(_ options: [CIContextOption: Any]) -> CIContext {
    var options = options
    options[.highQualityDownsample] = false
    options[.useSoftwareRenderer] = false
    return MTLCreateSystemDefaultDevice().map { CIContext(mtlDevice: $0, options: options) }
      ?? CIContext(options: options)
  }

  /// Core Image without colour management, in half floats so 10-bit
  /// pictures keep their steps.
  private func plainImageContext() -> CIContext {
    if let plainContext { return plainContext }
    let made = Self.makeContext([
      .workingColorSpace: NSNull(),
      .outputColorSpace: NSNull(),
      .workingFormat: NSNumber(value: CIFormat.RGBAh.rawValue),
    ])
    plainContext = made
    return made
  }

  /// Core Image on Metal; its working space holds HDR's values above 1.
  /// Gamma-encoded, not linear: subtitles are blended as libass, the
  /// subtitle layer and Flutter blend them. In linear light a partly opaque
  /// outline (the second subtitle's 95%) over a light picture came out grey
  /// and see-through.
  private func managedImageContext() -> CIContext {
    if let managedContext { return managedContext }
    var options: [CIContextOption: Any] = [:]
    if let space = CGColorSpace(name: CGColorSpace.extendedDisplayP3) {
      options[.workingColorSpace] = space
    }
    let made = Self.makeContext(options)
    managedContext = made
    return made
  }
}
