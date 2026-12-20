import 'dart:convert';
import 'dart:ffi' show Abi;
import 'dart:io';
import 'dart:ui' show Locale, PlatformDispatcher;

import 'app_directories.dart';
import 'appearance_settings.dart' show cjkFormOf, downloadedCjkFamilies, isSimplifiedChineseTag;
import 'ca_restrict.dart';
import 'decoder_status.dart';
import 'device_memory.dart';
import 'l10n/l10n.dart';
import 'network_proxy.dart';
import 'piped_streams.dart';
import 'translation.dart';
import 'video_codec.dart';

/// Heights offered in the quality menu; 0 means automatic.
const qualityHeights = [0, 2160, 1440, 1080, 720, 480, 360];

/// Speeds offered before the user edits the list.
const defaultSpeeds = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0];

/// How playback picks among the codecs that are not disabled; see
/// `FormatPolicy`.
enum PlaybackStrategy {
  auto('Smart auto (recommended)',
      'Chosen automatically from hardware decoding support and video quality'),
  quality('Quality first', 'Prefers resolution, frame rate and quality; software decoding allowed'),
  lowResource(
      'Low resource use first', 'Uses hardware decoding wherever possible to lower CPU use');

  const PlaybackStrategy(this._label, this._description);
  final String _label;
  final String _description;
  String get label => tr(_label);
  String get description => tr(_description);
}

/// 用电池时的播放策略: the playback strategy while the device runs on
/// battery or saves power ([PlayerSettings.onBattery]); [same] keeps the
/// one chosen for mains power.
enum BatteryStrategy {
  same(null),
  auto(PlaybackStrategy.auto),
  quality(PlaybackStrategy.quality),
  lowResource(PlaybackStrategy.lowResource);

  const BatteryStrategy(this.strategy);
  final PlaybackStrategy? strategy;
  String get label => strategy?.label ?? tr('Same as when plugged in');
  String get description =>
      strategy?.description ?? tr('Uses the playback strategy chosen for mains power');
}

enum AudioQuality {
  best('Highest'),
  medium('Medium (≤128 kbps)'),
  low('Data saver (≤64 kbps)');

  const AudioQuality(this._label);
  final String _label;
  String get label => tr(_label);
}

/// Which audio track plays when a video has dubs: its own sound, or a
/// dub in the viewer's language.
enum DubbedAudio {
  original('Original audio'),
  myLanguage('Dub in my language, if any');

  const DubbedAudio(this._label);
  final String _label;
  String get label => tr(_label);
}

/// What happens when a video ends.
enum PlayOrder {
  pause('Pause when finished'),
  listOrder('Play in order'),
  singleCycle('Loop one'),
  listCycle('Loop list'),
  autoPlayRelated('Autoplay next');

  const PlayOrder(this._label);
  final String _label;
  String get label => tr(_label);
}

enum SubtitleMode {
  off("Don't turn on automatically"),
  manual('On when human-made subtitles exist'),
  always('Always on (including auto-generated)'),
  foreign("On for languages I don't understand");

  const SubtitleMode(this._label);
  final String _label;
  String get label => tr(_label);

  /// On for any video, auto-generated subtitles included: [always], and
  /// [foreign] for a video it does not leave alone.
  bool get anySubtitle => this == always || this == foreign;
}

/// The language the first subtitle is looked for in: one of
/// [TranslationLanguage.all], or [auto] for the interface's.
class SubtitleLanguage {
  const SubtitleLanguage._(this.name, this._code, [this._ytDlpLangs, this._mpvLangs]);

  /// What settings save.
  final String name;
  final String _code;
  final String? _ytDlpLangs;
  final String? _mpvLangs;

  /// The interface's language.
  static const auto = SubtitleLanguage._('auto', '');
  static const zh = SubtitleLanguage._(
      'zh', 'zh-CN', '(zh|en).*', 'zh-Hans,zh-CN,zh-SG,zh,zh-Hant,zh-TW,zh-HK,chi,zho,en,eng');
  static const zhHant = SubtitleLanguage._(
      'zhHant', 'zh-TW', '(zh|en).*', 'zh-Hant,zh-TW,zh-HK,zh,zh-Hans,zh-CN,chi,zho,en,eng');
  static const en = SubtitleLanguage._('en', 'en', 'en.*', 'en,eng,en-US,en-GB');
  static const ja = SubtitleLanguage._('ja', 'ja', '(ja|en).*', 'ja,jpn,en,eng');
  static const ko = SubtitleLanguage._('ko', 'ko', '(ko|en).*', 'ko,kor,en,eng');
  static const fr = SubtitleLanguage._('fr', 'fr', '(fr|en).*', 'fr,fre,fra,en,eng');
  static const de = SubtitleLanguage._('de', 'de', '(de|en).*', 'de,ger,deu,en,eng');
  static const es = SubtitleLanguage._('es', 'es', '(es|en).*', 'es,spa,en,eng');
  static const pt = SubtitleLanguage._('pt', 'pt', '(pt|en).*', 'pt,pt-BR,por,en,eng');
  static const ru = SubtitleLanguage._('ru', 'ru', '(ru|en).*', 'ru,rus,en,eng');
  static const it = SubtitleLanguage._('it', 'it', '(it|en).*', 'it,ita,en,eng');
  static const vi = SubtitleLanguage._('vi', 'vi', '(vi|en).*', 'vi,vie,en,eng');
  static const th = SubtitleLanguage._('th', 'th', '(th|en).*', 'th,tha,en,eng');
  static const id = SubtitleLanguage._('id', 'id', '(id|en).*', 'id,ind,en,eng');
  static const ar = SubtitleLanguage._('ar', 'ar', '(ar|en).*', 'ar,ara,en,eng');
  static const hi = SubtitleLanguage._('hi', 'hi', '(hi|en).*', 'hi,hin,en,eng');

  static const _named = [auto, zh, zhHant, en, ja, ko, fr, de, es, pt, ru, it, vi, th, id, ar, hi];

  /// Every choice: [auto], then each translation language.
  static final List<SubtitleLanguage> values = [
    ..._named,
    for (final l in TranslationLanguage.all)
      if (!_named.any((n) => n._code == l.code)) SubtitleLanguage._(l.code, l.code),
  ];

  /// The choice saved as [name]; null for an unknown one.
  static SubtitleLanguage? byName(Object? name) => values.where((l) => l.name == name).firstOrNull;

  String get label =>
      this == auto ? tr('Interface language ({0})', [resolved.label]) : translation.label;

  /// yt-dlp's `--sub-langs` value; a regex without commas so it fits in
  /// mpv's `ytdl-raw-options` list.
  String get ytDlpLangs {
    final l = resolved;
    return l._ytDlpLangs ?? '(${[...l.translation.tags, 'en'].join('|')}).*';
  }

  /// mpv's `slang`, in order of preference.
  String get mpvLangs {
    final l = resolved;
    return l._mpvLangs ?? [...l.translation.tags, 'en', 'eng'].join(',');
  }

  /// Windows' language; tests replace it.
  static Locale Function() systemLocale = () => PlatformDispatcher.instance.locale;

  /// Windows' language as a translation language, English when there is
  /// none for it.
  static TranslationLanguage get systemTranslation => switch (systemLocale()) {
        Locale(languageCode: 'zh', scriptCode: 'Hant') ||
        Locale(languageCode: 'zh', countryCode: 'TW' || 'HK' || 'MO') =>
          TranslationLanguage.byCode('zh-TW'),
        Locale(:final languageCode) =>
          TranslationLanguage.ofTag(languageCode) ?? TranslationLanguage.byCode('en'),
      };

  /// The language subtitles are translated into when a video has none in
  /// this one.
  TranslationLanguage get translation =>
      this == auto ? interfaceTranslationLanguage : TranslationLanguage.byCode(_code);

  /// [auto] as the language it stands for.
  SubtitleLanguage get resolved {
    if (this != auto) return this;
    final code = interfaceTranslationLanguage.code;
    return values.where((l) => l != auto && l._code == code).firstOrNull ?? en;
  }

  @override
  bool operator ==(Object other) => other is SubtitleLanguage && other.name == name;

  @override
  int get hashCode => name.hashCode;

  @override
  String toString() => name;
}

/// 画质增强: which mpv shaders rebuild detail when a picture is drawn larger
/// than it is (lib/upscale_shaders.dart).
enum Upscaling {
  off('Off', 'Plain scaling'),
  light('Light (RAVU)', 'Sharper edges for a little GPU work'),
  strong('Strong (FSRCNNX)', 'More detail in filmed video; needs a capable graphics card'),
  anime('Anime (Anime4K)', 'Cleaner lines in animation; needs a capable graphics card');

