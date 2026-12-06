import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_log.dart';
import 'package:lumtub/dynamic_range.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/playback_recovery.dart';
import 'package:lumtub/ui/player_stats.dart';

void main() {
  group('log', () {
    test('hides tokens and signed stream addresses', () {
      const line = 'POST code=4/0Ab-secret&code_verifier=x refresh_token=1//abc '
          '{"access_token": "ya29.zzz"} Authorization: Bearer ya29.qqq '
          'Failed to open https://rr3---sn-abc.googlevideo.com/videoplayback?expire=1&sig=ABC';
      final redacted = AppLog.redact(line);
      for (final secret in [
        '4/0Ab-secret',
        '1//abc',
        'ya29.zzz',
        'ya29.qqq',
        'sig=ABC',
        'expire=1'
      ]) {
        expect(redacted, isNot(contains(secret)));
      }
      expect(redacted, contains('rr3---sn-abc.googlevideo.com'));
      expect(AppLog.redact('播放失败 dQw4w9WgXcQ'), '播放失败 dQw4w9WgXcQ');
    });

    test('hides the same with the native core', () {
      expect(NativeCore.instance, isNotNull);
      expect(AppLog.nativeRedact, isNotNull);
      const line =
          'refresh_token=1//abc Bearer ya29.qqq https://rr3---sn-abc.googlevideo.com/videoplayback?sig=ABC 播放失败';
      expect(AppLog.redact(line),
          'refresh_token=*** Bearer *** https://rr3---sn-abc.googlevideo.com/… 播放失败');
    },
        skip: Platform.environment['LUMTUB_CORE_DLL'] == null
            ? 'needs lumtub_core (LUMTUB_CORE_DLL)'
            : null);

    test('appends lines and rotates a large log', () async {
      final dir = await Directory.systemTemp.createTemp('lumtub_log');
      addTearDown(() => _deleteSoon(dir));
      final log = (await AppLog.open(dir))!;
      log.write(LogLevel.info, '第一行');
      log.write(LogLevel.error, 'refresh_token=secret');
      await log.flush();
      final text = await log.file.readAsString();
      expect(text, contains('INFO  第一行'));
      expect(text, contains('refresh_token=***'));
      await log.file.writeAsBytes(List.filled(AppLog.maxBytes + 1, 65));
      await AppLog.open(dir);
      expect(await File('${dir.path}/lumtub.old.log').exists(), isTrue);
      expect(await File('${dir.path}/lumtub.log').exists(), isFalse);
      AppLog.current = null;
    });

    test('off writes nothing, not even lines from before the level was read', () async {
      final dir = await Directory.systemTemp.createTemp('lumtub_log');
      addTearDown(() => _deleteSoon(dir));
      final log = (await AppLog.open(dir))!;
      log.write(LogLevel.info, 'started');
      AppLog.level = LogLevel.off;
      log.write(LogLevel.error, 'failed');
      await log.flush();
      expect(await log.file.exists(), isFalse);
      AppLog.level = LogLevel.info;
      AppLog.current = null;
    });

    test('writes only lines at or above the chosen level', () async {
      final dir = await Directory.systemTemp.createTemp('lumtub_log');
      addTearDown(() => _deleteSoon(dir));
      final log = (await AppLog.open(dir))!;
      addTearDown(() {
        AppLog.level = LogLevel.info;
        AppLog.current = null;
      });
      var built = 0;
      AppLog.level = LogLevel.warn;
      logInfo('plain');
      logWarn('worked around');
      logDebug(() => '${built++}');
      AppLog.level = LogLevel.debug;
      logDebug(() => 'detail ${built++}');
      await log.flush();
      final text = await log.file.readAsString();
      expect(text, isNot(contains('plain')));
      expect(text, contains('WARN  worked around'));
      expect(text, contains('DEBUG detail 0'));
      expect(built, 1, reason: 'a debug line is not built below the debug level');
      expect(LogLevel.parse('nonsense'), LogLevel.info);
    });

    test('rotates during a long session once the file passes the limit', () async {
      final dir = await Directory.systemTemp.createTemp('lumtub_log');
      addTearDown(() => _deleteSoon(dir));
      final log = (await AppLog.open(dir))!;
      log.write(LogLevel.info, 'x' * 1000);
      await log.flush();
      expect(await File('${dir.path}/lumtub.old.log').exists(), isFalse);
      for (var i = 0; i < 1100; i++) {
        log.write(LogLevel.info, 'y' * 1000);
      }
      await log.flush();
      expect(await File('${dir.path}/lumtub.old.log').exists(), isTrue);
      expect(await File('${dir.path}/lumtub.log').exists(), isFalse);
      log.write(LogLevel.info, 'after');
      await log.flush();
      expect(await log.file.readAsLines(), hasLength(1));
      AppLog.current = null;
    });

    test('batches lines in order and flushes pending ones on demand', () async {
      final dir = await Directory.systemTemp.createTemp('lumtub_log');
      addTearDown(() => _deleteSoon(dir));
      final log = (await AppLog.open(dir))!;
      for (var i = 0; i < 50; i++) {
        log.write(i == 25 ? LogLevel.error : LogLevel.info, 'line $i');
      }
      await log.flush();
      final lines = await log.file.readAsLines();
      expect(lines, hasLength(50));
      for (var i = 0; i < 50; i++) {
        expect(lines[i], endsWith(' line $i'));
      }
      expect(lines[3], contains('INFO  line 3'));
      // Without an explicit flush the timer writes them.
      log.write(LogLevel.info, 'later');
      await Future<void>.delayed(AppLog.flushDelay + const Duration(milliseconds: 300));
      expect(await log.file.readAsLines(), hasLength(51));
      AppLog.current = null;
    });
  });

  group('playback recovery', () {
    test('allows a few attempts per window, then gives up', () {
      var now = DateTime(2026);
      final recovery = PlaybackRecovery(clock: () => now);
      expect([for (var i = 0; i < 4; i++) recovery.tryAttempt()], [true, true, true, false]);
      now = now.add(const Duration(minutes: 3));
      expect(recovery.tryAttempt(), isTrue);
      recovery.reset();
      expect(recovery.tryAttempt(), isTrue);
    });

    test('tells an early end from a real one', () {
      const duration = Duration(minutes: 10);
      expect(PlaybackRecovery.endedEarly(const Duration(minutes: 4), duration), isTrue);
      expect(
          PlaybackRecovery.endedEarly(const Duration(minutes: 9, seconds: 57), duration), isFalse);
      expect(PlaybackRecovery.endedEarly(Duration.zero, duration), isFalse);
      expect(PlaybackRecovery.endedEarly(const Duration(seconds: 5), const Duration(seconds: 20)),
          isFalse);
    });

    test('recovers from stream errors only', () {
      expect(
          PlaybackRecovery.isNetworkError('Failed to open https://rr1.googlevideo.com/x'), isTrue);
      expect(PlaybackRecovery.isNetworkError('HTTP error 403 Forbidden'), isTrue);
      expect(PlaybackRecovery.isNetworkError('tcp: Connection reset by peer'), isTrue);
      expect(PlaybackRecovery.isNetworkError('Can not open external file subs.vtt'), isFalse);
      expect(PlaybackRecovery.isNetworkError('Cannot find filter lavfi'), isFalse);
    });
  });

  test('formats player statistics', () {
    final rows = Map.fromEntries(statsRows({
      'video-codec': 'vp9',
      'hwdec-current': 'd3d11va',
      'video-params/w': '1920',
      'video-params/h': '1080',
      'container-fps': '59.940',
      'estimated-vf-fps': '59.94',
      'frame-drop-count': '0',
      'decoder-frame-drop-count': '2',
      'vo-delayed-frame-count': '5',
      'avsync': '-0.0123',
      'display-fps': '60',
      'video-bitrate': '2512000',
      'demuxer-cache-duration': '31.37',
      'cache-speed': '3145728',
    }).map((row) => MapEntry(row.$1, row.$2)));
    expect(rows['Resolution'], '1920x1080');
    expect(rows['Dynamic range'], '—');
    String? range(Map<String, String> values, {DynamicRange? found}) => Map.fromEntries(
        statsRows(values, range: found).map((r) => MapEntry(r.$1, r.$2)))['Dynamic range'];
    expect(range({'video-params/gamma': 'bt.1886', 'video-params/primaries': 'bt.709'}),
        'Standard range · BT.709');
    const hdr = {'video-params/gamma': 'pq', 'video-params/primaries': 'bt.2020'};
    expect(range(hdr), 'HDR10 (PQ) · BT.2020 → Not confirmed');
    expect(
        range(hdr, found: const DynamicRange(transfer: 'pq', output: DynamicRangeOutput.nativeHdr)),
        'HDR10 (PQ) · BT.2020 → HDR');
    expect(
        range(hdr, found: const DynamicRange(transfer: 'pq', output: DynamicRangeOutput.hdrToSdr)),
        'HDR10 (PQ) · BT.2020 → HDR mapped to standard range');
    // What was found for the video before says nothing of this one.
    expect(
        range(hdr, found: const DynamicRange(transfer: 'bt.1886', output: DynamicRangeOutput.sdr)),
        'HDR10 (PQ) · BT.2020 → Not confirmed');
    expect(rows['Decoding'], 'Hardware d3d11va');
    expect(rows['Frame rate'], '59.94 / source 59.940');
    expect(rows['Dropped frames'], 'Output 0 · Decode 2 · Delay 5');
    expect(rows['A/V offset'], '-12 ms · display 60 Hz');
    expect(rows['Bitrate'], 'Video 2512 kbps · Audio —');
    expect(rows['Buffering'], '31.4 s');
    expect(rows['Download speed'], '3.0 MB/s');
    expect(
        Map.fromEntries(
            statsRows({'hwdec-current': 'no'}).map((r) => MapEntry(r.$1, r.$2)))['Decoding'],
        'Software decoding');
    expect(
        Map.fromEntries(
            statsRows({'video-format': 'vp9'}).map((r) => MapEntry(r.$1, r.$2)))['Videos'],
        'vp9',
        reason: 'libmpv without video-codec, as on Android');
  });
}

/// Deletes a temporary folder, waiting a little while Windows still holds a
/// file just written (a virus scanner on the CI machines does).
Future<void> _deleteSoon(Directory dir) async {
  for (var attempt = 0;; attempt++) {
    try {
      await dir.delete(recursive: true);
      return;
    } on FileSystemException {
      if (attempt == 9) return;
      await Future<void>.delayed(const Duration(milliseconds: 200));
    }
  }
}
