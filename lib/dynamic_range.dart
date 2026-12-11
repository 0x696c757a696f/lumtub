import 'format_policy.dart';
import 'l10n/l10n.dart';
import 'player_settings.dart';
import 'video_codec.dart';

/// How the playing picture's range reaches the screen, as the decoding
/// status shows it: what the video is, what the screen can show, the way
/// the picture takes, and what is seen. "Shown as HDR" is said only when
/// the system confirms it, never from the video or the screen alone.
class DynamicRange {
  const DynamicRange({
    this.transfer = '',
    this.primaries = '',
    this.screen,
    this.path = DynamicRangePath.none,
    this.output = DynamicRangeOutput.unknown,
  });

  /// mpv's `video-params/gamma`: pq, hlg, bt.1886, srgb, ...; empty before
  /// a picture.
  final String transfer;

  /// mpv's `video-params/primaries`: bt.2020, bt.709, ...
  final String primaries;

  /// The HDR kinds the screen shows ('pq', 'hlg'); null where the system
  /// does not say.
  final List<String>? screen;

  final DynamicRangePath path;
  final DynamicRangeOutput output;

  bool get hdr => isHdrTransfer(transfer);

  static bool isHdrTransfer(String transfer) => transfer == 'pq' || transfer == 'hlg';

  String get videoLabel {
    if (transfer.isEmpty) return tr('Not verified yet');
    final kind = switch (transfer) {
      'pq' => 'HDR10 (PQ)',
      'hlg' => 'HLG',
      _ => tr('Standard range'),
    };
    return primaries.isEmpty ? kind : '$kind · ${primaries.toUpperCase()}';
  }

  String get screenLabel {
    final kinds = screen;
    if (kinds == null) return tr('Not reported by the system');
    if (kinds.isEmpty) return tr('Standard range');
    return [
      for (final kind in kinds) kind == 'pq' ? 'HDR10' : 'HLG',
    ].join(', ');
  }

  String get pathLabel => switch (path) {
        DynamicRangePath.none => tr('Not verified yet'),
        DynamicRangePath.standard => tr('Standard range picture'),
        DynamicRangePath.toneMapped => tr('mpv maps HDR to standard range'),
        DynamicRangePath.direct => tr('MediaCodec straight to the screen'),
        DynamicRangePath.systemLayer => tr('System video layer'),
        DynamicRangePath.subsurface => tr('10-bit Wayland surface'),
        DynamicRangePath.underWindow => tr('HDR10 layer under the window'),
      };

  String get outputLabel => switch (output) {
        DynamicRangeOutput.sdr => tr('Standard range'),
        DynamicRangeOutput.nativeHdr => 'HDR',
        DynamicRangeOutput.hdrToSdr => tr('HDR mapped to standard range'),
        DynamicRangeOutput.unknown => tr('Not confirmed'),
      };

  DynamicRange copyWith({
    String? transfer,
    String? primaries,
    List<String>? screen,
    DynamicRangePath? path,
    DynamicRangeOutput? output,
  }) =>
      DynamicRange(
        transfer: transfer ?? this.transfer,
        primaries: primaries ?? this.primaries,
        screen: screen ?? this.screen,
        path: path ?? this.path,
        output: output ?? this.output,
      );
}

enum DynamicRangePath { none, standard, toneMapped, direct, systemLayer, subsurface, underWindow }

enum DynamicRangeOutput { sdr, nativeHdr, hdrToSdr, unknown }

/// One line for the log on which range of [id] plays and why: the picture
/// yt-dlp's answer [info] picked, the HDR versions YouTube offered, and
/// whether the settings and the screen asked for HDR, and the height cap
/// [cap] the streams were picked under (0 for none). English, as the log.
String rangeChoice(String id, Map<String, dynamic> info, PlayerSettings settings, {int cap = 0}) {
  bool hdr(Object? f) => f is Map && f['dynamic_range'] is String && f['dynamic_range'] != 'SDR';
  bool picture(Object? f) => f is Map && f['vcodec'] is String && f['vcodec'] != 'none';
  String named(Map<Object?, Object?> f) =>
      '${f['format_id']} ${f['height'] ?? '?'}p ${f['vcodec']} ${f['dynamic_range'] ?? 'range unknown'}';
  final picked = [
    ...(info['requested_formats'] as List? ?? [info]).where(picture).cast<Map<Object?, Object?>>(),
  ];
  final offered = [
    ...(info['formats'] as List? ?? const [])
        .where((f) => picture(f) && hdr(f))
        .cast<Map<Object?, Object?>>(),
  ];
  final hardware = [
    for (final codec in [VideoCodec.vp9, VideoCodec.av1])
      if (FormatPolicy.hardware(settings, codec)) codec.name,
  ];
  return 'Range of $id: picked ${picked.isEmpty ? 'no picture' : named(picked.first)}; '
      '${offered.isEmpty ? 'no HDR version offered' : '${offered.length} HDR versions offered '
          '(${offered.take(4).map(named).join(', ')})'}; '
      'setting ${settings.hdr.name}, strategy ${settings.strategyNow.name}, '
      'screen ${FormatPolicy.nativeHdr ? 'shows HDR' : 'standard range'}, '
      'hardware ${hardware.isEmpty ? 'none' : hardware.join('+')}, '
      'height cap ${cap > 0 ? '${cap}p' : 'none'}'
      '${settings.maxHeight > 0 ? ' (chosen)' : cap > 0 ? ' (screen and decoder)' : ''}';
}
