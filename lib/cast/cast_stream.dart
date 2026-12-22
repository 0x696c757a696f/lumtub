import '../format_policy.dart';
import '../piped_streams.dart';
import '../player_settings.dart';

/// A single progressive address a TV can play without extra headers.
class CastSource {
  const CastSource(this.url, {this.mime = 'video/mp4', this.height = 0});
  final String url;
  final String mime;
  final int height;
}

/// TVs and Chromecasts decode H.264 up to 1080p everywhere; more is a gamble.
const _castMaxHeight = 1080;

bool _isH264(String codec) => codec.startsWith('avc1') || codec.startsWith('h264');

/// The best file of a yt-dlp extraction with picture and sound together and
/// no fragments (format 22 or 18 style): mp4, H.264 first, then the highest
/// picture up to 1080p, skipping codecs [settings] disables. Null when
/// YouTube lists none.
CastSource? castSourceFromYtDlp(Map<String, dynamic> info, {PlayerSettings? settings}) {
  final formats = info['formats'];
  if (formats is! List) return null;
  final candidates = <(int, int, int, String)>[];
  for (final f in formats.whereType<Map<dynamic, dynamic>>()) {
    final url = f['url']?.toString() ?? '';
    final protocol = f['protocol']?.toString() ?? '';
    if (!url.startsWith('http') ||
        !(protocol == 'https' || protocol == 'http') ||
        f['fragments'] != null) {
      continue;
    }
    final video = f['vcodec']?.toString() ?? 'none';
    final audio = f['acodec']?.toString() ?? 'none';
    if (video == 'none' || audio == 'none' || f['ext'] != 'mp4') continue;
    if (settings != null && !FormatPolicy.allowsName(settings, video)) continue;
    final height = f['height'] is num ? (f['height'] as num).toInt() : 0;
    final bitrate = f['tbr'] is num ? (f['tbr'] as num).round() : 0;
    // Higher tuples are better: allowed height, then H.264, then size.
    candidates.add(
        (height <= _castMaxHeight ? 1 : 0, _isH264(video) ? 1 : 0, height * 100000 + bitrate, url));
  }
  if (candidates.isEmpty) return null;
  candidates.sort((a, b) {
    for (final (x, y) in [(b.$1, a.$1), (b.$2, a.$2), (b.$3, a.$3)]) {
      if (x != y) return x.compareTo(y);
    }
    return 0;
  });
  final best = candidates.first;
  return CastSource(best.$4, height: best.$3 ~/ 100000);
}

/// The best muxed mp4 stream of a Piped or Invidious answer, by the same rules.
CastSource? castSourceFromRelay(PipedVideo video, {PlayerSettings? settings}) {
  final muxed = [
    for (final s in video.muxed)
      if (settings == null || FormatPolicy.allowsName(settings, s.codec)) s
  ];
  if (video.live || muxed.isEmpty) return null;
  final sorted = [...muxed]..sort((a, b) {
      int rank(PipedStream s) =>
          (s.height <= _castMaxHeight ? 4000000 : 0) +
          (_isH264(s.codec) ? 2000000 : 0) +
          s.height * 1000 +
          s.bitrate ~/ 1000;
      return rank(b).compareTo(rank(a));
    });
  return CastSource(sorted.first.url, height: sorted.first.height);
}

/// A picture stream and a sound stream the app joins for a TV
/// (crates/lumtub-cast/src/cast.rs): MP4 or WebM files with an index.
class CastSplit {
  const CastSplit(
      {required this.video,
      required this.videoSize,
      required this.audio,
      required this.audioSize,
      required this.height,
      this.fps = 30,
      this.codec = 'h264',
      this.videoFormat = '',
      this.audioFormat = ''});
  final String video;
  final int videoSize;
  final String audio;
  final int audioSize;
  final int height;
  final int fps;

  /// h264, vp9 or av1.
  final String codec;

