import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skip_silence.dart';
import 'package:lumtub/subtitle_cues.dart';

void main() {
  test('silence raises the speed and its end restores the chosen one', () {
    final s = SilenceSkipper()..enable(1.5);
    expect(s.onMetadata('{"lavfi.silence_start":"3.2"}'), 4.0);
    expect(s.boosted, isTrue);
    expect(s.onMetadata('{"lavfi.silence_start":"3.2"}'), isNull);
    expect(s.onMetadata('{"lavfi.silence_end":"5.0","lavfi.silence_duration":"1.8"}'), 1.5);
    expect(s.boosted, isFalse);
    expect(s.onMetadata('{"lavfi.silence_end":"5.0"}'), isNull);
  });

  test('plain listings and unrelated metadata', () {
    final s = SilenceSkipper()..enable(1.0);
    expect(s.onMetadata(''), isNull);
    expect(s.onMetadata('{}'), isNull);
    expect(s.onMetadata('lavfi.silence_start=1.0'), 4.0);
    expect(s.onMetadata('lavfi.silence_end=2.0'), 1.0);
  });

  test('does nothing when disabled or already at least as fast', () {
    final off = SilenceSkipper();
    expect(off.onMetadata('lavfi.silence_start=1'), isNull);
    final fast = SilenceSkipper()..enable(4.0);
    expect(fast.onMetadata('lavfi.silence_start=1'), isNull);
  });

  test('disabling during silence gives the chosen speed back', () {
    final s = SilenceSkipper()..enable(2.0);
    s.onMetadata('lavfi.silence_start=1');
    expect(s.disable(), 2.0);
    expect(s.enabled, isFalse);
    expect(s.disable(), isNull);
    expect(s.onMetadata('lavfi.silence_start=1'), isNull);
  });

  test("its own speed changes are not the viewer's", () {
    final s = SilenceSkipper()..enable(1.25);
    s.onMetadata('lavfi.silence_start=1');
    expect(s.observeRate(4.0), isFalse);
    s.onMetadata('lavfi.silence_end=2');
    expect(s.observeRate(4.0), isFalse);
    expect(s.observeRate(1.25), isTrue);
    expect(s.userRate, 1.25);
  });

  test('a speed chosen during silence replaces the one to return to', () {
    final s = SilenceSkipper()..enable(1.0);
    s.onMetadata('lavfi.silence_start=1');
    expect(s.observeRate(2.0), isTrue);
    expect(s.userRate, 2.0);
    expect(s.boosted, isFalse);
    expect(s.onMetadata('lavfi.silence_end=2'), isNull);
  });

  test("a new video starts out of silence; speeds are the viewer's while off", () {
    final s = SilenceSkipper()..enable(1.0);
    s.onMetadata('lavfi.silence_start=1');
    s.reset(1.75);
    expect(s.boosted, isFalse);
    expect(s.userRate, 1.75);
    final off = SilenceSkipper();
    expect(off.observeRate(4.0), isTrue);
    expect(off.userRate, 4.0);
  });

  test('the filter is labelled for af add and af-metadata', () {
    expect(SilenceSkipper.filter, '@lumtub_silence:lavfi=[silencedetect=n=-30dB:d=0.5]');
    expect(SilenceSkipper.property, 'af-metadata/lumtub_silence');
  });

  group('between subtitle lines', () {
    final lines = [_line(2000, 4000), _line(4500, 6000), _line(10000, 12000)];

    test('a long stretch with no line is skipped, short ones are not', () {
      bool at(int ms) => SilenceSkipper.between(lines, _at(ms), boost: 4);
      expect(at(0), isTrue); // before the first line
      expect(at(300), isTrue);
      expect(at(400), isFalse); // 1.6 s before it, at four times the speed
      expect(at(3000), isFalse); // a line is on
      expect(at(4200), isFalse); // 0.5 s between two lines
      expect(at(6100), isFalse); // the last sound of a line
      expect(at(6300), isTrue);
      expect(at(8300), isTrue);
      expect(at(8500), isFalse);
      expect(at(12300), isTrue); // after the last line
      expect(SilenceSkipper.between(const [], _at(0)), isFalse);
    });

    test('overlapping lines count as one', () {
      final overlap = [_line(0, 9000), _line(1000, 2000), _line(10000, 11000)];
      expect(SilenceSkipper.between(overlap, _at(5000)), isFalse);
    });

    test('speed goes up and back, and lines win over the filter', () {
      final s = SilenceSkipper()..enable(1.25);
      expect(s.onLines(lines, _at(2500)), isNull);
      expect(s.onLines(lines, _at(6500)), 4.0);
      expect(s.onLines(lines, _at(7000)), isNull);
      expect(s.onMetadata('lavfi.silence_end=7'), isNull);
      expect(s.onLines(lines, _at(9000)), 1.25);
      expect(s.onMetadata('lavfi.silence_start=9'), isNull);
    });

    test('turning the subtitle off gives the speed back to the filter', () {
      final s = SilenceSkipper()..enable(1.0);
      expect(s.onLines(lines, _at(7000)), 4.0);
      expect(s.onLines(const [], _at(7100)), 1.0);
      expect(s.onLines(const [], _at(7200)), isNull);
      expect(s.onMetadata('lavfi.silence_start=8'), 4.0);
    });

    test('never faster than a viewer already is', () {
      final s = SilenceSkipper()..enable(4.0);
      expect(s.onLines(lines, _at(7000)), isNull);
      expect(SilenceSkipper().onLines(lines, _at(7000)), isNull);
    });
  });
}

SubtitleCue _line(int from, int to) =>
    (start: Duration(milliseconds: from), end: Duration(milliseconds: to), text: 'x');

Duration _at(int ms) => Duration(milliseconds: ms);
