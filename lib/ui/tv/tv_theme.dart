import 'package:material_ui/material_ui.dart';

import '../../device.dart';
import '../../skins/skin.dart' show contrastRatio;
import '../theme.dart';
import 'tv_layout.dart';

/// The colours of the remote's focus on [scheme]: the text colour filled,
/// and black or white on it, whichever reads (docs/TV.md section 2).
({Color fill, Color on}) tvFocusColors(ColorScheme scheme) {
  final fill = scheme.onSurface.withValues(alpha: 1);
  final on = contrastRatio(Colors.white, fill) >= contrastRatio(Colors.black, fill)
      ? Colors.white
      : Colors.black;
  return (fill: fill, on: on);
}

/// Makes [theme]'s controls a TV's: every button, chip and menu row at
/// least [TvLayout.focusMin] tall, worded buttons as pills, and the four
/// states of docs/TV.md section 2 on each.
///
/// - Resting: quiet. The one filled button a computer shows becomes a
///   tinted one, since on a TV a full fill means the focus.
/// - Focused, waiting for OK: filled with the text colour, its words
///   black or white on it.
/// - Pressed, while OK is down: the fill dims towards the page.
/// - Chosen (a chip that is on, a segment): the accent's tint and a line
///   in the accent, never the full fill, so it is not taken for the focus.
///
/// [square] keeps a skin's sharp corners (a control radius under 4).
ThemeData tvControls(ThemeData theme, {required bool square}) {
  final scheme = theme.colorScheme;
  final (:fill, :on) = tvFocusColors(scheme);
  final pressedFill = Color.alphaBlend(on.withValues(alpha: 0.28), fill);
  const least = WidgetStatePropertyAll(Size(TvLayout.focusMin, TvLayout.focusMin));
  final pill = square ? const RoundedRectangleBorder() : const StadiumBorder();
  final radius = square ? 0.0 : TvLayout.focusMin / 2;
  bool focused(Set<WidgetState> states) => states.contains(WidgetState.focused);
  bool pressed(Set<WidgetState> states) => states.contains(WidgetState.pressed);
  Color lit(Set<WidgetState> states) => pressed(states) ? pressedFill : fill;

  // A worded button. [rest] is its ground while the remote is elsewhere.
  ButtonStyle worded(ButtonStyle? base, {Color? rest, Color? restText}) {
    final builder = base?.backgroundBuilder;
    return (base ?? const ButtonStyle()).copyWith(
      minimumSize: least,
      padding: const WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: TvLayout.buttonPadding, vertical: Space.s)),
      shape: WidgetStatePropertyAll(pill),
      textStyle: WidgetStatePropertyAll(
          base?.textStyle?.resolve(const {})?.copyWith(fontSize: 16, height: 24 / 16)),
      iconSize: const WidgetStatePropertyAll(22),
      backgroundColor: WidgetStateProperty.resolveWith((states) => focused(states)
          ? lit(states)
          : states.contains(WidgetState.disabled)
              ? base?.backgroundColor?.resolve(states)
              : rest ?? base?.backgroundColor?.resolve(states)),
      foregroundColor: WidgetStateProperty.resolveWith((states) => focused(states)
          ? on
          : states.contains(WidgetState.disabled)
              ? base?.foregroundColor?.resolve(states)
              : restText ?? base?.foregroundColor?.resolve(states)),
      iconColor: WidgetStateProperty.resolveWith(
          (states) => focused(states) ? on : base?.iconColor?.resolve(states)),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
      side: WidgetStateProperty.resolveWith((states) {
        if (focused(states)) return BorderSide(color: fill, width: 0);
        final side = base?.side?.resolve({...states}..remove(WidgetState.focused));
        return side;
      }),
      // A skin's own surface steps aside for the focus fill, so the focus
      // looks the same under every skin.
      backgroundBuilder: builder == null
          ? null
          : (context, states, child) => focused(states)
              ? DecoratedBox(
                  decoration: BoxDecoration(
                      color: lit(states), borderRadius: BorderRadius.circular(radius)),
                  child: child)
              : builder(context, states, child),
    );
  }

  // The theme's own face and fallbacks, a size up.
  final words = theme.textTheme.bodyLarge?.copyWith(fontSize: 16, height: 22 / 16);
  final chip = theme.chipTheme;
  final chosen = Color.alphaBlend(scheme.primary.withValues(alpha: 0.22), scheme.surface);
  final segments = theme.segmentedButtonTheme.style;
  return theme.copyWith(
    // The main button rests as a tint: a full fill is the focus.
    filledButtonTheme: FilledButtonThemeData(
        style: worded(theme.filledButtonTheme.style,
            rest: theme.filledButtonTheme.style?.backgroundBuilder == null
                ? scheme.onSurface.withValues(alpha: 0.14)
                : null,
            restText: theme.filledButtonTheme.style?.backgroundBuilder == null
                ? scheme.onSurface
                : null)),
    elevatedButtonTheme: ElevatedButtonThemeData(style: worded(theme.elevatedButtonTheme.style)),
    outlinedButtonTheme: OutlinedButtonThemeData(style: worded(theme.outlinedButtonTheme.style)),
    // A button of words alone still has to look like one from the sofa.
    textButtonTheme: TextButtonThemeData(
        style: worded(theme.textButtonTheme.style, rest: scheme.onSurface.withValues(alpha: 0.1))),
    // An icon alone: round, and a ring with a wash rather than the full
    // fill, as many are given a colour of their own that a fill could hide.
    iconButtonTheme: IconButtonThemeData(
        style: (theme.iconButtonTheme.style ?? const ButtonStyle()).copyWith(
      minimumSize: least,
      shape: WidgetStatePropertyAll(square ? const RoundedRectangleBorder() : const CircleBorder()),
      backgroundColor: WidgetStateProperty.resolveWith((states) => focused(states)
          ? scheme.onSurface.withValues(alpha: pressed(states) ? 0.34 : 0.2)
          : null),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
      side: WidgetStateProperty.resolveWith((states) =>
          focused(states) ? BorderSide(color: fill, width: TvLayout.focusBorder) : null),
    )),
    chipTheme: chip.copyWith(
      shape: pill,
      padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: 17),
      color: WidgetStateProperty.resolveWith((states) => focused(states)
          ? lit(states)
          : states.contains(WidgetState.selected)
              ? chosen
              : chip.backgroundColor),
      side: WidgetStateBorderSide.resolveWith((states) => focused(states)
          ? BorderSide(color: fill)
          : states.contains(WidgetState.selected)
              ? BorderSide(color: scheme.primary, width: 2)
              : BorderSide(color: scheme.outlineVariant)),
      labelStyle: chip.labelStyle?.copyWith(
          fontSize: 16,
          height: 22 / 16,
          color: WidgetStateColor.resolveWith((states) => focused(states) ? on : scheme.onSurface)),
      secondaryLabelStyle: chip.secondaryLabelStyle?.copyWith(
          fontSize: 16,
          height: 22 / 16,
          color: WidgetStateColor.resolveWith((states) => focused(states) ? on : scheme.onSurface)),
      iconTheme: IconThemeData(size: 20, color: scheme.onSurface),
    ),
    segmentedButtonTheme: SegmentedButtonThemeData(
        style: (segments ?? const ButtonStyle()).copyWith(
      visualDensity: VisualDensity.standard,
      minimumSize: least,
      shape: WidgetStatePropertyAll(pill),
      // A segment is as tall as its words and this padding: 56 px.
      padding:
          const WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: Space.l, vertical: 17)),
      textStyle: WidgetStatePropertyAll(words),
      backgroundColor: WidgetStateProperty.resolveWith((states) => focused(states)
          ? lit(states)
          : states.contains(WidgetState.selected)
              ? chosen
              : null),
      foregroundColor: WidgetStateProperty.resolveWith((states) => focused(states)
          ? on
          : states.contains(WidgetState.selected)
              ? scheme.onSurface
              : scheme.onSurfaceVariant),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
    )),
    menuButtonTheme: MenuButtonThemeData(
        style: (theme.menuButtonTheme.style ?? const ButtonStyle()).copyWith(
      minimumSize: least,
      textStyle: WidgetStatePropertyAll(words),
      backgroundColor:
          WidgetStateProperty.resolveWith((states) => focused(states) ? lit(states) : null),
      foregroundColor:
          WidgetStateProperty.resolveWith((states) => focused(states) ? on : scheme.onSurface),
      iconColor:
          WidgetStateProperty.resolveWith((states) => focused(states) ? on : scheme.onSurface),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
    )),
    listTileTheme: theme.listTileTheme.copyWith(minTileHeight: TvLayout.focusMin),
  );
}

/// A segment with [icon] before its [label]. On a TV the icon is laid out
/// inside the label: a segment given an icon takes 8 px of padding of its
/// own in place of the theme's, which leaves it under [TvLayout.focusMin].
ButtonSegment<T> iconSegment<T>({required T value, required String label, required IconData icon}) {
  const size = 18.0;
  if (!Device.tv) {
    return ButtonSegment(value: value, label: Text(label), icon: Icon(icon, size: size));
  }
  return ButtonSegment(
      value: value,
      label: Row(mainAxisSize: MainAxisSize.min, spacing: Space.s, children: [
        Icon(icon, size: size),
        Flexible(child: Text(label)),
      ]));
}