  const Upscaling(this._label, this._description);
  final String _label;
  final String _description;
  String get label => tr(_label);
  String get description => tr(_description);
}

/// Which version of a video with high dynamic range plays. Mostly the
/// picture reaches the screen through an 8-bit standard range texture, so
/// an HDR one is tone mapped down to standard range; on an HDR screen of
/// Android, iOS or macOS it is shown as HDR (FormatPolicy.nativeHdr).
enum HdrPreference {
  auto('Automatic', 'Standard range version; HDR with Quality first or on a screen that shows HDR'),
  sdr('Standard range version',
      'Plays the version YouTube made for normal screens; less decoding work'),
  hdr('HDR version', 'Tone mapped to this screen; 10-bit decoding uses more power');

  const HdrPreference(this._label, this._description);
  final String _label;
  final String _description;
  String get label => tr(_label);
  String get description => tr(_description);
}

/// mpv's `--video-sync` modes.
enum VideoSync {
  audio('audio', 'Sync to audio (default)'),
  displayResample('display-resample', 'Resample to display refresh rate (smoother)'),
  displayResampleVdrop('display-resample-vdrop', 'Resample, drop frames if needed'),
  displayResampleDesync('display-resample-desync', "Resample, don't sync audio"),
  displayTempo('display-tempo', 'Resample audio to display refresh rate'),
  displayVdrop('display-vdrop', 'Sync to display, drop or repeat video frames'),
  displayAdrop('display-adrop', 'Sync to display, drop or repeat audio'),
  displayDesync('display-desync', "Sync to display, don't sync audio"),
  desync('desync', "Don't sync (debug only)");

  const VideoSync(this._mpvValue, this._label);
  final String _mpvValue;
  String get mpvValue => tr(_mpvValue);
  final String _label;
  String get label => tr(_label);
}

/// mpv's `--hwdec` decoders that exist on this system. The setting is an ordered list; mpv tries them in turn.
/// Decoders without "-copy" hand frames to the renderer in GPU memory (zero
/// copy); "-copy" ones copy them back to system memory first. A zero-copy
/// decoder is offered only where mpv can hand its frames to the renderer
/// in use (mpv's `ra_hwdec_drivers`): on Windows that renderer is OpenGL
/// through ANGLE, which only D3D11VA and DXVA2 frames reach; mpv has no
/// D3D12, AMF or Quick Sync interop at all, and CUDA and Vulkan frames need
/// desktop OpenGL or a Vulkan renderer. Elsewhere mpv would skip the
/// decoder and fall back to software decoding. Only the decoders the
/// lumtub-media-builds libmpv of each system has are listed (no CUDA
/// `cuvid` decoders anywhere).
List<(String, String)> get hwdecChoices => hwdecChoicesFor(Platform.operatingSystem, Abi.current());

/// The decoders offered on [os]: only those mpv can use there, and with
/// the graphics [adapter] the app decodes on known (as
/// [PlayerSettings.decoderAdapter] names it), only that maker's own.
List<(String, String)> hwdecChoicesFor(String os, Abi abi, {String adapter = ''}) {
  final maker = _makerOf(adapter);
  return [
    for (final choice in _hwdecOf(os, abi))
      if (maker == null || (_makerOnly[choice.$1] ?? maker) == maker) choice,
  ];
}

/// Decoders earlier builds offered on each system that mpv cannot use with
/// our renderer or libmpv; a saved list keeps the rest in order.
const _retiredHwdec = {
  'windows': {'d3d12va', 'nvdec', 'cuda', 'cuda-copy', 'vulkan', 'amf', 'qsv'},
  'linux': {'cuda', 'cuda-copy', 'vulkan'},
};

/// The saved decoder list [raw] without the decoders [_retiredHwdec] names
/// for [os]; null when it is not a string.
String? _withoutRetired(Object? raw, String os) {
  if (raw is! String) return null;
  final retired = _retiredHwdec[os] ?? const <String>{};
  return raw.split(',').map((p) => p.trim()).where((p) => !retired.contains(p)).join(',');
}

/// The decoders only one maker's graphics have.
const _makerOnly = {
  'nvdec': 'nvidia',
  'nvdec-copy': 'nvidia',
  'amf-copy': 'amd',
  'qsv-copy': 'intel',
};

/// Who made the graphics [adapter]: from its PCI vendor id on Windows
/// ("Name (10de:2484) driver"), from its name elsewhere; null when unknown.
String? _makerOf(String adapter) {
  final text = adapter.toLowerCase();
  if (text.contains('(10de:') || text.contains('nvidia') || text.contains('nvdec')) return 'nvidia';
  if (text.contains('(1002:') ||
      text.contains('(1022:') ||
      text.contains('amd') ||
      text.contains('radeon')) {
    return 'amd';
  }
  if (text.contains('(8086:') || text.contains('intel')) return 'intel';
  return null;
}

List<(String, String)> _hwdecOf(String os, Abi abi) => switch (os) {
      'windows' when abi == Abi.windowsArm64 => [
          for (final choice in _windowsHwdec)
            if (!_pcGpuOnly.contains(choice.$1)) choice,
        ],
      'windows' => _windowsHwdec,
      'macos' => _macHwdec,
      'ios' => _iosHwdec,
      'android' => _androidHwdec,
      _ => _linuxHwdec,
    };

/// Intel's decoders, which Windows on Arm PCs have no GPU for. NVIDIA and AMD
/// ones stay for Arm chips with their graphics (RTX Spark, Sound Wave).
const _pcGpuOnly = {'qsv-copy'};

final _androidHwdec = <(String, String)>[
  ('no', tr('Software decoding')),
  ('auto', tr('Any available hardware decoder')),
  ('auto-safe', tr('Best stable hardware decoder (default)')),
  ('mediacodec', tr('MediaCodec (zero-copy)')),
  ('mediacodec-copy', tr('MediaCodec (copy-back)')),
];

final _iosHwdec = <(String, String)>[
  ('no', tr('Software decoding')),
  ('auto-safe', tr('Best stable hardware decoder (default)')),
  ('videotoolbox', tr('VideoToolbox (zero-copy)')),
  ('videotoolbox-copy', tr('VideoToolbox (copy-back)')),
];

final _macHwdec = <(String, String)>[
  ('no', tr('Software decoding')),
  ('auto', tr('Any available hardware decoder')),
  ('auto-safe', tr('Best stable hardware decoder (default)')),
  ('auto-copy', tr('Best hardware decoder with copy-back')),
  ('videotoolbox', tr('VideoToolbox (zero-copy)')),
  ('videotoolbox-copy', tr('VideoToolbox (copy-back)')),
];

final _linuxHwdec = <(String, String)>[
  ('no', tr('Software decoding')),
  ('auto', tr('Any available hardware decoder')),
  ('auto-safe', tr('Best stable hardware decoder (default)')),
  ('auto-copy', tr('Best hardware decoder with copy-back')),
  ('vaapi', tr('VA-API (Intel, AMD, zero-copy)')),
  ('vaapi-copy', tr('VA-API (copy-back)')),
  ('nvdec', tr('NVDEC (NVIDIA only, zero-copy)')),
  ('nvdec-copy', tr('NVDEC (NVIDIA only, copy-back)')),
  ('vulkan-copy', tr('Vulkan (experimental, copy-back)')),
];

final _windowsHwdec = <(String, String)>[
  ('no', tr('Software decoding')),
  ('auto', tr('Any available hardware decoder')),
  ('auto-safe', tr('Best stable hardware decoder (default)')),
  ('auto-copy', tr('Best hardware decoder with copy-back')),
  ('d3d12va-copy', tr('DirectX 12 (copy-back)')),
  ('d3d11va', tr('DirectX 11 (Windows 8 and later, zero-copy)')),
  ('d3d11va-copy', tr('DirectX 11 (copy-back)')),
  ('dxva2', tr('DXVA2 (Windows 7 and later, zero-copy)')),
  ('dxva2-copy', tr('DXVA2 (copy-back)')),
  ('nvdec-copy', tr('NVDEC (NVIDIA only, copy-back)')),
  ('vulkan-copy', tr('Vulkan (experimental, copy-back)')),
  ('amf-copy', tr('AMF (AMD only, copy-back)')),
  ('qsv-copy', tr('Quick Sync Video (Intel only, copy-back)')),
];

/// The codecs libmpv tries hardware decoding for: YouTube's own and the
/// common ones of downloaded or local files. Which of YouTube's codecs play
/// at all is up to the disabled codecs.
const defaultHwdecCodecs = 'h264,vc1,hevc,vp8,vp9,av1,prores,ffv1';

