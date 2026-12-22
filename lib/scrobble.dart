import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show visibleForTesting;
import 'package:http/http.dart' as http;

import 'app_directories.dart';
import 'app_log.dart';
import 'models.dart';
import 'native_core.dart';
import 'secure_store.dart';

/// A song as ListenBrainz is told about it.
class ScrobbleTrack {
  const ScrobbleTrack(
      {required this.artist, required this.title, required this.videoId, this.album, this.length});
  final String artist;
  final String title;
  final String? album;
  final String videoId;
  final Duration? length;

  @override
  bool operator ==(Object other) =>
      other is ScrobbleTrack &&
      other.artist == artist &&
      other.title == title &&
      other.album == album &&
      other.videoId == videoId;

  @override
  int get hashCode => Object.hash(artist, title, album, videoId);

  @override
  String toString() => '$artist – $title';
}

/// The song [item] is, or null when it is not clearly one. Only videos that
/// say plainly that they are a song count: YouTube Music's song tags, an
/// auto-generated "Artist - Topic" upload, or a video in YouTube's Music
/// category whose title names the artist or calls itself an official
/// video. Talks, covers explained, mixes and anything live are left out.
/// The native core reads the facts (crates/lumtub-player/src/scrobble.rs);
/// without it nothing is a song.
ScrobbleTrack? scrobbleTrackOf(VideoItem item, VideoDetails? details, {Duration? length}) {
  final seconds = length?.inSeconds ?? item.duration;
  final music = details?.music ?? const MusicTags();
  final answer = _ask({
    'ask': 'song',
    'video': {
      'live': item.isLive || item.isUpcoming || item.isShortListing,
      'seconds': seconds,
      'title': details?.title.isNotEmpty ?? false ? details!.title : item.title,
      'channel': details?.channel.isNotEmpty ?? false ? details!.channel : item.channel,
      'description': details?.description ?? item.description ?? '',
      'track': music.track,
      'artists': music.artists,
      'album': music.album,
      'inMusicCategory': music.inMusicCategory,
    },
  });
  if (answer?['song'] case {'artist': final String artist, 'title': final String title}
      when seconds != null) {
    return ScrobbleTrack(
        artist: artist,
        title: title,
        album: (answer!['song'] as Map)['album'] as String?,
        videoId: item.id,
        length: Duration(seconds: seconds));
  }
  return null;
}

/// [title] without the "(Official Video)", "[Lyrics]", "| 4K" and the like
/// that say what the upload is rather than what the song is called. A
/// "(Live)" or "(feat. …)" is part of the song and stays.
String cleanSongTitle(String title) =>
    _ask({'ask': 'clean', 'title': title})?['title'] as String? ?? title;

/// When a song has been listened to long enough to count: half its length
/// or four minutes, whichever comes first, as ListenBrainz and Last.fm ask.
Duration scrobbleThreshold(Duration length) {
  final ms = _ask({'ask': 'threshold', 'length': length.inMilliseconds})?['threshold'];
  return ms is int ? Duration(milliseconds: ms) : const Duration(minutes: 4);
}

Map<String, dynamic>? _ask(Map<String, Object?> request) {
  final answer = NativeCore.instance?.scrobble(request);
  return answer == null || answer.isEmpty ? null : answer;
}

class ScrobbleException implements Exception {
  const ScrobbleException(this.message, {this.badToken = false, this.retry = false});
  final String message;

  /// The token was refused: nothing more is sent until it is replaced.
  final bool badToken;

  /// Worth sending again later: no network, a busy server.
  final bool retry;

  @override
  String toString() => message;
}

/// The ListenBrainz API (listenbrainz.org, or a server of its kind).
class ListenBrainzApi {
  ListenBrainzApi(this._client, {this.host = 'api.listenbrainz.org', this.version = ''});
  final http.Client _client;
  final String host;
  final String version;

  Map<String, String> _headers(String token) => {
        'Authorization': 'Token ${token.trim()}',
        'Content-Type': 'application/json',
        'User-Agent': 'Lumtub/$version',
      };

