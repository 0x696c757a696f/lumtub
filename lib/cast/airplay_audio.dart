import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';

import 'package:ffi/ffi.dart';

import '../native_core.dart';
import 'airplay.dart';
import 'cast_device.dart';

/// One call to lumtub_core's AirPlay audio sender
/// (native/lumtub_core/src/airplay/audio.rs), on another isolate since
/// starting, seeking and stopping wait for the speakers. [op] is start,
/// seek, pause, resume, volume, stop or status.
Future<Map<String, dynamic>> airPlayAudioAsk(String op,
    {int session = 0, Map<String, Object?> ask = const {}}) async {
  final text = jsonEncode(ask);
  final answer = jsonDecode(await Isolate.run(() => _audioCall(op, session, text)));
  if (answer is! Map<String, dynamic>) throw const CastException('no answer');
  if (answer['error'] case final String error) throw CastException(error);
  return answer;
}

String _audioCall(String op, int session, String text) {
  final core = NativeCore.instance;
  if (core == null) return '{"error":"no lumtub_core"}';
  final lib = core.library;
  String steer(String name) {
    final call = lib.lookupFunction<Bool Function(Uint64), bool Function(int)>(name);
    return call(session) ? '{}' : '{"error":"no such session"}';
  }

  switch (op) {
    case 'start':
      final call = lib.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_airplay_audio_start');
      return core.take(core.withText(text, call)) ?? '{"error":"no answer"}';
    case 'seek':
      final call = lib.lookupFunction<Pointer<Utf8> Function(Uint64, Pointer<Uint8>, Size),
          Pointer<Utf8> Function(int, Pointer<Uint8>, int)>('lumtub_airplay_audio_seek');
      return core.take(core.withText(text, (p, n) => call(session, p, n))) ??
          '{"error":"no answer"}';
    case 'volume':
      final call = lib.lookupFunction<Bool Function(Uint64, Pointer<Uint8>, Size),
          bool Function(int, Pointer<Uint8>, int)>('lumtub_airplay_audio_volume');
      return core.withText(text, (p, n) => call(session, p, n))
          ? '{}'
          : '{"error":"no such session"}';
    case 'pause':
      return steer('lumtub_airplay_audio_pause');
    case 'resume':
      return steer('lumtub_airplay_audio_resume');
    case 'stop':
      lib.lookupFunction<Void Function(Uint64), void Function(int)>('lumtub_airplay_audio_stop')(
          session);
      return '{}';
    case 'status':
      final call = lib.lookupFunction<Pointer<Utf8> Function(Uint64), Pointer<Utf8> Function(int)>(
          'lumtub_airplay_audio_status');
      return core.take(call(session)) ?? '{"error":"no answer"}';
  }
  return '{"error":"unknown request"}';
}

/// How lumtub_core is told of one speaker. Its feature bits let the core
/// choose its stream: buffered audio with PTP timing for receivers that
/// announce both (HomePod, Apple TV, recent AirPlay 2 receivers), realtime
/// audio with NTP timing for the others.
Map<String, Object?> airPlayReceiverAsk(AirPlayDevice s,
        {String? credentials, double volume = 1.0}) =>
    {
      'id': s.id,
      'name': s.name,
      'address': s.host.contains(':') ? '[${s.host}]:${s.port}' : '${s.host}:${s.port}',
      if (credentials != null) 'credentials': credentials,
      'volume': volume,
      'features': s.features,
    };

/// The state lumtub_core reports for a group of speakers.
CastState airPlayAudioState(Map<String, dynamic> status) => status['error'] != null
    ? CastState.stopped
    : switch (status['state']) {
        'playing' => CastState.playing,
        'paused' => CastState.paused,
        'ended' => CastState.stopped,
        _ => CastState.loading,
      };

/// One or more AirPlay 2 speakers playing the sound of the video together
/// (multi-room): lumtub_core decodes the sound and sends it to every one
/// of them in step. Each has its own volume, and [setVolume] without a
/// speaker sets them all at once.
class AirPlaySpeakers implements CastDevice {
  AirPlaySpeakers(this.speakers, {this.pairings}) : assert(speakers.isNotEmpty);

  final List<AirPlayDevice> speakers;
  final AirPlayPairings? pairings;
  int? _session;
  String? _url;