/// 音量均衡 presets, as mpv `--af` filters.
List<(String, String)> get audioFilterPresets => [
      ('', tr('Close')),
      ('dynaudnorm=g=5:f=250:r=0.9:p=0.5', tr('Preset dynaudnorm (dynamic normalization)')),
      ('loudnorm=I=-16:LRA=11:TP=-1.5', tr('Preset loudnorm (loudness normalization)')),
    ];

/// Picture adjustments offered in the player, as mpv properties.
/// How far each picture property may go either way. Brightness stops short
/// of mpv's ±100, which turns the picture all black or all white.
int pictureLimit(String key) => key == 'brightness' ? 50 : 100;

List<(String, String)> get pictureProperties => [
      ('brightness', tr('Brightness')),
      ('contrast', tr('Contrast')),
      ('saturation', tr('Saturation')),
      ('gamma', tr('Gamma')),
      ('hue', tr('Hue')),
    ];

/// Options a custom line may not set: ones that load code or files, write
/// files, or would break media_kit's rendering and playback control.
const _blockedOptions = {
  'vo',
  'wid',
  'include',
  'config',
  'config-dir',
  'ytdl',
  'ytdl-path',
  'idle',
  'keep-open',
  'force-window',
  'log-file',
  'o',
  'of',
  'ofopts',
  'ovc',
  'ovcopts',
  'oac',
  'oacopts',
  'stream-record',
  'record-file',
  'input-conf',
  'use-filedir-conf',
  'watch-later-dir',
  'watch-later-directory',
  'screenshot-directory',
  'screenshot-dir',
  'profile',
  'external-file',
  'external-files',
  'stream-lavf-o',
  'demuxer-lavf-o',
};

/// `ytdl-raw-options` (and its -append/-add/-set forms) would let a line,
/// or a settings backup someone shares, hand yt-dlp `exec=` or a config
/// file, undoing ProcessTree.ytDlpIsolation.
const _blockedPrefixes = [
  'script',
  'load-',
  'input-ipc',
  'dump-',
  'glsl-shader',
  'lua',
  'ytdl-raw-options',
  'ao-pcm',
  'tls-',
];

/// One line of a custom mpv.conf that was not applied, and why.
typedef RejectedOption = (String line, String reason);

/// Reads mpv.conf syntax: `key=value`, `key = value`, `--key=value`, a bare
/// `key` for yes and `no-key` for no, with `#` comments.
(Map<String, String>, List<RejectedOption>) parseMpvConf(String text) {
  final options = <String, String>{};
  final rejected = <RejectedOption>[];
  for (final raw in const LineSplitter().convert(text)) {
    var line = raw.trim();
    if (line.isEmpty || line.startsWith('#')) continue;
    final comment = line.indexOf(RegExp(r'\s#'));
    if (comment >= 0) line = line.substring(0, comment).trim();
    if (line.startsWith('[')) {
      rejected.add((raw.trim(), tr("Profiles aren't supported")));
      continue;
    }
    if (line.startsWith('--')) line = line.substring(2);
    final eq = line.indexOf('=');
    var key = (eq < 0 ? line : line.substring(0, eq)).trim().toLowerCase();
    var value = eq < 0 ? 'yes' : line.substring(eq + 1).trim();
    if (eq < 0 && key.startsWith('no-') && key.length > 3) {
      key = key.substring(3);
      value = 'no';
    }
    if (value.length >= 2 &&
        ((value.startsWith('"') && value.endsWith('"')) ||
            (value.startsWith("'") && value.endsWith("'")))) {
      value = value.substring(1, value.length - 1);
    }
    final reason = PlayerSettings.customOptionProblem(key, value);
    if (reason == null) {
      options[key] = value;
    } else {
      rejected.add((raw.trim(), reason));
    }
  }
  return (options, rejected);
}

T _enumByName<T extends Enum>(List<T> values, Object? name, T fallback) =>
    values.where((value) => value.name == name).firstOrNull ?? fallback;

class PlayerSettings {
  const PlayerSettings({
    this.hwdec = 'auto-safe',
    this.scale = 'spline36',
    this.deband = false,
    this.interpolation = false,
    this.subtitleScale = 1.0,
    this.subtitlePosition = 100,
    this.subtitleFont = defaultSubtitleFont,
    this.subtitleColor = 0xFFFFFF,
    this.subtitleOpacity = 1.0,
    this.secondaryFont = defaultSubtitleFont,
    this.secondaryScale = 0.9,
    this.secondaryColor = 0xFFE7A8,
    this.secondaryOpacity = 0.95,
    this.cacheMode = 'auto',
    this.cacheSeconds = 60,
    this.cacheMemoryMb = 100,
    this.strategy = PlaybackStrategy.auto,
    this.batteryStrategy = BatteryStrategy.same,
    Set<VideoCodec>? disabledCodecs,
    this.audioQuality = AudioQuality.best,
    this.dubbedAudio = DubbedAudio.original,
    this.audioDevice = 'auto',
    this.videoSync = VideoSync.audio,
    this.upscaling = Upscaling.off,
    this.hdr = HdrPreference.auto,
    this.maxHeight = 0,
    this.playOrder = PlayOrder.pause,
    this.defaultSpeed = 1.0,
    this.speeds = defaultSpeeds,
    this.defaultVolume = 100,
    this.volumeMax = 100,
    this.subtitleMode = SubtitleMode.off,
    this.subtitleLanguage = SubtitleLanguage.auto,
    this.subtitleOriginal = false,
    this.secondarySubtitleLanguage = interfaceSubtitle,
    this.knownLanguages = const [],
    this.subtitleBorder = 3,
    this.subtitleBackground = false,
    this.subtitleBold = false,
    this.pauseEachLine = false,
    this.blurSecondary = false,
    this.pipSubtitles = true,
    this.miniPlayerSubtitles = true,
    this.sponsorBlock = false,
    this.returnDislike = false,
    this.decoderAdapter = '',
    this.deArrowTitles = false,
    this.deArrowThumbnails = false,
    this.sponsorCategories = defaultSponsorCategories,
    this.sponsorNotice = true,
    this.sponsorCut = false,
    this.cachePath,
    this.cacheLimitGb,
    this.mpvConf = '',
    this.decoderResults = const {},
    this.libassSubtitles = false,
    this.proxyMode = ProxyMode.system,
    this.proxyAddress = '',
    this.dnsServer = '',
    this.dnsCustomUrl = '',
    this.certificateRoots = 'mozilla',
    this.caRestrict = 'off',
    this.caRestrictCustom = '',
    this.postQuantum = 'prefer',
    this.ipVersion = 'auto',
    this.signInWhenBlocked = false,
    this.playbackSource = PlaybackSource.youtube,
    this.relayFallback = true,
    this.skipSilence = false,
    this.mixWithOthers = false,
    this.volumeBalance = 0,
    this.pipedServer = '',
    this.invidiousServer = '',
    this.directRendering = 'auto',
    this.autosync = 0,
    this.audioFilter = '',
    this.picture = const {},
    this.audioDelayMs = 0,
  }) : chosenCodecs = disabledCodecs;