  /// yt-dlp's format ids of the two streams, to find them again in a newer
  /// extraction.
  final String videoFormat;
  final String audioFormat;

  /// When YouTube stops accepting the addresses, from their `expire`.
  DateTime? get expires {
    final seconds = int.tryParse(Uri.tryParse(video)?.queryParameters['expire'] ?? '');
    return seconds == null ? null : DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  }

  /// The same two streams in a newer yt-dlp extraction [info], with fresh
  /// addresses; null when it lacks either.
  CastSplit? renewedFrom(Map<String, dynamic> info) {
    final formats = info['formats'];
    if (formats is! List) return null;
    String? url(String id) => formats
        .whereType<Map<dynamic, dynamic>>()
        .where((f) => f['format_id']?.toString() == id && f['url'] is String)
        .map((f) => f['url'] as String)
        .firstOrNull;
    final (v, a) = (url(videoFormat), url(audioFormat));
    if (v == null || a == null) return null;
    return CastSplit(
        video: v,
        videoSize: videoSize,
        audio: a,
        audioSize: audioSize,
        height: height,
        fps: fps,
        codec: codec,
        videoFormat: videoFormat,
        audioFormat: audioFormat);
  }

  /// Whether the picture fits an MPEG transport stream, which DLNA
  /// renderers take most reliably.
  bool get fitsTransportStream => codec == 'h264';
}

int _sizeOf(Map<dynamic, dynamic> f) {
  if (f['filesize'] is num) return (f['filesize'] as num).toInt();
  final clen = Uri.tryParse(f['url']?.toString() ?? '')?.queryParameters['clen'];
  return int.tryParse(clen ?? '') ?? 0;
}

/// The picture codec of a yt-dlp format a TV may be sent, or null.
String? _castCodec(Map<dynamic, dynamic> f) {
  final v = f['vcodec']?.toString() ?? 'none';
  final ext = f['ext']?.toString();
  if (_isH264(v) && ext == 'mp4') return 'h264';
  if ((v.startsWith('vp09') || v == 'vp9') && ext == 'webm') return 'vp9';
  if (v.startsWith('av01') && ext == 'mp4') return 'av1';
  return null;
}

/// The best picture up to [maxHeight] and the main AAC sound of a yt-dlp
/// extraction, as plain https files of known size. Up to 1080p only H.264
/// is taken, which nearly every TV decodes; above it VP9 or AV1 too (H.264
/// first, then VP9, at the same height and frame rate). Null when YouTube
/// lists no such pair.
CastSplit? castSplitFromYtDlp(Map<String, dynamic> info, {int maxHeight = _castMaxHeight}) {
  final formats = info['formats'];
  if (formats is! List) return null;
  const codecRank = {'h264': 2, 'vp9': 1, 'av1': 0};
  Map<dynamic, dynamic>? video;
  (int, int, int, int)? best;
  Map<dynamic, dynamic>? audio;
  (int, int, int, int)? bestAudio;
  for (final f in formats.whereType<Map<dynamic, dynamic>>()) {
    if (!_isPlain(f) || _sizeOf(f) <= 0) continue;
    final v = f['vcodec']?.toString() ?? 'none';
    final a = f['acodec']?.toString() ?? 'none';
    if (a == 'none' && v != 'none') {
      final codec = _castCodec(f);
      if (codec == null || (maxHeight <= _castMaxHeight && codec != 'h264')) continue;
      final height = f['height'] is num ? (f['height'] as num).toInt() : 0;
      final fps = f['fps'] is num ? (f['fps'] as num).round() : 30;
      if (height <= 0 || height > maxHeight) continue;
      final rank =
          (height, fps, codecRank[codec]!, f['tbr'] is num ? (f['tbr'] as num).round() : 0);
      if (best == null || _beats(rank, best)) (video, best) = (f, rank);
    } else if (_isCastAudio(f)) {
      final rank = _audioRank(f);
      if (bestAudio == null || _beats(rank, bestAudio)) (audio, bestAudio) = (f, rank);
    }
  }
  if (video == null || audio == null) return null;
  return CastSplit(
    video: video['url'] as String,
    videoSize: _sizeOf(video),
    audio: audio['url'] as String,
    audioSize: _sizeOf(audio),
    height: (video['height'] as num).toInt(),
    fps: best!.$2,
    codec: _castCodec(video)!,
    videoFormat: video['format_id']?.toString() ?? '',
    audioFormat: audio['format_id']?.toString() ?? '',
  );
}

