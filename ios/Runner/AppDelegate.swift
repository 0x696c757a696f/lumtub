import AVFoundation
import AuthenticationServices
import Flutter
import MediaAccessibility
import MediaPlayer
import UIKit
import WebKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    // Videos keep their sound with the silent switch on and while the app
    // is in the background, as in other video apps.
    do {
      try AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
    } catch {
      NSLog("Lumtub: could not set the audio session: \(error)")
    }
    registerSupplementalDecoders()
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  /// iOS 26.2 and later let apps use the hardware VP9 and AV1 decoders,
  /// once registered in the process (VTRegisterSupplementalVideoDecoder-
  /// IfAvailable, macOS-only before). FFmpeg registers them only on macOS,
  /// so libmpv's videotoolbox finds them only after this. Looked up at run
  /// time: older iOS has no such function, and nothing changes there.
  private func registerSupplementalDecoders() {
    guard let videoToolbox = dlopen("/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox", RTLD_NOW),
          let symbol = dlsym(videoToolbox, "VTRegisterSupplementalVideoDecoderIfAvailable") else { return }
    typealias Register = @convention(c) (UInt32) -> Void
    let register = unsafeBitCast(symbol, to: Register.self)
    for codec in ["vp09", "av01"] {
      register(codec.utf8.reduce(UInt32(0)) { $0 << 8 | UInt32($1) })
    }
    NSLog("Lumtub: registered the VP9 and AV1 decoders VideoToolbox has")
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    if let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "LumtubShell") {
      LumtubShell.register(with: registrar)
    }
  }
}

/// The few system calls the Dart side asks for on 'lumtub/windows_shell',
/// with the method names the Android version uses.
final class LumtubShell: NSObject, FlutterPlugin, UIDocumentPickerDelegate, ASWebAuthenticationPresentationContextProviding {
  /// The answer to the 'saveFile' call whose picker is open.
  private var saving: FlutterResult?
  private var savedFile: URL?
  /// Google's sign-in page, shown over the app while it is open.
  private var signIn: ASWebAuthenticationSession?
  /// The page signing in to YouTube for its cookies, while it is open.
  private var webSignIn: WebSignInController?
  /// The 'webSignIn' call that page answers.
  private var webSignInResult: FlutterResult?

  /// Where PO tokens are made (lib/po_token.dart).
  private var botGuard: BotGuardPage?

  /// Now Playing: the Lock Screen, Control Center, the Dynamic Island and
  /// headphone buttons, as on macOS (MacShell.swift).
  private let channel: FlutterMethodChannel
  private var info: [String: Any] = [:]
  private var artworkAddress = ""
  private var playing = false

  init(channel: FlutterMethodChannel) {
    self.channel = channel
    super.init()
  }

  static func register(with registrar: FlutterPluginRegistrar) {
    let channel = FlutterMethodChannel(name: "lumtub/windows_shell", binaryMessenger: registrar.messenger())
    let shell = LumtubShell(channel: channel)
    registrar.addMethodCallDelegate(shell, channel: channel)
    shell.attachCommands()
    shell.botGuard = BotGuardPage.register(messenger: registrar.messenger())
  }

