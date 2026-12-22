import 'dart:convert';
import 'dart:math';

import 'l10n/l10n.dart';
import 'native_core.dart';
import 'player_settings.dart';
import 'video_codec.dart';

/// The one place that decides which video formats may play and in what
/// order: yt-dlp expressions, Piped and Invidious streams, casting and the
/// quality menu all read it.
///
/// First the disabled codecs are removed, then the rest is ordered by the
/// [PlaybackStrategy]. A fallback only ever goes to another allowed codec; a
/// disabled one is never picked, so a video with nothing else fails with a
/// message instead of playing in a codec the user switched off.
class FormatPolicy {
  const FormatPolicy._();

  /// The key `settings.decoderResults` uses for [codec]; VP8 is never tested.
  static String? decoderKey(VideoCodec codec) => switch (codec) {
        VideoCodec.h264 => 'h264',
        VideoCodec.vp9 => 'vp9',
        VideoCodec.av1 => 'av1',
        VideoCodec.vp8 => null,
      };

  /// Whether H.264 may be disabled: only when VP9 or AV1 is decoded in
  /// hardware, or every video would be decoded on the CPU.
  static bool canDisableH264(PlayerSettings settings) =>
      hardware(settings, VideoCodec.vp9) || hardware(settings, VideoCodec.av1);

  /// Whether this PC is known to decode [codec] only in software.
  static bool softwareOnly(PlayerSettings settings, VideoCodec codec) {
    final key = decoderKey(codec);
    if (key == null) return false;
    return settings.hwdec == 'no' ||
        ((settings.decoderResults[key]?.isVerified ?? false) && !hardware(settings, codec));
  }

  /// Whether this PC decodes [codec] in hardware, as measured.
  static bool hardware(PlayerSettings settings, VideoCodec codec) {
    final key = decoderKey(codec);
    return settings.hwdec != 'no' &&
        key != null &&
        (settings.decoderResults[key]?.isHardware ?? false);
  }

  /// Whether [codec] may play. Null (audio, unknown names) is not filtered.
  static bool allows(PlayerSettings settings, VideoCodec? codec) =>
      codec == null || !settings.disabledCodecs.contains(codec);

  /// Whether a stream whose codec is called [name] may play.
  static bool allowsName(PlayerSettings settings, Object? name) =>
      allows(settings, VideoCodec.of(name));

  /// The policy for [settings], worked out by lumtub_core
  /// (crates/lumtub-player/src/format_policy.rs). Without the library
  /// yt-dlp's and mpv's defaults apply, minus the disabled codecs.
  static _Policy _policy(PlayerSettings settings,
      {int displayHeight = 0, List<(int, int)> displays = const [], String audioLanguage = ''}) {
    final core = NativeCore.instance;
    final json = settingsJson(settings,
        displayHeight: displayHeight, displays: displays, audioLanguage: audioLanguage);
    final answer = core?.take(core.withText(json, core.formatPolicy));
    if (answer == null) {
      return _Policy([
        for (final c in VideoCodec.values)
          if (allows(settings, c)) c
      ], 'ytdl', null, 0);
    }
    final data = jsonDecode(answer) as Map<String, dynamic>;
    return _Policy(
      [
        for (final name in data['order'] as List)
          if (VideoCodec.byName(name) case final codec?) codec
      ],
      data['expression'] as String,
      data['formatSort'] as String?,
      data['displayHeight'] as int,
    );
  }

  /// [settings] as lumtub_core's format policy reads them.
  ///
  /// [audioLanguage] is the language of the dub to play instead of the
  /// original (see [dubLanguage]); empty for the original.
  static String settingsJson(PlayerSettings settings,
          {int displayHeight = 0,
          List<(int, int)> displays = const [],
          String audioLanguage = ''}) =>
      jsonEncode({
        'strategy': settings.strategyNow.name,
        'disabled': [
          for (final c in VideoCodec.values)
            if (settings.disabledCodecs.contains(c)) c.name
        ],
        'hardware': [
          for (final c in VideoCodec.values)
            if (hardware(settings, c)) c.name
        ],
        'hardwareHeights': {
          for (final c in VideoCodec.values)
            if (hardware(settings, c) && (settings.decoderResults[decoderKey(c)]?.height ?? 0) > 0)
              c.name: settings.decoderResults[decoderKey(c)]!.height,
        },
        'maxHeight': settings.maxHeight,
        'audio': settings.audioQuality.name,
        'hdr': settings.hdr.name,
        'audioLanguage': audioLanguage,
        'display': max(0, displayHeight),
        'displays': [
          for (final (width, height) in displays) [max(0, width), max(0, height)]
        ],
        'nativeHdr': nativeHdr,
        'battery': settings.batteryRules,
      });

  /// Whether an HDR picture reaches this screen as HDR: an Android screen
  /// that shows HDR, where MediaCodec decodes into an HDR surface. Then
  /// 自动 plays the HDR version too. Refreshed before each video opens
  /// (AppController), as the screen or its HDR mode can change.
  static bool nativeHdr = false;

  /// The audio language to ask for: [pick], the language chosen for this
  /// video ('' for its original sound), else what the settings say.
  static String dubLanguage(PlayerSettings settings, {String? pick}) =>
      pick ?? settings.dubLanguage;