  /// The user name the token belongs to.
  Future<String> validate(String token) async {
    final http.Response response;
    try {
      response = await _client
          .get(Uri.https(host, '/1/validate-token'), headers: _headers(token))
          .timeout(const Duration(seconds: 15));
    } catch (e) {
      throw ScrobbleException('$e', retry: true);
    }
    final data = _json(response.body);
    if (response.statusCode == 200 && data['valid'] == true && data['user_name'] is String) {
      return data['user_name'] as String;
    }
    if (response.statusCode == 200 || response.statusCode == 401) {
      throw const ScrobbleException('The token was not accepted', badToken: true);
    }
    throw ScrobbleException('ListenBrainz HTTP ${response.statusCode}',
        retry: response.statusCode == 429 || response.statusCode >= 500);
  }

  /// Sends [listens] as [type]: playing_now, single or import.
  Future<void> submit(String token, String type, List<Map<String, dynamic>> listens) async {
    final http.Response response;
    try {
      response = await _client
          .post(Uri.https(host, '/1/submit-listens'),
              headers: _headers(token), body: jsonEncode({'listen_type': type, 'payload': listens}))
          .timeout(const Duration(seconds: 20));
    } catch (e) {
      throw ScrobbleException('$e', retry: true);
    }
    if (response.statusCode == 200) return;
    final reason = _json(response.body)['error'];
    final message =
        'ListenBrainz HTTP ${response.statusCode}${reason is String ? ': $reason' : ''}';
    if (response.statusCode == 401) throw ScrobbleException(message, badToken: true);
    throw ScrobbleException(message,
        retry: response.statusCode == 429 || response.statusCode >= 500);
  }

  static Map<String, dynamic> _json(String body) {
    try {
      final data = jsonDecode(body);
      return data is Map<String, dynamic> ? data : const {};
    } catch (_) {
      return const {};
    }
  }

  /// One listen of [track], begun at [at]; without [at] it is what is playing now.
  static Map<String, dynamic> listen(ScrobbleTrack track, {DateTime? at, String version = ''}) => {
        if (at != null) 'listened_at': at.millisecondsSinceEpoch ~/ 1000,
        'track_metadata': {
          'artist_name': track.artist,
          'track_name': track.title,
          if (track.album != null) 'release_name': track.album,
          'additional_info': {
            'media_player': 'Lumtub',
            if (version.isNotEmpty) 'media_player_version': version,
            'submission_client': 'Lumtub',
            if (version.isNotEmpty) 'submission_client_version': version,
            'music_service': 'youtube.com',
            'music_service_name': 'YouTube',
            'origin_url': 'https://www.youtube.com/watch?v=${track.videoId}',
            if (track.length != null) 'duration_ms': track.length!.inMilliseconds,
          },
        },
      };
}

/// 听歌记录: tells the user's ListenBrainz account which songs were
/// listened to. Off until a token is given; the token is kept sealed like
/// the sign-ins. It can be paused without forgetting the token. Listens
/// that could not be sent wait in a file and go with the next one that can.
class Scrobbler {
  Scrobbler(http.Client client,
      {this.version = '',
      DateTime Function()? clock,
      Future<void> Function(File)? deleteFile,
      this.saveRetryDelays = _saveRetryDelays})
      : _api = ListenBrainzApi(client, version: version),
        _clock = clock ?? DateTime.now,
        _deleteFile = deleteFile ?? _delete;
  final ListenBrainzApi _api;
  final String version;
  final DateTime Function() _clock;
  final Future<void> Function(File) _deleteFile;

  /// The waits between tries when the queue file cannot be replaced or
  /// deleted. On Windows a virus scanner or the search indexer often opens
  /// a file just written for a moment, and a delete in that moment fails.
  final List<Duration> saveRetryDelays;
  static const _saveRetryDelays = [
    Duration(milliseconds: 50),
    Duration(milliseconds: 150),
    Duration(milliseconds: 400),
    Duration(seconds: 1),
  ];

  static Future<void> _delete(File file) async {
    if (await file.exists()) await file.delete();
  }

  SecureJsonFile? accountFile;
  File? queueFile;

  String? _token;
  String? user;

  /// Turned off by the user while the token is kept: nothing is counted,
  /// sent or written until it is turned back on.
  bool paused = false;

