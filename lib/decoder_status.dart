import 'dart:math';

import 'l10n/l10n.dart';

/// The decoding mode libmpv actually used for one codec.
///
/// Stored as structured JSON so UI wording can change without altering how
/// automatic format selection reads the result.
enum DecoderKind { unverified, software, hardware }

class DecoderStatus {
  const DecoderStatus._(this.kind, [this.hwdec, this.height = 0]);

  const DecoderStatus.unverified() : this._(DecoderKind.unverified);
  const DecoderStatus.software() : this._(DecoderKind.software);
  const DecoderStatus.hardware(String hwdec, {int height = 0})
      : this._(DecoderKind.hardware, hwdec, height);

  /// Reads libmpv's `hwdec-current` property after playback started.
  factory DecoderStatus.fromMpv(String hwdecCurrent) {
    final value = hwdecCurrent.trim();
    if (value.isEmpty || value == 'no' || value == 'none') return const DecoderStatus.software();
    return DecoderStatus.hardware(value);
  }

  final DecoderKind kind;

  /// The libmpv `hwdec-current` value, only set for [DecoderKind.hardware].
  final String? hwdec;

  /// The tallest 16:9 picture the hardware decoder takes, as the start-up
  /// probe measured it; 0 when unknown.
  final int height;

  /// This status with the probe's [height] of [measured] kept, for a
  /// decoder libmpv reports (which says nothing of sizes).
  DecoderStatus keeping(DecoderStatus? measured) =>
      isHardware && height == 0 && (measured?.height ?? 0) > 0
          ? DecoderStatus.hardware(hwdec!, height: measured!.height)
          : this;

  static const codecs = ['h264', 'vp9', 'av1'];

  /// Accepts the structured form and the free-text strings older builds saved.
  static DecoderStatus? fromJson(Object? raw) {
    if (raw is Map) {
      final kind = DecoderKind.values.where((k) => k.name == raw['kind']).firstOrNull;
      final hwdec = raw['hwdec']?.toString();
      final height = raw['height'] is num ? (raw['height'] as num).toInt().clamp(0, 8640) : 0;
      return switch (kind) {
        DecoderKind.unverified => const DecoderStatus.unverified(),
        DecoderKind.software => const DecoderStatus.software(),
        DecoderKind.hardware when _validHwdec(hwdec) =>
          DecoderStatus.hardware(hwdec!, height: height),
        _ => null,
      };
    }
    if (raw is String) {
      if (raw == '尚未验证') return const DecoderStatus.unverified();
      if (raw.contains('软件') || raw.contains('不支持')) return const DecoderStatus.software();
      return _validHwdec(raw) ? DecoderStatus.hardware(raw) : null;
    }
    return null;
  }

  static bool _validHwdec(String? value) =>
      value != null && RegExp(r'^[a-z0-9_-]{1,40}$').hasMatch(value);

  /// The `video-crop` that keeps a hardware decoder's padding off the
  /// picture. Decoders hand over frames padded to whole blocks (1080 rows
  /// arrive as 1088), and the scaler, sampling a few rows past the edge,
  /// draws the padding as a green line along the bottom or right. A few
  /// rows off each padded edge keeps it out on every platform; empty is no
  /// crop.
  ///
  /// The crop keeps the picture's shape: libmpv shows a crop by its own
  /// shape, so 1920x1076 of a 16:9 picture would sit between thin black
  /// bars at the top and bottom of a 16:9 player. The other side loses its
  /// share as well, evenly from both edges where it has no padding.
  ///
  /// With the fast scaling ([fast]) the picture is sampled straight from
  /// the padded frame, measured against its padded size, so the crop
  /// shrinks by the padding's share as well: 1080 rows become 1072.
  static String paddingCrop(int width, int height, {required bool hardware, bool fast = false}) {
    const margin = 4;
    if (!hardware || width <= 64 || height <= 64) return '';
    int side(int size) {
      if (size % 64 == 0) return size;
      if (!fast) return size - margin;
      final padded = (size + 15) ~/ 16 * 16;
      return size * size ~/ padded - (padded == size ? margin : 0);
    }

    final cutW = side(width);
    final cutH = side(height);
    if (cutW == width && cutH == height) return '';
    var w = cutW, h = cutH;
    // Whichever side lost the larger share sets how much both lose.
    if (cutW * height > cutH * width) {
      w = min(cutW, (cutH * width / height).round());
    } else {
      h = min(cutH, (cutW * height / width).round());
    }
    // A side without padding is cut evenly, so the picture stays centred;
    // a padded one keeps its left or top edge, where the picture starts.
    final x = cutW == width ? (width - w) ~/ 2 : 0;
    final y = cutH == height ? (height - h) ~/ 2 : 0;
    return '${w}x$h+$x+$y';
  }

  /// Normalises libmpv's `video-codec` description to a tracked codec key.
  static String? codecKey(String videoCodec) {
    final codec = videoCodec.toLowerCase();
    if (codec.contains('av1')) return 'av1';
    if (codec.contains('vp9')) return 'vp9';
    if (codec.contains('h264') || codec.contains('avc')) return 'h264';
    return null;
  }

  bool get isHardware => kind == DecoderKind.hardware;
  bool get isVerified => kind != DecoderKind.unverified;

  String get label => switch (kind) {
        DecoderKind.unverified => tr('Not verified yet'),
        DecoderKind.software => tr('Software decoding verified'),
        DecoderKind.hardware => hwdec!,
      };

  Map<String, Object> toJson() => {
        'kind': kind.name,
        if (hwdec != null) 'hwdec': hwdec!,
        if (height > 0) 'height': height,
      };

  @override
  bool operator ==(Object other) =>
      other is DecoderStatus &&
      other.kind == kind &&
      other.hwdec == hwdec &&
      other.height == height;

  @override
  int get hashCode => Object.hash(kind, hwdec, height);

  @override
  String toString() =>
      'DecoderStatus(${kind.name}${hwdec == null ? '' : ', $hwdec'}${height == 0 ? '' : ', ${height}p'})';
}
