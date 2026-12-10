import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;

import 'package:media_kit/media_kit.dart';

import 'app_log.dart';
import 'decoder_status.dart';
import 'device.dart';
import 'libass_layout.dart';
import 'player_settings.dart';
import 'upscale_shaders.dart';

/// mpv's video outputs on Android, in the order tried: gpu-next, the
/// libplacebo renderer mpv develops now, and the older gpu one where
/// gpu-next cannot start on the phone's GPU.
const androidVideoOutput = 'gpu-next,gpu';

class PlayerOptionApplicator {
  /// Whether a PipeWire server is running for this user. mpv 0.41's
  /// PipeWire output crashes when PipeWire cannot start in the client
  /// (only its library installed: no plugins or no client.conf).
  static final bool pipeWireRunning = () {
    final env = Platform.environment;
    final remote = env['PIPEWIRE_REMOTE'] ?? 'pipewire-0';
    if (remote.startsWith('/')) return File(remote).existsSync() || Link(remote).existsSync();
    final runtime = env['PIPEWIRE_RUNTIME_DIR'] ?? env['XDG_RUNTIME_DIR'] ?? '';
    if (runtime.isEmpty) return false;
    return FileSystemEntity.typeSync('$runtime/$remote') != FileSystemEntityType.notFound;
  }();

  /// How far ahead mpv reads and how much of what was played it keeps.
  /// 低资源占用优先 reads at most 30 s and 64 MiB ahead and keeps 16 MiB of
  /// what was played; lower settings stay as they are. What was played is
  /// kept for seeking back (mpv keeps 50 MiB), on top of the forward cache.
  /// A phone or tablet with the app in the background, where iOS and
  /// Android end the apps that hold the most memory first, reads at most
  /// 30 s and 24 MiB ahead and keeps 4 MiB: plenty to ride out the network
  /// while no one seeks.
  static Map<String, String> cacheOptions(PlayerSettings settings, {bool background = false}) {
    final light = settings.strategyNow == PlaybackStrategy.lowResource;
    final seconds =
        light || background ? math.min(settings.cacheSeconds, 30) : settings.cacheSeconds;
    final ahead = background
        ? math.min(settings.cacheMemoryMb, 24)
        : light
            ? math.min(settings.cacheMemoryMb, 64)
            : settings.cacheMemoryMb;
    final back = background
        ? 4
        : light
            ? 16
            : (settings.cacheMemoryMb ~/ 4).clamp(PlayerSettings.lowMemory ? 8 : 16, 50);
    return {
      'cache-secs': '$seconds',
      'demuxer-max-bytes': '${ahead}MiB',
      'demuxer-max-back-bytes': '${back}MiB',
    };
  }

  /// Whether [settings] change the picture in libmpv's renderer, so it
  /// cannot go to the screen straight from the decoder (Android's direct
  /// surface): picture adjustments, 画质增强, deband, interpolation, or
  /// options of the person's own.
  static bool needsRenderer(PlayerSettings settings) =>
      pictureProperties.any((p) => (settings.picture[p.$1] ?? 0) != 0) ||
      settings.upscaling != Upscaling.off ||
      settings.deband ||
      settings.interpolation ||
      settings.customOptions.isNotEmpty;

  /// [defaultHwdecCodecs] without those the graphics card says it cannot
  /// decode (the probe at each start, [PlayerSettings.decoderAdapter]): an
  /// AV1 video on a card without AV1 would first fail in hardware, then
  /// open again on the CPU. Desktop only; phones choose their decoders
  /// apart (MediaCodec, VideoToolbox).
  static String hwdecCodecs(PlayerSettings settings) {
    if (settings.decoderAdapter.isEmpty || Platform.isAndroid || Platform.isIOS) {
      return defaultHwdecCodecs;
    }
    final software = {
      for (final MapEntry(:key, :value) in settings.decoderResults.entries)
        if (value.kind == DecoderKind.software) key,
    };
    return defaultHwdecCodecs.split(',').where((c) => !software.contains(c)).join(',');
  }