  /// Set when ListenBrainz refused the token after it was saved.
  bool tokenRefused = false;
  final _queue = <Map<String, dynamic>>[];
  static const _queueLimit = 1000;
  bool _sending = false;

  bool get connected => _token != null;

  /// Whether songs played now are counted and sent.
  bool get active => connected && !paused && !tokenRefused;
  int get waiting => _queue.length;

  Future<void> load() async {
    _queue.clear();
    final saved = await accountFile?.read();
    if (saved?['listenBrainzToken'] case final String token when token.isNotEmpty) {
      _token = token;
      user = saved?['listenBrainzUser'] as String?;
      paused = saved?['listenBrainzPaused'] == true;
    }
    final file = queueFile;
    if (file == null || !await file.exists()) return;
    try {
      final data = jsonDecode(await file.readAsString());
      if (data is List) _queue.addAll(data.whereType<Map<String, dynamic>>());
    } catch (e) {
      await setBrokenFileAside(file, e);
    }
  }

  /// Checks [token] with ListenBrainz and keeps it. Returns the user name.
  Future<String> connect(String token) async {
    final name = await _api.validate(token);
    _token = token.trim();
    user = name;
    tokenRefused = false;
    paused = false;
    await _saveAccount();
    unawaited(_sendWaiting());
    return name;
  }

  /// Pauses or resumes scrobbling and keeps the choice. Listens already
  /// waiting stay in their file and go once it is on again.
  Future<void> setPaused(bool value) async {
    if (!connected || paused == value) return;
    paused = value;
    if (value) _restart();
    await _saveAccount();
    if (!value) await _sendWaiting();
  }

  Future<void> _saveAccount() async => accountFile?.write({
        'listenBrainzToken': _token,
        'listenBrainzUser': user,
        if (paused) 'listenBrainzPaused': true,
      });

  Future<void> disconnect() async {
    _token = null;
    user = null;
    tokenRefused = false;
    paused = false;
    _queue.clear();
    await accountFile?.delete();
    await _saveQueue();
  }

  // The song being listened to.
  ScrobbleTrack? _track;

  /// [scrobbleThreshold] of the track it was asked for.
  ScrobbleTrack? _thresholdOf;
  Duration? _threshold;
  DateTime? _startedAt;
  Duration _listened = Duration.zero;
  DateTime? _tick;
  Duration _lastPosition = Duration.zero;
  bool _announced = false;
  bool _scrobbled = false;
  String? _videoId;

  /// A new video started: what was counted for the last one is dropped.
  void begin(String videoId) {
    _videoId = videoId;
    _track = null;
    _restart();
  }

  void _restart() {
    _startedAt = null;
    _listened = Duration.zero;
    _tick = null;
    _lastPosition = Duration.zero;
    _announced = false;
    _scrobbled = false;
  }

  /// Follows playback of [item]: called as its position moves. [track] is
  /// what [scrobbleTrackOf] made of it, null when it is not a song.
  void observe(ScrobbleTrack? track, {required Duration position, required bool playing}) {
    if (!active) return;
    if (track == null || track.videoId != _videoId) {
      _tick = null;
      return;
    }
    if (_track != track) _track = track;
    final length = track.length;
    // Looped or played again from the start after nearly finishing: a new listen.
    if (length != null &&
        position < const Duration(seconds: 3) &&
        _lastPosition > length - const Duration(seconds: 10)) {
      _restart();
    }
    _lastPosition = position;
    final now = _clock();
    final last = _tick;
    _tick = playing ? now : null;
    if (!playing) return;
    _startedAt ??= now;
    if (last != null) {
      final gap = now.difference(last);
      // A long gap is a sleep or a stall, not listening.
      if (gap > Duration.zero && gap < const Duration(seconds: 5)) _listened += gap;
    }
    if (!_announced && _listened >= const Duration(seconds: 5)) {
      _announced = true;
      unawaited(_send('playing_now', [ListenBrainzApi.listen(track, version: version)]));
    }
    // Asked once a track, not on every position.
    if (!identical(_thresholdOf, track)) {
      _thresholdOf = track;
      _threshold = length == null ? null : scrobbleThreshold(length);
    }
    final threshold = _threshold;
    if (!_scrobbled && threshold != null && _listened >= threshold) {
      _scrobbled = true;
      logInfo('Scrobbling a song to ListenBrainz');
      final listen = ListenBrainzApi.listen(track, at: _startedAt, version: version);
      unawaited(() async {
        final sent = await _send('single', [listen]);
        if (sent == _Sent.later) {
          _queue.add(listen);
          if (_queue.length > _queueLimit) _queue.removeRange(0, _queue.length - _queueLimit);
          await _saveQueue();
        } else if (sent == _Sent.yes) {
          await _sendWaiting();
        }
      }());
    }
  }

