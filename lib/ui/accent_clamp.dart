import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../skins/skin.dart' show contrastRatio;

/// OKLCH: Björn Ottosson's Oklab (2020) in polar form. L is perceived
/// lightness (0 black to 1 white), C chroma (0 grey to about 0.3 for the
/// most vivid sRGB colours) and h the hue angle in degrees. Equal steps
/// in L look equal, and changing L leaves the hue alone, which is what
/// lets an accent be made lighter or darker without turning another
/// colour.
typedef Oklch = ({double l, double c, double h});

double _toLinear(double v) => v <= 0.04045 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4) * 1.0;

double _fromLinear(double v) => v <= 0.0031308 ? v * 12.92 : 1.055 * math.pow(v, 1 / 2.4) - 0.055;

/// [color]'s OKLCH (its alpha is ignored).
Oklch oklchOf(Color color) {
  final r = _toLinear(color.r), g = _toLinear(color.g), b = _toLinear(color.b);
  final l = math.pow(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b, 1 / 3);
  final m = math.pow(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b, 1 / 3);
  final s = math.pow(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b, 1 / 3);
  final lightness = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
  final a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
  final bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
  final chroma = math.sqrt(a * a + bb * bb);
  // A grey has no hue; 0 keeps the round trip steady.
  final hue = chroma < 1e-6 ? 0.0 : (math.atan2(bb, a) * 180 / math.pi + 360) % 360;
  return (l: lightness, c: chroma, h: hue);
}

/// The sRGB channels (0 to 1, unclamped: outside it the colour is out of
/// gamut) of [lch].
({double r, double g, double b}) _rgbOf(Oklch lch) {
  final rad = lch.h * math.pi / 180;
  final a = lch.c * math.cos(rad), b = lch.c * math.sin(rad);
  final l = math.pow(lch.l + 0.3963377774 * a + 0.2158037573 * b, 3).toDouble();
  final m = math.pow(lch.l - 0.1055613458 * a - 0.0638541728 * b, 3).toDouble();
  final s = math.pow(lch.l - 0.0894841775 * a - 1.2914855480 * b, 3).toDouble();
  return (
    r: _fromLinear(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    g: _fromLinear(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    b: _fromLinear(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s),
  );
}

bool _inGamut(Oklch lch) {
  const slack = 1e-4;
  final c = _rgbOf(lch);
  return [c.r, c.g, c.b].every((v) => v >= -slack && v <= 1 + slack);
}

/// The opaque colour of [lch], its channels clamped into sRGB.
Color colorOfOklch(Oklch lch) {
  final c = _rgbOf(lch);
  double v(double x) => x.clamp(0.0, 1.0);
  return Color.from(alpha: 1, red: v(c.r), green: v(c.g), blue: v(c.b));
}

/// [lch] with the most chroma it can keep, up to its own, that is still
/// inside sRGB at its lightness and hue.
Oklch _inGamutOf(Oklch lch) {
  if (_inGamut(lch)) return lch;
  var low = 0.0, high = lch.c;
  for (var i = 0; i < 24; i++) {
    final mid = (low + high) / 2;
    if (_inGamut((l: lch.l, c: mid, h: lch.h))) {
      low = mid;
    } else {
      high = mid;
    }
  }
  return (l: lch.l, c: low, h: lch.h);
}

/// The most chroma an accent keeps on a dark theme: more glows against
/// the glass and tires the eye.
const darkAccentChroma = 0.18;

/// [accent] made readable on [background], the worst colour the glass
/// panel can be (a dark panel over a white wallpaper, a light one over
/// black; see [glassPanelWorstCase]): the same hue, its lightness moved
/// the least that gives [minContrast] (4.5 for text, 3 for an icon or a
/// border), by binary search in OKLCH, with the chroma lowered wherever
/// the colour would leave sRGB, and at most [darkAccentChroma] when
/// [dark]. Dark themes move toward white, light themes toward black.
/// An accent that already reads is returned as it was.
Color clampAccent(Color accent, Color background, {required bool dark, double minContrast = 4.5}) {
  final own = oklchOf(accent);
  final start =
      _inGamutOf((l: own.l, c: dark ? math.min(own.c, darkAccentChroma) : own.c, h: own.h));
  Color at(double l) => colorOfOklch(_inGamutOf((l: l, c: start.c, h: start.h)));
  bool reads(Color c) => contrastRatio(c, background) >= minContrast;
  final own0 = at(start.l);
  if (reads(accent) && (!dark || own.c <= darkAccentChroma + 1e-6)) return accent;
  if (reads(own0)) return own0;
  // Lightness the accent can still move: toward white on dark, black on
  // light. Contrast grows as it goes, so the nearest reading one is found
  // by halving; when none does (a grey panel), the end is the best there is.
  final end = dark ? 1.0 : 0.0;
  if (!reads(at(end))) return at(end);
  var near = start.l, far = end;
  for (var i = 0; i < 24; i++) {
    final mid = (near + far) / 2;
    if (reads(at(mid))) {
      far = mid;
    } else {
      near = mid;
    }
  }
  return at(far);
}

/// What a glass panel is at its worst for [clampAccent]: [tint] at
/// [alpha] over a white wallpaper for a dark theme, over black for a
/// light one.
Color glassPanelWorstCase(Color tint, double alpha, {required bool dark}) => Color.alphaBlend(
    tint.withValues(alpha: tint.a * alpha),
    dark ? const Color(0xFFFFFFFF) : const Color(0xFF000000));
