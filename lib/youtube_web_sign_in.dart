import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show MethodChannel;

import 'app_log.dart';
import 'l10n/l10n.dart';
import 'native_core.dart';
import 'native_http.dart';
import 'stream_resolver.dart';
import 'youtube_notifications.dart';
import 'youtube_web.dart';

/// InnerTube requests made as the signed-in YouTube website. [ask] is for
/// something the user did: the system's prompt to open the sign-in comes
/// up again even after it was closed.
/// [hl] asks for another language than the interface's, such as English
/// for pages whose counts and dates the core reads.
abstract interface class WebInnerTube {
  bool get signedIn;

  /// [body] posted to `youtubei/v1/[endpoint]`; null when signed out.
  Future<SignedAnswer?> post(String endpoint, Map<String, Object?> body,
      {bool ask = false, String? hl});
}

/// YouTube's answer to a signed-in request: its status and body.
typedef SignedAnswer = ({int status, Uint8List body});

/// A channel the signed-in Google account can act as: its own ([pageId]
/// null) or a brand channel it manages, as YouTube's channel switcher
/// lists them.
typedef YoutubeChannel = ({String name, String? handle, String? photo, String? pageId});

/// What keeps the saved cookies shut, as the Rust core reports it.
enum CookieGuard { presence, hardware, keyring, account, file }

/// The cookie sign-in: YouTube's website signed in with the cookies of a
/// browser session, taken from a browser window of its own or from a
/// cookies.txt. It is what liking posts, voting in polls and writing under
/// posts take. The cookies, their encryption and every request made with
/// them live in the Rust core (crates/lumtub-extractor/src/web_account.rs,
/// vault.rs, browser_sign_in.rs); this side never sees them.
class YoutubeWebSignIn extends ChangeNotifier implements WebInnerTube, MembersCookies, BellSource {
  YoutubeWebSignIn({required this.folder, this.base});

  /// Where the sealed cookies are kept.
  final String folder;

  /// Another server than YouTube, for tests.
  final String? base;

  bool _signedIn = false;
  CookieGuard? guard;

  /// Opened since the app started: the system no longer asks.
  @override
  bool unlocked = false;

  /// The brand channel requests act as; null for the Google account's own.
  String? pageId;

  /// Counts the channel switches made in this run.
  int channelSwitches = 0;

  /// While the browser window is open: its name.
  String? browser;
  bool waiting = false;

  /// The window was closed and the cookies are being read.
  bool reading = false;
  String? error;

  /// Counts the sign-ins made in this run.
  int signIns = 0;

  ReceivePort? _waiting;
  bool _disposed = false;

  static _Bindings? _bindings;
  static bool _tried = false;

  static _Bindings? get _native {
    if (_tried) return _bindings;
    _tried = true;
    final core = NativeCore.instance;
    if (core == null || !NativeHttp.available) return null;
    try {
      return _bindings = _Bindings(core.library);
    } catch (e) {
      logWarn('The cookie sign-in is not in this core: $e');
      return null;
    }
  }

  /// Whether this build can sign in with cookies.
  static bool get available => _native != null;

  @override
  bool get signedIn => _signedIn;

  @visibleForTesting
  set signedIn(bool value) {
    _signedIn = value;
    _notify();
  }

  /// What the system's prompt says when it asks to open the cookies.
  static String get reason => tr('Lumtub wants to use your saved YouTube sign-in');

  void load() {
    final native = _native;
    if (native == null) return;
    _read(_take(_withText(
        jsonEncode({'folder': folder, 'reason': reason, if (base != null) 'base': base}),
        native.open)));
  }

  void _read(String? status) {
    final data = status == null ? null : jsonDecode(status);
    if (data is! Map) return;
    _signedIn = data['signedIn'] == true;
    unlocked = data['unlocked'] == true;
    pageId = data['pageId'] is String ? data['pageId'] as String : null;
    guard = CookieGuard.values.where((g) => g.name == data['guard']).firstOrNull;
    _notify();
  }

  void _refresh() {
    final native = _native;
    if (native != null) _read(_take(native.status()));
  }

  /// Opens a browser window of its own at Google's sign-in and keeps the
  /// cookies once the user has signed in and closed it. [presence] asks for Windows
  /// Hello, Touch ID or the password to open them later.
  void signInWithBrowser({bool presence = false}) {
    final native = _native;
    if (native == null || waiting) return;
    if (Platform.isAndroid || Platform.isIOS) {
      unawaited(_signInInApp());
      return;
    }
    _start((port) => _withText(jsonEncode({'hello': presence}),
        (p, n) => native.browserSignIn(port.sendPort.nativePort, p, n)));
  }

