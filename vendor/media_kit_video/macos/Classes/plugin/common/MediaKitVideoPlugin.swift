#if canImport(Flutter)
  import Flutter
#elseif canImport(FlutterMacOS)
  import FlutterMacOS
#endif

public class MediaKitVideoPlugin: NSObject, FlutterPlugin {
  private static let CHANNEL_NAME = "com.alexmercerind/media_kit_video"

  public static func register(with registrar: FlutterPluginRegistrar) {
    #if canImport(Flutter)
      let binaryMessenger = registrar.messenger()
      let registry = registrar.textures()
      let utils: UtilsProtocol? = nil
    #elseif canImport(FlutterMacOS)
      let binaryMessenger = registrar.messenger
      let registry = registrar.textures
      let utils: UtilsProtocol? = Utils(registrar)
    #endif

    let channel = FlutterMethodChannel(
      name: CHANNEL_NAME,
      binaryMessenger: binaryMessenger
    )
    let instance = MediaKitVideoPlugin(
      registry: registry,
      channel: channel,
      utils: utils
    )
    registrar.addMethodCallDelegate(instance, channel: channel)
    #if canImport(FlutterMacOS)
      // Lumtub: Flutter's view, which the player layers go under.
      instance.flutterViewOf = { [weak registrar] in registrar?.view }
      // Lumtub: the HDR layer's view, an AppKitView in Dart.
      registrar.register(
        PlayerLayerViewFactory(layers: { [weak instance] handle in instance?.layers[handle] }),
        withId: "com.alexmercerind/media_kit_video/layer"
      )
    #endif
  }

  #if canImport(FlutterMacOS)
    /// Lumtub: each player's HDR layer, kept while the app runs: mpv may
    /// hold its sink's address.
    private var layers = [Int64: PlayerLayer]()
    private var flutterViewOf: () -> NSView? = { nil }
    private var flutterView: NSView? { flutterViewOf() }
  #endif

  private let channel: FlutterMethodChannel
  private let videoOutputManager: VideoOutputManager
  private let utils: UtilsProtocol?

  init(
    registry: FlutterTextureRegistry,
    channel: FlutterMethodChannel,
    utils: UtilsProtocol?
  ) {
    self.channel = channel
    videoOutputManager = VideoOutputManager(
      registry: registry
    )
    self.utils = utils
  }

