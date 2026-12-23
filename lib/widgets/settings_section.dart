import 'package:material_ui/material_ui.dart';

import '../device.dart';
import '../ui/theme.dart';

/// The measures the settings pages share, so the list of groups, a group's
/// rows and the pages opened from them line up.
abstract final class SettingsLayout {
  /// Width of the list of groups beside the chosen group's rows.
  static const paneWidth = 272.0;

  /// The widest a column of rows grows; past it a switch would sit far
  /// from the name it belongs to.
  static const maxWidth = 760.0;

  /// Row width from which a picker's value sits beside its name.
  static const valueBeside = 480.0;

  /// The least height of a row: enough for a finger (48) and for a
  /// remote's focus (56).
  static const rowHeight = 56.0;

  /// Where a row's text starts when it has a leading icon: the hairline
  /// between rows starts there too.
  static const textInset = 56.0;

  /// Where the text starts in a phone's list of groups, whose icons
  /// stand on a 36 px patch.
  static const patchInset = 68.0;

  /// Gap at the sides of a column of sections.
  static double gutter(double width) => width >= 600 ? Space.xl : Space.l;
}

/// The name over a section of settings.
class SettingsHeading extends StatelessWidget {
  const SettingsHeading(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(Space.xs, 0, Space.xs, Space.s),
        child: Semantics(
          header: true,
          child: Text(text,
              style: context.text.titleSmall?.copyWith(color: context.colors.onSurfaceVariant)),
        ),
      );
}

/// Words under or between sections that explain them: quiet text straight
/// on the page, not a row.
class SettingsNote extends StatelessWidget {
  const SettingsNote(this.text, {super.key, this.icon});
  final String text;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final words = Text(text,
        style: context.text.bodySmall?.copyWith(height: 1.5, color: colors.onSurfaceVariant));
    final icon = this.icon;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: Space.xs),
      child: icon == null
          ? words
          : Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Padding(
                  padding: const EdgeInsets.only(top: 1),
                  child: Icon(icon, size: 16, color: colors.onSurfaceVariant)),
              const SizedBox(width: Space.s),
              Expanded(child: words),
            ]),
    );
  }
}

/// One section of settings: [heading], when it has one, over a card that
/// holds [children] with a hairline between them. The card takes the
/// skin's panel, so rows stay readable over a skin's picture.
class SettingsSection extends StatelessWidget {
  const SettingsSection({super.key, required this.children, this.heading, this.inset = Space.l});
  final String? heading;
  final List<Widget> children;

  /// Where the hairline between rows starts.
  final double inset;

  @override
  Widget build(BuildContext context) {
    final heading = this.heading;
    final line = Divider(
        height: 1,
        thickness: 1,
        indent: inset,
        endIndent: Space.l,
        color: context.colors.outlineVariant.withValues(alpha: 0.6));
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (heading != null) SettingsHeading(heading),
        _SectionCard(
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            for (final (i, child) in children.indexed) ...[if (i > 0) line, child],
          ]),
        ),
      ],
    );
  }
}

/// The ground and edge of a section's card.
///
/// The card is a light wash of the surface colour with a hairline round
/// it, not a slab: the skin's page (its gradient, its picture under the
/// veil) still shows through, and the rows on it read as on the page,
/// whose text colours are checked against it for every skin. The wash is
/// a translucent colour, not a layer, so it costs one fill.
BoxDecoration settingsCardDecoration(BuildContext context) {
  final colors = context.colors;
  // High contrast wants solid grounds and firm edges.
  final firm = MediaQuery.highContrastOf(context) || context.skin?.id == 'high-contrast';
  final dark = colors.brightness == Brightness.dark;
  return BoxDecoration(
    color: firm ? colors.surface : colors.surface.withValues(alpha: dark ? 0.42 : 0.5),
    borderRadius: settingsCardRadius(context),
    border: Border.all(
        color: firm ? colors.outline : colors.outlineVariant.withValues(alpha: dark ? 0.7 : 0.9)),
  );
}

/// Corners of a section's card: the skin's own, and no less than 12 where
/// the skin has rounded corners at all, since the card is a large shape.
BorderRadius settingsCardRadius(BuildContext context) {
  final r = context.cardRadius.topLeft.x;
  return BorderRadius.circular(r < Radii.s ? r : r.clamp(Radii.xl, Radii.xxxl));
}

