import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart' show defaultTargetPlatform;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../skins/skin.dart';
import '../window_frame.dart';
import 'accessibility.dart';
import 'glass_look.dart';
import 'mac_menu_bar.dart';
import 'skin_chrome.dart';
import 'skin_paint.dart';
import 'theater_mode.dart';
import 'theme.dart';

/// What a skin draws round every page: its backdrop, its title bar and
/// menu bar, and the edges that resize the window. It sits above the
/// navigator, so the settings and other pages opened over the main window
/// keep the same frame and background.
class WindowChrome extends StatefulWidget {
  const WindowChrome(
      {super.key, required this.controller, required this.title, required this.child});
  final AppController controller;
  final String title;
  final Widget child;

  /// Builds the menu bar's menus; the main window sets it, since the menus
  /// act on what it shows.
  static final menus = ValueNotifier<List<SkinMenu> Function({required bool appMenu})?>(null);

  /// The video fills the screen: the frame steps aside.
  static final fullscreen = ValueNotifier<bool>(false);

  @override
  State<WindowChrome> createState() => _WindowChromeState();
}

class _WindowChromeState extends State<WindowChrome> {
  bool? _customFrame;
  ({double height, double left, bool dark})? _systemButtons;
  late final _changes = Listenable.merge(
      [widget.controller, WindowChrome.menus, WindowChrome.fullscreen, fillingWindow, _peek]);

  /// With the menu bar hidden, Alt pressed and let go on its own shows it
  /// until a menu is used, Esc, a click elsewhere or Alt again.
  final _peek = ValueNotifier<bool>(false);
  bool _altAlone = false;

  static bool _isAlt(LogicalKeyboardKey key) =>
      key == LogicalKeyboardKey.alt ||
      key == LogicalKeyboardKey.altLeft ||
      key == LogicalKeyboardKey.altRight;

  bool _onKey(KeyEvent event) {
    if (!widget.controller.appearance.hideMenuBar) {
      _altAlone = false;
      _peek.value = false;
      return false;
    }
    if (event is KeyDownEvent) {
      _altAlone =
          _isAlt(event.logicalKey) && HardwareKeyboard.instance.logicalKeysPressed.every(_isAlt);
      if (event.logicalKey == LogicalKeyboardKey.escape) _peek.value = false;
    } else if (event is KeyUpEvent && _isAlt(event.logicalKey)) {
      if (_altAlone) _peek.value = !_peek.value;
      _altAlone = false;
    }
    return false;
  }