  factory PlayerSettings.fromJson(Object? raw) {
    if (raw is! Map) {
      return const PlayerSettings()
          .copyWith(cacheMemoryMb: defaultBufferMb, libassSubtitles: Platform.isIOS);
    }
    String choice(String key, Set<String> allowed, String fallback) {
      final value = raw[key]?.toString();
      return allowed.contains(value) ? value! : fallback;
    }

    int number(String key, int fallback, int min, int max) {
      final value = raw[key];
      final parsed = value is num ? value.toInt() : int.tryParse(value?.toString() ?? '');
      if (parsed == null || parsed < min) return fallback;
      return parsed.clamp(min, max);
    }

    double decimal(String key, double fallback, double min, double max) {
      final value = raw[key];
      final parsed = value is num ? value.toDouble() : double.tryParse(value?.toString() ?? '');
      return parsed == null ? fallback : parsed.clamp(min, max);
    }

    final results = <String, DecoderStatus>{};
    // Earlier builds kept custom options as a map.
    var conf = raw['mpvConf'] is String ? raw['mpvConf'] as String : '';
    if (conf.isEmpty && raw['customOptions'] is Map) {
      conf = [
        for (final entry in (raw['customOptions'] as Map).entries) '${entry.key}=${entry.value}'
      ].join('\n');
    }
    if (conf.length > 200000) conf = '';
    final picture = <String, int>{};
    if (raw['picture'] is Map) {
      for (final (key, _) in pictureProperties) {
        final value = (raw['picture'] as Map)[key];
        if (value is num && value != 0) {
          picture[key] = value.toInt().clamp(-pictureLimit(key), pictureLimit(key));
        }
      }
    }
    final filter = raw['audioFilter']?.toString() ?? '';
    if (raw['decoderResults'] is Map) {
      for (final entry in (raw['decoderResults'] as Map).entries) {
        final codec = entry.key.toString().toLowerCase();
        final status = DecoderStatus.fromJson(entry.value);
        if (DecoderStatus.codecs.contains(codec) && status != null) results[codec] = status;
      }
    }
    final speeds = raw['speeds'] is List
        ? ((raw['speeds'] as List)
            .whereType<num>()
            .map((s) => s.toDouble())
            .where((s) => s >= 0.1 && s <= 8)
            .toSet()
            .toList()
          ..sort())
        : defaultSpeeds;
    final categories = raw['sponsorCategories'] is List
        ? (raw['sponsorCategories'] as List)
            .map((c) => c.toString())
            .where(sponsorCategoryNames.containsKey)
            .toSet()
        : defaultSponsorCategories;
    // Builds before the format policy saved a preferred `codec`: "any" and a
    // switched-off codec selection meant best quality, the rest automatic.
    final strategy = raw.containsKey('strategy')
        ? _enumByName(PlaybackStrategy.values, raw['strategy'], PlaybackStrategy.auto)
        : raw['codec'] == 'any' || raw['autoSelectCodec'] == false
            ? PlaybackStrategy.quality
            : PlaybackStrategy.auto;
    final disabled = raw['disabledCodecs'] is List
        ? {for (final name in raw['disabledCodecs'] as List) VideoCodec.byName(name)}
            .whereType<VideoCodec>()
            .toSet()
        : null;
    // A file that disables every codec YouTube plays would play nothing.
    if (disabled != null && !VideoCodec.playableWithout(disabled)) disabled.remove(VideoCodec.h264);
    // Builds before the play order menu had an autoplay switch.
    // Builds before playOrderDefault 2 saved 自动连播 as the default even
    // when untouched; the default is now to stop at the end.
    final savedOrder = raw.containsKey('playOrder')
        ? _enumByName(PlayOrder.values, raw['playOrder'], PlayOrder.pause)
        : raw['autoplayNext'] == false
            ? PlayOrder.pause
            : PlayOrder.autoPlayRelated;
    final playOrder = raw['playOrderDefault'] != 2 && savedOrder == PlayOrder.autoPlayRelated
        ? PlayOrder.pause
        : savedOrder;
    final path = raw['cachePath']?.toString();
    final device = raw['audioDevice']?.toString() ?? 'auto';
    final bufferVersion = raw['bufferDefaults'] is int ? raw['bufferDefaults'] as int : 1;
    final oldBuffer = bufferVersion < 2;
    final savedBuffer = raw['cacheMemoryMb'];
    final loaded = PlayerSettings(
      hwdec: validHwdec(_withoutRetired(raw['hwdec'], Platform.operatingSystem)) ?? 'auto-safe',
      scale: choice('scale', {'spline36', 'bilinear', 'lanczos', 'ewa_lanczossharp'}, 'spline36'),
      deband: raw['deband'] == true,
      interpolation: raw['interpolation'] == true,
      subtitleScale: decimal('subtitleScale', 1.0, 0.5, 3.0),
      subtitlePosition: number('subtitlePosition', 100, 0, 100),
      subtitleFont:
          raw.containsKey('subtitleFont') ? cleanFont(raw['subtitleFont']) : defaultSubtitleFont,
      subtitleColor: number('subtitleColor', 0xFFFFFF, 0, 0xFFFFFF),
      subtitleOpacity: decimal('subtitleOpacity', 1.0, 0.1, 1.0),
      secondaryFont:
          raw.containsKey('secondaryFont') ? cleanFont(raw['secondaryFont']) : defaultSubtitleFont,
      // 0.8 was the default before it grew to 0.9, too small to read;
      // from subtitleStyleVersion 2 on, a saved 0.8 was chosen.
      secondaryScale: raw['secondaryScale'] == 0.8 && raw['subtitleStyleVersion'] != 2
          ? 0.9
          : decimal('secondaryScale', 0.9, 0.5, 3.0),
      secondaryColor: number('secondaryColor', 0xFFE7A8, 0, 0xFFFFFF),
      secondaryOpacity: decimal('secondaryOpacity', 0.95, 0.1, 1.0),
      cacheMode: choice('cacheMode', {'auto', 'yes', 'no'}, 'auto'),
      // Builds before bufferDefaults 2 saved 30 s / 64 MB even when untouched;
      // those move to the larger defaults that ride out network hiccups.
      cacheSeconds:
          oldBuffer && raw['cacheSeconds'] == 30 ? 60 : number('cacheSeconds', 60, 1, 600),
      // Builds before bufferDefaults 3 saved mpv's 150 MB even when
      // untouched; it now uses less memory, less still on phones and TVs.
      // Before bufferDefaults 4 iPhones and iPads saved the computers' 100
      // MB, and devices with little memory the phones' 64 MB.
      cacheMemoryMb: (oldBuffer && savedBuffer == 64) ||
              (bufferVersion < 3 && savedBuffer == 150) ||
              (bufferVersion < 4 &&
                  ((savedBuffer == 100 && smallMemory) || (savedBuffer == 64 && lowMemory)))
          ? defaultBufferMb
          : number('cacheMemoryMb', defaultBufferMb, 16, 1024),
      strategy: strategy,
      batteryStrategy:
          _enumByName(BatteryStrategy.values, raw['batteryStrategy'], BatteryStrategy.same),
      disabledCodecs: disabled,
      audioQuality: _enumByName(AudioQuality.values, raw['audioQuality'], AudioQuality.best),
      dubbedAudio: _enumByName(DubbedAudio.values, raw['dubbedAudio'], DubbedAudio.original),
      audioDevice: device.isEmpty || device.length > 200 || device.contains(RegExp(r'[\r\n]'))
          ? 'auto'
          : device,
      videoSync: _enumByName(VideoSync.values, raw['videoSync'], VideoSync.audio),
      upscaling: _enumByName(Upscaling.values, raw['upscaling'], Upscaling.off),
      hdr: _enumByName(HdrPreference.values, raw['hdr'], HdrPreference.auto),
      maxHeight: raw['maxHeight'] is int &&
              (raw['maxHeight'] as int) >= 0 &&
              (raw['maxHeight'] as int) <= 4320
          ? raw['maxHeight'] as int
          : 0,
      playOrder: playOrder,
      defaultSpeed: decimal('defaultSpeed', 1.0, 0.1, 8),
      speeds: speeds.isEmpty ? defaultSpeeds : speeds,
      defaultVolume: number('defaultVolume', 100, 0, 100),
      volumeMax: number('volumeMax', 100, 100, 200),
      subtitleMode: _enumByName(SubtitleMode.values, raw['subtitleMode'], SubtitleMode.off),
      // Saved under a new key since 跟随界面语言 came; 简体中文优先, the
      // default before it, saved under the old one now follows too.
      subtitleLanguage: raw.containsKey('subtitleLanguageV2') || raw['subtitleLanguage'] != 'zh'
          ? SubtitleLanguage.byName(raw['subtitleLanguageV2'] ?? raw['subtitleLanguage']) ??
              SubtitleLanguage.auto
          : SubtitleLanguage.auto,
      subtitleOriginal: raw['subtitleOriginal'] == true,
      // Saved under a new key since the interface's language became the
      // default; none, the default before it, follows it too.
      secondarySubtitleLanguage: switch (raw['secondarySubtitleLanguageV2'] ??
          (raw['secondarySubtitleLanguage'] == '' ? null : raw['secondarySubtitleLanguage'])) {
        null => interfaceSubtitle,
        originalSubtitle => originalSubtitle,
        interfaceSubtitle => interfaceSubtitle,
        final saved => TranslationLanguage.maybeByCode(saved)?.code ?? '',
      },
      knownLanguages: raw['knownLanguages'] is List
          ? [
              for (final code in (raw['knownLanguages'] as List).whereType<String>())
                if (TranslationLanguage.maybeByCode(code) != null) code
            ]
          : const [],
      subtitleBorder: decimal('subtitleBorder', 3, 0, 8),
      subtitleBackground: raw['subtitleBackground'] == true,
      subtitleBold: raw['subtitleBold'] == true,
      pauseEachLine: raw['pauseEachLine'] == true,
      blurSecondary: raw['blurSecondary'] == true,
      pipSubtitles: raw['pipSubtitles'] != false,
      miniPlayerSubtitles: raw['miniPlayerSubtitles'] != false,
      sponsorBlock: raw['sponsorBlock'] == true,
      returnDislike: raw['returnDislike'] == true,
      decoderAdapter: raw['decoderAdapter']?.toString() ?? '',
      deArrowTitles: raw['deArrowTitles'] == true,
      deArrowThumbnails: raw['deArrowThumbnails'] == true,
      sponsorCategories: categories,
      sponsorNotice: raw['sponsorNotice'] != false,
      relayFallback: raw['relayFallback'] != false,
      skipSilence: raw['skipSilence'] == true,
      mixWithOthers: raw['mixWithOthers'] == true,
      volumeBalance:
          raw['volumeBalance'] is num ? (raw['volumeBalance'] as num).round().clamp(0, 100) : 0,
      sponsorCut: raw['sponsorCut'] == true,
      cachePath: path != null && path.trim().isNotEmpty ? path : null,
      cacheLimitGb: raw['cacheLimitGb'] == null ? null : number('cacheLimitGb', 1, 1, 100),
      mpvConf: conf,
      decoderResults: results,
      // Always on iOS: Flutter's subtitles over the video's platform view
      // leave ghosts of earlier lines there.
      libassSubtitles:
          raw['libassSubtitles'] == true || (Platform.isIOS && !raw.containsKey('libassSubtitles')),
      proxyMode: _enumByName(ProxyMode.values, raw['proxyMode'], ProxyMode.system),
      proxyAddress: NetworkProxy.normalize(raw['proxyAddress']?.toString() ?? '') ?? '',
      dnsServer: raw['dnsServer']?.toString() ?? '',
      dnsCustomUrl: raw['dnsCustomUrl']?.toString() ?? '',
      // Before version 2, `system` was the default rather than a choice:
      // those settings move to Mozilla's list, which a root added to the
      // system cannot get into.
      certificateRoots: switch (raw['certificateRoots']) {
        'mozilla' || 'google' => raw['certificateRoots'] as String,
        'system' when raw['certificateRootsVersion'] == 2 => 'system',
        _ => 'mozilla',
      },
      caRestrict:
          CaRestrict.levels.contains(raw['caRestrict']) ? raw['caRestrict'] as String : 'off',
      caRestrictCustom: raw['caRestrictCustom']?.toString() ?? '',
      postQuantum: const ['off', 'require'].contains(raw['postQuantum'])
          ? raw['postQuantum'] as String
          : 'prefer',
      ipVersion:
          const ['ipv4', 'any'].contains(raw['ipVersion']) ? raw['ipVersion'] as String : 'auto',
      signInWhenBlocked: raw['signInWhenBlocked'] == true,
      // V2: the default became direct YouTube (2026-10-21); the old key held
      // the old default for everyone who never chose.
      playbackSource:
          _enumByName(PlaybackSource.values, raw['playbackSourceV2'], PlaybackSource.youtube),
      pipedServer: normalizePipedServer(raw['pipedServer']?.toString() ?? '') ?? '',
      invidiousServer: normalizePipedServer(raw['invidiousServer']?.toString() ?? '') ?? '',
      directRendering: choice('directRendering', {'auto', 'yes', 'no'}, 'auto'),
      autosync: number('autosync', 0, 0, 100),
      audioFilter: filter.length > 4000 || filter.contains(RegExp(r'[\r\n]')) ? '' : filter,
      picture: picture,
      audioDelayMs: number('audioDelayMs', 0, -5000, 5000),
    );
    // The same codecs as the automatic choice stay automatic.
    final chosen = loaded.chosenCodecs;
    return chosen != null ? loaded.withDisabledCodecs(chosen) : loaded;
  }

