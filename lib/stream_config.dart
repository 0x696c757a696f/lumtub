import 'dart:async';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'native_core.dart';

/// What Lumtub asks YouTube as (the quick start's client, the clients
/// yt-dlp asks first), kept in a signed `streams.json` on the repository's
/// `streams` release so a change on YouTube's side is followed without an
/// app release. CI writes the file from yt-dlp's own client table and
/// checks it plays before signing it (streams.yml); lumtub_core checks the
/// signature and uses a newer file at once, for the next request.
class StreamConfig {
  StreamConfig({required http.Client client, required Directory data})
      : _client = client,
        _data = data;

  final http.Client _client;
  final Directory _data;
  Timer? _timer;
  Future<bool>? _checking;
  DateTime? _checkedAt;

  /// yt-dlp's `player_client` value asked first while nothing failed.
  static String ytDlpClients = 'visionos';

  static const _base = 'https://github.com/0x696c757a696f/lumtub/releases/download/streams';

  /// How often the file is looked for in the background.
  static const every = Duration(hours: 12);

  /// How soon after one look a failed video may ask for another.
  static const soonest = Duration(hours: 1);

  /// Uses the file kept from an earlier run when it is newer than the
  /// values built in. A few milliseconds: called before the first video.
  void load() {
    final core = NativeCore.instance;
    if (core == null || !core.hasStreamConfig) return;
    _read(core.streamsLoad(_data.path));
  }

  static void _read(Map<String, dynamic> answer) {
    if (answer['ytDlpClients'] case final String clients when clients.isNotEmpty) {
      ytDlpClients = clients;
    }
  }

  /// Looks now, then every [every].
  void start() {
    _timer?.cancel();
    unawaited(check());
    _timer = Timer.periodic(every, (_) => unawaited(check()));
  }

  void stop() => _timer?.cancel();

  /// Looks for a newer file after a video failed in a way one may fix, at
  /// most once in [soonest]; true when newer values are in use.
  Future<bool> refresh() {
    final last = _checkedAt;
    if (last != null && DateTime.now().difference(last) < soonest) {
      return _checking ?? Future.value(false);
    }
    return check();
  }

  /// Fetches the published file and hands it to the core; true when it
  /// was newer than the values in use.
  Future<bool> check() => _checking ??= _check().whenComplete(() => _checking = null);

  Future<bool> _check() async {
    final core = NativeCore.instance;
    if (core == null || !core.hasStreamConfig) return false;
    _checkedAt = DateTime.now();
    final headers = {'User-Agent': 'Lumtub/$appVersion'};
    final folder = Directory('${_data.path}${Platform.pathSeparator}temp');
    final file = File('${folder.path}${Platform.pathSeparator}streams.json');
    final signature = File('${file.path}.sig');
    try {
      final (json, sig) = await (
        _client.get(Uri.parse('$_base/streams.json'), headers: headers),
        _client.get(Uri.parse('$_base/streams.json.sig2'), headers: headers),
      ).wait.timeout(const Duration(seconds: 30));
      // Not published yet: the values built in stay.
      if (json.statusCode == 404) return false;
      for (final (name, answer, most) in [
        ('streams.json', json, 16 << 10),
        ('streams.json.sig2', sig, 64 << 10),
      ]) {
        if (answer.statusCode != 200) throw HttpException('HTTP ${answer.statusCode} for $name');
        if (answer.bodyBytes.length > most) throw HttpException('$name is too large');
      }
      await folder.create(recursive: true);
      await (file.writeAsBytes(json.bodyBytes), signature.writeAsBytes(sig.bodyBytes)).wait;
      final answer =
          core.streamsTake(file: file.path, signature: signature.path, folder: _data.path);
      if (answer['error'] case final String error) throw FormatException(error);
      if (answer['newer'] != true) return false;
      _read(core.streamsLoad(''));
      logInfo('Stream settings version ${answer['version']} in use from now on');
      return true;
    } catch (e) {
      logWarn('Could not update the stream settings: $e');
      return false;
    } finally {
      for (final f in [file, signature]) {
        try {
          if (await f.exists()) await f.delete();
        } catch (e) {
          logDebug(() => 'Could not delete a stream settings file: $e');
        }
      }
    }
  }
}