/// Whether a yt-dlp format is a main AAC sound-only file: not a
/// dynamic-range-compressed copy.
bool _isCastAudio(Map<dynamic, dynamic> f) {
  final v = f['vcodec']?.toString() ?? 'none';
  final a = f['acodec']?.toString() ?? 'none';
  if (v != 'none' || !a.startsWith('mp4a') || !(f['ext'] == 'm4a' || f['ext'] == 'mp4')) {
    return false;
  }
  final note = '${f['format_note'] ?? ''} ${f['format_id'] ?? ''}'.toLowerCase();
  return !note.contains('drc');
}

/// The original or default track first, then about 128 kbit/s AAC LC.
(int, int, int, int) _audioRank(Map<dynamic, dynamic> f) {
  final language = f['language_preference'] is num ? (f['language_preference'] as num).toInt() : 0;
  final abr = f['abr'] is num ? (f['abr'] as num).round() : 0;
  return (language, abr <= 160 ? 1 : 0, abr, 0);
}

/// The sound of a video alone, for a speaker: the best AAC file (itag 140
/// and its kind) of a yt-dlp extraction, as a plain https file of known
/// size that the core serves as `audio/mp4`.
class CastSound {
  const CastSound({required this.url, required this.size, this.format = ''});
  final String url;
  final int size;

  /// yt-dlp's format id, to find the same stream in a newer extraction.
  final String format;

  /// When YouTube stops accepting the address, from its `expire`.
  DateTime? get expires {
    final seconds = int.tryParse(Uri.tryParse(url)?.queryParameters['expire'] ?? '');
    return seconds == null ? null : DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  }

  /// The same stream in a newer extraction [info], with a fresh address.
  CastSound? renewedFrom(Map<String, dynamic> info) {
    final fresh = castSoundFromYtDlp(info, format: format);
    return fresh == null ? null : CastSound(url: fresh.url, size: size, format: format);
  }
}

/// The best [CastSound] of a yt-dlp extraction, or with [format] the one of
/// that id; null when YouTube lists none.
CastSound? castSoundFromYtDlp(Map<String, dynamic> info, {String? format}) {
  final formats = info['formats'];
  if (formats is! List) return null;
  Map<dynamic, dynamic>? best;
  (int, int, int, int)? bestRank;
  for (final f in formats.whereType<Map<dynamic, dynamic>>()) {
    if (!_isCastAudio(f) || !_isPlain(f) || _sizeOf(f) <= 0) continue;
    if (format != null && f['format_id']?.toString() != format) continue;
    final rank = _audioRank(f);
    if (bestRank == null || _beats(rank, bestRank)) (best, bestRank) = (f, rank);
  }
  if (best == null) return null;
  return CastSound(
      url: best['url'] as String, size: _sizeOf(best), format: best['format_id']?.toString() ?? '');
}

bool _isPlain(Map<dynamic, dynamic> f) =>
    (f['url']?.toString() ?? '').startsWith('https://') &&
    f['protocol'] == 'https' &&
    f['fragments'] == null &&
    f['has_drm'] != true;

bool _beats((int, int, int, int) a, (int, int, int, int) b) => a.$1 != b.$1
    ? a.$1 > b.$1
    : a.$2 != b.$2
        ? a.$2 > b.$2
        : a.$3 != b.$3
            ? a.$3 > b.$3
            : a.$4 > b.$4;