  /// Whether the device is a phone, tablet or TV, where the read-ahead
  /// cache stays small: each MB of it is memory the system may take back by
  /// closing the app in the background.
  static bool smallMemory = Platform.isAndroid || Platform.isIOS;

  /// A phone, tablet or TV with 3 GB of memory or less, where even 64 MB
  /// is much ([DeviceMemory.low]).
  static bool lowMemory = smallMemory && DeviceMemory.low;

  /// 100 MB on computers, 40 s of 4K at YouTube's rates and minutes of
  /// 1080p (cache-secs stops it sooner there); 64 MB on phones and TVs, 32
  /// MB on those with little memory. The cache of what was played is a
  /// quarter of it.
  static int get defaultBufferMb => lowMemory
      ? 32
      : smallMemory
          ? 64
          : 100;

  final String hwdec;
  final String scale;
  final bool deband;
  final bool interpolation;
  final double subtitleScale;
  final int subtitlePosition;

  /// The main subtitle's font family (empty: the default), color
  /// (0xRRGGBB) and opacity (0.1 to 1); [subtitleScale] is its size.
  final String subtitleFont;
  final int subtitleColor;
  final double subtitleOpacity;

  /// The same for the secondary subtitle (双语字幕), drawn above the main.
  /// libmpv has no separate style for it, so these apply only while the
  /// interface draws subtitles.
  final String secondaryFont;
  final double secondaryScale;
  final int secondaryColor;
  final double secondaryOpacity;
  final String cacheMode;
  final int cacheSeconds;
  final int cacheMemoryMb;
  final PlaybackStrategy strategy;

  /// The strategy on battery ([BatteryStrategy.same]: [strategy]).
  final BatteryStrategy batteryStrategy;

  /// Whether the device runs on battery or saves power now; set by the app
  /// (Power.saving), false in tests.
  static bool Function() onBattery = () => false;

  /// Whether [batteryStrategy] is followed now: on battery, with a
  /// strategy of its own for battery.
  bool get batteryRules => batteryStrategy.strategy != null && onBattery();

  /// The strategy playing follows now: [batteryStrategy]'s on battery.
  PlaybackStrategy get strategyNow => batteryRules ? batteryStrategy.strategy! : strategy;

  /// The codecs the user chose to disable; null leaves them to Lumtub.
  final Set<VideoCodec>? chosenCodecs;

  /// Codecs no strategy may pick, whatever the video offers: the user's
  /// choice, or else [automaticCodecs].
  Set<VideoCodec> get disabledCodecs => chosenCodecs ?? automaticCodecs;

  /// The codecs disabled for the user: VP9 and AV1 unless this PC decodes
  /// them in hardware, so playback stays light. Above 1080p, which H.264
  /// cannot reach, VP9 stays enabled even in software.
  Set<VideoCodec> get automaticCodecs {
    bool hardware(String key) => hwdec != 'no' && (decoderResults[key]?.isHardware ?? false);
    final off = {if (!hardware('av1')) VideoCodec.av1, if (!hardware('vp9')) VideoCodec.vp9};
    if (maxHeight > 1080 && off.length == 2) off.remove(VideoCodec.vp9);
    return off;
  }

  /// Whether the user chose the codecs rather than Lumtub.
  bool get codecsChosen => chosenCodecs != null;

  /// These settings with [disabled] disabled: the user's choice, or back to
  /// the automatic one when it is the same.
  PlayerSettings withDisabledCodecs(Set<VideoCodec> disabled) =>
      _sameCodecs(disabled, copyWith(automaticCodecs: true).automaticCodecs)
          ? copyWith(automaticCodecs: true)
          : copyWith(disabledCodecs: disabled);

  static bool _sameCodecs(Set<VideoCodec> a, Set<VideoCodec> b) =>
      a.length == b.length && a.containsAll(b);
  final AudioQuality audioQuality;
  final DubbedAudio dubbedAudio;

  /// The language of the dub to play, as YouTube starts its audio language
  /// codes (`zh`, `it`), the first subtitle language's or else the
  /// interface's; empty when [dubbedAudio] keeps the original.
  String get dubLanguage =>
      dubbedAudio == DubbedAudio.original ? '' : subtitleLanguage.translation.code.split('-').first;

  /// mpv's `audio-device` name, or `auto` for the Windows default.
  final String audioDevice;
  final VideoSync videoSync;
  final Upscaling upscaling;
  final HdrPreference hdr;

  /// Highest video height to request, or 0 for no limit.
  final int maxHeight;
  final PlayOrder playOrder;
  final double defaultSpeed;
  final List<double> speeds;

  /// Volume when Lumtub starts, 0–100.
  final int defaultVolume;

  /// Highest volume allowed; above 100 boosts quiet videos.
  final int volumeMax;
  final SubtitleMode subtitleMode;
  final SubtitleLanguage subtitleLanguage;

  /// The first subtitle in the language the video is spoken in rather than
  /// [subtitleLanguage].
  final bool subtitleOriginal;

  /// The TranslationLanguage code of the subtitle shown above the main
  /// one when a video opens; empty for none.
  /// [secondarySubtitleLanguage] for the video's own subtitle in its own
  /// language, uploaded or automatic.
  static const originalSubtitle = 'original';