  /// Keeps the cookies of the cookies.txt at [path]; wipes and deletes the
  /// file after when [delete].
  void importFile(String path, {bool presence = false, bool delete = false}) {
    final native = _native;
    if (native == null || waiting) return;
    _start((port) => _withText(jsonEncode({'path': path, 'hello': presence, 'delete': delete}),
        (p, n) => native.import(port.sendPort.nativePort, p, n)));
  }

  /// Whether the kept sign-in can be sealed again with or without the
  /// system's confirmation.
  static bool get canReseal => _native?.reseal != null;

  /// While [setPresence] seals the sign-in again.
  bool resealing = false;

  /// Seals the kept sign-in again behind Windows Hello or Touch ID when
  /// [presence], or with the system key alone, so the confirmation at
  /// each start can be turned off or on without signing in again.
  Future<void> setPresence(bool presence) async {
    final reseal = _native?.reseal;
    if (reseal == null || !signedIn || resealing || waiting) return;
    resealing = true;
    error = null;
    _notify();
    final port = ReceivePort('lumtub cookie reseal');
    try {
      final request = jsonEncode({'hello': presence});
      if (!_withText(request, (p, n) => reseal(port.sendPort.nativePort, p, n))) return;
      final message = await port.first as List;
      switch (message[0]) {
        case 0:
          logInfo('Sign-in sealed again (kept by ${message[2]})');
        case -2:
          logWarn('Could not seal the sign-in again: ${message[1]}');
          error = _why(message[1] as String);
      }
    } finally {
      port.close();
      resealing = false;
      _refresh();
    }
  }

  /// Android and iOS: no other app's cookies can be read, so Google's sign-in
  /// opens in a page of Lumtub's own (WebSignInActivity.kt, AppDelegate.swift), which hands
  /// over the youtube.com cookies as a file and then forgets them.
  Future<void> _signInInApp() async {
    error = null;
    waiting = true;
    _notify();
    String? path;
    try {
      path = await const MethodChannel('lumtub/windows_shell').invokeMethod<String>('webSignIn');
    } catch (e) {
      logWarn('The in-app sign-in failed: $e');
    }
    waiting = false;
    if (path == null) {
      error = _why('closed before signing in');
      _notify();
      return;
    }
    importFile(path, delete: true);
  }

  void _start(bool Function(ReceivePort port) begin) {
    _waiting?.close();
    final port = _waiting = ReceivePort('lumtub cookie sign-in');
    error = null;
    browser = null;
    reading = false;
    waiting = true;
    _notify();
    port.listen((message) {
      if (message is! List || message.isEmpty || !identical(port, _waiting)) return;
      switch (message[0]) {
        case 1:
          browser = message[1] as String;
        case 2:
          reading = true;
        case 0:
          logInfo('Signed in with cookies (${message[1]}, kept by ${message[2]})');
          signIns++;
          _finish(port);
          _refresh();
        case -4:
          _finish(port);
        case -2:
          logWarn('Cookie sign-in failed: ${message[1]}');
          error = _why(message[1] as String);
          _finish(port);
      }
      _notify();
    });
    if (!begin(port)) {
      error = tr('The cookie sign-in did not start');
      _finish(port);
      _notify();
    }
  }

  void _finish(ReceivePort port) {
    port.close();
    if (identical(_waiting, port)) _waiting = null;
    waiting = false;
    reading = false;
    browser = null;
  }

  static String _why(String code) => switch (code) {
        'no browser' => tr(
            'No Edge, Chrome, Firefox or other Chromium-based browser was found. Import a cookies.txt instead.'),
        'not signed in' => tr('These cookies are not signed in to YouTube'),
        'closed before signing in' => tr(
            'The browser window was closed before you signed in to YouTube. Sign in first, then close it.'),
        'no youtube.com cookies' => tr('The file has no youtube.com cookies'),
        _ => tr('Cookie sign-in failed ({0})', [code]),
      };

  /// Closes the browser window of a sign-in that is waiting.
  void cancel() {
    if (!waiting) return;
    _native?.browserCancel();
  }

  void signOut() {
    _native?.signOut();
    _waiting?.close();
    _waiting = null;
    waiting = false;
    error = null;
    _refresh();
  }

