import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/playback_recovery.dart';

void main() {
  late DateTime now;
  late PlaybackRecovery recovery;
  const resume = Duration(hours: 1, minutes: 16, seconds: 39);

  setUp(() {
    now = DateTime(2026);
    recovery = PlaybackRecovery(maxAttempts: 1, clock: () => now);
    expect(recovery.tryAttempt(position: resume), isTrue);
  });

  bool progress(Duration position,
          {bool playing = true, bool buffering = false, bool decoded = true, double rate = 1}) =>
      recovery.observeProgress(position,
          playing: playing, buffering: buffering, decoded: decoded, rate: rate);

  test('reopening and returning to the resume position do not reset attempts', () {
    now = now.add(const Duration(seconds: 1));
    expect(progress(resume), isFalse);
    expect(recovery.awaitingProgress, isTrue);
    expect(recovery.tryAttempt(position: resume), isFalse);
  });

  test('ten seconds of decoded progress resets the recovery budget', () {
    for (var second = 1; second <= 10; second++) {
      now = now.add(const Duration(seconds: 1));
      expect(progress(resume + Duration(seconds: second)), second == 10);
    }
    expect(recovery.awaitingProgress, isFalse);
    expect(recovery.tryAttempt(position: resume + const Duration(seconds: 10)), isTrue);
  });

  test('a seek cannot prove successful playback', () {
    now = now.add(const Duration(milliseconds: 250));
    expect(progress(resume + const Duration(seconds: 30)), isFalse);
    expect(recovery.awaitingProgress, isTrue);
    expect(recovery.tryAttempt(position: resume), isFalse);
  });

  test('paused, buffering and undecoded positions cannot prove recovery', () {
    for (var second = 1; second <= 12; second++) {
      now = now.add(const Duration(seconds: 1));
      expect(progress(resume + Duration(seconds: second), playing: false), isFalse);
    }
    for (var second = 13; second <= 24; second++) {
      now = now.add(const Duration(seconds: 1));
      expect(progress(resume + Duration(seconds: second), buffering: true), isFalse);
    }
    for (var second = 25; second <= 36; second++) {
      now = now.add(const Duration(seconds: 1));
      expect(progress(resume + Duration(seconds: second), decoded: false), isFalse);
    }
    expect(recovery.awaitingProgress, isTrue);
    expect(recovery.tryAttempt(position: resume), isFalse);
  });

  test('slow playback advances without being treated as a stalled recovery', () {
    for (var second = 1; second <= 40; second++) {
      now = now.add(const Duration(seconds: 1));
      expect(progress(resume + Duration(milliseconds: second * 250), rate: .25), second == 40);
      expect(recovery.stalled, isFalse);
    }
  });

  test('position notifications without progress still time out', () {
    now = now.add(PlaybackRecovery.stallTimeout);
    expect(progress(resume), isFalse);
    expect(recovery.stalled, isTrue);
    recovery.reset();
    expect(recovery.awaitingProgress, isFalse);
    expect(recovery.stalled, isFalse);
  });

  group('ResumePoint', () {
    late ResumePoint point;
    setUp(() {
      point = ResumePoint(clock: () => now);
      point.start(Duration.zero);
    });

    void play(int seconds) {
      for (var i = 0; i < seconds; i++) {
        now = now.add(const Duration(seconds: 1));
        point.observe(point.current + const Duration(seconds: 1));
      }
    }

    test('a failed stream jumping to the end resumes where playback was', () {
      play(2);
      now = now.add(const Duration(milliseconds: 200));
      point.observe(const Duration(hours: 1, minutes: 38, seconds: 29));
      now = now.add(const Duration(seconds: 10));
      expect(point.beforeFailure, const Duration(seconds: 2));
    });

    test('long after a jump, the place it went to counts', () {
      play(2);
      point.observe(const Duration(minutes: 30));
      play(20);
      expect(point.beforeFailure, const Duration(minutes: 30, seconds: 20));
    });

    test('normal playback is not a jump', () {
      play(12);
      expect(point.beforeFailure, const Duration(seconds: 12));
    });
  });

  test('tells a lost graphics device from other mpv errors', () {
    expect(PlaybackRecovery.graphicsLost('Mapping hardware decoded surface failed.'), isTrue);
    expect(
        PlaybackRecovery.graphicsLost('AVHWFramesContext: Could not create the texture (887a0005)'),
        isTrue);
    expect(PlaybackRecovery.graphicsLost('Could not create the texture (887A0006)'), isTrue);
    expect(PlaybackRecovery.graphicsLost('Failed to allocate hw frames.'), isFalse);
    expect(PlaybackRecovery.graphicsLost('Failure when receiving data from the peer'), isFalse);
  });
  test('tells an invalidated VideoToolbox session', () {
    expect(
        PlaybackRecovery.decoderSessionLost(
            'av1: Failed to decode frame (invalid session, -12903)'),
        isTrue);
    expect(
        PlaybackRecovery.decoderSessionLost(
            'av1: vt decoder cb: output image buffer is null: -12903, reconfig 1'),
        isTrue);
    expect(PlaybackRecovery.decoderSessionLost('av1: HW accel end frame fail.'), isFalse);
  });
  test('decode errors from a while ago do not count', () {
    var now = DateTime(2026, 12, 11, 19, 17, 31);
    final errors = DecodeErrors(clock: () => now);
    for (var i = 0; i < 40; i++) {
      errors.add();
    }
    expect(errors.broken, isTrue);
    // A minute later the next video logs its first line.
    now = now.add(const Duration(seconds: 58));
    expect(errors.broken, isFalse);
    errors
      ..add()
      ..add();
    expect(errors.broken, isFalse);
    now = now.add(const Duration(seconds: 3));
    errors.add();
    expect(errors.broken, isTrue);
    now = now.add(const Duration(seconds: 11));
    expect(errors.broken, isFalse);
    errors
      ..add()
      ..add()
      ..add()
      ..clear();
    expect(errors.broken, isFalse);
  });
  test('tells a MediaCodec that Android released', () {
    expect(
        PlaybackRecovery.mediaCodecReleased(
            'amediacodec: java.lang.IllegalStateException: Pending dequeue output buffer request cancelled'),
        isTrue);
    expect(
        PlaybackRecovery.mediaCodecReleased('amediacodec: java.lang.IllegalStateException: '
            'Invalid to call at Released state; only valid in executing state'),
        isTrue);
    expect(
        PlaybackRecovery.mediaCodecReleased(
            'vp9_mediacodec: Both surface and native_window are NULL'),
        isFalse);
    expect(PlaybackRecovery.mediaCodecReleased('vp9: Not all references are available'), isFalse);
  });
  group('settled playback', () {
    late SettledPlayback settled;
    var at = Duration.zero;

    /// Plays [seconds] more in quarter-second steps; whether it settled.
    bool play(int seconds,
        {Duration ahead = const Duration(seconds: 30),
        bool decoded = true,
        bool buffering = false,
        Duration duration = const Duration(minutes: 10)}) {
      var told = false;
      for (var i = 0; i < seconds * 4; i++) {
        at += const Duration(milliseconds: 250);
        if (settled.observe(at,
            playing: true,
            buffering: buffering,
            decoded: decoded,
            buffered: at + ahead,
            duration: duration)) {
          told = true;
        }
      }
      return told;
    }

    setUp(() {
      settled = SettledPlayback();
      at = Duration.zero;
      settled.start();
    });

    test('settles after five seconds of steady playback, once', () {
      expect(play(4), isFalse);
      expect(play(2), isTrue);
      expect(play(10), isFalse);
    });

    test('waits for frames and an unbroken run', () {
      expect(play(10, decoded: false), isFalse);
      expect(play(3), isFalse);
      expect(play(3, buffering: true), isFalse);
      expect(play(4), isFalse);
      expect(play(2), isTrue);
    });

    test('a seek starts the count again', () {
      expect(play(4), isFalse);
      at += const Duration(minutes: 1);
      expect(play(4), isFalse);
      expect(play(2), isTrue);
    });

    test('waits for the buffer to fill unless the video is all in', () {
      expect(play(10, ahead: const Duration(seconds: 3)), isFalse);
      expect(play(1), isTrue);
      settled.start();
      at = Duration.zero;
      expect(
          play(6, ahead: const Duration(seconds: 3), duration: const Duration(seconds: 7)), isTrue);
    });

    test('a stopped video never settles', () {
      settled.stop();
      expect(play(20), isFalse);
    });
  });

  group('firstSuccess', () {
    test('a quick failure does not beat a success still coming', () async {
      final slow = Completer<String>();
      final first = firstSuccess([Future<String>.error(StateError('yt-dlp failed')), slow.future]);
      await pumpEventQueue();
      slow.complete('quick start');
      expect(await first, 'quick start');
    });

    test('fails only once every one failed', () async {
      final later = Completer<String>();
      final first = firstSuccess([Future<String>.error(StateError('one')), later.future]);
      later.completeError(StateError('two'));
      await expectLater(first, throwsStateError);
    });
  });

  test('a video played again after a long pause in the same file is opened afresh', () {
    var now = DateTime(2026, 11, 28, 20);
    final pause = LongPause(clock: () => now);
    expect(pause.observe(playing: true, file: 1), isFalse);
    expect(pause.observe(playing: false, file: 1), isFalse);
    now = now.add(const Duration(minutes: 10));
    expect(pause.observe(playing: true, file: 1), isFalse, reason: 'a short pause');
    pause.observe(playing: false, file: 1);
    now = now.add(const Duration(minutes: 20));
    expect(pause.observe(playing: false, file: 1), isFalse, reason: 'still the first pause');
    now = now.add(const Duration(minutes: 15));
    expect(pause.observe(playing: true, file: 1), isTrue);
    expect(pause.observe(playing: true, file: 1), isFalse, reason: 'once');
    pause.observe(playing: false, file: 1);
    now = now.add(const Duration(hours: 3));
    expect(pause.observe(playing: true, file: 2), isFalse, reason: 'another video opened since');
  });
}
