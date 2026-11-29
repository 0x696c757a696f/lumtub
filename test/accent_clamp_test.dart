import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skins/skin.dart' show contrastRatio;
import 'package:lumtub/ui/accent_clamp.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  test('OKLCH of the primaries and greys is the published one', () {
    final white = oklchOf(const Color(0xFFFFFFFF));
    expect(white.l, closeTo(1, 1e-3));
    expect(white.c, closeTo(0, 1e-3));
    final black = oklchOf(const Color(0xFF000000));
    expect(black.l, closeTo(0, 1e-3));
    // Ottosson's reference values for sRGB red.
    final red = oklchOf(const Color(0xFFFF0000));
    expect(red.l, closeTo(0.628, 2e-3));
    expect(red.c, closeTo(0.2577, 2e-3));
    expect(red.h, closeTo(29.23, 0.1));
  });

  test('sRGB to OKLCH and back keeps every colour', () {
    final random = math.Random(7);
    for (var i = 0; i < 500; i++) {
      final color =
          Color.fromARGB(255, random.nextInt(256), random.nextInt(256), random.nextInt(256));
      final back = colorOfOklch(oklchOf(color));
      expect((back.r - color.r).abs() * 255, lessThan(0.6), reason: '$color');
      expect((back.g - color.g).abs() * 255, lessThan(0.6), reason: '$color');
      expect((back.b - color.b).abs() * 255, lessThan(0.6), reason: '$color');
    }
  });

  group('clampAccent', () {
    // Dark glass at its clearest over a white wallpaper; light glass over black.
    final darkWorst = glassPanelWorstCase(const Color(0xFF1B1B1F), 0.62, dark: true);
    final lightWorst = glassPanelWorstCase(const Color(0xFFFAFAFA), 0.62, dark: false);

    test('an accent that reads is left alone', () {
      const accent = Color(0xFFFFE08A);
      final dark = glassPanelWorstCase(const Color(0xFF000000), 0.9, dark: true);
      expect(contrastRatio(accent, dark), greaterThan(4.5));
      expect(clampAccent(accent, dark, dark: true), accent);
    });

    test('a dim accent on dark glass gets lighter, with the same hue, and reads', () {
      const accent = Color(0xFF1F3FBF);
      final out = clampAccent(accent, darkWorst, dark: true);
      expect(contrastRatio(out, darkWorst), greaterThanOrEqualTo(4.5));
      expect(oklchOf(out).l, greaterThan(oklchOf(accent).l));
      expect(oklchOf(out).c, lessThanOrEqualTo(darkAccentChroma + 1e-3));
      final turn = (oklchOf(out).h - oklchOf(accent).h).abs();
      expect(math.min(turn, 360 - turn), lessThan(6));
    });

    test('a pale accent on light glass gets darker and reads', () {
      const accent = Color(0xFFF2D24B);
      final out = clampAccent(accent, lightWorst, dark: false);
      expect(contrastRatio(out, lightWorst), greaterThanOrEqualTo(4.5));
      expect(oklchOf(out).l, lessThan(oklchOf(accent).l));
    });

    test('icons and borders need only 3:1, so move less than text', () {
      const accent = Color(0xFF3A4FA8);
      final icon = clampAccent(accent, darkWorst, dark: true, minContrast: 3);
      final text = clampAccent(accent, darkWorst, dark: true);
      expect(contrastRatio(icon, darkWorst), greaterThanOrEqualTo(3));
      expect(contrastRatio(text, darkWorst), greaterThanOrEqualTo(4.5));
      expect(oklchOf(icon).l, lessThanOrEqualTo(oklchOf(text).l + 1e-6));
    });

    test('every hue reads on both worst cases and stays inside sRGB', () {
      for (var h = 0; h < 360; h += 15) {
        for (final l in [0.3, 0.5, 0.75]) {
          final accent = colorOfOklch((l: l, c: 0.3, h: h.toDouble()));
          for (final (dark, worst) in [(true, darkWorst), (false, lightWorst)]) {
            final out = clampAccent(accent, worst, dark: dark);
            expect(contrastRatio(out, worst), greaterThanOrEqualTo(4.5), reason: 'h $h l $l');
            expect(out.a, 1);
            if (dark) expect(oklchOf(out).c, lessThanOrEqualTo(darkAccentChroma + 5e-3));
          }
        }
      }
    });
  });
}