class _SectionCard extends StatelessWidget {
  const _SectionCard({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
        decoration: settingsCardDecoration(context),
        // Ink and the focus ring of a row draw on the card, inside its
        // corners.
        child: ClipRRect(
          borderRadius: settingsCardRadius(context),
          child: Material(
            type: MaterialType.transparency,
            // A row is as tall as its lines need, from the height a finger
            // and a remote's focus want.
            child: ListTileTheme.merge(
              minTileHeight: SettingsLayout.rowHeight,
              minVerticalPadding: Space.m,
              horizontalTitleGap: Space.l,
              child: child,
            ),
          ),
        ),
      );
}

/// Lays [child] out as a column of settings: at most
/// [SettingsLayout.maxWidth] wide, at the start of the page, with the
/// page's gutter at its sides.
class SettingsColumn extends StatelessWidget {
  const SettingsColumn(
      {super.key, required this.child, this.bottom = Space.xl, this.centered = false});
  final Widget child;

  /// Whether the column stands in the middle of the page, as on a page of
  /// its own, or at its start, as beside the list of groups.
  final bool centered;

  /// Gap under [child], before the next section.
  final double bottom;

  @override
  Widget build(BuildContext context) {
    final gutter = SettingsLayout.gutter(MediaQuery.sizeOf(context).width);
    return Align(
      alignment: centered ? Alignment.topCenter : AlignmentDirectional.topStart,
      child: ConstrainedBox(
        // A TV's rows use the width it has: its text is larger and the
        // sofa is far.
        constraints:
            BoxConstraints(maxWidth: Device.tv ? double.infinity : SettingsLayout.maxWidth),
        child: Padding(
          padding: EdgeInsetsDirectional.fromSTEB(gutter, 0, gutter, bottom),
          // The column takes its width whatever stands in it, so a short
          // note starts where the cards do.
          child: SizedBox(width: double.infinity, child: child),
        ),
      ),
    );
  }
}

/// Puts the rows of a settings page into sections: a [SettingsHeading]
/// starts a section, a [SettingsNote] stands between sections, and the
/// rows between them share one card.
///
/// One pass over [rows], which a page builds anew whenever its settings
/// change; a page holds some tens of rows.
List<Widget> sectioned(List<Widget> rows, {double inset = Space.l, bool centered = true}) {
  // Each part with whether it is a note, which stands close under the
  // card it explains.
  final parts = <(Widget, bool)>[];
  final own = <Widget>{};
  String? heading;
  var card = <Widget>[];
  void close() {
    if (card.isEmpty && heading == null) return;
    parts.add((
      card.isEmpty
          ? SettingsHeading(heading!)
          : SettingsSection(heading: heading, inset: inset, children: card),
      false
    ));
    heading = null;
    card = <Widget>[];
  }

  for (final row in rows) {
    switch (row) {
      case SettingsHeading(:final text):
        close();
        heading = text;
      case SettingsNote():
        close();
        parts.add((row, true));
      case SettingsLoose(:final child, :final wide):
        close();
        if (wide) own.add(child);
        parts.add((child, false));
      case OwnSections():
        close();
        own.add(row);
        parts.add((row, false));
      default:
        card.add(row);
    }
  }
  close();
  return [
    for (final (i, (part, note)) in parts.indexed)
      if (own.contains(part))
        part
      else
        SettingsColumn(
          centered: centered,
          bottom: part is SettingsHeading
              ? 0
              : i + 1 < parts.length && parts[i + 1].$2
                  ? Space.s
                  : note
                      ? Space.l
                      : Space.xl,
          child: part,
        ),
  ];
}

/// Marks a widget in a page's rows that lays its own rows out in sections
/// (with [sectioned]), so the page leaves it as it is.
abstract interface class OwnSections {}

/// A part of a settings page that stands on the page between sections,
/// not in a card: a row of buttons, a preview.
class SettingsLoose extends StatelessWidget {
  const SettingsLoose({super.key, required this.child, this.wide = false});
  final Widget child;

  /// Whether [child] takes the page's whole width, as a grid of pictures
  /// does, instead of the width of a column of rows.
  final bool wide;

  @override
  Widget build(BuildContext context) => child;
}