  static Map<String, String> optionsFor(PlayerSettings settings) {
    final light = settings.strategyNow == PlaybackStrategy.lowResource;
    final subtitles = settings.subtitleMode != SubtitleMode.off;
    final language = settings.subtitleLanguage;
    return {
      'hwdec': settings.hwdec,
      'hwdec-codecs': hwdecCodecs(settings),
      // With no PipeWire server mpv's PipeWire output can crash starting;
      // such a system plays through PulseAudio or ALSA.
      if (Platform.isLinux && !pipeWireRunning) 'ao': 'pulse,alsa,null',
      'vd-lavc-dr': settings.directRendering,
      // Not 'no': mpv reads that as -1, which inverts the audio clock
      // smoothing and makes the picture run ahead of the sound.
      'autosync': settings.autosync.toString(),
      'af': settings.audioFilter,
      for (final (key, _) in pictureProperties) key: (settings.picture[key] ?? 0).toString(),
      'audio-delay': (settings.audioDelayMs / 1000).toString(),
      'scale': settings.scale,
      'deband': settings.deband ? 'yes' : 'no',
      'interpolation': settings.interpolation ? 'yes' : 'no',
      // 画质增强. Before the fast rendering below, which takes it off.
      if (!Platform.isIOS) 'glsl-shaders': UpscaleShaders.option(settings.upscaling),
      // An HDR picture reaches the screen through an 8-bit standard range
      // texture, so mpv maps it down: BT.2390's curve keeps highlights
      // apart without darkening the rest. Each frame's brightest spot is
      // measured everywhere: mapped from the file's mastering peak
      // instead, faces come out dark. mpv measures only HDR pictures, so a
      // standard range one costs nothing more.
      if (!Platform.isIOS) ...{
        'tone-mapping': 'bt.2390',
        'hdr-compute-peak': 'auto',
      },
      // 低资源占用优先 also scales the picture the cheapest way, as mpv's
      // fast profile does: a 4K frame shrunk to a window is most of the GPU
      // work after decoding.
      if (settings.strategyNow == PlaybackStrategy.lowResource) ...fastRendering,
      // iOS shows the picture through libmpv's avfoundation video output
      // (an AVSampleBufferDisplayLayer, for picture in picture), not mpv's
      // OpenGL ES renderer: VideoToolbox's frames, 10-bit HDR ones too, go
      // to the layer as they are, and Core Animation draws them.
      // mpv's iOS audio output opens the audio session as "mix with
      // others" unless exclusive. iOS shows only apps that do not mix in
      // Now Playing (the Lock Screen, Control Center, the Dynamic Island),
      // and another app's music would play on underneath the video; mixing
      // is the person's choice (混音).
      if (Platform.isIOS) 'audio-exclusive': settings.mixWithOthers ? 'no' : 'yes',
      // AV1's film grain is noise added to every frame after decoding.
      // Where the renderer cannot add it, mpv's automatic choice has the
      // CPU do it, frame by frame, on top of decoding. On a phone or
      // tablet, and with 低资源占用优先, it goes to the renderer only: one
      // that can draws it, one that cannot leaves it out (a little less
      // grain, much less CPU).
      'vd-lavc-film-grain': settings.strategyNow == PlaybackStrategy.quality ||
              !(light || Platform.isIOS || Platform.isAndroid)
          ? 'auto'
          : 'gpu',
      // Interpolation works only when video is timed to the display.
      'video-sync': settings.interpolation && settings.videoSync == VideoSync.audio
          ? VideoSync.displayResample.mpvValue
          : settings.videoSync.mpvValue,
      // Drawn by libmpv, subtitles look as the Flutter view draws them: the
      // same letter size, room below and outline. The player's own size
      // refines these once it is laid out (AppController.subtitleViewChanged).
      ...libassOptions(
          settings,
          LibassLook.standard(
              position: settings.subtitlePosition,
              border: settings.subtitleBorder,
              byHeight: Platform.isAndroid || Platform.isIOS,
              caption: Device.captionScale)),
      // Who draws the subtitles: libmpv (libass) or the Flutter view, which
      // reads sub-text either way. Set here, a switch applies at once.
      'sub-ass': settings.libassSubtitles ? 'yes' : 'no',
      'sub-visibility': settings.libassSubtitles ? 'yes' : 'no',
      // The second one shows once Lumtub's copy of it in its own style is
      // on (AppController._restyleNow): before that it would be drawn in
      // the main one's style, white.
      'secondary-sub-visibility': 'no',
      // Tracks yt-dlp lists are added as "auto": mpv selects one only when
      // its language is in slang. media_kit's subs-fallback=yes would pick
      // some track even with subtitles off.
      'slang': subtitles ? language.mpvLangs : '',
      'subs-fallback': 'default',
      // Without sub-langs mpv's ytdl_hook asks yt-dlp for every manual
      // subtitle; automatic captions must be requested by name.
      'ytdl-raw-options': ytdlRawOptions(settings),
      'cache': settings.cacheMode,
      // media_kit turns on mpv's disk cache, which libmpv here cannot create
      // ("Failed to create file cache" for every video); the cache is memory.
      'cache-on-disk': 'no',
      // media_kit's 5 s gives up on a slow proxy before it answers.
      'network-timeout': '20',
      // YouTube cuts a download that sits unread for about half a minute,
      // which a full cache makes it do, and mpv's curl gives up after five
      // cuts. A 1 MiB piece fits in the socket's buffers, so each reply has
      // been sent in full before reading pauses and none is cut; 10 MiB
      // pieces were still cut every 2 MB.
      'curl-max-request-size': curlRequestSize,
      ...cacheOptions(settings),
      // Without this mpv lends the back cache whatever of the forward cache
      // cache-secs leaves unused, so what was played grew to the whole
      // 150 MiB plus the above (the user's log: 187 MB on a live; checked
      // with mpv on a live HLS stream: 184 MB with it, 43 MB without).
      'demuxer-donate-buffer': 'no',
      'volume-max': settings.volumeMax.toString(),
      'audio-device': settings.audioDevice,
      'loop-file': settings.playOrder == PlayOrder.singleCycle ? 'inf' : 'no',
      ...settings.customOptions,
    };
  }