  /// Each speaker's volume, 0 to 1, by id, and the volume of all of them.
  final volumes = <String, double>{};
  double master = 1.0;

  /// The speakers that could not play, with why, by name.
  Map<String, String> failed = {};

  @override
  String get id => 'airplay-speakers:${speakers.map((s) => s.id).join(',')}';
  @override
  String get name => speakers.map((s) => s.name).join(', ');
  @override
  CastProtocol get protocol => CastProtocol.airplay;
  @override
  String get host => speakers.first.host;
  @override
  int get port => speakers.first.port;
  @override
  bool get audioOnly => true;

  @override
  Future<void> load(CastMedia media) async {
    final session = _session;
    if (session != null) {
      // A new address for the same speakers, as after a seek.
      await airPlayAudioAsk('seek',
          session: session, ask: {'url': media.url, 'skipMs': media.start.inMilliseconds});
      _url = media.url;
      return;
    }
    final receivers = <Map<String, Object?>>[];
    for (final s in speakers) {
      final credentials = await pairings?.of(s.id);
      if (credentials == null && s.needsPin) throw AirPlayPinNeeded(s);
      receivers.add(airPlayReceiverAsk(s, credentials: credentials, volume: volumes[s.id] ?? 1.0));
    }
    final length = media.duration == null ? null : media.duration! - media.offset;
    final Map<String, dynamic> answer;
    try {
      answer = await airPlayAudioAsk('start', ask: {
        'receivers': receivers,
        'url': media.url,
        'skipMs': media.start.inMilliseconds,
        'title': media.title,
        'artist': media.artist ?? '',
        if (length != null && length > Duration.zero) 'durationMs': length.inMilliseconds,
        'master': master,
      });
    } on CastException catch (e) {
      // With one speaker its own reason comes back: a PIN it wants, or keys
      // it no longer takes.
      if (speakers.length == 1 && RegExp('pair again|needs a PIN|wrong PIN').hasMatch(e.message)) {
        await pairings?.forget(speakers.first.id);
        throw AirPlayPinNeeded(speakers.first);
      }
      rethrow;
    }
    _session = answer['session'] as int;
    _url = media.url;
    failed = {
      for (final f in (answer['failed'] as List? ?? const []).cast<Map<String, dynamic>>())
        speakers.firstWhere((s) => s.id == f['id'], orElse: () => speakers.first).name:
            '${f['error']}'
    };
  }

  Future<void> _steer(String op, [Map<String, Object?> ask = const {}]) async {
    final session = _session;
    if (session == null) throw const CastException('not playing');
    await airPlayAudioAsk(op, session: session, ask: ask);
  }

  @override
  Future<void> play() => _steer('resume');
  @override
  Future<void> pause() => _steer('pause');

  /// Plays the same address again from [position]; the app's cast streams
  /// seek by a new address instead ([CastMedia.restart]).
  @override
  Future<void> seek(Duration position) async {
    final url = _url;
    if (url == null) throw const CastException('not playing');
    await _steer('seek', {'url': url, 'skipMs': position.inMilliseconds});
  }

  /// Sets the volume of [speaker], or of all of them with none.
  Future<void> setVolume(double level, {String? speaker}) async {
    if (speaker == null) {
      master = level;
    } else {
      volumes[speaker] = level;
    }
    if (_session == null) return;
    await _steer('volume', {'receiver': speaker, 'volume': level});
  }

  @override
  Future<CastStatus?> status() async {
    final session = _session;
    if (session == null) return null;
    try {
      final s = await airPlayAudioAsk('status', session: session);
      return CastStatus(
          state: airPlayAudioState(s),
          position: Duration(milliseconds: (((s['position'] as num?) ?? 0) * 1000).round()));
    } on CastException catch (e) {
      // Every speaker stopped, or the sound could not be read.
      if (e.message != 'no such session') {
        return const CastStatus(state: CastState.stopped);
      }
      return null;
    }
  }

  @override
  Future<void> stop() => close();

  /// Ends every speaker's session: nothing plays without the app sending.
  @override
  Future<void> close() async {
    final session = _session;
    _session = null;
    if (session != null) await airPlayAudioAsk('stop', session: session);
  }
}
