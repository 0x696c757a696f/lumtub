import 'package:material_ui/material_ui.dart';

import '../../learning/video_words.dart' show VideoLevel;
import '../theme.dart';

/// The learning pack's look, in three layers:
/// - the skin's accent, kept to small areas and the one main action of a
///   screen ([action]), switches, the chosen tab and progress;
/// - colours that mean something and stay the same under every skin, only
///   lighter in dark mode: a word being learnt (green), above the
///   learner's level (amber), and the four review grades;
/// - neutral greys for the rest, the AI explanation's button included.
/// Every state is also written out, so colour never says it alone.
abstract final class LearningStyle {
  /// The main action of a learning screen.
  static ButtonStyle action(BuildContext context) {
    // A skin paints its own main button and picks the label colour for it.
    if (context.skin?.primaryButton != null) return const ButtonStyle();
    final colors = Theme.of(context).colorScheme;
    return FilledButton.styleFrom(
        backgroundColor: colors.primary,
        foregroundColor: colors.onPrimary,
        disabledBackgroundColor: colors.onSurface.withValues(alpha: 0.12));
  }

  /// A second action beside it: neutral, so the main one stands out; a
  /// skin's ordinary button where the skin draws one.
  static ButtonStyle soft(BuildContext context) {
    final theme = Theme.of(context);
    if (context.skin?.button != null) {
      return theme.elevatedButtonTheme.style ?? const ButtonStyle();
    }
    final colors = theme.colorScheme;
    return FilledButton.styleFrom(
        backgroundColor: colors.onSurface.withValues(alpha: 0.08),
        foregroundColor: colors.onSurface);
  }

  static bool _dark(ColorScheme colors) => colors.brightness == Brightness.dark;

  /// A word being learnt: in the vocabulary book, not yet known.
  static Color learning(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFF5EE0A0) : const Color(0xFF0B7A54);

  /// A word above the learner's level.
  static Color hard(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFFFFC23D) : const Color(0xFFB86E00);

  /// A word not known yet: the text's own colour, with a dotted
  /// underline where it is drawn in a line.
  static Color unknown(ColorScheme colors) => colors.onSurfaceVariant;

  /// A word the learner knows: the text's own colour.
  static Color known(ColorScheme colors) => colors.onSurfaceVariant;

  /// The grades of a review, each its own colour whatever the skin, so a
  /// red or amber accent never looks like Forgot or Hard.
  static Color forgot(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFFFF7A7A) : const Color(0xFFC62828);
  static Color hardGrade(ColorScheme colors) => hard(colors);
  static Color good(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFF7CC4FF) : const Color(0xFF1F63B8);
  static Color easy(ColorScheme colors) => learning(colors);

  /// How hard a video is for the learner, from easy (green) through
  /// right (blue) to too hard (red), the same under every skin.
  static Color difficulty(ColorScheme colors, VideoLevel level) => switch (level) {
        VideoLevel.easy => learning(colors),
        VideoLevel.right => good(colors),
        VideoLevel.challenging => hard(colors),
        VideoLevel.hard => _dark(colors) ? const Color(0xFFFF9F5A) : const Color(0xFFC25100),
        VideoLevel.tooHard => forgot(colors),
      };
}

/// A small rounded label in [color], on a faint wash of it: a word's
/// state or level.
class StateChip extends StatelessWidget {
  const StateChip(this.label, {super.key, required this.color});
  final String label;
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.14),
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: color.withValues(alpha: 0.35)),
        ),
        child: Text(label,
            style: TextStyle(fontSize: 11, height: 1.3, fontWeight: FontWeight.w600, color: color)),
      );
}

/// The app's dark theme, for what is drawn over a video picture: a card
/// on the review scene reads as the player's own overlays do, in either
/// mode.
ThemeData sceneTheme(BuildContext context) {
  final theme = Theme.of(context);
  if (theme.brightness == Brightness.dark) return theme;
  return context.findAncestorWidgetOfExactType<MaterialApp>()?.darkTheme ??
      ThemeData(
          colorScheme: ColorScheme.fromSeed(
              seedColor: theme.colorScheme.primary, brightness: Brightness.dark));
}