  /// [secondarySubtitleLanguage] for the interface's language, the default.
  static const interfaceSubtitle = 'interface';
  final String secondarySubtitleLanguage;

  /// TranslationLanguage codes of the languages the user understands, for
  /// [SubtitleMode.foreign]; empty for [understood]'s default.
  final List<String> knownLanguages;

  /// The languages a video is left without subtitles in under
  /// [SubtitleMode.foreign]: [knownLanguages], else the interface's and
  /// the first subtitle's.
  List<String> get understood => knownLanguages.isNotEmpty
      ? knownLanguages
      : {interfaceTranslationLanguage.code, subtitleLanguage.translation.code}.toList();

  /// The language [secondarySubtitleLanguage] names, null for none or the
  /// video's own.
  TranslationLanguage? get secondaryTarget => secondarySubtitleLanguage == interfaceSubtitle
      ? interfaceTranslationLanguage
      : TranslationLanguage.maybeByCode(secondarySubtitleLanguage);
  final double subtitleBorder;
  final bool subtitleBackground;
  final bool subtitleBold;

  /// Playback pauses as each subtitle line ends (学外语).
  final bool pauseEachLine;

  /// The second subtitle, a translation, is blurred until asked for.
  final bool blurSecondary;

  /// Subtitles show in the picture-in-picture window.
  final bool pipSubtitles;

  /// Subtitles show in the in-app mini player.
  final bool miniPlayerSubtitles;

  /// Skip segments marked on SponsorBlock. Off by default because it asks a
  /// third-party server, even if only by an anonymous hash prefix.
  final bool sponsorBlock;

  /// Shows Return YouTube Dislike's estimate of the dislikes.
  final bool returnDislike;

  /// The graphics adapter and driver [decoderResults] were measured on.
  final String decoderAdapter;

  /// DeArrow's titles and thumbnails in place of YouTube's.
  final bool deArrowTitles;
  final bool deArrowThumbnails;
  final Set<String> sponsorCategories;
  final bool sponsorNotice;

  /// Leave the chosen segments out of downloaded files, at keyframes.
  final bool sponsorCut;
  final String? cachePath;
  final int? cacheLimitGb;

  /// Extra libmpv options in mpv.conf syntax, applied after all others.
  final String mpvConf;
  final Map<String, DecoderStatus> decoderResults;

  /// libmpv draws subtitles itself (libass), so the mpv subtitle options
  /// apply; off, Flutter draws them over the video. Switches at once.
  final bool libassSubtitles;

  /// How yt-dlp, libmpv and the app reach YouTube.
  final ProxyMode proxyMode;

  /// The proxy for [ProxyMode.custom], such as `127.0.0.1:7890`.
  final String proxyAddress;

  /// 加密 DNS: a [DnsServer] id, `custom` for [dnsCustomUrl], or `''` for
  /// the system resolver.
  final String dnsServer;
  final String dnsCustomUrl;

  /// The certificate authorities the app's HTTPS trusts: `mozilla` (the
  /// default), `google` or `system` (the system's store, roots added to it
  /// included, and no key pinning for Google's hosts).
  final String certificateRoots;

  /// 限制 CA 信任范围: a [CaRestrict.levels] entry; with `custom`, the
  /// codes in [caRestrictCustom].
  final String caRestrict;
  final String caRestrictCustom;

  /// The countries whose certificate authorities are refused.
  List<String> get restrictedCountries => CaRestrict.countries(caRestrict, caRestrictCustom);

  /// The post-quantum key exchange on the core's connections: 'prefer',
  /// 'off' or 'require'.
  final String postQuantum;

  /// When yt-dlp connects over IPv4 only (`--force-ipv4`): 'auto' when
  /// IPv6 does not reach YouTube (checked at start), 'ipv4' always, 'any'
  /// never. For networks whose IPv6 addresses go nowhere and make each run
  /// wait for a time-out.
  final String ipVersion;

  /// Whether a video YouTube refuses as from a bot is asked once more with
  /// the browser sign-in's cookies (off by default): YouTube then knows the
  /// account watched it, and an account used often from a shared address
  /// may be flagged too.
  final bool signInWhenBlocked;

  /// Where playback streams come from: YouTube directly by default.
  final PlaybackSource playbackSource;

  /// Play from public Piped or Invidious servers when YouTube refuses a
  /// video, which tells them what is watched.
  final bool relayFallback;

  /// Skip silent stretches by playing them faster.
  final bool skipSilence;

  /// iOS: play along with other apps' sound instead of stopping it. iOS
  /// then leaves Lumtub out of Now Playing (Lock Screen, Dynamic Island).
  final bool mixWithOthers;

  /// 音量平衡 strength, 0 (off) to 100; see [VolumeBalance].
  final int volumeBalance;

  /// The Piped API server for [PlaybackSource.pipedCustom].
  final String pipedServer;

  /// The Invidious instance for [PlaybackSource.invidiousCustom].
  final String invidiousServer;

  /// `--vd-lavc-dr`: auto, yes or no.
  final String directRendering;

  /// `--autosync`; 0 turns it off.
  final int autosync;

  /// `--af`, such as a loudness filter; empty for none.
  final String audioFilter;

  /// Brightness, contrast, saturation, gamma and hue, -100 to 100.
  final Map<String, int> picture;
  final int audioDelayMs;

  /// The usable lines of [mpvConf].
  Map<String, String> get customOptions => parseMpvConf(mpvConf).$1;

  static const defaultSponsorCategories = {'sponsor', 'selfpromo', 'interaction'};

  /// Whether a finished video is followed by another one.
  bool get autoplayNext => playOrder != PlayOrder.pause && playOrder != PlayOrder.singleCycle;

