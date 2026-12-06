// Checks FrameComposer (vendor/media_kit_video/ios/Classes/plugin) on a Mac:
// a frame made with subtitles keeps the decoder's pixel format, colour
// attachments and values outside the subtitles, so picture in picture does
// not turn lighter or darker as lines come and go; and with the eye-care
// warm light, each value is the picture's multiplied by the light's colour
// (standard range) or the same light dimmed (HDR).
//
// swiftc -O vendor/media_kit_video/ios/Classes/plugin/FrameComposer.swift \
//   ios/packaging/frame-check/main.swift -o frame-check && ./frame-check

import CoreImage
import CoreVideo
import Foundation

var failures = 0

func fail(_ message: String) {
  print("FAIL: \(message)")
  failures += 1
}

struct Planes {
  var width: Int
  var height: Int
  /// Luma per pixel and chroma pairs per 2x2 block, as stored (8 or 10 bits).
  var luma: [Int]
  var cb: [Int]
  var cr: [Int]
}

func is10Bit(_ format: OSType) -> Bool {
  format == kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange
    || format == kCVPixelFormatType_420YpCbCr10BiPlanarFullRange
}

/// A picture as the decoder hands it: a ramp across in luma, chroma
/// changing down, BT.709 attachments. Every colour is inside RGB's range,
/// as a real picture's are: one outside it is clipped on the way through
/// RGB and would move.
func makePicture(width: Int, height: Int, format: OSType, hdr: Bool = false) -> CVPixelBuffer {
  var made: CVPixelBuffer?
  let attributes: [String: Any] = [kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any]()]
  guard CVPixelBufferCreate(kCFAllocatorDefault, width, height, format, attributes as CFDictionary, &made)
    == kCVReturnSuccess, let picture = made
  else { fatalError("no picture buffer for \(format)") }
  let deep = is10Bit(format)
  let full = format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
    || format == kCVPixelFormatType_420YpCbCr10BiPlanarFullRange
  let scale = deep ? 4 : 1
  let low = (full ? 0 : 16) * scale
  let high = (full ? 255 : 235) * scale
  let chromaLow = (full ? 0 : 16) * scale
  let chromaHigh = (full ? 255 : 240) * scale
  CVPixelBufferLockBaseAddress(picture, [])
  for plane in 0..<2 {
    let base = CVPixelBufferGetBaseAddressOfPlane(picture, plane)!
    let stride = CVPixelBufferGetBytesPerRowOfPlane(picture, plane)
    let rows = CVPixelBufferGetHeightOfPlane(picture, plane)
    let columns = CVPixelBufferGetWidthOfPlane(picture, plane)
    for y in 0..<rows {
      for x in 0..<columns {
        var values: [Int]
        if plane == 0 {
          // From a quarter to three quarters of the range.
          values = [low + (high - low) * (columns + 2 * x) / max(1, 4 * columns - 4)]
        } else {
          // Within a tenth of the range around grey.
          let t = y * 4 / max(1, rows)
          let middle = (chromaLow + chromaHigh) / 2
          let span = chromaHigh - chromaLow
          let cb = middle + span * [-1, 1, -1, 1][t] / 10
          let cr = middle + span * [1, -1, -1, 1][t] / 10
          values = [cb, cr]
        }
        for (i, value) in values.enumerated() {
          let index = (plane == 0 ? x : x * 2 + i)
          if deep {
            base.storeBytes(of: UInt16(value << 6), toByteOffset: y * stride + index * 2, as: UInt16.self)
          } else {
            base.storeBytes(of: UInt8(value), toByteOffset: y * stride + index, as: UInt8.self)
          }
        }
      }
    }
  }
  CVPixelBufferUnlockBaseAddress(picture, [])
  CVBufferSetAttachment(
    picture, kCVImageBufferYCbCrMatrixKey,
    hdr ? kCVImageBufferYCbCrMatrix_ITU_R_2020 : kCVImageBufferYCbCrMatrix_ITU_R_709_2, .shouldPropagate)
  CVBufferSetAttachment(
    picture, kCVImageBufferColorPrimariesKey,
    hdr ? kCVImageBufferColorPrimaries_ITU_R_2020 : kCVImageBufferColorPrimaries_ITU_R_709_2,
    .shouldPropagate)
  CVBufferSetAttachment(
    picture, kCVImageBufferTransferFunctionKey,
    hdr ? kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ : kCVImageBufferTransferFunction_ITU_R_709_2,
    .shouldPropagate)
  return picture
}

