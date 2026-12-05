// Checks FrameComposer (vendor/media_kit_video/ios/Classes/plugin) on a Mac:
// a frame made with subtitles keeps the decoder's pixel format, colour
// attachments and values outside the subtitles, so picture in picture does
// not turn lighter or darker as lines come and go.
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
func makePicture(width: Int, height: Int, format: OSType) -> CVPixelBuffer {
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
  CVBufferSetAttachment(picture, kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_709_2, .shouldPropagate)
  CVBufferSetAttachment(picture, kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2, .shouldPropagate)
  CVBufferSetAttachment(picture, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2, .shouldPropagate)
  return picture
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

/// Composes [format] at [size] into [out] with a subtitle box and compares.
func check(format: OSType, size: (Int, Int), out: (Int, Int)) {
  let label = "\(name(format)) \(size.0)x\(size.1) -> \(out.0)x\(out.1)"
  let picture = makePicture(width: size.0, height: size.1, format: format)
  let canvas = CGSize(width: out.0, height: out.1)
  // Top left corner (y from the top), well inside.
  let box = CGRect(x: 40, y: 40, width: 200, height: 60)
  let composer = FrameComposer()
  guard let made = composer.compose(FrameRequest(
    picture: picture, width: out.0, height: out.1, subtitles: subtitle(canvas: canvas, box: box),
    canvas: canvas))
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
  let tolerance = 2 * unit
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
        got += Double(frame.luma[y * out.0 + x])
        let sx = min(size.0 - 1, Int((Double(x) + 0.5) * scaleX))
        let sy = min(size.1 - 1, Int((Double(y) + 0.5) * scaleY))
        want += Double(source.luma[sy * size.0 + sx])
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
      worstChroma = max(worstChroma, abs(frame.cb[j] - source.cb[i]), abs(frame.cr[j] - source.cr[i]))
    }
  }
  let white = frame.luma[(Int(box.midY)) * out.0 + Int(box.midX)]
  let wantWhite = (format == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
    || format == kCVPixelFormatType_420YpCbCr10BiPlanarFullRange ? 255 : 235) * unit
  print(String(
    format: "%@: luma worst %d, mean shift %.2f, chroma worst %d, subtitle white %d (want %d)",
    label, worstLuma, lumaSum / Double(max(1, count)), worstChroma, white, wantWhite))
  if worstLuma > tolerance { fail("\(label): luma moved by \(worstLuma)") }
  if worstChroma > tolerance + unit { fail("\(label): chroma moved by \(worstChroma)") }
  if abs(white - wantWhite) > 3 * unit { fail("\(label): subtitle white is \(white)") }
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
if failures > 0 {
  print("\(failures) failed")
  exit(1)
}
print("Frames made with subtitles keep the picture's values")