  @override
  void initState() {
    super.initState();
    HardwareKeyboard.instance.addHandler(_onKey);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_onKey);
    _peek.dispose();
    super.dispose();
  }

  /// Takes the system title bar away while a skin draws its own, and gives
  /// it back when not.
  void _useCustomFrame(bool on, {({double height, double left, bool dark})? systemButtons}) {
    if (systemButtons != _systemButtons) {
      _systemButtons = systemButtons;
      unawaited(WindowFrame.showSystemButtons(systemButtons));
    }
    if (_customFrame == on || (!on && _customFrame == null)) {
      _customFrame = on;
      return;
    }
    _customFrame = on;
    unawaited(WindowFrame.setCustom(on));
  }

  /// The menus shown for a moment by Alt go away again once one is used.
  List<SkinMenu> _closingPeek(List<SkinMenu> menus) {
    if (!_peek.value) return menus;
    return [
      for (final menu in menus)
        SkinMenu(
            menu.label,
            [
              for (final entry in menu.entries)
                if (entry.isDivider || entry.onPressed == null)
                  entry
                else
                  SkinMenuEntry(entry.label, () {
                    _peek.value = false;
                    entry.onPressed!();
                  }, shortcut: entry.shortcut, checked: entry.checked),
            ],
            bold: menu.bold),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final chrome = _chrome();
    // Only in the Mac app itself: tests run on a Mac host as another platform,
    // and the system's menu bar takes one owner at a time.
    if (!Platform.isMacOS || defaultTargetPlatform != TargetPlatform.macOS) return chrome;
    return MacMenuBar(
        listenable: _changes,
        menus: () => WindowChrome.menus.value?.call(appMenu: true) ?? const <SkinMenu>[],
        child: chrome);
  }

  Widget _chrome() => ListenableBuilder(
        listenable: _changes,
        builder: (context, child) {
          final c = widget.controller;
          final skin = context.skin;
          final appearance = c.appearance;
          // The legacy look has no bars of its own and keeps the system's
          // frame; hiding the title bar gives it a plain menu bar in the
          // theme's colours that holds the window buttons, as a skin's does.
          final bars = skin ??
              (appearance.hideTitleBar && !appearance.hideMenuBar && WindowFrame.supported
                  ? legacyBars(Theme.of(context))
                  : null);
          final glass = context.glass;
          // Picture in picture shows the video alone, in its own frame,
          // solid even while the window is glass.
          if (c.pip && c.playing != null && c.videoController != null) {
            return glass == null ? child! : ColoredBox(color: Colors.black, child: child);
          }
          // 铺满窗口 takes the system title bar away too, so only the video
          // is left in the window; leaving it brings the bar back.
          final filling = fillingWindow.value && WindowFrame.supported;
          final bare = WindowChrome.fullscreen.value || filling;
          final ownTitleBar = usesSkinTitleBar(bars, systemTitleBar: appearance.systemTitleBar);
          final mac = ownTitleBar && !bare && systemButtonsIn(bars!.titleBar!)
              ? macButtonsIn(bars.titleBar!)
              : null;
          _useCustomFrame(ownTitleBar || filling,
              systemButtons:
                  mac == null ? null : (height: mac.height, left: mac.left, dark: mac.dark));
          final hidden = appearance.hideMenuBar && !_peek.value;
          final menuBar =
              !bare && !hidden && drawsMenuBar(bars, systemTitleBar: appearance.systemTitleBar)
                  ? bars?.menuBar
                  : null;
          final menus = menuBar == null
              ? const <SkinMenu>[]
              : _closingPeek(
                  WindowChrome.menus.value?.call(appMenu: menuBar.appMenu) ?? const <SkinMenu>[]);
          Widget menuView(SkinMenuBar bar) => CallbackShortcuts(
              bindings: menuShortcuts(menus),
              child: SkinMenuBarView(bar: bar, menus: menus, clock: bar.clock));
          // With the title bar hidden, the menu bar takes its place and
          // holds the window buttons.
          final merged = ownTitleBar &&
              !bare &&
              appearance.hideTitleBar &&
              !appearance.hideMenuBar &&
              menuBar != null &&
              menus.isNotEmpty;
          Widget content = Column(children: [
            if (merged)
              SkinTitleBarView(
                bar: bars!.titleBar!,
                title: widget.title,
                menuBar: menuBar,
                menus: CallbackShortcuts(
                    bindings: menuShortcuts(menus),
                    child: SkinMenuBarView(
                        bar: menuBar, menus: menus, clock: menuBar.clock, embedded: true)),
              )
            else ...[
              if (menuBar case final bar? when bar.top && menus.isNotEmpty) menuView(bar),
              if (ownTitleBar && !bare)
                SkinTitleBarView(
                    bar: bars!.titleBar!,
                    title: widget.title,
                    onShowMenus:
                        hidden && drawsMenuBar(bars, systemTitleBar: appearance.systemTitleBar)
                            ? () => _peek.value = true
                            : null),
              if (menuBar case final bar? when !bar.top && menus.isNotEmpty) menuView(bar),
            ],
            Expanded(
                child: _peek.value
                    ? Listener(onPointerDown: (_) => _peek.value = false, child: child!)
                    : child!),
          ]);
          if (skin != null) {
            content = SkinBackdrop(
                skin: skin,
                plain: appearance.lowResource || Accessibility.reduceTransparency,
                pictures: appearance.skinBackground && !Accessibility.reduceTransparency,
                child: content);
          } else if (glass != null) {
            // The standard look has no backdrop of its own, only its page
            // colour, which the glass takes.
            content = Stack(
                fit: StackFit.expand,
                children: [GlassBackdrop(look: glass, plain: appearance.lowResource), content]);
          }
          // Filling the window still leaves it a window: its edges size it.
          // (Windows and macOS keep their own sizing borders; ResizeEdges
          // only draws them where the desktop takes them away.)
          if ((ownTitleBar && !bare) || (filling && !WindowChrome.fullscreen.value)) {
            content = ResizeEdges(child: content);
          }
          // Above the navigator there is no page yet: the bars get the text
          // style and ink a page would give them, and an overlay of their
          // own for their menus and tooltips.
          return Overlay.wrap(
            child: Material(
              type: MaterialType.transparency,
              textStyle: Theme.of(context).textTheme.bodyMedium,
              child: content,
            ),
          );
        },
        child: widget.child,
      );
}