/// What the warm light makes of one stored colour: to RGB by the picture's
/// matrix and range, each of red, green and blue changed, and back.
struct WarmMath {
  var format: OSType
  var hdr: Bool
  var warm: Warmth

  private var full: Bool {
    format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
      || format == kCVPixelFormatType_420YpCbCr10BiPlanarFullRange
  }
  private var unit: Double { is10Bit(format) ? 4 : 1 }

  /// A PQ value of the light multiplied by [tint] to the power 2.2.
  private func dimmed(_ value: Double, _ tint: Double) -> Double {
    let m1 = 0.1593017578125, m2 = 78.84375, c1 = 0.8359375, c2 = 18.8515625, c3 = 18.6875
    let p = pow(max(0, value), 1 / m2)
    let light = pow(max(p - c1, 0) / (c2 - c3 * p), 1 / m1) * pow(tint, 2.2)
    let y = pow(light, m1)
    return pow((c1 + c2 * y) / (1 + c3 * y), m2)
  }

  func apply(_ luma: Double, _ cb: Double, _ cr: Double) -> (Double, Double, Double) {
    let kr = hdr ? 0.2627 : 0.2126
    let kb = hdr ? 0.0593 : 0.0722
    let kg = 1 - kr - kb
    let lumaLow = full ? 0.0 : 16 * unit
    let lumaSpan = (full ? 255 : 219) * unit
    let chromaSpan = (full ? 255 : 224) * unit
    let middle = 128 * unit
    let y = (luma - lumaLow) / lumaSpan
    let u = (cb - middle) / chromaSpan
    let v = (cr - middle) / chromaSpan
    var r = y + 2 * (1 - kr) * v
    var b = y + 2 * (1 - kb) * u
    var g = (y - kr * r - kb * b) / kg
    if hdr {
      r = dimmed(r, warm.red)
      g = dimmed(g, warm.green)
      b = dimmed(b, warm.blue)
    } else {
      r *= warm.red
      g *= warm.green
      b *= warm.blue
    }
    let made = kr * r + kg * g + kb * b
    return (
      lumaLow + made * lumaSpan,
      middle + (b - made) / (2 * (1 - kb)) * chromaSpan,
      middle + (r - made) / (2 * (1 - kr)) * chromaSpan
    )
  }
}

func planes(of buffer: CVPixelBuffer) -> Planes {
  let deep = is10Bit(CVPixelBufferGetPixelFormatType(buffer))
  CVPixelBufferLockBaseAddress(buffer, .readOnly)
  defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
  func value(_ plane: Int, _ x: Int, _ y: Int) -> Int {
    let base = CVPixelBufferGetBaseAddressOfPlane(buffer, plane)!
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
    return deep
      ? Int(base.load(fromByteOffset: y * stride + x * 2, as: UInt16.self) >> 6)
      : Int(base.load(fromByteOffset: y * stride + x, as: UInt8.self))
  }
  let width = CVPixelBufferGetWidth(buffer)
  let height = CVPixelBufferGetHeight(buffer)
  var planes = Planes(width: width, height: height, luma: [], cb: [], cr: [])
  for y in 0..<height { for x in 0..<width { planes.luma.append(value(0, x, y)) } }
  for y in 0..<CVPixelBufferGetHeightOfPlane(buffer, 1) {
    for x in 0..<CVPixelBufferGetWidthOfPlane(buffer, 1) {
      planes.cb.append(value(1, x * 2, y))
      planes.cr.append(value(1, x * 2 + 1, y))
    }
  }
  return planes
}

