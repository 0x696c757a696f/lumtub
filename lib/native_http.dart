import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';
import 'package:http/http.dart' as http;

import 'encrypted_dns.dart';
import 'native_core.dart';
import 'network_proxy.dart';

/// The app's HTTP client: requests go to the Rust core's pooled client
/// (HTTP/2, compressed bodies, the app's TLS, the app's proxy) and the
/// answers stream back on a port. Without the core, or where something
/// other than the app has replaced dart:io's clients (as widget tests do),
/// it is dart:io's client.
http.Client appHttpClient() {
  final overrides = HttpOverrides.current;
  final own = overrides == null || identical(overrides, appHttpOverrides);
  return own && NativeHttp.available ? NativeHttpClient() : http.Client();
}

/// [url] for the Rust client, which reaches a SOCKS proxy itself. Names are
/// looked up by the proxy, as the bridge does, so blocked DNS does not matter.
String? nativeProxy(String? url) => NetworkProxy.remoteDns(url);

/// The Rust side of [NativeHttpClient], shared by every client.
abstract final class NativeHttp {
  static _Bindings? _bindings;
  static bool _tried = false;

  static _Bindings? get _native {
    if (_tried) return _bindings;
    _tried = true;
    final core = NativeCore.instance;
    if (core == null) return null;
    try {
      final b = _Bindings(core.library);
      b.init(NativeApi.postCObject);
      return _bindings = b;
    } catch (_) {
      return null;
    }
  }

  static bool get available => _native != null;

  /// Routes new connections through [proxy] (`http://…` or `socks5://…`);
  /// with none, through the system's proxy when [system], else directly.
  /// [dns] looks names up for direct connections instead of the system.
  /// [roots] names the certificate authorities trusted: `mozilla`,
  /// `google` or `system`; no authority of the countries in [restrict] is
  /// trusted anywhere in a chain.
  static void configure(
      {String? proxy,
      bool system = false,
      DnsServer? dns,
      String roots = 'mozilla',
      String quantum = 'prefer',
      List<String> restrict = const []}) {
    final native = _native;
    if (native == null) return;
    final bytes = utf8.encode(jsonEncode({
      'proxy': proxy,
      'system': system,
      'dns': dns?.toJson() ?? const {},
      'roots': roots,
      'quantum': quantum,
      'restrict': restrict
    }));
    _withBytes(bytes, native.configure);
  }

  static int _nextId = 1;
  static ReceivePort? _port;
  static final _open = <int, _Pending>{};

  static SendPort get _sendPort {
    final port = _port ??= ReceivePort('lumtub http')..listen(_receive);
    return port.sendPort;
  }

  static void _receive(Object? message) {
    if (message is! List || message.length < 2) return;
    final pending = _open[message[0]];
    if (pending == null) return;
    switch (message[1]) {
      case 0:
        pending.head(message[2] as int, message[3] as String, message[4] as int?,
            message.length > 5 ? message[5] as String? : null);
      case 1:
        pending.body.add(message[2] as Uint8List);
      case 2:
        _open.remove(message[0]);
        unawaited(pending.body.close());
      case 3:
        _open.remove(message[0]);
        pending.fail(message[2] as String);
    }
  }

