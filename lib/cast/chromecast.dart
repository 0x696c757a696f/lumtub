import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import '../app_log.dart';
import 'cast_device.dart';
import 'cast_parse.dart';
import 'mdns.dart';

// Google Cast (CASTV2) sender: a TLS connection to port 8009 carrying
// length-prefixed protobuf CastMessages whose payloads are JSON. Only the
// five CastMessage fields in use are encoded by hand.

const castConnectionNamespace = 'urn:x-cast:com.google.cast.tp.connection';
const castHeartbeatNamespace = 'urn:x-cast:com.google.cast.tp.heartbeat';
const castReceiverNamespace = 'urn:x-cast:com.google.cast.receiver';
const castMediaNamespace = 'urn:x-cast:com.google.cast.media';

/// The Default Media Receiver, which plays any address it is given.
const defaultMediaReceiverId = 'CC1AD845';

/// One CastMessage with a string payload.
class CastMessage {
  const CastMessage(
      {required this.source,
      required this.destination,
      required this.namespace,
      required this.payload});
  final String source;
  final String destination;
  final String namespace;
  final String payload;

  Map<String, dynamic>? get json {
    try {
      final data = jsonDecode(payload);
      return data is Map<String, dynamic> ? data : null;
    } on FormatException {
      return null;
    }
  }
}

void _varint(BytesBuilder out, int value) {
  while (value > 0x7F) {
    out.addByte((value & 0x7F) | 0x80);
    value >>= 7;
  }
  out.addByte(value);
}

void _stringField(BytesBuilder out, int field, String value) {
  final bytes = utf8.encode(value);
  _varint(out, (field << 3) | 2);
  _varint(out, bytes.length);
  out.add(bytes);
}

/// The protobuf encoding of [message]: protocol_version CASTV2_1_0,
/// source_id, destination_id, namespace, payload_type STRING and
/// payload_utf8.
Uint8List encodeCastMessage(CastMessage message) {
  final out = BytesBuilder();
  _varint(out, 1 << 3);
  _varint(out, 0);
  _stringField(out, 2, message.source);
  _stringField(out, 3, message.destination);
  _stringField(out, 4, message.namespace);
  _varint(out, 5 << 3);
  _varint(out, 0);
  _stringField(out, 6, message.payload);
  return out.toBytes();
}

/// [message] with the 4-byte big-endian length the socket carries.
Uint8List frameCastMessage(CastMessage message) {
  final body = encodeCastMessage(message);
  return (BytesBuilder()
        ..add((ByteData(4)..setUint32(0, body.length)).buffer.asUint8List())
        ..add(body))
      .toBytes();
}

CastMessage _message(Object? json) {
  if (json is! Map) throw const FormatException('bad message');
  if (json['error'] case final String error) throw FormatException(error);
  return CastMessage(
      source: '${json['source'] ?? ''}',
      destination: '${json['destination'] ?? ''}',
      namespace: '${json['namespace'] ?? ''}',
      payload: '${json['payload'] ?? ''}');
}

/// Reads a CastMessage in the core; fields it does not use are skipped.
/// Throws [FormatException] on a malformed one.
CastMessage decodeCastMessage(Uint8List bytes) =>
    _message(readInCore('lumtub_cast_message', bytes));

/// Splits the bytes of a socket into the messages they frame, in the core.
/// The core is asked only once a whole frame has come, so a message sent
/// in small pieces is not copied over again for each.
class CastFrameReader {
  final _bytes = BytesBuilder(copy: false);

  /// The first bytes of the frame being read, up to its 4-byte length.
  final _head = <int>[];

  /// The core's `MAX_CAST_MESSAGE`: a longer frame is its error to give.
  static const _maxMessage = 1 << 20;