  /// [body] posted to `youtubei/v1/[endpoint]` as the signed-in website;
  /// null when signed out, or when the user closed the system's prompt to
  /// open the cookies. [ask] is for something the user did: the prompt
  /// comes up again even after it was closed.
  @override
  Future<SignedAnswer?> post(String endpoint, Map<String, Object?> body,
      {bool ask = false, String? hl}) async {
    final native = _native;
    if (native == null || !signedIn) return null;
    final port = ReceivePort('lumtub web innertube');
    final request = jsonEncode({
      'endpoint': endpoint,
      'body': body,
      'hl': hl ?? youtubeHl,
      'language': youtubeAcceptLanguage,
      'clientVersion': YoutubeWeb.clientVersion,
      'ask': ask
    });
    if (!_withText(request, (p, n) => native.innertube(port.sendPort.nativePort, p, n))) {
      port.close();
      return null;
    }
    final message = await port.first as List;
    port.close();
    final status = message[0] as int;
    if (!unlocked) _refresh();
    if (status == -1 || status == -4) return null;
    if (status == -3) throw StateError(message[1] as String);
    return (status: status, body: message[1] as Uint8List);
  }

  @override
  Future<BellAnswer?> bell(Map<String, Object?> ask, {bool userAsked = false}) async {
    final native = _native;
    final call = native?.notifications;
    if (native == null || call == null || !signedIn) return null;
    final port = ReceivePort('lumtub web notifications');
    final request = jsonEncode({
      ...ask,
      'hl': youtubeHl,
      'language': youtubeAcceptLanguage,
      'clientVersion': YoutubeWeb.clientVersion,
      'ask': userAsked,
    });
    if (!_withText(request, (p, n) => call(port.sendPort.nativePort, p, n))) {
      port.close();
      return null;
    }
    final message = await port.first as List;
    port.close();
    final status = message[0] as int;
    if (!unlocked) _refresh();
    if (status == -1 || status == -4) return null;
    if (status == -3) throw StateError(message[1] as String);
    return (status: status, json: message.length > 1 ? message[1] as String : null);
  }

  /// Whether this core can switch between the account's channels.
  static bool get canSwitchChannel => _native?.channels != null && _native?.setChannel != null;

  /// The channels of the signed-in Google account, as YouTube's channel
  /// switcher lists them; null when they could not be read. It may bring
  /// up the system's prompt to open the cookies.
  Future<List<YoutubeChannel>?> channels() async {
    final read = _native?.channels;
    if (read == null) return null;
    final answer = await post(
        'account/accounts_list',
        const {
          'requestType': 'ACCOUNTS_LIST_REQUEST_TYPE_CHANNEL_SWITCHER',
          'callCircumstance': 'SWITCHING_USERS_FULL',
        },
        ask: true);
    if (answer == null || answer.status != 200) return null;
    final body = answer.body;
    final buffer = malloc<Uint8>(body.isEmpty ? 1 : body.length);
    final Object? list;
    try {
      buffer.asTypedList(body.length).setAll(0, body);
      list = jsonDecode(_take(read(buffer, body.length)) ?? 'null');
    } finally {
      malloc.free(buffer);
    }
    if (list is! List) return null;
    return [
      for (final item in list)
        if (item case {'name': final String name})
          (
            name: name,
            handle: item['handle'] is String ? item['handle'] as String : null,
            photo: item['photo'] is String ? item['photo'] as String : null,
            pageId: item['pageId'] is String ? item['pageId'] as String : null,
          ),
    ];
  }

  /// Acts as the channel [pageId] from now on, or as the Google account's
  /// own channel when null; the choice is kept until the next sign-in.
  void setChannel(String? pageId) {
    final set = _native?.setChannel;
    if (set == null || !signedIn) return;
    _read(_take(_withText(jsonEncode({'pageId': pageId}), set)));
    if (this.pageId != pageId) return;
    channelSwitches++;
    logInfo(pageId == null
        ? "Browser sign-in now acts as the account's own channel"
        : 'Browser sign-in now acts as a brand channel');
    _notify();
  }

  /// Adds [videoId], watched from [from] to [to] seconds of [length], to
  /// the account's YouTube history; the reason it could not, or null. It
  /// never brings up the system's prompt to open the cookies.
  Future<String?> reportWatched(String videoId,
      {required double from, required double to, double length = 0}) async {
    final native = _native;
    final watched = native?.watched;
    if (native == null || watched == null || !signedIn) return 'signed out';
    final port = ReceivePort('lumtub web history');
    final request = jsonEncode({
      'video_id': videoId,
      'from': from,
      'to': to,
      'length': length,
      'hl': youtubeHl,
      'clientVersion': YoutubeWeb.clientVersion
    });
    if (!_withText(request, (p, n) => watched(port.sendPort.nativePort, p, n))) {
      port.close();
      return 'bad request';
    }
    final message = await port.first as List;
    port.close();
    return message[0] == 1 ? null : '${message.length > 1 ? message[1] : 'failed'}';
  }