  static T _withBytes<T>(List<int> bytes, T Function(Pointer<Uint8>, int) call) {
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
      : init = library.lookupFunction<
                Void Function(Pointer<NativeFunction<Int8 Function(Int64, Pointer<Dart_CObject>)>>),
                void Function(
                    Pointer<NativeFunction<Int8 Function(Int64, Pointer<Dart_CObject>)>>)>(
            'lumtub_http_init'),
        configure = library.lookupFunction<Void Function(Pointer<Uint8>, Size),
            void Function(Pointer<Uint8>, int)>('lumtub_http_configure'),
        send = library.lookupFunction<
            Bool Function(Int64, Int64, Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            bool Function(int, int, Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_http_send'),
        cancel =
            library.lookupFunction<Void Function(Int64), void Function(int)>('lumtub_http_cancel'),
        take = library.providesSymbol('lumtub_http_take')
            ? library.lookupFunction<Void Function(Int64, Int64), void Function(int, int)>(
                'lumtub_http_take')
            : null,
        body = library.providesSymbol('lumtub_http_send_owned')
            ? library.lookupFunction<Pointer<Uint8> Function(Size), Pointer<Uint8> Function(int)>(
                'lumtub_http_body')
            : null,
        bodyFree = library.providesSymbol('lumtub_http_send_owned')
            ? library.lookupFunction<Void Function(Pointer<Uint8>, Size),
                void Function(Pointer<Uint8>, int)>('lumtub_http_body_free')
            : null,
        sendOwned = library.providesSymbol('lumtub_http_send_owned')
            ? library.lookupFunction<
                Bool Function(Int64, Int64, Pointer<Uint8>, Size, Pointer<Uint8>, Size),
                bool Function(
                    int, int, Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_http_send_owned')
            : null;

  final void Function(Pointer<NativeFunction<Int8 Function(Int64, Pointer<Dart_CObject>)>>) init;
  final void Function(Pointer<Uint8>, int) configure;
  final bool Function(
      int id, int port, Pointer<Uint8> json, int length, Pointer<Uint8> body, int bodyLength) send;
  final void Function(int id) cancel;

  /// Tells the core the body's reader has taken so many more bytes, so it
  /// sends more; a core without it does not wait.
  final void Function(int id, int bytes)? take;

  /// A buffer in the core's memory that [sendOwned] hands over, so a large
  /// body is written there once instead of being gathered and copied.
  final Pointer<Uint8> Function(int length)? body;
  final void Function(Pointer<Uint8> body, int length)? bodyFree;
  final bool Function(
          int id, int port, Pointer<Uint8> json, int length, Pointer<Uint8> body, int bodyLength)?
      sendOwned;
}

/// A request waiting for its head, then streaming its body.
class _Pending {
  _Pending(this.id, this.request) {
    body = StreamController<List<int>>(onCancel: () {
      if (NativeHttp._open.remove(id) != null) NativeHttp._native?.cancel(id);
    });
  }
  final int id;
  final http.BaseRequest request;
  final response = Completer<http.StreamedResponse>();
  late final StreamController<List<int>> body;

  void head(int status, String headersJson, int? length, String? url) {
    final headers = <String, String>{};
    for (final pair in (jsonDecode(headersJson) as List<Object?>).cast<List<Object?>>()) {
      final name = (pair[0]! as String).toLowerCase();
      final value = pair[1]! as String;
      // As dart:io joins repeated headers.
      headers[name] = headers.containsKey(name) ? '${headers[name]},$value' : value;
    }
    // A piece counts as taken once it reaches the reader: while the reader
    // is paused, or before anyone listens, the core sends no more.
    final take = NativeHttp._native?.take;
    final stream = take == null
        ? body.stream
        : body.stream.map((piece) {
            take(id, piece.length);
            return piece;
          });
    response.complete(http.StreamedResponse(
      stream,
      status,
      // Null for a body the core decompresses.
      contentLength: length,
      request: request,
      headers: headers,
    ));
  }

  void fail(String message) {
    final error = http.ClientException(message, request.url);
    if (!response.isCompleted) {
      response.completeError(error);
      unawaited(body.close());
    } else {
      body.addError(error);
      unawaited(body.close());
    }
  }
}

/// An [http.Client] whose requests the Rust core makes.
class NativeHttpClient extends http.BaseClient {
  bool _closed = false;

  /// This client's requests, so closing it stops those still running.
  final _mine = <int>{};

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    if (_closed) throw http.ClientException('Client is closed', request.url);
    final native = NativeHttp._native;
    if (native == null) {
      throw http.ClientException('The native HTTP client is missing', request.url);
    }
    final length = request.contentLength;
    final direct = native.sendOwned != null && length != null && length >= _directBody;
    final stream = request.finalize();
    final bytes = direct ? null : await stream.toBytes();
    final owned = direct ? await _gather(native, stream, length) : null;
    // Closed while the body was being read: nothing is started.
    if (_closed) {
      if (owned != null) native.bodyFree!(owned, length!);
      throw http.ClientException('Client is closed', request.url);
    }
    final headers = [
      for (final MapEntry(:key, :value) in request.headers.entries) [key, value],
    ];
    final meta = utf8.encode(
        jsonEncode({'method': request.method, 'url': request.url.toString(), 'headers': headers}));
    final id = NativeHttp._nextId++;
    final pending = _Pending(id, request);
    NativeHttp._open[id] = pending;
    _mine
      ..removeWhere((done) => !NativeHttp._open.containsKey(done))
      ..add(id);
    final port = NativeHttp._sendPort.nativePort;
    final started = owned != null
        ? NativeHttp._withBytes(meta, (m, ml) => native.sendOwned!(id, port, m, ml, owned, length!))
        : NativeHttp._withBytes(
            meta,
            (m, ml) =>
                NativeHttp._withBytes(bytes!, (b, bl) => native.send(id, port, m, ml, b, bl)));
    if (!started) {
      NativeHttp._open.remove(id);
      throw http.ClientException('Could not start the request', request.url);
    }
    return pending.response.future;
  }

  /// Bodies this large, such as audio sent for speech recognition, are
  /// written straight into the core's memory.
  static const _directBody = 256 << 10;

  /// [stream], which must be [length] bytes, in a buffer the core owns.
  static Future<Pointer<Uint8>> _gather(
      _Bindings native, Stream<List<int>> stream, int length) async {
    final buffer = native.body!(length);
    final view = buffer.asTypedList(length);
    var at = 0;
    try {
      await for (final piece in stream) {
        if (at + piece.length > length) {
          throw const FormatException('The request body is longer than its length');
        }
        view.setAll(at, piece);
        at += piece.length;
      }
      if (at != length) throw const FormatException('The request body is shorter than its length');
      return buffer;
    } catch (_) {
      native.bodyFree!(buffer, length);
      rethrow;
    }
  }

  @override
  void close() {
    _closed = true;
    for (final id in _mine) {
      final pending = NativeHttp._open.remove(id);
      if (pending == null) continue;
      NativeHttp._native?.cancel(id);
      pending.fail('Client is closed');
    }
    _mine.clear();
  }
}