  func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    switch call.method {
    case "audioDescriptionRequested":
      // Settings › Accessibility › Audio Descriptions.
      let wanted = MAAudibleMediaCopyPreferredCharacteristics().takeRetainedValue() as? [String] ?? []
      result(wanted.contains(AVMediaCharacteristic.describesVideoForAccessibility.rawValue))
    case "captionsRequested":
      // Settings › Accessibility › Subtitles & Captioning.
      result(UIAccessibility.isClosedCaptioningEnabled)
    case "reduceTransparencyRequested":
      // Settings › Accessibility › Display & Text Size › Reduce Transparency.
      result(UIAccessibility.isReduceTransparencyEnabled)
    case "openUrl":
      guard let text = call.arguments as? String, let url = URL(string: text) else {
        result(FlutterError(code: "bad_url", message: "Not an address", details: nil))
        return
      }
      UIApplication.shared.open(url) { opened in
        result(opened ? nil : FlutterError(code: "not_opened", message: "Nothing opened \(text)", details: nil))
      }
    case "shareText":
      guard let text = call.arguments as? String, let root = LumtubShell.topController() else {
        result(FlutterError(code: "no_window", message: "Nothing to share from", details: nil))
        return
      }
      let sheet = UIActivityViewController(activityItems: [text], applicationActivities: nil)
      // An iPad shows the sheet as a popover, which needs an anchor.
      if let popover = sheet.popoverPresentationController {
        popover.sourceView = root.view
        popover.sourceRect = CGRect(x: root.view.bounds.midX, y: root.view.bounds.midY, width: 0, height: 0)
        popover.permittedArrowDirections = []
      }
      root.present(sheet, animated: true)
      result(nil)
    case "saveFile":
      saveFile(call.arguments as? [String: Any], result: result)
    case "signInPage":
      // Google sends the page back to a server Lumtub runs on 127.0.0.1.
      // Safari would send Lumtub to the background, where iOS suspends it
      // and the server cannot answer; this sheet keeps Lumtub in front.
      guard let text = call.arguments as? String, let url = URL(string: text) else {
        result(FlutterError(code: "bad_url", message: "Not an address", details: nil))
        return
      }
      signIn?.cancel()
      let session = ASWebAuthenticationSession(url: url, callbackURLScheme: "lumtub") { [weak self] _, _ in
        self?.signIn = nil
      }
      session.presentationContextProvider = self
      signIn = session
      result(session.start() ? nil : FlutterError(code: "not_opened", message: "The sign-in page did not open", details: nil))
    case "closeSignInPage":
      signIn?.cancel()
      signIn = nil
      result(nil)
    case "webSignIn":
      // No other app's cookies can be read, so Google's sign-in opens in a
      // page of Lumtub's own, as on Android (WebSignInActivity.kt).
      if webSignIn != nil {
        // The page is open already: it answers this call, the older one
        // ends as closed.
        webSignInResult?(nil)
        webSignInResult = result
        return
      }
      guard let root = LumtubShell.topController() else {
        result(FlutterError(code: "no_window", message: "Nothing to sign in from", details: nil))
        return
      }
      let page = WebSignInController { [weak self] path in
        guard let self else { return }
        self.webSignIn = nil
        let answer = self.webSignInResult
        self.webSignInResult = nil
        answer?(path)
      }
      webSignInResult = result
      webSignIn = page
      root.present(page.wrapped, animated: true)
    case "setMetadata":
      let arguments = call.arguments as? [String: Any] ?? [:]
      info[MPMediaItemPropertyTitle] = arguments["title"] as? String ?? ""
      info[MPMediaItemPropertyArtist] = arguments["artist"] as? String ?? ""
      info.removeValue(forKey: MPMediaItemPropertyArtwork)
      loadArtwork(arguments["thumbnail"] as? String ?? "")
      publish()
      result(nil)
    case "setStatus":
      let status = call.arguments as? String ?? "stopped"
      playing = status == "playing"
      if status != "playing" && status != "paused" { info = [:] }
      publish()
      result(nil)
    case "setButtons":
      let arguments = call.arguments as? [String: Any] ?? [:]
      let commands = MPRemoteCommandCenter.shared()
      commands.nextTrackCommand.isEnabled = arguments["next"] as? Bool ?? false
      commands.previousTrackCommand.isEnabled = arguments["previous"] as? Bool ?? false
      result(nil)
    case "setTimeline":
      let arguments = call.arguments as? [String: Any] ?? [:]
      let duration = Double(arguments["duration"] as? Int ?? 0) / 1000
      info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = Double(arguments["position"] as? Int ?? 0) / 1000
      if duration > 0 {
        info[MPMediaItemPropertyPlaybackDuration] = duration
      } else {
        info.removeValue(forKey: MPMediaItemPropertyPlaybackDuration)
      }
      publish()
      result(nil)
    case "isTv":
      result(false)
    case "microphone":
      let arguments = call.arguments as? [String: Any]
      microphone(on: arguments?["on"] as? Bool ?? false, mix: arguments?["mix"] as? Bool ?? false, result: result)
    case "powerSaving":
      // Low Power Mode, or a phone hot enough that iOS is about to slow it.
      let thermal = ProcessInfo.processInfo.thermalState
      result(ProcessInfo.processInfo.isLowPowerModeEnabled || thermal == .serious || thermal == .critical)
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  /// 跟读录音: before recording, asks for the microphone and moves the
  /// audio session to one that records; after, back to the one videos
  /// play in (AppDelegate), mixing with other apps when [mix]. Answers
  /// whether the core may record.
  private func microphone(on: Bool, mix: Bool, result: @escaping FlutterResult) {
    let session = AVAudioSession.sharedInstance()
    guard on else {
      do {
        try session.setCategory(.playback, mode: .moviePlayback, options: mix ? [.mixWithOthers] : [])
      } catch {
        NSLog("Lumtub: could not set the audio session back: \(error)")
      }
      result(true)
      return
    }
    let answer: (Bool) -> Void = { granted in
      DispatchQueue.main.async {
        guard granted else {
          result(false)
          return
        }
        do {
          try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker])
          try session.setActive(true)
          result(true)
        } catch {
          result(FlutterError(code: "session", message: "\(error)", details: nil))
        }
      }
    }
    if #available(iOS 17.0, *) {
      AVAudioApplication.requestRecordPermission(completionHandler: answer)
    } else {
      session.requestRecordPermission(answer)
    }
  }

  /// Hands {name, mime, bytes} to the system's "Save to Files" sheet;
  /// answers true once saved, false when cancelled.
  private func saveFile(_ arguments: [String: Any]?, result: @escaping FlutterResult) {
    guard let name = arguments?["name"] as? String,
      let bytes = arguments?["bytes"] as? FlutterStandardTypedData,
      let root = LumtubShell.topController()
    else {
      result(FlutterError(code: "bad_arguments", message: "Nothing to save", details: nil))
      return
    }
    // One picker at a time: the open one answers its own call and removes
    // its own file.
    if saving != nil {
      result(false)
      return
    }
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
    let file = folder.appendingPathComponent((name as NSString).lastPathComponent)
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      try bytes.data.write(to: file, options: .atomic)
    } catch {
      result(FlutterError(code: "write_failed", message: "\(error)", details: nil))
      return
    }
    saving = result
    savedFile = file
    let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
    picker.delegate = self
    root.present(picker, animated: true)
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    finishSaving(true)
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    finishSaving(false)
  }

  private func finishSaving(_ saved: Bool) {
    saving?(saved)
    saving = nil
    if let file = savedFile {
      try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }
    savedFile = nil
  }

  func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    return scenes.flatMap { $0.windows }.first { $0.isKeyWindow } ?? scenes.first?.windows.first ?? ASPresentationAnchor()
  }

  private func publish() {
    if info.isEmpty {
      MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
      return
    }
    info[MPNowPlayingInfoPropertyPlaybackRate] = playing ? 1.0 : 0.0
    info[MPNowPlayingInfoPropertyMediaType] = MPNowPlayingInfoMediaType.video.rawValue
    MPNowPlayingInfoCenter.default().nowPlayingInfo = info
  }

  private func loadArtwork(_ address: String) {
    artworkAddress = address
    // A file the app fetched (lib/now_playing_art.dart), with its own
    // certificate checks; the system's HTTPS would follow none of them.
    guard let url = URL(string: address), url.isFileURL else { return }
    DispatchQueue.global(qos: .utility).async { [weak self] in
      guard let image = UIImage(contentsOfFile: url.path) else { return }
      DispatchQueue.main.async {
        guard let self, self.artworkAddress == address, !self.info.isEmpty else { return }
        self.info[MPMediaItemPropertyArtwork] = LumtubShell.artwork(image)
        self.publish()
      }
    }
  }

  /// Made outside the main queue's closures: MediaPlayer asks for the
  /// picture on a queue of its own.
  private nonisolated static func artwork(_ image: UIImage) -> MPMediaItemArtwork {
    MPMediaItemArtwork(boundsSize: image.size) { _ in image }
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
        self?.channel.invokeMethod("button", arguments: button)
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

  private static func topController() -> UIViewController? {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let window = scenes.flatMap { $0.windows }.first { $0.isKeyWindow } ?? scenes.first?.windows.first
    var top = window?.rootViewController
    while let presented = top?.presentedViewController {
      top = presented
    }
    return top
  }
}