  /// Writes the signed-in cookies to [path] for one yt-dlp run, a
  /// members-only video's; false when signed out or the user closed the
  /// system's prompt. The caller wipes the file with [wipeCookies].
  @override
  Future<bool> writeCookies(String path) async {
    final native = _native;
    final write = native?.cookiesFile;
    if (native == null || write == null || !signedIn) return false;
    final port = ReceivePort('lumtub cookies file');
    if (!_withText(
        jsonEncode({'path': path, 'ask': true}), (p, n) => write(port.sendPort.nativePort, p, n))) {
      port.close();
      return false;
    }
    final message = await port.first as List;
    port.close();
    if (!unlocked) _refresh();
    if (message[0] == -3) logWarn('Could not write the cookies for yt-dlp: ${message[1]}');
    return message[0] == 0;
  }

  @override
  void wipeCookies(String path) {
    final wipe = _native?.wipeCookies;
    if (wipe != null) {
      _withText(path, wipe);
    } else {
      try {
        File(path).deleteSync();
      } on FileSystemException {
        // Not written.
      }
    }
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    cancel();
    _waiting?.close();
    super.dispose();
  }

  static String? _take(Pointer<Utf8> value) => NativeCore.instance?.take(value);

  static T _withText<T>(String text, T Function(Pointer<Uint8>, int) call) {
    final bytes = utf8.encode(text);
    final buffer = malloc<Uint8>(bytes.isEmpty ? 1 : bytes.length);
    try {
      buffer.asTypedList(bytes.length).setAll(0, bytes);
      return call(buffer, bytes.length);
    } finally {
      malloc.free(buffer);
    }
  }
}

class _Bindings {
  _Bindings(DynamicLibrary library)
      : open = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_web_open'),
        status = library.lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>(
            'lumtub_web_status'),
        import = library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
            bool Function(int, Pointer<Uint8>, int)>('lumtub_web_import'),
        browserSignIn = library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
            bool Function(int, Pointer<Uint8>, int)>('lumtub_web_browser_sign_in'),
        browserCancel =
            library.lookupFunction<Void Function(), void Function()>('lumtub_web_browser_cancel'),
        signOut = library.lookupFunction<Void Function(), void Function()>('lumtub_web_sign_out'),
        innertube = library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
            bool Function(int, Pointer<Uint8>, int)>('lumtub_web_innertube'),
        cookiesFile = library.providesSymbol('lumtub_web_cookies_file')
            ? library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
                bool Function(int, Pointer<Uint8>, int)>('lumtub_web_cookies_file')
            : null,
        watched = library.providesSymbol('lumtub_web_watched')
            ? library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
                bool Function(int, Pointer<Uint8>, int)>('lumtub_web_watched')
            : null,
        reseal = library.providesSymbol('lumtub_web_reseal')
            ? library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
                bool Function(int, Pointer<Uint8>, int)>('lumtub_web_reseal')
            : null,
        wipeCookies = library.providesSymbol('lumtub_web_wipe_cookies')
            ? library.lookupFunction<Void Function(Pointer<Uint8>, Size),
                void Function(Pointer<Uint8>, int)>('lumtub_web_wipe_cookies')
            : null,
        channels = library.providesSymbol('lumtub_web_channels')
            ? library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
                Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_web_channels')
            : null,
        setChannel = library.providesSymbol('lumtub_web_set_channel')
            ? library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
                Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_web_set_channel')
            : null,
        notifications = library.providesSymbol('lumtub_web_notifications')
            ? library.lookupFunction<Bool Function(Int64, Pointer<Uint8>, Size),
                bool Function(int, Pointer<Uint8>, int)>('lumtub_web_notifications')
            : null;

  final Pointer<Utf8> Function(Pointer<Uint8>, int) open;
  final Pointer<Utf8> Function() status;
  final bool Function(int port, Pointer<Uint8>, int) import;
  final bool Function(int port, Pointer<Uint8>, int) browserSignIn;
  final void Function() browserCancel;
  final void Function() signOut;
  final bool Function(int port, Pointer<Uint8>, int) innertube;
  final bool Function(int port, Pointer<Uint8>, int)? cookiesFile;
  final void Function(Pointer<Uint8>, int)? wipeCookies;
  final bool Function(int port, Pointer<Uint8>, int)? watched;
  final bool Function(int port, Pointer<Uint8>, int)? reseal;
  final Pointer<Utf8> Function(Pointer<Uint8>, int)? channels;
  final Pointer<Utf8> Function(Pointer<Uint8>, int)? setChannel;
  final bool Function(int port, Pointer<Uint8>, int)? notifications;
}