  List<CastMessage> add(List<int> data) {
    for (var i = 0; _head.length < 4 && i < data.length; i++) {
      _head.add(data[i]);
    }
    _bytes.add(data);
    if (_head.length < 4) return const [];
    final length = (_head[0] << 24) | (_head[1] << 16) | (_head[2] << 8) | _head[3];
    if (length <= _maxMessage && _bytes.length < 4 + length) return const [];
    final buffer = _bytes.takeBytes();
    final answer = readInCore('lumtub_cast_frames', buffer);
    if (answer is! Map) throw const FormatException('bad frames');
    if (answer['error'] case final String error) throw FormatException(error);
    final used = (answer['used'] as num?)?.toInt() ?? 0;
    _head.clear();
    if (used < buffer.length) {
      final rest = Uint8List.sublistView(buffer, used);
      _head.addAll(rest.take(4));
      _bytes.add(rest);
    }
    return [for (final message in answer['messages'] as List? ?? const []) _message(message)];
  }
}

/// The receiver app named [appId] in a RECEIVER_STATUS payload.
({String transportId, String sessionId})? parseReceiverApp(
    Map<String, dynamic> json, String appId) {
  final status = json['status'];
  final apps = status is Map<String, Object?> ? status['applications'] : null;
  if (apps is! List) return null;
  for (final app in apps.whereType<Map<String, Object?>>()) {
    if (app
        case {
          'appId': final String id,
          'transportId': final String transportId,
          'sessionId': final String sessionId
        } when id == appId) {
      return (transportId: transportId, sessionId: sessionId);
    }
  }
  return null;
}

/// The first entry of a MEDIA_STATUS payload; null when it lists none.
class MediaStatus {
  const MediaStatus({required this.sessionId, required this.status});
  final int sessionId;
  final CastStatus status;
}

MediaStatus? parseMediaStatus(Map<String, dynamic> json) {
  final list = json['status'];
  if (list is! List || list.isEmpty || list.first is! Map) return null;
  final entry = list.first as Map;
  final state = switch (entry['playerState']) {
    'PLAYING' => CastState.playing,
    'PAUSED' => CastState.paused,
    'BUFFERING' => CastState.loading,
    _ => CastState.stopped,
  };
  Duration seconds(Object? value) =>
      value is num ? Duration(milliseconds: (value * 1000).round()) : Duration.zero;
  final media = entry['media'];
  return MediaStatus(
    sessionId: (entry['mediaSessionId'] as num?)?.toInt() ?? 0,
    status: CastStatus(
        state: state,
        position: seconds(entry['currentTime']),
        duration: media is Map ? seconds(media['duration']) : Duration.zero),
  );
}

/// The `metadata` of a LOAD request: a music track (type 3) for sound only,
/// else a generic movie (type 0) with the title.
Map<String, Object?> castMetadata(CastMedia media) => media.audioOnly
    ? {
        'metadataType': 3,
        'title': media.title,
        if (media.artist case final artist? when artist.isNotEmpty) 'artist': artist,
        if (media.image case final image?)
          'images': [
            {'url': image}
          ],
      }
    : {'metadataType': 0, 'title': media.title};

/// Connects to a Chromecast; replaceable in tests.
typedef CastConnector = Future<Socket> Function(InternetAddress host, int port);

Future<Socket> _secureConnect(InternetAddress host, int port) =>
    // Chromecasts present a self-signed certificate; it is accepted for
    // this connection only.
    // security-lint: allow tls-bypass (a Chromecast's certificate is self-signed and chains to no public root)
    SecureSocket.connect(host, port,
        onBadCertificate: (_) => true, timeout: const Duration(seconds: 6));

/// Whether a Cast device's TXT record says it plays sound only. `ca` holds
/// capability bits: 1 is video out, 4 is audio out. A device that does not
/// show video is a speaker; so is a speaker group (`md=Google Cast Group`),
/// whose `ca` may be missing. A record naming neither is taken to show video.
bool chromecastAudioOnly(Map<String, String> txt) {
  final ca = int.tryParse(txt['ca'] ?? '');
  if (ca != null) return ca & 1 == 0 && ca & 4 != 0;
  return (txt['md'] ?? '').toLowerCase() == 'google cast group';
}

/// A Chromecast, driven through the Default Media Receiver.
class ChromecastDevice implements CastDevice {
  ChromecastDevice(
      {required this.id,
      required this.name,
      required this.address,
      this.port = 8009,
      this.audioOnly = false,
      CastConnector? connector})
      : _connector = connector ?? _secureConnect;