  /// The allowed codecs, most preferred first.
  ///
  /// - auto: removes user-disabled codecs, then uses the verified decoder
  ///   ladder: AV1 hardware decoding, then VP9 hardware decoding, then H.264.
  ///   When hardware decoding is off or none has verified hardware decoding,
  ///   software H.264 comes first, then VP9 and AV1.
  /// - lowResource: H.264, then codecs with verified hardware decoding, then
  ///   the rest. Above 1080p the verified ones go first, as H.264 cannot
  ///   reach that height.
  /// - quality: no preference. yt-dlp ranks by resolution, frame rate and
  ///   bitrate, so the expression ignores this list; Piped and Invidious
  ///   streams use it as a tie-break after height (VP9, AV1, H.264, VP8).
  static List<VideoCodec> codecOrder(PlayerSettings settings) => _policy(settings).order;

  /// [settings] with automatic quality capped at what the screen shows: a
  /// 4K stream on a 1080p screen costs four times the download, decoding,
  /// memory and GPU scaling for no visible gain. The cap is the tallest
  /// 16:9 picture a display shows full screen ([displays], width and
  /// height in physical pixels): 1440p on a 2560x1600 screen, which a 1440p
  /// stream fills pixel for pixel. Without [displays], [displayHeight].
  /// Automatic selection also stays at 1080p until VP9 or AV1 has actually
  /// been verified in hardware: YouTube has H.264 at that height, so this
  /// avoids selecting an unverified modern codec for 1440p or 4K. A chosen
  /// quality cap, codec restriction, or quality strategy is left alone,
  /// except on battery with 低资源占用优先 for battery: then a chosen cap
  /// taller than the screen's is lowered to it too.
  /// Casting has its own cap (投屏画质) and is not affected.
  static PlayerSettings forDisplay(PlayerSettings settings, int displayHeight,
      {List<(int, int)> displays = const []}) {
    final cap = _policy(settings, displayHeight: displayHeight, displays: displays).displayHeight;
    return cap > 0 ? settings.copyWith(maxHeight: cap) : settings;
  }

  /// The yt-dlp format expression for [settings].
  ///
  /// Every alternative, including the last `best`, carries the exclude
  /// filters of the disabled codecs, so no fallback can pick one. The quality
  /// strategy is yt-dlp's own `bestvideo`, written `ytdl` when nothing
  /// restricts it.
  ///
  /// With an [audioLanguage] a dub in that language is tried first and the
  /// original sound after it.
  static String expression(PlayerSettings settings, {String audioLanguage = ''}) =>
      _policy(settings, audioLanguage: audioLanguage).expression;

  /// For a live stream: above 1080p, where YouTube has no stream with
  /// picture and sound together, the best picture in an allowed codec with
  /// the best sound; else the best single stream with both, up to the
  /// height cap; else [fallback]. A picture and a sound stream apart can
  /// drift, so the split one is taken only when it is taller than any
  /// single stream. mpv's `ytdl` alone is spelled out, as yt-dlp does not
  /// know it inside an expression.
  static String liveExpression(PlayerSettings settings, String fallback) {
    final cap = settings.maxHeight > 0 ? '[height<=?${settings.maxHeight}]' : '';
    final excluded = [
      for (final codec in VideoCodec.values)
        if (settings.disabledCodecs.contains(codec))
          ...switch (codec) {
            VideoCodec.h264 => ['avc1', 'avc3', 'h264'],
            VideoCodec.vp9 => ['vp09', 'vp9'],
            VideoCodec.av1 => ['av01'],
            VideoCodec.vp8 => ['vp8', 'vp08'],
          },
    ].map((name) => '[vcodec!*=$name]').join();
    // Only HLS: the live picture and sound without a manifest answer one
    // fragment per request, which libmpv cannot follow (see LiveSplit).
    final tall = settings.maxHeight > 0 && settings.maxHeight <= 1080
        ? ''
        : 'bv*[height>1080][protocol^=m3u8]$cap$excluded+ba[protocol^=m3u8]/';
    return '${tall}b$cap[vcodec!=none][acodec!=none]/${fallback == 'ytdl' ? 'bestvideo+bestaudio/best' : fallback}';
  }

  /// Within the user's selected quality cap, yt-dlp first ranks by picture
  /// quality, then breaks ties by the verified decoder ladder. This keeps a
  /// 1080p AVC stream ahead of a 360p VP9 stream, while still choosing
  /// hardware-decoded AV1 or VP9 when the quality tier is equal.
  static String? formatSort(PlayerSettings settings) => _policy(settings).formatSort;

  /// Names of the disabled codecs, e.g. `AV1、VP9`, or empty.
  static String disabledNames(PlayerSettings settings) => [
        for (final c in VideoCodec.values)
          if (settings.disabledCodecs.contains(c)) c.label
      ].join(tr(', '));

  /// A one-line summary of the rule in force, for the settings page.
  static String summary(PlayerSettings settings) {
    final disabled = disabledNames(settings);
    final order = settings.strategyNow == PlaybackStrategy.quality
        ? tr('best resolution and frame rate first')
        : [for (final c in codecOrder(settings)) c.label].join(' › ');
    final rule = tr('Current rule: {0}, codec order {1}',
        [settings.strategyNow.label, order.isEmpty ? tr('None') : order]);
    return disabled.isEmpty ? rule : '$rule${tr(', disabled: {0}', [disabled])}';
  }
}

class _Policy {
  const _Policy(this.order, this.expression, this.formatSort, this.displayHeight);
  final List<VideoCodec> order;
  final String expression;
  final String? formatSort;
  final int displayHeight;
}