  /// The subtitle options that make libmpv draw subtitles as [look] says.
  static Map<String, String> libassOptions(PlayerSettings settings, LibassLook look,
      {String? lines}) {
    final font = settings.subtitleFont.isEmpty
        ? 'sans-serif'
        : PlayerSettings.fontForThisSystem(settings.subtitleFont);
    final opacity = settings.subtitleOpacity;
    return {
      'sub-scale': settings.subtitleScale.toStringAsFixed(2),
      'sub-font': font,
      'sub-font-size': look.fontSize(font).toStringAsFixed(1),
      'sub-color': PlayerSettings.mpvColor(settings.subtitleColor, opacity),
      'sub-border-color': PlayerSettings.mpvColor(0, opacity),
      'sub-back-color': PlayerSettings.mpvColor(0, 0.67 * opacity),
      'sub-shadow-offset': '0',
      'sub-border-style': settings.subtitleBackground ? 'background-box' : 'outline-and-shadow',
      'sub-bold': settings.subtitleBold ? 'yes' : 'no',
      // The 字幕位置 setting is the room below, as in the Flutter view; the
      // position moves the subtitles only above the player's controls.
      'sub-pos': '100',
      'sub-margin-y': '${look.margin}',
      'sub-border-size': look.border.toStringAsFixed(1),
      // The second subtitle sits just above a one-line main one; the
      // controller moves it as the main one gains lines.
      'secondary-sub-pos': LibassLayout.secondaryPosition(lines ?? '',
              position: 100,
              scale: settings.subtitleScale,
              fontSize: look.fontSize(font),
              em: look.em,
              margin: look.margin,
              gap: look.gap)
          .toStringAsFixed(1),
      // A second subtitle in its own font and color is an ASS file of
      // Lumtub's, sized by secondary-sub-scale; a plain one takes the first
      // one's style at its own size.
      'secondary-sub-ass-override': 'scale',
      'secondary-sub-scale': settings.secondaryScale.toStringAsFixed(2),
      // Where the picture is fitted into a player of another shape (a
      // portrait video), libmpv draws subtitles over the whole player, as
      // the Flutter view does: lines run into the bars beside the picture
      // and are sized by the player's height, Lumtub's ASS copies too.
      'sub-use-margins': 'yes',
      'sub-ass-force-margins': 'yes',
      'sub-ass-scale-with-window': 'yes',
    };
  }