/// A white box with a black edge, as a subtitle line, on a transparent
/// canvas; returned in the canvas's coordinates (from the bottom left).
func subtitle(canvas: CGSize, box: CGRect) -> CIImage {
  let space = CGColorSpace(name: CGColorSpace.sRGB)!
  let context = CGContext(
    data: nil, width: Int(box.width), height: Int(box.height), bitsPerComponent: 8, bytesPerRow: 0,
    space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  context.setFillColor(CGColor(red: 0, green: 0, blue: 0, alpha: 1))
  context.fill(CGRect(origin: .zero, size: box.size))
  context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
  context.fill(CGRect(origin: .zero, size: box.size).insetBy(dx: 4, dy: 4))
  return CIImage(cgImage: context.makeImage()!).transformed(by: CGAffineTransform(
    translationX: box.minX, y: canvas.height - box.maxY))
}

func name(_ format: OSType) -> String {
  String(bytes: [24, 16, 8, 0].map { UInt8((format >> $0) & 0xFF) }, encoding: .ascii) ?? "\(format)"
}

/// Composes [format] at [size] into [out] with a subtitle box and compares
/// with the picture, or under [warm] with the picture in that light.
func check(format: OSType, size: (Int, Int), out: (Int, Int), warm: Warmth? = nil, hdr: Bool = false) {
  let label = "\(name(format)) \(size.0)x\(size.1) -> \(out.0)x\(out.1)"
    + (hdr ? " PQ" : "") + (warm == nil ? "" : " warm")
  let picture = makePicture(width: size.0, height: size.1, format: format, hdr: hdr)
  let math = warm.map { WarmMath(format: format, hdr: hdr, warm: $0) }
  let canvas = CGSize(width: out.0, height: out.1)
  // Top left corner (y from the top), well inside.
  let box = CGRect(x: 40, y: 40, width: 200, height: 60)
  let composer = FrameComposer()
  guard let made = composer.compose(FrameRequest(
    picture: picture, width: out.0, height: out.1, subtitles: subtitle(canvas: canvas, box: box),
    canvas: canvas, warm: warm))
  else { return fail("\(label): no frame made") }

  if CVPixelBufferGetPixelFormatType(made) != format {
    fail("\(label): made \(name(CVPixelBufferGetPixelFormatType(made)))")
    return
  }
  for key in [kCVImageBufferYCbCrMatrixKey, kCVImageBufferColorPrimariesKey, kCVImageBufferTransferFunctionKey] {
    let want = CVBufferCopyAttachment(picture, key, nil) as? String
    let got = CVBufferCopyAttachment(made, key, nil) as? String
    if want != got { fail("\(label): \(key) \(got ?? "none") instead of \(want ?? "none")") }
  }

  let source = planes(of: picture)
  let frame = planes(of: made)
  let deep = is10Bit(format)
  let unit = deep ? 4 : 1
  // The mean of each 16-pixel column band, as scaling blurs single pixels.
  // The warm light's own rounding (and an HDR picture's table) adds one.
  let tolerance = (warm == nil ? 2 : 3) * unit
  let scaleX = Double(size.0) / Double(out.0)
  let scaleY = Double(size.1) / Double(out.1)
  func inSubtitle(_ x: Int, _ y: Int) -> Bool {
    box.insetBy(dx: -6, dy: -6).contains(CGPoint(x: x, y: y))
  }
  var worstLuma = 0
  var lumaSum = 0.0
  var count = 0
  // The outermost bands are left out: scaling reads past the picture's
  // edge there.
  var band = 16
  while band + 32 <= out.0 {
    var got = 0.0
    var want = 0.0
    var n = 0.0
    for y in stride(from: 120, to: out.1 - 2, by: 7) {
      for x in band..<band + 16 where !inSubtitle(x, y) {
        let sx = min(size.0 - 1, Int((Double(x) + 0.5) * scaleX))
        let sy = min(size.1 - 1, Int((Double(y) + 0.5) * scaleY))
        // Under the light the luma takes from the chroma too: away from
        // the rows where that steps.
        if math != nil, (0..<4).contains(where: { abs(sy / 2 - size.1 / 2 * $0 / 4) < 6 }) {
          continue
        }
        got += Double(frame.luma[y * out.0 + x])
        let stored = Double(source.luma[sy * size.0 + sx])
        if let math {
          let c = min(size.1 / 2 - 1, sy / 2) * (size.0 / 2) + min(size.0 / 2 - 1, sx / 2)
          want += math.apply(stored, Double(source.cb[c]), Double(source.cr[c])).0
        } else {
          want += stored
        }
        n += 1
      }
    }
    if n > 0 {
      let diff = abs(got / n - want / n)
      worstLuma = max(worstLuma, Int(diff.rounded(.up)))
      lumaSum += got / n - want / n
      count += 1
    }
    band += 16
  }
  var worstChroma = 0
  let chromaWidth = out.0 / 2
  for y in stride(from: 70, to: out.1 / 2 - 4, by: 5) {
    for x in stride(from: 8, to: chromaWidth - 8, by: 5) where !inSubtitle(x * 2, y * 2) {
      // Away from the rows where the chroma steps.
      let sy = Int((Double(y) + 0.5) * scaleY)
      let rows = size.1 / 2
      if (0..<4).contains(where: { abs(sy - rows * $0 / 4) < 6 }) { continue }
      let sx = min(size.0 / 2 - 1, Int((Double(x) + 0.5) * scaleX))
      let i = sy * (size.0 / 2) + sx
      let j = y * chromaWidth + x
      var wantCb = Double(source.cb[i])
      var wantCr = Double(source.cr[i])
      if let math {
        let luma = Double(source.luma[min(size.1 - 1, sy * 2) * size.0 + min(size.0 - 1, sx * 2)])
        (_, wantCb, wantCr) = math.apply(luma, wantCb, wantCr)
      }
      worstChroma = max(
        worstChroma, Int(abs(Double(frame.cb[j]) - wantCb).rounded()),
        Int(abs(Double(frame.cr[j]) - wantCr).rounded()))
    }
  }
  let white = frame.luma[(Int(box.midY)) * out.0 + Int(box.midX)]
  let plainWhite = (format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
    || format == kCVPixelFormatType_420YpCbCr10BiPlanarFullRange ? 255 : 235) * unit
  // The subtitles are under the light too, as in the app.
  let wantWhite = math.map {
    Int($0.apply(Double(plainWhite), Double(128 * unit), Double(128 * unit)).0.rounded())
  } ?? plainWhite
  if let math {
    // The comparison above is with the warmed picture: the light itself
    // must have moved the frame away from the picture as it came.
    let x = out.0 / 2
    let y = out.1 / 2
    let sx = min(size.0 - 1, Int((Double(x) + 0.5) * scaleX))
    let sy = min(size.1 - 1, Int((Double(y) + 0.5) * scaleY))
    let c = (sy / 2) * (size.0 / 2) + sx / 2
    let stored = (source.luma[sy * size.0 + sx], source.cb[c], source.cr[c])
    let want = math.apply(Double(stored.0), Double(stored.1), Double(stored.2))
    let d = (y / 2) * chromaWidth + x / 2
    print(String(
      format: "%@: centre %d %d %d -> %d %d %d (want %.1f %.1f %.1f)",
      label, stored.0, stored.1, stored.2, frame.luma[y * out.0 + x], frame.cb[d], frame.cr[d],
      want.0, want.1, want.2))
    if abs(frame.luma[y * out.0 + x] - stored.0) < 4 * unit {
      fail("\(label): the warm light changed nothing")
    }
  }
  print(String(
    format: "%@: luma worst %d, mean shift %.2f, chroma worst %d, subtitle white %d (want %d)",
    label, worstLuma, lumaSum / Double(max(1, count)), worstChroma, white, wantWhite))
  if worstLuma > tolerance { fail("\(label): luma moved by \(worstLuma)") }
  if worstChroma > tolerance + unit { fail("\(label): chroma moved by \(worstChroma)") }
  // Not for HDR: how bright its subtitles are is not this check's matter.
  if !hdr, abs(white - wantWhite) > 3 * unit { fail("\(label): subtitle white is \(white)") }
}

let formats: [OSType] = [
  kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
  kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
  kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
]
for format in formats {
  check(format: format, size: (1280, 720), out: (1280, 720))
  check(format: format, size: (1920, 1080), out: (1280, 720))
  check(format: format, size: (640, 360), out: (1280, 720))
}
// 护眼暖色 at its warmest end: red stays, green and blue go down.
let light = Warmth(argb: 0xFFFF_C98E)!
for format in formats {
  check(format: format, size: (1280, 720), out: (1280, 720), warm: light)
  check(format: format, size: (1920, 1080), out: (1280, 720), warm: light)
}
check(
  format: kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange, size: (1280, 720), out: (1280, 720),
  hdr: true)
check(
  format: kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange, size: (1280, 720), out: (1280, 720),
  warm: light, hdr: true)
check(
  format: kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange, size: (1920, 1080), out: (1280, 720),
  warm: light, hdr: true)
if failures > 0 {
  print("\(failures) failed")
  exit(1)
}
print("Frames made with subtitles keep the picture's values, and take the warm light")
