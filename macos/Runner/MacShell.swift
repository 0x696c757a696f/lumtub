import Cocoa
import FlutterMacOS
import IOKit.pwr_mgt
import MediaPlayer
import WebKit

/// The macOS side of lib/windows_shell.dart, on the same method channel:
/// the media keys and Now Playing in Control Center (MPRemoteCommandCenter),
/// the menu bar icon for "close to tray", the installed font families, and
/// the window kept on top or made a picture-in-picture window.
final class MacShell: NSObject, NSWindowDelegate {
  private let channel: FlutterMethodChannel
  private weak var window: NSWindow?
  private var statusItem: NSStatusItem?
  private var closeToTray = false
  private(set) var minimizeToTray = false
  private var labels: [String: String] = [:]
  private var info: [String: Any] = [:]
  private var artworkAddress = ""
  private var playing = false
  private var pipBefore: (frame: NSRect, style: NSWindow.StyleMask, minSize: NSSize)?
  private var lastPipOrigin: NSPoint?
  /// Filling the window (铺满窗口, WindowFrame.keepVideoShape in
  /// lib/window_frame.dart): the video's width over height while the window
  /// keeps its shape, else 0, and the window's size before.
  private var videoAspect = 0.0
  private var shapeBefore: NSSize?
  private var dragMonitor: Any?
  private var awake: IOPMAssertionID = 0

  /// The app's own title bar (lib/window_frame.dart), on a channel of its
  /// own. The last left press is kept for `performDrag`, as the platform
  /// message arrives after the event is over.
  private let frameChannel: FlutterMethodChannel
  private var customFrame = false
  /// The red, amber and green buttons stay over a custom frame, where the
  /// skin's title bar leaves room for them: centred in its height, `left`
  /// points from the edge, dark or light like the bar.
  private var systemButtons: (height: CGFloat, left: CGFloat, dark: Bool)?
  /// Where the system put the buttons, to give them back.
  private var systemButtonsHome: (container: CGFloat, origins: [NSPoint])?
  private var pressMonitor: Any?
  private var lastPress: NSEvent?
  private var reportedMaximized = false

  /// Where PO tokens are made (lib/po_token.dart).
  private var botGuard: BotGuardPage?