  factory ChromecastDevice.fromService(MdnsService service) => ChromecastDevice(
      id: service.id,
      name: service.name,
      address: service.host,
      port: service.port,
      audioOnly: chromecastAudioOnly(service.txt));

  @override
  final String id;
  @override
  final String name;
  @override
  CastProtocol get protocol => CastProtocol.chromecast;
  final InternetAddress address;
  @override
  String get host => address.address;
  @override
  final int port;
  @override
  final bool audioOnly;
  final CastConnector _connector;

  static const _sender = 'sender-0';
  Socket? _socket;
  Timer? _heartbeat;
  final _reader = CastFrameReader();
  final _pending = <int, Completer<Map<String, dynamic>>>{};
  Completer<({String transportId, String sessionId})>? _launch;
  var _requestId = 0;
  String? _transportId;
  String? _sessionId;
  int? _mediaSessionId;
  var _duration = Duration.zero;

  Future<void> _connect() async {
    if (_socket != null) return;
    // ignore: close_sinks, the socket is kept in _socket and destroyed by close()
    final Socket socket;
    try {
      socket = await _connector(address, port);
    } on SocketException catch (e) {
      throw CastException(e.message);
    } on TimeoutException {
      throw const CastException('timed out');
    } on HandshakeException catch (e) {
      throw CastException(e.message);
    }
    _socket = socket;
    socket.listen(_onData, onError: (_) => _lost(), onDone: _lost, cancelOnError: true);
    _send(castConnectionNamespace, 'receiver-0', {'type': 'CONNECT'});
    _heartbeat = Timer.periodic(const Duration(seconds: 5),
        (_) => _send(castHeartbeatNamespace, 'receiver-0', {'type': 'PING'}));
  }

  void _lost() {
    _heartbeat?.cancel();
    _socket = null;
    _transportId = _sessionId = _mediaSessionId = null;
    for (final waiting in _pending.values) {
      if (!waiting.isCompleted) waiting.completeError(const CastException('connection lost'));
    }
    _pending.clear();
    if (_launch case final launch? when !launch.isCompleted) {
      launch.completeError(const CastException('connection lost'));
    }
  }

  void _onData(List<int> data) {
    final List<CastMessage> messages;
    try {
      messages = _reader.add(data);
    } on FormatException {
      _socket?.destroy();
      _lost();
      return;
    } on RangeError {
      _socket?.destroy();
      _lost();
      return;
    }
    for (final message in messages) {
      final json = message.json;
      if (json == null) continue;
      switch (json['type']) {
        case 'PING':
          _send(castHeartbeatNamespace, message.source, {'type': 'PONG'});
        case 'RECEIVER_STATUS':
          if (parseReceiverApp(json, defaultMediaReceiverId) case final app?
              when _launch?.isCompleted == false) {
            _launch!.complete(app);
          }
        case 'LAUNCH_ERROR':
          if (_launch case final launch? when !launch.isCompleted) {
            launch.completeError(CastException('${json['reason'] ?? 'launch failed'}'));
          }
        case 'MEDIA_STATUS':
          if (parseMediaStatus(json) case final media? when media.sessionId != 0) {
            _mediaSessionId = media.sessionId;
          }
      }
      final id = json['requestId'];
      if (id is int && id != 0) _pending.remove(id)?.complete(json);
    }
  }

  void _send(String namespace, String destination, Map<String, Object?> payload) {
    _socket?.add(frameCastMessage(CastMessage(
        source: _sender,
        destination: destination,
        namespace: namespace,
        payload: jsonEncode(payload))));
  }

  Future<Map<String, dynamic>> _request(
      String namespace, String destination, Map<String, Object?> payload,
      {Duration timeout = const Duration(seconds: 10)}) {
    if (_socket == null) return Future.error(const CastException('connection lost'));
    final id = ++_requestId;
    final completer = _pending[id] = Completer();
    _send(namespace, destination, {...payload, 'requestId': id});
    return completer.future.timeout(timeout, onTimeout: () {
      _pending.remove(id);
      throw const CastException('timed out');
    });
  }