/// Google's sign-in to YouTube in a page of Lumtub's own, for the cookies
/// members-only videos and community posts need. Only the sign-in is shown;
/// nothing is played in it. The page keeps nothing on the device: once YouTube
/// shows signed in, the youtube.com cookies go to a file only this app can
/// read (the core takes them and wipes it), and the page's data goes with it.
final class WebSignInController: UIViewController, WKNavigationDelegate, UIAdaptivePresentationControllerDelegate {
  private static let signInAddress = "https://accounts.google.com/ServiceLogin?service=youtube&passive=true"
    + "&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fm.youtube.com%252F"

  private let done: (String?) -> Void
  private var finished = false
  private var web: WKWebView?

  init(done: @escaping (String?) -> Void) {
    self.done = done
    super.init(nibName: nil, bundle: nil)
  }

  required init?(coder: NSCoder) {
    fatalError("not used")
  }

  /// The page inside a bar with a Cancel button.
  lazy var wrapped: UINavigationController = {
    let navigation = UINavigationController(rootViewController: self)
    navigation.presentationController?.delegate = self
    return navigation
  }()

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .cancel, target: self, action: #selector(cancel))
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    // Google turns away pages that call themselves an app's web view;
    // this one is only the sign-in, as in Safari.
    let major = UIDevice.current.systemVersion.split(separator: ".").first ?? "18"
    configuration.applicationNameForUserAgent = "Version/\(major).0 Mobile/15E148 Safari/604.1"
    let web = WKWebView(frame: view.bounds, configuration: configuration)
    web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    web.navigationDelegate = self
    web.isOpaque = false
    web.backgroundColor = .systemBackground
    view.addSubview(web)
    self.web = web
    if let url = URL(string: WebSignInController.signInAddress) {
      web.load(URLRequest(url: url))
    }
  }

  func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
    let scheme = navigationAction.request.url?.scheme?.lowercased()
    // The sign-in pages are all https; nothing in plain text, as on Android.
    decisionHandler(scheme == "https" || scheme == "about" ? .allow : .cancel)
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    title = webView.url?.host
    guard let host = webView.url?.host?.lowercased(), host == "youtube.com" || host.hasSuffix(".youtube.com") else { return }
    webView.configuration.websiteDataStore.httpCookieStore.getAllCookies { [weak self] cookies in
      self?.take(cookies)
    }
  }

  /// Keeps the cookies once YouTube shows the account signed in.
  private func take(_ cookies: [HTTPCookie]) {
    if finished { return }
    var seen = Set<String>()
    var pairs: [String] = []
    for cookie in cookies {
      let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
      guard domain == "youtube.com" || domain.hasSuffix(".youtube.com"), seen.insert(cookie.name).inserted else { continue }
      pairs.append("\(cookie.name)=\(cookie.value)")
    }
    guard seen.contains("SAPISID") || seen.contains("__Secure-3PAPISID") else { return }
    let manager = FileManager.default
    guard let folder = manager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return }
    let file = folder.appendingPathComponent("web-sign-in.txt")
    do {
      try manager.createDirectory(at: folder, withIntermediateDirectories: true)
      try? manager.removeItem(at: file)
      manager.createFile(atPath: file.path, contents: nil, attributes: [.posixPermissions: 0o600, .protectionKey: FileProtectionType.complete])
      try Data(pairs.joined(separator: "; ").utf8).write(to: file, options: [.completeFileProtection])
      var values = URLResourceValues()
      values.isExcludedFromBackup = true
      var marked = file
      try? marked.setResourceValues(values)
    } catch {
      NSLog("Lumtub: could not keep the sign-in: \(error)")
      return
    }
    finish(file.path)
  }

  @objc private func cancel() {
    finish(nil)
  }

  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    finish(nil)
  }

  /// Answers once, closes the page and drops everything it held.
  func finish(_ path: String?) {
    if finished { return }
    finished = true
    if let web = web {
      web.stopLoading()
      web.navigationDelegate = nil
      web.configuration.websiteDataStore.removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast) {}
    }
    web = nil
    if wrapped.presentingViewController != nil {
      wrapped.dismiss(animated: true)
    }
    done(path)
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
