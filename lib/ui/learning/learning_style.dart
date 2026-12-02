import 'package:material_ui/material_ui.dart';

import '../../device.dart';
import '../../learning/video_words.dart' show VideoLevel;
import '../theme.dart';

/// Device checks shared by the learning screens and their part files without
/// duplicating `device.dart` imports across libraries that also import it.
abstract final class LearningDevice {
  static bool get tv => Device.tv;
  static bool get tablet => Device.tablet;
  static bool phone(BuildContext context) => Device.phone(context);
  static void focusFirstOnTv() => Device.focusFirstOnTv();
}

/// Returns zero when the system asks to disable animations, otherwise a
/// restrained duration in milliseconds.
Duration learningMotion(BuildContext context, int milliseconds) =>
    MediaQuery.disableAnimationsOf(context) ? Duration.zero : Duration(milliseconds: milliseconds);

/// The learning pack's look, in three layers:
/// - the skin's accent, kept to small areas and the one main action of a
///   screen ([action]), switches, the chosen tab and progress;
/// - colours that mean something and stay the same under every skin, with at
///   least 4.5:1 contrast in both light and dark modes: a word being learnt
///   (green), above the learner's level (amber), and the four review grades;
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
      disabledBackgroundColor: colors.onSurface.withValues(alpha: 0.12),
    );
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
      foregroundColor: colors.onSurface,
    );
  }

  static bool _dark(ColorScheme colors) => colors.brightness == Brightness.dark;

  /// A word being learnt: in the vocabulary book, not yet known.
  static Color learning(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFF5EE0A0) : const Color(0xFF0B7A54);

  /// A word above the learner's level (darkened in light mode for >= 4.5:1).
  static Color hard(ColorScheme colors) =>
      _dark(colors) ? const Color(0xFFFFC23D) : const Color(0xFF9A5B00);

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
        VideoLevel.hard => _dark(colors) ? const Color(0xFFFF9F5A) : const Color(0xFFB34700),
        VideoLevel.tooHard => forgot(colors),
      };
}

/// Calm surface shared across learning cards, respecting any active skin's
/// panel styling while keeping a crisp hairline border on neutral themes.
class LearningSurface extends StatelessWidget {
  const LearningSurface({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (context.skin?.panel != null) {
      return Card(clipBehavior: Clip.antiAlias, child: child);
    }
    final colors = context.colors;
    return Card(
      clipBehavior: Clip.antiAlias,
      color: colors.surfaceContainerLow,
      shape: RoundedRectangleBorder(
        borderRadius: context.cardRadius,
        side: BorderSide(color: colors.outlineVariant),
      ),
      child: child,
    );
  }
}

/// Adds a high-visibility focus border (and gentle scale on TV) around any
/// focusable learning control so keyboard and D-pad focus reads at 3 metres.
class LearningFocusFrame extends StatefulWidget {
  const LearningFocusFrame({
    super.key,
    required this.child,
    this.radius,
    this.tvScale = 1.035,
  });

  final Widget child;
  final BorderRadius? radius;
  final double tvScale;

  @override
  State<LearningFocusFrame> createState() => _LearningFocusFrameState();
}

class _LearningFocusFrameState extends State<LearningFocusFrame> {
  bool _focused = false;

  void _onFocusChange(bool focused) {
    if (_focused == focused) return;
    setState(() => _focused = focused);
    if (focused && Device.tv && mounted) {
      Scrollable.ensureVisible(
        context,
        duration: learningMotion(context, 200),
        alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final ring = focusRingColor(context.colors);
    final radius = widget.radius ?? context.controlRadius;
    final framed = DecoratedBox(
      position: DecorationPosition.foreground,
      decoration: BoxDecoration(
        borderRadius: radius,
        border: _focused ? Border.all(color: ring, width: tv ? 3 : 2) : null,
      ),
      child: widget.child,
    );

    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: _onFocusChange,
      child: tv
          ? AnimatedScale(
              scale: _focused ? widget.tvScale : 1.0,
              duration: learningMotion(context, 200),
              curve: Curves.easeOutCubic,
              child: framed,
            )
          : framed,
    );
  }
}

/// A small rounded label in [color], on a faint wash of it: a word's
/// state or level.
class StateChip extends StatelessWidget {
  const StateChip(this.label, {super.key, required this.color});

  final String label;
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.12),
          borderRadius: BorderRadius.circular(Radii.m),
          border: Border.all(color: color.withValues(alpha: 0.35)),
        ),
        child: Text(
          label,
          style: context.text.labelSmall?.copyWith(fontWeight: FontWeight.w600, color: color),
        ),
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
          seedColor: theme.colorScheme.primary,
          brightness: Brightness.dark,
        ),
      );
}
