// Lumtub: on macOS an HDR picture can go to libmpv's avfoundation video
// output instead of the OpenGL texture: VideoSink enqueues its pictures in
// an AVSampleBufferDisplayLayer, which macOS shows as HDR (EDR) on a screen
// that can, and the layer is shown in a platform view (AppKitView) where
// the texture went. The iOS PlayerLayer without picture in picture.

import AVFoundation
import AppKit
import FlutterMacOS

final class PlayerLayer: NSObject {
  let displayLayer: AVSampleBufferDisplayLayer
  /// Holds `displayLayer`, moved into the newest host view.
  let surface = PlayerSurface()
  /// What libmpv's video output draws through.
  private let sink: VideoSink
  private var hosts = [WeakHost]()

  override init() {
    let displayLayer = AVSampleBufferDisplayLayer()
    displayLayer.videoGravity = .resizeAspect
    displayLayer.backgroundColor = NSColor.black.cgColor
    self.displayLayer = displayLayer
    // No clock: each picture is shown as it comes, when mpv's video
    // output times it.
    sink = VideoSink(displayLayer: displayLayer, timebase: nil)
    super.init()
    surface.displayLayer = displayLayer
    surface.subtitleLayer = sink.subtitles
    surface.setWarmth(argb: PlayerLayer.warmth)
  }

  /// The address mpv takes as --wid: the sink's host, not a layer.
  var address: Int64 {
    Int64(Int(bitPattern: sink.host))
  }

  func attach(_ host: PlayerLayerView) {
    hosts.removeAll { $0.view == nil || $0.view === host }
    hosts.append(WeakHost(view: host))
    host.adopt(surface)
  }

  func detach(_ host: PlayerLayerView) {
    hosts.removeAll { $0.view == nil || $0.view === host }
    guard surface.superview === host else { return }
    surface.removeFromSuperview()
    if let last = hosts.last?.view { last.adopt(surface) }
  }

  /// The eye-care warm light for every layer, now and later (opaque
  /// white: none); see `PlayerSurface.warm`.
  static var warmth: UInt32 = 0xFFFF_FFFF

  func setWarmth(argb: UInt32) {
    surface.setWarmth(argb: argb)
  }

  /// Mirrors the picture (mpv's hflip filter can't take VideoToolbox
  /// frames).
  func setMirror(_ on: Bool) {
    sink.setMirror(on)
  }

  /// How much brighter than standard white the screens can show (EDR):
  /// above 1 on an HDR screen or a Mac display with headroom.
  static var edrHeadroom: Double {
    NSScreen.screens.map { Double($0.maximumPotentialExtendedDynamicRangeColorComponentValue) }.max() ?? 1
  }
}

private struct WeakHost {
  weak var view: PlayerLayerView?
}

/// Holds the display layer and keeps it the size of the view it is in.
final class PlayerSurface: NSView {
  var displayLayer: AVSampleBufferDisplayLayer? {
    didSet {
      oldValue?.removeFromSuperlayer()
      if let displayLayer { layer?.insertSublayer(displayLayer, at: 0) }
    }
  }

  /// The subtitles, above the picture and below the warm light.
  var subtitleLayer: CALayer? {
    didSet {
      oldValue?.removeFromSuperlayer()
      if let subtitleLayer { layer?.insertSublayer(subtitleLayer, below: warm) }
    }
  }

  /// The eye-care warm light: a colour multiplied into the picture by Core
  /// Animation, so black stays black and white takes the colour; Flutter's
  /// multiply does not reach a platform view.
  private let warm = CALayer()

  override init(frame: NSRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.backgroundColor = NSColor.black.cgColor
    autoresizingMask = [.width, .height]
    warm.compositingFilter = "multiplyBlendMode"
    warm.isHidden = true
    layer?.addSublayer(warm)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  /// Clicks go to Flutter's view under it.
  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  func setWarmth(argb: UInt32) {
    let white = argb & 0x00FF_FFFF == 0x00FF_FFFF
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    warm.isHidden = white
    warm.backgroundColor = CGColor(
      srgbRed: CGFloat((argb >> 16) & 0xFF) / 255,
      green: CGFloat((argb >> 8) & 0xFF) / 255,
      blue: CGFloat(argb & 0xFF) / 255,
      alpha: 1
    )
    CATransaction.commit()
  }

  override func layout() {
    super.layout()
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    displayLayer?.frame = bounds
    subtitleLayer?.frame = bounds
    warm.frame = bounds
    CATransaction.commit()
  }
}

/// The view Flutter places where the picture goes (an AppKitView).
final class PlayerLayerView: NSView {
  override init(frame: NSRect) {
    super.init(frame: frame)
    wantsLayer = true
    layer?.backgroundColor = NSColor.black.cgColor
    layer?.masksToBounds = true
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  func adopt(_ surface: PlayerSurface) {
    surface.removeFromSuperview()
    surface.frame = bounds
    addSubview(surface)
  }
}

/// Makes the `PlayerLayerView`s for Flutter's AppKitView.
final class PlayerLayerViewFactory: NSObject, FlutterPlatformViewFactory {
  private let layers: (Int64) -> PlayerLayer?

  init(layers: @escaping (Int64) -> PlayerLayer?) {
    self.layers = layers
  }

  func createArgsCodec() -> (FlutterMessageCodec & NSObjectProtocol)? {
    FlutterStandardMessageCodec.sharedInstance()
  }

  func create(withViewIdentifier viewId: Int64, arguments args: Any?) -> NSView {
    let handle = ((args as? [String: Any])?["handle"] as? NSNumber)?.int64Value
    return PlayerLayerHostView(layer: handle.flatMap(layers))
  }
}

/// The platform view: hands the surface back when Flutter drops it.
final class PlayerLayerHostView: NSView {
  private let host = PlayerLayerView(frame: .zero)
  private weak var player: PlayerLayer?

  init(layer: PlayerLayer?) {
    player = layer
    super.init(frame: .zero)
    wantsLayer = true
    host.autoresizingMask = [.width, .height]
    addSubview(host)
    layer?.attach(host)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    if window == nil {
      player?.detach(host)
    } else {
      player?.attach(host)
    }
  }

  override func layout() {
    super.layout()
    host.frame = bounds
  }
}