  PlayerSettings copyWith({
    String? hwdec,
    String? scale,
    bool? deband,
    bool? interpolation,
    double? subtitleScale,
    int? subtitlePosition,
    String? subtitleFont,
    int? subtitleColor,
    double? subtitleOpacity,
    String? secondaryFont,
    double? secondaryScale,
    int? secondaryColor,
    double? secondaryOpacity,
    String? cacheMode,
    int? cacheSeconds,
    int? cacheMemoryMb,
    PlaybackStrategy? strategy,
    BatteryStrategy? batteryStrategy,
    Set<VideoCodec>? disabledCodecs,
    AudioQuality? audioQuality,
    DubbedAudio? dubbedAudio,
    String? audioDevice,
    VideoSync? videoSync,
    Upscaling? upscaling,
    HdrPreference? hdr,
    int? maxHeight,
    PlayOrder? playOrder,
    double? defaultSpeed,
    List<double>? speeds,
    int? defaultVolume,
    int? volumeMax,
    SubtitleMode? subtitleMode,
    SubtitleLanguage? subtitleLanguage,
    bool? subtitleOriginal,
    String? secondarySubtitleLanguage,
    List<String>? knownLanguages,
    double? subtitleBorder,
    bool? subtitleBackground,
    bool? subtitleBold,
    bool? pauseEachLine,
    bool? blurSecondary,
    bool? pipSubtitles,
    bool? miniPlayerSubtitles,
    bool? sponsorBlock,
    bool? returnDislike,
    bool automaticCodecs = false,
    String? decoderAdapter,
    bool? deArrowTitles,
    bool? deArrowThumbnails,
    Set<String>? sponsorCategories,
    bool? sponsorNotice,
    bool? sponsorCut,
    String? cachePath,
    bool clearCachePath = false,
    int? cacheLimitGb,
    bool clearCacheLimit = false,
    String? mpvConf,
    Map<String, DecoderStatus>? decoderResults,
    bool? libassSubtitles,
    ProxyMode? proxyMode,
    String? proxyAddress,
    String? dnsServer,
    String? dnsCustomUrl,
    String? certificateRoots,
    String? caRestrict,
    String? caRestrictCustom,
    String? postQuantum,
    String? ipVersion,
    bool? signInWhenBlocked,
    PlaybackSource? playbackSource,
    bool? relayFallback,
    bool? skipSilence,
    bool? mixWithOthers,
    int? volumeBalance,
    String? pipedServer,
    String? invidiousServer,
    String? directRendering,
    int? autosync,
    String? audioFilter,
    Map<String, int>? picture,
    int? audioDelayMs,
  }) =>
      PlayerSettings(
        hwdec: hwdec ?? this.hwdec,
        scale: scale ?? this.scale,
        deband: deband ?? this.deband,
        interpolation: interpolation ?? this.interpolation,
        subtitleScale: subtitleScale ?? this.subtitleScale,
        subtitlePosition: subtitlePosition ?? this.subtitlePosition,
        subtitleFont: subtitleFont ?? this.subtitleFont,
        subtitleColor: subtitleColor ?? this.subtitleColor,
        subtitleOpacity: subtitleOpacity ?? this.subtitleOpacity,
        secondaryFont: secondaryFont ?? this.secondaryFont,
        secondaryScale: secondaryScale ?? this.secondaryScale,
        secondaryColor: secondaryColor ?? this.secondaryColor,
        secondaryOpacity: secondaryOpacity ?? this.secondaryOpacity,
        cacheMode: cacheMode ?? this.cacheMode,
        cacheSeconds: cacheSeconds ?? this.cacheSeconds,
        cacheMemoryMb: cacheMemoryMb ?? this.cacheMemoryMb,
        strategy: strategy ?? this.strategy,
        batteryStrategy: batteryStrategy ?? this.batteryStrategy,
        disabledCodecs: automaticCodecs ? null : disabledCodecs ?? chosenCodecs,
        audioQuality: audioQuality ?? this.audioQuality,
        dubbedAudio: dubbedAudio ?? this.dubbedAudio,
        audioDevice: audioDevice ?? this.audioDevice,
        videoSync: videoSync ?? this.videoSync,
        upscaling: upscaling ?? this.upscaling,
        hdr: hdr ?? this.hdr,
        maxHeight: maxHeight ?? this.maxHeight,
        playOrder: playOrder ?? this.playOrder,
        defaultSpeed: defaultSpeed ?? this.defaultSpeed,
        speeds: speeds ?? this.speeds,
        defaultVolume: defaultVolume ?? this.defaultVolume,
        volumeMax: volumeMax ?? this.volumeMax,
        subtitleMode: subtitleMode ?? this.subtitleMode,
        subtitleLanguage: subtitleLanguage ?? this.subtitleLanguage,
        subtitleOriginal: subtitleOriginal ?? this.subtitleOriginal,
        secondarySubtitleLanguage: secondarySubtitleLanguage ?? this.secondarySubtitleLanguage,
        knownLanguages: knownLanguages ?? this.knownLanguages,
        subtitleBorder: subtitleBorder ?? this.subtitleBorder,
        subtitleBackground: subtitleBackground ?? this.subtitleBackground,
        subtitleBold: subtitleBold ?? this.subtitleBold,
        pauseEachLine: pauseEachLine ?? this.pauseEachLine,
        blurSecondary: blurSecondary ?? this.blurSecondary,
        pipSubtitles: pipSubtitles ?? this.pipSubtitles,
        miniPlayerSubtitles: miniPlayerSubtitles ?? this.miniPlayerSubtitles,
        sponsorBlock: sponsorBlock ?? this.sponsorBlock,
        returnDislike: returnDislike ?? this.returnDislike,
        decoderAdapter: decoderAdapter ?? this.decoderAdapter,
        deArrowTitles: deArrowTitles ?? this.deArrowTitles,
        deArrowThumbnails: deArrowThumbnails ?? this.deArrowThumbnails,
        sponsorCategories: sponsorCategories ?? this.sponsorCategories,
        sponsorNotice: sponsorNotice ?? this.sponsorNotice,
        sponsorCut: sponsorCut ?? this.sponsorCut,
        cachePath: clearCachePath ? null : cachePath ?? this.cachePath,
        cacheLimitGb: clearCacheLimit ? null : cacheLimitGb ?? this.cacheLimitGb,
        mpvConf: mpvConf ?? this.mpvConf,
        decoderResults: decoderResults ?? this.decoderResults,
        libassSubtitles: libassSubtitles ?? this.libassSubtitles,
        proxyMode: proxyMode ?? this.proxyMode,
        proxyAddress: proxyAddress ?? this.proxyAddress,
        dnsServer: dnsServer ?? this.dnsServer,
        dnsCustomUrl: dnsCustomUrl ?? this.dnsCustomUrl,
        certificateRoots: certificateRoots ?? this.certificateRoots,
        caRestrict: caRestrict ?? this.caRestrict,
        caRestrictCustom: caRestrictCustom ?? this.caRestrictCustom,
        postQuantum: postQuantum ?? this.postQuantum,
        ipVersion: ipVersion ?? this.ipVersion,
        signInWhenBlocked: signInWhenBlocked ?? this.signInWhenBlocked,
        playbackSource: playbackSource ?? this.playbackSource,
        relayFallback: relayFallback ?? this.relayFallback,
        skipSilence: skipSilence ?? this.skipSilence,
        mixWithOthers: mixWithOthers ?? this.mixWithOthers,
        volumeBalance: volumeBalance ?? this.volumeBalance,
        pipedServer: pipedServer ?? this.pipedServer,
        invidiousServer: invidiousServer ?? this.invidiousServer,
        directRendering: directRendering ?? this.directRendering,
        autosync: autosync ?? this.autosync,
        audioFilter: audioFilter ?? this.audioFilter,
        picture: picture ?? this.picture,
        audioDelayMs: audioDelayMs ?? this.audioDelayMs,
      );

  Map<String, dynamic> toJson() => {
        'hwdec': hwdec,
        'scale': scale,
        'deband': deband,
        'interpolation': interpolation,
        'subtitleScale': subtitleScale,
        'subtitlePosition': subtitlePosition,
        'subtitleFont': subtitleFont,
        'subtitleColor': subtitleColor,
        'subtitleOpacity': subtitleOpacity,
        'secondaryFont': secondaryFont,
        'secondaryScale': secondaryScale,
        'secondaryColor': secondaryColor,
        'secondaryOpacity': secondaryOpacity,
        'cacheMode': cacheMode,
        'cacheSeconds': cacheSeconds,
        'cacheMemoryMb': cacheMemoryMb,
        'bufferDefaults': 4,
        'subtitleStyleVersion': 2,
        'strategy': strategy.name,
        'batteryStrategy': batteryStrategy.name,
        'disabledCodecs': chosenCodecs == null
            ? null
            : [
                for (final c in VideoCodec.values)
                  if (chosenCodecs!.contains(c)) c.name
              ],
        'audioQuality': audioQuality.name,
        'dubbedAudio': dubbedAudio.name,
        'audioDevice': audioDevice,
        'videoSync': videoSync.name,
        'upscaling': upscaling.name,
        'hdr': hdr.name,
        'maxHeight': maxHeight,
        'playOrder': playOrder.name,
        'playOrderDefault': 2,
        'defaultSpeed': defaultSpeed,
        'speeds': speeds,
        'defaultVolume': defaultVolume,
        'volumeMax': volumeMax,
        'subtitleMode': subtitleMode.name,
        'subtitleLanguageV2': subtitleLanguage.name,
        'subtitleOriginal': subtitleOriginal,
        'secondarySubtitleLanguageV2': secondarySubtitleLanguage,
        'knownLanguages': knownLanguages,
        'subtitleBorder': subtitleBorder,
        'subtitleBackground': subtitleBackground,
        'subtitleBold': subtitleBold,
        'pauseEachLine': pauseEachLine,
        'blurSecondary': blurSecondary,
        'pipSubtitles': pipSubtitles,
        'miniPlayerSubtitles': miniPlayerSubtitles,
        'sponsorBlock': sponsorBlock,
        'returnDislike': returnDislike,
        'decoderAdapter': decoderAdapter,
        'deArrowTitles': deArrowTitles,
        'deArrowThumbnails': deArrowThumbnails,
        'sponsorCategories': sponsorCategories.toList(),
        'sponsorNotice': sponsorNotice,
        'sponsorCut': sponsorCut,
        if (cachePath != null) 'cachePath': cachePath,
        if (cacheLimitGb != null) 'cacheLimitGb': cacheLimitGb,
        'mpvConf': mpvConf,
        'libassSubtitles': libassSubtitles,
        'proxyMode': proxyMode.name,
        'proxyAddress': proxyAddress,
        'dnsServer': dnsServer,
        'dnsCustomUrl': dnsCustomUrl,
        'certificateRoots': certificateRoots,
        'certificateRootsVersion': 2,
        'caRestrict': caRestrict,
        'caRestrictCustom': caRestrictCustom,
        'postQuantum': postQuantum,
        'ipVersion': ipVersion,
        'signInWhenBlocked': signInWhenBlocked,
        'playbackSourceV2': playbackSource.name,
        'relayFallback': relayFallback,
        'skipSilence': skipSilence,
        'mixWithOthers': mixWithOthers,
        'volumeBalance': volumeBalance,
        'pipedServer': pipedServer,
        'invidiousServer': invidiousServer,
        'directRendering': directRendering,
        'autosync': autosync,
        'audioFilter': audioFilter,
        'picture': picture,
        'audioDelayMs': audioDelayMs,
        'decoderResults': decoderResults.map((codec, status) => MapEntry(codec, status.toJson())),
      };

