import 'dart:convert';
import 'dart:ffi' show Abi;
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ca_restrict.dart';
import 'package:lumtub/decoder_status.dart';
import 'package:lumtub/player_settings.dart';
import 'package:lumtub/subtitle_translation.dart';
import 'package:lumtub/video_codec.dart';

void main() {
  test('a strategy for battery takes over only on battery and is kept', () {
    addTearDown(() => PlayerSettings.onBattery = () => false);
    const plain = PlayerSettings(strategy: PlaybackStrategy.quality);
    final battery = plain.copyWith(batteryStrategy: BatteryStrategy.lowResource);
    PlayerSettings.onBattery = () => false;
    expect(plain.strategyNow, PlaybackStrategy.quality);
    expect(battery.strategyNow, PlaybackStrategy.quality);
    PlayerSettings.onBattery = () => true;
    expect(plain.strategyNow, PlaybackStrategy.quality);
    expect(battery.strategyNow, PlaybackStrategy.lowResource);
    final again = PlayerSettings.fromJson(jsonDecode(jsonEncode(battery.toJson())));
    expect(again.batteryStrategy, BatteryStrategy.lowResource);
    expect(PlayerSettings.fromJson(const {'batteryStrategy': 'nonsense'}).batteryStrategy,
        BatteryStrategy.same);
  });

  test('certificate authorities move from the old System default to Mozilla once', () {
    expect(PlayerSettings.fromJson(const {}).certificateRoots, 'mozilla');
    expect(
        PlayerSettings.fromJson(const {'certificateRoots': 'system'}).certificateRoots, 'mozilla');
    expect(
        PlayerSettings.fromJson(const {'certificateRoots': 'google'}).certificateRoots, 'google');
    final chosen = PlayerSettings.fromJson(const {'certificateRoots': 'mozilla'})
        .copyWith(certificateRoots: 'system');
    final saved = jsonDecode(jsonEncode(chosen.toJson())) as Map<String, dynamic>;
    expect(PlayerSettings.fromJson(saved).certificateRoots, 'system');
  });

  test('restricted CA trust reads its level and the user\'s own list', () {
    expect(PlayerSettings.fromJson(const {}).restrictedCountries, isEmpty);
    expect(PlayerSettings.fromJson(const {'caRestrict': 'nonsense'}).caRestrict, 'off');
    expect(PlayerSettings.fromJson(const {'caRestrict': 'core'}).restrictedCountries,
        containsAll(['CN', 'HK', 'MO', 'RU', 'KZ']));
    final all = PlayerSettings.fromJson(const {'caRestrict': 'all'}).restrictedCountries;
    expect(
        all.length, CaRestrict.core.length + CaRestrict.extended.length + CaRestrict.review.length);
    expect(all.toSet().length, all.length);
    final own = PlayerSettings.fromJson(
        const {'caRestrict': 'custom', 'caRestrictCustom': 'cn, hk;RU  china x tr'});
    expect(own.restrictedCountries, ['CN', 'HK', 'RU', 'TR']);
    final back =
        PlayerSettings.fromJson(jsonDecode(jsonEncode(own.toJson())) as Map<String, dynamic>);
    expect(back.restrictedCountries, own.restrictedCountries);
  });

  test('invalid persisted values return safe defaults', () {
    final settings = PlayerSettings.fromJson({
      'hwdec': 'unsafe',
      'cacheSeconds': -4,
      'subtitleScale': 99,
      'customOptions': {'vo': 'gpu-next', 'scale': 'lanczos'},
    });
    expect(settings.hwdec, 'auto-safe');
    expect(settings.cacheSeconds, 60);
    expect(settings.subtitleScale, 3.0);
    expect(settings.customOptions, {'scale': 'lanczos'});
  });

  test('custom option validation keeps media_kit output options private', () {
    expect(PlayerSettings.isSafeCustomOption('scale', 'lanczos'), isTrue);
    expect(PlayerSettings.isSafeCustomOption('vo', 'gpu-next'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('cache', 'yes; quit'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('ytdl-raw-options-append', 'exec=calc'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('ytdl-raw-options', 'ignore-config='), isFalse);
    expect(PlayerSettings.isSafeCustomOption('options/ytdl-raw-options', 'exec=calc'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('file-local-options/script', 'x.lua'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('ytdl_raw_options', 'exec=calc'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('script_opts', 'a=b'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('vo-set', 'gpu'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('ao-pcm-file', 'C:/x'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('stream-lavf-o-append', 'a=b'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('profile', 'fast'), isFalse);
    expect(PlayerSettings.isSafeCustomOption('vf-add', 'hflip'), isTrue);
    expect(PlayerSettings.isSafeCustomOption('deband_iterations', '2'), isTrue);
  });

  test('keeps only recorded results for supported codecs', () {
    final settings = PlayerSettings.fromJson({
      'decoderResults': {
        'vp9': {'kind': 'hardware', 'hwdec': 'd3d11va'},
        'av1': {'kind': 'software'},
        'hevc': {'kind': 'hardware', 'hwdec': 'd3d11va'},
      },
    });
    expect(settings.decoderResults,
        {'vp9': const DecoderStatus.hardware('d3d11va'), 'av1': const DecoderStatus.software()});
  });

  test('reads decoder results saved as text by earlier builds', () {
    final settings = PlayerSettings.fromJson({
      'decoderResults': {'h264': '尚未验证', 'vp9': 'd3d11va', 'av1': '软件解码已验证'},
    });
    expect(settings.decoderResults, {
      'h264': const DecoderStatus.unverified(),
      'vp9': const DecoderStatus.hardware('d3d11va'),
      'av1': const DecoderStatus.software(),
    });
  });

  test('decoder results survive a save and load round trip', () {
    const original =
        PlayerSettings(decoderResults: {'vp9': DecoderStatus.hardware('d3d11va-copy')});
    final restored = PlayerSettings.fromJson(jsonDecode(jsonEncode(original.toJson())));
    expect(restored.decoderResults, original.decoderResults);
  });

  test('quality limit and autoplay survive a round trip', () {
    const original = PlayerSettings(maxHeight: 720);
    final restored = PlayerSettings.fromJson(jsonDecode(jsonEncode(original.toJson())));
    expect(restored.maxHeight, 720);
    expect(restored.autoplayNext, isFalse);
  });

  test('quality limits outside 0 to 4320 fall back to automatic', () {
    expect(PlayerSettings.fromJson({'maxHeight': 9999}).maxHeight, 0);
    expect(PlayerSettings.fromJson({'maxHeight': 240}).maxHeight, 240);
    expect(PlayerSettings.fromJson({'maxHeight': '720'}).maxHeight, 0);
    expect(PlayerSettings.fromJson(const {}).autoplayNext, isFalse);
  });
  test('reads the switches of earlier builds', () {
    final settings = PlayerSettings.fromJson({'autoplayNext': false, 'autoSelectCodec': false});
    expect(settings.playOrder, PlayOrder.pause);
    expect(settings.strategy, PlaybackStrategy.quality);
  });

  test('saved codecs equal to the automatic ones stay automatic', () {
    expect(
        PlayerSettings.fromJson({
          'disabledCodecs': ['av1']
        }).codecsChosen,
        isTrue);
    expect(
        PlayerSettings.fromJson({
          'disabledCodecs': ['vp9', 'av1']
        }).codecsChosen,
        isFalse);
    expect(PlayerSettings.fromJson(const {}).codecsChosen, isFalse);
    expect(PlayerSettings.fromJson(const PlayerSettings().toJson()).codecsChosen, isFalse);
  });

  test('never loads with every playable codec disabled', () {
    expect(
        PlayerSettings.fromJson({
          'disabledCodecs': ['av1', 'vp9', 'h264', 'vp8']
        }).disabledCodecs,
        {VideoCodec.av1, VideoCodec.vp9, VideoCodec.vp8});
    expect(VideoCodec.playableWithout({VideoCodec.av1, VideoCodec.vp9}), isTrue);
    expect(VideoCodec.playableWithout({VideoCodec.av1, VideoCodec.vp9, VideoCodec.h264}), isFalse);
  });

  test('migrates the old preferred codec to a strategy', () {
    expect(PlayerSettings.fromJson({'codec': 'any'}).strategy, PlaybackStrategy.quality);
    for (final old in ['auto', 'avc1', 'vp9', 'av01']) {
      expect(PlayerSettings.fromJson({'codec': old}).strategy, PlaybackStrategy.auto);
    }
    expect(PlayerSettings.fromJson(const {}).strategy, PlaybackStrategy.auto);
    expect(PlayerSettings.fromJson(const {}).disabledCodecs, {VideoCodec.av1, VideoCodec.vp9});
    expect(PlayerSettings.fromJson({'strategy': 'bogus'}).strategy, PlaybackStrategy.auto);
  });

  test('strategy and disabled codecs survive a round trip by name', () {
    const original = PlayerSettings(
        strategy: PlaybackStrategy.lowResource, disabledCodecs: {VideoCodec.av1, VideoCodec.vp8});
    final json = jsonDecode(jsonEncode(original.toJson())) as Map<String, dynamic>;
    expect(json['disabledCodecs'], ['av1', 'vp8']);
    final restored = PlayerSettings.fromJson(json);
    expect(restored.strategy, PlaybackStrategy.lowResource);
    expect(restored.disabledCodecs, {VideoCodec.av1, VideoCodec.vp8});
    expect(
        PlayerSettings.fromJson({
          'disabledCodecs': ['av1', 'nope', 3]
        }).disabledCodecs,
        {VideoCodec.av1});
  });

  test('new player preferences survive a round trip', () {
    const original = PlayerSettings(
      speeds: [0.5, 1.0, 2.5],
      defaultSpeed: 1.25,
      volumeMax: 150,
      subtitleMode: SubtitleMode.always,
      subtitleLanguage: SubtitleLanguage.en,
      sponsorCategories: {'sponsor', 'intro'},
      videoSync: VideoSync.displayResample,
    );
    final restored = PlayerSettings.fromJson(jsonDecode(jsonEncode(original.toJson())));
    expect(restored.speeds, [0.5, 1.0, 2.5]);
    expect(restored.defaultSpeed, 1.25);
    expect(restored.volumeMax, 150);
    expect(restored.subtitleMode, SubtitleMode.always);
    expect(restored.subtitleLanguage, SubtitleLanguage.en);
    expect(restored.sponsorCategories, {'sponsor', 'intro'});
    expect(restored.videoSync, VideoSync.displayResample);
  });

  test('reads mpv.conf lines and refuses unsafe ones', () {
    final (options, rejected) = parseMpvConf('''
d3d11va-zero-copy=yes

# 只对这些常见编码尝试硬解
hwdec-codecs = h264,vc1,hevc,vp8,vp9,av1,prores,ffv1

# 允许直接解码到 GPU 显存
vd-lavc-dr = auto
--deband
no-interpolation
scale="ewa_lanczossharp"  # sharper
script=evil.lua
vo=gpu-next
[profile]
''');
    expect(options, {
      'd3d11va-zero-copy': 'yes',
      'hwdec-codecs': 'h264,vc1,hevc,vp8,vp9,av1,prores,ffv1',
      'vd-lavc-dr': 'auto',
      'deband': 'yes',
      'interpolation': 'no',
      'scale': 'ewa_lanczossharp',
    });
    expect(rejected.map((r) => r.$1), ['script=evil.lua', 'vo=gpu-next', '[profile]']);
  });

  test('hwdec is an ordered list of known decoders', () {
    final windows = hwdecChoicesFor('windows', Abi.windowsX64);
    expect(PlayerSettings.validHwdec('d3d11va,nvdec-copy,auto-safe', choices: windows),
        'd3d11va,nvdec-copy,auto-safe');
    expect(PlayerSettings.validHwdec('d3d11va,unknown', choices: windows), isNull);
    expect(PlayerSettings.validHwdec('d3d11va,d3d11va', choices: windows), isNull);
    expect(PlayerSettings.fromJson({'hwdec': 'auto,unknown'}).hwdec, 'auto-safe');
    expect(PlayerSettings.fromJson({'hwdec': 'no'}).hwdec, 'no');
    // Decoders no longer offered here leave the rest of a saved list.
    if (Platform.isLinux) {
      expect(PlayerSettings.fromJson({'hwdec': 'vaapi,vulkan,cuda,vulkan-copy'}).hwdec,
          'vaapi,vulkan-copy');
      expect(PlayerSettings.fromJson({'hwdec': 'vulkan'}).hwdec, 'auto-safe');
    }
    if (Platform.isWindows) {
      expect(PlayerSettings.fromJson({'hwdec': 'd3d12va,d3d11va,nvdec-copy'}).hwdec,
          'd3d11va,nvdec-copy');
      expect(PlayerSettings.fromJson({'hwdec': 'qsv'}).hwdec, 'auto-safe');
    }
  });

  test('each platform offers only its own decoders', () {
    List<String> names(String os, Abi abi) =>
        [for (final (name, _) in hwdecChoicesFor(os, abi)) name];
    expect(names('android', Abi.androidArm64),
        ['no', 'auto', 'auto-safe', 'mediacodec', 'mediacodec-copy']);
    expect(names('ios', Abi.iosArm64), ['no', 'auto-safe', 'videotoolbox', 'videotoolbox-copy']);
    expect(names('macos', Abi.macosArm64), isNot(contains('vaapi')));
    expect(names('linux', Abi.linuxX64), isNot(contains('d3d11va')));
    expect(names('windows', Abi.windowsX64),
        containsAll(['d3d11va', 'dxva2', 'nvdec-copy', 'amf-copy', 'qsv-copy', 'd3d12va-copy']));
    expect(names('windows', Abi.windowsArm64),
        allOf(containsAll(['d3d11va', 'nvdec-copy', 'amf-copy']), isNot(contains('qsv-copy'))));
    // Only decoders whose frames reach the renderer are offered zero-copy.
    for (final name in ['d3d12va', 'nvdec', 'cuda', 'vulkan', 'amf', 'qsv']) {
      expect(names('windows', Abi.windowsX64), isNot(contains(name)));
    }
    expect(names('linux', Abi.linuxX64),
        allOf(containsAll(['vaapi', 'vulkan-copy']), isNot(contains('vulkan'))));
    // With the graphics card known, only its maker's decoders.
    List<String> on(String adapter) => [
          for (final (name, _) in hwdecChoicesFor('windows', Abi.windowsX64, adapter: adapter)) name
        ];
    expect(on('NVIDIA GeForce RTX 3060 (10de:2504) 32.0.15.6094'),
        allOf(contains('nvdec-copy'), isNot(contains('amf-copy')), isNot(contains('qsv-copy'))));
    expect(on('AMD Radeon RX 7600 (1002:7480) 32.0.11021.1011'),
        allOf(contains('amf-copy'), isNot(contains('nvdec-copy')), isNot(contains('qsv-copy'))));
    expect(on('Intel(R) UHD Graphics 770 (8086:4680) 31.0.101.5186'),
        allOf(contains('qsv-copy'), isNot(contains('nvdec-copy')), isNot(contains('amf-copy'))));
    expect(on('Microsoft Basic Render Driver (1414:008c) 10.0.19041.1'), contains('nvdec-copy'));
    expect([
      for (final (name, _) in hwdecChoicesFor('linux', Abi.linuxX64,
          adapter: 'AMD Radeon 780M (renderD128) VA-API 1.22'))
        name
    ], allOf(contains('vaapi'), isNot(contains('nvdec'))));
    // A decoder saved on another system goes back to the default.
    expect(
        PlayerSettings.validHwdec('vaapi', choices: hwdecChoicesFor('android', Abi.androidArm64)),
        isNull);
    expect(
        PlayerSettings.validHwdec('mediacodec',
            choices: hwdecChoicesFor('windows', Abi.windowsX64)),
        isNull);
  });

  test('earlier custom options become mpv.conf lines', () {
    final settings = PlayerSettings.fromJson({
      'customOptions': {'scale': 'lanczos', 'vo': 'gpu-next'}
    });
    expect(settings.mpvConf, 'scale=lanczos\nvo=gpu-next');
    expect(settings.customOptions, {'scale': 'lanczos'});
  });

  test('mpv options survive a round trip', () {
    const original = PlayerSettings(
      hwdec: 'auto,auto-safe',
      directRendering: 'yes',
      autosync: 30,
      audioFilter: 'loudnorm=I=-16:LRA=11:TP=-1.5',
      picture: {'brightness': 10, 'gamma': -5},
      audioDelayMs: -120,
      videoSync: VideoSync.displayTempo,
      mpvConf: 'deband=yes',
    );
    final restored = PlayerSettings.fromJson(jsonDecode(jsonEncode(original.toJson())));
    expect(restored.toJson(), original.toJson());
  });

  test('keeps both subtitles\' styles and the second language', () {
    const changed = PlayerSettings(
      subtitleFont: 'KaiTi',
      subtitleColor: 0xFFEB3B,
      subtitleOpacity: 0.8,
      secondaryFont: 'Arial',
      secondaryScale: 1.2,
      secondaryColor: 0x80DEEA,
      secondaryOpacity: 0.5,
      secondarySubtitleLanguage: 'ja',
    );
    final read = PlayerSettings.fromJson(jsonDecode(jsonEncode(changed.toJson())));
    expect((read.subtitleFont, read.subtitleColor, read.subtitleOpacity), ('KaiTi', 0xFFEB3B, 0.8));
    expect((read.secondaryFont, read.secondaryScale, read.secondaryColor, read.secondaryOpacity),
        ('Arial', 1.2, 0x80DEEA, 0.5));
    expect(read.secondarySubtitleLanguage, 'ja');
    final reset = read.withDefaultSubtitleStyle();
    expect((reset.subtitleFont, reset.secondaryColor, reset.secondaryScale),
        (PlayerSettings.defaultSubtitleFont, 0xFFE7A8, 0.9));
    expect(reset.secondarySubtitleLanguage, 'ja');
  });

  test('a second subtitle chosen at 0.8 stays at 0.8; only old saves move to 0.9', () {
    final chosen =
        PlayerSettings.fromJson(const PlayerSettings().copyWith(secondaryScale: 0.8).toJson());
    expect(chosen.secondaryScale, 0.8);
    expect(PlayerSettings.fromJson({'secondaryScale': 0.8}).secondaryScale, 0.9);
  });

  test('refuses font names and languages mpv or the app cannot take', () {
    final read = PlayerSettings.fromJson({
      'subtitleFont': 'Arial, "x"',
      'secondaryFont': '',
      'secondarySubtitleLanguage': 'xx',
      'subtitleOpacity': 0
    });
    expect(read.subtitleFont, '');
    expect(read.secondaryFont, '');
    expect(read.secondarySubtitleLanguage, '');
    expect(
        PlayerSettings.fromJson({'secondarySubtitleLanguage': 'original'})
            .secondarySubtitleLanguage,
        PlayerSettings.originalSubtitle);
    // The interface's language is the second subtitle by default, also
    // for settings saved when none was.
    expect(PlayerSettings.fromJson({}).secondarySubtitleLanguage, PlayerSettings.interfaceSubtitle);
    expect(PlayerSettings.fromJson({'secondarySubtitleLanguage': ''}).secondarySubtitleLanguage,
        PlayerSettings.interfaceSubtitle);
    expect(
        PlayerSettings.fromJson(const PlayerSettings(secondarySubtitleLanguage: '').toJson())
            .secondarySubtitleLanguage,
        '');
    expect(const PlayerSettings().secondaryTarget, interfaceTranslationLanguage);
    expect(read.subtitleOpacity, 0.1);
    expect(PlayerSettings.fromJson({}).subtitleFont, PlayerSettings.defaultSubtitleFont);
  });

  test('writes colors the way mpv reads them', () {
    expect(PlayerSettings.mpvColor(0xFFFFFF, 1), '#FFFFFFFF');
    expect(PlayerSettings.mpvColor(0x00FF00, 0.5), '#8000FF00');
  });

  test('autoplay of related videos is off by default, also for files saved before', () {
    expect(const PlayerSettings().playOrder, PlayOrder.pause);
    expect(PlayerSettings.fromJson({'playOrder': 'autoPlayRelated'}).playOrder, PlayOrder.pause);
    expect(PlayerSettings.fromJson({'playOrder': 'listCycle'}).playOrder, PlayOrder.listCycle);
    final chosen = const PlayerSettings(playOrder: PlayOrder.autoPlayRelated).toJson();
    expect(PlayerSettings.fromJson(chosen).playOrder, PlayOrder.autoPlayRelated);
  });

  test('falling back to relays is on and skipping silence off unless chosen, and both are saved',
      () {
    final fresh = PlayerSettings.fromJson({});
    expect(fresh.relayFallback, isTrue);
    expect(fresh.skipSilence, isFalse);
    final chosen = PlayerSettings.fromJson(
        const PlayerSettings(relayFallback: false, skipSilence: true).toJson());
    expect(chosen.relayFallback, isFalse);
    expect(chosen.skipSilence, isTrue);
  });

  test('languages understood are kept, and default to the interface and first subtitle ones', () {
    final saved = PlayerSettings.fromJson(const PlayerSettings(
        subtitleMode: SubtitleMode.foreign, knownLanguages: ['en', 'ja', 'nonsense']).toJson());
    expect(saved.subtitleMode, SubtitleMode.foreign);
    expect(saved.subtitleMode.anySubtitle, isTrue);
    expect(saved.knownLanguages, ['en', 'ja']);
    expect(saved.understood, ['en', 'ja']);
    const plain = PlayerSettings();
    expect(plain.understood, isNotEmpty);
    expect(SubtitleMode.manual.anySubtitle, isFalse);
  });

  test('a video is understood by its spoken language, Chinese whatever the script', () {
    expect(understands('en-US', ['en']), isTrue);
    expect(understands('en', ['ja']), isFalse);
    expect(understands('zh-Hant', ['zh-CN']), isTrue);
    expect(understands('zh', ['zh-TW']), isTrue);
    expect(understands(null, ['en']), isFalse);
    expect(understands('', ['en']), isFalse);
  });
}
