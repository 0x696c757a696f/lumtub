import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

import 'package:ffi/ffi.dart';

import '../native_core.dart';
import '../secure_store.dart';
import 'cast_device.dart';
import 'mdns.dart';

/// One request to lumtub_core's AirPlay sender, on another isolate since it
/// blocks while the device answers; a refusal is thrown as [CastException].
Future<Map<String, dynamic>> airPlayAsk(Map<String, Object?> ask) async {
  final text = jsonEncode(ask);
  final answer = jsonDecode(await Isolate.run(() => _airPlayCall(text)));
  if (answer is! Map<String, dynamic>) throw const CastException('no answer');
  if (answer['error'] case final String error) throw CastException(error);
  return answer;
}

String _airPlayCall(String text) {
  final core = NativeCore.instance;
  if (core == null) return '{"error":"no lumtub_core"}';
  final call = core.library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_airplay');
  return core.take(core.withText(text, call)) ?? '{"error":"no answer"}';
}

/// The feature bits an AirPlay receiver announces, written "0xLOW,0xHIGH".
int airPlayFeatures(String? text) {
  if (text == null) return 0;
  int part(String s) => int.tryParse(s.trim().replaceFirst(RegExp('^0[xX]'), ''), radix: 16) ?? 0;
  final parts = text.split(',');
  return part(parts[0]) | (parts.length > 1 ? part(parts[1]) << 32 : 0);
}

/// Feature bits of receivers lumtub_core can send sound to itself: audio
/// (bit 9) or buffered audio (40), with AirPlay 2 pairing and encryption
/// (unified media control 38, HomeKit pairing 46, CoreUtils pairing 48).
bool airPlayStreamsAudio(int features) =>
    features & (1 << 9 | 1 << 40) != 0 && features & (1 << 38 | 1 << 46 | 1 << 48) != 0;

int _statusFlags(Map<String, String> txt) =>
    int.tryParse((txt['sf'] ?? txt['flags'] ?? '0').replaceFirst(RegExp('^0[xX]'), ''),
        radix: 16) ??
    0;

/// Thrown when the device wants the PIN it shows before it plays; with
/// several speakers, [device] is the one that wants it.
class AirPlayPinNeeded extends CastException {
  const AirPlayPinNeeded([this.device]) : super('PIN needed');
  final AirPlayDevice? device;
}

/// The keys kept from pairing with each receiver, encrypted on disk.
class AirPlayPairings {
  AirPlayPairings([this.file]);
  SecureJsonFile? file;
  Map<String, dynamic>? _all;

  Future<Map<String, dynamic>> _read() async => _all ??= await file?.read() ?? <String, dynamic>{};

  Future<String?> of(String id) async => (await _read())[id] as String?;

  Future<void> put(String id, String credentials) async {
    final all = await _read();
    all[id] = credentials;
    await file?.write(all);
  }

  /// Forgets every receiver.
  Future<void> clear() async {
    _all = <String, dynamic>{};
    await file?.delete();
  }

  Future<void> forget(String id) async {
    final all = await _read();
    if (all.remove(id) != null) await file?.write(all);
  }
}

/// An Apple TV, or a TV with AirPlay, that plays the address it is given;
/// or, [audioOnly], an AirPlay 2 speaker (HomePod, AirPort Express 2, a
/// speaker or receiver with AirPlay 2) that lumtub_core sends the sound to
/// ([AirPlaySpeakers]).
class AirPlayDevice implements CastDevice {
  AirPlayDevice(
      {required this.id,
      required this.name,
      required this.address,
      required this.port,
      required this.features,
      this.flags = 0,
      this.audioOnly = false,
      this.pairings});

  /// A receiver found by mDNS as `_airplay._tcp`: one that plays video, or
  /// a speaker the core can send sound to; null for others.
  static AirPlayDevice? fromService(MdnsService service, AirPlayPairings? pairings) {
    final features = airPlayFeatures(service.txt['features'] ?? service.txt['ft']);
    // Macs take sound, not addresses to play.
    final video =
        features & 1 != 0 && !RegExp(r'^Mac\d+,\d+$').hasMatch(service.txt['model'] ?? '');
    if (!video && !airPlayStreamsAudio(features)) return null;
    return AirPlayDevice(
      id: 'airplay:${service.txt['deviceid'] ?? service.id}',
      name: service.name,
      address: service.host,
      port: service.port,
      features: features,
      flags: _statusFlags(service.txt),
      audioOnly: !video,
      pairings: pairings,
    );
  }

  /// A speaker found as `_raop._tcp` (named `AABBCCDDEEFF@Name`) that the
  /// core can send sound to; null for others, such as first-generation
  /// AirPlay speakers.
  static AirPlayDevice? fromRaop(MdnsService service, AirPlayPairings? pairings) {
    final match = RegExp(r'^([0-9A-Fa-f]{12})@(.+)$').firstMatch(service.name);
    if (match == null) return null;
    final features = airPlayFeatures(service.txt['ft'] ?? service.txt['features']);
    if (!airPlayStreamsAudio(features)) return null;
    final mac = match[1]!.toUpperCase();
    final deviceId = [for (var i = 0; i < 12; i += 2) mac.substring(i, i + 2)].join(':');
    return AirPlayDevice(
      id: 'airplay:$deviceId',
      name: match[2]!,
      address: service.host,
      port: service.port,
      features: features,
      flags: _statusFlags(service.txt),
      audioOnly: true,
      pairings: pairings,
    );
  }

