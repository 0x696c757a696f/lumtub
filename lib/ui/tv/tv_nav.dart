import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../theme.dart';
import 'tv_layout.dart';

/// One place in the TV's side menu.
class TvNavEntry {
  const TvNavEntry(
      {required this.icon,
      required this.selectedIcon,
      required this.label,
      required this.onSelect,
      this.selected = false,
      this.badge});
  final IconData icon;
  final IconData selectedIcon;
  final String label;
  final VoidCallback onSelect;
  final bool selected;

  /// Drawn over the icon, such as the update dot on Settings.
  final Widget Function(Widget icon)? badge;
}

/// The TV's side menu, as Google TV, Netflix and YouTube on TV have it:
/// icons only while the page has the remote, and opened over the page
/// with every name once the remote reaches it (left from the first card,
/// or Back). Moving onto it lands on the page that is shown; OK opens a
/// page and sends the remote into it.
class TvNav extends StatefulWidget {
  const TvNav(
      {super.key,
      required this.top,
      required this.pages,
      required this.bottom,
      required this.focusNode});

  /// Search, before the pages.
  final List<TvNavEntry> top;
  final List<TvNavEntry> pages;

  /// Settings, at the foot.
  final List<TvNavEntry> bottom;

  /// Holds focus while the remote is in the menu; Back on a page with
  /// nowhere to go back to asks it for focus.
  final FocusNode focusNode;

  @override
  State<TvNav> createState() => _TvNavState();
}

class _TvNavState extends State<TvNav> {
  bool _open = false;
  final _nodes = <String, FocusNode>{};

  FocusNode _nodeOf(String label) => _nodes.putIfAbsent(label, FocusNode.new);

  @override
  void dispose() {
    for (final node in _nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  List<TvNavEntry> get _all => [...widget.top, ...widget.pages, ...widget.bottom];

  void _focusChanged(bool focused) {
    if (focused == _open) return;
    setState(() => _open = focused);
    if (!focused) return;
    // In from the page, or asked by Back: the page shown is where the
    // remote lands, whichever row was nearest.
    final selected = _all.where((e) => e.selected).firstOrNull;
    final node = selected == null ? null : _nodes[selected.label];
    if (node != null && !node.hasFocus) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && node.context != null) node.requestFocus();
      });
    }
  }

  Widget _row(TvNavEntry entry) => _TvNavRow(
        entry: entry,
        open: _open,
        focusNode: _nodeOf(entry.label),
      );

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final page = Theme.of(context).scaffoldBackgroundColor;
    // Opaque, as a see-through skin page would let the page's words show
    // through the menu's names.
    final menu = (page.a == 0 ? colors.surface : page).withValues(alpha: 1);
    final width = _open ? TvLayout.navOpen : TvLayout.navClosed;
    return Stack(children: [
      // The page dims while the menu is open over it, so the names read
      // and the eye knows where the remote is.
      Positioned.fill(
        child: IgnorePointer(
          child: AnimatedOpacity(
            opacity: _open ? 1 : 0,
            duration: Motion.fade(Ease.fade),
            child: DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: AlignmentDirectional.centerStart,
                  end: AlignmentDirectional.centerEnd,
                  colors: [menu, menu.withValues(alpha: 0.85), menu.withValues(alpha: 0.4)],
                  stops: const [0, 0.35, 1],
                ),
              ),
            ),
          ),
        ),
      ),
      PositionedDirectional(
        start: 0,
        top: 0,
        bottom: 0,
        child: FocusTraversalGroup(
          child: Focus(
            focusNode: widget.focusNode,
            skipTraversal: true,
            onFocusChange: _focusChanged,
            child: AnimatedContainer(
              duration: Motion.of(Ease.press),
              curve: Ease.out,
              width: width,
              decoration: BoxDecoration(color: _open ? menu : Colors.transparent),
              // Every row keeps the TV focus minimum; when more pages are
              // listed than fit, the rows scroll instead of shrinking.
              child: LayoutBuilder(builder: (context, box) {
                final rows = _all.length * (TvLayout.focusMin + 2 * Space.xxs);
                if (rows > box.maxHeight) {
                  return ListView(children: [for (final entry in _all) _row(entry)]);
                }
                return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  for (final entry in widget.top) _row(entry),
                  const Spacer(),
                  for (final entry in widget.pages) _row(entry),
                  const Spacer(flex: 3),
                  for (final entry in widget.bottom) _row(entry),
                ]);
              }),
            ),
          ),
        ),
      ),
    ]);
  }
}

class _TvNavRow extends StatefulWidget {
  const _TvNavRow({required this.entry, required this.open, required this.focusNode});
  final TvNavEntry entry;
  final bool open;
  final FocusNode focusNode;

  @override
  State<_TvNavRow> createState() => _TvNavRowState();
}

class _TvNavRowState extends State<_TvNavRow> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final entry = widget.entry;
    final colors = context.colors;
    // Focus is the text colour filled, the strongest mark on any palette;
    // the page shown keeps a quieter fill when the remote is elsewhere.
    final background = _focused
        ? colors.onSurface
        : entry.selected
            ? colors.onSurface.withValues(alpha: 0.12)
            : Colors.transparent;
    final foreground = _focused
        ? colors.surface
        : entry.selected
            ? colors.onSurface
            : colors.onSurfaceVariant;
    Widget icon = Icon(entry.selected || _focused ? entry.selectedIcon : entry.icon,
        size: 24, color: foreground);
    if (entry.badge case final badge?) icon = badge(icon);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xxs),
      child: Semantics(
        selected: entry.selected,
        button: true,
        label: entry.label,
        onTap: entry.onSelect,
        excludeSemantics: true,
        child: Material(
          color: background,
          shape: const StadiumBorder(),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            focusNode: widget.focusNode,
            onFocusChange: (focused) => setState(() => _focused = focused),
            focusColor: Colors.transparent,
            onTap: entry.onSelect,
            child: SizedBox(
              height: TvLayout.focusMin,
              child: Row(children: [
                const SizedBox(width: (TvLayout.navClosed - 2 * Space.s - 24) / 2),
                icon,
                Expanded(
                  child: AnimatedOpacity(
                    opacity: widget.open ? 1 : 0,
                    duration: Motion.fade(Ease.fade),
                    child: Padding(
                      padding: const EdgeInsetsDirectional.only(start: Space.m, end: Space.s),
                      child: Text(entry.label,
                          maxLines: 1,
                          overflow: TextOverflow.fade,
                          softWrap: false,
                          style: context.text.bodyLarge?.copyWith(
                              fontWeight:
                                  entry.selected || _focused ? FontWeight.w600 : FontWeight.w500,
                              color: foreground)),
                    ),
                  ),
                ),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}