  /// How much of a stream libmpv's curl asks YouTube for at a time when it
  /// reads YouTube itself rather than through the relay.
  static const curlRequestSize = '1MiB';

  /// Options mpv's ytdl_hook passes to yt-dlp. [infoJson] is a file from an
  /// earlier extraction: yt-dlp then picks formats and subtitles from it
  /// without asking YouTube again.
  static String ytdlRawOptions(PlayerSettings settings,
      {String? infoJson, String? proxy, String? formatSort, String? extractorArgs}) {
    final subtitles = settings.subtitleMode != SubtitleMode.off;
    // mpv's %length% quoting keeps a comma or equals sign, as a path may
    // have, from splitting the option.
    String quote(String value) =>
        value.contains(RegExp('[,=%]')) || value.startsWith(RegExp(r'["\[]'))
            ? '%${utf8.encode(value).length}%$value'
            : value;
    return [
      // No yt-dlp configuration file or plugin from outside the app, as
      // for every other yt-dlp run (ProcessTree.ytDlpIsolation).
      'ignore-config=',
      'no-plugin-dirs=',
      // The video's own language: yt-dlp names its automatic captions
      // "<language>-orig"; an uploaded one in it is added once known.
      if (subtitles)
        'sub-langs=${quote(settings.subtitleOriginal ? '.*-orig' : settings.subtitleLanguage.ytDlpLangs)}',
      if (subtitles && (settings.subtitleMode.anySubtitle || settings.subtitleOriginal))
        'write-auto-subs=',
      if (infoJson != null) 'load-info-json=${quote(infoJson)}',
      // The same codec ranking as the app's own resolving; yt-dlp's default
      // prefers AV1 and VP9 over H.264.
      if (formatSort != null) 'format-sort=${quote(formatSort)}',
      // Also for SOCKS proxies, which ytdl_hook does not take from http-proxy.
      if (proxy != null) 'proxy=${quote(proxy)}',
      if (extractorArgs != null) 'extractor-args=${quote(extractorArgs)}',
    ].join(',');
  }

  /// Returns unsupported or rejected options without interrupting the player.
  /// What 低资源占用优先 changes beyond the user's own options.
  static const fastRendering = {
    'scale': 'bilinear',
    'dscale': 'bilinear',
    'cscale': 'bilinear',
    'correct-downscaling': 'no',
    'linear-downscaling': 'no',
    'sigmoid-upscaling': 'no',
    // Dithering stays: it costs little and without it dark gradients band.
    'deband': 'no',
    'interpolation': 'no',
    'glsl-shaders': '',
  };

  /// libmpv's own values of [fastRendering]'s options, read before they are
  /// first changed, so leaving 低资源占用优先 restores them.
  static final _mpvDefaults = Expando<Map<String, String>>();

  /// libmpv's own values of the free-form options, read before they are
  /// first set, so removing one from the settings puts it back.
  static final _customDefaults = Expando<Map<String, String>>();

  /// What libmpv has from [previous]: its options, with [fastRendering]'s
  /// over them while the lighter scaling is on ([lightened]).
  static Map<String, String> appliedOptions(PlayerSettings previous, {bool lightened = false}) {
    final options = optionsFor(previous);
    if (!lightened) return options;
    final custom = previous.customOptions;
    return {
      ...options,
      for (final MapEntry(:key, :value) in fastRendering.entries)
        if (!custom.containsKey(key)) key: value,
    };
  }