  public func handle(
    _ call: FlutterMethodCall,
    result: @escaping FlutterResult
  ) {
    switch call.method {
    case "VideoOutputManager.Create":
      handleCreateMethodCall(call.arguments, result)
    case "VideoOutputManager.SetSize":
      handleSetSizeMethodCall(call.arguments, result)
    case "VideoOutputManager.Dispose":
      handleDisposeMethodCall(call.arguments, result)
    #if canImport(FlutterMacOS)
    case let method where method.hasPrefix("Layer."):
      handleLayerMethodCall(method, call.arguments, result)
    #endif
    case "Utils.EnterNativeFullscreen":
      handleEnterNativeFullscreenMethodCall(call.arguments, result)
    case "Utils.ExitNativeFullscreen":
      handleExitNativeFullscreenMethodCall(call.arguments, result)
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  #if canImport(FlutterMacOS)
    private func handleLayerMethodCall(
      _ method: String,
      _ arguments: Any?,
      _ result: FlutterResult
    ) {
      let args = arguments as? [String: Any] ?? [:]
      switch method {
      case "Layer.EdrHeadroom":
        return result(PlayerLayer.edrHeadroom)
      case "Layer.EdrNow":
        // Above 1 while the screen shows EDR (HDR) content now.
        let window = NSApp.windows.first { $0.isMainWindow } ?? NSApp.windows.first
        return result(Double((window?.screen ?? NSScreen.main)?.maximumExtendedDynamicRangeColorComponentValue ?? 1))
      case "Layer.WarmthAll":
        let argb = UInt32(truncatingIfNeeded: (args["argb"] as? NSNumber)?.int64Value ?? 0xFFFF_FFFF)
        PlayerLayer.warmth = argb
        for layer in layers.values { layer.setWarmth(argb: argb) }
        return result(true)
      default:
        break
      }
      guard let handleStr = args["handle"] as? String, let handle = Int64(handleStr) else {
        return result(FlutterError(code: "handle", message: "handle must be an Int64", details: nil))
      }
      if method == "Layer.Create" {
        let layer = layers[handle] ?? PlayerLayer()
        layers[handle] = layer
        return result(layer.address)
      }
      guard let layer = layers[handle] else { return result(nil) }
      switch method {
      case "Layer.Mirror":
        layer.setMirror(args["on"] as? Bool ?? false)
        result(nil)
      case "Layer.Under":
        // The box Flutter leaves clear, or none: [x, y, width, height].
        let box = (args["rect"] as? [NSNumber])?.map { CGFloat($0.doubleValue) }
        let rect = box.flatMap { $0.count == 4 && $0.allSatisfy { $0.isFinite && abs($0) < 1e6 }
          ? CGRect(x: $0[0], y: $0[1], width: $0[2], height: $0[3]) : nil }
        if let view = flutterView { layer.placeUnder(view, rect: rect) }
        result(nil)
      default:
        result(FlutterMethodNotImplemented)
      }
    }
  #endif

  private func handleCreateMethodCall(
    _ arguments: Any?,
    _ result: FlutterResult
  ) {
    let args = arguments as? [String: Any]
    let handleStr = args?["handle"] as! String
    let handle: Int64? = Int64(handleStr)
    let configDict = args?["configuration"] as! [String: Any]
    let configuration = VideoOutputConfiguration.fromDict(configDict)

    assert(handle != nil, "handle must be an Int64")

    videoOutputManager.create(
      handle: handle!,
      configuration: configuration,
      textureUpdateCallback: { (_ textureId: Int64, _ size: CGSize) in
        self.channel.invokeMethod(
          "VideoOutput.Resize",
          arguments: [
            "handle": handle!,
            "id": textureId,
            "rect": [
              "top": 0,
              "left": 0,
              "width": size.width,
              "height": size.height,
            ],
          ] as [String: Any]
        )
      }
    )

    result(nil)
  }

  private func handleSetSizeMethodCall(
    _ arguments: Any?,
    _ result: FlutterResult
  ) {
    let args = arguments as? [String: Any]
    let handleStr = args?["handle"] as! String
    let widthStr = args?["width"] as! String
    let heightStr = args?["height"] as! String

    let handle: Int64? = Int64(handleStr)
    let width: Int64? = Int64(widthStr)
    let height: Int64? = Int64(heightStr)

    assert(handle != nil, "handle must be an Int64")

    self.videoOutputManager.setSize(
      handle: handle!,
      width: width,
      height: height
    )

    result(nil)
  }

  private func handleDisposeMethodCall(
    _ arguments: Any?,
    _ result: FlutterResult
  ) {
    let args = arguments as? [String: Any]
    let handleStr = args?["handle"] as! String
    let handle: Int64? = Int64(handleStr)

    assert(handle != nil, "handle must be an Int64")

    videoOutputManager.destroy(
      handle: handle!
    )

    result(nil)
  }

  private func handleEnterNativeFullscreenMethodCall(
    _: Any?,
    _ result: FlutterResult
  ) {
    if utils == nil {
      return result(FlutterMethodNotImplemented)
    }

    utils?.enterNativeFullscreen()
    result(nil)
  }

  private func handleExitNativeFullscreenMethodCall(
    _: Any?,
    _ result: FlutterResult
  ) {
    if utils == nil {
      return result(FlutterMethodNotImplemented)
    }

    utils?.exitNativeFullscreen()
    result(nil)
  }
}