  /// Sends the listens that could not be sent before, oldest first.
  Future<void> _sendWaiting() async {
    if (_unsaved) await _saveQueue();
    if (_queue.isEmpty || _sending || !active) return;
    _sending = true;
    try {
      while (_queue.isNotEmpty) {
        final batch = _queue.take(100).toList();
        final sent = await _send('import', batch);
        if (sent == _Sent.later) return;
        // Refused for what is in it, not for the network: sending it again
        // would be refused again, and hold back the rest.
        if (sent == _Sent.no) logWarn('Dropped ${batch.length} listens ListenBrainz refused');
        // Disconnecting while the batch was out empties the queue.
        if (_queue.length < batch.length) return;
        _queue.removeRange(0, batch.length);
        await _saveQueue();
      }
    } finally {
      _sending = false;
    }
  }

  /// Retries the listens waiting, after the network came back or at start.
  Future<void> retryWaiting() => _sendWaiting();

  /// Whether ListenBrainz took [listens]. A refused token stops sending
  /// and keeps what waits, for when the token is replaced.
  Future<_Sent> _send(String type, List<Map<String, dynamic>> listens) async {
    final token = _token;
    if (token == null || tokenRefused || paused) return _Sent.later;
    try {
      await _api.submit(token, type, listens);
      return _Sent.yes;
    } on ScrobbleException catch (e) {
      if (e.badToken) tokenRefused = true;
      logWarn('ListenBrainz did not take the $type listen: ${e.message}');
      return e.badToken || e.retry ? _Sent.later : _Sent.no;
    }
  }

  Future<void>? _saving;
  bool _saveAgain = false;

  /// Done once no save of the queue runs: a test removes the folder only
  /// then, as Windows keeps a file being written from being deleted.
  @visibleForTesting
  Future<void> get saved => _saving ?? Future<void>.value();

  /// The queue file is behind the queue: its last save failed.
  bool _unsaved = false;

  /// Writes the queue to its file, one save at a time; a save asked for
  /// while one runs is done after it, with the queue as it is then.
  Future<void> _saveQueue() {
    if (_saving case final running?) {
      _saveAgain = true;
      return running;
    }
    return _saving = () async {
      try {
        do {
          _saveAgain = false;
          await _writeQueue();
        } while (_saveAgain);
      } finally {
        _saving = null;
      }
    }();
  }

  /// A file left with listens already sent would send them again at the
  /// next start, so a failed save is tried again, then the file is emptied
  /// in place, and if all of that fails the next save tries once more.
  Future<void> _writeQueue() async {
    final file = queueFile;
    if (file == null) return;
    final text = _queue.isEmpty ? null : jsonEncode(_queue);
    Object? error;
    for (var attempt = 0; attempt <= saveRetryDelays.length; attempt++) {
      if (attempt > 0) await Future<void>.delayed(saveRetryDelays[attempt - 1]);
      try {
        if (text == null) {
          await _deleteFile(file);
        } else {
          await writeFileAtomic(file, text);
        }
        _unsaved = false;
        return;
      } on FileSystemException catch (e) {
        error = e;
      }
    }
    if (text == null) {
      // Writing into the file needs less than deleting or replacing it:
      // a program that opened it to read usually still allows it.
      try {
        await file.writeAsString('[]', flush: true);
        _unsaved = false;
        return;
      } on FileSystemException catch (e) {
        error = e;
      }
    }
    _unsaved = true;
    logWarn('Could not save the listens waiting for ListenBrainz: $error');
  }
}

enum _Sent { yes, later, no }
