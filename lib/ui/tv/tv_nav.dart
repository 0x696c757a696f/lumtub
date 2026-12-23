import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../skins/skin.dart' show contrastRatio;
import '../motion.dart';
import '../skin_paint.dart';
import '../theme.dart';
import 'tv_layout.dart';
import 'tv_press.dart';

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

  /// Up and down step through the menu's own rows and stop at its ends.
  /// Left to the nearest control by position, they could land on a card of
  /// the page the open menu lies over.
  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final step = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowUp => -1,
      LogicalKeyboardKey.arrowDown => 1,
      _ => 0,
    };
    if (step == 0) return KeyEventResult.ignored;
    if (event is KeyUpEvent) return KeyEventResult.handled;
    final all = _all;
    final at = all.indexWhere((entry) => _nodes[entry.label]?.hasFocus ?? false);
    if (at < 0) return KeyEventResult.ignored;
    final next = at + step;
    if (next < 0 || next >= all.length) return KeyEventResult.handled;
    final to = _nodes[all[next].label];
    if (to == null || to.context == null) return KeyEventResult.handled;
    to.requestFocus();
    unawaited(Scrollable.ensureVisible(to.context!,
        alignment: 0.5, duration: Motion.of(Ease.press), curve: Ease.out));
    return KeyEventResult.handled;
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
    // The menu's panel and the dimming run out to the screen's edges,
    // through the margin a TV may cut off; the rows keep inside it.
    const edge = TvLayout.safeArea;
    return Stack(clipBehavior: Clip.none, children: [
      // The page dims while the menu is open over it, so the names read
      // and the eye knows where the remote is.
      Positioned(
        left: -edge.left,
        top: -edge.top,
        right: -edge.right,
        bottom: -edge.bottom,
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
        start: -edge.left,
        top: -edge.top,
        bottom: -edge.bottom,
        child: FocusTraversalGroup(
          child: Focus(
            focusNode: widget.focusNode,
            skipTraversal: true,
            onFocusChange: _focusChanged,
            onKeyEvent: _onKey,
            child: AnimatedContainer(
              duration: Motion.of(Ease.press),
              curve: Ease.out,
              width: width + edge.left,
              decoration: BoxDecoration(color: _open ? menu : Colors.transparent),
              // Every row keeps the TV focus minimum; when more pages are
              // listed than fit, the rows scroll instead of shrinking.
              // The skin's side bar, as its rail looks on a computer.
              child: SkinBox(
                surface: context.skin?.sideBar,
                child: Padding(
                  padding: EdgeInsetsDirectional.only(
                      start: edge.left, top: edge.top, bottom: edge.bottom),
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
    final skin = context.skin;
    // The skin's colours for the rail where it has them; the skin check
    // keeps its words readable on its side bar and its chosen item.
    final words = skin?.navText ?? colors.onSurfaceVariant;
    final strong = (skin?.navText ?? colors.onSurface).withValues(alpha: 1);
    final plate = skin?.navSelected;
    // Focus is the rail's text colour filled, the strongest mark on any
    // palette or skin; the page shown keeps the skin's chosen look, or a
    // quieter fill, when the remote is elsewhere.
    final background = _focused
        ? strong
        : entry.selected && plate == null
            ? strong.withValues(alpha: 0.12)
            : Colors.transparent;
    // On the filled row the words take black or white, whichever reads on
    // the fill: a skin's side bar colour may be see-through or close to it.
    final foreground = _focused
        ? (contrastRatio(Colors.white, strong) >= contrastRatio(Colors.black, strong)
            ? Colors.white
            : Colors.black)
        : entry.selected
            ? (plate != null ? skin?.navSelectedText : null) ?? strong
            : words;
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
        // Closed, the row is a round button; open, a pill as wide as the
        // menu. OK held sinks it (TvPress).
        child: TvPress(
            child: SkinBox(
          surface: entry.selected && !_focused ? plate : null,
          radius: TvLayout.focusMin / 2,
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
        )),
      ),
    );
  }
}
