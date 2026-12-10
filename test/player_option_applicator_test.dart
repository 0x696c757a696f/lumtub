import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/decoder_status.dart';
import 'package:lumtub/device_memory.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/player_option_applicator.dart';
import 'package:lumtub/player_settings.dart';
import 'package:lumtub/upscale_shaders.dart';

void main() {
  test('codecs the graphics card cannot decode skip the hardware try', () {
    const results = {
      'h264': DecoderStatus.hardware('d3d11va', height: 2160),
      'vp9': DecoderStatus.hardware('d3d11va', height: 4320),
      'av1': DecoderStatus.software(),
    };
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['hwdec-codecs'],
        defaultHwdecCodecs);
    // Measured by playing alone, not by the start's probe: tried again.
    expect(
        PlayerOptionApplicator.optionsFor(
            const PlayerSettings(decoderResults: results))['hwdec-codecs'],
        defaultHwdecCodecs);
    expect(
        PlayerOptionApplicator.optionsFor(const PlayerSettings(
            decoderAdapter: 'Intel UHD 630', decoderResults: results))['hwdec-codecs'],
        'h264,vc1,hevc,vp8,vp9,prores,ffv1');
  });
  test('maps supported UI settings to libmpv options', () {
    const settings = PlayerSettings(
      hwdec: 'd3d11va',
      scale: 'lanczos',
      deband: true,
      cacheMode: 'yes',
      cacheSeconds: 45,
      cacheMemoryMb: 128,
    );
    final options = PlayerOptionApplicator.optionsFor(settings);
    expect(options['hwdec'], 'd3d11va');
    expect(options['scale'], 'lanczos');
    expect(options['deband'], 'yes');
    expect(options['cache-secs'], '45');
    expect(options['demuxer-max-bytes'], '128MiB');
    expect(options['demuxer-donate-buffer'], 'no');
  });
  test('subtitle preferences become slang and yt-dlp options', () {
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['slang'], '');
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['ytdl-raw-options'],
        'ignore-config=,no-plugin-dirs=');
    final options = PlayerOptionApplicator.optionsFor(const PlayerSettings(
        subtitleMode: SubtitleMode.always, subtitleLanguage: SubtitleLanguage.en));
    expect(options['slang'], startsWith('en,'));
    expect(options['ytdl-raw-options'],
        'ignore-config=,no-plugin-dirs=,sub-langs=en.*,write-auto-subs=');
    expect(
      PlayerOptionApplicator.ytdlRawOptions(const PlayerSettings(),
          infoJson: r'C:\Users\A,B\info\dQw4w9WgXcQ.json'),
      r'ignore-config=,no-plugin-dirs=,load-info-json=%34%C:\Users\A,B\info\dQw4w9WgXcQ.json',
    );
    expect(PlayerOptionApplicator.ytdlRawOptions(const PlayerSettings(), infoJson: '/tmp/x.json'),
        'ignore-config=,no-plugin-dirs=,load-info-json=/tmp/x.json');
  });

  test('the low-resource strategy reads less ahead and keeps less behind', () {
    final light = PlayerOptionApplicator.optionsFor(
        const PlayerSettings(strategy: PlaybackStrategy.lowResource));
    expect([light['cache-secs'], light['demuxer-max-bytes'], light['demuxer-max-back-bytes']],
        ['30', '64MiB', '16MiB']);
    final lower = PlayerOptionApplicator.optionsFor(const PlayerSettings(
        strategy: PlaybackStrategy.lowResource, cacheSeconds: 10, cacheMemoryMb: 32));
    expect([lower['cache-secs'], lower['demuxer-max-bytes']], ['10', '32MiB']);
    final normal = PlayerOptionApplicator.optionsFor(const PlayerSettings());
    expect([normal['cache-secs'], normal['demuxer-max-bytes'], normal['demuxer-max-back-bytes']],
        ['60', '100MiB', '25MiB']);
  });

  test('single cycle loops the file in mpv', () {
    expect(
        PlayerOptionApplicator.optionsFor(
            const PlayerSettings(playOrder: PlayOrder.singleCycle))['loop-file'],
        'inf');
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['loop-file'], 'no');
  });

  test('interpolation times video to the display when sync follows the audio', () {
    expect(
        PlayerOptionApplicator.optionsFor(const PlayerSettings(interpolation: true))['video-sync'],
        'display-resample');
    expect(
        PlayerOptionApplicator.optionsFor(const PlayerSettings(
            interpolation: true, videoSync: VideoSync.displayTempo))['video-sync'],
        'display-tempo');
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['video-sync'], 'audio');
  });

  test('autosync off is 0, not no, which mpv reads as -1', () {
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['autosync'], '0');
  });

  test('mpv options and custom lines reach libmpv, custom lines win', () {
    const settings = PlayerSettings(
      autosync: 30,
      audioFilter: 'dynaudnorm=g=5:f=250:r=0.9:p=0.5',
      picture: {'contrast': 12},
      audioDelayMs: 250,
      mpvConf: 'vd-lavc-dr=yes\nhwdec-codecs=h264,av1',
    );
    final options = PlayerOptionApplicator.optionsFor(settings);
    expect(options['autosync'], '30');
    expect(options['af'], 'dynaudnorm=g=5:f=250:r=0.9:p=0.5');
    expect(options['contrast'], '12');
    expect(options['brightness'], '0');
    expect(options['audio-delay'], '0.25');
    expect(options['vd-lavc-dr'], 'yes');
    expect(options['hwdec-codecs'], 'h264,av1');
  });

  test('low resource use scales the cheapest way, other strategies keep the user scaler', () {
    final fast = PlayerOptionApplicator.optionsFor(
        const PlayerSettings(strategy: PlaybackStrategy.lowResource));
    expect(fast['dscale'], 'bilinear');
    expect(fast['scale'], 'bilinear');
    final normal = PlayerOptionApplicator.optionsFor(const PlayerSettings());
    expect(normal['scale'], 'spline36');
    expect(normal.containsKey('dscale'), isFalse);
  });

  test('frame drawing is busy when it takes most of a frame', () {
    const stats =
        'render=240/13.2ms/30.0ms coalesced=0 1420x800 draw=240/13.1ms/29.9ms read=240/1.3ms/9.4ms';
    expect(drawBusy(stats, 60), closeTo(13.1, 0.01));
    expect(drawBusy(stats, 24), isNull);
    expect(drawBusy('draw=20/30.0ms/40.0ms', 60), isNull);
    expect(drawBusy('render=1/4.1ms/4.1ms', 60), isNull);
    expect(drawBusy(stats, 0), isNull);
  });

  test('dropped frames step down to the next quality, not below 360p', () {
    expect(stepDownHeight(1080, [2160, 1080, 720, 480, 360]), 720);
    expect(stepDownHeight(1080, [1080, 480]), 480);
    expect(stepDownHeight(1088, [1080, 720]), 1080);
    expect(stepDownHeight(360, [360, 240, 144]), isNull);
    expect(stepDownHeight(720, const []), isNull);
  });
  test('yt-dlp runs ignore configuration files and plugins from outside the app', () {
    expect(ProcessTree.isYtDlp(r'C:\Lumtub\tools\yt-dlp\2026.11.01\yt-dlp.exe'), isTrue);
    expect(ProcessTree.isYtDlp('/data/app/lib/yt-dlp-bundled'), isTrue);
    expect(ProcessTree.isYtDlp('/usr/bin/ffmpeg'), isFalse);
    expect(ProcessTree.ytDlpIsolation, ['--ignore-config', '--no-plugin-dirs']);
  });
  test('mpv resolving keeps the codec ranking and picks no stray subtitle', () {
    expect(
        PlayerOptionApplicator.ytdlRawOptions(const PlayerSettings(),
            formatSort: 'res,fps,vcodec:avc'),
        'ignore-config=,no-plugin-dirs=,format-sort=%18%res,fps,vcodec:avc');
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['subs-fallback'], 'default');
  });

  test('a phone in the background reads less ahead and keeps little of what was played', () {
    const settings = PlayerSettings(cacheMemoryMb: 64);
    expect(PlayerOptionApplicator.cacheOptions(settings),
        {'cache-secs': '60', 'demuxer-max-bytes': '64MiB', 'demuxer-max-back-bytes': '16MiB'});
    expect(PlayerOptionApplicator.cacheOptions(settings, background: true),
        {'cache-secs': '30', 'demuxer-max-bytes': '24MiB', 'demuxer-max-back-bytes': '4MiB'});
    expect(PlayerOptionApplicator.optionsFor(settings)['demuxer-max-bytes'], '64MiB');
  });

  test('picture enhancement and HDR tone mapping', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final data = await Directory.systemTemp.createTemp('lumtub_upscale');
    addTearDown(() => data.delete(recursive: true));
    expect(
        PlayerOptionApplicator.optionsFor(
            const PlayerSettings(upscaling: Upscaling.anime))['glsl-shaders'],
        '');
    await UpscaleShaders.prepare(data, Upscaling.anime);
    final shaders = PlayerOptionApplicator.optionsFor(
        const PlayerSettings(upscaling: Upscaling.anime))['glsl-shaders']!;
    expect(shaders, endsWith('anime4k-a.glsl'));
    expect(File(shaders).readAsStringSync(), contains('//!HOOK MAIN'));
    expect(PlayerOptionApplicator.optionsFor(const PlayerSettings())['glsl-shaders'], '');
    // 低资源占用优先 leaves the shaders out.
    expect(
        PlayerOptionApplicator.optionsFor(const PlayerSettings(
            upscaling: Upscaling.anime, strategy: PlaybackStrategy.lowResource))['glsl-shaders'],
        '');
    final normal = PlayerOptionApplicator.optionsFor(const PlayerSettings());
    expect(normal['tone-mapping'], 'bt.2390');
    expect(normal['hdr-compute-peak'], 'auto');
    expect(
        PlayerOptionApplicator.optionsFor(
            const PlayerSettings(strategy: PlaybackStrategy.lowResource))['hdr-compute-peak'],
        'auto');
  });

  test('picture enhancement and HDR choices are saved', () {
    const original = PlayerSettings(upscaling: Upscaling.strong, hdr: HdrPreference.sdr);
    final restored = PlayerSettings.fromJson(original.toJson());
    expect(restored.upscaling, Upscaling.strong);
    expect(restored.hdr, HdrPreference.sdr);
    expect(PlayerSettings.fromJson(const {'upscaling': 'x', 'hdr': 'y'}).upscaling, Upscaling.off);
  });

  test("the device's memory is read", () {
    if (!Platform.isLinux && !Platform.isMacOS) return;
    expect(DeviceMemory.totalMb, greaterThan(256));
  });

  test('turning the lighter scaling off sets back its options only', () {
    const settings = PlayerSettings(scale: 'lanczos', audioFilter: 'lavfi=[dynaudnorm]');
    final before = PlayerOptionApplicator.appliedOptions(settings, lightened: true);
    final wanted = PlayerOptionApplicator.optionsFor(settings);
    final changed = {
      for (final MapEntry(:key, :value) in wanted.entries)
        if (before[key] != value) key
    };
    expect(changed, contains('scale'));
    expect(changed, isNot(contains('hwdec')), reason: 'hwdec again restarts the decoder');
    expect(changed, isNot(contains('af')), reason: 'af again drops the silence and volume filters');
    expect(changed, isNot(contains('vd-lavc-dr')));
    expect(PlayerOptionApplicator.appliedOptions(settings), wanted);
  });

  test('an option of their own is not taken for the lighter one', () {
    const settings = PlayerSettings(mpvConf: 'scale=spline36');
    expect(PlayerOptionApplicator.appliedOptions(settings, lightened: true)['scale'], 'spline36');
  });
}