  init(window: NSWindow, messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "lumtub/windows_shell", binaryMessenger: messenger)
    frameChannel = FlutterMethodChannel(name: "lumtub/window_frame", binaryMessenger: messenger)
    self.window = window
    super.init()
    window.delegate = self
    channel.setMethodCallHandler { [weak self] call, result in
      self?.handle(call, result: result)
    }
    frameChannel.setMethodCallHandler { [weak self] call, result in
      self?.handleFrame(call, result: result)
    }
    pressMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
      self?.lastPress = event
      return event
    }
    attachCommands()
    botGuard = BotGuardPage.register(messenger: messenger)
  }

  // MARK: Own title bar

  private func handleFrame(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    guard let window else {
      result(FlutterMethodNotImplemented)
      return
    }
    switch call.method {
    case "state":
      result(["maximized": window.isZoomed, "active": window.isKeyWindow])
      return
    case "setCustom":
      customFrame = call.arguments as? Bool ?? false
      if pipBefore == nil { applyFrame(to: window) }
      // The title bar just went or came back, so the content changed shape.
      if videoAspect > 0 { fitToVideo(window) }
    case "systemButtons":
      if let at = call.arguments as? [String: Any],
        let height = at["height"] as? Double, let left = at["left"] as? Double
      {
        systemButtons = (height: CGFloat(height), left: CGFloat(left), dark: at["dark"] as? Bool ?? false)
      } else {
        systemButtons = nil
      }
      if pipBefore == nil { applyFrame(to: window) }
    case "keepVideoShape":
      keepVideoShape(window, aspect: call.arguments as? Double ?? 0)
    case "minimize":
      window.miniaturize(nil)
    case "toggleMaximize":
      window.zoom(nil)
    case "close":
      window.performClose(nil)
    case "startDrag":
      let current = NSApp.currentEvent?.type == .leftMouseDown ? NSApp.currentEvent : lastPress
      if NSEvent.pressedMouseButtons & 1 != 0, let event = current { window.performDrag(with: event) }
    case "hidePointer":
      hidePointer(in: window, area: call.arguments as? [Double] ?? [])
    case "setDesktopGlass":
      let arguments = call.arguments as? [String: Any] ?? [:]
      let flag = { (key: String) in arguments[key] as? Bool ?? false }
      result((window as? MainFlutterWindow)?.setDesktopGlass(flag("on"), dark: flag("dark"), blur: flag("blur")) ?? ["shown": false, "blurred": false])
      return
    case "setVideoHole":
      (window as? MainFlutterWindow)?.setVideoHole(call.arguments as? Bool ?? false)
    case "startResize", "setCaption":
      break
    default:
      result(FlutterMethodNotImplemented)
      return
    }
    result(nil)
  }

  /// Hides the pointer while it rests in [area] (left, top, right, bottom
  /// from the content's top left), until it moves.
  private func hidePointer(in window: NSWindow, area: [Double]) {
    guard area.count == 4, window.isKeyWindow, let content = window.contentView else { return }
    let point = content.convert(window.mouseLocationOutsideOfEventStream, from: nil)
    let x = Double(point.x)
    let y = content.isFlipped ? Double(point.y) : Double(content.bounds.height - point.y)
    guard x >= area[0], y >= area[1], x < area[2], y < area[3] else { return }
    NSCursor.setHiddenUntilMouseMoves(true)
  }

  /// The title bar is hidden and the content runs under it, keeping the
  /// system's shadow, edges and zoom.
  private func applyFrame(to window: NSWindow) {
    window.titlebarAppearsTransparent = customFrame
    window.titleVisibility = customFrame ? .hidden : .visible
    if customFrame {
      window.styleMask.insert(.fullSizeContentView)
    } else {
      window.styleMask.remove(.fullSizeContentView)
    }
    for kind in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
      window.standardWindowButton(kind)?.isHidden = customFrame && systemButtons == nil
    }
    placeButtons(in: window)
  }

  /// Centres the red, amber and green buttons in a skin's title bar, as far
  /// from the left edge as the bar's height allows, in the bar's own dark
  /// or light look; puts them back where the system had them otherwise.
  private func placeButtons(in window: NSWindow) {
    let buttons = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton]
      .compactMap { window.standardWindowButton($0) }
    guard buttons.count == 3, let container = buttons[0].superview?.superview else { return }
    if systemButtonsHome == nil {
      systemButtonsHome = (container: container.frame.height, origins: buttons.map { $0.frame.origin })
    }
    guard let home = systemButtonsHome else { return }
    var frame = container.frame
    guard customFrame, let at = systemButtons, !window.styleMask.contains(.fullScreen) else {
      // Back to the system's place and look.
      container.appearance = nil
      if frame.height != home.container {
        frame.size.height = home.container
        frame.origin.y = window.frame.height - home.container
        container.frame = frame
        for (button, origin) in zip(buttons, home.origins) { button.setFrameOrigin(origin) }
      }
      return
    }
    container.appearance = NSAppearance(named: at.dark ? .darkAqua : .aqua)
    frame.size.height = at.height
    frame.origin.y = window.frame.height - at.height
    container.frame = frame
    let pitch = home.origins[1].x - home.origins[0].x
    for (index, button) in buttons.enumerated() {
      let y = ((at.height - button.frame.height) / 2).rounded()
      button.setFrameOrigin(NSPoint(x: at.left + CGFloat(index) * pitch, y: y))
    }
  }

  private func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    let arguments = call.arguments as? [String: Any] ?? [:]
    switch call.method {
    case "listSystemFonts":
      result(NSFontManager.shared.availableFontFamilies)
      return
    case "setMetadata":
      info[MPMediaItemPropertyTitle] = arguments["title"] as? String ?? ""
      info[MPMediaItemPropertyArtist] = arguments["artist"] as? String ?? ""
      info.removeValue(forKey: MPMediaItemPropertyArtwork)
      loadArtwork(arguments["thumbnail"] as? String ?? "")
      publish()
    case "setStatus":
      let status = call.arguments as? String ?? "stopped"
      playing = status == "playing"
      let center = MPNowPlayingInfoCenter.default()
      switch status {
      case "playing": center.playbackState = .playing
      case "paused": center.playbackState = .paused
      default:
        center.playbackState = .stopped
        info = [:]
      }
      publish()
      updateMenu()
    case "setKeepAwake":
      setKeepAwake(call.arguments as? Bool ?? false)
    case "setTopmost":
      window?.level = (call.arguments as? Bool ?? false) ? .floating : .normal
    case "enterPip":
      let width = arguments["width"] as? Double ?? 498
      let height = arguments["height"] as? Double ?? 280
      enterPip(aspect: arguments["aspect"] as? Double ?? 16 / 9, size: NSSize(width: width, height: height))
    case "exitPip":
      exitPip(keepOnTop: call.arguments as? Bool ?? false)
    case "setPipAspect":
      setPipAspect(call.arguments as? Double ?? 0)
    case "startDrag":
      follow(resize: false)
    case "startResize":
      follow(resize: true)
    case "setButtons":
      let commands = MPRemoteCommandCenter.shared()
      commands.nextTrackCommand.isEnabled = arguments["next"] as? Bool ?? false
      commands.previousTrackCommand.isEnabled = arguments["previous"] as? Bool ?? false
      updateMenu()
    case "setTimeline":
      let position = Double(arguments["position"] as? Int ?? 0) / 1000
      let duration = Double(arguments["duration"] as? Int ?? 0) / 1000
      info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = position
      if duration > 0 {
        info[MPMediaItemPropertyPlaybackDuration] = duration
      } else {
        info.removeValue(forKey: MPMediaItemPropertyPlaybackDuration)
      }
      publish()
    case "setAppIcon":
      // The Dock shows it while Lumtub runs; the app bundle keeps the
      // classic icon, which Finder and the Dock show when it is closed.
      if let data = arguments["png"] as? FlutterStandardTypedData, let image = NSImage(data: data.data) {
        NSApp.applicationIconImage = image
      } else {
        NSApp.applicationIconImage = nil
      }
    case "setTray":
      closeToTray = arguments["enabled"] as? Bool ?? false
      minimizeToTray = arguments["minimize"] as? Bool ?? false
      for key in ["show", "playPause", "next", "exit"] {
        if let label = arguments[key] as? String { labels[key] = label }
      }
      setStatusItem(closeToTray || minimizeToTray)
      if !closeToTray, !minimizeToTray, window?.isVisible == false { showWindow() }
    default:
      result(FlutterMethodNotImplemented)
      return
    }
    result(nil)
  }

  private func publish() {
    info[MPNowPlayingInfoPropertyPlaybackRate] = playing ? 1.0 : 0.0
    MPNowPlayingInfoCenter.default().nowPlayingInfo = info.isEmpty ? nil : info
  }

  private func loadArtwork(_ address: String) {
    artworkAddress = address
    // A file the app fetched (lib/now_playing_art.dart), with its own
    // certificate checks; the system's HTTPS would follow none of them.
    guard let url = URL(string: address), url.isFileURL else { return }
    DispatchQueue.global(qos: .utility).async { [weak self] in
      guard let image = NSImage(contentsOfFile: url.path) else { return }
      DispatchQueue.main.async {
        guard let self, self.artworkAddress == address, !self.info.isEmpty else { return }
        self.info[MPMediaItemPropertyArtwork] = MacShell.artwork(image)
        self.publish()
      }
    }
  }

  /// Made outside the main queue's closures: MediaPlayer asks for the
  /// picture on a queue of its own.
  private nonisolated static func artwork(_ image: NSImage) -> MPMediaItemArtwork {
    MPMediaItemArtwork(boundsSize: image.size) { _ in image }
  }

  /// Keeps the display from sleeping while a video plays.
  private func setKeepAwake(_ on: Bool) {
    if on, awake == 0 {
      var id: IOPMAssertionID = 0
      let made = IOPMAssertionCreateWithName(kIOPMAssertionTypeNoDisplaySleep as CFString, IOPMAssertionLevel(kIOPMAssertionLevelOn), "Lumtub is playing a video" as CFString, &id)
      if made == kIOReturnSuccess { awake = id }
    } else if !on, awake != 0 {
      IOPMAssertionRelease(awake)
      awake = 0
    }
  }

  private func send(_ button: String) {
    channel.invokeMethod("button", arguments: button)
  }

  private func attachCommands() {
    let commands = MPRemoteCommandCenter.shared()
    let buttons: [(MPRemoteCommand, String)] = [
      (commands.playCommand, "play"),
      (commands.pauseCommand, "pause"),
      (commands.togglePlayPauseCommand, "playpause"),
      (commands.stopCommand, "stop"),
      (commands.nextTrackCommand, "next"),
      (commands.previousTrackCommand, "previous"),
    ]
    for (command, button) in buttons {
      command.isEnabled = button != "next" && button != "previous"
      command.addTarget { [weak self] _ in
        self?.send(button)
        return .success
      }
    }
    commands.changePlaybackPositionCommand.isEnabled = true
    commands.changePlaybackPositionCommand.addTarget { [weak self] event in
      guard let event = event as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
      self?.channel.invokeMethod("seek", arguments: Int(event.positionTime * 1000))
      return .success
    }
  }

  // MARK: Picture in picture

  private func enterPip(aspect: Double, size: NSSize) {
    guard let window, pipBefore == nil, !window.styleMask.contains(.fullScreen), aspect > 0 else { return }
    pipBefore = (window.frame, window.styleMask, window.minSize)
    window.styleMask = [.borderless, .resizable]
    window.hasShadow = true
    window.minSize = NSSize(width: 120, height: 120)
    window.level = .floating
    window.contentAspectRatio = NSSize(width: aspect, height: 1)
    let area = (window.screen ?? NSScreen.main)?.visibleFrame ?? window.frame
    var origin = NSPoint(x: area.maxX - size.width - 16, y: area.minY + 16)
    if let last = lastPipOrigin {
      origin.x = min(max(last.x, area.minX), max(area.minX, area.maxX - size.width))
      origin.y = min(max(last.y, area.minY), max(area.minY, area.maxY - size.height))
    }
    window.setFrame(NSRect(origin: origin, size: size), display: true)
    refocus(window)
  }

  /// A changed style mask can take the keyboard from the Flutter view.
  private func refocus(_ window: NSWindow) {
    window.makeKeyAndOrderFront(nil)
    if let view = (window as? MainFlutterWindow)?.flutterView ?? window.contentViewController?.view { window.makeFirstResponder(view) }
  }

  private func exitPip(keepOnTop: Bool) {
    guard let window, let before = pipBefore else { return }
    pipBefore = nil
    lastPipOrigin = window.frame.origin
    window.styleMask = before.style
    // Setting the increments clears the kept ratio.
    window.contentResizeIncrements = NSSize(width: 1, height: 1)
    window.minSize = before.minSize
    window.level = keepOnTop ? .floating : .normal
    window.setFrame(before.frame, display: true)
    applyFrame(to: window)
    refocus(window)
  }

  private func setPipAspect(_ aspect: Double) {
    guard let window, pipBefore != nil, aspect > 0 else { return }
    let frame = window.frame
    let height = frame.width / aspect
    window.contentAspectRatio = NSSize(width: aspect, height: 1)
    window.setFrame(NSRect(x: frame.minX, y: frame.maxY - height, width: frame.width, height: height), display: true)
  }

  // MARK: The video's shape

  /// Gives the window the video's shape, [aspect] > 0, and keeps it while it
  /// is resized; 0 lets the shape go and puts back the size it had. A zoomed
  /// or fullscreen window keeps its size; picture in picture its own shape.
  private func keepVideoShape(_ window: NSWindow, aspect: Double) {
    guard aspect > 0, aspect.isFinite else {
      videoAspect = 0
      guard let before = shapeBefore else { return }
      shapeBefore = nil
      guard pipBefore == nil, !window.styleMask.contains(.fullScreen) else { return }
      // Setting the increments clears the kept ratio.
      window.contentResizeIncrements = NSSize(width: 1, height: 1)
      guard !window.isZoomed else { return }
      let frame = window.frame
      place(window, NSRect(x: frame.minX, y: frame.maxY - before.height, width: before.width, height: before.height))
      return
    }
    guard pipBefore == nil, !window.styleMask.contains(.fullScreen), !window.isZoomed else { return }
    videoAspect = min(max(aspect, 0.25), 4)
    if shapeBefore == nil { shapeBefore = window.frame.size }
    fitToVideo(window)
  }

  /// Sets the content's height from its width and the video's shape, both
  /// smaller when it would not fit on the screen; the top edge stays.
  private func fitToVideo(_ window: NSWindow) {
    guard videoAspect > 0, pipBefore == nil, !window.styleMask.contains(.fullScreen), !window.isZoomed else { return }
    let frame = window.frame
    let content = window.contentRect(forFrameRect: frame)
    let area = (window.screen ?? NSScreen.main)?.visibleFrame ?? frame
    let titleBar = frame.height - content.height
    var size = NSSize(width: content.width, height: (content.width / videoAspect).rounded())
    if size.height + titleBar > area.height, area.height > titleBar {
      size.height = area.height - titleBar
      size.width = (size.height * videoAspect).rounded()
    }
    guard size.width > 0, size.height > 0 else { return }
    window.contentAspectRatio = NSSize(width: videoAspect, height: 1)
    let next = window.frameRect(forContentRect: NSRect(origin: .zero, size: size))
    place(window, NSRect(x: frame.minX, y: frame.maxY - next.height, width: next.width, height: next.height))
  }

  /// Sets the window's frame, kept on its screen.
  private func place(_ window: NSWindow, _ frame: NSRect) {
    var frame = frame
    if let area = (window.screen ?? NSScreen.main)?.visibleFrame {
      frame.origin.x = min(max(frame.minX, area.minX), max(area.minX, area.maxX - frame.width))
      frame.origin.y = min(max(frame.minY, area.minY), max(area.minY, area.maxY - frame.height))
    }
    window.setFrame(frame, display: true)
  }

  /// Moves the window with the pointer, or resizes it from the bottom-right
  /// corner keeping its ratio, until the button is released.
  private func follow(resize: Bool) {
    guard let window, NSEvent.pressedMouseButtons & 1 != 0 else { return }
    if let monitor = dragMonitor { NSEvent.removeMonitor(monitor) }
    let start = NSEvent.mouseLocation
    let frame = window.frame
    let ratio = window.contentAspectRatio
    // A new press also ends it: the release may have happened outside the
    // app, where this monitor does not see it.
    dragMonitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDragged, .leftMouseUp, .leftMouseDown]) { [weak self] event in
      guard let self, let window = self.window else { return event }
      if event.type == .leftMouseUp || event.type == .leftMouseDown {
        if let monitor = self.dragMonitor { NSEvent.removeMonitor(monitor) }
        self.dragMonitor = nil
        return event
      }
      let now = NSEvent.mouseLocation
      let dx = now.x - start.x, dy = now.y - start.y
      if resize {
        let width = max(160, frame.width + dx)
        let height = ratio.width > 0 ? width * ratio.height / ratio.width : max(90, frame.height - dy)
        window.setFrame(NSRect(x: frame.minX, y: frame.maxY - height, width: width, height: height), display: true)
      } else {
        window.setFrameOrigin(NSPoint(x: frame.minX + dx, y: frame.minY + dy))
      }
      return event
    }
  }

  // MARK: Menu bar icon

  private func setStatusItem(_ on: Bool) {
    if !on {
      if let item = statusItem { NSStatusBar.system.removeStatusItem(item) }
      statusItem = nil
      return
    }
    if statusItem == nil {
      let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
      let image = NSImage(systemSymbolName: "play.rectangle.fill", accessibilityDescription: "Lumtub")
      image?.isTemplate = true
      item.button?.image = image
      item.button?.toolTip = "Lumtub"
      statusItem = item
    }
    updateMenu()
  }

  private func updateMenu() {
    guard let item = statusItem else { return }
    let menu = NSMenu()
    func add(_ key: String, _ fallback: String, _ action: Selector, enabled: Bool = true) {
      let entry = NSMenuItem(title: labels[key] ?? fallback, action: action, keyEquivalent: "")
      entry.target = self
      entry.isEnabled = enabled
      menu.addItem(entry)
    }
    add("show", "Show", #selector(showWindow))
    menu.addItem(.separator())
    add("playPause", "Play/Pause", #selector(playPause))
    add("next", "Next", #selector(playNext), enabled: MPRemoteCommandCenter.shared().nextTrackCommand.isEnabled)
    menu.addItem(.separator())
    add("exit", "Quit", #selector(quit))
    menu.autoenablesItems = false
    item.menu = menu
  }

  @objc func showWindow() {
    NSApp.activate(ignoringOtherApps: true)
    window?.makeKeyAndOrderFront(nil)
  }

  @objc private func playPause() { send("playpause") }
  @objc private func playNext() { send("next") }

  @objc private func quit() {
    NSApp.terminate(nil)
  }

  // MARK: NSWindowDelegate

  func windowDidResize(_ notification: Notification) {
    // AppKit lays the title bar out again on every size change.
    if let window { placeButtons(in: window) }
    guard let window, window.isZoomed != reportedMaximized else { return }
    reportedMaximized = window.isZoomed
    frameChannel.invokeMethod("maximized", arguments: reportedMaximized)
  }

  func windowDidExitFullScreen(_ notification: Notification) {
    if let window { placeButtons(in: window) }
  }

  func windowDidBecomeKey(_ notification: Notification) {
    frameChannel.invokeMethod("active", arguments: true)
  }

  func windowDidResignKey(_ notification: Notification) {
    if let monitor = dragMonitor { NSEvent.removeMonitor(monitor) }
    dragMonitor = nil
    frameChannel.invokeMethod("active", arguments: false)
  }

  func windowShouldClose(_ sender: NSWindow) -> Bool {
    guard closeToTray else { return true }
    sender.orderOut(nil)
    return false
  }
}

/// The hidden page lib/po_token.dart runs Google's BotGuard in, on the
/// 'lumtub/botguard' channel: 'run' runs an async function body and answers
/// the string it returns, 'close' drops the page. The page is blank and
/// loads nothing; the core makes every request. Made only when a PO token is
/// needed and closed right after, so it holds no memory while videos play.
/// Everything runs on the main thread and only ever answers asynchronously.
final class BotGuardPage: NSObject, WKNavigationDelegate {
  private var view: WKWebView?
  /// Scripts asked for before the blank page finished loading, which would
  /// otherwise be wiped by the load.
  private var queued: [(String, FlutterResult)]?
  /// Whether the blank page finished loading, and whether the rule below
  /// is in place: queued scripts run once both hold.
  private var loaded = false
  private var guarded = false
  /// Blocks every load the page could start itself (fetch, XHR, WebSocket,
  /// pictures): BotGuard's script runs offline and the core makes every
  /// request, so nothing leaves past Lumtub's proxy and TLS rules.
  private static let offline = """
    [{"trigger":{"url-filter":"://"},"action":{"type":"block"}}]
    """
  private var channel: FlutterMethodChannel?

  static func register(messenger: FlutterBinaryMessenger) -> BotGuardPage {
    let page = BotGuardPage()
    let channel = FlutterMethodChannel(name: "lumtub/botguard", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak page] call, result in
      guard let page else { return result(FlutterMethodNotImplemented) }
      switch call.method {
      case "run":
        guard let script = (call.arguments as? [String: Any])?["script"] as? String else {
          return result(FlutterError(code: "botguard", message: "No script", details: nil))
        }
        page.run(script, result)
      case "close":
        page.close()
        result(nil)
      default:
        result(FlutterMethodNotImplemented)
      }
    }
    page.channel = channel
    #if os(iOS)
      NotificationCenter.default.addObserver(
        forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
      ) { [weak page] _ in page?.close() }
    #endif
    return page
  }

  private func page() -> WKWebView {
    if let view { return view }
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    let made = WKWebView(frame: CGRect(x: 0, y: 0, width: 1, height: 1), configuration: configuration)
    made.navigationDelegate = self
    queued = []
    loaded = false
    guarded = false
    view = made
    WKContentRuleListStore.default()?.compileContentRuleList(
      forIdentifier: "lumtub-botguard-offline", encodedContentRuleList: Self.offline
    ) { [weak self, weak made] list, _ in
      DispatchQueue.main.async {
        guard let self, let made, made === self.view else { return }
        if let list { made.configuration.userContentController.add(list) }
        self.guarded = true
        self.flush(made)
      }
    }
    made.loadHTMLString("<!doctype html><title>BotGuard</title>", baseURL: nil)
    return made
  }

  private func run(_ script: String, _ result: @escaping FlutterResult) {
    let page = page()
    if queued != nil {
      queued?.append((script, result))
    } else {
      evaluate(script, in: page, result)
    }
  }

  private func evaluate(_ script: String, in page: WKWebView, _ result: @escaping FlutterResult) {
    var answered = false
    let answer: (Any?) -> Void = { value in
      if answered { return }
      answered = true
      result(value)
    }
    // A page that never answers fails the call instead of holding it.
    DispatchQueue.main.asyncAfter(deadline: .now() + 25) {
      answer(FlutterError(code: "botguard", message: "The BotGuard page did not answer in 25 s", details: nil))
    }
    page.callAsyncJavaScript(script, arguments: [:], in: nil, in: .page) { outcome in
      switch outcome {
      case .success(let value):
        answer(value as? String ?? "")
      case .failure(let error):
        answer(FlutterError(code: "botguard", message: error.localizedDescription, details: nil))
      }
    }
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    guard webView === view else { return }
    loaded = true
    flush(webView)
  }

  private func flush(_ page: WKWebView) {
    guard loaded, guarded, let ready = queued else { return }
    queued = nil
    for (script, result) in ready {
      evaluate(script, in: page, result)
    }
  }

  /// The page stays the blank one it was made with: a script cannot move it
  /// to a site or hand a link to the system.
  func webView(
    _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    let address = navigationAction.request.url?.absoluteString ?? "about:blank"
    decisionHandler(address == "about:blank" ? .allow : .cancel)
  }

  /// The system ended the page's process (memory, say): what waits fails.
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    guard webView === view else { return }
    close()
  }

  func close() {
    for (_, result) in queued ?? [] {
      result(FlutterError(code: "botguard", message: "The BotGuard page was closed", details: nil))
    }
    queued = nil
    view?.stopLoading()
    view?.navigationDelegate = nil
    view = nil
  }
}
