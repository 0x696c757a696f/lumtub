import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import 'skin_chrome.dart';

/// The menus of the main window in macOS's own menu bar: the app menu with
/// About, Settings… and Quit, then File, View, Play, Tools, Window and Help.
/// The structure goes to the system only when a name, a tick or a shortcut
/// changes; choosing an entry runs what the newest menus say.
class MacMenuBar extends StatefulWidget {
  const MacMenuBar({super.key, required this.listenable, required this.menus, required this.child});

  /// Tells when the menus may have changed.
  final Listenable listenable;

  /// Builds the menus, the app menu first.
  final List<SkinMenu> Function() menus;
  final Widget child;

  @override
  State<MacMenuBar> createState() => _MacMenuBarState();
}

class _MacMenuBarState extends State<MacMenuBar> {
  List<SkinMenu> _menus = const [];
  String _shape = '';
  List<PlatformMenuItem> _items = const [];

  @override
  void initState() {
    super.initState();
    widget.listenable.addListener(_changed);
    _read();
  }

  @override
  void didUpdateWidget(MacMenuBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.listenable != widget.listenable) {
      oldWidget.listenable.removeListener(_changed);
      widget.listenable.addListener(_changed);
    }
    _read();
  }

  @override
  void dispose() {
    widget.listenable.removeListener(_changed);
    super.dispose();
  }

  void _changed() {
    if (!mounted) return;
    final before = _shape;
    _read();
    if (_shape != before) setState(() {});
  }

  void _read() {
    _menus = widget.menus();
    final shape = macMenuShape(_menus);
    if (shape == _shape && _items.isNotEmpty) return;
    _shape = shape;
    _items = _build();
  }

  VoidCallback _run(int menu, int entry) => () {
        if (menu >= _menus.length || entry >= _menus[menu].entries.length) return;
        _menus[menu].entries[entry].onPressed?.call();
      };

  List<PlatformMenuItem> _entries(int menu, Iterable<(int, SkinMenuEntry)> entries) {
    final groups = <List<PlatformMenuItem>>[[]];
    for (final (i, e) in entries) {
      if (e.isDivider) {
        if (groups.last.isNotEmpty) groups.add([]);
        continue;
      }
      groups.last.add(PlatformMenuItem(
        // Flutter's menu items carry no tick of their own.
        label: (e.checked ?? false) ? '✓ ${macMenuLabel(e.label)}' : macMenuLabel(e.label),
        shortcut: e.shortcut,
        onSelected: e.onPressed == null ? null : _run(menu, i),
      ));
    }
    groups.removeWhere((g) => g.isEmpty);
    return [
      for (final g in groups)
        if (groups.length == 1) ...g else PlatformMenuItemGroup(members: g),
    ];
  }

  List<PlatformMenuItem> _build() {
    if (_menus.isEmpty) return const [];
    // The app menu: the window's About and Settings…, then the system's
    // own entries in their usual places.
    final app = _menus.first;
    final own = app.entries.indexed.where((e) => !e.$2.isDivider).toList();
    // Quit stays the system's, so it ends the app as the Dock and the
    // menu bar icon do.
    final kept = own.length > 2 ? own.sublist(0, own.length - 1) : own;
    final appMenu = PlatformMenu(label: macMenuLabel(app.label), menus: [
      PlatformMenuItemGroup(members: [
        for (final (i, e) in kept.take(1))
          PlatformMenuItem(label: macMenuLabel(e.label), onSelected: _run(0, i)),
      ]),
      PlatformMenuItemGroup(members: [
        for (final (i, e) in kept.skip(1))
          PlatformMenuItem(
              label: macMenuLabel(e.label), shortcut: e.shortcut, onSelected: _run(0, i)),
      ]),
      if (PlatformProvidedMenuItem.hasMenu(PlatformProvidedMenuItemType.servicesSubmenu))
        const PlatformMenuItemGroup(members: [
          PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.servicesSubmenu),
        ]),
      const PlatformMenuItemGroup(members: [
        PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.hide),
        PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.hideOtherApplications),
        PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.showAllApplications),
      ]),
      const PlatformMenuItemGroup(members: [
        PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.quit),
      ]),
    ]);
    final rest = <PlatformMenuItem>[];
    for (final (m, menu) in _menus.indexed.skip(1)) {
      final help = m == _menus.length - 1;
      // Window sits before Help, as in every Mac app.
      if (help) rest.add(_windowMenu());
      final items = _entries(m, menu.entries.indexed);
      final view = m == 2;
      rest.add(PlatformMenu(label: macMenuLabel(menu.label), menus: [
        ...items,
        if (view && PlatformProvidedMenuItem.hasMenu(PlatformProvidedMenuItemType.toggleFullScreen))
          const PlatformMenuItemGroup(members: [
            PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.toggleFullScreen),
          ]),
      ]));
    }
    return [appMenu, ...rest];
  }

  PlatformMenu _windowMenu() => PlatformMenu(label: tr('Window'), menus: const [
        PlatformMenuItemGroup(members: [
          PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.minimizeWindow),
          PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.zoomWindow),
        ]),
        PlatformMenuItemGroup(members: [
          PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.arrangeWindowsInFront),
        ]),
      ]);

  @override
  Widget build(BuildContext context) => PlatformMenuBar(menus: _items, child: widget.child);
}

/// What the system is shown: names, dividers, ticks, shortcuts and which
/// entries can be chosen.
@visibleForTesting
String macMenuShape(List<SkinMenu> menus) => [
      for (final menu in menus)
        [
          menu.label,
          for (final e in menu.entries)
            '${e.label}|${e.checked}|${e.onPressed != null}|${_keys(e.shortcut)}',
        ].join('\n'),
    ].join('\n\n');

String _keys(SingleActivator? key) =>
    key == null ? '' : '${key.trigger.keyId}${key.control}${key.shift}${key.alt}${key.meta}';

/// [label] without the & that marks a menu's access key on Windows.
String macMenuLabel(String label) =>
    label.replaceAll('&&', '\u0000').replaceAll('&', '').replaceAll('\u0000', '&');
