import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../skins/skin.dart' show contrastRatio;
import 'theme.dart' show SkinTheme;

/// The accent as links show it while it reads nearly as well as text,
/// else the text colour (with [linkStyle]'s underline in the accent): a
/// dark accent on a dark page, or on a skin's picture seen through the
/// veil, made links look thin and faint beside the words around them.
/// Every built-in skin is checked for it in skin_theme_contrast_test.
Color linkColor(ThemeData theme) {
  final colors = theme.colorScheme;
  // Over a skin's picture the page behind changes from place to place.
  final skin = theme.extension<SkinTheme>()?.skin?.forBrightness(theme.brightness);
  if (skin != null && skin.veil > 0) return colors.onSurface;
  final text = contrastRatio(colors.onSurface, colors.surface);
  final wanted = min(text * 0.9, 6.0);
  final worst = [colors.surface, colors.surfaceContainerLow]
      .map((bg) => contrastRatio(colors.primary, bg))
      .reduce((a, b) => a < b ? a : b);
  return worst >= wanted ? colors.primary : colors.onSurface;
}

/// How links and times show in text: in [linkColor], underlined in the
/// accent where they take the text colour.
TextStyle linkStyle(ThemeData theme) {
  final colors = theme.colorScheme;
  final color = linkColor(theme);
  return color == colors.primary
      ? TextStyle(color: color)
      : TextStyle(
          color: color,
          decoration: TextDecoration.underline,
          decorationColor: colors.primary,
          decorationThickness: 1.5);
}