  @override
  final String id;
  @override
  final String name;
  final InternetAddress address;
  @override
  final int port;
  @override
  final bool audioOnly;
  final int features;
  final int flags;
  final AirPlayPairings? pairings;
  int? _session;
  var _ready = false;

  @override
  CastProtocol get protocol => CastProtocol.airplay;
  @override
  String get host => address.address;

  /// AirPlay 2: unified media control or HomeKit pairing announced.
  bool get v2 => features & (1 << 38 | 1 << 48) != 0;

  /// Whether the device asks for the PIN it shows.
  bool get needsPin => flags & (0x8 | 0x200) != 0;

  /// Whether lumtub_core can send the sound to it, alone or with others.
  bool get streamsAudio => airPlayStreamsAudio(features);

  String get _target => address.type == InternetAddressType.IPv6
      ? '[${address.address}]:$port'
      : '${address.address}:$port';

  /// Asks the device to show a PIN; the pairing to finish with it.
  Future<int> startPairing() async =>
      (await airPlayAsk({'op': 'pairStart', 'address': _target}))['pairing'] as int;

  /// Pairs with the PIN the user read off the TV and keeps the keys.
  Future<void> finishPairing(int pairing, String pin) async {
    final answer = await airPlayAsk({'op': 'pairFinish', 'pairing': pairing, 'pin': pin});
    await pairings?.put(id, answer['credentials'] as String);
  }

  @override
  Future<void> load(CastMedia media) async {
    final credentials = await pairings?.of(id);
    if (credentials == null && needsPin) throw const AirPlayPinNeeded();
    try {
      final answer = await airPlayAsk({
        'op': 'play',
        'address': _target,
        if (credentials != null) 'credentials': credentials,
        'transient': credentials == null && v2,
        'v2': v2,
        'url': media.url,
        'position': media.start.inMilliseconds / 1000,
      });
      _session = answer['session'] as int;
      _ready = false;
    } on CastException catch (e) {
      if (credentials != null && e.message.contains('pair again')) {
        await pairings?.forget(id);
        throw const AirPlayPinNeeded();
      }
      if (credentials == null && RegExp('needs a PIN|needs pairing|refused').hasMatch(e.message)) {
        throw const AirPlayPinNeeded();
      }
      rethrow;
    }
  }

  Future<void> _steer(Map<String, Object?> ask) async {
    final session = _session;
    if (session == null) throw const CastException('not playing');
    await airPlayAsk({...ask, 'session': session});
  }

  @override
  Future<void> play() => _steer({'op': 'rate', 'value': 1.0});
  @override
  Future<void> pause() => _steer({'op': 'rate', 'value': 0.0});
  @override
  Future<void> seek(Duration position) =>
      _steer({'op': 'seek', 'seconds': position.inMilliseconds / 1000});

  @override
  Future<CastStatus?> status() async {
    final session = _session;
    if (session == null) return null;
    try {
      final s = await airPlayAsk({'op': 'status', 'session': session});
      final duration = (s['duration'] as num?)?.toDouble() ?? 0;
      final ready = s['ready'] == true;
      // After the end the device reports nothing about the item any more.
      final ended = _ready && !ready && duration == 0;
      _ready |= ready;
      final state = ended || s['error'] != null
          ? CastState.stopped
          : !ready
              ? CastState.loading
              : ((s['rate'] as num?) ?? 0) > 0
                  ? CastState.playing
                  : CastState.paused;
      Duration time(String key) => Duration(milliseconds: (((s[key] as num?) ?? 0) * 1000).round());
      return CastStatus(state: state, position: time('position'), duration: time('duration'));
    } on CastException {
      return null;
    }
  }

  @override
  Future<void> stop() => close();

  /// Ends the session; the device stops once its connection is gone.
  @override
  Future<void> close() async {
    final session = _session;
    _session = null;
    if (session != null) await airPlayAsk({'op': 'stop', 'session': session});
  }
}

/// Searches the LAN for AirPlay receivers that play video and AirPlay 2
/// speakers. A speaker found only as `_raop._tcp` comes at the end, if no
/// `_airplay._tcp` answer named it.
Stream<CastDevice> discoverAirPlay(
    {Duration timeout = const Duration(seconds: 6), AirPlayPairings? pairings}) {
  final controller = StreamController<CastDevice>();
  final subscriptions = <StreamSubscription<MdnsService>>[];
  final seen = <String>{};
  final raop = <String, AirPlayDevice>{};
  controller.onListen = () {
    var open = 2;
    void done() {
      if (--open > 0) return;
      for (final d in raop.values) {
        if (!seen.contains(d.id)) controller.add(d);
      }
      unawaited(controller.close());
    }

    subscriptions
      ..add(discoverMdns(service: airPlayService, timeout: timeout).listen((s) {
        final d = AirPlayDevice.fromService(s, pairings);
        if (d != null && seen.add(d.id)) controller.add(d);
      }, onError: (_) {}, onDone: done))
      ..add(discoverMdns(service: raopService, timeout: timeout).listen((s) {
        final d = AirPlayDevice.fromRaop(s, pairings);
        if (d != null) raop[d.id] = d;
      }, onError: (_) {}, onDone: done));
  };
  controller.onCancel = () async {
    for (final s in subscriptions) {
      await s.cancel();
    }
  };
  return controller.stream;
}