  /// The options that restart the video decoder when they change. Changed
  /// while a video plays, the decoder starts again in the middle of the
  /// stream, without the frames the next ones refer to: VP9 in hardware
  /// then fails on every frame and the picture stops.
  static const decoderOptions = {'hwdec', 'hwdec-codecs', 'vd-lavc-dr', 'vd-lavc-film-grain'};

  /// Sets [settings]' options on [player]. With [previous], the settings
  /// libmpv already has, only the options that differ are set: setting
  /// hwdec or the decoder options again restarts the video decoder, which
  /// a change of subtitle colour must not. [lightened] says the lighter
  /// scaling was set over [previous], so its options are set back too.
  /// With [held], [decoderOptions] that differ are not set but added to it,
  /// for [applyHeld] before the next video opens.
  static Future<List<String>> apply(Player player, PlayerSettings settings,
      {PlayerSettings? previous, bool lightened = false, Set<String>? held}) async {
    final platform = player.platform;
    if (platform is! NativePlayer) return const [];
    final failed = <String>[];
    var defaults = _mpvDefaults[player];
    if (defaults == null) {
      defaults = {};
      for (final key in fastRendering.keys) {
        try {
          defaults[key] = await platform.getProperty(key);
        } catch (e) {
          logDebug(() => 'Could not read the mpv default of $key: $e');
        }
      }
      _mpvDefaults[player] = defaults;
    }
    final options = optionsFor(settings);
    for (final entry in defaults.entries) {
      options.putIfAbsent(entry.key, () => entry.value);
    }
    final before = previous == null ? null : appliedOptions(previous, lightened: lightened);
    final customDefaults = _customDefaults[player] ??= {};
    final custom = settings.customOptions;
    for (final entry in options.entries) {
      if (before != null && (before[entry.key] ?? defaults[entry.key]) == entry.value) continue;
      if (held != null && decoderOptions.contains(entry.key)) {
        held.add(entry.key);
        continue;
      }
      try {
        if (custom.containsKey(entry.key) && !customDefaults.containsKey(entry.key)) {
          customDefaults[entry.key] = await platform.getProperty(entry.key);
        }
        await platform.setProperty(entry.key, entry.value);
      } catch (_) {
        failed.add(entry.key);
      }
    }
    // A free-form option taken out of the settings goes back to libmpv's
    // value, not only at the next start.
    for (final key in previous?.customOptions.keys ?? const <String>[]) {
      final value = customDefaults[key];
      if (options.containsKey(key) || value == null) continue;
      try {
        await platform.setProperty(key, value);
      } catch (e) {
        logDebug(() => 'Could not set the mpv option $key: $e');
      }
    }
    return failed;
  }
}

/// Sets the decoder options [held] back by [PlayerOptionApplicator.apply]
/// to their values in [settings], while no video plays, and empties [held].
Future<void> applyHeld(Player player, PlayerSettings settings, Set<String> held) async {
  final platform = player.platform;
  if (held.isEmpty || platform is! NativePlayer) return;
  final options = PlayerOptionApplicator.optionsFor(settings);
  for (final key in held.toList()) {
    held.remove(key);
    final value = options[key];
    if (value == null) continue;
    try {
      await platform.setProperty(key, value);
    } catch (e) {
      logDebug(() => 'Could not set the mpv option $key: $e');
    }
  }
}

/// The average time to draw a frame, from frame timings such as
/// `draw=240/13.1ms/29.9ms`, when it takes more than 60% of a frame's time
/// at [fps]; null while drawing keeps up or too few frames were drawn.
double? drawBusy(String frames, double fps) {
  final match = RegExp(r'draw=(\d+)/([\d.]+)ms').firstMatch(frames);
  if (match == null || fps <= 0) return null;
  final count = int.parse(match[1]!);
  final average = double.parse(match[2]!);
  return count >= 50 && average > 600 / fps ? average : null;
}

/// The next quality below [height] among [available], for playback that
/// keeps dropping frames; null at 360p or when there is none.
int? stepDownHeight(int height, Iterable<int> available) {
  int? lower;
  for (final h in available) {
    if (h >= 360 && h < height && (lower == null || h > lower)) lower = h;
  }
  return lower;
}