  /// Microsoft YaHei: on every Windows, with Chinese and Latin letters
  /// that read well over video.
  static const defaultSubtitleFont = 'Microsoft YaHei';

  /// The family name inside assets/fonts/NotoSansSC-Regular.ttf, which
  /// libmpv loads on iOS from the app's bundle.
  static const iosSubtitleFont = 'Noto Sans SC';

  /// [font] as libass should ask for it here: the default Windows font
  /// becomes the system's own Chinese font on macOS and Linux.
  /// The family libmpv draws subtitles with on Android at first, from the
  /// system fonts AndroidSubtitleFonts gathers; it changes with the text.
  static const androidSubtitleFont = 'Noto Sans CJK SC';

  /// [language] is the subtitle's: the default font then becomes one with
  /// that language's character forms, so Japanese kanji are not drawn as
  /// Chinese ones.
  static String fontForThisSystem(String font, {String language = ''}) {
    if (Platform.isAndroid) return androidSubtitleFont;
    // On iOS libmpv has the app's own fonts only (sub-font-provider none,
    // see LifecycleActions): Noto Sans SC, or the one AndroidSubtitleFonts
    // picks for the text.
    if (Platform.isIOS) return iosSubtitleFont;
    if (font != defaultSubtitleFont) return font;
    if (westernSubtitleLanguage(language)) return latinFontOn(Platform.operatingSystem);
    return defaultFontOn(Platform.operatingSystem, cjkFormOf(language),
        downloaded: downloadedCjkFamilies);
  }

  /// Whether [language] is known and neither Chinese, Japanese nor Korean:
  /// its subtitles are drawn in a Latin face, as a Chinese one draws
  /// ‘ ’ “ ” — … a character wide.
  static bool westernSubtitleLanguage(String language) =>
      language.isNotEmpty && cjkFormOf(language) == null && !isSimplifiedChineseTag(language);

  /// The default subtitle font on [system] for languages other than
  /// Chinese, Japanese and Korean, part of every install of that system
  /// (the system falls back to another font for scripts it lacks).
  static String latinFontOn(String system) => switch (system) {
        'windows' => 'Segoe UI',
        'macos' => 'Helvetica Neue',
        _ => 'Noto Sans',
      };

  /// The default subtitle font on [system] (Platform.operatingSystem) for
  /// text in [forms] (see cjkFormOf; null for simplified Chinese and every
  /// other language). Each is part of every install of that system; on
  /// Linux a font downloaded as a data pack ([downloaded]) stands in where
  /// the distribution has no Noto Sans CJK for it.
  static String defaultFontOn(String system, String? forms,
          {Map<String, String> downloaded = const {}}) =>
      switch ((system, forms)) {
        ('windows', 'ja') => 'Yu Gothic UI',
        ('windows', 'ko') => 'Malgun Gothic',
        ('windows', 'zh-Hant') => 'Microsoft JhengHei',
        ('windows', _) => defaultSubtitleFont,
        ('macos', 'ja') => 'Hiragino Sans',
        ('macos', 'ko') => 'Apple SD Gothic Neo',
        ('macos', 'zh-Hant') => 'PingFang TC',
        // macOS has PingFang, and no Noto fonts.
        ('macos', _) => 'PingFang SC',
        (_, final String forms) => downloaded[forms] ??
            'Noto Sans CJK ${const {'ja': 'JP', 'ko': 'KR', 'zh-Hant': 'TC'}[forms] ?? 'SC'}',
        _ => 'Noto Sans CJK SC',
      };

  /// These settings with the subtitle style of a fresh install.
  PlayerSettings withDefaultSubtitleStyle() {
    const d = PlayerSettings();
    return copyWith(
      subtitleScale: d.subtitleScale,
      subtitlePosition: d.subtitlePosition,
      subtitleFont: d.subtitleFont,
      subtitleColor: d.subtitleColor,
      subtitleOpacity: d.subtitleOpacity,
      secondaryFont: d.secondaryFont,
      secondaryScale: d.secondaryScale,
      secondaryColor: d.secondaryColor,
      secondaryOpacity: d.secondaryOpacity,
      subtitleBorder: d.subtitleBorder,
      subtitleBackground: d.subtitleBackground,
      subtitleBold: d.subtitleBold,
    );
  }

  /// [value] as a font family name, or empty when it is none: the name
  /// goes into mpv's options as it is.
  static String cleanFont(Object? value) {
    final name = value is String ? value.trim() : '';
    return name.length > 64 || name.contains(RegExp(r'[\x00-\x1f,;"]')) ? '' : name;
  }

  /// [rgb] (0xRRGGBB) at [opacity] as mpv's #AARRGGBB.
  static String mpvColor(int rgb, double opacity) =>
      '#${(opacity.clamp(0, 1) * 255).round().toRadixString(16).padLeft(2, '0')}${(rgb & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}'
          .toUpperCase();

  /// [value] if it is a comma list of decoders offered on this platform
  /// (or in [choices]), else null.
  static String? validHwdec(String? value, {List<(String, String)>? choices}) {
    if (value == null) return null;
    final known = {for (final (name, _) in choices ?? hwdecChoices) name};
    final parts = value.split(',').map((p) => p.trim()).where((p) => p.isNotEmpty).toList();
    if (parts.isEmpty ||
        parts.any((p) => !known.contains(p)) ||
        parts.toSet().length != parts.length) {
      return null;
    }
    return parts.join(',');
  }

  /// Why a custom option cannot be applied, or null when it can.
  static String? customOptionProblem(String key, String value) {
    // No '/': libmpv also takes `options/<name>` and `file-local-options/<name>`,
    // which would get past the names below.
    if (!RegExp(r'^[a-z0-9][a-z0-9_\-]*$').hasMatch(key)) return tr('Invalid option name');
    // libmpv reads '_' as '-' and takes list forms such as `<name>-append`.
    final name = key
        .replaceAll('_', '-')
        .replaceFirst(RegExp(r'-(set|append|add|pre|clr|remove|del|toggle)$'), '');
    if (_blockedOptions.contains(name) ||
        _blockedPrefixes.any(name.startsWith) ||
        _blockedPrefixes.any(key.replaceAll('_', '-').startsWith)) {
      return tr("Lumtub doesn't allow setting this option");
    }
    if (value.length > 500 || value.contains(RegExp(r'[\r\n;]'))) return tr('Invalid option value');
    return null;
  }

  static bool isSafeCustomOption(String key, String value) =>
      customOptionProblem(key, value) == null;
}

/// SponsorBlock's categories with the names shown for them.
final sponsorCategoryNames = {
  'sponsor': (tr('Sponsor'), tr('Paid promotions, paid referrals and direct ads')),
  'selfpromo': (
    tr('Self-promotion'),
    tr('Unpaid promotion: merch, donations or collaborator info')
  ),
  'interaction': (tr('Like and subscribe reminders'), tr('Reminders to like, subscribe or follow')),
  'intro': (tr('Intro'), tr('Intro animations and pause screens with no real content')),
  'outro': (tr('Outro'), tr('End credits, outro animations and next-episode previews')),
  'preview': (tr('Recaps & previews'), tr('Highlights or recap of the previous episode')),
  'music_offtopic': (tr('Music: non-music section'), tr('Non-music segments in music videos')),
  'filler': (tr('Off-topic chatter'), tr('Off-topic segments just for entertainment')),
};

class PlayerSettingsStore {
  PlayerSettingsStore(AppDirectories directories)
      : file = File('${directories.config.path}${Platform.pathSeparator}player_settings.json');
  final File file;

  Future<PlayerSettings> load() async {
    if (!await file.exists()) {
      return const PlayerSettings()
          .copyWith(cacheMemoryMb: PlayerSettings.defaultBufferMb, libassSubtitles: Platform.isIOS);
    }
    try {
      return PlayerSettings.fromJson(jsonDecode(await file.readAsString()));
    } catch (e) {
      await setBrokenFileAside(file, e);
      return const PlayerSettings()
          .copyWith(cacheMemoryMb: PlayerSettings.defaultBufferMb, libassSubtitles: Platform.isIOS);
    }
  }

  final _writes = WriteQueue();

  Future<void> save(PlayerSettings settings) {
    final text = jsonEncode(settings.toJson());
    return _writes.run(() => writeFileAtomic(file, text));
  }
}

/// The interface's language as a translation target.
TranslationLanguage get interfaceTranslationLanguage =>
    TranslationLanguage.ofTag(currentLanguage.tag) ?? TranslationLanguage.byCode('en');
