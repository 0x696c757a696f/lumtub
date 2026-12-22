import 'dart:convert';

import 'format_policy.dart';
import 'native_core.dart';
import 'player_settings.dart';

/// A live stream's picture above 1080p and its sound. YouTube serves those
/// only as separate streams of numbered fragments (yt-dlp lists them with
/// `formats=incomplete`); lumtub_core's relay joins the fragments into one
/// growing stream each (see `relay_live.rs`).
class LiveSplit {
  const LiveSplit(this.video, this.audio);

  final Map<String, dynamic> video;
  final Map<String, dynamic> audio;

  String get videoUrl => video['url'] as String;
  String get audioUrl => audio['url'] as String;
  int get height => video['height'] as int;

  /// The User-Agent the addresses were issued for.
  String? get userAgent => (video['http_headers'] as Map?)?['User-Agent'] as String?;
  String get label =>
      '${video['format_id']}+${audio['format_id']} (${height}p${video['fps'] ?? ''} ${video['vcodec']})';

  /// The tallest picture above [above] (1080p, or 0) within [settings]'
  /// cap in a codec they allow, with the AAC sound (140) or else the best
  /// other; null when [info] has none or the cap is [above] or lower.
  static LiveSplit? pick(Map<String, dynamic> info, PlayerSettings settings, {int above = 1080}) {
    assert(above == 1080 || above == 0, 'the core answers for 1080 and 0');
    final picks = _picks(info, settings);
    final formats = info['formats'];
    if (picks[above == 0 ? 'splitAny' : 'split'] case [final int video, final int audio]
        when formats is List) {
      return LiveSplit(
          formats[video] as Map<String, dynamic>, formats[audio] as Map<String, dynamic>);
    }
    return null;
  }

  /// The best live HLS stream in [info] with picture and sound together,
  /// within [settings]' height cap and in a codec they allow: the address a
  /// phone hands libmpv, which cannot start yt-dlp there to find it. Null
  /// when [info] lists none.
  static Map<String, dynamic>? hls(Map<String, dynamic> info, PlayerSettings settings) {
    final hls = _picks(info, settings)['hls'];
    if (hls is! Map) return null;
    if (hls['format'] case final int at) {
      return (info['formats'] as List)[at] as Map<String, dynamic>;
    }
    if (hls['info'] == true) return info;
    if (hls['manifest'] case final String manifest) {
      return {'url': manifest, 'http_headers': info['http_headers']};
    }
    return null;
  }

  /// Whether yt-dlp, asked with [FormatPolicy.liveExpression], would join
  /// an HLS picture taller than the one [hls] picks and above 1080p with
  /// its sound.
  static bool tallerSplitHls(Map<String, dynamic> info, PlayerSettings settings) =>
      _picks(info, settings)['taller'] == true;

  /// lumtub_core's picks for [info] (crates/lumtub-player/src/stream_pick.rs),
  /// asked once per info and settings: the formats cross the FFI once.
  static Map<String, dynamic> _picks(Map<String, dynamic> info, PlayerSettings settings) {
    final core = NativeCore.instance;
    if (core == null) return const {};
    final key = FormatPolicy.settingsJson(settings);
    final cache = _cache[info] ??= {};
    return cache[key] ??= core.streamPick(jsonEncode({
      'ask': 'live',
      'info': {
        for (final field in const ['formats', 'url', 'protocol', 'manifest_url', 'height'])
          if (info.containsKey(field)) field: info[field],
      },
      'settings': jsonDecode(key),
    }));
  }

  static final _cache = Expando<Map<String, Map<String, dynamic>>>('live picks');
}