  @override
  Future<void> load(CastMedia media) async {
    await _connect();
    try {
      final launch = _launch = Completer();
      _send(castReceiverNamespace, 'receiver-0',
          {'type': 'LAUNCH', 'appId': defaultMediaReceiverId, 'requestId': ++_requestId});
      final app = await launch.future.timeout(const Duration(seconds: 15),
          onTimeout: () => throw const CastException('timed out'));
      _transportId = app.transportId;
      _sessionId = app.sessionId;
      _send(castConnectionNamespace, app.transportId, {'type': 'CONNECT'});
      final reply = await _request(
          castMediaNamespace,
          app.transportId,
          {
            'type': 'LOAD',
            'autoplay': true,
            'currentTime': media.start.inMilliseconds / 1000,
            'media': {
              'contentId': media.url,
              'contentType': media.mime,
              'streamType': 'BUFFERED',
              'metadata': castMetadata(media),
              if (media.subtitles case final subtitles?)
                'tracks': [
                  {
                    'trackId': 1,
                    'type': 'TEXT',
                    'subtype': 'SUBTITLES',
                    'trackContentId': subtitles.vtt,
                    'trackContentType': 'text/vtt',
                    'name': media.title,
                    if (subtitles.language case final language?) 'language': language,
                  },
                ],
            },
            if (media.subtitles != null) 'activeTrackIds': [1],
          },
          timeout: const Duration(seconds: 20));
      if (reply['type'] != 'MEDIA_STATUS') {
        throw CastException(
            '${reply['type']}${reply['reason'] != null ? ': ${reply['reason']}' : ''}');
      }
      final status = parseMediaStatus(reply);
      if (status != null) {
        _mediaSessionId = status.sessionId;
        _duration = status.status.duration;
      }
    } catch (e) {
      await close();
      rethrow;
    }
  }

  Future<void> _control(String type, [Map<String, Object?> extra = const {}]) async {
    final transport = _transportId;
    final session = _mediaSessionId;
    if (transport == null || session == null) throw const CastException('nothing is playing');
    final reply = await _request(
        castMediaNamespace, transport, {'type': type, 'mediaSessionId': session, ...extra});
    if (reply['type'] == 'INVALID_REQUEST' || reply['type'] == 'INVALID_PLAYER_STATE') {
      throw CastException('${reply['reason'] ?? reply['type']}');
    }
  }

  @override
  Future<void> play() => _control('PLAY');
  @override
  Future<void> pause() => _control('PAUSE');
  @override
  Future<void> seek(Duration position) =>
      _control('SEEK', {'currentTime': position.inMilliseconds / 1000});

  @override
  Future<void> stop() async {
    try {
      if (_sessionId case final session?) {
        await _request(castReceiverNamespace, 'receiver-0', {'type': 'STOP', 'sessionId': session},
            timeout: const Duration(seconds: 3));
      }
    } on CastException catch (e) {
      logWarn('Chromecast stop failed: $e');
    } finally {
      await close();
    }
  }

  @override
  Future<CastStatus?> status() async {
    final transport = _transportId;
    if (transport == null) return null;
    try {
      final reply = await _request(castMediaNamespace, transport, {'type': 'GET_STATUS'},
          timeout: const Duration(seconds: 4));
      final media = parseMediaStatus(reply);
      if (media == null) return const CastStatus(state: CastState.stopped);
      _mediaSessionId = media.sessionId;
      if (media.status.duration > Duration.zero) _duration = media.status.duration;
      return CastStatus(
          state: media.status.state, position: media.status.position, duration: _duration);
    } on CastException {
      return null;
    }
  }

  @override
  Future<void> close() async {
    _heartbeat?.cancel();
    final socket = _socket;
    _socket = null;
    _transportId = _sessionId = _mediaSessionId = null;
    for (final waiting in _pending.values) {
      if (!waiting.isCompleted) waiting.completeError(const CastException('connection lost'));
    }
    _pending.clear();
    socket?.destroy();
  }
}

/// Searches the LAN for Chromecasts for [timeout].
Stream<CastDevice> discoverChromecasts({Duration timeout = const Duration(seconds: 6)}) =>
    discoverMdns(timeout: timeout).map(ChromecastDevice.fromService);
